//! Paths, directories and whole files as Harbour names them
//! (`hbfilehi.prg`, `dirscan.prg`, `hbfilehc.c`, `fstemp.c`, `fscopy.c`)
//! with the `CurDirX()`, `DirectoryRecurse()`, `HB_FReadLine()` and
//! `FParse*()` functions of xHarbour.

use super::files::{current_drive, dir_op, drive_letter, entry_row, int, num, path, text};
use super::hb::split_name;
use super::{ct, param_errors};
use crate::error::{flags, gen, RtError};
use crate::flock::LockMode;
use crate::fs::{self, dos, fa, Found};
use crate::value::Value;
use crate::{date, Builtin, Ctx};
use std::path::{Path, PathBuf};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("HB_PS", hb_ps),
    ("HB_OSPATHDELIMITERS", hb_ospathdelimiters),
    ("HB_PATHNORMALIZE", hb_pathnormalize),
    ("HB_PATHJOIN", hb_pathjoin),
    ("HB_PATHRELATIVIZE", hb_pathrelativize),
    ("HB_DIRSEPDEL", hb_dirsepdel),
    ("HB_DIRSEPTOOS", hb_dirseptoos),
    ("HB_FNAMEEXTSETDEF", hb_fnameextsetdef),
    ("HB_FILEMATCH", hb_filematch),
    ("HB_CWD", hb_cwd),
    ("HB_CURDRIVE", hb_curdrive),
    ("CURDIRX", curdirx),
    ("DEFPATH", defpath),
    ("__DEFPATH", defpath),
    ("HB_DIREXISTS", hb_direxists),
    ("HB_VFDIREXISTS", hb_direxists),
    ("HB_FNAMEEXISTS", hb_fnameexists),
    ("HB_DIRCREATE", hb_dircreate),
    ("HB_DIRDELETE", hb_dirdelete),
    ("HB_DIRBUILD", hb_dirbuild),
    ("HB_DIRUNBUILD", hb_dirunbuild),
    ("HB_DIRREMOVEALL", hb_dirremoveall),
    ("HB_DIRTEMP", hb_dirtemp),
    ("HB_DIRECTORY", hb_directory),
    ("HB_VFDIRECTORY", hb_directory),
    ("HB_DIRSCAN", hb_dirscan),
    ("DIRECTORYRECURSE", directoryrecurse),
    ("HB_FILEDELETE", hb_filedelete),
    ("HB_FCOPY", hb_fcopy),
    ("HB_VFCOPYFILE", hb_fcopy),
    ("HB_FGETDATETIME", hb_fgetdatetime),
    ("HB_VFTIMEGET", hb_fgetdatetime),
    ("HB_FSETDATETIME", hb_fsetdatetime),
    ("HB_VFTIMESET", hb_fsetdatetime),
    ("HB_FSETATTR", hb_fsetattr),
    ("HB_VFATTRSET", hb_fsetattr),
    ("HB_FTEMPCREATE", hb_ftempcreate),
    ("HB_FTEMPCREATEEX", hb_ftempcreateex),
    ("HB_FREADLEN", hb_freadlen),
    ("HB_FREADLINE", hb_freadline),
    ("HB_FLOCK", hb_flock),
    ("HB_FUNLOCK", hb_funlock),
    ("FPARSE", fparse),
    ("FPARSEEX", fparseex),
    ("FPARSELINE", fparseline),
    ("FWORDCOUNT", fwordcount),
    ("FLINECOUNT", flinecount),
    ("FCHARCOUNT", fcharcount),
];

type Result<T> = std::result::Result<T, RtError>;

/// The path separator of the system.
const SEP: u8 = if cfg!(windows) { b'\\' } else { b'/' };
const PARENT: &[u8] = b"..";

fn logical(value: bool) -> Result<Value> {
    Ok(Value::Logical(value))
}

fn string(bytes: impl Into<Vec<u8>>) -> Result<Value> {
    Ok(Value::string(bytes.into()))
}

fn is_delimiter(b: u8) -> bool {
    b == b'/' || (cfg!(windows) && (b == b'\\' || b == b':'))
}

// ----- names ---------------------------------------------------------------

fn hb_ps(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value> {
    string([SEP])
}

fn hb_ospathdelimiters(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value> {
    string(if cfg!(windows) { "\\/:" } else { "/" })
}

/// Whether a part of a path is a drive (`c:`).
fn is_drive(part: &[u8]) -> bool {
    cfg!(windows) && part.last() == Some(&b':')
}

/// `hb_DirSepAdd()` of Harbour.
fn with_sep(mut dir: Vec<u8>) -> Vec<u8> {
    if dir.last().is_some_and(|&b| b != SEP) && !is_drive(&dir) {
        dir.push(SEP);
    }
    dir
}

/// The path without its last separators; a root keeps its own.
fn without_sep(mut dir: Vec<u8>) -> Vec<u8> {
    while dir.len() > 1 && dir.last() == Some(&SEP) {
        let rest = &dir[..dir.len() - 1];
        if rest == [SEP] || is_drive(rest) {
            break;
        }
        dir.pop();
    }
    dir
}

/// The path without `.` parts, repeated separators and `dir/..` pairs. The
/// two separators at the start of a network path stay.
fn normalize(name: &[u8]) -> Vec<u8> {
    if name.is_empty() {
        return Vec::new();
    }
    let mut parts: Vec<&[u8]> = name.split(|&b| b == SEP).collect();
    for i in (0..parts.len()).rev() {
        let last = i + 1 == parts.len();
        let part = parts[i];
        if part == b"." || (part.is_empty() && !last && i > 0 && (i > 1 || !parts[0].is_empty())) {
            parts.remove(i);
        } else if !part.is_empty() && part != PARENT && !is_drive(part) && !last && parts[i + 1] == PARENT {
            parts.drain(i..i + 2);
        }
    }
    let joined = parts.join(&SEP);
    if joined.is_empty() {
        vec![b'.', SEP]
    } else {
        joined
    }
}

/// `name` as seen from the directory of `base`; an absolute name stays.
fn join(base: &[u8], name: &[u8]) -> Vec<u8> {
    let (dir, _, _) = split_name(base);
    let absolute = name.first().is_some_and(|&b| is_delimiter(b)) || (cfg!(windows) && name.get(1) == Some(&b':'));
    if absolute {
        return name.to_vec();
    }
    [dir, name].concat()
}

/// hb_PathNormalize( cPath ).
fn hb_pathnormalize(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    string(normalize(text(args, 0).unwrap_or(b"")))
}

/// hb_PathJoin( cBase, cPath ): a relative path placed in the directory of
/// cBase.
fn hb_pathjoin(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let Some(name) = text(args, 1) else {
        return string("");
    };
    string(join(text(args, 0).unwrap_or(b""), name))
}

/// The directories of a path and its file name.
fn path_parts(name: &[u8]) -> (Vec<&[u8]>, &[u8]) {
    let (dir, _, _) = split_name(name);
    let file = &name[dir.len()..];
    (dir.split(|&b| b == SEP).collect(), file)
}

/// The parts from index `from` on and the file name, after `prefix`.
fn rest_of(parts: &[&[u8]], from: usize, file: &[u8], prefix: &[u8]) -> Vec<u8> {
    if from >= parts.len() {
        return Vec::new();
    }
    let mut dir = with_sep(prefix.to_vec());
    let more = from + 1 < parts.len();
    for part in &parts[from..] {
        dir.extend_from_slice(part);
        if more {
            dir.push(SEP);
        }
    }
    let mut out = without_sep(dir);
    if !file.is_empty() && out.last().is_some_and(|&b| !is_delimiter(b)) {
        out.push(SEP);
    }
    out.extend_from_slice(file);
    out
}

/// hb_PathRelativize( cBase, cTarget, [lForce] ): cTarget as seen from the
/// directory cBase. When cTarget lies outside of it, the path with `..` is
/// used only if that directory exists and lForce is not .F.
fn hb_pathrelativize(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let (Some(base), Some(target)) = (text(args, 0), text(args, 1)) else {
        return string("");
    };
    let start = super::args::dir_base(ctx);
    let base = join(&start, &with_sep(base.to_vec()));
    let target = join(&start, target);
    let (base_parts, _) = path_parts(&base);
    let (parts, file) = path_parts(&target);

    let same = |a: &[u8], b: &[u8]| if cfg!(windows) { a.eq_ignore_ascii_case(b) } else { a == b };
    let mut common = base_parts.iter().zip(&parts).take_while(|(a, b)| same(a, b)).count();
    if common == parts.len() && common == base_parts.len() {
        common -= 1;
    }
    if common + 1 == base_parts.len() {
        return string(rest_of(&parts, common, file, b""));
    }
    let drives = common == 0 && (is_drive(base_parts[0]) || is_drive(parts[0]));
    if !drives && !matches!(args.get(2), Some(Value::Logical(false))) {
        let up = [b'.', b'.', SEP].repeat(base_parts.len().saturating_sub(common + 1));
        let relative = rest_of(&parts, common, file, &up);
        let full = [&base[..], &relative].concat();
        if path(ctx, &full).is_dir() {
            return string(relative);
        }
    }
    string(target)
}

/// hb_DirSepDel( cDir ).
fn hb_dirsepdel(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    string(without_sep(text(args, 0).unwrap_or(b"").to_vec()))
}

/// hb_DirSepToOS( cPath ): the separators of other systems replaced.
fn hb_dirseptoos(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let other = if SEP == b'\\' { b'/' } else { b'\\' };
    let mut name = text(args, 0).unwrap_or(b"").to_vec();
    name.iter_mut().filter(|b| **b == other).for_each(|b| *b = SEP);
    string(name)
}

/// hb_FNameExtSetDef( cFile, cExt ): the name with the extension, unless it
/// has one.
fn hb_fnameextsetdef(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let mut name = text(args, 0).unwrap_or(b"").to_vec();
    let ext = text(args, 1).unwrap_or(b"");
    if split_name(&name).2.is_empty() && !ext.is_empty() {
        if ext[0] != b'.' {
            name.push(b'.');
        }
        name.extend_from_slice(ext);
    }
    string(name)
}

/// hb_FileMatch( cFile, cMask ): whether a name fits a mask, by the rules
/// of the system.
fn hb_filematch(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    logical(match (text(args, 0), text(args, 1)) {
        (Some(name), Some(mask)) => fs::wild_match_hidden(mask, name),
        _ => false,
    })
}

// ----- current directory ---------------------------------------------------

/// hb_cwd( [cNewDir] ): the current directory with the drive and a
/// separator at the end; cNewDir becomes the current one.
fn hb_cwd(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let result = std::env::current_dir();
    let dir = ctx.files.run(result).unwrap_or_default();
    let old = with_sep(fs::name_bytes(dir.as_os_str(), ctx.settings.codepage));
    if let Some(name) = text(args, 0) {
        let result = std::env::set_current_dir(path(ctx, name));
        ctx.files.run(result);
    }
    string(old)
}

/// hb_CurDrive( [cNewDrive] ): the letter of the current drive, "" on
/// systems without drives.
fn hb_curdrive(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let old = if cfg!(windows) { current_drive() } else { None };
    if let (Some(_), Some(letter)) = (old, drive_letter(args)) {
        let result = std::env::set_current_dir(format!("{}:", letter as char));
        if ctx.files.run(result).is_none() {
            return Err(RtError::base(gen::OPEN, 6001, "HB_CURDRIVE", args)
                .with_flags(flags::CAN_DEFAULT | flags::CAN_RETRY)
                .with_result(Value::string(old.map_or(Vec::new(), |c| vec![c]))));
        }
    }
    string(old.map_or(Vec::new(), |c| vec![c]))
}

/// CurDirX( [cDrive] ): the current directory with its drive and with
/// separators at both ends.
fn curdirx(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let dir = match drive_letter(args) {
        Some(letter) if cfg!(windows) => std::path::absolute(format!("{}:", letter as char)),
        _ => std::env::current_dir(),
    };
    let dir = dir.unwrap_or_default();
    string(with_sep(fs::name_bytes(dir.as_os_str(), ctx.settings.codepage)))
}

/// DefPath(): SET DEFAULT with a separator at the end.
fn defpath(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value> {
    let mut dir = fs::default_dir();
    if cfg!(windows) && dir.len() == 1 && dir[0] != SEP {
        dir.push(b':');
    }
    string(with_sep(dir))
}

// ----- directories ---------------------------------------------------------

/// hb_DirExists( cDir ).
fn hb_direxists(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    logical(text(args, 0).is_some_and(|name| path(ctx, name).is_dir()))
}

/// hb_FNameExists( cName ): a file or a directory.
fn hb_fnameexists(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    logical(text(args, 0).is_some_and(|name| path(ctx, name).exists()))
}

fn hb_dircreate(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    dir_op(ctx, args, |p| std::fs::create_dir(p))
}

fn hb_dirdelete(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    dir_op(ctx, args, |p| std::fs::remove_dir(p))
}

/// hb_DirBuild( cDir ): creates the directory with the ones above it.
fn hb_dirbuild(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    logical(text(args, 0).is_some_and(|name| {
        let name = normalize(name);
        name.is_empty() || std::fs::create_dir_all(path(ctx, &name)).is_ok()
    }))
}

/// hb_DirUnbuild( cDir ): removes the directory and the ones above it as
/// they are written in cDir; .F. at the first one that cannot be removed.
fn hb_dirunbuild(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let Some(name) = text(args, 0) else {
        return logical(false);
    };
    if !path(ctx, name).is_dir() {
        return logical(true);
    }
    let mut dir = without_sep(name.to_vec());
    while !dir.is_empty() && !is_drive(&dir) {
        let os = path(ctx, &dir);
        if os.is_dir() && std::fs::remove_dir(&os).is_err() {
            return logical(false);
        }
        let Some(sep) = dir.iter().rposition(|&b| b == SEP) else {
            break;
        };
        dir.truncate(sep);
    }
    logical(true)
}

/// Removes a file or an empty directory even when it is read only.
fn remove(path: &Path) -> std::io::Result<()> {
    let meta = std::fs::symlink_metadata(path)?;
    if cfg!(windows) && meta.permissions().readonly() {
        crate::disk::set_attributes(path, 0);
    }
    if meta.is_dir() {
        std::fs::remove_dir(path)
    } else {
        // A link to a directory needs remove_dir() on Windows.
        std::fs::remove_file(path).or_else(|e| if cfg!(windows) { std::fs::remove_dir(path) } else { Err(e) })
    }
}

/// Removes a directory with all it holds. Links are removed, not followed.
fn remove_tree(dir: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            remove_tree(&entry.path())?;
        } else {
            remove(&entry.path())?;
        }
    }
    remove(dir)
}

/// hb_DirRemoveAll( cDir ): the directory with all files in it; .T. also
/// when there is no such directory.
fn hb_dirremoveall(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let dir = match text(args, 0) {
        Some(name) if !name.is_empty() => path(ctx, name),
        _ => return logical(true),
    };
    logical(!dir.is_dir() || remove_tree(&dir).is_ok())
}

/// The directory for temporary files, with a separator at the end.
fn temp_dir(ctx: &Ctx<'_>) -> Vec<u8> {
    let dir = std::env::temp_dir();
    with_sep(fs::name_bytes(dir.as_os_str(), ctx.settings.codepage))
}

fn hb_dirtemp(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value> {
    string(temp_dir(ctx))
}

fn is_dots(name: &[u8]) -> bool {
    name == b"." || name == PARENT
}

/// How a tree of directories is listed.
struct Scan<'a> {
    mask: &'a [u8],
    /// `HB_FA_*` bits of entries that are listed besides plain files.
    attr: u32,
    ignore_case: bool,
    recursive: bool,
}

impl Scan<'_> {
    fn hidden(&self, entry: &Found) -> bool {
        (fa::HIDDEN | fa::SYSTEM) & entry.attr & !self.attr != 0
    }

    fn matches(&self, name: &[u8]) -> bool {
        if self.ignore_case {
            fs::wild_match_hidden(&self.mask.to_ascii_uppercase(), &name.to_ascii_uppercase())
        } else {
            fs::wild_match_hidden(self.mask, name)
        }
    }

    /// Adds the entries of `dir`; their names get `prefix`.
    fn run(&self, ctx: &Ctx<'_>, dir: &Path, prefix: &[u8], out: &mut Vec<(Vec<u8>, Found)>) {
        for entry in fs::entries(dir) {
            let name = fs::name_bytes(&entry.name, ctx.settings.codepage);
            let is_dir = entry.attr & fa::DIRECTORY != 0;
            // `.` and `..` are never hidden.
            if self.hidden(&entry) && !is_dots(&name) {
                continue;
            }
            let full = [prefix, &name].concat();
            // A link to a directory is listed but not entered, so that a
            // link to a directory above does not go round for ever.
            let enter = self.recursive && is_dir && !is_dots(&name) && entry.attr & fa::REPARSE == 0;
            let sub = dir.join(&entry.name);
            if self.matches(&name) && (!is_dir || self.attr & fa::DIRECTORY != 0) {
                out.push((full.clone(), entry));
            }
            if enter {
                self.run(ctx, &sub, &[&full[..], &[SEP]].concat(), out);
            }
        }
    }
}

const ALL: &[u8] = if cfg!(windows) { b"*.*" } else { b"*" };

fn rows(ctx: &mut Ctx<'_>, found: Vec<(Vec<u8>, Found)>) -> Value {
    let rows = found.into_iter().map(|(name, entry)| entry_row(ctx, name, &entry)).collect();
    ctx.heap.array(rows)
}

/// The entries of one directory that fit a mask with a path; an empty mask
/// or the last separator stands for all.
fn listing(ctx: &Ctx<'_>, args: &[Value]) -> Vec<(Vec<u8>, Found)> {
    let (dir, mask) = fs::split_mask(text(args, 0).unwrap_or(b""));
    let scan = Scan {
        mask: if mask.is_empty() { ALL } else { mask },
        attr: fs::attr_encode(text(args, 1).unwrap_or(b"")),
        ignore_case: false,
        recursive: false,
    };
    let mut found = Vec::new();
    scan.run(ctx, &path(ctx, dir), b"", &mut found);
    found
}

/// hb_Directory( [cMask], [cAttr] ) and hb_vfDirectory(): Directory() as
/// Harbour has it. On Unix it differs from the one of xHarbour in `.`, `..`
/// and in the names with a dot at the start.
fn hb_directory(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let found = listing(ctx, args);
    Ok(rows(ctx, found))
}

/// hb_DirScan( [cDir], [cMask], [cAttr] ): Directory() of a whole tree; the
/// names are relative to cDir.
fn hb_dirscan(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let dir = with_sep(text(args, 0).unwrap_or(b"").to_vec());
    let scan = Scan {
        mask: text(args, 1).unwrap_or(ALL),
        attr: fs::attr_encode(text(args, 2).unwrap_or(b"")),
        ignore_case: false,
        recursive: true,
    };
    let mut found = Vec::new();
    scan.run(ctx, &path(ctx, &dir), b"", &mut found);
    Ok(rows(ctx, found))
}

/// DirectoryRecurse( cMask, [cAttr], [lMatchCase] ): the files of a tree
/// with their whole paths; of cAttr only H and S count.
fn directoryrecurse(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let Some(mask) = text(args, 0) else {
        return Ok(ctx.heap.array(Vec::new()));
    };
    let (dir, file) = fs::split_mask(mask);
    let os = std::path::absolute(if dir.is_empty() { PathBuf::from(".") } else { path(ctx, dir) });
    let dir = with_sep(fs::name_bytes(os.unwrap_or_default().as_os_str(), ctx.settings.codepage));
    let scan = Scan {
        mask: if file == b"*.*" { ALL } else { file },
        attr: fs::attr_encode(text(args, 1).unwrap_or(b"")) & (fa::HIDDEN | fa::SYSTEM),
        ignore_case: !matches!(args.get(2), Some(Value::Logical(true))),
        recursive: true,
    };
    let mut found = Vec::new();
    scan.run(ctx, &path(ctx, &dir), &dir, &mut found);
    Ok(rows(ctx, found))
}

// ----- files ---------------------------------------------------------------

/// hb_FileDelete( cMask, [cAttr] ): deletes the files that fit the mask,
/// also read only ones; .T. when at least one was deleted.
fn hb_filedelete(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let mask = match text(args, 0) {
        Some(mask) if !mask.is_empty() && !path(ctx, mask).is_dir() => mask,
        _ => return logical(false),
    };
    let dir = path(ctx, fs::split_mask(mask).0);
    let mut any = false;
    for (_, entry) in listing(ctx, args) {
        if entry.attr & fa::DIRECTORY == 0 {
            any |= remove(&dir.join(&entry.name)).is_ok();
        }
    }
    logical(any)
}

/// hb_FCopy( cSource, cTarget ): 0, or -1 and FError().
fn hb_fcopy(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let (Some(from), Some(to)) = (text(args, 0), text(args, 1)) else {
        ctx.files.error = dos::FILE_NOT_FOUND;
        return Ok(int(-1));
    };
    let (from, to) = (path(ctx, from), path(ctx, to));
    let result = copy(&from, &to);
    Ok(int(ctx.files.run(result).map_or(-1, |()| 0)))
}

/// Copies the data and the attributes; the new file gets the current time.
pub(super) fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut source = std::fs::File::open(from)?;
    // Opening the target truncates it, so a copy to itself would lose the
    // file.
    if let (Ok(a), Ok(b)) = (from.canonicalize(), to.canonicalize()) {
        if a == b {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
    }
    let mut target = std::fs::File::create(to)?;
    std::io::copy(&mut source, &mut target)?;
    drop(target);
    std::fs::set_permissions(to, source.metadata()?.permissions())
}

/// hb_FGetDateTime( cFile, @tTime ) or ( cFile, @dDate, @cTime ).
fn hb_fgetdatetime(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let name = path(ctx, text(args, 0).unwrap_or(b""));
    let result = std::fs::metadata(name).and_then(|m| m.modified());
    let stamp = ctx.files.run(result).map(|time| {
        let since = time.duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        let (y, m, d, secs) = crate::clock::local_time(since.as_secs() as i64);
        (date::encode(y, m, d), secs as i32 * 1000 + since.subsec_millis() as i32)
    });
    let (julian, millis) = stamp.unwrap_or((0, 0));
    if matches!(ctx.refs.get(2), Some(Value::Ref(_))) {
        let s = millis / 1000;
        let mut time = format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60);
        if millis % 1000 != 0 {
            time.push_str(&format!(".{:03}", millis % 1000));
        }
        ctx.set_ref(1, Value::Date(julian));
        ctx.set_ref(2, Value::string(if stamp.is_some() { time.into_bytes() } else { Vec::new() }));
    } else {
        ctx.set_ref(1, Value::Timestamp { julian, millis });
    }
    logical(stamp.is_some())
}

/// hb_FSetDateTime( cFile, [tTime] ) or ( cFile, [dDate], [cTime] ): a part
/// that is missing is taken from the clock.
fn hb_fsetdatetime(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let name = path(ctx, text(args, 0).unwrap_or(b""));
    let (julian, millis) = match args.get(1) {
        Some(Value::Timestamp { julian, millis }) => (Some(*julian), Some(*millis)),
        other => {
            let julian = if let Some(Value::Date(j)) = other { Some(*j) } else { None };
            (julian, text(args, 2).and_then(super::datehb::time_millis))
        }
    };
    let julian = julian.filter(|&j| j > 0);
    let result = std::fs::OpenOptions::new()
        .read(true)
        .write(cfg!(windows))
        .open(name)
        .and_then(|file| {
            let time = if julian.is_none() && millis.is_none() {
                std::time::SystemTime::now()
            } else {
                file_time(julian, millis).ok_or(std::io::ErrorKind::InvalidInput)?
            };
            file.set_times(std::fs::FileTimes::new().set_accessed(time).set_modified(time))
        });
    logical(ctx.files.run(result).is_some())
}

/// A local date and time of day as the time of a file.
pub(super) fn file_time(julian: Option<i32>, millis: Option<i32>) -> Option<std::time::SystemTime> {
    let (year, month, day, now) = crate::clock::local_now();
    let (year, month, day) = julian.map_or((year, month, day), |j| {
        let (y, m, d) = date::decode(j);
        (i64::from(y), i64::from(m), i64::from(d))
    });
    let (secs, part) = millis.map_or((now / 1000, 0), |m| (i64::from(m / 1000), (m % 1000) as u32));
    let unix = crate::clock::unix_secs(year, month, day, secs)?;
    let part = std::time::Duration::from_millis(u64::from(part));
    let whole = std::time::Duration::from_secs(unix.unsigned_abs());
    let epoch = std::time::UNIX_EPOCH;
    let base = if unix < 0 { epoch.checked_sub(whole) } else { epoch.checked_add(whole) };
    base.and_then(|t| t.checked_add(part))
}

/// hb_FSetAttr( cFile, nAttr ): the HB_FA_* attributes; on Unix the access
/// rights made of them.
fn hb_fsetattr(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let name = path(ctx, text(args, 0).unwrap_or(b""));
    let result = fs::set_attributes(&name, num(args, 1).unwrap_or(0) as u32);
    logical(ctx.files.run(result).is_some())
}

/// Creates a new file `<prefix>XXXXXX<ext>`: the handle and the name.
fn temp_file(ctx: &mut Ctx<'_>, dir: Option<&[u8]>, prefix: &[u8], ext: &[u8], attr: u32) -> (i64, Vec<u8>) {
    const LETTERS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let dir = match dir {
        Some(dir) if !dir.is_empty() => with_sep(dir.to_vec()),
        _ => temp_dir(ctx),
    };
    for _ in 0..99 {
        let mut name = [&dir[..], prefix].concat();
        for _ in 0..6 {
            name.push(LETTERS[(ct::random(&mut ctx.settings.ct) * 36.0) as usize % 36]);
        }
        name.extend_from_slice(ext);
        let os = path(ctx, &name);
        let handle = ctx.files.create(os, attr, fs::fo::EXCL | fs::fo::EXCLUSIVE);
        if handle != -1 {
            return (handle, name);
        }
        if ctx.files.error == dos::PATH_NOT_FOUND || !path(ctx, &dir).is_dir() {
            break;
        }
    }
    (-1, Vec::new())
}

/// hb_FTempCreate( [cDir], [cPrefix], [nAttr], [@cName] ): the handle of a
/// new file, or -1.
fn hb_ftempcreate(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let prefix = text(args, 1).unwrap_or(if cfg!(windows) { b"hb" } else { b"" });
    let attr = num(args, 2).unwrap_or(0) as u32;
    let ext: &[u8] = if cfg!(windows) { b".tmp" } else { b"" };
    let (handle, name) = temp_file(ctx, text(args, 0), prefix, ext, attr);
    ctx.set_ref(3, Value::string(name));
    Ok(int(handle))
}

/// hb_FTempCreateEx( [@cName], [cDir], [cPrefix], [cExt], [nAttr] ).
pub(super) fn hb_ftempcreateex(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let part = |n| text(args, n).unwrap_or(b"");
    let attr = num(args, 4).unwrap_or(0) as u32;
    let (handle, name) = temp_file(ctx, text(args, 1), part(2), part(3), attr);
    ctx.set_ref(0, Value::string(name));
    Ok(int(handle))
}

/// hb_FReadLen( nHandle, nBytes ): the bytes read; unlike FReadStr() it
/// does not stop at Chr( 0 ).
fn hb_freadlen(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let (Some(handle), Some(count @ 1..)) = (num(args, 0), num(args, 1)) else {
        ctx.files.error = 0;
        return string("");
    };
    let mut data = Vec::new();
    while data.len() < count as usize {
        // In blocks, so that a huge nBytes does not take the memory.
        let start = data.len();
        let block = (count as usize - start).min(1 << 16);
        data.resize(start + block, 0);
        let read = ctx.files.read(handle, &mut data[start..]);
        data.truncate(start + read);
        if read < block {
            break;
        }
    }
    string(data)
}

/// HB_FReadLine( nHandle, @cLine, [cEnd | aEnds], [nBlock] ): the text up
/// to the nearest line end goes to cLine; 0, or -1 when the file ended
/// before a line end was found.
fn hb_freadline(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let by_ref = matches!(ctx.refs.get(1), Some(Value::Ref(_)));
    let ends: Vec<Vec<u8>> = match args.get(2) {
        Some(Value::String(s, _)) => vec![s.to_vec()],
        Some(Value::Array(a)) => ctx
            .heap
            .items(*a)
            .iter()
            .map(|v| if let Value::String(s, _) = v { s.to_vec() } else { Vec::new() })
            .collect(),
        _ => vec![b"\r\n".to_vec()],
    };
    let (Some(handle), true, false) = (num(args, 0), by_ref, ends.is_empty()) else {
        return Err(RtError::arg(3012, "FREADLINE", &param_errors(args, 4)));
    };
    let block = num(args, 3).filter(|&n| n >= 10).unwrap_or(4096) as usize;
    let mut data = Vec::new();
    let mut from = 0;
    loop {
        let start = data.len();
        data.resize(start + block, 0);
        let read = ctx.files.read(handle, &mut data[start..]);
        data.truncate(start + read);
        while from < data.len() {
            from += 1;
            let end = ends.iter().find(|e| !e.is_empty() && data[..from].ends_with(e));
            if let Some(end) = end {
                ctx.files.seek(handle, from as i64 - data.len() as i64, 1);
                data.truncate(from - end.len());
                ctx.set_ref(1, Value::string(data));
                return Ok(int(0));
            }
        }
        if read == 0 {
            ctx.set_ref(1, Value::string(data));
            return Ok(int(-1));
        }
    }
}

fn lock_range(args: &[Value]) -> Option<(i64, u64, u64)> {
    let (handle, start, len) = (num(args, 0)?, num(args, 1)?, num(args, 2)?);
    Some((handle, u64::try_from(start).ok()?, u64::try_from(len).ok()?))
}

/// hb_FLock( nHandle, nStart, nLen, [nMode] ): locks a range of bytes;
/// nMode of FLX_SHARED (0x100) and FLX_WAIT (0x200).
pub(super) fn hb_flock(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let Some((handle, start, len)) = lock_range(args) else {
        ctx.files.error = 0;
        return logical(false);
    };
    let mode = num(args, 3).unwrap_or(0);
    let mode = LockMode { exclusive: mode & 0x100 == 0, wait: mode & 0x200 != 0 };
    logical(ctx.files.lock(handle, start, len, Some(mode)))
}

/// hb_FUnlock( nHandle, nStart, nLen ).
pub(super) fn hb_funlock(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let Some((handle, start, len)) = lock_range(args) else {
        ctx.files.error = 0;
        return logical(false);
    };
    logical(ctx.files.lock(handle, start, len, None))
}

// ----- delimited text ------------------------------------------------------

/// The lines of a text file as the FParse functions read them: they end at
/// LF or `Chr( 26 )` and lose every CR.
fn text_lines(ctx: &Ctx<'_>, args: &[Value]) -> Option<Vec<Vec<u8>>> {
    let name = text(args, 0).filter(|n| !n.is_empty())?;
    let data = std::fs::read(path(ctx, name)).ok()?;
    let mut lines: Vec<Vec<u8>> = data
        .split_inclusive(|&b| b == b'\n')
        .flat_map(|line| line.split(|&b| b == 26))
        .map(|line| line.iter().copied().filter(|&b| b != b'\r').collect())
        .collect();
    for line in &mut lines {
        if line.last() == Some(&b'\n') {
            line.pop();
        }
    }
    if data.last() == Some(&26) {
        lines.pop();
    }
    Some(lines)
}

fn delimiter(args: &[Value]) -> u8 {
    text(args, 1).map_or(b',', |d| d.first().copied().unwrap_or(0))
}

/// The words of a line; empty ones are left out.
fn words(line: &[u8], delimiter: u8) -> impl Iterator<Item = &[u8]> {
    line.split(move |&b| b == delimiter).filter(|w| !w.is_empty())
}

/// `hb_ParseLine()`: the fields of a line. A field may stand in quotes and
/// hold the delimiter then. As in xHarbour a quote inside of a field
/// replaces the character before it, and a field after a quoted one with
/// a space before the delimiter is read up to the next delimiter.
fn parse_line(line: &[u8], delimiter: u8) -> Vec<Vec<u8>> {
    let line = line.split(|&b| b == 0).next().unwrap_or_default();
    let mut fields: Vec<Vec<u8>> = Vec::new();
    let mut i = 0;
    while i < line.len() {
        let mut field = Vec::new();
        if line[i] == b'"' {
            let end = line[i + 1..].iter().position(|&b| b == b'"').map_or(line.len(), |p| i + 1 + p);
            field.extend_from_slice(&line[i + 1..end]);
            i = end + 1;
        } else if line[i] == delimiter {
            if i > 0 && !fields.is_empty() && line[i - 1] != delimiter {
                i += 1;
                field.extend(line.get(i));
                i += 1;
                while i < line.len() && line[i] != delimiter {
                    field.push(line[i]);
                    i += 1;
                }
            }
        } else {
            field.push(line[i]);
            i += 1;
            while i < line.len() && line[i] != delimiter {
                if line[i] == b'"' {
                    field.pop();
                    field.extend(line.get(i + 1));
                    i += 2;
                    while i < line.len() && line[i - 1] != b'"' && line[i] != b'"' {
                        field.push(line[i]);
                        i += 1;
                    }
                } else {
                    field.push(line[i]);
                }
                i += 1;
            }
        }
        fields.push(field);
        i += 1;
    }
    if line.last() == Some(&delimiter) {
        fields.push(Vec::new());
    }
    fields
}

fn string_array(ctx: &mut Ctx<'_>, fields: Vec<Vec<u8>>) -> Value {
    ctx.heap.array(fields.into_iter().map(Value::string).collect())
}

/// FParse( cFile, [cDelimiter] ): an array of lines, each of them an array
/// of its words.
fn fparse(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let delimiter = delimiter(args);
    let lines = text_lines(ctx, args).unwrap_or_default();
    let rows = lines
        .iter()
        .map(|line| string_array(ctx, words(line, delimiter).map(<[u8]>::to_vec).collect()))
        .collect();
    Ok(ctx.heap.array(rows))
}

/// FParseEx( cFile, [cDelimiter] ): FParse() that knows quoted and empty
/// fields.
fn fparseex(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let delimiter = delimiter(args);
    let lines = text_lines(ctx, args).unwrap_or_default();
    let rows = lines.iter().map(|line| string_array(ctx, parse_line(line, delimiter))).collect();
    Ok(ctx.heap.array(rows))
}

/// FParseLine( cLine, [cDelimiter], [@nFields] ).
fn fparseline(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let fields = text(args, 0).map_or(Vec::new(), |line| parse_line(line, delimiter(args)));
    ctx.set_ref(2, int(fields.len() as i64));
    Ok(string_array(ctx, fields))
}

/// FWordCount( cFile ): words between spaces.
fn fwordcount(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let lines = text_lines(ctx, args).unwrap_or_default();
    Ok(int(lines.iter().map(|line| words(line, b' ').count() as i64).sum()))
}

fn count_bytes(ctx: &Ctx<'_>, args: &[Value], counts: fn(u8) -> bool) -> Result<Value> {
    let data = text(args, 0).and_then(|name| std::fs::read(path(ctx, name)).ok()).unwrap_or_default();
    Ok(int(data.iter().filter(|&&b| counts(b)).count() as i64))
}

/// FLineCount( cFile ): the number of LF characters.
fn flinecount(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    count_bytes(ctx, args, |b| b == b'\n')
}

/// FCharCount( cFile ): the characters without spaces, tabs and line ends.
fn fcharcount(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    count_bytes(ctx, args, |b| !matches!(b, b'\n' | b'\r' | b' ' | b'\t'))
}

#[cfg(test)]
mod tests {
    use super::{normalize, parse_line, with_sep, without_sep, SEP};

    fn os(name: &str) -> Vec<u8> {
        name.bytes().map(|b| if b == b'/' { SEP } else { b }).collect()
    }

    #[test]
    fn normalized_paths() {
        for (name, expected) in [
            ("a/./b//c", "a/b/c"),
            ("a/b/../c/", "a/c/"),
            ("a/..", "./"),
            ("../a/..", ".."),
            ("/a/../../b", "/../b"),
            ("//host/x", "//host/x"),
            ("a/b/../..", "./"),
            ("", ""),
        ] {
            assert_eq!(normalize(&os(name)), os(expected), "{name}");
        }
    }

    #[test]
    fn separators() {
        assert_eq!(with_sep(os("a")), os("a/"));
        assert_eq!(with_sep(os("a/")), os("a/"));
        assert_eq!(with_sep(Vec::new()), os(""));
        assert_eq!(without_sep(os("a//")), os("a"));
        assert_eq!(without_sep(os("/")), os("/"));
        assert_eq!(without_sep(os("//")), os("//"));
    }

    #[test]
    fn fields() {
        let parse = |line: &str| parse_line(line.as_bytes(), b',').iter().map(|f| String::from_utf8_lossy(f).into_owned()).collect::<Vec<_>>();
        assert_eq!(parse("a,\"b,c\",,d,"), ["a", "b,c", "", "d", ""]);
        assert_eq!(parse(",x"), ["", "x"]);
        assert_eq!(parse("\"\",x"), ["", "x"]);
        assert_eq!(parse("ab\"cd\"e"), ["acde"]);
    }
}
