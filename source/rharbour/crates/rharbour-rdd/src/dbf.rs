//! The DBF table of a work area.
//!
//! Follows `source/rdd/dbf1.c` of xHarbour: the header and field
//! descriptors, the record buffer with its hot/cold states, conversion of
//! field values, appending, deleting, PACK and ZAP. Memo fields live in a
//! memo file (`memo.rs`); the plain `DBF` driver has none and fails on
//! tables with memo fields as in xHarbour.

use crate::memo::{self, memo_type, memo_version, FieldCtx, Memo, MemoConfig, MemoError};
use crate::bag::Bag;
use crate::{edbf, eg_code};
use rharbour_runtime::codepage::{self, Codepage};
use rharbour_runtime::error::{description, flags, gen, severity, RtError};
use rharbour_runtime::flock::{self, LockMode};
use rharbour_runtime::fs::{self as rfs, fo};
use rharbour_runtime::numfmt::{str_buf, Num};
use rharbour_runtime::rtl::{num_round, parse_number};
use rharbour_runtime::{date, sixcrypt, Value};
use std::cell::Cell;
use std::fs::{self as sfs, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

mod details;
mod order;
mod text;
pub use text::{
    is_text_driver, text_file_name, Delimiters, SortField, TextParams,
};
pub use order::{
    index_file_name, upper_tag, KeyVals, NewOrder, OrdCond, RelMove, SeekState, UniqueMove,
};

pub type Result<T> = std::result::Result<T, RtError>;

const HEADER_SIZE: usize = 32;
const FIELD_SIZE: usize = 32;

/// Field types (`HB_FT_*` of `include/hbapirdd.h`) that DBF tables hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldType {
    String,
    Logical,
    Date,
    Long,
    Float,
    Integer,
    Currency,
    Double,
    Time,
    DateTime,
    Timestamp,
    ModTime,
    Memo,
    Binary,
    Blob,
    Picture,
    Ole,
}

impl FieldType {
    /// Type letter of `DbStruct()` (`hb_waFieldInfo( DBS_TYPE )`).
    pub fn letter(self) -> &'static str {
        match self {
            FieldType::String => "C",
            FieldType::Logical => "L",
            FieldType::Date => "D",
            FieldType::Long => "N",
            FieldType::Float => "F",
            FieldType::Integer => "I",
            FieldType::Currency => "Y",
            FieldType::Double | FieldType::Binary => "B",
            FieldType::Time | FieldType::DateTime => "T",
            FieldType::Timestamp => "@",
            FieldType::ModTime => "=",
            FieldType::Memo => "M",
            FieldType::Blob => "W",
            FieldType::Picture => "P",
            FieldType::Ole => "G",
        }
    }

    pub fn is_memo(self) -> bool {
        matches!(
            self,
            FieldType::Memo
                | FieldType::Binary
                | FieldType::Blob
                | FieldType::Picture
                | FieldType::Ole
        )
    }
}

/// A field of an open table.
#[derive(Clone, Debug)]
pub struct Field {
    /// Upper case name.
    pub name: String,
    pub kind: FieldType,
    pub len: u16,
    pub dec: u16,
    offset: usize,
    /// `HB_FF_BINARY`: no code page translation.
    binary: bool,
}

/// A field description of `DbCreate()`: name, type, length, decimals.
#[derive(Clone, Debug)]
pub struct FieldSpec {
    pub name: Vec<u8>,
    pub kind: Vec<u8>,
    pub len: i64,
    pub dec: i64,
}

/// How to open or create a table.
pub struct OpenParams<'a> {
    /// File name as given, in the runtime code page.
    pub name: &'a [u8],
    pub shared: bool,
    pub readonly: bool,
    /// Code page of the table; the runtime code page when `None`.
    pub codepage: Option<&'static Codepage>,
    /// Code page of the runtime, for file names.
    pub runtime: &'static Codepage,
    /// Memo settings of the driver.
    pub memo: MemoConfig,
    /// Locking scheme (`DB_DBFLOCK_*`); [`lock_scheme::DEFAULT`] takes the
    /// default of the driver.
    pub lock_scheme: u8,
    /// The password of SIx encryption (`RDDI_PENDINGPASSWORD` or
    /// `RDDI_PASSWORD`), `None` for none.
    pub password: Option<&'a [u8]>,
}

/// `DB_DBFLOCK_*` locking schemes of `dbinfo.ch`.
pub mod lock_scheme {
    pub const DEFAULT: u8 = 0;
    pub const CLIP: u8 = 1;
    pub const CL53: u8 = 2;
    pub const VFP: u8 = 3;
    pub const CL53EXT: u8 = 4;
    pub const XHB64: u8 = 5;

    pub fn is_valid(scheme: i64) -> bool {
        (i64::from(CLIP)..=i64::from(XHB64)).contains(&scheme)
    }
}

/// Where the locks of a scheme live (`hb_dbfLockData()`).
struct LockData {
    pos: u64,
    dir: i8,
    file_size: u64,
    rec_size: u64,
}

/// `DBF_LOCKPOS_*`, `DBF_LOCKDIR_*`, `DBF_FLCKSIZE_*` and `DBF_RLCKSIZE_*`
/// of `hbrdddbf.h`.
fn lock_data(scheme: u8, has_tags: bool) -> Option<LockData> {
    let (pos, dir, file_size) = match scheme {
        lock_scheme::CLIP | lock_scheme::CL53 => (1_000_000_000, 1, 1_000_000_000),
        lock_scheme::CL53EXT => (4_000_000_000, 1, 294_967_295),
        lock_scheme::VFP if has_tags => (0x7fff_fffe, -1, 0x07ff_ffff),
        lock_scheme::VFP => (0x4000_0000, 2, 0x3fff_fffd),
        lock_scheme::XHB64 => (0x7FFF_FFFF_0000_0001, 1, 0x7fff_fffe),
        _ => return None,
    };
    Some(LockData {
        pos,
        dir,
        file_size,
        rec_size: 1,
    })
}

/// DOS error of an open refused by the share lock (`hb_fsExtOpen()`).
const SHARING_VIOLATION: u16 = 32;
/// DOS error of a create refused by the share lock.
const ACCESS_DENIED: u16 = 5;

/// Offset and length of the lock of a memo file (`FPT_LOCKPOS`,
/// `DBT_LOCKPOS` and their sizes).
const MEMO_LOCK: (u64, u64) = (0, 1);

/// The low level locks of `hb_dbfRawLock()`.
#[derive(Clone, Copy)]
enum RawLock {
    File,
    FileUnlock,
    Record(u32),
    RecordUnlock(u32),
    Header,
    HeaderUnlock,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TableType {
    Std,
    DbaseIv,
    Vfp,
}

/// A relation of a parent area to a child (`DBRELINFO`).
pub struct Relation {
    /// Tells relations to the same child apart.
    pub id: u64,
    /// Work area number of the child.
    pub child: u16,
    pub block: Value,
    /// The text of the expression (`dbRelation()`).
    pub text: Option<Vec<u8>>,
    /// `SCOPED`: the value also limits the child's order.
    pub scoped: bool,
    /// Older relations lead from the child back to the parent.
    pub circular: bool,
}

/// An open DBF table with the state of its work area.
pub struct Area {
    /// Work area number (1..65534).
    pub number: u16,
    /// Upper case alias.
    pub alias: String,
    /// Driver name, the subsystem of its errors.
    pub driver: &'static str,
    /// File name with the extension, as opened.
    pub file_name: Vec<u8>,
    /// Full path of the file, to find a table open twice.
    pub path: PathBuf,
    pub codepage: &'static Codepage,
    pub bof: bool,
    pub eof: bool,
    pub found: bool,
    pub top: bool,
    pub bottom: bool,
    pub shared: bool,
    pub readonly: bool,
    /// Filter codeblock and its text (`SET FILTER TO`).
    pub filter: Option<(Value, Vec<u8>)>,
    /// Scope of the last LOCATE (`dbsi` of the work area).
    pub locate: Scope,
    /// Relations to child areas in the order they were set
    /// (`lpdbRelations`).
    pub relations: Vec<Relation>,
    /// The parent area and the id of the relation that will move this
    /// area when its record is needed (`lpdbPendingRel`).
    pub pending: Option<(u16, u64)>,
    /// Set by every move, the VM then tells the children.
    pub moved: bool,
    file: File,
    header: [u8; HEADER_SIZE],
    header_len: u16,
    record_len: u16,
    table_type: TableType,
    fields: Vec<Field>,
    /// See [`Area::field_of_symbol`].
    symbol_fields: Vec<Option<u16>>,
    record: Vec<u8>,
    /// Records read ahead, see [`Area::reads_ahead`].
    ahead: ReadAhead,
    /// The program knows the handle of the file and may write to it.
    handle_given: Cell<bool>,
    rec_count: u32,
    rec_no: u32,
    valid: bool,
    positioned: bool,
    changed: bool,
    appended: bool,
    update_header: bool,
    deleted: bool,
    mod_stamp: bool,
    flocked: bool,
    locks: Vec<u32>,
    /// The header (append) lock is held (`fHeaderLocked`).
    header_locked: bool,
    /// `bLockType`.
    lock_scheme: u8,
    /// The table has memo fields (`fHasMemo`).
    has_memo: bool,
    /// The table has a structural index (`fHasTags`, bit 0 of header
    /// byte 28).
    has_tags: bool,
    /// `bMemoType`, `uiMemoVersion` and `ulMemoBlockSize` of the area.
    memo_kind: u8,
    memo_version: u8,
    memo_block: u32,
    memo_cfg: MemoConfig,
    memo: Option<Memo>,
    /// The temporary memo file of a running PACK.
    pack_memo: Option<(File, PathBuf)>,
    /// The block size of that file.
    pack_block: u32,
    /// Open index files (`lpIndexes`) and the controlling order as bag
    /// and tag (`lpCurTag`), `None` for the natural order.
    bags: Vec<Bag>,
    cur_tag: Option<(usize, usize)>,
    /// A shared append waits for its keys (`fNtxAppend`).
    ntx_append: bool,
    /// Keys handed over by the caller, see [`Area::wants_hot_keys`] and
    /// friends.
    hot_keys: Option<KeyVals>,
    cold_keys: Option<KeyVals>,
    cur_key: Option<(usize, u32, Vec<u8>)>,
    /// Conditions for the next new order (`lpdbOrdCondInfo`).
    pub ord_cond: Option<OrdCond>,
    /// A text file of the transfer drivers instead of a table.
    text: Option<Box<text::TextFile>>,
    /// The key of SIx encryption (`pCryptKey`), the header says the table
    /// is encrypted (`fTableEncrypted`) and the current record is
    /// (`fEncrypted`).
    crypt_key: Option<[u8; 8]>,
    table_encrypted: bool,
    rec_encrypted: bool,
    /// The trigger function of SIx Driver (`pTriggerSym`) and whether it
    /// runs (`fTrigger`); the VM calls it.
    pub trigger: Option<String>,
    pub trigger_on: bool,
    /// `uiDirtyRead`: the area's own setting, `None` follows the driver.
    /// rHarbour only keeps it, indexes are always read under a lock.
    pub dirty_read: Option<bool>,
    /// hb_dbCreateTemp(): the files are removed with the area.
    pub delete_on_close: bool,
}

/// Consecutive records of the file as they are in it.
#[derive(Default)]
struct ReadAhead {
    bytes: Vec<u8>,
    /// The first record and the number of records.
    first: u32,
    count: u32,
    /// The record read last: a neighbour asks for a block.
    last: u32,
}

/// Bytes of a block of [`ReadAhead`].
const AHEAD_SIZE: usize = 32 * 1024;

/// Splits a file name into its directory, base name and extension the way
/// `hb_fsFNameSplit()` does.
fn split_name(name: &[u8]) -> (&[u8], &[u8], Option<&[u8]>) {
    let is_sep = |c: &u8| *c == b'/' || *c == b'\\' || (cfg!(windows) && *c == b':');
    let start = name.iter().rposition(is_sep).map_or(0, |p| p + 1);
    let (dir, file) = name.split_at(start);
    match file.iter().rposition(|c| *c == b'.') {
        Some(dot) if dot > 0 => (dir, &file[..dot], Some(&file[dot..])),
        _ => (dir, file, None),
    }
}

/// The file name with the default `.dbf` extension when it has none.
pub fn table_file_name(name: &[u8]) -> Vec<u8> {
    let mut full = name.to_vec();
    if split_name(name).2.is_none() {
        full.extend_from_slice(b".dbf");
    }
    full
}

/// Default alias of a table: its base name in upper case.
pub fn default_alias(name: &[u8]) -> String {
    let base = split_name(name).1;
    let base = match base.iter().rposition(|c| *c == b':') {
        Some(p) => &base[p + 1..],
        None => base,
    };
    let text: String = base
        .iter()
        .map(|b| char::from(b.to_ascii_uppercase()))
        .collect();
    text.trim().to_owned()
}

/// The absolute path of a table file, the same for every spelling of its
/// name.
pub fn full_path(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

pub(crate) fn le16(bytes: &[u8]) -> u16 {
    u16::from_le_bytes([bytes[0], bytes[1]])
}

fn le24(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], 0])
}

pub(crate) fn le32(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

fn sign24(value: u32) -> i64 {
    i64::from(((value << 8) as i32) >> 8)
}

pub(crate) fn read_at(file: &File, buffer: &mut [u8], offset: u64) -> io::Result<usize> {
    let mut total = 0;
    while total < buffer.len() {
        match read_once(file, &mut buffer[total..], offset + total as u64) {
            Ok(0) => break,
            Ok(n) => total += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            // Windows reports the end of the file as an error here.
            #[cfg(windows)]
            Err(e) if e.raw_os_error() == Some(38) => break,
            Err(e) => return Err(e),
        }
    }
    Ok(total)
}

/// One call of the system instead of a seek and a read.
#[cfg(unix)]
fn read_once(file: &File, buffer: &mut [u8], offset: u64) -> io::Result<usize> {
    std::os::unix::fs::FileExt::read_at(file, buffer, offset)
}

#[cfg(windows)]
fn read_once(file: &File, buffer: &mut [u8], offset: u64) -> io::Result<usize> {
    std::os::windows::fs::FileExt::seek_read(file, buffer, offset)
}

pub(crate) fn write_at(file: &File, data: &[u8], offset: u64) -> io::Result<()> {
    #[cfg(unix)]
    return std::os::unix::fs::FileExt::write_all_at(file, data, offset);
    #[cfg(windows)]
    {
        let mut total = 0;
        while total < data.len() {
            let at = offset + total as u64;
            match std::os::windows::fs::FileExt::seek_write(file, &data[total..], at) {
                Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
                Ok(n) => total += n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}

/// `HB_LIM_INT*`: bytes needed for an integer.
fn int_size(value: i64) -> u16 {
    if i8::try_from(value).is_ok() {
        1
    } else if i16::try_from(value).is_ok() {
        2
    } else if (-0x80_0000..0x80_0000).contains(&value) {
        3
    } else if i32::try_from(value).is_ok() {
        4
    } else {
        8
    }
}

/// `HB_DBL_LIM_INT64`.
fn fits_i64(value: f64) -> bool {
    (-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0).contains(&value)
}

/// `hb_numDecConv()`.
fn dec_conv(value: f64, dec: i32) -> f64 {
    match dec.cmp(&0) {
        std::cmp::Ordering::Greater => num_round(value / 10f64.powi(dec), dec),
        std::cmp::Ordering::Less => num_round(value * 10f64.powi(-dec), 0),
        std::cmp::Ordering::Equal => num_round(value, 0),
    }
}

pub(crate) fn os_error(error: &io::Error) -> u16 {
    rfs::dos_error(error)
}

impl ReadAhead {
    fn has(&self, rec: u32) -> bool {
        rec >= self.first && rec - self.first < self.count
    }

    /// A record written to the file.
    fn put(&mut self, rec: u32, record: &[u8]) {
        if self.has(rec) {
            let at = (rec - self.first) as usize * record.len();
            self.bytes[at..at + record.len()].copy_from_slice(record);
        }
    }
}

impl Area {
    /// An error of this work area's driver (`hb_dbfErrorRT()` and
    /// `hb_waError()`).
    pub fn error(
        &self,
        gen_code: u16,
        sub_code: u16,
        file: Option<&[u8]>,
        os_code: u16,
        flags: u8,
    ) -> RtError {
        driver_error(self.driver, gen_code, sub_code, file, os_code, flags)
    }

    fn field_error(&self, sub_code: u16, index: usize, flags: u8) -> RtError {
        let gen_code = eg_code(sub_code);
        let mut error = self.error(gen_code, sub_code, None, 0, flags);
        error.operation = self.fields[index].name.clone().into_boxed_str();
        error
    }

    /// Opens a table (`hb_dbfOpen()`); the cursor is not positioned yet,
    /// the caller goes to the top.
    pub fn open(
        driver: &'static str,
        number: u16,
        alias: String,
        params: &OpenParams,
    ) -> Result<Area> {
        let file_name = rfs::with_defaults(&table_file_name(params.name), params.runtime);
        let flags_open = (if params.readonly {
            fo::READ
        } else {
            fo::READWRITE
        }) | (if params.shared {
            fo::DENYNONE
        } else {
            fo::EXCLUSIVE
        });
        let mut options = OpenOptions::new();
        options.read(true).write(!params.readonly);
        rfs::share_mode(&mut options, flags_open);
        let path = rfs::os_path(&file_name, params.runtime);
        let file = options.open(&path).map_err(|e| {
            driver_error(
                driver,
                gen::OPEN,
                edbf::OPEN_DBF,
                Some(&file_name),
                os_error(&e),
                flags::CAN_RETRY | flags::CAN_DEFAULT,
            )
        })?;
        // `FXO_SHARELOCK`: other processes see an exclusive open on Unix.
        if !flock::share_lock(&file, !params.readonly && !params.shared) {
            return Err(driver_error(
                driver,
                gen::OPEN,
                edbf::OPEN_DBF,
                Some(&file_name),
                SHARING_VIOLATION,
                flags::CAN_RETRY | flags::CAN_DEFAULT,
            ));
        }
        let mut area = Area::new(
            driver,
            number,
            alias,
            file,
            file_name,
            full_path(&path),
            params,
        );
        area.read_header()?;
        area.read_fields()?;
        if area.has_memo {
            area.open_memo(params)?;
        }
        area.rec_count = area.calc_rec_count();
        if let Some(password) = params.password {
            area.set_password(password);
        }
        Ok(area)
    }

    /// The table name without its extension, the base of the memo name.
    fn base_name(&self) -> Vec<u8> {
        let (dir, base, _) = split_name(&self.file_name);
        [dir, base].concat()
    }

    /// `SELF_OPENMEMFILE()`: `hb_dbfOpenMemFile()` of the plain driver,
    /// `hb_fptOpenMemFile()` of the others.
    fn open_memo(&mut self, params: &OpenParams) -> Result<()> {
        let base = self.base_name();
        if !self.memo_cfg.supported {
            return Err(self.error(gen::OPEN, edbf::OPEN_DBF, Some(&base), 0, 0));
        }
        // SMT memo files are not supported.
        if self.memo_kind != memo_type::DBT && self.memo_kind != memo_type::FPT {
            return Err(self.error(gen::OPEN, edbf::MEMOTYPE, Some(&base), 0, 0));
        }
        let name = [base, self.memo_cfg.area_ext(self.memo_kind)].concat();
        let flags_open = (if params.readonly {
            fo::READ
        } else {
            fo::READWRITE
        }) | (if params.shared {
            fo::DENYNONE
        } else {
            fo::EXCLUSIVE
        });
        let mut options = OpenOptions::new();
        options.read(true).write(!params.readonly);
        rfs::share_mode(&mut options, flags_open);
        let mut file = options
            .open(rfs::os_path(&name, params.runtime))
            .map_err(|e| {
                self.error(
                    gen::OPEN,
                    edbf::OPEN_MEMO,
                    Some(&name),
                    os_error(&e),
                    flags::CAN_RETRY | flags::CAN_DEFAULT,
                )
            })?;
        if !flock::share_lock(&file, !params.readonly && !params.shared) {
            return Err(self.error(
                gen::OPEN,
                edbf::OPEN_MEMO,
                Some(&name),
                SHARING_VIOLATION,
                flags::CAN_RETRY | flags::CAN_DEFAULT,
            ));
        }
        let (start, len) = MEMO_LOCK;
        if params.shared {
            flock::lock(&file, start, len, LockMode::SHARED_WAIT);
        }
        let (version, block_size) = memo::read_header(&mut file, self.memo_kind);
        if params.shared {
            flock::unlock(&file, start, len);
        }
        if block_size == 0 {
            return Err(self.error(gen::CORRUPTION, edbf::CORRUPT, Some(&name), 0, 0));
        }
        self.memo_version = version;
        self.memo_block = block_size;
        self.memo = Some(Memo::new(file, name, self.memo_kind, version, block_size));
        Ok(())
    }

    /// `hb_fptCreateMemFile()` for a new table.
    fn create_memo(&mut self, runtime: &'static Codepage) -> Result<()> {
        let base = self.base_name();
        if !self.memo_cfg.supported {
            // The plain DBF driver has no memo file (`hb_dbfCreateMemFile()`).
            return Err(self.error(gen::CREATE, edbf::DATATYPE, Some(&base), 0, 0));
        }
        if self.memo_kind != memo_type::DBT && self.memo_kind != memo_type::FPT {
            return Err(self.error(gen::CREATE, edbf::MEMOTYPE, Some(&base), 0, 0));
        }
        self.memo_version = if self.memo_kind == memo_type::FPT {
            self.memo_cfg.rddi_version()
        } else {
            memo_version::STD
        };
        self.memo_block = if self.memo_kind == memo_type::DBT {
            memo::DBT_DEFBLOCKSIZE
        } else {
            self.memo_cfg.rddi_block_size()
        };
        let name = [base, self.memo_cfg.area_ext(self.memo_kind)].concat();
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        rfs::share_mode(&mut options, fo::READWRITE | fo::EXCLUSIVE);
        let mut file = options.open(rfs::os_path(&name, runtime)).map_err(|e| {
            self.error(
                gen::CREATE,
                edbf::CREATE_MEMO,
                Some(&name),
                os_error(&e),
                flags::CAN_RETRY,
            )
        })?;
        // Truncate only a properly locked file (`hb_fsExtOpen()`).
        if !flock::share_lock(&file, true) || file.set_len(0).is_err() {
            return Err(self.error(
                gen::CREATE,
                edbf::CREATE_MEMO,
                Some(&name),
                ACCESS_DENIED,
                flags::CAN_RETRY,
            ));
        }
        memo::init_file(
            &mut file,
            self.memo_kind,
            self.memo_version,
            self.memo_block,
        )
        .map_err(|e| self.error(gen::WRITE, edbf::WRITE, Some(&name), os_error(&e), 0))?;
        self.memo = Some(Memo::new(
            file,
            name,
            self.memo_kind,
            self.memo_version,
            self.memo_block,
        ));
        Ok(())
    }

    /// `hb_memoErrorRT()`: an error of the memo file.
    fn memo_error(&self, error: MemoError, flags: u8) -> RtError {
        let name = self.memo.as_ref().map(|m| m.name.clone());
        self.error(
            eg_code(error.sub_code),
            error.sub_code,
            name.as_deref(),
            error.os_code,
            flags,
        )
    }

    /// `hb_dbfGetMemoData()`: the block number in a memo field.
    fn memo_block_of(&self, index: usize) -> Result<u32> {
        let field = &self.fields[index];
        let data = &self.record[field.offset..field.offset + usize::from(field.len)];
        match field.len {
            4 => Ok(le32(data)),
            10 => {
                // Access fills the field of a NULL memo with chr(0).
                if data[0] == 0 {
                    return Ok(0);
                }
                let mut value = 0u32;
                for &byte in data {
                    if byte.is_ascii_digit() {
                        value = value.wrapping_mul(10).wrapping_add(u32::from(byte - b'0'));
                    } else if byte != b' ' || value != 0 {
                        return Err(self.error(
                            gen::CORRUPTION,
                            edbf::CORRUPT,
                            Some(&self.file_name),
                            0,
                            flags::CAN_DEFAULT,
                        ));
                    }
                }
                Ok(value)
            }
            _ => Ok(0),
        }
    }

    /// `hb_dbfSetMemoData()`.
    fn set_memo_block(&mut self, index: usize, block: u32) {
        let field = &self.fields[index];
        let slot = &mut self.record[field.offset..field.offset + usize::from(field.len)];
        match slot.len() {
            4 => slot.copy_from_slice(&block.to_le_bytes()),
            10 => {
                let mut rest = block;
                for byte in slot.iter_mut().rev() {
                    if rest > 0 {
                        *byte = b'0' + (rest % 10) as u8;
                        rest /= 10;
                    } else {
                        *byte = b' ';
                    }
                }
            }
            _ => {}
        }
    }

    /// `DbInfo( DBI_MEMOEXT )`.
    pub fn memo_ext(&self) -> Vec<u8> {
        match &self.memo {
            Some(memo) => split_name(&memo.name)
                .2
                .map_or_else(Vec::new, <[u8]>::to_vec),
            None => self.memo_cfg.area_ext(self.memo_kind),
        }
    }

    /// `DbInfo( DBI_MEMOTYPE )`.
    pub fn memo_type(&self) -> u8 {
        if !self.memo_cfg.supported {
            memo_type::NONE
        } else if self.memo_kind != 0 {
            self.memo_kind
        } else {
            self.memo_cfg.rddi_type()
        }
    }

    /// `DbInfo( DBI_MEMOBLOCKSIZE )`.
    pub fn memo_block_size(&self) -> u32 {
        if self.memo_kind != 0 && self.memo_block != 0 {
            self.memo_block
        } else if self.memo_kind == memo_type::DBT {
            memo::DBT_DEFBLOCKSIZE
        } else {
            self.memo_cfg.rddi_block_size()
        }
    }

    /// `DbInfo( DBI_MEMOVERSION )`.
    pub fn memo_version(&self) -> u8 {
        if self.memo_kind != 0 && self.memo_version != 0 {
            self.memo_version
        } else {
            self.memo_cfg.rddi_version()
        }
    }

    /// Whether the driver keeps memo files.
    pub fn memo_supported(&self) -> bool {
        self.memo_cfg.supported
    }

    fn new(
        driver: &'static str,
        number: u16,
        alias: String,
        file: File,
        file_name: Vec<u8>,
        path: PathBuf,
        params: &OpenParams,
    ) -> Area {
        Area {
            number,
            alias,
            driver,
            file_name,
            path,
            codepage: params.codepage.unwrap_or(params.runtime),
            bof: false,
            eof: false,
            found: false,
            top: false,
            bottom: false,
            shared: params.shared,
            readonly: params.readonly,
            filter: None,
            locate: Scope::default(),
            relations: Vec::new(),
            pending: None,
            moved: false,
            file,
            header: [0; HEADER_SIZE],
            header_len: 0,
            record_len: 1,
            table_type: TableType::Std,
            fields: Vec::new(),
            symbol_fields: Vec::new(),
            record: Vec::new(),
            ahead: ReadAhead::default(),
            handle_given: Cell::new(false),
            rec_count: 0,
            rec_no: 0,
            valid: false,
            positioned: false,
            changed: false,
            appended: false,
            update_header: false,
            deleted: false,
            mod_stamp: false,
            flocked: false,
            locks: Vec::new(),
            header_locked: false,
            // `hb_dbfOpen()` takes CLIP, `hb_cdxOpen()` VFP when nothing
            // is set.
            lock_scheme: match params.lock_scheme {
                lock_scheme::DEFAULT if driver == "DBFCDX" => lock_scheme::VFP,
                lock_scheme::DEFAULT => lock_scheme::CLIP,
                scheme => scheme,
            },
            has_memo: false,
            has_tags: false,
            memo_kind: memo_type::NONE,
            memo_version: 0,
            memo_block: 0,
            memo_cfg: params.memo.clone(),
            memo: None,
            pack_memo: None,
            pack_block: 0,
            bags: Vec::new(),
            cur_tag: None,
            ntx_append: false,
            hot_keys: None,
            cold_keys: None,
            cur_key: None,
            ord_cond: None,
            text: None,
            crypt_key: None,
            table_encrypted: false,
            rec_encrypted: false,
            trigger: None,
            trigger_on: false,
            dirty_read: None,
            delete_on_close: false,
        }
    }

    /// `hb_dbfPasswordSet()`: sets the key of a password (an empty one
    /// clears it; `raw` takes the 8 bytes of a key as they are) unless the
    /// table has memo fields. Returns the old key and whether a new one is
    /// set.
    pub fn set_password_with(&mut self, password: &[u8], raw: bool) -> (Option<[u8; 8]>, bool) {
        let old = self.crypt_key;
        if self.has_memo || (raw && password.len() != 8) {
            return (old, false);
        }
        if self.positioned && !self.record.is_empty() {
            // The buffer is read again with the new key.
            let _ = self.go_cold();
            self.valid = false;
        }
        self.crypt_key = if password.is_empty() {
            None
        } else if raw {
            Some(sixcrypt::key_of(password))
        } else {
            Some(sixcrypt::table_key(password))
        };
        (old, self.crypt_key.is_some())
    }

    /// A password for the area, see [`Area::set_password_with`].
    pub fn set_password(&mut self, password: &[u8]) -> (Option<[u8; 8]>, bool) {
        self.set_password_with(password, false)
    }

    /// `DbInfo( DBI_ISENCRYPTED )`.
    pub fn is_encrypted(&self) -> bool {
        self.table_encrypted
    }

    /// The key of SIx encryption of the area (`DBI_PASSWORD` of
    /// `Sx_Encrypt()`).
    pub fn crypt_key(&self) -> Option<[u8; 8]> {
        self.crypt_key
    }

    /// `hb_dbfTableCrypt()` (`DbInfo( DBI_ENCRYPT )` and `DBI_DECRYPT`):
    /// rewrites all records of an exclusive table encrypted with the
    /// password (or the key already set) or decrypted.
    pub fn table_crypt(&mut self, password: Option<&[u8]>, encrypt: bool) -> Result<()> {
        let allowed = if encrypt {
            !self.table_encrypted && !self.has_memo
        } else {
            self.table_encrypted
        };
        if self.readonly || self.shared || !allowed || self.is_text() {
            return Ok(());
        }
        self.go_cold()?;
        let old_key = self.crypt_key;
        let new = password
            .filter(|p| !self.has_memo && !p.is_empty())
            .map(sixcrypt::table_key);
        let (old_key, new_key) = if encrypt {
            (old_key, new.or(old_key))
        } else {
            (old_key.or(new), None)
        };
        let count = self.calc_rec_count();
        let (rec_no, positioned) = (self.rec_no, self.positioned);
        let mut result = Ok(());
        for rec in 1..=count {
            self.crypt_key = old_key;
            self.rec_no = rec;
            self.positioned = true;
            if let Err(error) = self.read_record() {
                result = Err(error);
                break;
            }
            self.crypt_key = new_key;
            self.rec_encrypted = encrypt;
            if let Err(error) = self.write_record() {
                result = Err(error);
                break;
            }
        }
        self.crypt_key = new_key;
        self.rec_no = rec_no;
        self.positioned = positioned;
        self.valid = false;
        result?;
        self.table_encrypted = encrypt;
        self.write_header()
    }

    /// `hb_dbfReadDBHeader()`.
    fn read_header(&mut self) -> Result<()> {
        let mut header = [0u8; HEADER_SIZE];
        let read = read_at(&self.file, &mut header, 0);
        self.has_tags = header[28] & 0x01 != 0;
        let sub_code = match read {
            Ok(HEADER_SIZE) => match header[0] {
                0x30..=0x32 => {
                    self.table_type = TableType::Vfp;
                    if header[28] & 0x02 != 0 {
                        self.memo_kind = memo_type::FPT;
                        self.has_memo = true;
                    }
                    0
                }
                0x02 | 0x03 => 0,
                0x04 | 0x7B | 0x8B | 0x83 => {
                    if header[0] != 0x83 {
                        self.table_type = TableType::DbaseIv;
                    }
                    self.memo_kind = memo_type::DBT;
                    self.has_memo = true;
                    0
                }
                0xE5 => {
                    self.memo_kind = memo_type::SMT;
                    self.has_memo = true;
                    0
                }
                0xF5 => {
                    self.memo_kind = memo_type::FPT;
                    self.has_memo = true;
                    0
                }
                // Tables encrypted by SIx.
                0x06 => {
                    self.table_encrypted = true;
                    0
                }
                0x86 => {
                    self.table_encrypted = true;
                    self.memo_kind = memo_type::DBT;
                    self.has_memo = true;
                    0
                }
                0xE6 => {
                    self.table_encrypted = true;
                    self.memo_kind = memo_type::SMT;
                    self.has_memo = true;
                    0
                }
                0xF6 => {
                    self.table_encrypted = true;
                    self.memo_kind = memo_type::FPT;
                    self.has_memo = true;
                    0
                }
                _ => edbf::CORRUPT,
            },
            _ => edbf::READ,
        };
        if sub_code != 0 {
            let os_code = match &read {
                Err(e) => os_error(e),
                _ => 0,
            };
            return Err(self.error(
                eg_code(sub_code),
                sub_code,
                Some(&self.file_name.clone()),
                os_code,
                flags::CAN_RETRY | flags::CAN_DEFAULT,
            ));
        }
        self.header = header;
        self.header_len = le16(&header[8..]);
        self.rec_count = le32(&header[4..]);
        Ok(())
    }

    fn corrupt(&self) -> RtError {
        self.error(
            gen::CORRUPTION,
            edbf::CORRUPT,
            Some(&self.file_name),
            0,
            flags::CAN_DEFAULT,
        )
    }

    /// The field descriptors of `hb_dbfOpen()`.
    fn read_fields(&mut self) -> Result<()> {
        let count = usize::from(self.header_len).saturating_sub(HEADER_SIZE) / FIELD_SIZE;
        let mut buffer = vec![0u8; count * FIELD_SIZE];
        match read_at(&self.file, &mut buffer, HEADER_SIZE as u64) {
            Ok(n) if n == buffer.len() => {}
            result => {
                let os_code = result.as_ref().err().map_or(0, os_error);
                let sub_code = if os_code == 0 {
                    edbf::CORRUPT
                } else {
                    edbf::READ
                };
                return Err(self.error(
                    eg_code(sub_code),
                    sub_code,
                    Some(&self.file_name),
                    os_code,
                    flags::CAN_RETRY | flags::CAN_DEFAULT,
                ));
            }
        }
        self.record_len = 1;
        for desc in buffer.chunks(FIELD_SIZE) {
            if desc[0] == 0x0D {
                break;
            }
            let field_flags = desc[18];
            if self.table_type == TableType::Vfp && field_flags & 0x01 != 0 {
                // Hidden system fields of Visual FoxPro.
                self.record_len += u16::from(desc[16]);
                continue;
            }
            let name_end = desc[..10].iter().position(|c| *c == 0).unwrap_or(10);
            let name: String = desc[..name_end].iter().map(|b| char::from(*b)).collect();
            let mut len = u16::from(desc[16]);
            let mut dec = 0;
            let mut binary = self.table_type == TableType::Vfp && field_flags & 0x04 != 0;
            let kind = match desc[11] {
                b'C' => {
                    len += u16::from(desc[17]) * 256;
                    FieldType::String
                }
                b'L' => {
                    len = 1;
                    FieldType::Logical
                }
                b'D' => {
                    if len != 3 && len != 4 {
                        len = 8;
                    }
                    FieldType::Date
                }
                b'I' | b'Y' => {
                    if (len > 4 && len != 8) || len == 0 {
                        len = if desc[11] == b'I' { 4 } else { 8 };
                    }
                    dec = u16::from(desc[17]);
                    if desc[11] == b'I' {
                        FieldType::Integer
                    } else {
                        FieldType::Currency
                    }
                }
                b'2' | b'4' => {
                    len = u16::from(desc[11] - b'0');
                    FieldType::Integer
                }
                b'N' => {
                    dec = u16::from(desc[17]);
                    FieldType::Long
                }
                b'F' => {
                    dec = u16::from(desc[17]);
                    FieldType::Float
                }
                b'B' if self.table_type == TableType::DbaseIv && len == 10 => {
                    self.has_memo = true;
                    binary = true;
                    FieldType::Binary
                }
                b'B' | b'O' | b'8' => {
                    dec = u16::from(desc[17]);
                    if len != 8 {
                        return Err(self.corrupt());
                    }
                    FieldType::Double
                }
                b'T' if len == 4 => FieldType::Time,
                b'T' if len == 8 => FieldType::DateTime,
                b'@' | b'=' => {
                    if len != 8 {
                        return Err(self.corrupt());
                    }
                    self.mod_stamp = true;
                    if desc[11] == b'@' {
                        FieldType::Timestamp
                    } else {
                        FieldType::ModTime
                    }
                }
                b'M' => {
                    self.has_memo = true;
                    FieldType::Memo
                }
                b'W' | b'P' | b'G' => {
                    self.has_memo = true;
                    binary = true;
                    match desc[11] {
                        b'W' => FieldType::Blob,
                        b'P' => FieldType::Picture,
                        _ => FieldType::Ole,
                    }
                }
                // Autoincrement, row version, variant and variable length
                // fields are not supported yet.
                _ => return Err(self.corrupt()),
            };
            self.fields.push(Field {
                name,
                kind,
                len,
                dec,
                offset: usize::from(self.record_len),
                binary,
            });
            self.record_len += len;
        }
        self.record = vec![b' '; usize::from(self.record_len)];
        Ok(())
    }

    /// Creates a table (`hb_waCreateFields()` and `hb_dbfCreate()`): the
    /// new area is exclusive and not positioned yet.
    pub fn create(
        driver: &'static str,
        number: u16,
        alias: String,
        params: &OpenParams,
        specs: &[FieldSpec],
        operation: &str,
    ) -> Result<Area> {
        let fields = parse_specs(specs, operation)?;
        let file_name = rfs::with_defaults(&table_file_name(params.name), params.runtime);
        if fields.len() * FIELD_SIZE + HEADER_SIZE + 2 > usize::from(u16::MAX) {
            return Err(driver_error(
                driver,
                gen::CREATE,
                edbf::DATAWIDTH,
                Some(params.name),
                0,
                0,
            ));
        }
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        rfs::share_mode(&mut options, fo::READWRITE | fo::EXCLUSIVE);
        let path = rfs::os_path(&file_name, params.runtime);
        let file = options.open(&path).map_err(|e| {
            driver_error(
                driver,
                gen::CREATE,
                edbf::CREATE_DBF,
                Some(&file_name),
                os_error(&e),
                flags::CAN_RETRY | flags::CAN_DEFAULT,
            )
        })?;
        // Truncate only a properly locked file (`hb_fsExtOpen()`).
        if !flock::share_lock(&file, true) || file.set_len(0).is_err() {
            return Err(driver_error(
                driver,
                gen::CREATE,
                edbf::CREATE_DBF,
                Some(&file_name),
                ACCESS_DENIED,
                flags::CAN_RETRY | flags::CAN_DEFAULT,
            ));
        }
        let create = OpenParams {
            shared: false,
            readonly: false,
            memo: params.memo.clone(),
            ..*params
        };
        let mut area = Area::new(
            driver,
            number,
            alias,
            file,
            file_name,
            full_path(&path),
            &create,
        );
        let mut descriptors = vec![0u8; fields.len() * FIELD_SIZE + 3];
        let mut record_len = 1u16;
        for (field, desc) in fields.into_iter().zip(descriptors.chunks_mut(FIELD_SIZE)) {
            let name = field.name.as_bytes();
            let n = name.len().min(10);
            desc[..n].copy_from_slice(&name[..n]);
            let (letter, len, dec) = match field.kind {
                FieldType::String => (b'C', (field.len & 0xFF) as u8, (field.len >> 8) as u8),
                FieldType::Logical => (b'L', 1, 0),
                FieldType::Date => (b'D', field.len as u8, 0),
                FieldType::Long => (b'N', field.len as u8, field.dec as u8),
                FieldType::Float => (b'F', field.len as u8, field.dec as u8),
                FieldType::Double => (b'B', 8, field.dec as u8),
                FieldType::Integer | FieldType::Currency => {
                    (b'I', field.len as u8, field.dec as u8)
                }
                FieldType::Time | FieldType::DateTime => {
                    if field.len == 8 {
                        desc[18] |= 0x04; // HB_FF_BINARY
                    }
                    (b'T', field.len as u8, 0)
                }
                FieldType::Timestamp => {
                    desc[18] |= 0x04;
                    area.mod_stamp = true;
                    (b'@', 8, 0)
                }
                FieldType::ModTime => {
                    area.mod_stamp = true;
                    (b'=', 8, 0)
                }
                FieldType::Memo
                | FieldType::Binary
                | FieldType::Blob
                | FieldType::Picture
                | FieldType::Ole => {
                    area.has_memo = true;
                    let letter = match field.kind {
                        FieldType::Memo => b'M',
                        FieldType::Binary => b'B',
                        FieldType::Blob => b'W',
                        FieldType::Picture => b'P',
                        _ => b'G',
                    };
                    if matches!(
                        field.kind,
                        FieldType::Blob | FieldType::Picture | FieldType::Ole
                    ) {
                        desc[18] |= 0x04; // HB_FF_BINARY
                    }
                    (letter, field.len as u8, 0)
                }
            };
            desc[11] = letter;
            desc[16] = len;
            desc[17] = dec;
            let mut field = field;
            field.offset = usize::from(record_len);
            record_len += field.len;
            area.fields.push(field);
        }
        let size = area.fields.len() * FIELD_SIZE + 2;
        descriptors[size - 2] = 0x0D;
        descriptors[size - 1] = 0;
        descriptors[size] = 0x1A;
        area.record_len = record_len;
        area.record = vec![b' '; usize::from(record_len)];
        area.header_len = (HEADER_SIZE + size) as u16;
        if area.has_memo {
            // `DBI_MEMOTYPE` of a new area: the type of the driver (none
            // for the plain DBF driver).
            area.memo_kind = if area.memo_cfg.supported {
                area.memo_cfg.rddi_type()
            } else {
                memo_type::NONE
            };
        }
        if let Some(password) = params.password {
            if area.set_password(password).1 {
                area.table_encrypted = true;
            }
        }
        area.header[0] = 0x03;
        area.update_header = true;
        area.write_header()?;
        let file_name = area.file_name.clone();
        write_at(&area.file, &descriptors, HEADER_SIZE as u64)
            .map_err(|e| area.error(gen::WRITE, edbf::WRITE, Some(&file_name), os_error(&e), 0))?;
        if area.has_memo {
            area.create_memo(params.runtime)?;
        }
        area.rec_count = area.calc_rec_count();
        Ok(area)
    }

    /// `hb_dbfCalcRecCount()`.
    fn calc_rec_count(&self) -> u32 {
        let size = self.file.metadata().map_or(0, |m| m.len());
        (size.saturating_sub(u64::from(self.header_len)) / u64::from(self.record_len.max(1))) as u32
    }

    /// `hb_dbfWriteDBHeader()`.
    pub(crate) fn write_header(&mut self) -> Result<()> {
        if self.readonly {
            return Err(self.error(gen::READONLY, edbf::READONLY, None, 0, 0));
        }
        self.header[28] = u8::from(self.has_tags);
        self.header[0] = match self.table_type {
            TableType::Vfp => {
                if self.has_memo && self.memo_kind == memo_type::FPT {
                    self.header[28] |= 0x02;
                }
                0x30
            }
            TableType::DbaseIv if self.has_memo => 0x8B,
            TableType::Std if self.has_memo => match self.memo_kind {
                memo_type::DBT => 0x83,
                memo_type::FPT => 0xF5,
                memo_type::SMT => 0xE5,
                _ => 0x03,
            },
            _ => 0x03,
        };
        if self.table_encrypted {
            self.header[0] = (self.header[0] & 0xF0) | 0x06;
        }
        let (year, month, day, _) = rharbour_runtime::clock::local_now();
        self.header[1] = (year - 1900) as u8;
        self.header[2] = month as u8;
        self.header[3] = day as u8;
        let mut header_lock = false;
        if self.shared {
            if !self.header_locked {
                if !self.raw_lock(RawLock::Header) {
                    return Err(self.error(gen::LOCK, edbf::LOCK, None, 0, 0));
                }
                header_lock = true;
            }
            self.rec_count = self.calc_rec_count();
        } else {
            // Exclusive: the end of file mark follows the last record.
            let end =
                u64::from(self.header_len) + u64::from(self.record_len) * u64::from(self.rec_count);
            let size = self.file.metadata().map_or(0, |m| m.len());
            if size > end {
                let _ = write_at(&self.file, &[0x1A], end);
                let _ = self.file.set_len(end + 1);
            }
        }
        self.header[4..8].copy_from_slice(&self.rec_count.to_le_bytes());
        self.header[8..10].copy_from_slice(&self.header_len.to_le_bytes());
        self.header[10..12].copy_from_slice(&self.record_len.to_le_bytes());
        let header = self.header;
        let result = write_at(&self.file, &header, 0);
        self.update_header = false;
        if header_lock {
            self.raw_lock(RawLock::HeaderUnlock);
        }
        result.map_err(|e| {
            self.error(
                gen::WRITE,
                edbf::WRITE,
                Some(&self.file_name),
                os_error(&e),
                0,
            )
        })
    }

    /// `hb_dbfReadRecord()`.
    fn read_record(&mut self) -> Result<()> {
        if !self.positioned {
            self.valid = true;
            return Ok(());
        }
        if self.rec_no > self.rec_count {
            if self.shared {
                self.rec_count = self.calc_rec_count();
            }
            if self.rec_no > self.rec_count {
                self.eof = true;
                self.valid = true;
                return Ok(());
            }
        }
        let offset =
            u64::from(self.header_len) + u64::from(self.rec_no - 1) * u64::from(self.record_len);
        match self.fetch_record(offset) {
            Ok(n) if n == self.record.len() => {}
            result => {
                let os_code = result.as_ref().err().map_or(0, os_error);
                return Err(self.error(gen::READ, edbf::READ, Some(&self.file_name), os_code, 0));
            }
        }
        self.valid = true;
        self.positioned = true;
        self.rec_encrypted = matches!(self.record[0], b'D' | b'E');
        if self.rec_encrypted {
            self.record[0] = if self.record[0] == b'D' { b'*' } else { b' ' };
            if let Some(key) = &self.crypt_key {
                sixcrypt::decrypt(&mut self.record[1..], key);
            }
        }
        self.deleted = self.record[0] == b'*';
        Ok(())
    }

    /// Only the owner of an exclusive table may read ahead: nobody else can
    /// change it. A shared record is always read from the file.
    fn reads_ahead(&self) -> bool {
        !self.shared && !self.readonly && !self.handle_given.get()
    }

    /// Reads the current record, at `offset` of the file; a walk through
    /// the table reads many records at once.
    fn fetch_record(&mut self, offset: u64) -> io::Result<usize> {
        let len = self.record.len();
        if !self.reads_ahead() || len == 0 {
            return read_at(&self.file, &mut self.record, offset);
        }
        let rec = self.rec_no;
        let last = std::mem::replace(&mut self.ahead.last, rec);
        if !self.ahead.has(rec) {
            let room = (AHEAD_SIZE / len) as u32;
            let forward = rec == last.wrapping_add(1);
            if room < 2 || !(forward || rec.wrapping_add(1) == last) {
                return read_at(&self.file, &mut self.record, offset);
            }
            let first = if forward { rec } else { rec.saturating_sub(room - 1).max(1) };
            let count = room.min(self.rec_count - first + 1);
            let start = offset - u64::from(rec - first) * len as u64;
            self.ahead.count = 0;
            self.ahead.bytes.resize(count as usize * len, 0);
            let read = read_at(&self.file, &mut self.ahead.bytes, start)?;
            self.ahead.first = first;
            self.ahead.count = (read / len) as u32;
            if !self.ahead.has(rec) {
                return Ok(0);
            }
        }
        let at = (rec - self.ahead.first) as usize * len;
        self.record.copy_from_slice(&self.ahead.bytes[at..at + len]);
        Ok(len)
    }

    fn ensure_record(&mut self) -> Result<()> {
        if self.valid {
            Ok(())
        } else {
            self.read_record()
        }
    }

    /// `hb_dbfWriteRecord()`.
    fn write_record(&mut self) -> Result<()> {
        let offset =
            u64::from(self.header_len) + u64::from(self.rec_no - 1) * u64::from(self.record_len);
        if self.crypt_key.is_some() && !self.has_memo {
            self.rec_encrypted = true;
        }
        let result = match &self.crypt_key {
            Some(key) if self.rec_encrypted => {
                let mut record = self.record.clone();
                record[0] = if self.deleted { b'D' } else { b'E' };
                sixcrypt::encrypt(&mut record[1..], key);
                self.ahead.put(self.rec_no, &record);
                write_at(&self.file, &record, offset)
            }
            _ => {
                self.ahead.put(self.rec_no, &self.record);
                write_at(&self.file, &self.record, offset)
            }
        };
        result.map_err(|e| {
            self.ahead.count = 0;
            self.error(
                gen::WRITE,
                edbf::WRITE,
                Some(&self.file_name),
                os_error(&e),
                0,
            )
        })?;
        self.changed = false;
        Ok(())
    }

    /// `hb_dbfUpdateStampFields()`.
    fn update_stamps(&mut self) {
        let (year, month, day, millis) = rharbour_runtime::clock::local_now();
        let julian = date::encode(year, month, day) as u32;
        for field in &self.fields {
            if matches!(field.kind, FieldType::Timestamp | FieldType::ModTime) {
                let at = field.offset;
                self.record[at..at + 4].copy_from_slice(&julian.to_le_bytes());
                self.record[at + 4..at + 8].copy_from_slice(&(millis as u32).to_le_bytes());
            }
        }
    }

    /// `hb_dbfGoCold()`: writes a changed record, then updates the orders
    /// (`hb_ntxGoCold()`).
    pub fn go_cold(&mut self) -> Result<()> {
        if self.is_text() {
            return self.text_go_cold();
        }
        let (changed, appended) = (self.changed, self.appended);
        if self.changed {
            if self.mod_stamp {
                self.update_stamps();
            }
            self.write_record()?;
            if self.appended {
                self.update_header = true;
                self.appended = false;
            }
            if self.shared && self.update_header {
                self.write_header()?;
            }
        }
        self.update_orders(changed, appended)
    }

    /// `DBI_ROLLBACK` of `hb_dbfInfo()`: forgets the changes of the current
    /// record. An appended record stays, blank.
    pub fn rollback(&mut self) {
        if !self.changed {
            return;
        }
        if self.appended {
            self.blank_record();
            self.deleted = false;
        } else {
            self.changed = false;
            self.valid = false;
        }
    }

    /// `hb_dbfGoHot()`.
    fn go_hot(&mut self) -> Result<()> {
        if self.readonly {
            return Err(self.error(gen::READONLY, edbf::READONLY, None, 0, 0));
        }
        if self.shared && !self.flocked && !self.is_locked(self.rec_no) {
            self.hot_keys = None;
            return Err(self.error(gen::UNLOCKED, edbf::UNLOCKED, None, 0, 0));
        }
        self.changed = true;
        self.take_hot_keys();
        Ok(())
    }

    /// `hb_dbfSetBlankRecord()`.
    fn blank_record(&mut self) {
        self.record.fill(0);
        self.record[0] = b' ';
        for field in &self.fields {
            let blank = match field.kind {
                FieldType::String | FieldType::Logical | FieldType::Long | FieldType::Float => true,
                FieldType::Date => field.len == 8,
                kind if kind.is_memo() => field.len == 10,
                _ => false,
            };
            if blank {
                self.record[field.offset..field.offset + usize::from(field.len)].fill(b' ');
            }
        }
    }

    /// `hb_dbfGoTo()`.
    pub fn goto(&mut self, rec_no: u32) -> Result<()> {
        if self.is_text() {
            return self.text_goto(rec_no);
        }
        self.go_cold()?;
        if rec_no > self.rec_count && self.shared {
            self.rec_count = self.calc_rec_count();
        }
        if rec_no >= 1 && rec_no <= self.rec_count {
            self.rec_no = rec_no;
            self.bof = false;
            self.eof = false;
            self.valid = false;
            self.positioned = true;
        } else {
            self.rec_no = self.rec_count + 1;
            self.bof = true;
            self.eof = true;
            self.valid = true;
            self.positioned = false;
            self.deleted = false;
            self.blank_record();
        }
        self.found = false;
        self.moved = true;
        Ok(())
    }

    /// `hb_dbfSkipRaw()`, in the controlling order `hb_ntxSkipRaw()`.
    pub fn skip_raw(&mut self, count: i64) -> Result<()> {
        if self.is_text() {
            return self.text_skip(count);
        }
        if count != 0 && self.cur_tag.is_some() {
            self.go_cold()?;
            return self.order_skip_raw(count);
        }
        if count == 0 {
            let (bof, eof) = (self.bof, self.eof);
            self.goto(self.rec_no)?;
            self.bof = bof;
            self.eof = eof;
        } else if count < 0 && count.unsigned_abs() >= u64::from(self.rec_no) {
            self.goto(1)?;
            self.bof = true;
        } else {
            let target = (i64::from(self.rec_no) + count).clamp(0, i64::from(u32::MAX)) as u32;
            self.goto(target)?;
        }
        Ok(())
    }

    /// Position before a GO TOP (`hb_dbfGoTop()` without the filter).
    pub fn go_top_raw(&mut self) -> Result<()> {
        if self.is_text() {
            return self.text_go_top();
        }
        if self.cur_tag.is_some() {
            self.go_cold()?;
            return self.order_go_top();
        }
        self.top = true;
        self.bottom = false;
        self.goto(1)
    }

    /// Position before a GO BOTTOM (`hb_dbfGoBottom()` without the
    /// filter).
    pub fn go_bottom_raw(&mut self) -> Result<()> {
        self.check_table()?;
        self.go_cold()?;
        if self.cur_tag.is_some() {
            return self.order_go_bottom();
        }
        if self.shared {
            self.rec_count = self.calc_rec_count();
        }
        self.top = false;
        self.bottom = true;
        self.goto(self.rec_count)
    }

    pub fn rec_no(&self) -> u32 {
        self.rec_no
    }

    /// `hb_dbfRecCount()`.
    pub fn rec_count(&mut self) -> u32 {
        if self.shared && !self.is_text() {
            self.rec_count = self.calc_rec_count();
        }
        self.rec_count
    }

    pub fn header_len(&self) -> u16 {
        self.header_len
    }

    pub fn record_len(&self) -> u16 {
        self.record_len
    }

    /// Date of the last update from the header.
    pub fn last_update(&self) -> i32 {
        let year = i64::from(self.header[1]) + 1900;
        date::encode(year, i64::from(self.header[2]), i64::from(self.header[3]))
    }

    pub fn fields(&self) -> &[Field] {
        &self.fields
    }

    /// [`Area::field_index`] of the name of a symbol of the program; the
    /// answer is remembered by the number of the symbol.
    pub fn field_of_symbol(&mut self, symbol: u32, name: &str) -> usize {
        let at = symbol as usize;
        if let Some(Some(index)) = self.symbol_fields.get(at) {
            return usize::from(*index);
        }
        let index = self.field_index(name.as_bytes());
        if at >= self.symbol_fields.len() {
            self.symbol_fields.resize(at + 1, None);
        }
        self.symbol_fields[at] = u16::try_from(index).ok();
        index
    }

    /// The remembered answer of [`Area::field_of_symbol`].
    pub fn known_field(&self, symbol: u32) -> Option<usize> {
        self.symbol_fields.get(symbol as usize).copied().flatten().map(usize::from)
    }

    /// 1-based position of a field by name, 0 when there is none
    /// (`hb_rddFieldIndex()`): leading and trailing spaces are ignored.
    pub fn field_index(&self, name: &[u8]) -> usize {
        let start = name.iter().position(|c| *c != b' ').unwrap_or(name.len());
        let trimmed = name[start..].trim_ascii_end();
        if trimmed.is_empty() {
            return 0;
        }
        self.fields
            .iter()
            .position(|f| f.name.as_bytes().eq_ignore_ascii_case(trimmed))
            .map_or(0, |i| i + 1)
    }

    /// `hb_dbfDeleted()`.
    pub fn deleted(&mut self) -> Result<bool> {
        self.ensure_record()?;
        Ok(self.deleted)
    }

    /// `hb_dbfDeleteRec()` and `hb_dbfRecall()`.
    pub fn set_deleted(&mut self, deleted: bool) -> Result<()> {
        // A text file has no deleted records.
        if self.is_text() {
            return Ok(());
        }
        self.ensure_record()?;
        if !self.positioned {
            return Ok(());
        }
        if !self.changed {
            self.go_hot()?;
        }
        self.cold_keys = None;
        self.record[0] = if deleted { b'*' } else { b' ' };
        self.deleted = deleted;
        Ok(())
    }

    /// `hb_dbfGetValue()`; `index` is 0-based.
    pub fn get_value(&mut self, index: usize, ctx: &mut FieldCtx) -> Result<Value> {
        self.ensure_record()?;
        if let Some(value) = self.text_get(index) {
            return Ok(value);
        }
        if self.fields[index].kind.is_memo() && self.memo.is_some() {
            return self.get_memo(index, ctx);
        }
        let runtime = ctx.runtime;
        let field = &self.fields[index];
        let data = &self.record[field.offset..field.offset + usize::from(field.len)];
        let len = i32::from(field.len);
        let dec = i32::from(field.dec);
        let value = match field.kind {
            FieldType::String => {
                if !std::ptr::eq(self.codepage, runtime) {
                    Value::string(codepage::translate(data, self.codepage, runtime))
                } else {
                    Value::string(data)
                }
            }
            FieldType::Logical => Value::Logical(matches!(data[0], b'T' | b't' | b'Y' | b'y')),
            FieldType::Date => match field.len {
                3 => Value::Date(le24(data) as i32),
                4 => Value::Date(le32(data) as i32),
                _ => Value::Date(date::from_dtos(data)),
            },
            FieldType::Time => Value::Timestamp {
                julian: 0,
                millis: le32(data) as i32,
            },
            FieldType::DateTime | FieldType::Timestamp | FieldType::ModTime => Value::Timestamp {
                julian: le32(data) as i32,
                millis: le32(&data[4..]) as i32,
            },
            FieldType::Integer | FieldType::Currency => {
                let (raw, width) = match field.len {
                    1 => (i64::from(data[0] as i8), 4),
                    2 => (i64::from(le16(data) as i16), 6),
                    3 => (sign24(le24(data)), 10),
                    4 => (i64::from(le32(data) as i32), 10),
                    8 => (
                        i64::from_le_bytes(data[..8].try_into().expect("8 bytes")),
                        20,
                    ),
                    _ => return Err(self.field_error(edbf::DATATYPE, index, 0)),
                };
                if dec > 0 {
                    Value::double_len(dec_conv(raw as f64, dec), width, dec, 0)
                } else {
                    Value::int_len(raw, width)
                }
            }
            FieldType::Double => {
                let number = f64::from_le_bytes(data[..8].try_into().expect("8 bytes"));
                let width = 20 - if dec > 0 { dec + 1 } else { 0 };
                Value::double_len(number, width, dec, 0)
            }
            FieldType::Long | FieldType::Float => {
                let parsed = parse_number(data);
                let number = parsed.int.map_or(parsed.double, |i| i as f64);
                if dec > 0 {
                    Value::double_len(number, len - dec - 1, dec, 0)
                } else if let Some(int) = parsed.int {
                    Value::int_len(int, len)
                } else {
                    Value::double_len(number, len, 0, 0)
                }
            }
            _ => return Err(self.field_error(edbf::DATATYPE, index, 0)),
        };
        Ok(value)
    }

    /// `hb_fptGetVarField()` of a memo field. A broken block number in
    /// the record fails with `CAN_DEFAULT`; the default is an empty memo.
    fn get_memo(&mut self, index: usize, ctx: &mut FieldCtx) -> Result<Value> {
        // A shared table reads an unlocked memo under a shared lock of the
        // memo file, with the record read again.
        let lock = self.shared
            && self.positioned
            && !self.flocked
            && !self.changed
            && !self.is_locked(self.rec_no)
            && self.memo_block_of(index)? != 0;
        let (start, len) = MEMO_LOCK;
        if lock {
            flock::lock(self.memo_file(), start, len, LockMode::SHARED_WAIT);
            self.valid = false;
            if let Err(error) = self.read_record() {
                flock::unlock(self.memo_file(), start, len);
                return Err(error);
            }
        }
        let result = self.read_memo(index, ctx);
        if lock {
            flock::unlock(self.memo_file(), start, len);
        }
        result
    }

    fn memo_file(&mut self) -> &File {
        self.memo.as_mut().expect("memo file").file()
    }

    fn read_memo(&mut self, index: usize, ctx: &mut FieldCtx) -> Result<Value> {
        let block = self.memo_block_of(index)?;
        let binary = self.fields[index].binary;
        let vfp = self.table_type == TableType::Vfp;
        let page = self.codepage;
        let memo = self.memo.as_mut().expect("memo file");
        match memo.get(block, binary, vfp, page, ctx) {
            Ok(value) => Ok(value),
            Err(error) => Err(self.memo_error(error, 0)),
        }
    }

    /// `hb_fptPutMemo()`: errors can be defaulted and then count as a
    /// success, as in `hb_fptPutValue()`.
    fn put_memo(&mut self, index: usize, value: &Value, ctx: &mut FieldCtx) -> Result<()> {
        let binary = self.fields[index].binary;
        let page = self.codepage;
        let memo = self.memo.as_ref().expect("memo file");
        let (kind, data) = match memo.encode(value, binary, page, ctx) {
            Ok(encoded) => encoded,
            Err(error) => return Err(self.memo_error(error, flags::CAN_DEFAULT)),
        };
        self.store_memo(index, kind, &data, flags::CAN_DEFAULT)
    }

    /// Writes a block to the memo file and its number to the field; errors
    /// carry `error_flags`.
    fn store_memo(&mut self, index: usize, kind: u32, data: &[u8], error_flags: u8) -> Result<()> {
        let old = self.memo_block_of(index)?;
        let shared = self.shared;
        let (start, len) = MEMO_LOCK;
        let memo = self.memo.as_mut().expect("memo file");
        if shared {
            flock::lock(memo.file(), start, len, LockMode::EXCLUSIVE_WAIT);
        }
        let result = memo.write_memo(old, 0, data, kind);
        if shared {
            let file = memo.file();
            let _ = file.flush();
            flock::unlock(file, start, len);
        }
        match result {
            Ok(block) => {
                self.set_memo_block(index, block);
                Ok(())
            }
            Err(error) => Err(self.memo_error(error, error_flags)),
        }
    }

    /// `hb_dbfPutValue()`; `index` is 0-based. A failure with
    /// `CAN_DEFAULT` leaves the record as it is.
    pub fn put_value(&mut self, index: usize, value: &Value, ctx: &mut FieldCtx) -> Result<()> {
        self.ensure_record()?;
        if !self.positioned {
            return Ok(());
        }
        if !self.changed {
            self.go_hot()?;
        }
        self.cold_keys = None;
        if let Some(result) = self.text_put(index, value) {
            return result;
        }
        if self.fields[index].kind.is_memo() && self.memo.is_some() {
            return self.put_memo(index, value, ctx);
        }
        let runtime = ctx.runtime;
        let field = self.fields[index].clone();
        let at = field.offset;
        let len = usize::from(field.len);
        let slot = &mut self.record[at..at + len];
        let sub_code = match (field.kind, value) {
            (kind, _) if kind.is_memo() => edbf::DATATYPE,
            (FieldType::String, Value::String(text, _)) => {
                let size = text.len().min(len);
                let bytes = if std::ptr::eq(self.codepage, runtime) {
                    text[..size].to_vec()
                } else {
                    codepage::translate(&text[..size], runtime, self.codepage)
                };
                slot[..size].copy_from_slice(&bytes[..size]);
                slot[size..].fill(b' ');
                0
            }
            (_, Value::String(..)) => edbf::DATATYPE,
            (FieldType::Date, Value::Date(julian) | Value::Timestamp { julian, .. }) => {
                match len {
                    3 => slot.copy_from_slice(&(*julian as u32).to_le_bytes()[..3]),
                    4 => slot.copy_from_slice(&(*julian as u32).to_le_bytes()),
                    _ => slot.copy_from_slice(&date::to_dtos(*julian)),
                }
                0
            }
            (
                FieldType::Time | FieldType::DateTime | FieldType::Timestamp | FieldType::ModTime,
                Value::Date(_) | Value::Timestamp { .. },
            ) => {
                let (julian, millis) = match value {
                    Value::Timestamp { julian, millis } => (*julian, *millis),
                    Value::Date(julian) => (*julian, 0),
                    _ => unreachable!(),
                };
                if field.kind == FieldType::Time {
                    slot.copy_from_slice(&(millis as u32).to_le_bytes());
                } else {
                    slot[..4].copy_from_slice(&(julian as u32).to_le_bytes());
                    slot[4..].copy_from_slice(&(millis as u32).to_le_bytes());
                }
                0
            }
            (_, Value::Date(_) | Value::Timestamp { .. }) => edbf::DATATYPE,
            (FieldType::Long | FieldType::Float, Value::Int { .. } | Value::Double { .. }) => {
                let num = value.num().expect("number").0;
                let text = str_buf(num, len as i32, i32::from(field.dec));
                if text.len() == len && !text.contains(&b'*') {
                    slot.copy_from_slice(&text);
                    0
                } else {
                    slot.fill(b'*');
                    edbf::DATAWIDTH
                }
            }
            (
                FieldType::Integer | FieldType::Currency,
                Value::Int { .. } | Value::Double { .. },
            ) => {
                let (int, size) = match value {
                    _ if field.dec > 0 => {
                        let scaled =
                            dec_conv(value.as_f64().expect("number"), -i32::from(field.dec));
                        (
                            scaled as i64,
                            if fits_i64(scaled) {
                                int_size(scaled as i64)
                            } else {
                                99
                            },
                        )
                    }
                    Value::Double { value: number, .. } => (
                        *number as i64,
                        if fits_i64(*number) {
                            int_size(*number as i64)
                        } else {
                            99
                        },
                    ),
                    Value::Int { value: int, .. } => (*int, int_size(*int)),
                    _ => unreachable!(),
                };
                if size > field.len {
                    edbf::DATAWIDTH
                } else {
                    match len {
                        1..=4 => slot.copy_from_slice(&(int as u32).to_le_bytes()[..len]),
                        8 => slot.copy_from_slice(&int.to_le_bytes()),
                        _ => {
                            return Err(self.field_error(edbf::DATATYPE, index, flags::CAN_DEFAULT))
                        }
                    }
                    0
                }
            }
            (FieldType::Double, Value::Int { .. } | Value::Double { .. }) => {
                slot.copy_from_slice(&value.as_f64().expect("number").to_le_bytes());
                0
            }
            (FieldType::Logical, Value::Logical(flag)) => {
                slot[0] = if *flag { b'T' } else { b'F' };
                0
            }
            _ => edbf::DATATYPE,
        };
        if sub_code != 0 {
            return Err(self.field_error(sub_code, index, flags::CAN_DEFAULT));
        }
        Ok(())
    }

    /// `hb_dbfAppend()`.
    pub fn append(&mut self, unlock_all: bool) -> Result<()> {
        if self.is_text() {
            return self.text_append();
        }
        self.go_cold()?;
        if self.readonly {
            return Err(self.error(gen::READONLY, edbf::READONLY, None, 0, 0));
        }
        if self.shared {
            let mut locked = false;
            if self.raw_lock(RawLock::Header) {
                self.rec_count = self.calc_rec_count();
                let new_record = self.rec_count + 1;
                if self.flocked || self.is_locked(new_record) {
                    locked = true;
                } else {
                    match self.lock_record(new_record, unlock_all) {
                        Ok(result) => locked = result,
                        Err(error) => {
                            let _ = self.unlock_record(new_record);
                            self.raw_lock(RawLock::HeaderUnlock);
                            return Err(error);
                        }
                    }
                }
            }
            if !locked {
                self.raw_lock(RawLock::HeaderUnlock);
                return Err(self.error(
                    gen::APPENDLOCK,
                    edbf::APPENDLOCK,
                    None,
                    0,
                    flags::CAN_DEFAULT,
                ));
            }
        }
        self.blank_record();
        self.valid = true;
        self.update_header = true;
        self.changed = true;
        self.appended = true;
        self.positioned = true;
        self.rec_count += 1;
        self.rec_no = self.rec_count;
        self.deleted = false;
        self.bof = false;
        self.eof = false;
        self.found = false;
        if self.shared {
            let result = self.go_cold();
            self.raw_lock(RawLock::HeaderUnlock);
            return result;
        }
        Ok(())
    }

    /// `hb_dbfFlush()`.
    pub fn flush(&mut self) -> Result<()> {
        self.go_cold()?;
        if self.update_header {
            self.write_header()?;
        }
        Ok(())
    }

    /// `hb_dbfClose()`: writes pending changes and releases the locks.
    pub fn close(self) -> Result<()> {
        let files = self.delete_on_close.then(|| self.path.clone());
        let result = self.finish();
        if let Some(path) = files {
            for ext in ["dbt", "fpt", "smt", "cdx", "idx"] {
                let _ = std::fs::remove_file(path.with_extension(ext));
            }
            let _ = std::fs::remove_file(path);
        }
        result
    }

    fn finish(mut self) -> Result<()> {
        if self.is_text() {
            return self.text_close();
        }
        self.drop_pack_memo();
        let cold = self.go_cold();
        let orders = self.clear_orders();
        let _ = self.unlock(0);
        if self.update_header {
            self.write_header()?;
        }
        cold.and(orders)
    }

    fn check_exclusive(&self) -> Result<()> {
        self.check_table()?;
        if self.readonly {
            return Err(self.error(gen::READONLY, edbf::READONLY, None, 0, 0));
        }
        if self.shared {
            return Err(self.error(gen::SHARED, edbf::SHARED, None, 0, 0));
        }
        Ok(())
    }

    /// Start of `hb_dbfPack()`: the record count to go through. With a
    /// memo file the kept memos go to a temporary memo file
    /// (`hb_fptPack()`).
    pub fn pack_start(&mut self) -> Result<u32> {
        self.check_exclusive()?;
        self.go_cold()?;
        self.start_pack_memo(0);
        Ok(self.rec_count)
    }

    /// Creates the temporary memo file of a PACK; `block_size` 0 keeps the
    /// block size of the memo file.
    fn start_pack_memo(&mut self, block_size: u32) {
        self.drop_pack_memo();
        if let Some(memo) = &self.memo {
            let (kind, version) = (memo.kind, memo.version);
            let block_size = if block_size == 0 || kind == memo_type::DBT {
                memo.block_size
            } else {
                block_size
            };
            self.pack_block = block_size;
            let path = pack_temp_path();
            let mut options = OpenOptions::new();
            options.read(true).write(true).create(true).truncate(true);
            // Without a temporary file xHarbour packs only the table.
            if let Ok(mut file) = options.open(&path) {
                if memo::init_file(&mut file, kind, version, block_size).is_ok() {
                    self.pack_memo = Some((file, path));
                } else {
                    drop(file);
                    let _ = sfs::remove_file(&path);
                }
            }
        }
    }

    /// Removes the temporary memo file of an unfinished PACK.
    fn drop_pack_memo(&mut self) {
        if let Some((file, path)) = self.pack_memo.take() {
            drop(file);
            let _ = sfs::remove_file(path);
        }
    }

    /// `hb_fptDoPackRec()`: copies the memos of the current record to the
    /// temporary memo file.
    fn pack_memo_record(&mut self) -> Result<()> {
        let Some((target, _)) = self.pack_memo.as_mut() else {
            return Ok(());
        };
        let mut target = target
            .try_clone()
            .map_err(|e| self.error(gen::WRITE, edbf::WRITE, None, os_error(&e), 0))?;
        for index in 0..self.fields.len() {
            if !self.fields[index].kind.is_memo() {
                continue;
            }
            let block = self.memo_block_of(index)?;
            if block == 0 {
                continue;
            }
            self.changed = true;
            let block_size = self.pack_block;
            let memo = self.memo.as_mut().expect("memo file");
            match memo.pack_copy(block, &mut target, block_size) {
                Ok(new_block) => self.set_memo_block(index, new_block),
                Err(error) => return Err(self.memo_error(error, 0)),
            }
        }
        Ok(())
    }

    /// Reads record `rec_in` for PACK and positions on it.
    pub fn pack_read(&mut self, rec_in: u32) -> Result<()> {
        self.goto(rec_in)?;
        self.read_record()
    }

    /// Keeps the current record as record `rec_out + 1` unless it is
    /// deleted; returns the new output count.
    pub fn pack_write(&mut self, rec_out: u32) -> Result<u32> {
        if self.deleted {
            return Ok(rec_out);
        }
        let rec_out = rec_out + 1;
        if self.pack_memo.is_some() {
            if let Err(error) = self.pack_memo_record() {
                self.drop_pack_memo();
                return Err(error);
            }
        }
        if self.rec_no != rec_out || self.changed {
            self.rec_no = rec_out;
            self.changed = true;
            self.write_record()?;
        }
        Ok(rec_out)
    }

    /// End of `hb_dbfPack()`; the packed memo file replaces the old one.
    pub fn pack_finish(&mut self, rec_out: u32) -> Result<()> {
        if self.rec_count != rec_out {
            self.rec_count = rec_out;
            self.update_header = true;
            if let Err(error) = self.write_header() {
                self.drop_pack_memo();
                return Err(error);
            }
        }
        let goto = self.goto(1);
        if let Some((mut temp, path)) = self.pack_memo.take() {
            let result = self.finish_memo_pack(&mut temp, &path);
            drop(temp);
            let _ = sfs::remove_file(&path);
            result?;
        }
        goto
    }

    fn finish_memo_pack(&mut self, temp: &mut File, path: &Path) -> Result<()> {
        let memo = self.memo.as_mut().expect("memo file");
        let size = temp.metadata().map_or(0, |m| m.len());
        memo.block_size = self.pack_block;
        let block_size = u64::from(memo.block_size.max(1));
        let next = size.div_ceil(block_size) as u32;
        let bytes = if memo.kind == memo_type::DBT {
            next.to_le_bytes()
        } else {
            next.to_be_bytes()
        };
        let _ = write_at(temp, &bytes, 0);
        let result = memo::copy_file(temp, 0, memo.file(), 0, size);
        let _ = memo.file().set_len(size);
        match result {
            Ok(()) => Ok(()),
            Err(error) => {
                let mut rt = self.memo_error(MemoError { ..error }, 0);
                if rt.sub_code == edbf::READ {
                    rt.file_name = path.to_string_lossy().into_owned().into_boxed_str();
                }
                Err(rt)
            }
        }
    }

    /// `hb_dbfZap()`.
    pub fn zap(&mut self) -> Result<()> {
        self.check_exclusive()?;
        self.go_cold()?;
        self.update_header = true;
        self.rec_count = 0;
        self.write_header()?;
        self.goto(0)?;
        if let Some(memo) = self.memo.as_mut() {
            let (kind, version, block_size) = (memo.kind, memo.version, memo.block_size);
            let name = memo.name.clone();
            memo::init_file(memo.file(), kind, version, block_size)
                .map_err(|e| self.error(gen::WRITE, edbf::WRITE, Some(&name), os_error(&e), 0))?;
        }
        Ok(())
    }

    fn is_locked(&self, rec_no: u32) -> bool {
        self.locks.contains(&rec_no)
    }

    /// `hb_dbfRawLock()`: the locks in the file of a shared table.
    fn raw_lock(&mut self, action: RawLock) -> bool {
        if !self.shared {
            return true;
        }
        let Some(data) = lock_data(self.lock_scheme, self.has_tags) else {
            return false;
        };
        let record_at = |rec_no: u32| -> u64 {
            let rec_no = u64::from(rec_no);
            match data.dir {
                -1 => data.pos.wrapping_sub(rec_no),
                2 => {
                    data.pos
                        + (rec_no.max(1) - 1) * u64::from(self.record_len)
                        + u64::from(self.header_len)
                }
                _ => data.pos + rec_no,
            }
        };
        let file_at = if data.dir < 0 {
            data.pos - data.file_size
        } else {
            data.pos + 1
        };
        match action {
            RawLock::File => {
                if !self.flocked {
                    self.flocked =
                        flock::lock(&self.file, file_at, data.file_size, LockMode::EXCLUSIVE);
                    return self.flocked;
                }
                true
            }
            RawLock::FileUnlock => {
                if self.flocked {
                    self.flocked = false;
                    return flock::unlock(&self.file, file_at, data.file_size);
                }
                true
            }
            RawLock::Record(rec_no) => {
                self.flocked
                    || flock::lock(
                        &self.file,
                        record_at(rec_no),
                        data.rec_size,
                        LockMode::EXCLUSIVE,
                    )
            }
            RawLock::RecordUnlock(rec_no) => {
                self.flocked || flock::unlock(&self.file, record_at(rec_no), data.rec_size)
            }
            RawLock::Header => {
                if !self.header_locked {
                    self.header_locked =
                        flock::lock(&self.file, data.pos, 1, LockMode::EXCLUSIVE_WAIT);
                    return self.header_locked;
                }
                true
            }
            RawLock::HeaderUnlock => {
                if self.header_locked {
                    self.header_locked = false;
                    return flock::unlock(&self.file, data.pos, 1);
                }
                true
            }
        }
    }

    /// After a new lock the record is read again (`hb_dbfLockRecord()`
    /// and `hb_dbfLockFile()`).
    fn refresh_after_lock(&mut self) -> Result<()> {
        if !self.positioned {
            self.goto(self.rec_no)?;
        } else if !self.changed {
            self.go_cold()?;
            self.valid = false;
        }
        Ok(())
    }

    /// `hb_dbfLockRecord()`.
    pub fn lock_record(&mut self, rec_no: u32, exclusive: bool) -> Result<bool> {
        if self.flocked {
            return Ok(true);
        }
        let rec_no = if rec_no == 0 { self.rec_no } else { rec_no };
        if exclusive {
            self.unlock_records()?;
        } else if self.is_locked(rec_no) {
            return Ok(true);
        }
        if !self.raw_lock(RawLock::Record(rec_no)) {
            return Ok(false);
        }
        self.locks.push(rec_no);
        if rec_no == self.rec_no {
            self.refresh_after_lock()?;
        }
        Ok(true)
    }

    /// `hb_dbfLockFile()`.
    pub fn lock_file(&mut self) -> Result<bool> {
        if !self.flocked {
            self.unlock_records()?;
            self.raw_lock(RawLock::File);
            let locked = self.flocked;
            self.refresh_after_lock()?;
            return Ok(locked);
        }
        Ok(true)
    }

    /// `hb_dbfUnlockAllRecords()`.
    fn unlock_records(&mut self) -> Result<()> {
        let result = if self.locks.is_empty() {
            Ok(())
        } else {
            self.go_cold()
        };
        for rec_no in std::mem::take(&mut self.locks) {
            self.raw_lock(RawLock::RecordUnlock(rec_no));
        }
        result
    }

    /// `hb_dbfUnlockRecord()`.
    fn unlock_record(&mut self, rec_no: u32) -> Result<()> {
        let Some(pos) = self.locks.iter().position(|r| *r == rec_no) else {
            return Ok(());
        };
        let result = self.go_cold();
        self.raw_lock(RawLock::RecordUnlock(rec_no));
        self.locks.remove(pos);
        result
    }

    /// `hb_dbfLock()` of the `DBLM_*` methods for a shared table; an
    /// exclusive table is always locked.
    pub fn lock(&mut self, method: LockMethod) -> Result<bool> {
        self.check_table()?;
        if !self.shared {
            return Ok(true);
        }
        match method {
            LockMethod::Exclusive => self.lock_record(0, true),
            LockMethod::Multiple(rec_no) => self.lock_record(rec_no, false),
            LockMethod::File => self.lock_file(),
        }
    }

    /// `hb_dbfUnLock()`: `0` releases every lock.
    pub fn unlock(&mut self, rec_no: u32) -> Result<()> {
        self.check_table()?;
        if !self.shared {
            return Ok(());
        }
        let mut result = Ok(());
        if !self.locks.is_empty() {
            result = if rec_no == 0 {
                self.unlock_records()
            } else {
                self.unlock_record(rec_no)
            };
        }
        if self.flocked {
            result = self.go_cold();
            self.raw_lock(RawLock::FileUnlock);
        }
        result
    }

    /// Locked records in the order of locking (`DbRLockList()`).
    pub fn lock_list(&self) -> &[u32] {
        &self.locks
    }

    /// `DBI_ISFLOCK`.
    pub fn file_locked(&self) -> bool {
        self.flocked
    }

    /// `DBI_LOCKSCHEME`: the locking scheme of the area.
    pub fn lock_scheme(&self) -> u8 {
        self.lock_scheme
    }

    /// Sets the locking scheme of the area (`DBI_LOCKSCHEME` with a valid
    /// scheme).
    pub fn set_lock_scheme(&mut self, scheme: u8) {
        self.lock_scheme = scheme;
    }

    /// `DBI_LOCKOFFSET`: where the locks of the scheme start.
    pub fn lock_offset(&self) -> u64 {
        lock_data(self.lock_scheme, self.has_tags).map_or(0, |d| d.pos)
    }
}

/// The scope of LOCATE and CONTINUE (`DBSCOPEINFO`).
#[derive(Clone, Debug, Default)]
pub struct Scope {
    pub for_block: Option<Value>,
    pub while_block: Option<Value>,
    pub next: Option<i64>,
    pub record: Option<Value>,
    pub rest: bool,
}

/// `DBLM_*` lock methods.
#[derive(Clone, Copy, Debug)]
pub enum LockMethod {
    Exclusive,
    Multiple(u32),
    File,
}

/// A name for the temporary memo file of PACK in the temporary directory.
fn pack_temp_path() -> PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("rhb{}_{}.tmp", std::process::id(), n))
}

/// An error of a driver outside an open area.
pub fn driver_error(
    driver: &'static str,
    gen_code: u16,
    sub_code: u16,
    file: Option<&[u8]>,
    os_code: u16,
    flags: u8,
) -> RtError {
    RtError {
        gen_code,
        subsystem: driver,
        sub_code,
        description: description(gen_code).into(),
        operation: "".into(),
        args: Vec::new(),
        flags,
        severity: severity::ERROR,
        os_code: os_code.into(),
        file_name: file
            .map_or_else(String::new, |f| String::from_utf8_lossy(f).into_owned())
            .into_boxed_str(),
        result: None,
        native: None,
    }
}

/// `hb_waCreateFields()` and `hb_waAddField()`: the fields of a
/// `DbCreate()` structure.
fn parse_specs(specs: &[FieldSpec], operation: &str) -> Result<Vec<Field>> {
    let bad = || crate::dbcmd_error(gen::ARG, crate::dbcmd::DBCMDBADPARAMETER, operation);
    let mut fields = Vec::with_capacity(specs.len());
    for spec in specs {
        let len = spec.len.clamp(0, i64::from(u16::MAX)) as u16;
        let dec_given = spec.dec.clamp(0, i64::from(u16::MAX)) as u16;
        let mut dec = 0;
        let letter = spec.kind.first().map_or(0, u8::to_ascii_uppercase);
        let (kind, len) = match letter {
            b'C' => (FieldType::String, len),
            b'L' => (FieldType::Logical, 1),
            b'D' => (FieldType::Date, if len == 3 || len == 4 { len } else { 8 }),
            b'I' => {
                dec = dec_given;
                (
                    FieldType::Integer,
                    if (1..=4).contains(&len) || len == 8 {
                        len
                    } else {
                        4
                    },
                )
            }
            b'Y' => {
                dec = 4;
                (FieldType::Currency, 8)
            }
            b'2' | b'4' => (FieldType::Integer, u16::from(letter - b'0')),
            b'B' if len == 10 => (FieldType::Binary, 10),
            b'B' | b'8' => {
                dec = dec_given;
                (FieldType::Double, 8)
            }
            b'N' | b'F' => {
                if len > 255 {
                    return Err(bad());
                }
                dec = dec_given;
                (
                    if letter == b'N' {
                        FieldType::Long
                    } else {
                        FieldType::Float
                    },
                    len,
                )
            }
            b'T' if len == 4 => (FieldType::Time, 4),
            b'T' => (FieldType::DateTime, 8),
            b'@' => (FieldType::Timestamp, 8),
            b'=' => (FieldType::ModTime, 8),
            b'M' => (FieldType::Memo, if len == 4 { 4 } else { 10 }),
            b'P' => (FieldType::Picture, if len == 4 { 4 } else { 10 }),
            b'W' => (FieldType::Blob, if len == 4 { 4 } else { 10 }),
            b'G' => (FieldType::Ole, if len == 4 { 4 } else { 10 }),
            _ => return Err(bad()),
        };
        let start = spec
            .name
            .iter()
            .position(|c| !c.is_ascii_whitespace())
            .unwrap_or(spec.name.len());
        let name: String = spec.name[start..]
            .iter()
            .take(63)
            .map(|b| char::from(b.to_ascii_uppercase()))
            .collect::<String>()
            .trim_end()
            .to_owned();
        if name.is_empty() {
            return Err(bad());
        }
        fields.push(Field {
            name,
            kind,
            len,
            dec,
            offset: 0,
            binary: false,
        });
    }
    Ok(fields)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_names() {
        assert_eq!(table_file_name(b"data/test"), b"data/test.dbf");
        assert_eq!(table_file_name(b"test.tab"), b"test.tab");
        assert_eq!(table_file_name(b"my.dir/test"), b"my.dir/test.dbf");
        assert_eq!(default_alias(b"data/customers.dbf"), "CUSTOMERS");
    }

    fn spec(name: &str, kind: &str, len: i64, dec: i64) -> FieldSpec {
        FieldSpec {
            name: name.as_bytes().to_vec(),
            kind: kind.as_bytes().to_vec(),
            len,
            dec,
        }
    }

    #[test]
    fn create_write_and_reopen() {
        let dir = std::env::temp_dir().join(format!("rharbour-rdd-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let name = dir.join("t").to_string_lossy().into_owned();
        let page = codepage::default_page();
        let params = OpenParams {
            name: name.as_bytes(),
            shared: false,
            readonly: false,
            codepage: None,
            runtime: page,
            memo: MemoConfig::default(),
            lock_scheme: lock_scheme::DEFAULT,
            password: None,
        };
        let mut heap = rharbour_runtime::Heap::new();
        let mut ctx = FieldCtx {
            runtime: page,
            decimals: 2,
            heap: &mut heap,
        };
        let specs = [
            spec("name", "C", 4, 0),
            spec("n", "N", 5, 1),
            spec("i", "I", 2, 0),
        ];
        let mut area = Area::create("DBF", 1, String::new(), &params, &specs, "DBCREATE").unwrap();
        assert_eq!(area.header_len(), 32 + 3 * 32 + 2);
        assert_eq!(area.record_len(), 1 + 4 + 5 + 2);
        area.append(true).unwrap();
        area.put_value(0, &Value::string("abcdef"), &mut ctx)
            .unwrap();
        area.put_value(1, &Value::double(-3.25, 2), &mut ctx)
            .unwrap();
        area.put_value(2, &Value::int_put(-7), &mut ctx).unwrap();
        let error = area
            .put_value(2, &Value::int_put(70_000), &mut ctx)
            .unwrap_err();
        assert_eq!(
            (error.gen_code, error.sub_code, &*error.operation),
            (gen::DATAWIDTH, edbf::DATAWIDTH, "I")
        );
        let error = area
            .put_value(1, &Value::Logical(true), &mut ctx)
            .unwrap_err();
        assert_eq!(error.sub_code, edbf::DATATYPE);
        area.close().unwrap();

        let file = std::fs::read(dir.join("t.dbf")).unwrap();
        assert_eq!(file[0], 0x03);
        assert_eq!(&file[4..8], &1u32.to_le_bytes());
        assert_eq!(file[32 + 3 * 32], 0x0D);
        assert_eq!(&file[130..142], b" abcd -3.3\xF9\xFF");
        assert_eq!(file.len(), 130 + 12);

        let mut area = Area::open("DBF", 1, String::new(), &params).unwrap();
        area.go_top_raw().unwrap();
        assert_eq!(area.get_value(0, &mut ctx).unwrap(), Value::string("abcd"));
        assert_eq!(
            area.get_value(1, &mut ctx).unwrap(),
            Value::double_len(-3.3, 3, 1, 0)
        );
        assert_eq!(area.get_value(2, &mut ctx).unwrap(), Value::int_len(-7, 6));
        assert!(!area.deleted().unwrap());
        area.set_deleted(true).unwrap();
        area.pack_start().unwrap();
        area.pack_read(1).unwrap();
        let kept = area.pack_write(0).unwrap();
        area.pack_finish(kept).unwrap();
        assert_eq!(area.rec_count(), 0);
        area.close().unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn memo_values_survive_reopen() {
        let dir = std::env::temp_dir().join(format!("rharbour-memo-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let name = dir.join("m").to_string_lossy().into_owned();
        let page = codepage::default_page();
        let params = OpenParams {
            name: name.as_bytes(),
            shared: false,
            readonly: false,
            codepage: None,
            runtime: page,
            memo: MemoConfig {
                supported: true,
                ..MemoConfig::default()
            },
            lock_scheme: lock_scheme::DEFAULT,
            password: None,
        };
        let mut heap = rharbour_runtime::Heap::new();
        let mut ctx = FieldCtx {
            runtime: page,
            decimals: 2,
            heap: &mut heap,
        };
        let specs = [spec("m", "M", 10, 0)];
        let mut area =
            Area::create("DBFCDX", 1, String::new(), &params, &specs, "DBCREATE").unwrap();
        area.append(true).unwrap();
        let array = ctx
            .heap
            .array(vec![Value::int_put(1), Value::string("two")]);
        area.put_value(0, &array, &mut ctx).unwrap();
        area.append(true).unwrap();
        area.put_value(0, &Value::string("text"), &mut ctx).unwrap();
        area.close().unwrap();
        let file = std::fs::read(dir.join("m.fpt")).unwrap();
        assert_eq!(&file[..8], &[0, 0, 0, 18, 0, 0, 0, 64]);
        assert_eq!(&file[512..521], b"FlexFile3");
        assert_eq!(&file[1024..1032], &[0, 0, 0x03, 0xEA, 0, 0, 0, 11]);
        assert_eq!(&file[1088..1100], b"\0\0\0\x01\0\0\0\x04text");

        let mut area = Area::open("DBFCDX", 1, String::new(), &params).unwrap();
        area.goto(1).unwrap();
        let Value::Array(items) = area.get_value(0, &mut ctx).unwrap() else {
            panic!("array expected");
        };
        assert_eq!(ctx.heap.items(items)[1], Value::string("two"));
        area.goto(2).unwrap();
        assert_eq!(area.get_value(0, &mut ctx).unwrap(), Value::memo("text"));
        area.close().unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn int_sizes() {
        assert_eq!(int_size(127), 1);
        assert_eq!(int_size(-129), 2);
        assert_eq!(int_size(40_000), 3);
        assert_eq!(int_size(9_000_000), 4);
        assert_eq!(int_size(1 << 40), 8);
    }
}
