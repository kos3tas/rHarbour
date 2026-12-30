//! Low-level file access for the file functions (`FOpen()` and the
//! rest): a table of open files with xHarbour-like handles, the DOS error
//! code of the last operation, and directory search with wildcards.
//!
//! Follows xHarbour `source/rtl/filesys.c`, `fserror.c`, `hbffind.c`,
//! `file.c` and `direct.c`. File names are bytes of the runtime code page;
//! on Unix they go to the system unchanged, on Windows they are converted
//! through the code page's character set to Unicode.

use crate::codepage::Codepage;
use crate::flock::{self, LockMode};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;

/// `FO_*` flags of `fileio.ch`.
pub mod fo {
    pub const READ: u32 = 0;
    pub const WRITE: u32 = 1;
    pub const READWRITE: u32 = 2;
    pub const EXCLUSIVE: u32 = 0x10;
    pub const DENYWRITE: u32 = 0x20;
    pub const DENYREAD: u32 = 0x30;
    pub const DENYNONE: u32 = 0x40;
    pub const CREAT: u32 = 0x100;
    pub const TRUNC: u32 = 0x200;
    pub const EXCL: u32 = 0x400;
}

/// `FC_*` attributes of `fileio.ch`.
pub mod fc {
    pub const NORMAL: u32 = 0;
    pub const READONLY: u32 = 1;
    pub const HIDDEN: u32 = 2;
    pub const SYSTEM: u32 = 4;
    pub const TEMPORARY: u32 = 8;
}

/// `HB_FA_*` attributes of `hbapifs.h`; on Windows the same bits as
/// `FILE_ATTRIBUTE_*`.
pub mod fa {
    pub const READONLY: u32 = 0x1;
    pub const HIDDEN: u32 = 0x2;
    pub const SYSTEM: u32 = 0x4;
    pub const LABEL: u32 = 0x8;
    pub const DIRECTORY: u32 = 0x10;
    pub const ARCHIVE: u32 = 0x20;
    pub const DEVICE: u32 = 0x40;
    pub const NORMAL: u32 = 0x80;
    pub const TEMPORARY: u32 = 0x100;
    pub const SPARSE: u32 = 0x200;
    pub const REPARSE: u32 = 0x400;
    pub const COMPRESSED: u32 = 0x800;
    pub const OFFLINE: u32 = 0x1000;
    pub const NOTINDEXED: u32 = 0x2000;
    pub const ENCRYPTED: u32 = 0x4000;
    pub const VOLCOMP: u32 = 0x8000;
    pub const PINNED: u32 = 0x80000;
    pub const UNPINNED: u32 = 0x100000;
}

/// Attribute letters in the order of `hb_fsAttrDecode()` (Clipper's
/// `RHSVDA`, then the xHarbour extensions).
const ATTR_LETTERS: &[(u32, u8)] = &[
    (fa::READONLY, b'R'),
    (fa::HIDDEN, b'H'),
    (fa::SYSTEM, b'S'),
    (fa::LABEL, b'V'),
    (fa::DIRECTORY, b'D'),
    (fa::ARCHIVE, b'A'),
    (fa::NORMAL, b' '),
    (fa::ENCRYPTED, b'E'),
    (fa::TEMPORARY, b'T'),
    (fa::SPARSE, b'P'),
    (fa::REPARSE, b'L'),
    (fa::COMPRESSED, b'C'),
    (fa::OFFLINE, b'O'),
    (fa::NOTINDEXED, b'X'),
    (fa::DEVICE, b'I'),
    (fa::VOLCOMP, b'M'),
    (fa::PINNED, b'W'),
    (fa::UNPINNED, b'U'),
];

/// `hb_fsAttrEncode()`: attribute letters to `HB_FA_*` bits.
pub fn attr_encode(letters: &[u8]) -> u32 {
    letters.iter().fold(0, |mask, &ch| {
        let ch = ch.to_ascii_uppercase();
        mask | ATTR_LETTERS
            .iter()
            .find(|&&(_, letter)| letter == ch && letter != b' ')
            .map_or(0, |&(bit, _)| bit)
    })
}

/// `hb_fsAttrDecode()`: `HB_FA_*` bits to attribute letters.
pub fn attr_decode(mask: u32) -> Vec<u8> {
    ATTR_LETTERS
        .iter()
        .filter(|&&(bit, _)| mask & bit != 0)
        .map(|&(_, letter)| letter)
        .collect()
}

/// DOS error codes used directly by the runtime.
pub mod dos {
    pub const FILE_NOT_FOUND: u16 = 2;
    pub const PATH_NOT_FOUND: u16 = 3;
    pub const INVALID_HANDLE: u16 = 6;
    pub const INVALID_DATA: u16 = 13;
    pub const INVALID_PARAMETER: u16 = 87;
    pub const SEEK: u16 = 25;
    pub const LOCK_VIOLATION: u16 = 33;
}

/// `hb_errnoToDosError()` and its Windows counterpart: the DOS error code
/// of a failed operation.
pub fn dos_error(error: &io::Error) -> u16 {
    if let Some(code) = error.raw_os_error() {
        return os_to_dos(code);
    }
    match error.kind() {
        io::ErrorKind::NotFound => 2,
        io::ErrorKind::PermissionDenied => 5,
        io::ErrorKind::AlreadyExists => {
            if cfg!(windows) {
                80
            } else {
                32
            }
        }
        io::ErrorKind::InvalidInput => dos::INVALID_DATA,
        _ => 31,
    }
}

#[cfg(windows)]
fn os_to_dos(code: i32) -> u16 {
    // ERROR_ALREADY_EXISTS (183) reads as access denied; the other
    // Win32 codes up to 6 are the DOS codes themselves.
    match code {
        183 => 5,
        _ => code as u16,
    }
}

#[cfg(not(windows))]
fn os_to_dos(code: i32) -> u16 {
    // errno values of Linux, the BSDs and macOS agree for these.
    match code {
        2 => 2,        // ENOENT
        20 => 3,       // ENOTDIR
        23 | 24 => 4,  // ENFILE, EMFILE
        13 | 26 => 5,  // EACCES, ETXTBSY
        9 => 6,        // EBADF
        12 => 8,       // ENOMEM
        14 => 9,       // EFAULT
        22 => 13,      // EINVAL
        30 => 19,      // EROFS
        29 => 25,      // ESPIPE
        28 | 32 => 29, // ENOSPC, EPIPE
        17 => 32,      // EEXIST
        11 | 35 => 33, // EAGAIN (Linux 11, BSD and macOS 35)
        _ => code as u16,
    }
}

/// Applies the share mode of `FO_*` flags to `options` (Windows share
/// modes; nothing elsewhere).
pub fn share_mode(options: &mut OpenOptions, flags: u32) {
    sys::share(options, flags);
}

/// File name bytes to a path of the operating system.
pub fn os_path(name: &[u8], page: &Codepage) -> PathBuf {
    #[cfg(unix)]
    {
        let _ = page;
        use std::os::unix::ffi::OsStrExt;
        PathBuf::from(std::ffi::OsStr::from_bytes(name))
    }
    #[cfg(not(unix))]
    {
        let utf8 = crate::codepage::to_utf8(page, name);
        PathBuf::from(String::from_utf8_lossy(&utf8).into_owned())
    }
}

/// A file name of the operating system as bytes of the runtime.
pub fn name_bytes(name: &std::ffi::OsStr, page: &Codepage) -> Vec<u8> {
    #[cfg(unix)]
    {
        let _ = page;
        use std::os::unix::ffi::OsStrExt;
        name.as_bytes().to_vec()
    }
    #[cfg(not(unix))]
    {
        crate::codepage::from_utf8(page, name.to_string_lossy().as_bytes())
    }
}

thread_local! {
    /// `SET DEFAULT` and the directories of `SET PATH`.
    static SEARCH: std::cell::RefCell<(Vec<u8>, Vec<Vec<u8>>)> =
        const { std::cell::RefCell::new((Vec::new(), Vec::new())) };
}

/// Both for a new thread, which starts with those of its parent.
pub fn search_state() -> (Vec<u8>, Vec<Vec<u8>>) {
    SEARCH.with_borrow(Clone::clone)
}

pub fn set_search_state(state: (Vec<u8>, Vec<Vec<u8>>)) {
    SEARCH.set(state);
}

/// `Set( _SET_DEFAULT )`.
pub fn default_dir() -> Vec<u8> {
    SEARCH.with(|s| s.borrow().0.clone())
}

pub fn set_default_dir(dir: &[u8]) {
    SEARCH.with(|s| s.borrow_mut().0 = dir.to_vec());
}

/// `hb_fsAddSearchPath()`: `SET PATH` splits at `;` and `,` (and at `:`
/// on Unix, where it is no drive letter); spaces around the parts go.
pub fn set_search_path(path: &[u8]) {
    let parts = path
        .split(|c| *c == b';' || *c == b',' || (cfg!(unix) && *c == b':'))
        .map(<[u8]>::trim_ascii)
        .filter(|p| !p.is_empty())
        .map(<[u8]>::to_vec)
        .collect();
    SEARCH.with(|s| s.borrow_mut().1 = parts);
}

fn is_delimiter(c: u8) -> bool {
    c == b'/' || (cfg!(windows) && (c == b'\\' || c == b':'))
}

/// `hb_fsFNameMerge()` of a directory and a name.
fn join(dir: &[u8], name: &[u8]) -> Vec<u8> {
    let mut out = dir.to_vec();
    if !dir.last().is_some_and(|c| is_delimiter(*c)) {
        out.push(std::path::MAIN_SEPARATOR as u8);
    }
    out.extend_from_slice(name);
    out
}

/// The name has a directory or a drive.
fn has_dir(name: &[u8]) -> bool {
    name.iter().any(|c| is_delimiter(*c))
}

/// `hb_fsExtName()` with `FXO_DEFAULTS`: a file name without a directory
/// is looked for in `SET DEFAULT`, then in the directories of `SET PATH`;
/// when it is in none, it belongs to `SET DEFAULT` (where a new file is
/// created).
pub fn with_defaults(name: &[u8], page: &Codepage) -> Vec<u8> {
    if name.is_empty() || has_dir(name) {
        return name.to_vec();
    }
    SEARCH.with(|s| {
        let s = s.borrow();
        let (default, path) = (&s.0, &s.1);
        if default.is_empty() && path.is_empty() {
            return name.to_vec();
        }
        let first = if default.is_empty() {
            name.to_vec()
        } else {
            join(default, name)
        };
        if os_path(&first, page).exists() {
            return first;
        }
        for dir in path {
            let candidate = join(dir, name);
            if os_path(&candidate, page).exists() {
                return candidate;
            }
        }
        first
    })
}

/// `SET DEFAULT` alone (`__MVSave()`, `SET ALTERNATE TO`).
pub fn with_default_dir(name: &[u8]) -> Vec<u8> {
    if name.is_empty() || has_dir(name) {
        return name.to_vec();
    }
    SEARCH.with(|s| {
        let default = &s.borrow().0;
        if default.is_empty() {
            name.to_vec()
        } else {
            join(default, name)
        }
    })
}

/// `hb_spFile()`: whether the file exists in the current directory, in
/// `SET DEFAULT` or `SET PATH`; returns the name found.
pub fn find_on_path(name: &[u8], page: &Codepage) -> Option<Vec<u8>> {
    if file_exists(name, page) {
        return Some(name.to_vec());
    }
    if has_dir(name) {
        return None;
    }
    SEARCH.with(|s| {
        let s = s.borrow();
        std::iter::once(&s.0)
            .filter(|d| !d.is_empty())
            .chain(s.1.iter())
            .map(|dir| join(dir, name))
            .find(|candidate| file_exists(candidate, page))
    })
}

/// Handle numbers 0, 1 and 2 are the standard input, output and error.
pub const FIRST_HANDLE: i64 = 3;

/// Open files of the program and the error of the last file operation.
#[derive(Debug, Default)]
pub struct Files {
    /// Slot `i` holds handle `FIRST_HANDLE + i`.
    open: Vec<Option<File>>,
    /// Handles of pipes; a read of them gives what has come.
    pipes: Vec<i64>,
    /// DOS error code of the last operation (`hb_fsError()`).
    pub error: u16,
}

impl Files {
    fn result<T>(&mut self, result: io::Result<T>) -> Option<T> {
        match result {
            Ok(value) => {
                self.error = 0;
                Some(value)
            }
            Err(e) => {
                self.error = dos_error(&e);
                None
            }
        }
    }

    fn file(&mut self, handle: i64) -> Option<&mut File> {
        let slot = usize::try_from(handle - FIRST_HANDLE).ok()?;
        self.open.get_mut(slot)?.as_mut()
    }

    /// Takes one end of a pipe to another program.
    pub fn add_pipe(&mut self, file: File) -> i64 {
        let handle = self.add(file);
        self.pipes.push(handle);
        handle
    }

    /// `hb_fsPipeRead()`: reads what waits in a pipe, after up to
    /// `timeout` milliseconds (negative: for ever); None at its end.
    pub fn read_pipe(&mut self, handle: i64, buffer: &mut [u8], timeout: i64) -> Option<usize> {
        let Some(file) = self.file(handle) else {
            self.error = dos::INVALID_HANDLE;
            return None;
        };
        match crate::pipe::wait_data(file, timeout) {
            crate::pipe::Waiting::Nothing => {
                self.error = 0;
                Some(0)
            }
            crate::pipe::Waiting::Closed(code) => {
                self.error = os_to_dos(code);
                None
            }
            crate::pipe::Waiting::Ready => {
                let result = file.read(buffer);
                self.result(result).filter(|&n| n > 0)
            }
        }
    }

    /// `hb_fsIsDevice()`: whether the handle is a terminal.
    pub fn is_device(&mut self, handle: i64) -> bool {
        self.error = 0;
        match handle {
            0 => crate::pipe::is_device(&io::stdin()),
            1 => crate::pipe::is_device(&io::stdout()),
            2 => crate::pipe::is_device(&io::stderr()),
            _ => match self.file(handle) {
                Some(file) => crate::pipe::is_device(file),
                None => {
                    self.error = dos::INVALID_HANDLE;
                    false
                }
            },
        }
    }

    fn add(&mut self, file: File) -> i64 {
        let slot = match self.open.iter().position(Option::is_none) {
            Some(slot) => {
                self.open[slot] = Some(file);
                slot
            }
            None => {
                self.open.push(Some(file));
                self.open.len() - 1
            }
        };
        FIRST_HANDLE + slot as i64
    }

    /// `hb_fsOpen()`: the handle, or -1.
    pub fn open(&mut self, path: PathBuf, flags: u32) -> i64 {
        let mut options = OpenOptions::new();
        match flags & 3 {
            fo::READ => options.read(true),
            fo::WRITE => options.write(true),
            fo::READWRITE => options.read(true).write(true),
            _ => {
                self.error = dos::INVALID_DATA;
                return -1;
            }
        };
        if flags & fo::CREAT != 0 {
            if flags & fo::EXCL != 0 {
                options.create_new(true);
            } else {
                options.create(true);
            }
            if flags & fo::READWRITE == 0 && flags & fo::WRITE == 0 {
                // Creating needs write access to the new file.
                options.write(true);
            }
        }
        if flags & fo::TRUNC != 0 {
            options.truncate(true).write(true);
        }
        sys::share(&mut options, flags);
        let result = options.open(path);
        match self.result(result) {
            Some(file) => self.add(file),
            None => -1,
        }
    }

    /// `hb_fsCreateEx()`: creates or truncates a file for reading and
    /// writing; `flags` may hold `FO_EXCL` and share modes.
    pub fn create(&mut self, path: PathBuf, attr: u32, flags: u32) -> i64 {
        let mut options = OpenOptions::new();
        options.read(true).write(true);
        if flags & fo::EXCL != 0 {
            options.create_new(true);
        } else {
            options.create(true).truncate(true);
        }
        sys::share(&mut options, flags);
        sys::create_attr(&mut options, attr);
        let result = options.open(path);
        match self.result(result) {
            Some(file) => self.add(file),
            None => -1,
        }
    }

    /// `hb_fsClose()`.
    pub fn close(&mut self, handle: i64) -> bool {
        if (0..FIRST_HANDLE).contains(&handle) {
            self.error = 0;
            return true;
        }
        self.pipes.retain(|&pipe| pipe != handle);
        let slot = usize::try_from(handle - FIRST_HANDLE).ok();
        match slot
            .and_then(|s| self.open.get_mut(s))
            .and_then(Option::take)
        {
            Some(_) => {
                self.error = 0;
                true
            }
            None => {
                self.error = dos::INVALID_HANDLE;
                false
            }
        }
    }

    /// `hb_fsReadLarge()`: fills `buffer` as far as the file allows.
    pub fn read(&mut self, handle: i64, buffer: &mut [u8]) -> usize {
        if handle == 0 {
            let result = read_full(&mut io::stdin().lock(), buffer);
            return self.result(result).unwrap_or(0);
        }
        let pipe = self.pipes.contains(&handle);
        let Some(file) = self.file(handle) else {
            self.error = dos::INVALID_HANDLE;
            return 0;
        };
        let result = if pipe { file.read(buffer) } else { read_full(file, buffer) };
        self.result(result).unwrap_or(0)
    }

    /// `hb_fsWriteLarge()`: writes `data`; no data truncates the file at
    /// the current position. Handle 1 writes to `out` (the console).
    pub fn write(&mut self, handle: i64, data: &[u8], out: &mut dyn Write) -> usize {
        let result = match handle {
            1 => out.write_all(data).map(|()| data.len()),
            2 => io::stderr().write_all(data).map(|()| data.len()),
            _ => {
                let Some(file) = self.file(handle) else {
                    self.error = dos::INVALID_HANDLE;
                    return 0;
                };
                if data.is_empty() {
                    file.stream_position()
                        .and_then(|pos| file.set_len(pos))
                        .map(|()| 0)
                } else {
                    file.write_all(data).map(|()| data.len())
                }
            }
        };
        self.result(result).unwrap_or(0)
    }

    /// `hb_fsSeekLarge()`: the new position; after an error the current
    /// one. A negative offset from the start is error 25.
    pub fn seek(&mut self, handle: i64, offset: i64, whence: u32) -> i64 {
        let Some(file) = self.file(handle) else {
            self.error = dos::INVALID_HANDLE;
            return -1;
        };
        let target = match whence {
            1 => SeekFrom::Current(offset),
            2 => SeekFrom::End(offset),
            _ if offset < 0 => {
                let pos = file.stream_position().map_or(-1, |p| p as i64);
                self.error = dos::SEEK;
                return pos;
            }
            _ => SeekFrom::Start(offset as u64),
        };
        let (pos, error) = match file.seek(target) {
            Ok(pos) => (pos as i64, 0),
            Err(e) => (
                file.stream_position().map_or(-1, |p| p as i64),
                dos_error(&e),
            ),
        };
        self.error = error;
        pos
    }

    /// `hb_fsEof()`: whether the position is at or past the end.
    pub fn eof(&mut self, handle: i64) -> bool {
        let Some(file) = self.file(handle) else {
            self.error = dos::INVALID_HANDLE;
            return true;
        };
        let result = file
            .stream_position()
            .and_then(|pos| file.metadata().map(|m| pos >= m.len()));
        self.result(result).unwrap_or(true)
    }

    /// `hb_fsTruncAt()`: ends the file at the offset.
    pub fn truncate(&mut self, handle: i64, size: u64) -> bool {
        let Some(file) = self.file(handle) else {
            self.error = dos::INVALID_HANDLE;
            return false;
        };
        let result = file.set_len(size);
        self.result(result).is_some()
    }

    /// `hb_fsCommit()`.
    pub fn commit(&mut self, handle: i64) {
        let Some(file) = self.file(handle) else {
            self.error = dos::INVALID_HANDLE;
            return;
        };
        let result = file.sync_all();
        self.result(result);
    }

    /// `hb_fsLockLarge()`: locks a range of bytes, or unlocks it without a
    /// mode. A range that somebody else holds is error 33.
    pub fn lock(&mut self, handle: i64, start: u64, len: u64, mode: Option<LockMode>) -> bool {
        let Some(file) = self.file(handle) else {
            self.error = dos::INVALID_HANDLE;
            return false;
        };
        let done = match mode {
            Some(mode) => flock::lock(file, start, len, mode),
            None => flock::unlock(file, start, len),
        };
        self.error = if done { 0 } else { dos::LOCK_VIOLATION };
        done
    }

    /// Runs a file system operation and records its error.
    pub fn run<T>(&mut self, result: io::Result<T>) -> Option<T> {
        self.result(result)
    }
}

fn read_full(reader: &mut dyn Read, buffer: &mut [u8]) -> io::Result<usize> {
    let mut done = 0;
    while done < buffer.len() {
        match reader.read(&mut buffer[done..]) {
            Ok(0) => break,
            Ok(n) => done += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(done)
}

/// One entry found by [`find`].
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub name: std::ffi::OsString,
    pub size: u64,
    /// Local modification date: year, month, day.
    pub date: (i64, i64, i64),
    /// Local modification time, seconds since midnight.
    pub seconds: i64,
    /// `HB_FA_*` bits.
    pub attr: u32,
}

impl Found {
    /// `hh:mm:ss` of the modification time.
    pub fn time_text(&self) -> String {
        let s = self.seconds;
        format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    }
}

/// Splits a search mask into the directory part, as written and with
/// its trailing delimiter, and the file pattern.
pub fn split_mask(mask: &[u8]) -> (&[u8], &[u8]) {
    let is_delim = |c: &u8| {
        if cfg!(windows) {
            matches!(c, b'\\' | b'/' | b':')
        } else {
            *c == b'/'
        }
    };
    match mask.iter().rposition(is_delim) {
        Some(pos) => mask.split_at(pos + 1),
        None => (&[], mask),
    }
}

/// Whether a file name matches a pattern of the platform: on Unix
/// `fnmatch()` with `FNM_PERIOD | FNM_PATHNAME`, on Windows the rules of
/// `FindFirstFile()` (no case, `*.*` matches all).
pub fn wild_match(pattern: &[u8], name: &[u8]) -> bool {
    if cfg!(windows) {
        let pattern = pattern.to_ascii_uppercase();
        let name = name.to_ascii_uppercase();
        if let Some(stem) = pattern.strip_suffix(b".*") {
            if !name.contains(&b'.') && wild(stem, &name, false) {
                return true;
            }
        }
        wild(&pattern, &name, false)
    } else {
        if name.first() == Some(&b'.') && pattern.first() != Some(&b'.') {
            return false;
        }
        wild(pattern, name, true)
    }
}

/// Whether a name matches a pattern as `hb_FileMatch()` tells it: on Unix a
/// wildcard fits the dot at the start of a hidden file too.
pub fn wild_match_hidden(pattern: &[u8], name: &[u8]) -> bool {
    if cfg!(windows) {
        wild_match(pattern, name)
    } else {
        wild(pattern, name, true)
    }
}

/// `*`, `?`, and with `posix` also `[set]` and `\` escapes; there no
/// wildcard fits a slash.
fn wild(pattern: &[u8], name: &[u8], posix: bool) -> bool {
    match pattern.split_first() {
        None => name.is_empty(),
        Some((b'*', rest)) => {
            let reach = name.iter().position(|&b| posix && b == b'/').unwrap_or(name.len());
            (0..=reach).any(|i| wild(rest, &name[i..], posix))
        }
        Some((b'?', rest)) => !name.is_empty() && !(posix && name[0] == b'/') && wild(rest, &name[1..], posix),
        Some((b'[', rest)) if posix => match (bracket(rest, name.first()), name.split_first()) {
            (Some((true, after)), Some((_, tail))) => wild(after, tail, posix),
            (Some(_), _) => false,
            // An unclosed bracket is a plain character.
            (None, Some((&b'[', tail))) => wild(rest, tail, posix),
            (None, _) => false,
        },
        Some((b'\\', rest)) if posix && !rest.is_empty() => {
            name.first() == Some(&rest[0]) && wild(&rest[1..], &name[1..], posix)
        }
        Some((&c, rest)) => name.first() == Some(&c) && wild(rest, &name[1..], posix),
    }
}

/// Matches `ch` against a bracket set (after `[`): whether it matched
/// and the rest of the pattern, or None when the set is not closed.
fn bracket<'p>(set: &'p [u8], ch: Option<&u8>) -> Option<(bool, &'p [u8])> {
    let (negate, mut i) = match set.first() {
        Some(b'!' | b'^') => (true, 1),
        _ => (false, 0),
    };
    let ch = ch.copied();
    let mut hit = false;
    let mut first = true;
    while i < set.len() {
        let c = set[i];
        if c == b']' && !first {
            return Some((ch.is_some() && hit != negate, &set[i + 1..]));
        }
        first = false;
        if i + 2 < set.len() && set[i + 1] == b'-' && set[i + 2] != b']' {
            if let Some(ch) = ch {
                hit |= (c..=set[i + 2]).contains(&ch);
            }
            i += 3;
        } else {
            hit |= ch == Some(c);
            i += 1;
        }
    }
    None
}

/// `hb_fsFindFirst()`/`hb_fsFindNext()`: the entries of the directory
/// part of `mask` whose names match its pattern, in the order of the
/// system. An empty pattern matches all. Errors leave an empty list.
pub fn find(mask: &[u8], page: &Codepage) -> io::Result<Vec<Found>> {
    let (dir, pattern) = split_mask(mask);
    let all: &[u8] = if cfg!(windows) { b"*.*" } else { b"*" };
    let pattern = if pattern.is_empty() { all } else { pattern };
    let dir_path = if dir.is_empty() {
        PathBuf::from(".")
    } else {
        os_path(dir, page)
    };
    let mut found = Vec::new();
    if cfg!(windows) {
        // FindFirstFile() lists `.` and `..` outside of root directories.
        let is_root = dir_path
            .canonicalize()
            .map(|p| p.parent().is_none())
            .unwrap_or(true);
        if !is_root {
            for name in [".", ".."] {
                if wild_match(pattern, name.as_bytes()) {
                    if let Some(entry) = describe(&dir_path.join(name), name.into()) {
                        found.push(entry);
                    }
                }
            }
        }
    }
    for entry in std::fs::read_dir(&dir_path)? {
        let entry = entry?;
        let name = entry.file_name();
        if wild_match(pattern, &name_bytes(&name, page)) {
            if let Some(found_entry) = describe(&entry.path(), name) {
                found.push(found_entry);
            }
        }
    }
    Ok(found)
}

/// All entries of a directory with `.` and `..`, as Harbour sees them: on
/// Unix the names that start with a dot are hidden.
pub fn entries(dir: &std::path::Path) -> Vec<Found> {
    let dir = if dir.as_os_str().is_empty() { std::path::Path::new(".") } else { dir };
    let mut found: Vec<Found> = [".", ".."].iter().filter_map(|n| describe(&dir.join(n), n.into())).collect();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if let Some(mut entry) = describe(&entry.path(), entry.file_name()) {
            if cfg!(unix) && entry.name.to_string_lossy().starts_with('.') {
                entry.attr |= fa::HIDDEN;
            }
            found.push(entry);
        }
    }
    found
}

/// Size, time and attributes of one directory entry.
pub fn describe(path: &std::path::Path, name: std::ffi::OsString) -> Option<Found> {
    let link = std::fs::symlink_metadata(path).ok()?;
    let meta = std::fs::metadata(path).unwrap_or_else(|_| link.clone());
    let mut attr = sys::attributes(&meta);
    if link.file_type().is_symlink() {
        attr |= fa::REPARSE;
    }
    let secs = meta
        .modified()
        .ok()
        .map(|t| match t.duration_since(std::time::UNIX_EPOCH) {
            Ok(d) => d.as_secs() as i64,
            Err(e) => -(e.duration().as_secs() as i64),
        })
        .unwrap_or(0);
    let (y, m, d, seconds) = crate::clock::local_time(secs);
    let size = if cfg!(windows) && meta.is_dir() {
        0
    } else {
        meta.len()
    };
    Some(Found {
        name,
        size,
        date: (y, m, d),
        seconds,
        attr,
    })
}

/// `hb_fsSetAttr()`: the read only, hidden, system and archive bits of
/// `HB_FA_*`; Unix gets access rights made of them.
#[cfg(not(unix))]
pub fn set_attributes(path: &std::path::Path, attr: u32) -> io::Result<()> {
    match crate::disk::set_attributes(path, attr) {
        Some(0) => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}

/// `hb_fsSetAttr()`: the read only, hidden, system and archive bits of
/// `HB_FA_*`; Unix gets access rights made of them. The upper 16 bits may
/// hold the rights themselves.
#[cfg(unix)]
pub fn set_attributes(path: &std::path::Path, attr: u32) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut mode = (attr >> 16) & 0o777;
    if mode == 0 {
        mode = 0o444;
        if attr & fa::READONLY == 0 {
            mode |= 0o222;
        }
        if attr & fa::SYSTEM != 0 {
            mode |= 0o111;
        }
        if attr & fa::HIDDEN != 0 {
            mode &= 0o700;
        }
    }
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
}

/// `hb_fsFile()`: whether a file (not a directory) matches `mask`.
pub fn file_exists(mask: &[u8], page: &Codepage) -> bool {
    if mask.is_empty() || mask.last() == Some(&std::path::MAIN_SEPARATOR_STR.as_bytes()[0]) {
        return false;
    }
    let (_, pattern) = split_mask(mask);
    if pattern.is_empty() {
        return false;
    }
    let wild = pattern.contains(&b'*') || pattern.contains(&b'?');
    if !wild {
        return std::fs::metadata(os_path(mask, page)).is_ok_and(|m| !m.is_dir());
    }
    find(mask, page).is_ok_and(|entries| entries.iter().any(|e| e.attr & fa::DIRECTORY == 0))
}

/// `hb_fsCurDirBuff()`: the current directory without the drive and the
/// leading and trailing delimiters.
pub fn current_dir() -> io::Result<std::ffi::OsString> {
    let dir = std::env::current_dir()?.into_os_string();
    let text = dir.to_string_lossy().into_owned();
    let mut rest = text.as_str();
    if cfg!(windows) && rest.as_bytes().get(1) == Some(&b':') {
        rest = &rest[2..];
    }
    let delims: &[char] = if cfg!(windows) { &['\\', '/'] } else { &['/'] };
    rest = rest.strip_prefix(delims).unwrap_or(rest);
    rest = rest.strip_suffix(delims).unwrap_or(rest);
    if rest.len() == text.len() {
        return Ok(dir);
    }
    Ok(rest.into())
}

#[cfg(windows)]
mod sys {
    use super::{fa, fc, fo};
    use std::fs::{Metadata, OpenOptions};
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};

    const SHARE_READ: u32 = 1;
    const SHARE_WRITE: u32 = 2;

    /// Share flags as in `convert_open_flags()` of `filesys.c`.
    pub fn share(options: &mut OpenOptions, flags: u32) {
        let share = match flags & (fo::DENYREAD | fo::DENYWRITE | fo::EXCLUSIVE | fo::DENYNONE) {
            fo::DENYREAD => SHARE_WRITE,
            fo::DENYWRITE => SHARE_READ,
            fo::EXCLUSIVE => 0,
            _ => SHARE_READ | SHARE_WRITE,
        };
        options.share_mode(share);
    }

    pub fn create_attr(options: &mut OpenOptions, attr: u32) {
        let raw = if attr == fc::NORMAL {
            fa::NORMAL
        } else {
            let mut raw = if attr & fc::TEMPORARY != 0 {
                fa::TEMPORARY
            } else {
                fa::ARCHIVE
            };
            if attr & fc::READONLY != 0 {
                raw |= fa::READONLY;
            }
            if attr & fc::HIDDEN != 0 {
                raw |= fa::HIDDEN;
            }
            if attr & fc::SYSTEM != 0 {
                raw |= fa::SYSTEM;
            }
            raw
        };
        options.attributes(raw);
    }

    /// `hb_fsAttrFromRaw()` for Windows.
    pub fn attributes(meta: &Metadata) -> u32 {
        let known = fa::READONLY
            | fa::HIDDEN
            | fa::SYSTEM
            | fa::LABEL
            | fa::DIRECTORY
            | fa::ARCHIVE
            | fa::NORMAL
            | fa::TEMPORARY
            | fa::SPARSE
            | fa::REPARSE
            | fa::COMPRESSED
            | fa::OFFLINE
            | fa::NOTINDEXED
            | fa::ENCRYPTED
            | fa::VOLCOMP
            | fa::PINNED
            | fa::UNPINNED;
        meta.file_attributes() & known
    }
}

#[cfg(unix)]
mod sys {
    use super::{fa, fc};
    use std::fs::{Metadata, OpenOptions};
    use std::os::unix::fs::{FileTypeExt, OpenOptionsExt};

    /// Share modes have no effect on Unix here.
    pub fn share(_options: &mut OpenOptions, _flags: u32) {}

    /// Permissions of a new file as in `convert_open_flags()`.
    pub fn create_attr(options: &mut OpenOptions, attr: u32) {
        let mut mode = if attr & fc::HIDDEN != 0 { 0o400 } else { 0o444 };
        if attr & fc::READONLY == 0 {
            mode |= (mode & 0o444) >> 1;
        }
        if attr & fc::SYSTEM != 0 {
            mode |= (mode & 0o444) >> 2;
        }
        options.mode(mode);
    }

    /// `hb_fsAttrFromRaw()` for Unix file types.
    pub fn attributes(meta: &Metadata) -> u32 {
        let t = meta.file_type();
        let mut attr = 0;
        if t.is_file() {
            attr |= fa::ARCHIVE;
        }
        if t.is_dir() {
            attr |= fa::DIRECTORY;
        }
        if t.is_symlink() {
            attr |= fa::REPARSE;
        }
        if t.is_char_device() {
            attr |= fa::COMPRESSED;
        }
        if t.is_block_device() {
            attr |= fa::DEVICE;
        }
        if t.is_fifo() {
            attr |= fa::TEMPORARY;
        }
        if t.is_socket() {
            attr |= fa::SPARSE;
        }
        attr
    }
}

#[cfg(not(any(unix, windows)))]
mod sys {
    use super::fa;
    use std::fs::{Metadata, OpenOptions};

    pub fn share(_options: &mut OpenOptions, _flags: u32) {}

    pub fn create_attr(_options: &mut OpenOptions, _attr: u32) {}

    pub fn attributes(meta: &Metadata) -> u32 {
        if meta.is_dir() {
            fa::DIRECTORY
        } else {
            fa::ARCHIVE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attribute_letters() {
        assert_eq!(
            attr_encode(b"dhx?"),
            fa::DIRECTORY | fa::HIDDEN | fa::NOTINDEXED
        );
        assert_eq!(
            attr_decode(fa::ARCHIVE | fa::READONLY | fa::DIRECTORY),
            b"RDA"
        );
        assert_eq!(attr_decode(fa::NORMAL), b" ");
    }

    #[cfg(unix)]
    #[test]
    fn posix_patterns() {
        assert!(wild_match(b"*.prg", b"a.prg"));
        assert!(!wild_match(b"*.prg", b"a.PRG"));
        assert!(!wild_match(b"*", b".hidden"));
        assert!(wild_match(b".*", b".hidden"));
        assert!(wild_match(b"a?c", b"abc"));
        assert!(!wild_match(b"a?c", b"a/c"));
        assert!(!wild_match(b"sub*", b"sub/d.txt"));
        assert!(wild_match(b"*/*.txt", b"sub/d.txt"));
        assert!(wild_match(b"[a-c]x", b"bx"));
        assert!(!wild_match(b"[!a-c]x", b"bx"));
        assert!(wild_match(b"\\*", b"*"));
        assert!(!wild_match(b"*.*", b"abc"));
        assert_eq!(split_mask(b"dir/sub/*.c"), (&b"dir/sub/"[..], &b"*.c"[..]));
    }

    #[cfg(unix)]
    #[test]
    fn errno_codes() {
        assert_eq!(dos_error(&io::Error::from_raw_os_error(2)), 2);
        assert_eq!(dos_error(&io::Error::from_raw_os_error(17)), 32);
        assert_eq!(dos_error(&io::Error::from_raw_os_error(22)), 13);
    }

    #[test]
    fn file_round_trip() {
        let dir = std::env::temp_dir().join(format!("rharbour-fs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.bin");
        let mut files = Files::default();
        let mut out = Vec::new();
        let h = files.create(path.clone(), fc::NORMAL, 0);
        assert_eq!(h, FIRST_HANDLE);
        assert_eq!(files.write(h, b"hello world", &mut out), 11);
        assert_eq!(files.seek(h, -5, 2), 6);
        assert_eq!(files.write(h, b"", &mut out), 0);
        assert_eq!(files.seek(h, 0, 2), 6);
        assert_eq!(files.seek(h, -1, 0), 6);
        assert_eq!(files.error, dos::SEEK);
        assert_eq!(files.seek(h, 0, 0), 0);
        let mut buf = [0u8; 10];
        assert_eq!(files.read(h, &mut buf), 6);
        assert_eq!(&buf[..6], b"hello ");
        assert!(files.eof(h));
        assert!(files.close(h));
        assert!(!files.close(h));
        assert_eq!(files.error, dos::INVALID_HANDLE);
        assert_eq!(files.open(dir.join("missing"), fo::READ), -1);
        assert_eq!(files.error, dos::FILE_NOT_FOUND);
        files.write(1, b"to console", &mut out);
        assert_eq!(out, b"to console");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
