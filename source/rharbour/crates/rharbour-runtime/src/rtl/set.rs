//! The SET system: Set() (`source/vm/set.c`). All specifiers of set.ch are
//! kept; some of them are not acted on yet (see `MoreSets`).

use crate::error::{gen, RtError};
use crate::value::Value;
use crate::{Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("SET", set),
    ("SETCANCEL", set_cancel),
    ("VERSION", version),
    ("OS", os),
    ("__SETCENTURY", set_century),
];

/// Specifiers from `include/set.ch`.
const SET_EXACT: i64 = 1;
const SET_FIXED: i64 = 2;
const SET_DECIMALS: i64 = 3;
const SET_DATEFORMAT: i64 = 4;
const SET_EPOCH: i64 = 5;
const SET_EXCLUSIVE: i64 = 8;
const SET_SOFTSEEK: i64 = 9;
const SET_UNIQUE: i64 = 10;
const SET_DELETED: i64 = 11;
const SET_MBLOCKSIZE: i64 = 41;
const SET_AUTOPEN: i64 = 45;
const SET_AUTORDER: i64 = 46;
const SET_MFILEEXT: i64 = 42;
const SET_DBFLOCKSCHEME: i64 = 108;
const SET_TIMEFORMAT: i64 = 207;
const SET_CANCEL: i64 = 12;
const SET_DEBUG: i64 = 13;
const SET_TYPEAHEAD: i64 = 14;
const SET_COLOR: i64 = 15;
const SET_CURSOR: i64 = 16;
const SET_CONSOLE: i64 = 17;
const SET_ALTERNATE: i64 = 18;
const SET_ALTFILE: i64 = 19;
const SET_DEVICE: i64 = 20;
const SET_EXTRA: i64 = 21;
const SET_EXTRAFILE: i64 = 22;
const SET_PRINTER: i64 = 23;
const SET_PRINTFILE: i64 = 24;
const SET_MARGIN: i64 = 25;
const SET_BELL: i64 = 26;
const SET_CONFIRM: i64 = 27;
const SET_ESCAPE: i64 = 28;
const SET_INSERT: i64 = 29;
const SET_EXIT: i64 = 30;
const SET_INTENSITY: i64 = 31;
const SET_SCOREBOARD: i64 = 32;
const SET_DELIMITERS: i64 = 33;
const SET_DELIMCHARS: i64 = 34;
const SET_WRAP: i64 = 35;
const SET_MESSAGE: i64 = 36;
const SET_MCENTER: i64 = 37;
const SET_SCROLLBREAK: i64 = 38;
const SET_EVENTMASK: i64 = 39;
const SET_VIDEOMODE: i64 = 40;
const SET_EOF: i64 = 105;
const SET_PATH: i64 = 6;
const SET_DEFAULT: i64 = 7;
const SET_STRICTREAD: i64 = 43;
const SET_OPTIMIZE: i64 = 44;
const SET_AUTOSHARE: i64 = 47;
const SET_LANGUAGE: i64 = 100;
const SET_IDLEREPEAT: i64 = 101;
const SET_FILECASE: i64 = 102;
const SET_DIRCASE: i64 = 103;
const SET_DIRSEPARATOR: i64 = 104;
const SET_HARDCOMMIT: i64 = 106;
const SET_FORCEOPT: i64 = 107;
const SET_DEFEXTENSIONS: i64 = 109;
const SET_EOL: i64 = 110;
const SET_TRIMFILENAME: i64 = 111;
const SET_CODEPAGE: i64 = 112;
const SET_OSCODEPAGE: i64 = 113;
const SET_BACKGROUNDTASKS: i64 = 200;
const SET_BACKGROUNDTICK: i64 = 201;
const SET_ERRORLOG: i64 = 202;
const SET_ERRORLOOP: i64 = 203;
const SET_MACROBLOCKVARS: i64 = 204;
const SET_OUTPUTSAFETY: i64 = 205;
const SET_PRINTERJOB: i64 = 206;
const SET_TRACE: i64 = 208;
const SET_TRACEFILE: i64 = 209;
const SET_TRACESTACK: i64 = 210;
const SET_WORKAREAS_SHARED: i64 = 211;

/// `set_logical()`: a logical, or a string starting with "ON" / "OFF".
fn logical(value: &Value, default: bool) -> bool {
    match value {
        Value::Logical(v) => *v,
        Value::String(s, _) => {
            let upper: Vec<u8> = s.iter().take(3).map(u8::to_ascii_uppercase).collect();
            if upper.starts_with(b"ON") {
                true
            } else if upper.starts_with(b"OFF") {
                false
            } else {
                default
            }
        }
        _ => default,
    }
}

/// Set( nSpecifier, [xNewValue] ) returns the old value.
/// SetCancel( [lNew] ): only a logical value changes the setting.
fn set_cancel(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let mut call = vec![Value::int_const(SET_CANCEL)];
    call.extend(args.first().filter(|v| matches!(v, Value::Logical(_))).cloned());
    set(ctx, &call)
}

fn version(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string(concat!("rHarbour ", env!("CARGO_PKG_VERSION")).as_bytes()))
}

/// Os(): the name and version of the operating system.
fn os(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string(crate::disk::platform()))
}

fn set(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let specifier = args
        .first()
        .filter(|v| v.is_numeric())
        .and_then(Value::as_f64)
        .map_or(0, |n| n as i64);
    let new = args.get(1);
    if let Some(value) = set_term(ctx, specifier, args)? {
        return Ok(value);
    }
    if let Some(value) = set_more(ctx, specifier, args)? {
        return Ok(value);
    }
    let settings = &mut *ctx.settings;
    Ok(match specifier {
        SET_EXACT => {
            let old = settings.exact;
            if let Some(v) = new {
                settings.exact = logical(v, old);
            }
            Value::Logical(old)
        }
        SET_EXCLUSIVE => {
            let old = settings.exclusive;
            if let Some(v) = new {
                settings.exclusive = logical(v, old);
            }
            Value::Logical(old)
        }
        SET_SOFTSEEK => {
            let old = settings.softseek;
            if let Some(v) = new {
                settings.softseek = logical(v, old);
            }
            Value::Logical(old)
        }
        SET_UNIQUE => {
            let old = settings.unique;
            if let Some(v) = new {
                settings.unique = logical(v, old);
            }
            Value::Logical(old)
        }
        SET_DELETED => {
            let old = settings.deleted;
            if let Some(v) = new {
                settings.deleted = logical(v, old);
            }
            Value::Logical(old)
        }
        SET_FIXED => {
            let old = settings.fixed;
            if let Some(v) = new {
                settings.fixed = logical(v, old);
            }
            Value::Logical(old)
        }
        SET_DECIMALS => {
            let old = settings.decimals;
            if let Some(n) = new.filter(|v| v.is_numeric()).and_then(Value::as_f64) {
                let n = n as i64;
                if n < 0 {
                    return Err(RtError::arg(2020, "SET", &args[..2]));
                }
                settings.decimals = n.min(i64::from(u16::MAX)) as u16;
            }
            Value::int_push(i64::from(old))
        }
        SET_DATEFORMAT => {
            let old = Value::string(&settings.date_format);
            match new {
                Some(Value::String(s, _)) => set_date_format(settings, s.to_vec()),
                Some(Value::Nil) => set_date_format(settings, Vec::new()),
                _ => {}
            }
            old
        }
        SET_TIMEFORMAT => {
            let old = Value::string(&settings.time_format);
            if let Some(Value::String(s, _)) = new {
                settings.time_format = s.to_vec();
            }
            old
        }
        SET_AUTOPEN => {
            let old = settings.autopen;
            if let Some(v) = new {
                settings.autopen = logical(v, old);
            }
            Value::Logical(old)
        }
        SET_AUTORDER => {
            let old = settings.autorder;
            if let Some(n) = new.and_then(Value::param_num) {
                let n = n as i64 as i32;
                if n < 0 {
                    return Err(RtError::base(gen::ARG, 2020, "SET", &args[..2]));
                }
                settings.autorder = i64::from(n);
            }
            Value::int_push(old)
        }
        SET_MBLOCKSIZE => {
            let old = settings.memo_block_size;
            if let Some(n) = new.and_then(Value::param_num) {
                // `set_number()`: hb_itemGetNI() of a numeric value.
                let n = n as i64 as i32;
                if n < 0 {
                    return Err(RtError::base(gen::ARG, 2020, "SET", &args[..2]));
                }
                settings.memo_block_size = i64::from(n);
            }
            Value::int_push(old)
        }
        SET_DBFLOCKSCHEME => {
            let old = settings.dbf_lock_scheme;
            if let Some(n) = new.and_then(Value::param_num) {
                let n = n as i64 as i32;
                if n < 0 {
                    return Err(RtError::base(gen::ARG, 2020, "SET", &args[..2]));
                }
                settings.dbf_lock_scheme = i64::from(n);
            }
            Value::int_push(old)
        }
        SET_MFILEEXT => {
            let old = Value::string(&settings.memo_ext);
            match new {
                Some(Value::String(s, _)) => settings.memo_ext = s.to_vec(),
                Some(Value::Nil) => settings.memo_ext.clear(),
                _ => {}
            }
            old
        }
        SET_EPOCH => {
            let old = settings.epoch;
            if let Some(n) = new.and_then(Value::as_f64) {
                let n = n as i32;
                if n < 0 {
                    return Err(RtError::base(gen::ARG, 2020, "SET", &args[..2]));
                }
                settings.epoch = n;
            }
            Value::int_put(i64::from(old))
        }
        _ => Value::Nil,
    })
}

/// `set_string()`: a string replaces the value, NIL empties it.
fn string(slot: &mut Vec<u8>, new: Option<&Value>) -> Value {
    let old = Value::string(slot.clone());
    match new {
        Some(Value::String(s, _)) => *slot = s.to_vec(),
        Some(Value::Nil) => slot.clear(),
        _ => {}
    }
    old
}

/// `HB_SET_FILECASE` and `HB_SET_DIRCASE`: a number or LOWER, UPPER,
/// MIXED.
fn case(slot: &mut i64, args: &[Value]) -> Result<Value, RtError> {
    if let Some(Value::String(s, _)) = args.get(1) {
        let old = Value::int_push(*slot);
        match s.trim_ascii().to_ascii_uppercase().as_slice() {
            b"LOWER" => *slot = 1,
            b"UPPER" => *slot = 2,
            b"MIXED" => *slot = 0,
            _ => return Err(RtError::base(gen::ARG, 2020, "SET", &args[..2])),
        }
        return Ok(old);
    }
    number(slot, args)
}

/// The paths, the switches of Clipper 5.3 and the extensions of Harbour
/// and xHarbour; `None` for the others.
fn set_more(ctx: &mut Ctx<'_>, specifier: i64, args: &[Value]) -> Result<Option<Value>, RtError> {
    let new = args.get(1);
    let more = &mut ctx.settings.more;
    Ok(Some(match specifier {
        SET_DEFAULT => {
            let mut dir = crate::fs::default_dir();
            let old = string(&mut dir, new);
            crate::fs::set_default_dir(&dir);
            old
        }
        SET_PATH => {
            let old = Value::string(ctx.settings.search_path.clone());
            string(&mut ctx.settings.search_path, new);
            crate::fs::set_search_path(&ctx.settings.search_path);
            old
        }
        SET_STRICTREAD => flag(&mut more.strict_read, new),
        SET_OPTIMIZE => flag(&mut more.optimize, new),
        SET_AUTOSHARE => number(&mut more.autoshare, args)?,
        SET_IDLEREPEAT => flag(&mut more.idle_repeat, new),
        SET_FILECASE => case(&mut more.file_case, args)?,
        SET_DIRCASE => case(&mut more.dir_case, args)?,
        SET_DIRSEPARATOR => {
            let old = Value::string(vec![more.dir_separator]);
            if let Some(Value::String(s, _)) = new {
                if let Some(c) = s.first() {
                    more.dir_separator = *c;
                }
            }
            old
        }
        SET_HARDCOMMIT => flag(&mut more.hard_commit, new),
        SET_FORCEOPT => flag(&mut more.force_opt, new),
        SET_DEFEXTENSIONS => flag(&mut more.def_extensions, new),
        SET_EOL => string(&mut more.eol, new),
        SET_TRIMFILENAME => flag(&mut more.trim_file_name, new),
        SET_OSCODEPAGE => string(&mut more.os_codepage, new),
        SET_BACKGROUNDTASKS => flag(&mut more.background_tasks, new),
        SET_BACKGROUNDTICK => {
            let old = number(&mut more.background_tick, args)?;
            if more.background_tick == 0 {
                more.background_tick = 1000;
            }
            old
        }
        SET_ERRORLOG => {
            // xHarbour returns { cFile, lAppend }.
            let old = [
                Value::string(more.error_log.clone()),
                Value::Logical(more.error_log_append),
            ];
            if let Some(Value::String(s, _)) = new {
                more.error_log = s.to_vec();
                if let Some(Value::Logical(append)) = args.get(2) {
                    more.error_log_append = *append;
                }
            }
            ctx.heap.array(old.to_vec())
        }
        SET_ERRORLOOP => {
            let old = Value::int_push(more.error_loop);
            if let Some(n) = new.and_then(Value::param_num) {
                let n = n as i64;
                if n < 0 {
                    return Err(RtError::base(gen::ARG, 2020, "SET", &args[..2]));
                }
                more.error_loop = if n == 0 { 8 } else { n };
            }
            old
        }
        SET_MACROBLOCKVARS => flag(&mut more.macro_block_vars, new),
        SET_OUTPUTSAFETY => flag(&mut more.output_safety, new),
        SET_PRINTERJOB => {
            let old = more.printer_job.clone().map_or(Value::Nil, Value::string);
            if let Some(Value::String(s, _)) = new {
                more.printer_job = Some(s.to_vec()).filter(|s| !s.is_empty());
            }
            old
        }
        SET_TRACE => flag(&mut more.trace, new),
        SET_TRACEFILE => {
            let old = Value::string(more.trace_file.clone());
            if let Some(Value::String(s, _)) = new {
                if !s.is_empty() {
                    more.trace_file = s.to_vec();
                }
            }
            old
        }
        SET_TRACESTACK => {
            if let Some(Value::String(s, _)) = new {
                let old = Value::int_push(more.trace_stack);
                match s.trim_ascii().to_ascii_uppercase().as_slice() {
                    b"NONE" => more.trace_stack = 0,
                    b"CURRENT" => more.trace_stack = 1,
                    b"ALL" => more.trace_stack = 2,
                    _ => {}
                }
                old
            } else {
                number(&mut more.trace_stack, args)?
            }
        }
        SET_WORKAREAS_SHARED => flag(&mut more.workareas_shared, new),
        SET_LANGUAGE => {
            let shifted: Vec<Value> = args.iter().skip(1).take(1).cloned().collect();
            super::cdp::lang_select(ctx, &shifted)?
        }
        SET_CODEPAGE => {
            let shifted: Vec<Value> = args.iter().skip(1).take(1).cloned().collect();
            super::cdp::cdp_select(ctx, &shifted)?
        }
        _ => return Ok(None),
    }))
}

/// A logical SET of the terminal: returns the old value, takes a new one.
fn flag(slot: &mut bool, new: Option<&Value>) -> Value {
    let old = *slot;
    if let Some(v) = new {
        *slot = logical(v, old);
    }
    Value::Logical(old)
}

/// A numeric SET that must not be negative (`set_number()`, error 2020).
fn number(slot: &mut i64, args: &[Value]) -> Result<Value, RtError> {
    let old = *slot;
    if let Some(n) = args.get(1).and_then(Value::param_num) {
        let n = i64::from(n as i64 as i32);
        if n < 0 {
            return Err(RtError::base(gen::ARG, 2020, "SET", &args[..2]));
        }
        *slot = n;
    }
    Ok(Value::int_push(old))
}

/// The SETs of the console and the keyboard; `None` for the others.
fn set_term(ctx: &mut Ctx<'_>, specifier: i64, args: &[Value]) -> Result<Option<Value>, RtError> {
    let new = args.get(1);
    let term = &mut ctx.settings.term;
    Ok(Some(match specifier {
        SET_CANCEL => flag(&mut term.cancel, new),
        SET_DEBUG => flag(&mut term.debug, new),
        SET_CONSOLE => flag(&mut term.console, new),
        SET_ALTERNATE => flag(&mut term.alternate, new),
        SET_EXTRA => flag(&mut term.extra, new),
        SET_PRINTER => {
            let old = flag(&mut term.printer, new);
            if new.is_some() {
                if ctx.settings.term.printer {
                    printer_start(ctx)?;
                } else {
                    printer_stop(ctx);
                }
            }
            old
        }
        SET_BELL => flag(&mut term.bell, new),
        SET_CONFIRM => flag(&mut term.confirm, new),
        SET_ESCAPE => flag(&mut term.escape, new),
        SET_INSERT => flag(&mut term.insert, new),
        SET_EXIT => flag(&mut term.exit, new),
        SET_INTENSITY => flag(&mut term.intensity, new),
        SET_SCOREBOARD => flag(&mut term.scoreboard, new),
        SET_DELIMITERS => flag(&mut term.delimiters, new),
        SET_WRAP => flag(&mut term.wrap, new),
        SET_MCENTER => flag(&mut term.mcenter, new),
        SET_SCROLLBREAK => flag(&mut term.scrollbreak, new),
        SET_EOF => flag(&mut term.eof, new),
        SET_MARGIN => number(&mut term.margin, args)?,
        SET_MESSAGE => number(&mut term.message, args)?,
        SET_VIDEOMODE => number(&mut term.video_mode, args)?,
        SET_EVENTMASK => {
            let old = term.event_mask;
            if let Some(n) = new.and_then(Value::param_num) {
                term.event_mask = n as i64;
            }
            Value::int_push(old)
        }
        SET_TYPEAHEAD => {
            let old = term.typeahead;
            if let Some(n) = new.and_then(Value::param_num) {
                let n = n as i64 as i32;
                term.typeahead = match n {
                    0 => 0,
                    1..=15 | i32::MIN..=-1 => 16,
                    n if n > 4096 => 4096,
                    n => i64::from(n),
                };
                let size = term.typeahead;
                ctx.gt.keys.reset(size);
            }
            Value::int_push(old)
        }
        SET_DELIMCHARS => {
            let old = Value::string(&term.delim_chars);
            if let Some(Value::String(s, _)) = new {
                term.delim_chars = s.to_vec();
            }
            old
        }
        SET_DEVICE => {
            let old = Value::string(&term.device);
            if let Some(Value::String(s, _)) = new {
                term.device = s.to_vec();
                if device_is_printer(ctx) {
                    printer_start(ctx)?;
                } else {
                    printer_stop(ctx);
                }
            }
            old
        }
        SET_COLOR => {
            let color: Vec<Value> = match new {
                Some(v @ Value::String(..)) => vec![v.clone()],
                _ => Vec::new(),
            };
            super::console::set_color(ctx, &color)?
        }
        SET_CURSOR => {
            let style: Vec<Value> = new.filter(|v| v.is_numeric()).cloned().into_iter().collect();
            super::console::set_cursor(ctx, &style)?
        }
        SET_ALTFILE | SET_EXTRAFILE => return set_file(ctx, specifier, args).map(Some),
        SET_PRINTFILE => return set_print_file(ctx, args).map(Some),
        _ => return Ok(None),
    }))
}

/// SET ALTERNATE TO and SET EXTRA TO: closes the old file and creates (or
/// with `lAdditive` appends to) the new one, `.txt` (`.prn` for EXTRA) by
/// default (`open_handle()`).
fn set_file(ctx: &mut Ctx<'_>, specifier: i64, args: &[Value]) -> Result<Value, RtError> {
    let alternate = specifier == SET_ALTFILE;
    let term = &mut ctx.settings.term;
    let slot = if alternate { &mut term.alt_file } else { &mut term.extra_file };
    let old = Value::string(slot.as_deref().unwrap_or_default());
    if args.len() < 2 {
        return Ok(old);
    }
    match &args[1] {
        Value::Nil => *slot = None,
        Value::String(s, _) => *slot = Some(s.to_vec()),
        _ => {}
    }
    let name = slot.clone();
    let eof = term.eof;
    let additive = args.get(2).is_some_and(|v| logical(v, false));
    let handle = if alternate { &mut ctx.gt.alt_file } else { &mut ctx.gt.extra_file };
    if let Some(mut file) = handle.take() {
        use std::io::Write;
        if eof {
            let _ = file.write_all(b"\x1A");
        }
    }
    let Some(name) = name.filter(|n| !n.is_empty()) else {
        return Ok(old);
    };
    // `open_handle()`: the extension when the name has none, the SET
    // DEFAULT directory when it has no directory.
    let def_extensions = ctx.settings.more.def_extensions;
    let mut path = String::from_utf8_lossy(&crate::fs::with_default_dir(&name)).into_owned();
    if def_extensions && std::path::Path::new(&path).extension().is_none() {
        path.push_str(if alternate { ".txt" } else { ".prn" });
    }
    match open_text(&path, additive) {
        Ok(file) => {
            *handle = Some(file);
            Ok(old)
        }
        Err(e) => {
            let mut error = RtError::base(gen::CREATE, if alternate { 2013 } else { 2015 }, "", &[])
                .with_flags(crate::error::flags::CAN_DEFAULT)
                .with_result(old);
            error.subsystem = "TERM";
            error.file_name = path.into_boxed_str();
            error.os_code = e.raw_os_error().unwrap_or(0) as u32;
            Err(error)
        }
    }
}

/// SET DEVICE TO PRINTER is in effect.
pub(crate) fn device_is_printer(ctx: &Ctx<'_>) -> bool {
    ctx.settings.term.device.eq_ignore_ascii_case(b"PRINTER")
}

/// The name of the printer device.
fn print_file_name(ctx: &Ctx<'_>) -> String {
    match &ctx.settings.term.print_file {
        Some(name) => String::from_utf8_lossy(name).into_owned(),
        None => crate::printer::DEFAULT_NAME.to_string(),
    }
}

/// Error 2014 of a printer device that cannot be opened.
fn printer_error(path: &str, e: &std::io::Error) -> RtError {
    let mut error = RtError::base(gen::CREATE, 2014, "", &[]).with_flags(crate::error::flags::CAN_DEFAULT);
    error.subsystem = "TERM";
    error.file_name = path.into();
    error.os_code = e.raw_os_error().unwrap_or(0) as u32;
    error
}

/// Opens the default printer device if needed (`hb_set_SetPrinterStart()`);
/// .F. when no device is open.
pub(crate) fn printer_start(ctx: &mut Ctx<'_>) -> Result<bool, RtError> {
    if ctx.gt.printer.is_open() {
        return Ok(true);
    }
    if ctx.gt.printer.not_default {
        return Ok(false);
    }
    let name = print_file_name(ctx);
    match ctx.gt.printer.open(&name, false) {
        Ok(()) => Ok(true),
        Err(e) => Err(printer_error(&name, &e)),
    }
}

/// Closes the default printer device when neither SET PRINTER nor SET
/// DEVICE use it (`hb_set_SetPrinterStop()`).
pub(crate) fn printer_stop(ctx: &mut Ctx<'_>) {
    if ctx.gt.printer.is_open()
        && !ctx.gt.printer.not_default
        && !ctx.settings.term.printer
        && !device_is_printer(ctx)
    {
        ctx.gt.printer.close();
    }
}

/// SET PRINTER TO [file [ADDITIVE]]: closes the old device and opens the
/// new one; an empty name returns to the default device.
fn set_print_file(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let old = Value::string(print_file_name(ctx));
    let Some(Value::String(name, _)) = args.get(1) else {
        return Ok(old);
    };
    let additive = args.get(2).is_some_and(|v| logical(v, false));
    ctx.gt.printer.close();
    if name.is_empty() {
        ctx.settings.term.print_file = None;
        ctx.gt.printer.not_default = false;
        return Ok(old);
    }
    ctx.settings.term.print_file = Some(name.to_vec());
    ctx.gt.printer.not_default = true;
    let path = String::from_utf8_lossy(name).into_owned();
    match ctx.gt.printer.open(&path, additive) {
        Ok(()) => Ok(old),
        Err(e) => Err(printer_error(&path, &e).with_result(old)),
    }
}

/// Opens a text file for writing; appending writes over a final Chr(26).
fn open_text(path: &str, additive: bool) -> std::io::Result<std::fs::File> {
    use std::io::{Read, Seek, SeekFrom};
    if additive {
        if let Ok(mut file) = std::fs::OpenOptions::new().read(true).write(true).open(path) {
            let mut last = [0u8; 1];
            if file.seek(SeekFrom::End(-1)).is_ok() && file.read_exact(&mut last).is_ok() && last[0] == 0x1A {
                file.seek(SeekFrom::End(-1))?;
            } else {
                file.seek(SeekFrom::End(0))?;
            }
            return Ok(file);
        }
    }
    std::fs::File::create(path)
}

/// A new SET DATE FORMAT also sets CENTURY when its first run of `Y`
/// letters has at least four of them.
fn set_date_format(settings: &mut crate::Settings, format: Vec<u8>) {
    let years = format
        .iter()
        .skip_while(|b| !matches!(b, b'Y' | b'y'))
        .take_while(|b| matches!(b, b'Y' | b'y'))
        .count();
    settings.century = years >= 4;
    settings.date_format = format;
}

/// __SetCentury( [lOnOff | cOnOff] ) returns the old setting. Switching
/// it rewrites the year of the date format to two or four digits and, as
/// in xHarbour, turns the whole format to upper case.
fn set_century(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let settings = &mut *ctx.settings;
    let old = settings.century;
    let Some(value) = args.first() else {
        return Ok(Value::Logical(old));
    };
    let new = logical(value, old);
    settings.century = new;
    if new != old {
        let format: Vec<u8> = settings
            .date_format
            .iter()
            .map(u8::to_ascii_uppercase)
            .collect();
        let start = format.iter().position(|&b| b == b'Y');
        let (start, stop) = match start {
            None => (0, 0),
            Some(start) => {
                let stop = format[start..]
                    .iter()
                    .position(|&b| b != b'Y')
                    .map_or(format.len(), |p| start + p);
                (start, stop)
            }
        };
        let mut result = format[..start].to_vec();
        result.extend_from_slice(if new { b"YYYY" } else { b"YY" });
        result.extend_from_slice(&format[stop..]);
        settings.date_format = result;
    }
    Ok(Value::Logical(old))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Heap, Settings};

    #[test]
    fn set_returns_old_value_and_changes_settings() {
        let mut settings = Settings::default();
        let mut heap = Heap::new();
        let mut out = Vec::new();
        let mut ctx = Ctx {
            settings: &mut settings,
            heap: &mut heap,
            out: &mut out,
            refs: &[],
            files: &mut crate::fs::Files::default(),
            gt: &mut crate::gt::Gt::default(),
        };
        let r = set(&mut ctx, &[Value::int_const(1), Value::string("on")]).unwrap();
        assert_eq!(r, Value::Logical(false));
        assert!(ctx.settings.exact);
        let r = set(&mut ctx, &[Value::int_const(1), Value::string("x")]).unwrap();
        assert_eq!(r, Value::Logical(true));
        assert!(ctx.settings.exact);
        set(&mut ctx, &[Value::int_const(3), Value::int_const(4)]).unwrap();
        assert_eq!(ctx.settings.decimals, 4);
        assert!(set(&mut ctx, &[Value::int_const(3), Value::int_const(-1)]).is_err());
        assert_eq!(set(&mut ctx, &[Value::int_const(99)]).unwrap(), Value::Nil);
    }
}
