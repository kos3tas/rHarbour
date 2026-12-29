//! Files, directories and drives of CT: `source/ct/files.c`, `disk.c`,
//! `diskutil.prg`, `fcopy.prg` and `ctnet.c` of xHarbour.
//!
//! xHarbour implements the search functions (FileSeek(), FileAttr(),
//! FileSize(), FileDate(), FileTime()) separately for each system, and on
//! Unix FileSeek() finds nothing. rHarbour behaves everywhere as xHarbour
//! does on Windows: a search lists every entry of the mask, and the
//! functions without a name report the entry FileSeek() found last.

use super::{date_of, int, logical, num, text, State};
use crate::error::RtError;
use crate::fs::{self, fa, Found};
use crate::value::Value;
use crate::{Builtin, Ctx};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("DELETEFILE", deletefile),
    ("DIRMAKE", dirmake),
    ("DIRNAME", dirname),
    ("DRIVETYPE", drivetype),
    ("FILEMOVE", filemove),
    ("RENAMEFILE", filemove),
    ("NUMDISKL", numdiskl),
    ("NETDISK", netdisk),
    ("NETWORK", network),
    ("PRINTREADY", printready),
    ("ISPRINTER", isprinter),
    ("HB_ISPRINTER", isprinter),
    ("FILESEEK", fileseek),
    ("FILEATTR", fileattr),
    ("SETFATTR", setfattr),
    ("FILESIZE", filesize),
    ("FILEDATE", filedate),
    ("FILETIME", filetime),
    ("SETFDATI", setfdati),
    ("FILEDELETE", filedelete),
    ("FILECOPY", filecopy),
    ("FILECOPEN", filecopen),
    ("FILECCONT", fileccont),
    ("FILECCLOSE", filecclose),
    ("FILEAPPEND", fileappend),
    ("FILECDATI", filecdati),
    ("SETFCREATE", set_fcreate),
    ("CSETSAFETY", cset_safety),
    ("STRFILE", str_file),
    ("FILESTR", file_str),
    ("SCREENFILE", screen_file),
    ("FILESCREEN", file_screen),
    ("FILESMAX", files_max),
    ("TRUENAME", true_name),
    ("VOLUME", volume),
    ("GETVOLINFO", get_vol_info),
    ("VOLSERIAL", vol_serial),
];

/// State of the file functions between calls.
#[derive(Clone, Debug, Default)]
pub(crate) struct FileState {
    /// Entries of the last FileSeek() not returned yet, the next one last.
    seek: Vec<Found>,
    /// The entry FileSeek() returned last.
    last: Option<Found>,
    /// The source of FileCopy() that did not fit on the target, and the
    /// bytes already copied (`FileCOpen()`).
    open_source: Option<(PathBuf, u64)>,
    /// `FileCDati( .F. )`: FileCopy() leaves the target with the time of
    /// the copy.
    copy_keeps_now: bool,
    /// `SetFCreate()`: attributes of the files that StrFile() makes,
    /// `FA_NORMAL` until it is called.
    create_attr: Option<u32>,
    /// `CSetSafety( .T. )`: StrFile() and ScreenFile() do not replace a
    /// file.
    safety: bool,
}

/// Block size of the copy functions (`F_BLOCK` of fcopy.prg).
const BLOCK: usize = 512;

/// `FA_NORMAL` of `ctdisk.ch`: a file without other attributes.
const NORMAL: u32 = 128;

fn path(ctx: &Ctx<'_>, name: &[u8]) -> PathBuf {
    fs::os_path(name, ctx.settings.codepage)
}

fn state<'a>(ctx: &'a mut Ctx<'_>) -> &'a mut State {
    &mut ctx.settings.ct
}

/// `-hb_fsOsError()`: the negative error code of the system (Windows
/// error codes there, `errno` on Unix).
fn os_error(error: &std::io::Error) -> i64 {
    match error.raw_os_error() {
        Some(code) => -i64::from(code),
        None => -i64::from(fs::dos_error(error)),
    }
}

fn result_code(result: std::io::Result<()>) -> Value {
    int(match result {
        Ok(()) => 0,
        Err(e) => os_error(&e),
    })
}

/// DeleteFile( cFile ): 0 or the negative system error.
fn deletefile(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let name = path(ctx, text(args, 0).unwrap_or(b""));
    Ok(result_code(std::fs::remove_file(name)))
}

/// DirMake( cDir ): 0 or the negative system error.
fn dirmake(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let name = path(ctx, text(args, 0).unwrap_or(b""));
    Ok(result_code(std::fs::create_dir(name)))
}

/// FileMove( cOld, cNew ) and RenameFile(): 0 or the negative system
/// error. As FRename() does, it keeps an existing target on Windows.
fn filemove(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let old = path(ctx, text(args, 0).unwrap_or(b""));
    let new = path(ctx, text(args, 1).unwrap_or(b""));
    let result = if cfg!(windows) && new.exists() {
        Err(std::io::Error::from_raw_os_error(183))
    } else {
        std::fs::rename(old, new)
    };
    Ok(result_code(result))
}

/// DirName( [cDrive] ): the current directory with a leading delimiter
/// and without the drive.
fn dirname(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let drive = text(args, 0)
        .and_then(|d| d.first().copied())
        .filter(u8::is_ascii_alphabetic);
    let dir = match drive {
        Some(letter) if cfg!(windows) => super::super::files::drive_dir(letter),
        _ => fs::current_dir(),
    }
    .unwrap_or_default();
    let mut name = std::path::MAIN_SEPARATOR_STR.as_bytes().to_vec();
    name.extend(fs::name_bytes(&dir, ctx.settings.codepage));
    Ok(Value::string(name))
}

/// `"X:\"` of a drive argument, as DriveType() completes it.
fn drive_root(arg: &[u8]) -> String {
    let mut root = String::from_utf8_lossy(arg).into_owned();
    if !root.contains(':') {
        root.push(':');
    }
    if !root.contains('\\') {
        root.push('\\');
    }
    root
}

/// DriveType( cDrive ): 0 RAM disk, 2 removable, 3 fixed, 4 CD-ROM, 5
/// network, 9 unknown.
fn drivetype(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(int(crate::disk::drive_type(&drive_root(text(args, 0).unwrap_or(b"")))))
}

/// NumDiskL(): the number of drive letters (26 on Windows, 1 elsewhere).
fn numdiskl(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(int(if cfg!(windows) { 26 } else { 1 }))
}

/// NetDisk( cDrive ): whether the drive is redirected to the network.
fn netdisk(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let letter = text(args, 0).and_then(|d| d.first().copied()).unwrap_or(0);
    let device = format!("{}:", letter as char);
    Ok(Value::Logical(letter != 0 && crate::disk::net_shared(&device)))
}

/// Network(): whether a network is installed (Windows only).
fn network(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(crate::disk::network()))
}

/// PrintReady( [nPort] ): whether the printer on LPTn (LPT1 by default)
/// is ready, as Harbour tells it; xHarbour gives .F. outside of DOS. On
/// Unix the port is `/dev/lp<n-1>`.
fn printready(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let port = num(args, 0).map_or(1, |n| n as i64);
    let device = if cfg!(windows) {
        format!("LPT{port}")
    } else {
        format!("/dev/lp{}", port - 1)
    };
    Ok(Value::Logical(port >= 1 && crate::printer::port_ready(&device)))
}

/// IsPrinter( [cPrinter] ): whether the printer or port ("LPT1" by
/// default) is ready.
fn isprinter(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let name = text(args, 0).map_or_else(
        || "LPT1".to_string(),
        |t| String::from_utf8_lossy(&crate::codepage::to_utf8(ctx.settings.codepage, t)).into_owned(),
    );
    Ok(Value::Logical(crate::printer::port_ready(&name)))
}

/// The first entry that matches `mask`.
fn first(ctx: &Ctx<'_>, mask: &[u8]) -> Option<Found> {
    fs::find(mask, ctx.settings.codepage).ok()?.into_iter().next()
}

/// FileSeek( cMask ): the name of the first entry; FileSeek() without
/// arguments: the name of the next one; "" when there is none.
fn fileseek(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let page = ctx.settings.codepage;
    if !args.is_empty() {
        let mask = text(args, 0).unwrap_or(b"");
        let mut found = if mask.is_empty() {
            Vec::new()
        } else {
            fs::find(mask, page).unwrap_or_default()
        };
        found.reverse();
        state(ctx).files.seek = found;
    }
    let files = &mut state(ctx).files;
    match files.seek.pop() {
        Some(entry) => {
            let name = fs::name_bytes(&entry.name, page);
            files.last = Some(entry);
            Ok(Value::string(name))
        }
        None => Ok(Value::string("")),
    }
}

/// FileAttr( [cFile] ): the attributes of the file (no wildcards), -1 if
/// it does not exist; without a name those of the last FileSeek().
fn fileattr(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let attr = match text(args, 0) {
        Some(name) => {
            let name = path(ctx, name);
            fs::describe(&name, name.clone().into_os_string()).map_or(-1, |e| i64::from(e.attr))
        }
        None => state(ctx).files.last.as_ref().map_or(0, |e| i64::from(e.attr)),
    };
    Ok(int(attr))
}

/// SetFAttr( cFile, [nAttr] ): 0, or -2, -3 or -5 after an error; -1
/// outside of Windows.
fn setfattr(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let name = path(ctx, text(args, 0).unwrap_or(b""));
    let attr = num(args, 1).map_or(0, |n| n as i64 as u32);
    Ok(crate::disk::set_attributes(&name, attr).map_or(Value::Nil, int))
}

/// FileSize( [cFile], [nAttr] ): the size of the first entry of the mask,
/// -1 if there is none or if it has none of the attributes archive and
/// those of `nAttr` (read only, hidden, system by default).
fn filesize(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if args.is_empty() {
        let size = state(ctx).files.last.as_ref().map_or(0, |e| e.size as i64);
        return Ok(int(size));
    }
    let attr = num(args, 1).map_or(63, |n| n as i64 as u32);
    let wanted = fa::ARCHIVE | (attr & (fa::READONLY | fa::HIDDEN | fa::SYSTEM));
    let size = match first(ctx, text(args, 0).unwrap_or(b"")) {
        Some(entry) if entry.attr & wanted != 0 => entry.size as i64,
        _ => -1,
    };
    Ok(int(size))
}

fn entry_date(entry: Option<&Found>) -> Value {
    Value::Date(entry.map_or(0, |e| {
        let (y, m, d) = e.date;
        crate::date::encode(y, m, d)
    }))
}

/// FileDate( [cFile] ): the date of the first entry of the mask; an empty
/// date if there is none.
fn filedate(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if args.is_empty() {
        return Ok(entry_date(state(ctx).files.last.as_ref()));
    }
    Ok(entry_date(first(ctx, text(args, 0).unwrap_or(b"")).as_ref()))
}

/// FileTime( [cFile] ): `hh:mm:ss` of the first entry of the mask; "" if
/// there is none.
fn filetime(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let entry = if args.is_empty() {
        state(ctx).files.last.clone()
    } else {
        first(ctx, text(args, 0).unwrap_or(b""))
    };
    Ok(Value::string(entry.map_or(String::new(), |e| e.time_text())))
}

/// Sets the modification time of a file; `None` parts are now.
fn set_file_time(file: &Path, julian: Option<i32>, secs: Option<i64>) -> bool {
    let (y, m, d, millis) = crate::clock::local_now();
    let (y, m, d) = match julian {
        Some(j) => {
            let (y, m, d) = crate::date::decode(j);
            (i64::from(y), i64::from(m), i64::from(d))
        }
        None => (y, m, d),
    };
    let secs = secs.unwrap_or(millis / 1000);
    let Some(unix) = crate::clock::unix_secs(y, m, d, secs) else {
        return false;
    };
    let time = if unix >= 0 {
        std::time::UNIX_EPOCH + std::time::Duration::from_secs(unix as u64)
    } else {
        std::time::UNIX_EPOCH - std::time::Duration::from_secs(unix.unsigned_abs())
    };
    let times = std::fs::FileTimes::new().set_modified(time).set_accessed(time);
    std::fs::File::options()
        .write(true)
        .open(file)
        .and_then(|f| f.set_times(times))
        .is_ok()
}

/// `hb_timeStrGet()`: seconds of `hh[:mm[:ss]]`.
fn time_secs(text: &[u8]) -> i64 {
    let mut parts = [0i64; 3];
    for (part, field) in parts.iter_mut().zip(text.split(|&c| c == b':')) {
        let digits: Vec<u8> = field
            .iter()
            .copied()
            .skip_while(|c| *c == b' ')
            .take_while(u8::is_ascii_digit)
            .collect();
        *part = std::str::from_utf8(&digits).ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    }
    (parts[0] * 60 + parts[1]) * 60 + parts[2]
}

/// SetFDaTi( cFile, [dDate], [cTime] ): sets the date and time of the file;
/// the date and the time may come in either order, missing parts are
/// now.
fn setfdati(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if args.is_empty() {
        return Ok(Value::Logical(false));
    }
    let name = path(ctx, text(args, 0).unwrap_or(b""));
    let julian = date_of(args, 1).or_else(|| date_of(args, 2));
    let secs = text(args, 1).or_else(|| text(args, 2)).map(time_secs);
    Ok(Value::Logical(set_file_time(&name, julian, secs)))
}

/// FileDelete( cMask, [nAttr] ): deletes the files of the mask; with
/// `nAttr` only those that have one of its attributes or none at all.
/// .T. if a file was deleted.
fn filedelete(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(mask) = text(args, 0) else {
        return Ok(Value::Logical(false));
    };
    let attr = num(args, 1).map_or(0, |n| n as i64 as u32);
    let page = ctx.settings.codepage;
    let (dir, _) = fs::split_mask(mask);
    let mut deleted = false;
    for entry in fs::find(mask, page).unwrap_or_default() {
        if entry.attr & fa::DIRECTORY != 0 {
            continue;
        }
        let plain = entry.attr & !(fa::ARCHIVE | fa::NORMAL) == 0;
        if attr != 0 && !plain && entry.attr & attr == 0 {
            continue;
        }
        let mut name = dir.to_vec();
        name.extend(fs::name_bytes(&entry.name, page));
        if std::fs::remove_file(fs::os_path(&name, page)).is_ok() {
            deleted = true;
        }
    }
    Ok(Value::Logical(deleted))
}

/// Copies `source` from `offset` to `target` in blocks. The bytes written,
/// and whether the target took less than it was given (a full disk).
fn copy_blocks(source: &mut std::fs::File, target: &mut std::fs::File) -> (u64, bool) {
    let mut buffer = [0u8; BLOCK];
    let mut total = 0u64;
    loop {
        let read = match source.read(&mut buffer) {
            Ok(0) | Err(_) => return (total, false),
            Ok(n) => n,
        };
        let written = write_some(target, &buffer[..read]);
        total += written as u64;
        if written < read {
            return (total, true);
        }
    }
}

fn write_some(target: &mut std::fs::File, data: &[u8]) -> usize {
    let mut done = 0;
    while done < data.len() {
        match target.write(&data[done..]) {
            Ok(0) | Err(_) => break,
            Ok(n) => done += n,
        }
    }
    done
}

fn modified(file: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(file).and_then(|m| m.modified()).ok()
}

/// FileCopy( cSource, cTarget ): the bytes copied. The target gets the
/// time of the source unless FileCDati( .F. ). If the target is full,
/// FileCOpen() is .T. and FileCCont() goes on with another target.
fn filecopy(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let source_name = path(ctx, text(args, 0).unwrap_or(b""));
    let target_name = path(ctx, text(args, 1).unwrap_or(b""));
    let files = &mut state(ctx).files;
    files.open_source = None;
    let Ok(mut source) = std::fs::File::open(&source_name) else {
        return Ok(int(0));
    };
    let Ok(mut target) = std::fs::File::create(&target_name) else {
        return Ok(int(0));
    };
    let (total, full) = copy_blocks(&mut source, &mut target);
    drop(target);
    if full {
        files.open_source = Some((source_name.clone(), total));
    }
    if !files.copy_keeps_now {
        if let Some(time) = modified(&source_name) {
            let times = std::fs::FileTimes::new().set_modified(time).set_accessed(time);
            let _ = std::fs::File::options()
                .write(true)
                .open(&target_name)
                .and_then(|f| f.set_times(times));
        }
    }
    Ok(int(total as i64))
}

/// FileCOpen(): whether the source of FileCopy() did not fit on its
/// target.
fn filecopen(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(state(ctx).files.open_source.is_some()))
}

/// FileCCont( cTarget ): copies the rest of the source of FileCopy() to a
/// new target; the bytes copied.
fn fileccont(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let target_name = path(ctx, text(args, 0).unwrap_or(b""));
    let files = &mut state(ctx).files;
    let pending = files.open_source.take();
    let Ok(mut target) = std::fs::File::create(&target_name) else {
        files.open_source = pending;
        return Ok(int(0));
    };
    let Some((source_name, offset)) = pending else {
        return Ok(int(0));
    };
    let Ok(mut source) = std::fs::File::open(&source_name) else {
        return Ok(int(0));
    };
    if source.seek(SeekFrom::Start(offset)).is_err() {
        return Ok(int(0));
    }
    let (total, full) = copy_blocks(&mut source, &mut target);
    if full {
        files.open_source = Some((source_name, offset + total));
    }
    Ok(int(total as i64))
}

/// FileCClose(): closes the source of FileCopy() that did not fit; .T. if
/// it was open.
fn filecclose(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(state(ctx).files.open_source.take().is_some()))
}

/// FileAppend( cSource, cTarget ): appends the source to the target,
/// which is created if it does not exist; the bytes appended.
fn fileappend(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let source_name = path(ctx, text(args, 0).unwrap_or(b""));
    let target_name = path(ctx, text(args, 1).unwrap_or(b""));
    let target = if fs::file_exists(text(args, 1).unwrap_or(b""), ctx.settings.codepage) {
        std::fs::File::options().write(true).open(&target_name).and_then(|mut f| {
            f.seek(SeekFrom::End(0))?;
            Ok(f)
        })
    } else {
        std::fs::File::create(&target_name)
    };
    let (Ok(mut source), Ok(mut target)) = (std::fs::File::open(&source_name), target) else {
        return Ok(int(0));
    };
    Ok(int(copy_blocks(&mut source, &mut target).0 as i64))
}

/// FileCDati( [lNewMode] ): whether FileCopy() gives the target the time
/// of the source (.T. by default); the old setting.
fn filecdati(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let files = &mut state(ctx).files;
    let old = !files.copy_keeps_now;
    if let Some(mode) = logical(args, 0) {
        files.copy_keeps_now = !mode;
    }
    Ok(Value::Logical(old))
}

/// SetFCreate( [nAttribute] ): attributes of the files that StrFile(),
/// ScreenFile() and TempFile() make; returns the old ones.
fn set_fcreate(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let files = &mut state(ctx).files;
    let old = int(i64::from(files.create_attr.unwrap_or(NORMAL)));
    if num(args, 0).is_some() {
        files.create_attr = Some(super::long(args, 0) as u32);
    }
    Ok(old)
}

/// CSetSafety( [lOn] ): protects files from StrFile() and ScreenFile()
/// and the label from Volume(); returns the old setting.
fn cset_safety(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let files = &mut state(ctx).files;
    let old = files.safety;
    files.safety = logical(args, 0).unwrap_or(old);
    Ok(Value::Logical(old))
}

/// Writes `data` to a file: into an existing one from `offset`, or at its
/// end for 0, when `overwrite` is set, otherwise to a new one. With
/// `truncate` an existing file ends after the data. Returns the number of
/// bytes written.
fn write_file(ctx: &mut Ctx<'_>, name: &[u8], data: &[u8], overwrite: bool, offset: i64, truncate: bool) -> i64 {
    let path = path(ctx, name);
    let exists = path.is_file();
    let files = &state(ctx).files;
    let (attr, safety) = (files.create_attr, files.safety);
    let mut options = std::fs::OpenOptions::new();
    options.write(true);
    let open = exists && overwrite;
    if !open {
        if exists && safety {
            return 0;
        }
        options.create(true).truncate(true);
    }
    let Ok(mut file) = options.open(&path) else {
        return 0;
    };
    let start = match (offset, open) {
        (0, true) => SeekFrom::End(0),
        (n, _) => SeekFrom::Start(n.max(0) as u64),
    };
    let written = file.seek(start).and_then(|_| file.write_all(data));
    if written.is_err() {
        return 0;
    }
    if open && truncate {
        let _ = file.stream_position().and_then(|end| file.set_len(end));
    }
    drop(file);
    if let (false, Some(attr)) = (open, attr) {
        if attr != 0 && attr != NORMAL {
            let _ = fs::set_attributes(&path, attr);
        }
    }
    data.len() as i64
}

/// StrFile( cString, cFile, [lOverwrite], [nOffset], [lTruncate] ): writes
/// a string to a file; returns the number of bytes written.
fn str_file(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(data), Some(name)) = (text(args, 0), text(args, 1)) else {
        return Ok(int(0));
    };
    let (overwrite, truncate) = (logical(args, 2) == Some(true), logical(args, 4) == Some(true));
    Ok(int(write_file(ctx, name, data, overwrite, super::long(args, 3), truncate)))
}

/// ScreenFile( cFile, [lOverwrite], [nOffset], [lTruncate] ): writes the
/// screen (as `SaveScreen()`) to a file.
fn screen_file(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(name) = text(args, 0) else {
        return Ok(int(0));
    };
    let screen = ctx.gt.save(0, 0, ctx.gt.max_row(), ctx.gt.max_col());
    let (overwrite, truncate) = (logical(args, 1) == Some(true), logical(args, 3) == Some(true));
    Ok(int(write_file(ctx, name, &screen, overwrite, super::long(args, 2), truncate)))
}

/// The bytes of a file from `offset`, at most `length`; `None` when it
/// cannot be opened.
fn read_file(path: &Path, offset: i64, length: Option<i64>) -> Option<Vec<u8>> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut data = Vec::new();
    let length = length.map_or(u64::MAX, |n| n.max(0) as u64);
    file.seek(SeekFrom::Start(offset.max(0) as u64)).ok()?;
    file.take(length).read_to_end(&mut data).ok()?;
    Some(data)
}

/// FileStr( cFile, [nLength], [nOffset], [lCtrlZ] ): a part of a file as
/// a string, with lCtrlZ up to the first Chr( 26 ).
fn file_str(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let length = num(args, 1).map(|_| super::long(args, 1));
    let data = text(args, 0)
        .and_then(|name| read_file(&path(ctx, name), super::long(args, 2), length));
    let mut data = data.unwrap_or_default();
    if logical(args, 3) == Some(true) {
        let end = data.iter().position(|&b| b == 26).unwrap_or(data.len());
        data.truncate(end);
    }
    Ok(Value::string(data))
}

/// FileScreen( cFile, [nOffset] ): shows a screen of `ScreenFile()`;
/// returns the number of bytes read.
fn file_screen(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (bottom, right) = (ctx.gt.max_row(), ctx.gt.max_col());
    let size = i64::from(bottom + 1) * i64::from(right + 1) * 2;
    let Some(screen) = text(args, 0)
        .and_then(|name| read_file(&path(ctx, name), super::long(args, 1), Some(size)))
    else {
        return Ok(int(0));
    };
    ctx.gt.rest(ctx.out, 0, 0, bottom, right, &screen);
    Ok(int(screen.len() as i64))
}

/// FilesMax(): how many files the process may open; -1 when the system
/// does not say.
fn files_max(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(int(crate::disk::files_max()))
}

/// TrueName( cFile ): the full path on Windows, elsewhere the name as it
/// is (xHarbour).
fn true_name(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let name = text(args, 0).unwrap_or(b"");
    if cfg!(windows) && !name.is_empty() {
        if let Ok(full) = std::path::absolute(path(ctx, name)) {
            return Ok(Value::string(fs::name_bytes(full.as_os_str(), ctx.settings.codepage)));
        }
    }
    Ok(Value::string(name))
}

/// The root of a drive argument (`"C:"` or `"C:\\"`); `None` for the
/// current drive.
fn root(ctx: &Ctx<'_>, drive: &[u8]) -> Option<String> {
    let mut root = path(ctx, drive).to_string_lossy().into_owned();
    if root.is_empty() {
        return None;
    }
    if !root.ends_with(['\\', '/']) {
        root.push('\\');
    }
    Some(root)
}

/// Volume( [cDriveAndLabel] ): sets the label of a drive (`"C:\\LABEL"`),
/// without a label removes it; .F. outside of Windows and after
/// CSetSafety( .T. ).
fn volume(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if state(ctx).files.safety {
        return Ok(Value::Logical(false));
    }
    let name = text(args, 0).unwrap_or(b"");
    let split = name.iter().rposition(|b| b"\\/:".contains(b)).map_or(0, |i| i + 1);
    let root = root(ctx, &name[..split]);
    let label = path(ctx, &name[split..]).to_string_lossy().into_owned();
    // The label of a FAT volume has 11 characters at most.
    let label: String = label.chars().take(11).collect();
    let done = crate::disk::set_volume_label(root.as_deref(), Some(&label).filter(|l| !l.is_empty()).map(String::as_str));
    Ok(Value::Logical(done))
}

/// GetVolInfo( [cDrive] ): the label of a drive.
fn get_vol_info(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let info = crate::disk::volume(root(ctx, text(args, 0).unwrap_or(b"")).as_deref());
    let label = info.map_or(String::new(), |(label, _)| label);
    Ok(Value::string(crate::codepage::from_utf8(ctx.settings.codepage, label.as_bytes())))
}

/// VolSerial( [cDrive] ): the serial number of a drive, -1 when there is
/// none.
fn vol_serial(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let info = crate::disk::volume(root(ctx, text(args, 0).unwrap_or(b"")).as_deref());
    Ok(int(info.map_or(-1, |(_, serial)| i64::from(serial))))
}
