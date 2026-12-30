//! Functions of xHarbour that Harbour has in its library `xhb`: file
//! times, lines of texts, the system log, the registry and printers. The
//! ones that need only the language are in `lib/xhb*.prg`.

use super::files::{int, num, path, text};
use crate::{date, disk, fs, printer, Builtin, Ctx, RtError, Value};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("STRDEL", str_del),
    ("TIMEOFDAY", time_of_day),
    ("HMS2D", hms2d),
    ("ATSKIPSTRINGS", at_skip_strings),
    ("HB_READLINE", read_line),
    ("HB_TABEXPAND", tab_expand),
    ("HB_CHECKSUM", super::digest::hb_adler32),
    ("FILESTATS", file_stats),
    ("HB_OUTDEBUG", out_debug),
    ("HB_SYSLOGOPEN", syslog_open),
    ("HB_SYSLOGCLOSE", syslog_close),
    ("HB_SYSLOGMESSAGE", syslog_message),
    ("GETREGISTRY", get_registry),
    ("SETREGISTRY", set_registry),
    ("OS_VERSIONINFO", version_info),
    ("OS_ISWTSCLIENT", is_remote_session),
    ("PRINTEREXISTS", super::hb::win_printerexists),
    ("GETDEFAULTPRINTER", super::hb::win_printergetdefault),
    ("PRINTERPORTTONAME", super::hb::win_printerporttoname),
    ("PRINTFILERAW", super::hb::win_printfileraw),
    ("SETDEFAULTPRINTER", set_default_printer),
    ("GETPRINTERS", get_printers),
    ("XISPRINTER", printer_status),
    ("GTSETCLIPBOARD", set_clipboard),
    ("GTGETCLIPBOARD", get_clipboard),
    ("GTGETCLIPBOARDSIZE", get_clipboard_size),
    ("OS_ISUSERANADMIN", is_user_an_admin),
    ("HB_ARRAYID", identity),
    ("HB_HASHID", identity),
    ("SETERRORMODE", set_error_mode),
    ("MESSAGEBOX", message_box),
];

/// gtSetClipboard( cText )
pub(super) fn set_clipboard(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let line = string_of(ctx, text(args, 0).unwrap_or_default());
    imp::set_clipboard(&line);
    Ok(Value::Nil)
}

pub(super) fn get_clipboard(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(value_of(ctx, &imp::get_clipboard()))
}

fn get_clipboard_size(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    let size = text(&[value_of(ctx, &imp::get_clipboard())], 0).map_or(0, <[u8]>::len);
    Ok(int(size as i64))
}

fn is_user_an_admin(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(imp::is_user_an_admin()))
}

/// hb_ArrayId( aArray ), hb_HashId( hHash ): the same pointer for the same
/// array, to see in a debugger what is shared.
fn identity(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(match args.first() {
        Some(Value::Array(array)) => Value::pointer(array.number() as usize + 1),
        Some(Value::Hash(hash)) => Value::pointer(hash.number() as usize + 1),
        _ => Value::Nil,
    })
}

/// SetErrorMode( nMode ): which errors Windows shows itself; the old one.
fn set_error_mode(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(int(imp::set_error_mode(num(args, 0).unwrap_or(0) as u32).into()))
}

/// MessageBox( nWindow, cText, cTitle, nStyle ): the box of Windows,
/// elsewhere 0.
fn message_box(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let part = |n| string_of(ctx, text(args, n).unwrap_or_default()).encode_utf16().collect::<Vec<u16>>();
    let window = num(args, 0).unwrap_or(0) as usize;
    let result = crate::ole::message_box(window, &part(1), &part(2), num(args, 3).unwrap_or(0) as u32);
    Ok(int(result.into()))
}

/// StrDel( cText, cMask ): the text without the characters that have
/// something else than a space at their place in the mask.
fn str_del(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(source), Some(mask)) = (text(args, 0), text(args, 1)) else {
        return Ok(Value::string(""));
    };
    let kept = source.iter().enumerate().filter(|(i, _)| !matches!(mask.get(*i), Some(&b) if b != b' '));
    Ok(Value::string(kept.map(|(_, &b)| b).collect::<Vec<u8>>()))
}

/// TimeOfDay( [nSeconds] ): the time as "hh:mm:ss", without an argument
/// the current one.
fn time_of_day(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let secs = match args {
        [] => crate::clock::local_now().3 / 1000,
        _ => num(args, 0).unwrap_or(0) % 86400,
    };
    Ok(Value::string(format!("{:02}:{:02}:{:02}", secs / 3600, secs % 3600 / 60, secs % 60)))
}

/// HMS2D( nHour, nMinute, nSecond ): the time of day in milliseconds, 0 for
/// a time that does not exist.
fn hms2d(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let part = |n: usize| args.get(n).and_then(Value::as_f64).unwrap_or(0.0);
    let (hour, minute, second) = (part(0).trunc(), part(1).trunc(), part(2));
    let valid = (0.0..24.0).contains(&hour) && (0.0..60.0).contains(&minute) && (0.0..60.0).contains(&second);
    let ms = if valid { ((hour * 60.0 + minute) * 60.0 + second) * 1000.0 } else { 0.0 };
    Ok(Value::double(ms.trunc(), ctx.settings.decimals))
}

/// Skips a text in quotes that begins at `at`; the position behind it.
fn skip_quoted(source: &[u8], at: usize, end: u8, escapes: bool) -> usize {
    let mut at = at + 1;
    while at < source.len() && (source[at] != end || (escapes && source[at - 1] == b'\\')) {
        at += 1;
    }
    at + 1
}

/// AtSkipStrings( cFind, cWhere, [nStart] ): At() that does not look into
/// strings of the language.
fn at_skip_strings(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(find), Some(source)) = (text(args, 0), text(args, 1)) else {
        return Ok(int(0));
    };
    if find.is_empty() {
        return Ok(int(0));
    }
    let mut at = num(args, 2).map_or(0, |n| (n - 1).max(0)) as usize;
    let mut last = b' ';
    while at + find.len() <= source.len() {
        let here = source[at];
        let string = match here {
            b'e' | b'E' if source.get(at + 1) == Some(&b'"') => Some((at + 1, b'"', true)),
            b'"' | b'\'' if find[0] != here => Some((at, here, false)),
            b'[' if find[0] != b'[' && !(last.is_ascii_alphanumeric() || b"])}_.".contains(&last)) => {
                Some((at, b']', false))
            }
            _ => None,
        };
        if let Some((start, end, escapes)) = string {
            at = skip_quoted(source, start, end, escapes);
            last = end;
        } else if source[at..].starts_with(find) {
            return Ok(int(at as i64 + 1));
        } else {
            last = here;
            at += 1;
        }
    }
    Ok(int(0))
}

/// HB_ReadLine( cText, [cEol | aEol], nLineLen, nTabLen, lWrap, nStart,
/// @lFound, @lEof, @nEnd, @nNext ): finds the end of the line that begins
/// at nStart.
fn read_line(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(source) = text(args, 0) else {
        return Err(RtError::arg(3012, "READLINE", &super::param_errors(args, 10)));
    };
    let ends: Vec<Vec<u8>> = match args.get(1) {
        Some(Value::Array(array)) => {
            let items = ctx.heap.items(*array).to_vec();
            (0..items.len()).filter_map(|i| text(&items, i).map(<[u8]>::to_vec)).collect()
        }
        _ => vec![text(args, 1).map_or_else(|| ctx.settings.more.eol.clone(), <[u8]>::to_vec)],
    };
    let length = num(args, 2).unwrap_or(0).max(0) as usize;
    let tab = num(args, 3).filter(|&n| n > 0).unwrap_or(4) as usize;
    let wrap = matches!(args.get(4), Some(Value::Logical(true)));
    let start = (num(args, 5).unwrap_or(1).max(1) as usize - 1).min(source.len());
    let line = &source[start..];
    let (mut column, mut blank, mut at) = (0, 0, 0);
    // Whether an end was found, the end of the line and the next one.
    let mut found = None;
    while at < line.len() {
        if let Some(end) = ends.iter().find(|end| !end.is_empty() && line[at..].starts_with(end)) {
            found = Some((true, at, at + end.len() + 1));
            break;
        }
        match line[at] {
            b'\t' => column += tab - column % tab,
            0x8D if line.get(at + 1) == Some(&b'\n') => at += 1,
            _ => column += 1,
        }
        if matches!(line[at], b' ' | b'\t') {
            blank = at;
        }
        if column > length {
            found = Some(if wrap && blank != 0 { (false, blank + 1, blank + 2) } else { (false, at, at + 1) });
            break;
        }
        at += 1;
    }
    let eof = found.is_none();
    let (at_end, end, next) = found.unwrap_or((false, line.len(), line.len()));
    ctx.set_ref(6, Value::Logical(at_end));
    ctx.set_ref(7, Value::Logical(eof));
    ctx.set_ref(8, int((start + end) as i64));
    ctx.set_ref(9, int((start + next) as i64));
    Ok(Value::Nil)
}

/// HB_TabExpand( cText, nTabLen ): the line with spaces for tabs and
/// without soft ends of lines.
fn tab_expand(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let source = text(args, 0).unwrap_or_default();
    let tab = num(args, 1).unwrap_or(0).max(0) as usize;
    if tab == 0 || !source.contains(&b'\t') {
        return Ok(Value::string(source));
    }
    let mut line = Vec::with_capacity(source.len());
    for (i, &b) in source.iter().enumerate() {
        match b {
            b'\t' => line.resize(line.len() + tab - line.len() % tab, b' '),
            0x8D if source.get(i + 1) == Some(&b'\n') => {}
            b'\n' => {}
            _ => line.push(b),
        }
    }
    Ok(Value::string(line))
}

/// FileStats( cFile, @cAttr, @nSize, @dCreated, @nCreated, @dChanged,
/// @nChanged ): as xHarbour does, the first time is the creation and the
/// other the last use; on Unix the last change and the last use. The
/// times are seconds of the day.
fn file_stats(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(name) = text(args, 0).filter(|n| !n.is_empty()) else {
        return Err(RtError::arg(3012, "FILESTATS", &super::param_errors(args, 1)));
    };
    let path = path(ctx, name);
    let result = std::fs::metadata(&path);
    let Some(meta) = ctx.files.run(result) else {
        return Ok(Value::Logical(false));
    };
    let attr = fs::describe(&path, path.as_os_str().to_owned()).map_or(0, |found| found.attr);
    ctx.set_ref(1, Value::string(fs::attr_decode(attr)));
    ctx.set_ref(2, int(meta.len() as i64));
    let first = if cfg!(windows) { meta.created() } else { meta.modified() };
    for (n, time) in [(3, first), (5, meta.accessed())] {
        let secs = time.ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
        let (y, m, d, secs) = crate::clock::local_time(secs.map_or(0, |s| s.as_secs() as i64));
        ctx.set_ref(n, Value::Date(date::encode(y, m, d)));
        ctx.set_ref(n + 1, int(secs));
    }
    Ok(Value::Logical(true))
}

/// HB_OutDebug( cText ): a line for the debugger of Windows; elsewhere to
/// the error output unless that is the terminal of the program.
fn out_debug(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if let Some(line) = text(args, 0) {
        imp::out_debug(line, &string_of(ctx, line));
    }
    Ok(Value::Nil)
}

fn string_of(ctx: &Ctx<'_>, bytes: &[u8]) -> String {
    String::from_utf8_lossy(&crate::codepage::to_utf8(ctx.settings.codepage, bytes)).into_owned()
}

fn value_of(ctx: &Ctx<'_>, text: &str) -> Value {
    Value::string(crate::codepage::from_utf8(ctx.settings.codepage, text.as_bytes()))
}

fn syslog_open(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let name = string_of(ctx, text(args, 0).unwrap_or_default());
    Ok(Value::Logical(imp::syslog_open(&name)))
}

fn syslog_close(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(imp::syslog_close()))
}

/// HB_SyslogMessage( cText, nPriority, nId ): the priorities are
/// HB_LOG_* of hblogdef.ch.
fn syslog_message(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let line = string_of(ctx, text(args, 0).unwrap_or_default());
    let (level, id) = (num(args, 1).unwrap_or(0), num(args, 2).unwrap_or(0));
    Ok(Value::Logical(imp::syslog_message(&line, level, id)))
}

/// GetRegistry( nRoot, cKey, cEntry ): a text or a number, NIL when it is
/// not there or outside of Windows.
fn get_registry(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let key = string_of(ctx, text(args, 1).unwrap_or_default());
    let entry = string_of(ctx, text(args, 2).unwrap_or_default());
    Ok(match imp::registry_get(num(args, 0).unwrap_or(0), &key, &entry) {
        Some(imp::Entry::Text(value)) => value_of(ctx, &value),
        Some(imp::Entry::Number(value)) => int(value),
        None => Value::Nil,
    })
}

/// SetRegistry( nRoot, cKey, cEntry, xValue ) -> lDone
fn set_registry(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let key = string_of(ctx, text(args, 1).unwrap_or_default());
    let entry = string_of(ctx, text(args, 2).unwrap_or_default());
    let value = match args.get(3) {
        Some(Value::Logical(flag)) => imp::Entry::Number(i64::from(*flag)),
        Some(Value::Date(day)) => {
            let (y, m, d) = date::decode(*day);
            imp::Entry::Text(if *day == 0 { " ".repeat(8) } else { format!("{y:04}{m:02}{d:02}") })
        }
        Some(value) if value.is_numeric() => imp::Entry::Number(num(args, 3).unwrap_or(0)),
        _ => match text(args, 3) {
            Some(value) => imp::Entry::Text(string_of(ctx, value)),
            None => return Ok(Value::Logical(false)),
        },
    };
    Ok(Value::Logical(imp::registry_set(num(args, 0).unwrap_or(0), &key, &entry, &value)))
}

/// OS_VersionInfo() -> { nMajor, nMinor, nBuild, nPlatform, cServicePack };
/// NIL outside of Windows.
fn version_info(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    let Some((major, minor, build)) = disk::windows_version() else {
        return Ok(Value::Nil);
    };
    let numbers = [i64::from(major), i64::from(minor), i64::from(build), 2];
    let mut items: Vec<Value> = numbers.into_iter().map(int).collect();
    items.push(Value::string(""));
    Ok(ctx.heap.array(items))
}

fn is_remote_session(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(imp::is_remote_session()))
}

fn set_default_printer(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let name = string_of(ctx, text(args, 0).unwrap_or_default());
    Ok(Value::Logical(!name.is_empty() && printer::set_default_printer(&name)))
}

/// GetPrinters( [lDetails], [lLocal] ) -> names, or rows
/// { cName, cPort, "LOCAL" | "NETWORK", cDriver, cShare }.
fn get_printers(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let details = matches!(args.first(), Some(Value::Logical(true)));
    let local = matches!(args.get(1), Some(Value::Logical(true)));
    let mut list = Vec::new();
    for info in printer::details() {
        if local && !info.local {
            continue;
        }
        let name = value_of(ctx, &info.name);
        if details {
            let place = Value::string(if info.local { "LOCAL" } else { "NETWORK" });
            let row = vec![name, value_of(ctx, &info.port), place, value_of(ctx, &info.driver), value_of(ctx, &info.share)];
            list.push(ctx.heap.array(row));
        } else {
            list.push(name);
        }
    }
    Ok(ctx.heap.array(list))
}

/// XIsPrinter( [cPrinter] ): the state of the printer in Windows, 0 when
/// it is ready and -1 when there is none.
fn printer_status(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let name = match text(args, 0) {
        Some(name) => string_of(ctx, name),
        None => printer::default_printer().unwrap_or_default(),
    };
    let found = printer::details().into_iter().find(|p| p.name.eq_ignore_ascii_case(&name));
    Ok(int(found.map_or(-1, |p| i64::from(p.status))))
}

#[cfg(windows)]
mod imp {
    use std::cell::Cell;
    use std::ffi::c_void;

    pub enum Entry {
        Text(String),
        Number(i64),
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn OutputDebugStringW(text: *const u16);
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn SetErrorMode(mode: u32) -> u32;
        fn GlobalAlloc(flags: u32, size: usize) -> *mut c_void;
        fn GlobalLock(memory: *mut c_void) -> *mut u8;
        fn GlobalUnlock(memory: *mut c_void) -> i32;
        fn GlobalFree(memory: *mut c_void) -> *mut c_void;
        fn GlobalSize(memory: *mut c_void) -> usize;
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetSystemMetrics(index: i32) -> i32;
        fn OpenClipboard(window: *mut c_void) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn GetClipboardData(format: u32) -> *mut c_void;
        fn SetClipboardData(format: u32, memory: *mut c_void) -> *mut c_void;
    }

    #[link(name = "shell32")]
    extern "system" {
        fn IsUserAnAdmin() -> i32;
    }

    const CF_UNICODETEXT: u32 = 13;

    pub fn is_user_an_admin() -> bool {
        // SAFETY: the call takes nothing.
        unsafe { IsUserAnAdmin() != 0 }
    }

    pub fn set_error_mode(mode: u32) -> u32 {
        // SAFETY: the call takes a plain number.
        unsafe { SetErrorMode(mode) }
    }

    /// Opens the clipboard. Only one program can have it open at a time and
    /// others (its history, remote desktop) read it right after a change,
    /// so a refusal is tried again for a while.
    fn open_clipboard() -> bool {
        for attempt in 0..50 {
            if attempt > 0 {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            // SAFETY: the call takes no window.
            if unsafe { OpenClipboard(std::ptr::null_mut()) } != 0 {
                return true;
            }
        }
        false
    }

    pub fn get_clipboard() -> String {
        // SAFETY: the memory belongs to the clipboard, which stays open
        // while it is read, within its size.
        unsafe {
            if !open_clipboard() {
                return String::new();
            }
            let mut text = String::new();
            let memory = GetClipboardData(CF_UNICODETEXT);
            if !memory.is_null() {
                let units = GlobalLock(memory).cast::<u16>();
                if !units.is_null() {
                    let units = std::slice::from_raw_parts(units, GlobalSize(memory) / 2);
                    let end = units.iter().position(|&c| c == 0).unwrap_or(units.len());
                    text = String::from_utf16_lossy(&units[..end]);
                    GlobalUnlock(memory);
                }
            }
            CloseClipboard();
            text
        }
    }

    pub fn set_clipboard(text: &str) {
        const GMEM_MOVEABLE: u32 = 2;
        let units = wide(text);
        // SAFETY: the new memory has the size of the text; after a
        // successful SetClipboardData it belongs to Windows.
        unsafe {
            if !open_clipboard() {
                return;
            }
            EmptyClipboard();
            let memory = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2);
            if !memory.is_null() {
                let place = GlobalLock(memory).cast::<u16>();
                if !place.is_null() {
                    std::ptr::copy_nonoverlapping(units.as_ptr(), place, units.len());
                    GlobalUnlock(memory);
                }
                if place.is_null() || SetClipboardData(CF_UNICODETEXT, memory).is_null() {
                    GlobalFree(memory);
                }
            }
            CloseClipboard();
        }
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn RegisterEventSourceW(server: *const u16, source: *const u16) -> *mut c_void;
        fn DeregisterEventSource(log: *mut c_void) -> i32;
        fn ReportEventW(
            log: *mut c_void,
            kind: u16,
            category: u16,
            id: u32,
            user: *const c_void,
            strings: u16,
            size: u32,
            text: *const *const u16,
            data: *const c_void,
        ) -> i32;
        fn RegOpenKeyExW(root: isize, key: *const u16, options: u32, access: u32, result: *mut isize) -> i32;
        fn RegCreateKeyExW(
            root: isize,
            key: *const u16,
            reserved: u32,
            class: *const u16,
            options: u32,
            access: u32,
            security: *const c_void,
            result: *mut isize,
            disposition: *mut u32,
        ) -> i32;
        fn RegQueryValueExW(key: isize, name: *const u16, reserved: *mut u32, kind: *mut u32, data: *mut u8, size: *mut u32) -> i32;
        fn RegSetValueExW(key: isize, name: *const u16, reserved: u32, kind: u32, data: *const u8, size: u32) -> i32;
        fn RegCloseKey(key: isize) -> i32;
    }

    const REG_SZ: u32 = 1;
    const REG_BINARY: u32 = 3;
    const REG_DWORD: u32 = 4;
    const REG_DWORD_BIG_ENDIAN: u32 = 5;
    const KEY_QUERY_VALUE: u32 = 1;
    const KEY_SET_VALUE: u32 = 2;

    static LOG: crate::threads::Table<Cell<*mut c_void>> =
        crate::threads::Table::new("event log", || Cell::new(std::ptr::null_mut()));

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn out_debug(_bytes: &[u8], line: &str) {
        // SAFETY: the text ends with a zero.
        unsafe { OutputDebugStringW(wide(line).as_ptr()) }
    }

    pub fn is_remote_session() -> bool {
        const SM_REMOTESESSION: i32 = 0x1000;
        // SAFETY: the call takes a plain number.
        unsafe { GetSystemMetrics(SM_REMOTESESSION) != 0 }
    }

    pub fn syslog_open(name: &str) -> bool {
        syslog_close();
        // SAFETY: the name ends with a zero.
        let log = unsafe { RegisterEventSourceW(std::ptr::null(), wide(name).as_ptr()) };
        LOG.with(|cell| cell.set(log));
        !log.is_null()
    }

    pub fn syslog_close() -> bool {
        let log = LOG.with(|cell| cell.replace(std::ptr::null_mut()));
        // SAFETY: the handle came from RegisterEventSourceW and is used no more.
        !log.is_null() && unsafe { DeregisterEventSource(log) != 0 }
    }

    pub fn syslog_message(line: &str, level: i64, id: i64) -> bool {
        let log = LOG.with(Cell::get);
        let kind = match level {
            1 | 2 => 1, // EVENTLOG_ERROR_TYPE
            3 => 2,     // EVENTLOG_WARNING_TYPE
            4 => 4,     // EVENTLOG_INFORMATION_TYPE
            _ => 8,     // EVENTLOG_AUDIT_SUCCESS
        };
        let line = wide(line);
        let texts = [line.as_ptr()];
        // SAFETY: one text that lives through the call.
        !log.is_null()
            && unsafe {
                ReportEventW(log, kind, 0, id as u32, std::ptr::null(), 1, 0, texts.as_ptr(), std::ptr::null()) != 0
            }
    }

    /// The numbers of xHarbour for the roots, or the handles of Windows.
    fn root(number: i64) -> isize {
        const CLASSES_ROOT: i64 = 0x8000_0000;
        let index = match number {
            0 | 4 => 2, // HKEY_LOCAL_MACHINE
            1 => 0,     // HKEY_CLASSES_ROOT
            2 => 1,     // HKEY_CURRENT_USER
            3 => 5,     // HKEY_CURRENT_CONFIG
            5 => 3,     // HKEY_USERS
            _ => number & 0xF,
        };
        // Windows extends the sign of these handles.
        (CLASSES_ROOT + index) as i32 as isize
    }

    pub fn registry_get(number: i64, key: &str, entry: &str) -> Option<Entry> {
        let mut handle = 0;
        // SAFETY: names end with zeros, the results are valid places.
        if unsafe { RegOpenKeyExW(root(number), wide(key).as_ptr(), 0, KEY_QUERY_VALUE, &mut handle) } != 0 {
            return None;
        }
        let name = wide(entry);
        let (mut kind, mut size) = (0, 0);
        // SAFETY: the first call asks for the size, the second fills a
        // buffer of that size; the key is open until the end.
        let data = unsafe {
            let mut result =
                RegQueryValueExW(handle, name.as_ptr(), std::ptr::null_mut(), &mut kind, std::ptr::null_mut(), &mut size);
            let mut data = vec![0u8; size as usize];
            if result == 0 && size > 0 {
                result =
                    RegQueryValueExW(handle, name.as_ptr(), std::ptr::null_mut(), &mut kind, data.as_mut_ptr(), &mut size);
            }
            RegCloseKey(handle);
            data.truncate(size as usize);
            (result == 0 && size > 0).then_some(data)
        }?;
        Some(match kind {
            REG_DWORD | REG_BINARY | REG_DWORD_BIG_ENDIAN => {
                let mut bytes = [0; 4];
                let count = data.len().min(4);
                bytes[..count].copy_from_slice(&data[..count]);
                Entry::Number(i64::from(if kind == REG_DWORD_BIG_ENDIAN {
                    u32::from_be_bytes(bytes)
                } else {
                    u32::from_le_bytes(bytes)
                }))
            }
            _ => {
                let units: Vec<u16> =
                    data.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).filter(|&c| c != 0).collect();
                Entry::Text(String::from_utf16_lossy(&units))
            }
        })
    }

    pub fn registry_set(number: i64, key: &str, entry: &str, value: &Entry) -> bool {
        let (mut handle, mut disposition) = (0, 0);
        let key = wide(key);
        // SAFETY: names end with zeros, the results are valid places.
        let opened = unsafe {
            RegCreateKeyExW(
                root(number),
                key.as_ptr(),
                0,
                std::ptr::null(),
                0,
                KEY_SET_VALUE,
                std::ptr::null(),
                &mut handle,
                &mut disposition,
            )
        };
        if opened != 0 {
            return false;
        }
        let (kind, data): (u32, Vec<u8>) = match value {
            Entry::Number(number) => (REG_DWORD, (*number as u32).to_le_bytes().to_vec()),
            Entry::Text(text) => (REG_SZ, wide(text).into_iter().flat_map(u16::to_le_bytes).collect()),
        };
        // SAFETY: the data has the given size; the key is closed once.
        unsafe {
            let result = RegSetValueExW(handle, wide(entry).as_ptr(), 0, kind, data.as_ptr(), data.len() as u32);
            RegCloseKey(handle);
            result == 0
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::cell::RefCell;
    use std::io::{IsTerminal, Write};

    pub enum Entry {
        #[allow(dead_code)]
        Text(String),
        #[allow(dead_code)]
        Number(i64),
    }

    static LOG: crate::threads::Table<RefCell<Option<String>>> =
        crate::threads::Table::new("event log", RefCell::default);
    /// A terminal has no clipboard to read, this one is of the program.
    static CLIPBOARD: crate::threads::Table<RefCell<String>> =
        crate::threads::Table::new("clipboard", RefCell::default);

    pub fn is_user_an_admin() -> bool {
        false
    }

    pub fn set_error_mode(_mode: u32) -> u32 {
        0
    }

    pub fn get_clipboard() -> String {
        CLIPBOARD.with(|text| text.borrow().clone())
    }

    pub fn set_clipboard(text: &str) {
        CLIPBOARD.with(|clipboard| text.clone_into(&mut clipboard.borrow_mut()));
    }

    pub fn out_debug(bytes: &[u8], _line: &str) {
        let mut out = std::io::stderr();
        if !out.is_terminal() {
            let _ = out.write_all(bytes).and_then(|()| out.write_all(b"\n"));
        }
    }

    pub fn is_remote_session() -> bool {
        false
    }

    pub fn syslog_open(name: &str) -> bool {
        LOG.with(|log| *log.borrow_mut() = Some(name.to_owned()));
        true
    }

    pub fn syslog_close() -> bool {
        LOG.with(|log| *log.borrow_mut() = None);
        true
    }

    /// Sends the line to the system log as `syslog()` of the C library.
    #[cfg(unix)]
    pub fn syslog_message(line: &str, level: i64, id: i64) -> bool {
        const USER: i64 = 1 << 3;
        let level = match level {
            1 => 2, // LOG_CRIT
            2 => 3, // LOG_ERR
            3 => 4, // LOG_WARNING
            4 => 6, // LOG_INFO
            _ => 7, // LOG_DEBUG
        };
        let name = LOG.with(|log| log.borrow().clone()).unwrap_or_default();
        let text = format!("<{}>{name}[{}]: [{id:X}]: {line}", USER | level, std::process::id());
        let sent = std::os::unix::net::UnixDatagram::unbound()
            .and_then(|socket| socket.send_to(text.as_bytes(), "/dev/log"));
        sent.is_ok()
    }

    #[cfg(not(unix))]
    pub fn syslog_message(_line: &str, _level: i64, _id: i64) -> bool {
        false
    }

    pub fn registry_get(_root: i64, _key: &str, _entry: &str) -> Option<Entry> {
        None
    }

    pub fn registry_set(_root: i64, _key: &str, _entry: &str, _value: &Entry) -> bool {
        false
    }
}
