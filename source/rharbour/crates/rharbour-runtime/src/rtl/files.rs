//! File functions (`source/rtl/philes.c`, `filehb.c`, `memofile.c`,
//! `direct.c`, `dirdrive.c`). The low-level work is in [`crate::fs`].

use crate::date;
use crate::error::{gen, RtError};
use crate::fs::{self, dos, fa};
use crate::value::Value;
use crate::{Builtin, Ctx};
use std::path::PathBuf;

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("FOPEN", fopen),
    ("FCREATE", fcreate),
    ("HB_FCREATE", hb_fcreate),
    ("FREAD", fread),
    ("FWRITE", fwrite),
    ("FERROR", ferror),
    ("HB_OSERROR", ferror),
    ("FCLOSE", fclose),
    ("FERASE", ferase),
    ("HB_VFERASE", ferase),
    ("FRENAME", frename),
    ("HB_VFRENAME", frename),
    ("FSEEK", fseek),
    ("FREADSTR", freadstr),
    ("HB_F_EOF", hb_f_eof),
    ("HB_FEOF", hb_f_eof),
    ("HB_FCOMMIT", hb_fcommit),
    ("CURDIR", curdir),
    ("DIRCHANGE", dirchange),
    ("MAKEDIR", makedir),
    ("DIRREMOVE", dirremove),
    ("CURDRIVE", curdrive),
    ("DISKNAME", diskname),
    ("DISKCHANGE", diskchange),
    ("ISDISK", isdisk),
    ("DISKSPACE", diskspace),
    ("HB_DISKSPACE", hb_diskspace),
    ("HB_VFDIRSPACE", hb_diskspace),
    ("FILE", file),
    ("ISDIRECTORY", isdirectory),
    ("MEMOREAD", memoread),
    ("HB_MEMOREAD", hb_memoread),
    ("HB_VFEXISTS", hb_fileexists),
    ("HB_FILEEXISTS", hb_fileexists),
    ("HB_FSIZE", hb_fsize),
    ("HB_FGETATTR", hb_fgetattr),
    ("HB_VFATTRGET", hb_fgetattr),
    ("MEMOWRIT", memowrit),
    ("HB_MEMOWRIT", hb_memowrit),
    ("DIRECTORY", directory),
    ("HB_OSPATHSEPARATOR", hb_ospathseparator),
    ("HB_OSPATHLISTSEPARATOR", hb_ospathlistseparator),
    ("HB_OSDRIVESEPARATOR", hb_osdriveseparator),
    ("HB_OSFILEMASK", hb_osfilemask),
    ("GETENV", getenv),
    ("GETE", getenv),
    ("HB_GETENV", getenv),
];

/// `CHR(26)`, the end of file mark that MemoWrit() adds and MemoRead()
/// drops outside of Unix.
const EOF_MARK: u8 = 0x1A;

/// `ISNUM(n)`: the number of argument `n`, as `hb_parnint()` reads it.
pub(super) fn num(args: &[Value], n: usize) -> Option<i64> {
    args.get(n).and_then(Value::param_num).map(|v| v as i64)
}

/// `ISCHAR(n)`: the bytes of a string argument.
pub(super) fn text(args: &[Value], n: usize) -> Option<&[u8]> {
    match args.get(n) {
        Some(Value::String(s, _)) => Some(s),
        _ => None,
    }
}

pub(super) fn path(ctx: &Ctx<'_>, name: &[u8]) -> PathBuf {
    fs::os_path(name, ctx.settings.codepage)
}

pub(super) fn int(value: i64) -> Value {
    Value::int_put(value)
}

/// FOpen( cFile, [nMode] ): a handle, or -1. A name that is not a string
/// is the undocumented Clipper error 2021.
fn fopen(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(name) = text(args, 0) else {
        return Err(RtError::base(gen::ARG, 2021, "FOPEN", args));
    };
    let mode = num(args, 1).unwrap_or(0) as u32;
    let path = path(ctx, name);
    Ok(int(ctx.files.open(path, mode)))
}

/// FCreate( cFile, [nAttr] ).
fn fcreate(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(name) = text(args, 0) else {
        return Ok(int(-1));
    };
    let attr = num(args, 1).unwrap_or(0) as u32;
    let path = path(ctx, name);
    Ok(int(ctx.files.create(path, attr, 0)))
}

/// HB_FCreate( cFile, [nAttr], [nFlags] ): FCreate() with `FO_EXCL` and
/// share modes.
fn hb_fcreate(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(name) = text(args, 0) else {
        return Ok(int(-1));
    };
    let attr = num(args, 1).unwrap_or(0) as u32;
    let flags = num(args, 2).unwrap_or(0) as u32;
    let path = path(ctx, name);
    Ok(int(ctx.files.create(path, attr, flags)))
}

/// FRead( nHandle, @cBuffer, nBytes, [nOffset] ): reads into the buffer
/// passed by reference. As in Clipper the limit is one byte more than the
/// buffer (`_parcsiz()`); that byte is read but not kept.
fn fread(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let by_ref = matches!(ctx.refs.get(1), Some(Value::Ref(_)));
    let (Some(handle), Some(buffer), true, Some(count)) =
        (num(args, 0), text(args, 1), by_ref, num(args, 2))
    else {
        return Ok(int(0));
    };
    let offset = num(args, 3).unwrap_or(0).max(0) as usize;
    let count = count.max(0) as usize;
    if offset + count > buffer.len() + 1 {
        return Ok(int(0));
    }
    let mut data = vec![0u8; count];
    let read = ctx.files.read(handle, &mut data);
    let mut new = buffer.to_vec();
    let keep = read.min(new.len().saturating_sub(offset));
    new[offset..offset + keep].copy_from_slice(&data[..keep]);
    ctx.set_ref(1, Value::string(new));
    Ok(int(read as i64))
}

/// FWrite( nHandle, cData, [nBytes], [nOffset] ): the bytes written.
/// Zero bytes truncate the file at its position. rHarbour keeps the
/// count and offset inside the string.
fn fwrite(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(handle), Some(data)) = (num(args, 0), text(args, 1)) else {
        return Ok(int(0));
    };
    let offset = (num(args, 3).unwrap_or(0).max(0) as usize).min(data.len());
    let rest = &data[offset..];
    let count = num(args, 2).map_or(rest.len(), |n| (n.max(0) as usize).min(rest.len()));
    let data = rest[..count].to_vec();
    let written = ctx.files.write(handle, &data, &mut *ctx.out);
    Ok(int(written as i64))
}

/// FError(): the DOS error code of the last file operation. As in
/// xHarbour for Windows a sharing violation (32) reads as 5.
fn ferror(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    let code = match ctx.files.error {
        32 if cfg!(windows) => 5,
        code => code,
    };
    Ok(int(i64::from(code)))
}

/// FClose( nHandle ).
fn fclose(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(match num(args, 0) {
        Some(handle) => ctx.files.close(handle),
        None => false,
    }))
}

/// FErase( cFile ): 0, or -1 after an error.
fn ferase(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(name) = text(args, 0) else {
        return Ok(int(-1));
    };
    let result = std::fs::remove_file(path(ctx, name));
    Ok(int(ctx.files.run(result).map_or(-1, |()| 0)))
}

/// FRename( cOld, cNew ): 0, or -1 after an error.
fn frename(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(old), Some(new)) = (text(args, 0), text(args, 1)) else {
        return Ok(int(-1));
    };
    let (old, new) = (path(ctx, old), path(ctx, new));
    // xHarbour uses MoveFile() on Windows, which keeps an existing target
    // (ERROR_ALREADY_EXISTS); Rust's rename() would replace it, as
    // rename() of Unix does.
    let result = if cfg!(windows) && new.exists() {
        Err(std::io::Error::from_raw_os_error(183))
    } else {
        std::fs::rename(old, new)
    };
    Ok(int(ctx.files.run(result).map_or(-1, |()| 0)))
}

/// FSeek( nHandle, nOffset, [nOrigin] ): the new position.
fn fseek(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(handle), Some(offset)) = (num(args, 0), num(args, 1)) else {
        return Ok(int(0));
    };
    let whence = num(args, 2).unwrap_or(0) as u32;
    Ok(int(ctx.files.seek(handle, offset, whence)))
}

/// FReadStr( nHandle, nBytes ): the bytes read up to the first NUL.
fn freadstr(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(handle), Some(count)) = (num(args, 0), num(args, 1)) else {
        return Ok(Value::string(""));
    };
    if count <= 0 {
        return Ok(Value::string(""));
    }
    let mut data = vec![0u8; count as usize];
    let read = ctx.files.read(handle, &mut data);
    data.truncate(read);
    if let Some(nul) = data.iter().position(|&b| b == 0) {
        data.truncate(nul);
    }
    Ok(Value::string(data))
}

/// HB_F_Eof( nHandle ).
fn hb_f_eof(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(match num(args, 0) {
        Some(handle) => ctx.files.eof(handle),
        None => {
            ctx.files.error = dos::INVALID_HANDLE;
            true
        }
    }))
}

/// HB_FCommit( nHandle ).
fn hb_fcommit(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match num(args, 0) {
        Some(handle) => ctx.files.commit(handle),
        None => ctx.files.error = dos::INVALID_HANDLE,
    }
    Ok(Value::Nil)
}

/// CurDir( [cDrive] ): the current directory without the drive and the
/// leading and trailing delimiters.
fn curdir(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let drive = text(args, 0)
        .and_then(|d| d.first().copied())
        .filter(u8::is_ascii_alphabetic);
    let result = match drive {
        Some(letter) if cfg!(windows) => drive_dir(letter),
        _ => fs::current_dir(),
    };
    let dir = ctx.files.run(result).unwrap_or_default();
    Ok(Value::string(fs::name_bytes(&dir, ctx.settings.codepage)))
}

/// The current directory of another drive (Windows).
pub(crate) fn drive_dir(letter: u8) -> std::io::Result<std::ffi::OsString> {
    let full = std::path::absolute(format!("{}:", letter.to_ascii_uppercase() as char))?;
    let text = full.to_string_lossy().into_owned();
    let rest = text
        .get(2..)
        .unwrap_or("")
        .trim_start_matches(['\\', '/'])
        .trim_end_matches(['\\', '/']);
    Ok(rest.into())
}

/// DirChange(), MakeDir() and DirRemove(): 0 or the DOS error code; -1
/// for a name that is not a string. FError() keeps its value.
pub(super) fn dir_op(
    ctx: &mut Ctx<'_>,
    args: &[Value],
    op: fn(&std::path::Path) -> std::io::Result<()>,
) -> Result<Value, RtError> {
    let Some(name) = text(args, 0) else {
        return Ok(int(-1));
    };
    Ok(int(match op(&path(ctx, name)) {
        Ok(()) => 0,
        Err(e) => i64::from(fs::dos_error(&e)),
    }))
}

fn dirchange(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    dir_op(ctx, args, |p| std::env::set_current_dir(p))
}

fn makedir(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    dir_op(ctx, args, |p| std::fs::create_dir(p))
}

fn dirremove(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    dir_op(ctx, args, |p| std::fs::remove_dir(p))
}

/// The drive letter of a string argument, upper case.
pub(super) fn drive_letter(args: &[Value]) -> Option<u8> {
    text(args, 0)
        .and_then(|d| d.first().copied())
        .filter(u8::is_ascii_alphabetic)
        .map(|c| c.to_ascii_uppercase())
}

/// The current drive letter (Windows).
pub(super) fn current_drive() -> Option<u8> {
    let dir = std::env::current_dir().ok()?;
    let text = dir.to_string_lossy();
    let bytes = text.as_bytes();
    (bytes.get(1) == Some(&b':')).then(|| bytes[0].to_ascii_uppercase())
}

/// DiskName(): the current drive letter; "" on systems without drives.
fn diskname(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    let letter = if cfg!(windows) { current_drive() } else { None };
    Ok(Value::string(letter.map_or(Vec::new(), |c| vec![c])))
}

/// CurDrive( [cNewDrive] ) of xHarbour: the letter of the current drive
/// before the change; "" on systems without drives.
fn curdrive(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if !cfg!(windows) {
        return Ok(Value::string(""));
    }
    let old = Value::string(current_drive().map_or(Vec::new(), |c| vec![c]));
    if let Some(c) = drive_letter(args) {
        if std::env::set_current_dir(format!("{}:", c as char)).is_err() {
            use crate::error::flags;
            return Err(RtError::base(gen::OPEN, 6001, "CURDRIVE", args).with_description("Operating system error")
                .with_flags(flags::CAN_DEFAULT | flags::CAN_RETRY)
                .with_result(old));
        }
    }
    Ok(old)
}

/// DiskChange( cDrive ): makes the drive current; .F. if it is not ready
/// and on systems without drives. FError() keeps its value.
fn diskchange(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let done = match drive_letter(args) {
        Some(c) if cfg!(windows) => std::env::set_current_dir(format!("{}:", c as char)).is_ok(),
        _ => false,
    };
    Ok(Value::Logical(done))
}

/// IsDisk( cDrive ): whether the drive is ready; .F. on systems without
/// drives.
fn isdisk(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let ready = match drive_letter(args) {
        Some(c) if cfg!(windows) => std::path::Path::new(&format!("{}:\\", c as char)).exists(),
        _ => false,
    };
    Ok(Value::Logical(ready))
}

/// The root of drive `n` (1 = A:), or of the current drive for 0.
fn drive_root(n: i64) -> PathBuf {
    if !cfg!(windows) {
        return PathBuf::from("/");
    }
    let letter = if (1..=26).contains(&n) {
        Some(b'A' + (n - 1) as u8)
    } else {
        current_drive()
    };
    match letter {
        Some(c) => PathBuf::from(format!("{}:\\", c as char)),
        None => PathBuf::from("\\"),
    }
}

/// DiskSpace( [nDrive] ): the bytes available on the drive (1 = A:, the
/// current one by default); error 2018 if it is not ready.
fn diskspace(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let root = drive_root(num(args, 0).unwrap_or(0));
    match crate::disk::space(&root) {
        Some((avail, _, _)) => Ok(Value::num_len(avail as f64, -1, 0, 0)),
        None => {
            let arg = args.first().cloned().unwrap_or(Value::Nil);
            Err(RtError::base(gen::OPEN, 2018, "DISKSPACE", &[arg])
                .with_flags(crate::error::flags::CAN_DEFAULT)
                .with_result(Value::num_len(0.0, -1, 0, 0)))
        }
    }
}

/// hb_DiskSpace( [cPath | nDrive], [nType] ): bytes available (0), free
/// (1), used (2) or total (3) of the volume.
fn hb_diskspace(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let root = match text(args, 0) {
        Some(name) => path(ctx, name),
        None => drive_root(num(args, 0).unwrap_or(0)),
    };
    let kind = num(args, 1).filter(|k| (0..=3).contains(k)).unwrap_or(0);
    let space = crate::disk::space(&root).map_or(0, |(avail, total, free)| match kind {
        1 => free,
        2 => total.saturating_sub(free),
        3 => total,
        _ => avail,
    });
    Ok(Value::double(space as f64, 0))
}

/// File( cMask ): whether a file (not a directory) matches; wildcards
/// are allowed. A name without a directory is looked for in SET DEFAULT
/// and SET PATH too (`hb_spFile()`). As the search of `hb_fsFile()`
/// does, it leaves FError() 0 or 2.
fn file(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(mask) = text(args, 0) else {
        return Ok(Value::Logical(false));
    };
    let found = fs::find_on_path(mask, ctx.settings.codepage).is_some();
    ctx.files.error = if found { 0 } else { dos::FILE_NOT_FOUND };
    Ok(Value::Logical(found))
}

/// GetEnv( cName [, cDefault] ) (`gete.c`): the value of an environment
/// variable; the name ends at `=`. An unset or empty variable gives
/// cDefault, or "".
fn getenv(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(name) = text(args, 0) else {
        return Ok(Value::string(Vec::new()));
    };
    let name = name.split(|&b| b == b'=').next().unwrap_or_default();
    if name.is_empty() {
        return Ok(Value::string(Vec::new()));
    }
    let os_name = path(ctx, name).into_os_string();
    match std::env::var_os(&os_name) {
        Some(value) if !value.is_empty() => {
            Ok(Value::string(fs::name_bytes(&value, ctx.settings.codepage)))
        }
        _ => Ok(Value::string(text(args, 1).unwrap_or_default())),
    }
}

/// IsDirectory( cName ).
fn isdirectory(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(match text(args, 0) {
        Some(name) => path(ctx, name).is_dir(),
        None => false,
    }))
}

/// MemoRead( cFile ): the whole file; "" when it cannot be read.
fn memoread(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(name) = text(args, 0) else {
        return Ok(Value::string(""));
    };
    let result = std::fs::read(path(ctx, name));
    let mut data = ctx.files.run(result).unwrap_or_default();
    if !cfg!(unix) && data.last() == Some(&EOF_MARK) {
        data.pop();
    }
    Ok(Value::string(data))
}

/// hb_MemoRead( cFile ): the whole file, with an end of file mark too.
fn hb_memoread(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(name) = text(args, 0) else {
        return Ok(Value::string(""));
    };
    let result = std::fs::read(path(ctx, name));
    Ok(Value::string(ctx.files.run(result).unwrap_or_default()))
}

/// hb_FileExists( cFile ) and hb_vfExists(): whether the file exists; the
/// name is not a mask, and a directory does not count.
fn hb_fileexists(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let found = text(args, 0).is_some_and(|name| path(ctx, name).is_file());
    Ok(Value::Logical(found))
}

/// hb_FSize( cFile, [lUseDirEntry] ): bytes of a file, 0 when it cannot
/// be read.
fn hb_fsize(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let size = text(args, 0).and_then(|name| std::fs::metadata(path(ctx, name)).ok()).map_or(0, |m| m.len());
    Ok(int(size as i64))
}

/// hb_FGetAttr( cFile, @nAttr ) and hb_vfAttrGet(): whether the file or
/// directory exists; its attributes (HB_FA_*) go to nAttr.
fn hb_fgetattr(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(name) = text(args, 0) else {
        return Ok(Value::Logical(false));
    };
    let name = path(ctx, name);
    let found = fs::describe(&name, name.clone().into_os_string());
    ctx.set_ref(1, int(found.as_ref().map_or(0, |e| i64::from(e.attr))));
    Ok(Value::Logical(found.is_some()))
}

fn write_memo(ctx: &mut Ctx<'_>, args: &[Value], eof_mark: bool) -> Value {
    let (Some(name), Some(data)) = (text(args, 0), text(args, 1)) else {
        return Value::Logical(false);
    };
    let mut content = data.to_vec();
    if eof_mark && !cfg!(unix) {
        content.push(EOF_MARK);
    }
    let result = std::fs::write(path(ctx, name), content);
    Value::Logical(ctx.files.run(result).is_some())
}

/// MemoWrit( cFile, cText, [lEofMark] ): outside of Unix the text gets
/// the end of file mark unless the third argument is .F.
fn memowrit(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let eof_mark = match args {
        [_, _, Value::Logical(flag)] => *flag,
        _ => true,
    };
    Ok(write_memo(ctx, args, eof_mark))
}

/// HB_MemoWrit( cFile, cText ): MemoWrit() without the end of file mark.
fn hb_memowrit(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(write_memo(ctx, args, false))
}

/// One row of Directory(): `{ name, size, date, time, attributes }`.
pub(super) fn entry_row(ctx: &mut Ctx<'_>, name: Vec<u8>, entry: &fs::Found) -> Value {
    let (y, m, d) = entry.date;
    ctx.heap.array(vec![
        Value::string(name),
        int(entry.size as i64),
        Value::Date(date::encode(y, m, d)),
        Value::string(entry.time_text()),
        Value::string(fs::attr_decode(entry.attr)),
    ])
}

/// Directory( [cMask], [cAttr], [lDirOnly], [lFullPath] ): an array of
/// `{ name, size, date, time, attributes }`. Hidden, system and
/// directory entries come only when `cAttr` asks for them.
fn directory(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let mask = text(args, 0).unwrap_or(b"");
    let dir_only = matches!(args.get(2), Some(Value::Logical(true)));
    let full_path = matches!(args.get(3), Some(Value::Logical(true)));
    let attrs: &[u8] = if dir_only {
        b"D"
    } else {
        text(args, 1).unwrap_or(b"")
    };
    // The volume label (V) is not supported; its entry is never listed.
    let allowed = fs::attr_encode(attrs) & !fa::LABEL;
    let page = ctx.settings.codepage;
    let found = fs::find(mask, page).unwrap_or_default();
    let (dir, _) = fs::split_mask(mask);
    let mut rows = Vec::new();
    for entry in found {
        let hidden = [fa::HIDDEN, fa::SYSTEM, fa::LABEL, fa::DIRECTORY]
            .iter()
            .any(|&bit| entry.attr & bit != 0 && allowed & bit == 0);
        if hidden || (dir_only && entry.attr & fa::DIRECTORY == 0) {
            continue;
        }
        let mut name = fs::name_bytes(&entry.name, page);
        if full_path {
            name.splice(0..0, dir.iter().copied());
        }
        rows.push(entry_row(ctx, name, &entry));
    }
    Ok(ctx.heap.array(rows))
}

fn hb_ospathseparator(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string(std::path::MAIN_SEPARATOR_STR))
}

fn hb_ospathlistseparator(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string(if cfg!(windows) { ";" } else { ":" }))
}

fn hb_osdriveseparator(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string(if cfg!(windows) { ":" } else { "" }))
}

fn hb_osfilemask(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string(if cfg!(windows) { "*.*" } else { "*" }))
}
