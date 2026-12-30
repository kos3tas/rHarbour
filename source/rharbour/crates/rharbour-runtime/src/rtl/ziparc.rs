//! ZIP archives: the functions of Harbour's library hbmzip (`mzip.c`,
//! `mziperr.prg`) over [`crate::zip`]. `hb_ZipFile()` and its family are
//! PRG code of the library (`lib/ziparc.prg`) over these.

use super::hb::{split_name, text};
use super::files::path;
use crate::codepage;
use crate::error::RtError;
use crate::fs::{self, dos_error, fa, fo};
use crate::pointer::Pointer;
use crate::value::Value;
use crate::zip::{self, code, Entry, New, Reader, Stamp, Writer};
use crate::{date, Builtin, Ctx};
use std::cell::RefCell;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("HB_ZIPOPEN", hb_zipopen),
    ("HB_ZIPCLOSE", hb_zipclose),
    ("HB_ZIPFILECREATE", hb_zipfilecreate),
    ("HB_ZIPFILEWRITE", hb_zipfilewrite),
    ("HB_ZIPFILECLOSE", |_, args| writer(args, "HB_ZIPFILECLOSE", Writer::end).map(result)),
    ("HB_ZIPSTOREFILE", hb_zipstorefile),
    ("HB_ZIPSTOREFILEHANDLE", hb_zipstorefilehandle),
    ("HB_ZIPSTOREFILEMEM", hb_zipstorefilemem),
    ("HB_ZIPFILECRC32", hb_zipfilecrc32),
    ("HB_ZIPDELETEFILE", hb_zipdeletefile),
    ("HB_ZIPERRORSTR", |_, args| Ok(error_text(args, "ZIP"))),
    ("HB_UNZIPOPEN", hb_unzipopen),
    ("HB_UNZIPCLOSE", hb_unzipclose),
    ("HB_UNZIPGLOBALINFO", hb_unzipglobalinfo),
    ("HB_UNZIPFILEFIRST", |_, args| reader(args, "HB_UNZIPFILEFIRST", Reader::first).map(result)),
    ("HB_UNZIPFILENEXT", |_, args| reader(args, "HB_UNZIPFILENEXT", Reader::advance).map(result)),
    ("HB_UNZIPFILEPOS", hb_unzipfilepos),
    ("HB_UNZIPFILEGOTO", hb_unzipfilegoto),
    ("HB_UNZIPFILEINFO", hb_unzipfileinfo),
    ("HB_UNZIPFILEOPEN", hb_unzipfileopen),
    ("HB_UNZIPFILEREAD", hb_unzipfileread),
    ("HB_UNZIPFILECLOSE", |_, args| reader(args, "HB_UNZIPFILECLOSE", Reader::close_entry).map(result)),
    ("HB_UNZIPEXTRACTCURRENTFILE", hb_unzipextractcurrentfile),
    ("HB_UNZIPEXTRACTCURRENTFILETOHANDLE", hb_unzipextractcurrentfiletohandle),
    ("HB_UNZIPEXTRACTCURRENTFILETOMEM", hb_unzipextractcurrentfiletomem),
    ("HB_UNZIPERRORSTR", |_, args| Ok(error_text(args, "UNZ"))),
];

type Result<T> = std::result::Result<T, RtError>;

/// Added to the error of the system in a result code.
const FILE_ERROR: i32 = -200;
/// Files from this size on get room for sizes over 4 GB.
const LARGE: u64 = 0xF000_0000;
const BUFFER: usize = 1 << 16;

fn int(n: i64) -> Value {
    Value::int_put(n)
}

fn result(code: i32) -> Value {
    int(i64::from(code))
}

fn number(args: &[Value], index: usize) -> Option<i64> {
    args.get(index).filter(|a| a.is_numeric()).and_then(Value::as_f64).map(|n| n as i64)
}

fn wrong(name: &'static str, args: &[Value]) -> RtError {
    RtError::arg(3012, name, args)
}

fn system_error(error: &io::Error) -> i32 {
    FILE_ERROR - i32::from(dos_error(error))
}

// ----- Handles -------------------------------------------------------------

fn pointer<T: 'static>(archive: T) -> Value {
    static NEXT: AtomicUsize = AtomicUsize::new(0x1000);
    let address = NEXT.fetch_add(16, Ordering::Relaxed);
    Value::Pointer(Rc::new(Pointer::owning(address, RefCell::new(archive))))
}

/// Runs `action` with the open archive of the first argument.
fn archive<T: 'static, R>(args: &[Value], name: &'static str, action: impl FnOnce(&mut T) -> R) -> Result<R> {
    match args.first() {
        Some(Value::Pointer(p)) => p.with(|archive: &RefCell<T>| action(&mut archive.borrow_mut())),
        _ => None,
    }
    .ok_or_else(|| wrong(name, args))
}

fn writer<R>(args: &[Value], name: &'static str, action: impl FnOnce(&mut Writer) -> R) -> Result<R> {
    archive(args, name, action)
}

fn reader<R>(args: &[Value], name: &'static str, action: impl FnOnce(&mut Reader) -> R) -> Result<R> {
    archive(args, name, action)
}

fn release(args: &[Value]) {
    if let Some(Value::Pointer(p)) = args.first() {
        p.release();
    }
}

/// Opens a file others may go on using.
fn open(path: &Path, options: &mut OpenOptions) -> io::Result<File> {
    fs::share_mode(options, fo::DENYNONE);
    options.open(path)
}

// ----- Names, times and attributes ------------------------------------------

/// A text of an entry in the code page of the program.
fn entry_text(ctx: &Ctx<'_>, entry: &Entry, bytes: &[u8]) -> Vec<u8> {
    if entry.utf8() {
        codepage::from_utf8(ctx.settings.codepage, bytes)
    } else {
        bytes.to_vec()
    }
}

/// A text for an entry, in UTF-8 when the program asks for it.
fn stored_text(ctx: &Ctx<'_>, bytes: &[u8], utf8: bool) -> Vec<u8> {
    if utf8 {
        codepage::to_utf8(ctx.settings.codepage, bytes)
    } else {
        bytes.to_vec()
    }
}

fn slashes(name: &[u8]) -> Vec<u8> {
    name.iter().map(|&b| if b == b'\\' { b'/' } else { b }).collect()
}

/// The attributes of Windows with access rights of Unix above them.
fn with_rights(name: &[u8], mut attr: u32) -> u32 {
    let lower = name.to_ascii_lowercase();
    let program = |ext: &&[u8]| lower.len() > ext.len() && lower.ends_with(ext);
    if [&b".exe"[..], b".com", b".bat", b".cmd", b".sh"].iter().any(program) {
        attr |= 0o111 << 16;
    }
    attr |= if attr & fa::READONLY != 0 { 0o444 << 16 } else { 0o666 << 16 };
    attr | if attr & fa::DIRECTORY != 0 { zip::DIRECTORY } else { 0x8000_0000 }
}

#[cfg(unix)]
fn attributes_of(_name: &[u8], meta: &std::fs::Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    let kind = if meta.is_dir() { zip::DIRECTORY | fa::DIRECTORY } else { 0x8000_0000 | fa::ARCHIVE };
    kind | (meta.permissions().mode() & 0o777) << 16
}

#[cfg(windows)]
fn attributes_of(name: &[u8], meta: &std::fs::Metadata) -> u32 {
    use std::os::windows::fs::MetadataExt;
    let known = fa::READONLY | fa::HIDDEN | fa::SYSTEM | fa::DIRECTORY | fa::ARCHIVE;
    with_rights(name, meta.file_attributes() & known)
}

#[cfg(not(any(unix, windows)))]
fn attributes_of(name: &[u8], meta: &std::fs::Metadata) -> u32 {
    with_rights(name, if meta.is_dir() { fa::DIRECTORY } else { fa::ARCHIVE })
}

/// A stamp of a date and time; MS-DOS begins with 1980.
fn stamp((year, month, day): (i64, i64, i64), seconds: i64) -> Stamp {
    if year < 1980 {
        Stamp::new((1980, 1, 1), 0)
    } else {
        Stamp::new((year, month, day), seconds)
    }
}

fn stamp_value(stamp: Stamp) -> (i32, i32) {
    let ((year, month, day), (hour, minute, second)) = (stamp.date(), stamp.time());
    (date::encode(year, month, day), date::time_encode(hour, minute, second, 0))
}

/// Whether a name stays inside of the folder it is unpacked to. Archives
/// made to do harm have names such as `../../file`.
fn is_inside(name: &[u8]) -> bool {
    let mut parts = name.split(|&b| b == b'/' || b == b'\\');
    let drive = cfg!(windows) && name.contains(&b':');
    !drive && !matches!(name.first(), Some(b'/' | b'\\')) && parts.all(|part| part != b"..")
}

// ----- Writing -------------------------------------------------------------

/// hb_zipOpen( cFileName, [nMode], [@cGlobalComment] ): NIL when it fails.
fn hb_zipopen(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let Some(name) = text(args, 0) else {
        return Err(wrong("HB_ZIPOPEN", args));
    };
    let mode = number(args, 1).unwrap_or(0);
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(mode == 0).truncate(mode == 0);
    let file = open(&path(ctx, name), &mut options);
    let Some(file) = ctx.files.run(file) else {
        return Ok(Value::Nil);
    };
    let archive = match mode {
        0 => Ok(Writer::create(file)),
        1 => Writer::create_after(file),
        _ => Writer::append(file),
    };
    let Ok(archive) = archive else {
        return Ok(Value::Nil);
    };
    if !archive.comment.is_empty() {
        ctx.set_ref(2, Value::string(&archive.comment));
    }
    Ok(pointer(archive))
}

/// hb_zipClose( hZip, [cGlobalComment] ).
fn hb_zipclose(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let code = writer(args, "HB_ZIPCLOSE", |zip| zip.close(text(args, 1)))?;
    release(args);
    Ok(result(code))
}

/// hb_zipFileCreate( hZip, cZipName, dDate | tDateTime, [cTime], [nInternalAttr],
/// [nExternalAttr], [nMethod], [nLevel], [cPassword, nFileCRC32],
/// [cComment], [lUnicode], [nSize] ). The last one, the size of the file if
/// known, is an addition of rHarbour for files over 4 GB.
fn hb_zipfilecreate(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let Some(name) = text(args, 1) else {
        return Err(wrong("HB_ZIPFILECREATE", args));
    };
    let utf8 = matches!(args.get(11), Some(Value::Logical(true)));
    let (julian, millis) = match args.get(2) {
        Some(Value::Timestamp { julian, millis }) => (*julian, *millis),
        Some(Value::Date(julian)) => (*julian, text(args, 3).and_then(super::datehb::time_millis).unwrap_or(0)),
        _ => (0, 0),
    };
    let (year, month, day) = date::decode(julian);
    let external = number(args, 5).unwrap_or(0) as u32;
    let new = New {
        name: &stored_text(ctx, &if cfg!(windows) { slashes(name) } else { name.to_vec() }, utf8),
        comment: &stored_text(ctx, text(args, 10).unwrap_or(b""), utf8),
        stamp: stamp((year.into(), month.into(), day.into()), i64::from(millis / 1000)),
        internal: number(args, 4).unwrap_or(0) as u16,
        external: if external >> 16 == 0 { with_rights(name, external) } else { external },
        method: number(args, 6).unwrap_or(8),
        level: number(args, 7).unwrap_or(-1),
        password: text(args, 8),
        crc: number(args, 9).unwrap_or(0) as u32,
        utf8,
        large: number(args, 12).is_some_and(|size| size >= LARGE as i64),
    };
    Ok(result(writer(args, "HB_ZIPFILECREATE", |zip| zip.start(&new))?))
}

/// hb_zipFileWrite( hZip, cData, [nLen] ).
fn hb_zipfilewrite(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let Some(data) = text(args, 1) else {
        return Err(wrong("HB_ZIPFILEWRITE", args));
    };
    let len = number(args, 2).map_or(data.len(), |n| data.len().min(n.max(0) as usize));
    Ok(result(writer(args, "HB_ZIPFILEWRITE", |zip| zip.write(&data[..len]))?))
}

/// The check sum of data and whether they look like a text.
fn examine(data: &mut dyn Read) -> io::Result<(u32, bool)> {
    let (mut crc, mut plain) = (0, true);
    let mut buffer = vec![0; BUFFER];
    loop {
        let read = match data.read(&mut buffer) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            read => read?,
        };
        if read == 0 {
            return Ok((crc, plain));
        }
        crc = super::crc32(crc, &buffer[..read]);
        plain &= buffer[..read].iter().all(|b| match b {
            0..=0x1F => matches!(b, b'\t' | b'\n' | b'\r' | 0x1A),
            0x7F..=0x9F => *b == 0x8D,
            _ => true,
        });
    }
}

/// Writes an entry with all of its data.
fn store(zip: &mut Writer, new: &New<'_>, data: &mut dyn Read) -> i32 {
    let mut code = zip.start(new);
    let mut buffer = vec![0; BUFFER];
    while code == code::OK {
        match data.read(&mut buffer) {
            Ok(0) => return zip.end(),
            Ok(read) => code = zip.write(&buffer[..read]),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => {
                zip.end();
                return system_error(&e);
            }
        }
    }
    code
}

/// hb_zipStoreFile( hZip, cFileName, [cZipName], [cPassword], [cComment],
/// [lUnicode] ).
fn hb_zipstorefile(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    const NAME: &str = "HB_ZIPSTOREFILE";
    let Some(file_name) = text(args, 1) else {
        return Err(wrong(NAME, args));
    };
    writer(args, NAME, |_| ())?;
    let source = path(ctx, file_name);
    let (Ok(meta), Some(found)) = (std::fs::metadata(&source), fs::describe(&source, Default::default())) else {
        return Ok(result(FILE_ERROR));
    };
    let utf8 = matches!(args.get(5), Some(Value::Logical(true)));
    let name = match text(args, 2) {
        Some(name) => slashes(name),
        None => {
            let (_, stem, ext) = split_name(file_name);
            [stem, ext].concat()
        }
    };
    let mut new = New {
        name: &stored_text(ctx, &name, utf8),
        comment: &stored_text(ctx, text(args, 4).unwrap_or(b""), utf8),
        stamp: stamp(found.date, found.seconds),
        external: attributes_of(file_name, &meta),
        method: 8,
        level: -1,
        password: text(args, 3),
        utf8,
        large: meta.len() >= LARGE,
        ..New::default()
    };
    if meta.is_dir() {
        return Ok(result(writer(args, NAME, |zip| store(zip, &new, &mut io::empty()))?));
    }
    let mut read = OpenOptions::new();
    read.read(true);
    let file = open(&source, &mut read).and_then(|mut file| {
        if new.password.is_some() {
            let (crc, plain) = examine(&mut file)?;
            (new.crc, new.internal) = (crc, u16::from(plain));
            io::Seek::rewind(&mut file)?;
        }
        Ok(file)
    });
    Ok(result(match file {
        Ok(mut file) => writer(args, NAME, |zip| store(zip, &new, &mut file))?,
        Err(e) => system_error(&e),
    }))
}

/// An open file of the program.
struct Handle<'a, 'c> {
    ctx: &'a mut Ctx<'c>,
    number: i64,
}

impl Handle<'_, '_> {
    fn done(&self, count: usize) -> io::Result<usize> {
        match self.ctx.files.error {
            0 => Ok(count),
            _ => Err(io::Error::other("file")),
        }
    }
}

impl Read for Handle<'_, '_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.ctx.files.error = 0;
        let read = self.ctx.files.read(self.number, buffer);
        self.done(read)
    }
}

impl Write for Handle<'_, '_> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if data.is_empty() {
            return Ok(0);
        }
        let written = self.ctx.files.write(self.number, data, self.ctx.out);
        self.done(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The file of the second argument: a number or a pointer of `hb_vfOpen()`.
fn handle(args: &[Value], name: &'static str) -> Result<i64> {
    let handle = number(args, 1).or_else(|| args.get(1).and_then(super::vfile::number));
    handle.filter(|&h| h >= 0).ok_or_else(|| wrong(name, args))
}

/// Stores data that are not a file on the disk, as hbmzip does: with the
/// date 1. 1. 1980 and the usual attributes.
fn store_data(ctx: &mut Ctx<'_>, args: &[Value], name: &'static str, sum: Option<(u32, bool)>, data: Data<'_>) -> Result<Value> {
    let utf8 = matches!(args.get(5), Some(Value::Logical(true)));
    let (crc, plain) = sum.unwrap_or_default();
    let new = New {
        name: &stored_text(ctx, &slashes(text(args, 2).unwrap_or(b"")), utf8),
        comment: &stored_text(ctx, text(args, 4).unwrap_or(b""), utf8),
        stamp: stamp((0, 0, 0), 0),
        internal: u16::from(plain),
        external: 0x81B6_0020,
        method: 8,
        level: -1,
        password: text(args, 3),
        crc,
        utf8,
        large: matches!(data, Data::File(_, size) if size >= LARGE as i64),
    };
    let code = writer(args, name, |zip| match data {
        Data::File(number, _) => store(zip, &new, &mut Handle { ctx, number }),
        Data::Memory(mut bytes) => store(zip, &new, &mut bytes),
    })?;
    Ok(result(code))
}

enum Data<'a> {
    /// A handle and the size of the file.
    File(i64, i64),
    Memory(&'a [u8]),
}

/// hb_zipStoreFileHandle( hZip, nHandle | pFile, cZipName, [cPassword],
/// [cComment], [lUnicode] ).
fn hb_zipstorefilehandle(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    const NAME: &str = "HB_ZIPSTOREFILEHANDLE";
    if text(args, 2).is_none() {
        return Err(wrong(NAME, args));
    }
    writer(args, NAME, |_| ())?;
    let number = handle(args, NAME)?;
    let size = ctx.files.seek(number, 0, 2);
    ctx.files.seek(number, 0, 0);
    let mut sum = None;
    if text(args, 3).is_some() {
        sum = examine(&mut Handle { ctx, number }).ok();
        ctx.files.seek(number, 0, 0);
    }
    store_data(ctx, args, NAME, sum, Data::File(number, size))
}

/// hb_zipStoreFileMem( hZip, cData, cZipName, [cPassword], [cComment],
/// [lUnicode] ): an entry from a string (Harbour 3.4).
fn hb_zipstorefilemem(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    const NAME: &str = "HB_ZIPSTOREFILEMEM";
    let (Some(data), Some(_)) = (text(args, 1), text(args, 2)) else {
        return Err(wrong(NAME, args));
    };
    let sum = text(args, 3).and_then(|_| examine(&mut &data[..]).ok());
    store_data(ctx, args, NAME, sum, Data::Memory(data))
}

/// hb_zipFileCRC32( cFileName ): 0 when the file cannot be read.
fn hb_zipfilecrc32(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let Some(name) = text(args, 0) else {
        return Err(wrong("HB_ZIPFILECRC32", args));
    };
    let mut read = OpenOptions::new();
    read.read(true);
    let sum = open(&path(ctx, name), &mut read).and_then(|mut file| examine(&mut file));
    Ok(int(ctx.files.run(sum).map_or(0, |(crc, _)| i64::from(crc))))
}

/// hb_zipDeleteFile( cZipFile, cFileMask ).
fn hb_zipdeletefile(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let (Some(name), Some(mask)) = (text(args, 0), text(args, 1)) else {
        return Err(wrong("HB_ZIPDELETEFILE", args));
    };
    let name = path(ctx, name);
    Ok(result(delete(ctx, &name, mask).err().unwrap_or(code::OK)))
}

/// Writes the archive without the entries to a new file, which then takes
/// its place.
fn delete(ctx: &Ctx<'_>, name: &Path, mask: &[u8]) -> std::result::Result<(), i32> {
    let failed = |_: io::Error| code::ERRNO;
    let mut read = OpenOptions::new();
    read.read(true);
    let file = open(name, &mut read).map_err(failed)?;
    let rights = file.metadata().map_err(failed)?.permissions();
    let mut archive = Reader::open(file).map_err(|_| code::ERRNO)?;
    let matches = |entry: &Entry| fs::wild_match_hidden(mask, &entry_text(ctx, entry, &entry.name));
    if !archive.entries().iter().any(matches) {
        return Err(code::ERRNO);
    }
    let (target, new_name) = new_file_beside(name).map_err(failed)?;
    let copied = archive.copy_without(target, matches);
    // Windows does not replace an open file.
    drop(archive);
    let done = match copied {
        Ok((_, 0)) => std::fs::remove_file(name).and_then(|()| std::fs::remove_file(&new_name)).map_err(failed),
        Ok(_) => std::fs::set_permissions(&new_name, rights).and_then(|()| std::fs::rename(&new_name, name)).map_err(failed),
        Err(code) => Err(code),
    };
    if done.is_err() {
        let _ = std::fs::remove_file(&new_name);
    }
    done
}

fn new_file_beside(name: &Path) -> io::Result<(File, PathBuf)> {
    let mut number = 0;
    loop {
        let mut new = name.as_os_str().to_owned();
        new.push(format!(".{}-{number}.tmp", std::process::id()));
        match OpenOptions::new().read(true).write(true).create_new(true).open(&new) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && number < 1000 => number += 1,
            result => return result.map(|file| (file, new.into())),
        }
    }
}

// ----- Reading -------------------------------------------------------------

/// hb_unzipOpen( cFileName ): NIL when it is not an archive.
fn hb_unzipopen(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let Some(name) = text(args, 0) else {
        return Err(wrong("HB_UNZIPOPEN", args));
    };
    let mut read = OpenOptions::new();
    read.read(true);
    let file = open(&path(ctx, name), &mut read);
    let archive = ctx.files.run(file).and_then(|file| Reader::open(file).ok());
    Ok(archive.map_or(Value::Nil, pointer))
}

/// hb_unzipClose( hUnzip ).
fn hb_unzipclose(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    reader(args, "HB_UNZIPCLOSE", |_| ())?;
    release(args);
    Ok(result(code::OK))
}

/// hb_unzipGlobalInfo( hUnzip, @nEntries, @cGlobalComment ); an empty
/// comment is not stored.
fn hb_unzipglobalinfo(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let (count, comment) = reader(args, "HB_UNZIPGLOBALINFO", |zip| (zip.entries().len(), zip.comment.clone()))?;
    ctx.set_ref(1, int(count as i64));
    if !comment.is_empty() {
        ctx.set_ref(2, Value::string(comment));
    }
    Ok(result(code::OK))
}

/// hb_unzipFilePos( hUnzip ).
fn hb_unzipfilepos(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let position = reader(args, "HB_UNZIPFILEPOS", |zip| zip.entry().map_or(0, |e| e.position))?;
    Ok(int(position as i64))
}

/// hb_unzipFileGoto( hUnzip, nPosition ).
fn hb_unzipfilegoto(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let position = number(args, 1).unwrap_or(0) as u64;
    Ok(result(reader(args, "HB_UNZIPFILEGOTO", |zip| zip.goto(position))?))
}

/// hb_unzipFileInfo( hUnzip, @cZipName, @tDateTime, @cTime, @nInternalAttr,
/// @nExternalAttr, @nMethod, @nSize, @nCompressedSize, @lCrypted,
/// @cComment, @nCRC ).
fn hb_unzipfileinfo(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let entry = reader(args, "HB_UNZIPFILEINFO", |zip| zip.entry().cloned())?;
    let Some(entry) = entry else {
        ctx.set_ref(1, Value::string(""));
        ctx.set_ref(2, Value::Timestamp { julian: 0, millis: 0 });
        ctx.set_ref(3, Value::string(""));
        for index in 4..=8 {
            ctx.set_ref(index, int(0));
        }
        ctx.set_ref(9, Value::Logical(false));
        ctx.set_ref(10, Value::string(""));
        return Ok(result(code::PARAM));
    };
    let name = entry_text(ctx, &entry, &entry.name);
    ctx.set_ref(1, Value::string(name));
    let (julian, millis) = stamp_value(entry.stamp);
    ctx.set_ref(2, Value::Timestamp { julian, millis });
    let (hour, minute, second) = entry.stamp.time();
    ctx.set_ref(3, Value::string(format!("{hour:02}:{minute:02}:{second:02}")));
    ctx.set_ref(4, int(entry.internal.into()));
    ctx.set_ref(5, int(entry.external.into()));
    ctx.set_ref(6, int(entry.method.into()));
    ctx.set_ref(7, int(entry.size as i64));
    ctx.set_ref(8, int(entry.packed as i64));
    ctx.set_ref(9, Value::Logical(entry.encrypted()));
    if !entry.comment.is_empty() {
        let comment = entry_text(ctx, &entry, &entry.comment);
        ctx.set_ref(10, Value::string(comment));
    }
    ctx.set_ref(11, int(entry.crc.into()));
    Ok(result(code::OK))
}

/// hb_unzipFileOpen( hUnzip, [cPassword] ).
fn hb_unzipfileopen(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let opened = reader(args, "HB_UNZIPFILEOPEN", |zip| zip.open_entry(text(args, 1)))?;
    Ok(result(opened.err().unwrap_or(code::OK)))
}

/// hb_unzipFileRead( hUnzip, @cBuffer, [nLen] ): the bytes read, 0 at the
/// end or a negative result code.
fn hb_unzipfileread(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    const NAME: &str = "HB_UNZIPFILEREAD";
    let by_ref = matches!(ctx.refs.get(1), Some(Value::Ref(_)));
    let (Some(buffer), true) = (text(args, 1), by_ref) else {
        return Err(wrong(NAME, args));
    };
    let len = number(args, 2).map_or(buffer.len(), |n| buffer.len().min(n.max(0) as usize));
    let mut buffer = buffer.to_vec();
    match reader(args, NAME, |zip| zip.read(&mut buffer[..len]))? {
        Ok(read) => {
            ctx.set_ref(1, Value::string(buffer));
            Ok(int(read as i64))
        }
        Err(code) => Ok(result(code)),
    }
}

/// Unpacks the current entry; the result code.
fn unpack(zip: &mut Reader, password: Option<&[u8]>, target: &mut dyn Write) -> i32 {
    if let Err(code) = zip.open_entry(password) {
        return code;
    }
    let mut buffer = vec![0; BUFFER];
    let code = loop {
        match zip.read(&mut buffer) {
            Ok(0) => break code::OK,
            Ok(read) => {
                if let Err(e) = target.write_all(&buffer[..read]) {
                    break system_error(&e);
                }
            }
            Err(code) => break code,
        }
    };
    let closed = zip.close_entry();
    if code == code::OK { closed } else { code }
}

/// hb_unzipExtractCurrentFile( hUnzip, [cFileName], [cPassword] ): without a
/// name the one in the archive, with its folders.
fn hb_unzipextractcurrentfile(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    const NAME: &str = "HB_UNZIPEXTRACTCURRENTFILE";
    let Some(entry) = reader(args, NAME, |zip| zip.entry().cloned())? else {
        return Ok(result(code::PARAM));
    };
    let name = match text(args, 1) {
        Some(name) => name.to_vec(),
        None => {
            let name = entry_text(ctx, &entry, &entry.name);
            if !is_inside(&name) {
                return Ok(result(code::BAD_ZIP));
            }
            name
        }
    };
    let target = path(ctx, &name);
    if entry.directory() {
        let made = std::fs::create_dir_all(&target);
        return Ok(result(made.map_or_else(|e| system_error(&e), |()| code::OK)));
    }
    if let Some(folder) = target.parent().filter(|p| !p.as_os_str().is_empty()) {
        // When it fails, the file cannot be created either.
        let _ = std::fs::create_dir_all(folder);
    }
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    let mut file = match open(&target, &mut options) {
        Ok(file) => file,
        Err(e) => return Ok(result(system_error(&e))),
    };
    let code = reader(args, NAME, |zip| unpack(zip, text(args, 2), &mut file))?;
    set_time(&file, &entry);
    drop(file);
    let external = entry.external;
    let rights = if external >> 16 == 0 { with_rights(&name, external) } else { external };
    let _ = fs::set_attributes(&target, if cfg!(unix) { rights } else { external & 0xFF });
    Ok(result(code))
}

fn set_time(file: &File, entry: &Entry) {
    let (julian, millis) = stamp_value(entry.stamp);
    if let Some(time) = super::paths::file_time(Some(julian), Some(millis)) {
        let _ = file.set_times(std::fs::FileTimes::new().set_accessed(time).set_modified(time));
    }
}

/// hb_unzipExtractCurrentFileToHandle( hUnzip, nHandle | pFile, [cPassword] ).
fn hb_unzipextractcurrentfiletohandle(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    const NAME: &str = "HB_UNZIPEXTRACTCURRENTFILETOHANDLE";
    reader(args, NAME, |_| ())?;
    let mut target = Handle { number: handle(args, NAME)?, ctx };
    Ok(result(reader(args, NAME, |zip| unpack(zip, text(args, 2), &mut target))?))
}

/// hb_unzipExtractCurrentFileToMem( hUnzip, [cPassword], @cContent ) of
/// Harbour 3.4.
fn hb_unzipextractcurrentfiletomem(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let mut data = Vec::new();
    let code = reader(args, "HB_UNZIPEXTRACTCURRENTFILETOMEM", |zip| unpack(zip, text(args, 1), &mut data))?;
    if code != code::OK {
        data.clear();
    }
    ctx.set_ref(2, Value::string(data));
    Ok(result(code))
}

/// hb_zipErrorStr( nStatus ) and hb_unzipErrorStr( nStatus ).
fn error_text(args: &[Value], prefix: &str) -> Value {
    let Some(status) = number(args, 0) else {
        return Value::string(format!("{prefix}_INVALID"));
    };
    let name = match status {
        0 => "OK",
        -100 if prefix == "UNZ" => "END_OF_LIST_OF_FILE",
        -105 if prefix == "UNZ" => "CRCERROR",
        -102 => "PARAMERROR",
        -103 => "BADZIPFILE",
        -104 => "INTERNALERROR",
        1 => return Value::string("Z_STREAM_END"),
        2 => return Value::string("Z_NEED_DICT"),
        -1 => return Value::string("Z_ERRNO"),
        -2 => return Value::string("Z_STREAM_ERROR"),
        -3 => return Value::string("Z_DATA_ERROR"),
        -4 => return Value::string("Z_MEM_ERROR"),
        -5 => return Value::string("Z_BUF_ERROR"),
        -6 => return Value::string("Z_VERSION_ERROR"),
        _ => return Value::string(format!("{prefix}_UNKNOWN_{status}")),
    };
    Value::string(format!("{prefix}_{name}"))
}
