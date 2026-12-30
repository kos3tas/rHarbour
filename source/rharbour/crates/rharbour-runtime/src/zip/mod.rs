//! ZIP archives: reading, writing, appending and deleting of entries, with
//! the password protection of PKZIP 2 and Zip64 for what is over 4 GB. The
//! functions of the language are in `rtl/ziparc.rs`.
//!
//! Written for rHarbour after the format description of PKWARE
//! (APPNOTE.TXT); the result codes are those of the library minizip, which
//! Harbour uses.

mod inflate;
mod pack;
#[cfg(test)]
mod tests;

pub use inflate::{Fault, Inflater};
pub use pack::Packer;

use crate::rtl::crc32;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};

/// Result codes of minizip.
pub mod code {
    pub const OK: i32 = 0;
    pub const ERRNO: i32 = -1;
    pub const DATA: i32 = -3;
    pub const BUF: i32 = -5;
    pub const END_OF_LIST: i32 = -100;
    pub const PARAM: i32 = -102;
    pub const BAD_ZIP: i32 = -103;
    pub const CRC: i32 = -105;
}

type Result<T> = std::result::Result<T, i32>;

/// Bits of the flags of an entry.
const ENCRYPTED: u16 = 1;
const DESCRIPTOR: u16 = 1 << 3;
pub const UTF8: u16 = 1 << 11;

const LOCAL: u32 = 0x0403_4B50;
const CENTRAL: u32 = 0x0201_4B50;
const END: u32 = 0x0605_4B50;
const END64: u32 = 0x0606_4B50;
const LOCATOR: u32 = 0x0706_4B50;
const DATA_DESCRIPTOR: u32 = 0x0807_4B50;
const BIG: u64 = 0xFFFF_FFFF;

/// The attributes of a directory in the upper half, as Unix keeps them.
pub const DIRECTORY: u32 = 0x4000_0000;

fn file_error(_: io::Error) -> i32 {
    code::ERRNO
}

fn u16_at(data: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([data[at], data[at + 1]])
}

fn u32_at(data: &[u8], at: usize) -> u32 {
    u32::from(u16_at(data, at)) | u32::from(u16_at(data, at + 2)) << 16
}

fn u64_at(data: &[u8], at: usize) -> u64 {
    u64::from(u32_at(data, at)) | u64::from(u32_at(data, at + 4)) << 32
}

/// Date and time of an entry as MS-DOS packs them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stamp(pub u32);

impl Stamp {
    /// The years go from 1980 to 2107.
    pub fn new((year, month, day): (i64, i64, i64), seconds: i64) -> Stamp {
        let year = (year - 1980).clamp(0, 127) as u32;
        let seconds = seconds.clamp(0, 86_399) as u32;
        let date = year << 9 | (month as u32 & 15) << 5 | (day as u32 & 31);
        Stamp(date << 16 | (seconds / 3600) << 11 | (seconds / 60 % 60) << 5 | (seconds % 60 / 2))
    }

    pub fn date(self) -> (i64, i64, i64) {
        let date = i64::from(self.0 >> 16);
        ((date >> 9) + 1980, date >> 5 & 15, date & 31)
    }

    /// Hours, minutes and seconds.
    pub fn time(self) -> (i64, i64, i64) {
        let time = i64::from(self.0 & 0xFFFF);
        (time >> 11, time >> 5 & 63, (time & 31) * 2)
    }
}

// ----- Passwords -----------------------------------------------------------

/// The keys of the stream cipher of PKZIP 2. It protects from a curious
/// colleague, not from an attacker.
#[derive(Clone)]
struct Keys([u32; 3]);

impl Keys {
    fn new(password: &[u8]) -> Keys {
        let mut keys = Keys([0x1234_5678, 0x2345_6789, 0x3456_7890]);
        for &byte in password {
            keys.update(byte);
        }
        keys
    }

    fn update(&mut self, byte: u8) {
        let step = |crc: u32, byte: u8| !crc32(!crc, &[byte]);
        self.0[0] = step(self.0[0], byte);
        self.0[1] = self.0[1].wrapping_add(self.0[0] & 0xFF).wrapping_mul(134_775_813).wrapping_add(1);
        self.0[2] = step(self.0[2], (self.0[1] >> 24) as u8);
    }

    fn mask(&self) -> u8 {
        let t = self.0[2] as u16 | 2;
        (t.wrapping_mul(t ^ 1) >> 8) as u8
    }

    fn encrypt(&mut self, data: &mut [u8]) {
        for byte in data {
            let plain = *byte;
            *byte ^= self.mask();
            self.update(plain);
        }
    }

    fn decrypt(&mut self, data: &mut [u8]) {
        for byte in data {
            *byte ^= self.mask();
            self.update(*byte);
        }
    }
}

// ----- Reading -------------------------------------------------------------

/// What the central directory says about a file of the archive.
#[derive(Clone, Debug)]
pub struct Entry {
    pub name: Vec<u8>,
    pub comment: Vec<u8>,
    pub flags: u16,
    pub method: u16,
    pub stamp: Stamp,
    pub crc: u32,
    pub packed: u64,
    pub size: u64,
    pub internal: u16,
    pub external: u32,
    /// Where the entry is in the central directory, counted from the start
    /// of the archive.
    pub position: u64,
    /// Where its local header is, counted the same way.
    offset: u64,
    /// The record of the central directory.
    record: Vec<u8>,
    /// Where the record has the offset in its Zip64 field.
    offset64: Option<usize>,
}

impl Entry {
    pub fn encrypted(&self) -> bool {
        self.flags & ENCRYPTED != 0
    }

    pub fn utf8(&self) -> bool {
        self.flags & UTF8 != 0
    }

    pub fn directory(&self) -> bool {
        self.external & DIRECTORY != 0 || self.name.ends_with(b"/")
    }

    /// The entry at the start of the data.
    fn parse(data: &[u8], position: u64) -> Option<Entry> {
        let head = data.get(..46)?;
        if u32_at(head, 0) != CENTRAL {
            return None;
        }
        let part = |at: usize| usize::from(u16_at(head, at));
        let extra = 46 + part(28);
        let comment = extra + part(30);
        let record = data.get(..comment + part(32))?;
        let mut entry = Entry {
            name: record[46..extra].to_vec(),
            comment: record[comment..].to_vec(),
            flags: u16_at(head, 8),
            method: u16_at(head, 10),
            stamp: Stamp(u32_at(head, 12)),
            crc: u32_at(head, 16),
            packed: u64::from(u32_at(head, 20)),
            size: u64::from(u32_at(head, 24)),
            internal: u16_at(head, 36),
            external: u32_at(head, 38),
            position,
            offset: u64::from(u32_at(head, 42)),
            record: record.to_vec(),
            offset64: None,
        };
        // The Zip64 field has only the values that do not fit above.
        if let Some((mut at, end)) = field64(record, extra, comment) {
            for value in [&mut entry.size, &mut entry.packed] {
                if *value == BIG && at + 8 <= end {
                    *value = u64_at(record, at);
                    at += 8;
                }
            }
            if entry.offset == BIG && at + 8 <= end {
                entry.offset = u64_at(record, at);
                entry.offset64 = Some(at);
            }
        }
        Some(entry)
    }
}

/// The start and end of the Zip64 data among extra fields.
fn field64(record: &[u8], mut at: usize, end: usize) -> Option<(usize, usize)> {
    while at + 4 <= end {
        let next = at + 4 + usize::from(u16_at(record, at + 2));
        if u16_at(record, at) == 1 && next <= end {
            return Some((at + 4, next));
        }
        at = next;
    }
    None
}

/// The end of an archive: where the central directory is and the comment.
struct Tail {
    /// Bytes in the file before the archive, such as a program that
    /// unpacks it.
    before: u64,
    /// Where the central directory starts in the file.
    start: u64,
    directory: Vec<u8>,
    count: u64,
    comment: Vec<u8>,
}

fn read_at(file: &mut File, at: u64, len: usize) -> io::Result<Vec<u8>> {
    let mut data = vec![0; len];
    file.seek(SeekFrom::Start(at))?;
    file.read_exact(&mut data)?;
    Ok(data)
}

impl Tail {
    fn read(file: &mut File) -> Result<Tail> {
        let length = file.seek(SeekFrom::End(0)).map_err(file_error)?;
        let size = length.min(0xFFFF + 22) as usize;
        let data = read_at(file, length - size as u64, size).map_err(file_error)?;
        // The last record whose comment fits into the file.
        let at = (0..(size + 1).saturating_sub(22))
            .rev()
            .find(|&at| u32_at(&data, at) == END && at + 22 + usize::from(u16_at(&data, at + 20)) <= size)
            .ok_or(code::BAD_ZIP)?;
        let end = &data[at..];
        let mut stop = length - size as u64 + at as u64;
        let mut count = u64::from(u16_at(end, 10));
        let mut directory = u64::from(u32_at(end, 12));
        let mut offset = u64::from(u32_at(end, 16));
        if u16_at(end, 4) != u16_at(end, 6) || u16_at(end, 8) != u16_at(end, 10) {
            // A part of an archive on more disks.
            return Err(code::BAD_ZIP);
        }
        if let Some((at, record)) = Tail::end64(file, stop) {
            count = u64_at(&record, 32);
            directory = u64_at(&record, 40);
            offset = u64_at(&record, 48);
            stop = at;
        }
        let start = stop.checked_sub(directory).ok_or(code::BAD_ZIP)?;
        let before = start.checked_sub(offset).ok_or(code::BAD_ZIP)?;
        Ok(Tail {
            before,
            start,
            directory: read_at(file, start, directory as usize).map_err(file_error)?,
            count,
            comment: end[22..22 + usize::from(u16_at(end, 20))].to_vec(),
        })
    }

    /// The Zip64 record that belongs to an end record at `end`.
    fn end64(file: &mut File, end: u64) -> Option<(u64, Vec<u8>)> {
        let locator = read_at(file, end.checked_sub(20)?, 20).ok()?;
        if u32_at(&locator, 0) != LOCATOR {
            return None;
        }
        // With data before the archive the offset is short; the record is
        // then right before the locator.
        [u64_at(&locator, 8), end.checked_sub(76)?].into_iter().find_map(|at| {
            let record = read_at(file, at, 56).ok()?;
            (u32_at(&record, 0) == END64).then_some((at, record))
        })
    }

    fn entries(&self) -> Vec<Entry> {
        let mut entries = Vec::new();
        let mut at = 0;
        while (entries.len() as u64) < self.count {
            let position = self.start - self.before + at as u64;
            let Some(entry) = self.directory.get(at..).and_then(|data| Entry::parse(data, position)) else {
                break;
            };
            at += entry.record.len();
            entries.push(entry);
        }
        entries
    }
}

/// The packed data of an entry with the password removed.
struct Source {
    file: File,
    at: u64,
    left: u64,
    keys: Option<Keys>,
}

impl Read for Source {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let len = self.left.min(buffer.len() as u64) as usize;
        if len == 0 {
            return Ok(0);
        }
        // The file is shared with the archive, so the position may have
        // moved.
        self.file.seek(SeekFrom::Start(self.at))?;
        let read = self.file.read(&mut buffer[..len])?;
        if read == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.at += read as u64;
        self.left -= read as u64;
        if let Some(keys) = &mut self.keys {
            keys.decrypt(&mut buffer[..read]);
        }
        Ok(read)
    }
}

enum Unpacking {
    Stored(Source),
    Deflated(Box<Inflater<Source>>),
}

/// An entry open for reading.
struct Current {
    data: Unpacking,
    left: u64,
    crc: u32,
    wanted: u32,
}

/// An archive open for reading.
pub struct Reader {
    file: File,
    before: u64,
    entries: Vec<Entry>,
    /// The entry the functions work with.
    at: Option<usize>,
    current: Option<Current>,
    pub comment: Vec<u8>,
}

impl Reader {
    pub fn open(mut file: File) -> Result<Reader> {
        let tail = Tail::read(&mut file)?;
        let entries = tail.entries();
        Ok(Reader {
            file,
            before: tail.before,
            at: (!entries.is_empty()).then_some(0),
            entries,
            current: None,
            comment: tail.comment,
        })
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The entry the functions work with.
    pub fn entry(&self) -> Option<&Entry> {
        self.entries.get(self.at?)
    }

    fn select(&mut self, at: Option<usize>, missing: i32) -> i32 {
        self.at = at.filter(|&i| i < self.entries.len());
        if self.at.is_some() { code::OK } else { missing }
    }

    pub fn first(&mut self) -> i32 {
        self.select(Some(0), code::BAD_ZIP)
    }

    /// The last entry stays when there is no other.
    pub fn advance(&mut self) -> i32 {
        match self.at {
            Some(at) if at + 1 < self.entries.len() => self.select(Some(at + 1), code::END_OF_LIST),
            _ => code::END_OF_LIST,
        }
    }

    pub fn goto(&mut self, position: u64) -> i32 {
        let at = self.entries.iter().position(|e| e.position == position);
        self.select(at, code::BAD_ZIP)
    }

    /// Where the packed data of an entry start in the file.
    fn data_start(&mut self, at: usize) -> Result<u64> {
        let entry = &self.entries[at];
        let start = self.before + entry.offset;
        let head = read_at(&mut self.file, start, 30).map_err(|_| code::BAD_ZIP)?;
        if u32_at(&head, 0) != LOCAL || u16_at(&head, 8) != entry.method {
            return Err(code::BAD_ZIP);
        }
        Ok(start + 30 + u64::from(u16_at(&head, 26)) + u64::from(u16_at(&head, 28)))
    }

    /// Opens the entry for reading. A wrong password shows when the data
    /// are read, as in Harbour; one that is not needed does not matter.
    pub fn open_entry(&mut self, password: Option<&[u8]>) -> Result<()> {
        let at = self.at.ok_or(code::PARAM)?;
        self.current = None;
        let start = self.data_start(at)?;
        let entry = &self.entries[at];
        let password = password.filter(|_| entry.encrypted());
        let mut source = Source {
            file: self.file.try_clone().map_err(file_error)?,
            at: start,
            left: entry.packed,
            keys: password.map(Keys::new),
        };
        if password.is_some() {
            source.read_exact(&mut [0; 12]).map_err(|_| code::BAD_ZIP)?;
        }
        let data = match entry.method {
            0 => Unpacking::Stored(source),
            8 => Unpacking::Deflated(Box::new(Inflater::new(source))),
            _ => return Err(code::BAD_ZIP),
        };
        self.current = Some(Current { data, left: entry.size, crc: 0, wanted: entry.crc });
        Ok(())
    }

    /// Reads from the open entry; 0 at its end.
    pub fn read(&mut self, buffer: &mut [u8]) -> Result<usize> {
        let current = self.current.as_mut().ok_or(code::PARAM)?;
        let len = current.left.min(buffer.len() as u64) as usize;
        let buffer = &mut buffer[..len];
        let mut read = 0;
        match &mut current.data {
            Unpacking::Stored(source) => {
                while read < len {
                    match source.read(&mut buffer[read..]).map_err(file_error)? {
                        0 => break,
                        n => read += n,
                    }
                }
            }
            Unpacking::Deflated(stream) => {
                read = stream.read(buffer).map_err(|fault| match fault {
                    Fault::Data => code::DATA,
                    Fault::Truncated => code::BUF,
                    Fault::File(_) => code::ERRNO,
                })?;
            }
        }
        current.crc = crc32(current.crc, &buffer[..read]);
        current.left -= read as u64;
        Ok(read)
    }

    /// Closes the open entry. After all of it has been read, the check sum
    /// has to agree.
    pub fn close_entry(&mut self) -> i32 {
        match self.current.take() {
            None => code::PARAM,
            Some(current) if current.left == 0 && current.crc != current.wanted => code::CRC,
            Some(_) => code::OK,
        }
    }

    /// Writes the archive again without the entries `gone` agrees with;
    /// everything else stays as it is. The numbers of entries left out and
    /// kept.
    pub fn copy_without(&mut self, target: File, gone: impl Fn(&Entry) -> bool) -> Result<(usize, usize)> {
        let mut writer = Writer::create(target);
        for at in 0..self.entries.len() {
            if gone(&self.entries[at]) {
                continue;
            }
            let from = self.before + self.entries[at].offset;
            let mut end = self.data_start(at)? + self.entries[at].packed;
            let entry = &self.entries[at];
            if entry.flags & DESCRIPTOR != 0 {
                // Its signature is optional.
                self.file.seek(SeekFrom::Start(end)).map_err(file_error)?;
                let mut mark = [0; 4];
                self.file.read_exact(&mut mark).map_err(file_error)?;
                let sizes = if entry.packed >= BIG || entry.size >= BIG { 16 } else { 8 };
                end += sizes + 4 + if u32_at(&mark, 0) == DATA_DESCRIPTOR { 4 } else { 0 };
            }
            let mut record = entry.record.clone();
            let offset = writer.position;
            match entry.offset64 {
                Some(at) => record[at..at + 8].copy_from_slice(&offset.to_le_bytes()),
                None => record[42..46].copy_from_slice(&(offset as u32).to_le_bytes()),
            }
            self.file.seek(SeekFrom::Start(from)).map_err(file_error)?;
            let copied = io::copy(&mut (&self.file).take(end - from), &mut writer.file).map_err(file_error)?;
            if copied != end - from {
                return Err(code::ERRNO);
            }
            writer.position += copied;
            writer.directory.extend_from_slice(&record);
            writer.count += 1;
        }
        let kept = writer.count as usize;
        match writer.close(Some(&self.comment)) {
            code::OK => Ok((self.entries.len() - kept, kept)),
            error => Err(error),
        }
    }
}

// ----- Writing -------------------------------------------------------------

/// What to write about a new entry.
#[derive(Default)]
pub struct New<'a> {
    pub name: &'a [u8],
    pub comment: &'a [u8],
    pub stamp: Stamp,
    pub internal: u16,
    pub external: u32,
    /// 0 stores the data, 8 packs them.
    pub method: i64,
    /// 0 to 9, or -1 for the usual one.
    pub level: i64,
    pub password: Option<&'a [u8]>,
    /// The check sum of the data, which goes into the header of an
    /// encrypted entry for a check of the password.
    pub crc: u32,
    pub utf8: bool,
    /// Whether the data may have 4 GB or more.
    pub large: bool,
}

struct Writing {
    /// The record for the central directory: the fixed part, the name and
    /// the comment.
    record: Vec<u8>,
    name_len: usize,
    offset: u64,
    large: bool,
    packer: Option<Packer>,
    keys: Option<Keys>,
    crc: u32,
    size: u64,
    packed: u64,
    kind: Kind,
}

/// What the packed data look like; zlib tells texts the same way.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Unknown,
    Text,
    Binary,
}

impl Kind {
    fn after(self, data: &[u8]) -> Kind {
        let control = |b: &u8| matches!(b, 0..=6 | 14..=25 | 28..=31);
        let plain = |b: &u8| matches!(b, 9 | 10 | 13 | 32..);
        if self == Kind::Binary || data.iter().any(control) {
            Kind::Binary
        } else if data.iter().any(plain) {
            Kind::Text
        } else {
            self
        }
    }
}

/// An archive open for writing.
pub struct Writer {
    file: File,
    /// Bytes in the file before the archive.
    before: u64,
    /// Where the next byte goes, counted from the start of the file.
    position: u64,
    directory: Vec<u8>,
    count: u64,
    current: Option<Writing>,
    pub comment: Vec<u8>,
    closed: bool,
}

impl Writer {
    /// A new archive in an empty file.
    pub fn create(file: File) -> Writer {
        Writer {
            file,
            before: 0,
            position: 0,
            directory: Vec::new(),
            count: 0,
            current: None,
            comment: Vec::new(),
            closed: false,
        }
    }

    /// A new archive after what the file has.
    pub fn create_after(mut file: File) -> Result<Writer> {
        let end = file.seek(SeekFrom::End(0)).map_err(file_error)?;
        let mut writer = Writer::create(file);
        (writer.before, writer.position) = (end, end);
        Ok(writer)
    }

    /// Adds to the archive in the file; new entries overwrite its central
    /// directory, which [`Writer::close`] writes again.
    pub fn append(mut file: File) -> Result<Writer> {
        let tail = Tail::read(&mut file)?;
        file.seek(SeekFrom::Start(tail.start)).map_err(file_error)?;
        let mut writer = Writer::create(file);
        writer.before = tail.before;
        writer.position = tail.start;
        writer.directory = tail.directory;
        writer.count = tail.count;
        writer.comment = tail.comment;
        Ok(writer)
    }

    fn put(&mut self, data: &[u8]) -> Result<()> {
        self.file.write_all(data).map_err(file_error)?;
        self.position += data.len() as u64;
        Ok(())
    }

    /// Starts an entry; one that is open ends first.
    pub fn start(&mut self, new: &New<'_>) -> i32 {
        self.try_start(new).err().unwrap_or(code::OK)
    }

    fn try_start(&mut self, new: &New<'_>) -> Result<()> {
        let too_long = new.name.len() > 0xFFFF || new.comment.len() > 0xFFFF;
        if (new.method != 0 && new.method != 8) || too_long || self.closed {
            return Err(code::PARAM);
        }
        if self.current.is_some() {
            match self.end() {
                code::OK => {}
                error => return Err(error),
            }
        }
        let mut flags = match new.level {
            8 | 9 => 2,
            2 => 4,
            1 => 6,
            _ => 0,
        };
        flags |= if new.password.is_some() { ENCRYPTED } else { 0 };
        flags |= if new.utf8 { UTF8 } else { 0 };
        let needs: u16 = if new.large { 45 } else { 20 };
        let made_by = if new.utf8 { 63 } else { needs } | if cfg!(unix) { 3 << 8 } else { 0 };

        // The part that both headers share; sizes and the check sum come
        // at the end.
        let mut shared = Vec::new();
        shared.extend_from_slice(&needs.to_le_bytes());
        shared.extend_from_slice(&flags.to_le_bytes());
        shared.extend_from_slice(&(new.method as u16).to_le_bytes());
        shared.extend_from_slice(&new.stamp.0.to_le_bytes());
        shared.extend_from_slice(&[0; 12]);
        shared.extend_from_slice(&(new.name.len() as u16).to_le_bytes());

        let mut local = LOCAL.to_le_bytes().to_vec();
        local.extend_from_slice(&shared);
        local.extend_from_slice(&(if new.large { 20u16 } else { 0 }).to_le_bytes());
        local.extend_from_slice(new.name);
        if new.large {
            local.extend_from_slice(&[1, 0, 16, 0]);
            local.extend_from_slice(&[0; 16]);
        }

        let mut record = CENTRAL.to_le_bytes().to_vec();
        record.extend_from_slice(&made_by.to_le_bytes());
        record.extend_from_slice(&shared);
        record.extend_from_slice(&[0; 2]);
        record.extend_from_slice(&(new.comment.len() as u16).to_le_bytes());
        record.extend_from_slice(&[0; 2]);
        record.extend_from_slice(&new.internal.to_le_bytes());
        record.extend_from_slice(&new.external.to_le_bytes());
        record.extend_from_slice(&[0; 4]);
        record.extend_from_slice(new.name);
        record.extend_from_slice(new.comment);

        let offset = self.position;
        let mut keys = new.password.map(Keys::new);
        let mut packed = 0;
        if let Some(keys) = &mut keys {
            let mut salt = salt();
            salt[10..].copy_from_slice(&new.crc.to_le_bytes()[2..]);
            keys.encrypt(&mut salt);
            local.extend_from_slice(&salt);
            packed = 12;
        }
        self.put(&local)?;
        self.current = Some(Writing {
            record,
            name_len: new.name.len(),
            offset,
            large: new.large,
            packer: (new.method == 8).then(|| Packer::new(new.level)),
            keys,
            crc: 0,
            size: 0,
            packed,
            kind: if new.method == 8 && new.level != 0 { Kind::Unknown } else { Kind::Binary },
        });
        Ok(())
    }

    /// Writes data of the open entry.
    pub fn write(&mut self, data: &[u8]) -> i32 {
        let Some(current) = &mut self.current else {
            return code::PARAM;
        };
        current.crc = crc32(current.crc, data);
        current.size += data.len() as u64;
        current.kind = current.kind.after(data);
        let mut out = Vec::new();
        match &mut current.packer {
            Some(packer) => packer.write(data, &mut out),
            None => out.extend_from_slice(data),
        }
        self.put_packed(out)
    }

    fn put_packed(&mut self, mut data: Vec<u8>) -> i32 {
        if let Some(current) = &mut self.current {
            current.packed += data.len() as u64;
            if let Some(keys) = &mut current.keys {
                keys.encrypt(&mut data);
            }
        }
        self.put(&data).err().unwrap_or(code::OK)
    }

    /// Ends the open entry.
    pub fn end(&mut self) -> i32 {
        let Some(packer) = self.current.as_mut().map(|c| c.packer.take()) else {
            return code::PARAM;
        };
        if let Some(packer) = packer {
            let mut out = Vec::new();
            packer.finish(&mut out);
            let result = self.put_packed(out);
            if result != code::OK {
                self.current = None;
                return result;
            }
        }
        match self.current.take() {
            Some(current) => self.finish(current).err().unwrap_or(code::OK),
            None => code::PARAM,
        }
    }

    /// Writes the sizes and the check sum into both headers.
    fn finish(&mut self, mut entry: Writing) -> Result<()> {
        let (size, packed) = (entry.size, entry.packed);
        let big = size >= BIG || packed >= BIG;
        if big && !entry.large {
            return Err(code::BAD_ZIP);
        }
        let short = |value: u64| value.min(BIG) as u32;
        let mut sums = entry.crc.to_le_bytes().to_vec();
        if entry.large {
            // The local header has the sizes in its Zip64 field.
            sums.extend_from_slice(&[0xFF; 8]);
        } else {
            sums.extend_from_slice(&short(packed).to_le_bytes());
            sums.extend_from_slice(&short(size).to_le_bytes());
        }
        let mut patch = |at: u64, data: &[u8]| {
            self.file.seek(SeekFrom::Start(at)).and_then(|_| self.file.write_all(data)).map_err(file_error)
        };
        patch(entry.offset + 14, &sums)?;
        if entry.large {
            let sizes = [size.to_le_bytes(), packed.to_le_bytes()].concat();
            patch(entry.offset + 30 + entry.name_len as u64 + 4, &sizes)?;
        }
        self.file.seek(SeekFrom::Start(self.position)).map_err(file_error)?;

        let offset = entry.offset - self.before;
        let mut extra = Vec::new();
        for value in [size, packed, offset] {
            if value >= BIG {
                extra.extend_from_slice(&value.to_le_bytes());
            }
        }
        let record = &mut entry.record;
        record[16..20].copy_from_slice(&entry.crc.to_le_bytes());
        record[20..24].copy_from_slice(&short(packed).to_le_bytes());
        record[24..28].copy_from_slice(&short(size).to_le_bytes());
        if entry.kind == Kind::Text {
            record[36..38].copy_from_slice(&1u16.to_le_bytes());
        }
        record[42..46].copy_from_slice(&short(offset).to_le_bytes());
        if !extra.is_empty() {
            let len = extra.len() as u16;
            record[6..8].copy_from_slice(&45u16.to_le_bytes());
            record[30..32].copy_from_slice(&(len + 4).to_le_bytes());
            let field = [&[1, 0][..], &len.to_le_bytes(), &extra].concat();
            let at = 46 + entry.name_len;
            record.splice(at..at, field);
        }
        self.directory.append(record);
        self.count += 1;
        Ok(())
    }

    /// Writes the central directory; without a comment the one of the
    /// archive stays.
    pub fn close(&mut self, comment: Option<&[u8]>) -> i32 {
        if self.closed {
            return code::PARAM;
        }
        let ended = if self.current.is_some() { self.end() } else { code::OK };
        self.closed = true;
        // The files before a failed one are saved even so.
        match self.write_directory(comment) {
            Err(error) if ended == code::OK => error,
            _ => ended,
        }
    }

    fn write_directory(&mut self, comment: Option<&[u8]>) -> Result<()> {
        let comment = comment.map_or_else(|| self.comment.clone(), <[u8]>::to_vec);
        let comment = &comment[..comment.len().min(0xFFFF)];
        let start = self.position;
        let offset = start - self.before;
        let directory = std::mem::take(&mut self.directory);
        let size = directory.len() as u64;
        let count = self.count;
        let mut end = Vec::new();
        if offset >= BIG || size >= BIG || count >= 0xFFFF {
            end.extend_from_slice(&END64.to_le_bytes());
            end.extend_from_slice(&44u64.to_le_bytes());
            end.extend_from_slice(&[45, 0, 45, 0]);
            end.extend_from_slice(&[0; 8]);
            for value in [count, count, size, offset] {
                end.extend_from_slice(&value.to_le_bytes());
            }
            end.extend_from_slice(&LOCATOR.to_le_bytes());
            end.extend_from_slice(&[0; 4]);
            end.extend_from_slice(&(offset + size).to_le_bytes());
            end.extend_from_slice(&1u32.to_le_bytes());
        }
        let short = count.min(0xFFFF) as u16;
        end.extend_from_slice(&END.to_le_bytes());
        end.extend_from_slice(&[0; 4]);
        end.extend_from_slice(&short.to_le_bytes());
        end.extend_from_slice(&short.to_le_bytes());
        end.extend_from_slice(&(size.min(BIG) as u32).to_le_bytes());
        end.extend_from_slice(&(offset.min(BIG) as u32).to_le_bytes());
        end.extend_from_slice(&(comment.len() as u16).to_le_bytes());
        end.extend_from_slice(comment);
        self.file.seek(SeekFrom::Start(start)).map_err(file_error)?;
        self.put(&directory)?;
        self.put(&end)?;
        // A shorter directory than before leaves nothing behind it.
        self.file.set_len(self.position).map_err(file_error)
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        if !self.closed {
            self.close(None);
        }
    }
}

/// Random bytes before encrypted data.
fn salt() -> [u8; 12] {
    use ring::rand::{SecureRandom, SystemRandom};
    let mut salt = [0; 12];
    if SystemRandom::new().fill(&mut salt).is_err() {
        // Without them the data are still readable, only weaker.
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        salt.copy_from_slice(&now.as_nanos().to_le_bytes()[..12]);
    }
    salt
}
