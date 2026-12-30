//! NTX index files (`source/rdd/dbfntx/dbfntx1.c` and `include/hbrddntx.h`
//! of xHarbour): a B-tree of 1024 byte pages per order (tag). A plain NTX
//! file holds one order with its header in the first block; a compound
//! (CTX) file starts with a table of tags, each with its own header
//! block.
//!
//! A page starts with the key count and a table of item offsets; an item
//! holds the left child page, the record number and the key. The child of
//! item `keys` is the rightmost child. Keys of inner pages are real
//! entries, as in Clipper. Page numbers are file offsets (block numbers in
//! "large" files).
//!
//! Keys come from the caller already converted to bytes; evaluating the
//! key expression is the job of the virtual machine.

use crate::dbf::{read_at, write_at};
use crate::lock_scheme;
use crate::tagtree::{IdxResult, TagTree};
use rharbour_runtime::codepage::Codepage;
use rharbour_runtime::flock::{self, LockMode};
use rharbour_runtime::numfmt::Num;
use rharbour_runtime::Value;
use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap};
use std::fs::File;
use std::io;
use std::rc::Rc;
use std::path::PathBuf;

/// Size of a page and of the header.
pub const BLOCK: usize = 1024;
/// `NTX_MAX_KEY`: the longest key.
pub const MAX_KEY: usize = 256;
/// `NTX_MAX_EXP`: the longest KEY and FOR expression.
pub const MAX_EXP: usize = 256;
/// `NTX_MAX_TAGNAME`.
pub const MAX_TAGNAME: usize = 10;

/// `NTX_FLAG_*` of the header type field.
pub mod flag {
    pub const DEFAULT: u16 = 0x0006;
    pub const OLD_DEFAULT: u16 = 0x0003;
    pub const FOR_ITEM: u16 = 0x0001;
    pub const PARTIAL: u16 = 0x0008;
    pub const EXTLOCK: u16 = 0x0010;
    pub const CUSTOM: u16 = 0x0020;
    pub const CHGONLY: u16 = 0x0040;
    pub const TEMPLATE: u16 = 0x0080;
    pub const SORTRECNO: u16 = 0x0100;
    pub const LARGEFILE: u16 = 0x0200;
    pub const MULTIKEY: u16 = 0x0400;
    pub const COMPOUND: u16 = 0x8000;
    pub const MASK: u16 = 0x87FF;
}

// Offsets in the header (`NTXHEADER`).
const H_TYPE: usize = 0;
const H_VERSION: usize = 2;
const H_ROOT: usize = 4;
const H_NEXT: usize = 8;
const H_ITEM_SIZE: usize = 12;
const H_KEY_SIZE: usize = 14;
const H_KEY_DEC: usize = 16;
const H_MAX_ITEM: usize = 18;
const H_HALF_PAGE: usize = 20;
const H_KEY_EXPR: usize = 22;
const H_UNIQUE: usize = H_KEY_EXPR + MAX_EXP;
const H_DESCEND: usize = H_UNIQUE + 2;
const H_FOR_EXPR: usize = H_DESCEND + 2;
const H_TAG_NAME: usize = H_FOR_EXPR + MAX_EXP;
const H_CUSTOM: usize = H_TAG_NAME + MAX_TAGNAME + 2;
/// `NTX_ROOTHEAD_HEADSIZE`: the part of the header that changes with the
/// tree.
const ROOT_HEAD: usize = 12;
/// `NTX_TAGHEAD_HEADSIZE`: type and root of a tag header.
const TAG_HEAD: usize = 8;

/// `CTX_MAX_TAGS`: tags of a compound file.
pub const CTX_MAX_TAGS: usize = 63;
// Offsets in the compound header (`CTXHEADER`) and its tag items
// (`CTXTAGITEM`, 16 bytes: the name and the header block).
const C_NTAGS: usize = 2;
const C_VERSION: usize = 4;
const C_FREE: usize = 8;
const C_FILESIZE: usize = 12;
const C_TAGS: usize = 16;
const C_ITEM: usize = 16;
const C_HEAD: usize = 12;

fn le16(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn le32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn put16(b: &mut [u8], at: usize, v: u16) {
    b[at..at + 2].copy_from_slice(&v.to_le_bytes());
}

fn put32(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

/// A zero terminated string of a header field.
fn c_string(b: &[u8]) -> Vec<u8> {
    let end = b.iter().position(|c| *c == 0).unwrap_or(b.len());
    b[..end].to_vec()
}

/// `hb_ntxNumToStr()`: a number as an index key: the STR() digits with
/// leading zeros; negative numbers map their digits so that they sort
/// below the positive ones.
fn num_key(key: &mut [u8], num: Num, dec: u16) {
    let text = rharbour_runtime::numfmt::str_buf(num, key.len() as i32, i32::from(dec));
    let n = text.len().min(key.len());
    key[..n].copy_from_slice(&text[..n]);
    let mut i = 0;
    while i < key.len() && key[i] == b' ' {
        key[i] = b'0';
        i += 1;
    }
    if i < key.len() && key[i] == b'-' {
        key[i] = b'0';
        for c in key.iter_mut() {
            if c.is_ascii_digit() {
                *c = b'0'.wrapping_sub(*c - b'0').wrapping_sub(4);
            }
        }
    }
}

/// Errors of index operations; the work area turns them into runtime
/// errors with the index file name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NtxError {
    /// The file structure is broken (`EDBF_CORRUPT`).
    Corrupt,
    /// Reading failed (`EDBF_READ`) with this DOS error.
    Read(u16),
    /// Writing failed (`EDBF_WRITE`) with this DOS error.
    Write(u16),
    /// The index file could not be locked (`EDBF_LOCK`).
    Lock,
}

pub type NtxResult<T> = Result<T, NtxError>;

fn read_error(e: &io::Error) -> NtxError {
    NtxError::Read(rharbour_runtime::fs::dos_error(e))
}

fn write_error(e: &io::Error) -> NtxError {
    NtxError::Write(rharbour_runtime::fs::dos_error(e))
}

/// The order description kept in the header (`TAGINFO`).
#[derive(Clone, Debug)]
pub struct Tag {
    /// Order name: the tag name of the header or the file base name.
    pub name: String,
    pub key_expr: Vec<u8>,
    pub for_expr: Option<Vec<u8>>,
    /// `C`, `N`, `D` or `L`; set from the key value by the caller.
    pub key_type: u8,
    pub key_len: u16,
    pub key_dec: u16,
    pub unique: bool,
    /// The keys are stored in ascending order (`AscendKey`).
    pub ascend: bool,
    /// `OrdDescend()` switched at run time (`fUsrDescend`).
    pub usr_descend: bool,
    pub custom: bool,
    pub partial: bool,
    pub chg_only: bool,
    pub multi_key: bool,
    /// `DBOI_UNIQUE` switched on at run time for a CDX tag (`UsrUnique`):
    /// the order shows only the first record of equal keys.
    pub usr_unique: bool,
    pub sort_rec: bool,
    /// Custom keys may come from the caller (`Template`).
    pub template: bool,
    /// A tag of a CDX file: numbers and dates are 8 byte keys, the keys
    /// are stored ascending (`fUsrDescend` alone orders them backwards).
    pub cdx: bool,
    /// The descending flag of a CDX tag header (`AscendKey == FALSE`).
    pub cdx_descend: bool,
    /// A temporary CDX tag (`Temporary`).
    pub temporary: bool,
    /// Character keys in upper case (`IgnoreCase`).
    pub ignore_case: bool,
    pub(crate) signature: u16,
    pub(crate) max_keys: u16,
    pub(crate) root: u32,
    pub(crate) has_name: bool,
}

impl Default for Tag {
    fn default() -> Tag {
        Tag::new("", false, b"", None, 0, 1, 0, true, false)
    }
}

impl Tag {
    /// A new order (`hb_ntxTagNew()`).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        name: &str,
        has_name: bool,
        key_expr: &[u8],
        for_expr: Option<&[u8]>,
        key_type: u8,
        key_len: u16,
        key_dec: u16,
        ascend: bool,
        unique: bool,
    ) -> Tag {
        let mut max_keys = ((BLOCK - 2) / (usize::from(key_len) + 10)) as u16 - 1;
        if max_keys & 1 != 0 && max_keys > 2 {
            max_keys -= 1;
        }
        Tag {
            name: name.chars().take(MAX_TAGNAME).collect(),
            key_expr: key_expr[..key_expr.len().min(MAX_EXP)].to_vec(),
            for_expr: for_expr.map(|f| f[..f.len().min(MAX_EXP)].to_vec()),
            key_type,
            key_len,
            key_dec,
            unique,
            ascend,
            usr_descend: !ascend,
            custom: false,
            partial: false,
            chg_only: false,
            multi_key: false,
            usr_unique: false,
            sort_rec: false,
            signature: flag::DEFAULT,
            template: false,
            cdx: false,
            cdx_descend: false,
            temporary: false,
            ignore_case: false,
            max_keys,
            root: 0,
            has_name,
        }
    }

    /// `hb_ntxItemType()`: the key type of a value; `U` when a value
    /// cannot be a key.
    pub fn value_type(value: &Value) -> u8 {
        match value {
            Value::String(..) => b'C',
            Value::Int { .. } | Value::Double { .. } => b'N',
            Value::Date(_) => b'D',
            Value::Logical(_) => b'L',
            _ => b'U',
        }
    }

    /// Key length and decimals of a key value (`hb_ntxOrderCreate()`):
    /// `None` for a value that cannot be a key or has no width.
    pub fn key_size(value: &Value) -> Option<(u8, u16, u16)> {
        let kind = Tag::value_type(value);
        let (len, dec) = match value {
            Value::String(s, _) => (s.len().min(MAX_KEY) as u16, 0),
            Value::Date(_) => (8, 0),
            Value::Logical(_) => (1, 0),
            _ => match value.num() {
                Some((_, width, dec)) => (if dec > 0 { width + dec + 1 } else { width }, dec),
                None => return None,
            },
        };
        if kind == b'U' || len == 0 {
            None
        } else {
            Some((kind, len, dec))
        }
    }

    /// `hb_cdxOrderCreate()`: key type and length of a CDX key value;
    /// numbers and dates are 8 bytes. A character key longer than
    /// `cdx::MAX_KEY` keeps its length (the caller reports it).
    pub fn key_size_cdx(value: &Value) -> Option<(u8, u16, u16)> {
        let kind = Tag::value_type(value);
        let len = match value {
            Value::String(s, _) => s.len().min(usize::from(u16::MAX)) as u16,
            Value::Date(_) | Value::Int { .. } | Value::Double { .. } => 8,
            Value::Logical(_) => 1,
            _ => 0,
        };
        if kind == b'U' || len == 0 {
            None
        } else {
            Some((kind, len, 0))
        }
    }

    /// `hb_ntxKeyPutItem()`: the key bytes of a value and the length that
    /// counts in comparisons (shorter for a short character value).
    /// `trans` translates a character value from the runtime code page to
    /// the table's (seek values).
    pub fn key_of(&self, value: &Value, trans: Option<(&Codepage, &Codepage)>) -> (Vec<u8>, usize) {
        let len = usize::from(self.key_len);
        let mut key = vec![0u8; len];
        let mut used = len;
        match value {
            Value::String(text, _) => {
                let bytes = match trans {
                    Some((from, to)) if !std::ptr::eq(from, to) => {
                        rharbour_runtime::codepage::translate(&text[..text.len().min(len)], from, to)
                    }
                    _ => text[..text.len().min(len)].to_vec(),
                };
                let n = bytes.len().min(len);
                key[..n].copy_from_slice(&bytes[..n]);
                if self.ignore_case {
                    key[..n].make_ascii_uppercase();
                }
                if n < len {
                    key[n..].fill(b' ');
                    used = n;
                }
            }
            Value::Int { .. } | Value::Double { .. } if self.cdx => {
                let d = value.as_f64().unwrap_or(0.0);
                let n = len.min(8);
                key[..n].copy_from_slice(&crate::cdx::dbl_key(d)[..n]);
            }
            Value::Date(julian) if self.cdx => {
                let n = len.min(8);
                key[..n].copy_from_slice(&crate::cdx::dbl_key(f64::from(*julian))[..n]);
            }
            Value::Int { .. } | Value::Double { .. } => {
                if let Some((num, _, _)) = value.num() {
                    num_key(&mut key, num, self.key_dec);
                }
            }
            Value::Date(julian) => {
                let dtos = if *julian == 0 { *b"        " } else { rharbour_runtime::date::to_dtos(*julian) };
                let n = len.min(8);
                key[..n].copy_from_slice(&dtos[..n]);
            }
            Value::Logical(v) => key[0] = if *v { b'T' } else { b'F' },
            _ => {}
        }
        (key, used)
    }

    /// `hb_ntxKeyGetItem()`: a stored key as a value; character keys are
    /// translated from `table` to `runtime`.
    pub fn key_value(&self, key: &[u8], table: &Codepage, runtime: &Codepage, decimals: u16) -> Value {
        if self.cdx {
            // `hb_cdxKeyGetItem()`.
            match self.key_type {
                b'N' => return Value::double(crate::cdx::key_dbl(key), decimals),
                b'D' => return Value::Date(crate::cdx::key_dbl(key) as _),
                _ => {}
            }
        }
        match self.key_type {
            b'C' => {
                if std::ptr::eq(table, runtime) {
                    Value::string(key)
                } else {
                    Value::string(rharbour_runtime::codepage::translate(key, table, runtime))
                }
            }
            b'N' => {
                let mut text = key.to_vec();
                if text.first() == Some(&b'0'.wrapping_sub(4)) {
                    for c in text.iter_mut() {
                        if *c != b'.' {
                            *c = b'0'.wrapping_sub(c.wrapping_sub(b'0').wrapping_add(4));
                        }
                    }
                    text[0] = b'-';
                }
                let parsed = rharbour_runtime::rtl::parse_number(&text);
                match parsed.int {
                    Some(int) => Value::int_len(int, key.len() as i32),
                    None => Value::double_len(parsed.double, parsed.width, parsed.decimals, 0),
                }
            }
            b'D' => Value::Date(rharbour_runtime::date::from_dtos(key)),
            b'L' => Value::Logical(key.first() == Some(&b'T')),
            _ => Value::Nil,
        }
    }

    /// The order counts keys backwards (`fUsrDescend == AscendKey`).
    pub fn reversed(&self) -> bool {
        self.usr_descend == self.ascend
    }

    fn item_len(&self) -> usize {
        usize::from(self.key_len) + 8
    }

    /// `hb_ntxTagUpdateFlags()`.
    fn update_flags(&mut self) {
        let s = self.signature;
        self.custom = s & flag::CUSTOM != 0 || self.custom;
        self.chg_only = s & flag::CHGONLY != 0;
        self.partial = s & flag::PARTIAL != 0;
        self.template = s & flag::TEMPLATE != 0;
        self.multi_key = s & flag::MULTIKEY != 0;
        self.sort_rec = s & flag::SORTRECNO != 0;
    }
}

/// A key with its record and the page it was read from (`KEYINFO`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Key {
    pub key: Vec<u8>,
    pub rec: u32,
    pub page: u32,
}

/// A top or bottom scope of an order (`HB_NTXSCOPE`): the key and its
/// significant length, 0 when the scope is not set.
#[derive(Clone, Debug, Default)]
pub struct KeyScope {
    pub key: Vec<u8>,
    pub len: usize,
    /// The scope is sought as the last equal key (`NTX_MAX_REC_NUM`).
    pub last: bool,
    /// The value or block the scope was set with (`scopeItem`).
    pub item: Option<Value>,
}

impl KeyScope {
    pub fn is_set(&self) -> bool {
        self.len != 0
    }
}

/// An order of an index file with its position (`TAGINFO`).
pub struct TagState {
    pub tag: Tag,
    /// The block of the tag header in a compound file (`HeadBlock`).
    pub(crate) head_block: u32,
    pub(crate) hdr_changed: bool,
    pub(crate) stack: Vec<(u32, usize)>,
    /// The current key (`CurKeyInfo`).
    pub cur: Key,
    pub tag_bof: bool,
    pub tag_eof: bool,
    /// The scopes as stored, not exchanged by `OrdDescend()` (`top`,
    /// `bottom`).
    pub scope_top: KeyScope,
    pub scope_bottom: KeyScope,
    /// The remembered key count, 0 when not known (`keyCount`).
    pub key_count: u32,
    /// The key expression as a block (`pKeyItem`), compiled by the
    /// caller.
    pub key_block: Value,
    /// The FOR condition as a block (`pForItem`).
    pub for_block: Option<Value>,
    /// Key and FOR result before the record changed (`HotKeyInfo`,
    /// `HotFor`).
    pub hot: Option<(Vec<u8>, bool)>,
}

impl Default for TagState {
    fn default() -> TagState {
        TagState {
            tag: Tag::default(),
            head_block: 0,
            hdr_changed: false,
            stack: Vec::new(),
            cur: Key::default(),
            tag_bof: true,
            tag_eof: true,
            scope_top: KeyScope::default(),
            scope_bottom: KeyScope::default(),
            key_count: 0,
            key_block: Value::Nil,
            for_block: None,
            hot: None,
        }
    }
}

impl TagState {
    /// Whether the order has its header block (a compound order that
    /// another program dropped has none).
    pub fn has_head(&self) -> bool {
        self.head_block != 0
    }

    /// Whether the page path of the current key is known.
    pub fn positioned(&self) -> bool {
        !self.stack.is_empty()
    }
}

/// How [`NtxIndex::key_find`] treats equal keys.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Find {
    /// The first key not below the value (seek).
    Seek,
    /// The last key equal to the value (seek last).
    Last,
    /// The place after the equal keys (adding a key).
    Add(u32),
    /// The key of this record (deleting, current key).
    Record(u32),
}

/// One index page.
#[derive(Clone)]
struct Page {
    num: u32,
    /// Shared with the page in memory until one of them changes.
    buf: Rc<[u8; BLOCK]>,
    keys: usize,
    item: usize,
}

impl Page {
    fn new(num: u32, item: usize) -> Page {
        Page {
            num,
            buf: Rc::new([0; BLOCK]),
            keys: 0,
            item,
        }
    }

    fn off(&self, i: usize) -> usize {
        let at = (2 + 2 * i).min(BLOCK - 2);
        usize::from(le16(&self.buf[..], at)).min(BLOCK - self.item)
    }

    fn set_off(&mut self, i: usize, v: usize) {
        let at = (2 + 2 * i).min(BLOCK - 2);
        put16(&mut Rc::make_mut(&mut self.buf)[..], at, v as u16);
    }

    fn child(&self, i: usize) -> u32 {
        le32(&self.buf[..], self.off(i))
    }

    fn set_child(&mut self, i: usize, v: u32) {
        let at = self.off(i);
        put32(&mut Rc::make_mut(&mut self.buf)[..], at, v);
    }

    fn rec(&self, i: usize) -> u32 {
        le32(&self.buf[..], self.off(i) + 4)
    }

    fn set_rec(&mut self, i: usize, v: u32) {
        let at = self.off(i) + 4;
        put32(&mut Rc::make_mut(&mut self.buf)[..], at, v);
    }

    fn key(&self, i: usize) -> &[u8] {
        let at = self.off(i) + 8;
        &self.buf[at..at + self.item - 8]
    }

    fn set_key(&mut self, i: usize, key: &[u8]) {
        let at = self.off(i) + 8;
        let len = self.item - 8;
        Rc::make_mut(&mut self.buf)[at..at + len].copy_from_slice(&key[..len]);
    }

    /// The whole item (child, record and key).
    fn item_bytes(&self, i: usize) -> Vec<u8> {
        let at = self.off(i);
        self.buf[at..at + self.item].to_vec()
    }

    fn set_item(&mut self, i: usize, data: &[u8]) {
        let at = self.off(i);
        Rc::make_mut(&mut self.buf)[at..at + self.item].copy_from_slice(data);
    }

    /// `hb_ntxPageInit()`.
    fn init(&mut self, max_keys: usize) {
        let mut o = (max_keys + 2) << 1;
        for u in 0..=max_keys {
            self.set_off(u, o);
            o += self.item;
        }
        self.set_child(0, 0);
        self.keys = 0;
    }

    /// `hb_ntxPageKeyAdd()`: inserts an item at `pos`.
    fn key_add(&mut self, pos: usize, child: u32, rec: u32, key: &[u8]) {
        let spare = self.off(self.keys + 1);
        let mut u = self.keys + 1;
        while u > pos {
            let o = self.off(u - 1);
            self.set_off(u, o);
            u -= 1;
        }
        self.set_off(pos, spare);
        self.keys += 1;
        self.set_child(pos, child);
        self.set_rec(pos, rec);
        self.set_key(pos, key);
    }

    /// `hb_ntxPageKeyDel()`.
    fn key_del(&mut self, pos: usize) {
        let spare = self.off(pos);
        for u in pos..self.keys {
            let o = self.off(u + 1);
            self.set_off(u, o);
        }
        self.set_off(self.keys, spare);
        self.keys -= 1;
    }
}

/// An open index file with its orders (`NTXINDEX`).
///
/// The orders sit in a list; the one being worked on is moved into `t`
/// by [`NtxIndex::select`], so that the tree code reaches it directly.
pub struct NtxIndex {
    pub file: File,
    /// File name as opened, with the extension (`IndexName`).
    pub file_name: Vec<u8>,
    /// Full path, to find the same file opened twice.
    pub path: PathBuf,
    pub shared: bool,
    pub readonly: bool,
    /// Code page of the table, for the collation of character keys.
    pub codepage: &'static Codepage,
    /// Locking scheme of the table (`bLockType`).
    pub lock_scheme: u8,
    /// A temporary index: the file is deleted when closed (`fDelete`).
    pub temporary: bool,
    /// The index named after the table (`Production`).
    pub production: bool,
    compound: bool,
    /// The compound header (`HeaderBuff`).
    header: Box<[u8; BLOCK]>,
    version: u32,
    next_avail: u32,
    /// Next page to allocate at the end of the file; 0 = not known yet
    /// (`TagBlock`).
    alloc: u32,
    large: bool,
    pages: HashMap<u32, Page>,
    changed: BTreeSet<u32>,
    /// The file structure changed: the header must be written
    /// (`Changed`).
    idx_changed: bool,
    /// Headers are written whole (`Update`).
    update: bool,
    lock_read: u32,
    lock_write: u32,
    lock_pos: u64,
    /// The selected order.
    pub t: TagState,
    /// All orders; the selected one is a placeholder while it is in `t`.
    tags: Vec<TagState>,
    active: usize,
}

/// `IDX_LOCKPOS_*` and `IDX_LOCKPOOL_*` (`hb_dbfLockIdxGetData()`).
pub fn idx_lock_data(scheme: u8) -> (u64, u64) {
    match scheme {
        lock_scheme::CL53 | lock_scheme::CL53EXT => (0xfffe_ffff, 0x0001_0000),
        lock_scheme::VFP => (0x7fff_fffe, 0),
        lock_scheme::XHB64 => (0x7FFF_FFFF_0000_0001, 0),
        _ => (1_000_000_000, 0),
    }
}

/// A pseudo random number for the shared lock pool (`hb_random_num()`).
fn pool_random(pool: u64) -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering as AtOrd};
    static SEED: AtomicU64 = AtomicU64::new(0);
    let mut x = SEED.load(AtOrd::Relaxed);
    if x == 0 {
        x = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64)
            ^ u64::from(std::process::id());
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    SEED.store(x, AtOrd::Relaxed);
    x % pool + 1
}

/// Whether two tag names are equal in their first `MAX_TAGNAME`
/// characters, case ignored (`hb_strnicmp()`).
pub fn tag_name_eq(a: &[u8], b: &[u8]) -> bool {
    for i in 0..MAX_TAGNAME {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if !x.eq_ignore_ascii_case(&y) {
            return false;
        }
        if x == 0 {
            break;
        }
    }
    true
}

/// `hb_ntxTagLoad()`: an order from its header block; `name` is used
/// when the header has none.
fn tag_load(h: &[u8], name: &str, compound: bool) -> NtxResult<Tag> {
    let kind = le16(h, H_TYPE);
    if kind & !flag::MASK != 0
        || (kind & flag::DEFAULT != flag::DEFAULT && kind != flag::OLD_DEFAULT)
        || h[H_KEY_EXPR] < 0x20
    {
        return Err(NtxError::Corrupt);
    }
    let key_expr = c_string(&h[H_KEY_EXPR..H_KEY_EXPR + MAX_EXP]);
    let for_expr = if kind & flag::FOR_ITEM != 0 && h[H_FOR_EXPR] >= 0x20 {
        Some(c_string(&h[H_FOR_EXPR..H_FOR_EXPR + MAX_EXP]))
    } else {
        None
    };
    let header_name = !compound && h[H_TAG_NAME] >= 0x20;
    let tag_name = if header_name {
        String::from_utf8_lossy(&c_string(&h[H_TAG_NAME..H_TAG_NAME + MAX_TAGNAME + 2]))
            .into_owned()
    } else {
        name.to_owned()
    };
    let key_len = le16(h, H_KEY_SIZE);
    if key_len == 0 || usize::from(key_len) > MAX_KEY {
        return Err(NtxError::Corrupt);
    }
    let mut tag = Tag::new(
        &tag_name,
        header_name,
        &key_expr,
        for_expr.as_deref(),
        0,
        key_len,
        le16(h, H_KEY_DEC),
        h[H_DESCEND] == 0,
        h[H_UNIQUE] != 0,
    );
    tag.custom = kind & flag::CUSTOM != 0 || h[H_CUSTOM] != 0;
    tag.sort_rec = kind & flag::SORTRECNO != 0;
    tag.signature = kind;
    tag.update_flags();
    tag.root = le32(h, H_ROOT);
    let max_keys = le16(h, H_MAX_ITEM);
    if max_keys < 2
        || (usize::from(max_keys) + 2) * 2 + (usize::from(max_keys) + 1) * tag.item_len() > BLOCK
    {
        return Err(NtxError::Corrupt);
    }
    tag.max_keys = max_keys;
    Ok(tag)
}

fn new_state(tag: Tag) -> TagState {
    TagState {
        tag,
        ..TagState::default()
    }
}

impl NtxIndex {
    /// An index without orders (`hb_ntxIndexNew()`).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        file: File,
        file_name: Vec<u8>,
        path: PathBuf,
        shared: bool,
        readonly: bool,
        codepage: &'static Codepage,
        lock_scheme: u8,
    ) -> NtxIndex {
        NtxIndex {
            file,
            file_name,
            path,
            shared,
            readonly,
            codepage,
            lock_scheme,
            temporary: false,
            production: false,
            compound: false,
            header: Box::new([0; BLOCK]),
            version: 0,
            next_avail: 0,
            alloc: 0,
            large: lock_scheme == lock_scheme::XHB64,
            pages: HashMap::new(),
            changed: BTreeSet::new(),
            idx_changed: false,
            update: false,
            lock_read: 0,
            lock_write: 0,
            lock_pos: 0,
            t: TagState::default(),
            tags: Vec::new(),
            active: 0,
        }
    }

    /// Reads the orders of an opened file (`hb_ntxIndexLoad()`); `name`
    /// names the order of a plain file whose header has no name.
    #[allow(clippy::too_many_arguments)]
    pub fn load(
        file: File,
        file_name: Vec<u8>,
        path: PathBuf,
        name: &str,
        shared: bool,
        readonly: bool,
        codepage: &'static Codepage,
        lock_scheme: u8,
    ) -> NtxResult<NtxIndex> {
        let mut index = NtxIndex::new(
            file,
            file_name,
            path,
            shared,
            readonly,
            codepage,
            lock_scheme,
        );
        index.load_tags(name)?;
        Ok(index)
    }

    /// `hb_ntxIndexLoad()` into this (empty) index.
    pub fn load_tags(&mut self, name: &str) -> NtxResult<()> {
        let mut h = [0u8; BLOCK];
        let n = read_at(&self.file, &mut h, 0).map_err(|e| read_error(&e))?;
        if n < BLOCK {
            return Err(NtxError::Corrupt);
        }
        let kind = le16(&h, H_TYPE);
        self.compound = kind & flag::COMPOUND != 0;
        if self.compound {
            let ntags = usize::from(le16(&h, C_NTAGS));
            if ntags > CTX_MAX_TAGS {
                return Err(NtxError::Corrupt);
            }
            self.version = le32(&h, C_VERSION);
            self.next_avail = le32(&h, C_FREE);
            self.alloc = le32(&h, C_FILESIZE);
            self.large = kind & flag::LARGEFILE != 0;
            self.header.copy_from_slice(&h);
            for i in 0..ntags {
                let item = &h[C_TAGS + i * C_ITEM..C_TAGS + (i + 1) * C_ITEM];
                let block = le32(item, C_HEAD);
                if block == 0 || item[0] <= 0x20 {
                    return Err(NtxError::Corrupt);
                }
                let tag_name =
                    String::from_utf8_lossy(&c_string(&item[..MAX_TAGNAME + 2])).into_owned();
                let mut buf = [0u8; BLOCK];
                let at = self.offset(block);
                let n = read_at(&self.file, &mut buf, at).map_err(|e| read_error(&e))?;
                if n < BLOCK {
                    return Err(NtxError::Read(0));
                }
                let tag = tag_load(&buf, &tag_name, true)?;
                self.large = le16(&buf, H_TYPE) & flag::LARGEFILE != 0;
                let mut state = new_state(tag);
                state.head_block = block;
                self.push_tag(state);
            }
        } else {
            let tag = tag_load(&h, name, false)?;
            self.large = kind & flag::LARGEFILE != 0;
            self.version = u32::from(le16(&h, H_VERSION));
            self.next_avail = le32(&h, H_NEXT);
            self.alloc = 0;
            self.push_tag(new_state(tag));
        }
        Ok(())
    }

    /// The locking scheme the header demands (`hb_ntxTagLoad()` of a
    /// plain file): large files XHB64, the EXTLOCK flag CL53EXT.
    pub fn header_lock_scheme(&self) -> Option<u8> {
        if self.compound || self.tags.is_empty() {
            None
        } else if self.large {
            Some(lock_scheme::XHB64)
        } else if self.tag_at(0).tag.signature & flag::EXTLOCK != 0 {
            Some(lock_scheme::CL53EXT)
        } else {
            None
        }
    }

    /// Whether the file holds a table of tags (`Compound`).
    pub fn is_compound(&self) -> bool {
        self.compound
    }

    pub fn is_large(&self) -> bool {
        self.large
    }

    /// The update counter of the header (`Version`).
    pub fn version(&self) -> u32 {
        self.version
    }

    pub fn read_locked(&self) -> bool {
        self.lock_read > 0
    }

    pub fn write_locked(&self) -> bool {
        self.lock_write > 0
    }

    fn offset(&self, page: u32) -> u64 {
        if self.large {
            u64::from(page) << 10
        } else {
            u64::from(page)
        }
    }

    // ----- the list of orders ------------------------------------------------

    pub fn tag_count(&self) -> usize {
        self.tags.len()
    }

    /// The selected order, counted from 0.
    pub fn active(&self) -> usize {
        self.active
    }

    /// Order `i` (counted from 0) without selecting it.
    pub fn tag_at(&self, i: usize) -> &TagState {
        if i == self.active {
            &self.t
        } else {
            &self.tags[i]
        }
    }

    pub fn tag_at_mut(&mut self, i: usize) -> &mut TagState {
        if i == self.active {
            &mut self.t
        } else {
            &mut self.tags[i]
        }
    }

    /// Moves order `i` into `t`.
    pub fn select(&mut self, i: usize) {
        if i != self.active && i < self.tags.len() {
            self.park();
            self.unpark(i);
        }
    }

    /// Puts the selected order back into the list.
    fn park(&mut self) {
        if !self.tags.is_empty() {
            std::mem::swap(&mut self.t, &mut self.tags[self.active]);
        }
    }

    /// Takes order `i` out of the list into `t`.
    fn unpark(&mut self, i: usize) {
        if self.tags.is_empty() {
            self.active = 0;
        } else {
            self.active = i.min(self.tags.len() - 1);
            std::mem::swap(&mut self.t, &mut self.tags[self.active]);
        }
    }

    /// Adds an order at the end and selects it (`hb_ntxTagAdd()`).
    fn push_tag(&mut self, state: TagState) -> usize {
        self.park();
        self.tags.push(state);
        let i = self.tags.len() - 1;
        self.unpark(i);
        i
    }

    /// Removes order `i` (`hb_ntxTagDelete()`).
    fn delete_tag(&mut self, i: usize) {
        self.park();
        self.tags.remove(i);
        self.unpark(0);
    }

    /// `hb_ntxFindTagByName()`: the order with this name, counted from 0.
    pub fn find_tag_by_name(&self, name: &[u8]) -> Option<usize> {
        (0..self.tags.len()).find(|&i| tag_name_eq(self.tag_at(i).tag.name.as_bytes(), name))
    }

    /// Whether another order can be added under this name.
    pub fn can_add_tag(&self, name: &[u8]) -> bool {
        self.find_tag_by_name(name).is_some() || self.tags.len() < CTX_MAX_TAGS
    }

    /// Adds a new order or replaces the one with its name; the file
    /// becomes compound when it holds more than one order
    /// (`hb_ntxOrderCreate()`). The index must be locked for writing; the
    /// new order is selected and the caller builds it.
    pub fn add_tag(&mut self, tag: Tag) -> NtxResult<usize> {
        let found = self.find_tag_by_name(tag.name.as_bytes());
        let compound = self.tags.len() > usize::from(found.is_some());
        if self.compound != compound {
            self.compound = compound;
            if compound {
                self.header.fill(0);
            }
            for i in 0..self.tags.len() {
                let state = self.tag_at_mut(i);
                state.hdr_changed = true;
                state.head_block = 0;
                if compound {
                    self.ctx_tag_add(i);
                }
            }
        }
        let mut state = new_state(tag);
        let mut found = found;
        if !self.compound {
            self.park();
            self.tags.clear();
            self.unpark(0);
            self.trunc()?;
            found = None;
        }
        let i = match found {
            Some(i) => {
                self.select(i);
                state.head_block = self.t.head_block;
                if self.tag_header_check() {
                    let root = self.t.tag.root;
                    self.pages_free(root, 0)?;
                }
                self.t = state;
                i
            }
            None => {
                let i = self.push_tag(state);
                if self.compound {
                    self.ctx_tag_add(i);
                }
                i
            }
        };
        self.update = true;
        self.idx_changed = true;
        self.t.hdr_changed = true;
        Ok(i)
    }

    /// Drops order `i` from the file and the list (`hb_ntxTagSpaceFree()`).
    /// The index must be locked for writing.
    pub fn destroy_tag(&mut self, i: usize) -> NtxResult<()> {
        self.select(i);
        if self.tag_header_check() {
            let root = self.t.tag.root;
            if root != 0 {
                self.pages_free(root, 0)?;
            }
            let head = self.t.head_block;
            self.page_add_free(head)?;
            let name = self.t.tag.name.clone();
            self.ctx_tag_del(name.as_bytes());
            self.idx_changed = true;
        }
        self.delete_tag(i);
        Ok(())
    }

    /// `hb_ntxIndexTagAdd()`: the tag item of order `i` in the compound
    /// header.
    fn ctx_tag_add(&mut self, i: usize) {
        let name = self.tag_at(i).tag.name.as_bytes().to_vec();
        let block = self.tag_at(i).head_block;
        let ntags = usize::from(le16(&self.header[..], C_NTAGS)).min(CTX_MAX_TAGS);
        let mut slot = (0..ntags).find(|&k| {
            tag_name_eq(
                &self.header[C_TAGS + k * C_ITEM..C_TAGS + k * C_ITEM + MAX_TAGNAME + 2],
                &name,
            )
        });
        if slot.is_none() && ntags < CTX_MAX_TAGS {
            put16(&mut self.header[..], C_NTAGS, (ntags + 1) as u16);
            let at = C_TAGS + ntags * C_ITEM;
            let n = name.len().min(MAX_TAGNAME);
            self.header[at..at + MAX_TAGNAME + 2].fill(0);
            self.header[at..at + n].copy_from_slice(&name[..n]);
            slot = Some(ntags);
        }
        if let Some(k) = slot {
            put32(&mut self.header[..], C_TAGS + k * C_ITEM + C_HEAD, block);
        }
        self.update = true;
    }

    /// `hb_ntxIndexTagDel()`.
    fn ctx_tag_del(&mut self, name: &[u8]) {
        let ntags = usize::from(le16(&self.header[..], C_NTAGS)).min(CTX_MAX_TAGS);
        let found = (0..ntags).find(|&k| {
            tag_name_eq(
                &self.header[C_TAGS + k * C_ITEM..C_TAGS + k * C_ITEM + MAX_TAGNAME + 2],
                name,
            )
        });
        if let Some(k) = found {
            let start = C_TAGS + k * C_ITEM;
            let end = C_TAGS + ntags * C_ITEM;
            self.header.copy_within(start + C_ITEM..end, start);
            self.header[end - C_ITEM..end].fill(0);
            put16(&mut self.header[..], C_NTAGS, (ntags - 1) as u16);
            self.update = true;
        }
    }

    /// `hb_ntxIndexTagFind()`: the header block of a tag, 0 when the
    /// header does not list it.
    fn ctx_tag_find(&self, name: &[u8]) -> u32 {
        let ntags = usize::from(le16(&self.header[..], C_NTAGS)).min(CTX_MAX_TAGS);
        (0..ntags)
            .find(|&k| {
                tag_name_eq(
                    &self.header[C_TAGS + k * C_ITEM..C_TAGS + k * C_ITEM + MAX_TAGNAME + 2],
                    name,
                )
            })
            .map_or(0, |k| le32(&self.header[..], C_TAGS + k * C_ITEM + C_HEAD))
    }

    // ----- comparing keys --------------------------------------------------

    /// `hb_ntxValCompare()`: `a` may be a shorter seek value.
    pub fn compare(&self, a: &[u8], b: &[u8], exact: bool) -> i32 {
        let limit = a.len().min(b.len());
        let mut result = 0;
        if limit > 0 {
            let ord = if self.t.tag.key_type == b'C' && self.codepage.sorts() {
                self.codepage.compare(&a[..limit], &b[..limit], false)
            } else {
                a[..limit].cmp(&b[..limit])
            };
            result = match ord {
                Ordering::Less => -1,
                Ordering::Equal => 0,
                Ordering::Greater => 1,
            };
        }
        if result == 0 {
            if a.len() > b.len() {
                result = 1;
            } else if a.len() < b.len() && exact {
                result = -1;
            }
        }
        result
    }

    // ----- pages -------------------------------------------------------------

    /// `hb_ntxTagHeaderCheck()`: the root of a compound order is read
    /// from its header when not known.
    pub fn tag_header_check(&mut self) -> bool {
        if self.t.tag.root == 0 && self.t.head_block != 0 {
            let mut h = [0u8; TAG_HEAD];
            let at = self.offset(self.t.head_block);
            if read_at(&self.file, &mut h, at).is_ok_and(|n| n == TAG_HEAD) {
                self.t.tag.signature = le16(&h, H_TYPE);
                self.t.tag.root = le32(&h, H_ROOT);
                self.t.tag.update_flags();
            }
        }
        self.t.tag.root != 0
    }

    fn root(&mut self) -> NtxResult<u32> {
        if self.tag_header_check() {
            Ok(self.t.tag.root)
        } else {
            Err(NtxError::Corrupt)
        }
    }

    /// `hb_ntxPageLoad()`: page 0 stands for the root.
    fn page_load(&mut self, num: u32) -> NtxResult<Page> {
        let num = if num == 0 { self.root()? } else { num };
        let item = self.t.tag.item_len();
        if let Some(page) = self.pages.get(&num) {
            let mut page = page.clone();
            page.item = item;
            return Ok(page);
        }
        let mut page = Page::new(num, item);
        let at = self.offset(num);
        let n = read_at(&self.file, &mut Rc::make_mut(&mut page.buf)[..], at).map_err(|e| read_error(&e))?;
        if n < BLOCK {
            return Err(NtxError::Corrupt);
        }
        page.keys = usize::from(le16(&page.buf[..], 0));
        if page.keys > usize::from(self.t.tag.max_keys) {
            return Err(NtxError::Corrupt);
        }
        if self.pages.len() > 4096 {
            let changed = &self.changed;
            self.pages.retain(|n, _| changed.contains(n));
        }
        self.pages.insert(num, page.clone());
        Ok(page)
    }

    /// Keeps a changed page for the next flush; a page without a number
    /// gets one at the end of the file (`hb_ntxSortStorePage()`).
    fn store(&mut self, mut page: Page) -> u32 {
        if page.num == 0 {
            page.num = self.alloc_page();
        }
        let num = page.num;
        self.changed.insert(num);
        self.pages.insert(num, page);
        num
    }

    /// `hb_ntxPageAlloc()`.
    fn alloc_page(&mut self) -> u32 {
        if self.alloc == 0 {
            let size = self.file.metadata().map_or(BLOCK as u64, |m| m.len()).max(BLOCK as u64);
            let size = size.div_ceil(BLOCK as u64) * BLOCK as u64;
            self.alloc = if self.large {
                (size >> 10) as u32
            } else {
                size as u32
            };
        }
        let page = self.alloc;
        self.alloc += if self.large { 1 } else { BLOCK as u32 };
        page
    }

    /// `hb_ntxPageNew()`: a free page from the list or a new one; with
    /// `null` a new page gets its number when stored.
    fn page_new(&mut self, null: bool) -> NtxResult<Page> {
        let mut page = if self.next_avail != 0 {
            let mut page = self.page_load(self.next_avail)?;
            self.next_avail = page.child(0);
            page.keys = 0;
            page
        } else {
            Page::new(
                if null { 0 } else { self.alloc_page() },
                self.t.tag.item_len(),
            )
        };
        page.init(usize::from(self.t.tag.max_keys));
        self.idx_changed = true;
        Ok(page)
    }

    /// `hb_ntxPageGetFree()`: a block for a tag header.
    fn page_get_free(&mut self) -> NtxResult<u32> {
        let page = self.page_new(false)?;
        self.changed.remove(&page.num);
        self.pages.remove(&page.num);
        Ok(page.num)
    }

    /// `hb_ntxPageFree()`: puts a page on the list of free pages.
    fn page_free(&mut self, page: &mut Page) {
        page.set_child(0, self.next_avail);
        self.next_avail = page.num;
        self.idx_changed = true;
    }

    /// `hb_ntxPageAddFree()`: frees a block that is not a page of the
    /// tree.
    fn page_add_free(&mut self, num: u32) -> NtxResult<()> {
        let mut page = match self.pages.get(&num) {
            Some(page) => page.clone(),
            None => Page::new(num, self.t.tag.item_len()),
        };
        page.item = self.t.tag.item_len();
        page.init(usize::from(self.t.tag.max_keys));
        self.page_free(&mut page);
        self.store(page);
        Ok(())
    }

    /// `hb_ntxTagPagesFree()`: frees the pages of a tree.
    fn pages_free(&mut self, num: u32, depth: usize) -> NtxResult<()> {
        if depth > 64 {
            return Err(NtxError::Corrupt);
        }
        let mut page = self.page_load(num)?;
        for i in 0..=page.keys {
            let child = page.child(i);
            if child != 0 {
                self.pages_free(child, depth + 1)?;
            }
        }
        page.keys = 0;
        self.page_free(&mut page);
        self.store(page);
        Ok(())
    }

    /// `hb_ntxIndexTrunc()`: cuts the file to its header; the orders are
    /// built again.
    pub fn trunc(&mut self) -> NtxResult<()> {
        self.pages.clear();
        self.changed.clear();
        self.update = true;
        self.idx_changed = true;
        self.alloc = 0;
        self.next_avail = 0;
        self.version = 0;
        self.file
            .set_len(BLOCK as u64)
            .map_err(|e| write_error(&e))?;
        Ok(())
    }

    /// `hb_ntxReIndex()` before the orders are built again: the file is
    /// emptied, the orders keep their descriptions.
    pub fn reindex_start(&mut self) -> NtxResult<()> {
        self.trunc()?;
        for i in 0..self.tags.len() {
            let state = self.tag_at_mut(i);
            state.head_block = 0;
            state.tag.root = 0;
            state.key_count = 0;
            state.hdr_changed = true;
            state.stack.clear();
        }
        Ok(())
    }

    /// Writes the changed pages and then the headers (`hb_ntxIndexFlush()`).
    pub fn flush(&mut self) -> NtxResult<()> {
        self.write_pages()?;
        if self.compound {
            for i in 0..self.tags.len() {
                if self.tag_at(i).hdr_changed {
                    self.tag_header_save(i)?;
                }
            }
            if self.idx_changed {
                self.index_header_save()?;
            }
        } else if !self.tags.is_empty() && (self.idx_changed || self.tag_at(0).hdr_changed) {
            self.tag_header_save(0)?;
        }
        Ok(())
    }

    /// Writes the changed pages (`hb_ntxPageSave()`).
    fn write_pages(&mut self) -> NtxResult<()> {
        let changed = std::mem::take(&mut self.changed);
        if self.shared && !changed.is_empty() {
            // Other programs learn from the version that pages changed.
            self.idx_changed = true;
        }
        for num in changed {
            if let Some(page) = self.pages.get_mut(&num) {
                put16(&mut Rc::make_mut(&mut page.buf)[..], 0, page.keys as u16);
                let at = if self.large {
                    u64::from(num) << 10
                } else {
                    u64::from(num)
                };
                write_at(&self.file, &page.buf[..], at).map_err(|e| write_error(&e))?;
            }
        }
        Ok(())
    }

    /// `hb_ntxTagHeaderSave()` of order `i`.
    fn tag_header_save(&mut self, i: usize) -> NtxResult<()> {
        let mut version = 0u16;
        let mut next = 0;
        if self.compound {
            if self.tag_at(i).head_block == 0 {
                let saved = self.active;
                self.select(i);
                let block = self.page_get_free();
                self.select(saved);
                self.tag_at_mut(i).head_block = block?;
                self.ctx_tag_add(i);
            }
        } else {
            let head = self.tag_at(i).head_block;
            if head != 0 {
                self.page_add_free(head)?;
                self.tag_at_mut(i).head_block = 0;
                self.update = true;
            }
            self.version = (self.version + 1) & 0xffff;
            version = self.version as u16;
            next = self.next_avail;
        }
        let state = self.tag_at(i);
        let tag = &state.tag;
        let kind = flag::DEFAULT
            | if tag.for_expr.is_some() { flag::FOR_ITEM } else { 0 }
            | if tag.partial { flag::PARTIAL | flag::FOR_ITEM } else { 0 }
            | if self.lock_scheme == lock_scheme::CL53EXT { flag::EXTLOCK } else { 0 }
            | if tag.custom { flag::CUSTOM } else { 0 }
            | if tag.chg_only { flag::CHGONLY } else { 0 }
            | if tag.template { flag::TEMPLATE } else { 0 }
            | if tag.multi_key { flag::MULTIKEY } else { 0 }
            | if tag.sort_rec { flag::SORTRECNO } else { 0 }
            | if self.large { flag::LARGEFILE } else { 0 };
        let mut h = [0u8; BLOCK];
        put16(&mut h, H_TYPE, kind);
        put16(&mut h, H_VERSION, version);
        put32(&mut h, H_ROOT, tag.root);
        put32(&mut h, H_NEXT, next);
        let size = if self.update {
            put16(&mut h, H_ITEM_SIZE, tag.key_len + 8);
            put16(&mut h, H_KEY_SIZE, tag.key_len);
            put16(&mut h, H_KEY_DEC, tag.key_dec);
            put16(&mut h, H_MAX_ITEM, tag.max_keys);
            put16(&mut h, H_HALF_PAGE, tag.max_keys >> 1);
            h[H_UNIQUE] = u8::from(tag.unique);
            h[H_DESCEND] = u8::from(!tag.ascend);
            h[H_CUSTOM] = u8::from(tag.custom);
            let n = tag.key_expr.len().min(MAX_EXP);
            h[H_KEY_EXPR..H_KEY_EXPR + n].copy_from_slice(&tag.key_expr[..n]);
            if let Some(for_expr) = &tag.for_expr {
                let n = for_expr.len().min(MAX_EXP);
                h[H_FOR_EXPR..H_FOR_EXPR + n].copy_from_slice(&for_expr[..n]);
            }
            if tag.has_name {
                let name = tag.name.as_bytes();
                let n = name.len().min(MAX_TAGNAME);
                h[H_TAG_NAME..H_TAG_NAME + n].copy_from_slice(&name[..n]);
            }
            BLOCK
        } else {
            ROOT_HEAD
        };
        let at = self.offset(state.head_block);
        write_at(&self.file, &h[..size], at).map_err(|e| write_error(&e))?;
        let state = self.tag_at_mut(i);
        state.tag.signature = kind;
        state.hdr_changed = false;
        self.idx_changed = self.compound;
        Ok(())
    }

    /// `hb_ntxIndexHeaderSave()`: the header of a compound file.
    fn index_header_save(&mut self) -> NtxResult<()> {
        if self.compound {
            let size = if self.update { BLOCK } else { C_TAGS };
            self.version = self.version.wrapping_add(1);
            let kind = flag::COMPOUND | if self.large { flag::LARGEFILE } else { 0 };
            put16(&mut self.header[..], 0, kind);
            put16(&mut self.header[..], C_NTAGS, self.tags.len() as u16);
            put32(&mut self.header[..], C_VERSION, self.version);
            put32(&mut self.header[..], C_FREE, self.next_avail);
            put32(&mut self.header[..], C_FILESIZE, self.alloc);
            let header = self.header.clone();
            write_at(&self.file, &header[..size], 0).map_err(|e| write_error(&e))?;
        }
        self.idx_changed = false;
        self.update = false;
        Ok(())
    }

    /// `hb_ntxIndexHeaderRead()`: another program may have changed the
    /// file; then the kept pages are dropped.
    fn header_check(&mut self) -> NtxResult<()> {
        let mut h = [0u8; BLOCK];
        let n = read_at(&self.file, &mut h, 0).map_err(|e| read_error(&e))?;
        if n < BLOCK {
            return Err(NtxError::Read(0));
        }
        let kind = le16(&h, H_TYPE);
        if kind & flag::COMPOUND != 0 {
            let version = le32(&h, C_VERSION);
            let next = le32(&h, C_FREE);
            self.alloc = le32(&h, C_FILESIZE);
            self.header.copy_from_slice(&h);
            if version != self.version || next != self.next_avail || !self.compound {
                self.discard_buffers();
                self.version = version;
                self.next_avail = next;
                self.compound = true;
                for i in 0..self.tags.len() {
                    let name = self.tag_at(i).tag.name.as_bytes().to_vec();
                    let block = self.ctx_tag_find(&name);
                    let state = self.tag_at_mut(i);
                    state.head_block = block;
                    if block == 0 {
                        state.tag.root = 0;
                    }
                }
            }
        } else {
            if self.compound {
                return Err(NtxError::Corrupt);
            }
            let version = u32::from(le16(&h, H_VERSION));
            let root = le32(&h, H_ROOT);
            self.next_avail = le32(&h, H_NEXT);
            let differs = !self.tags.is_empty() && {
                let tag = &self.tag_at(0).tag;
                tag.signature != kind || tag.root != root
            };
            if version != self.version || differs {
                self.discard_buffers();
                self.version = version;
                if !self.tags.is_empty() {
                    let tag = &mut self.tag_at_mut(0).tag;
                    tag.root = root;
                    tag.signature = kind;
                    tag.update_flags();
                }
            }
        }
        Ok(())
    }

    /// `hb_ntxDiscardBuffers()`.
    fn discard_buffers(&mut self) {
        self.pages.clear();
        self.changed.clear();
        if self.compound {
            for i in 0..self.tags.len() {
                let state = self.tag_at_mut(i);
                state.tag.root = 0;
                state.stack.clear();
            }
        } else {
            self.alloc = 0;
            if !self.tags.is_empty() {
                self.tag_at_mut(0).stack.clear();
            }
        }
    }

    // ----- locks (`hb_ntxIndexLockRead()` and friends) -------------------------

    pub fn lock_read(&mut self) -> NtxResult<()> {
        if self.lock_read > 0 || self.lock_write > 0 || !self.shared {
            self.lock_read += 1;
            return Ok(());
        }
        let (pos, pool) = idx_lock_data(self.lock_scheme);
        let (at, len) = if pool != 0 {
            self.lock_pos = pool_random(pool);
            (pos + self.lock_pos, 1)
        } else {
            self.lock_pos = 0;
            (pos, 1)
        };
        if !flock::lock(&self.file, at, len, LockMode::SHARED_WAIT) {
            return Err(NtxError::Lock);
        }
        self.lock_read += 1;
        if let Err(error) = self.header_check() {
            self.lock_read -= 1;
            self.raw_unlock();
            return Err(error);
        }
        Ok(())
    }

    pub fn unlock_read(&mut self) {
        self.lock_read = self.lock_read.saturating_sub(1);
        if self.lock_read == 0 && self.lock_write == 0 && self.shared {
            self.raw_unlock();
        }
    }

    pub fn lock_write(&mut self) -> NtxResult<()> {
        self.lock_write_check(true)
    }

    /// `hb_ntxIndexLockWrite()`: `check` reads the header again (not for
    /// a file being built).
    pub fn lock_write_check(&mut self, check: bool) -> NtxResult<()> {
        if self.lock_write > 0 || !self.shared {
            self.lock_write += 1;
            return Ok(());
        }
        let (pos, pool) = idx_lock_data(self.lock_scheme);
        self.lock_pos = 0;
        if !flock::lock(&self.file, pos, pool + 1, LockMode::EXCLUSIVE_WAIT) {
            return Err(NtxError::Lock);
        }
        self.lock_write += 1;
        if !check {
            return Ok(());
        }
        if let Err(error) = self.header_check() {
            self.lock_write -= 1;
            self.raw_unlock();
            return Err(error);
        }
        Ok(())
    }

    pub fn unlock_write(&mut self) -> NtxResult<()> {
        let result = self.flush();
        self.lock_write = self.lock_write.saturating_sub(1);
        if self.lock_write == 0 && self.shared {
            self.raw_unlock();
        }
        result
    }

    /// `hb_ntxTagLockRead()`: the read lock and the root of the selected
    /// order.
    pub fn tag_lock_read(&mut self) -> NtxResult<()> {
        self.lock_read()?;
        if !self.tag_header_check() {
            self.unlock_read();
            return Err(NtxError::Corrupt);
        }
        Ok(())
    }

    /// `hb_ntxTagLockWrite()`.
    pub fn tag_lock_write(&mut self) -> NtxResult<()> {
        self.lock_write()?;
        if !self.tag_header_check() {
            let _ = self.unlock_write();
            return Err(NtxError::Corrupt);
        }
        Ok(())
    }

    fn raw_unlock(&mut self) {
        let (pos, pool) = idx_lock_data(self.lock_scheme);
        if self.lock_pos != 0 {
            flock::unlock(&self.file, pos + self.lock_pos, 1);
        } else {
            flock::unlock(&self.file, pos, pool + 1);
        }
    }

    // ----- walking the tree ----------------------------------------------------

    // ----- walking the tree ----------------------------------------------------

    fn page_key(&self, page: &Page, i: usize) -> Key {
        if i < page.keys {
            Key {
                key: page.key(i).to_vec(),
                rec: page.rec(i),
                page: page.num,
            }
        } else {
            Key {
                key: vec![0; usize::from(self.t.tag.key_len)],
                rec: 0,
                page: 0,
            }
        }
    }

    /// `hb_ntxPageTopMove()`.
    fn top_move(&mut self, mut num: u32) -> NtxResult<Page> {
        loop {
            let page = self.page_load(num)?;
            num = page.child(0);
            self.t.stack.push((page.num, 0));
            if num == 0 {
                return Ok(page);
            }
            if self.t.stack.len() > 64 {
                return Err(NtxError::Corrupt);
            }
        }
    }

    /// `hb_ntxPageBottomMove()`.
    fn bottom_move(&mut self, mut num: u32) -> NtxResult<Page> {
        loop {
            let page = self.page_load(num)?;
            num = page.child(page.keys);
            let ikey = if num != 0 || page.keys == 0 {
                page.keys
            } else {
                page.keys - 1
            };
            self.t.stack.push((page.num, ikey));
            if num == 0 {
                return Ok(page);
            }
            if self.t.stack.len() > 64 {
                return Err(NtxError::Corrupt);
            }
        }
    }

    /// `hb_ntxTagTopKey()`.
    pub fn top_key(&mut self) -> NtxResult<bool> {
        self.t.stack.clear();
        let page = self.top_move(0)?;
        self.t.cur = self.page_key(&page, 0);
        Ok(page.keys != 0)
    }

    /// `hb_ntxTagBottomKey()`.
    pub fn bottom_key(&mut self) -> NtxResult<bool> {
        self.t.stack.clear();
        let page = self.bottom_move(0)?;
        let ikey = self.t.stack.last().map_or(0, |s| s.1);
        self.t.cur = self.page_key(&page, ikey);
        Ok(page.keys != 0)
    }

    /// `hb_ntxTagNextKey()`.
    pub fn next_key(&mut self) -> NtxResult<bool> {
        let Some(&(num, ikey)) = self.t.stack.last() else {
            return Ok(false);
        };
        let mut level = self.t.stack.len() - 1;
        let mut page = self.page_load(num)?;
        let child = if ikey < page.keys { page.child(ikey + 1) } else { 0 };
        if child != 0 || ikey + 1 < page.keys {
            self.t.stack[level].1 += 1;
            if child != 0 {
                page = self.top_move(child)?;
            }
        } else {
            loop {
                if level == 0 {
                    return Ok(false);
                }
                level -= 1;
                page = self.page_load(self.t.stack[level].0)?;
                if self.t.stack[level].1 < page.keys {
                    break;
                }
            }
            self.t.stack.truncate(level + 1);
        }
        let ikey = self.t.stack.last().map_or(0, |s| s.1);
        self.t.cur = self.page_key(&page, ikey);
        Ok(true)
    }

    /// `hb_ntxTagPrevKey()`.
    pub fn prev_key(&mut self) -> NtxResult<bool> {
        let Some(&(num, ikey)) = self.t.stack.last() else {
            return Ok(false);
        };
        let mut level = self.t.stack.len() - 1;
        let mut page = self.page_load(num)?;
        let child = page.child(ikey);
        if child != 0 {
            page = self.bottom_move(child)?;
        } else if ikey > 0 {
            self.t.stack[level].1 -= 1;
        } else {
            loop {
                if level == 0 {
                    return Ok(false);
                }
                level -= 1;
                page = self.page_load(self.t.stack[level].0)?;
                if self.t.stack[level].1 > 0 {
                    self.t.stack[level].1 -= 1;
                    break;
                }
            }
            self.t.stack.truncate(level + 1);
        }
        let ikey = self.t.stack.last().map_or(0, |s| s.1);
        self.t.cur = self.page_key(&page, ikey);
        Ok(true)
    }

    /// `hb_ntxPageKeyFind()`: binary search in one page.
    fn page_key_find(&self, page: &Page, key: &[u8], next: bool, rec: u32, stop: &mut bool) -> usize {
        *stop = false;
        let (mut begin, mut end) = (0isize, page.keys as isize - 1);
        let mut last: Option<usize> = None;
        while begin <= end {
            let i = ((begin + end) >> 1) as usize;
            let mut k = self.compare(key, page.key(i), false);
            if k == 0 {
                if rec != 0 && self.t.tag.sort_rec {
                    let r = page.rec(i);
                    match rec.cmp(&r) {
                        Ordering::Less => k = -1,
                        Ordering::Greater => k = 1,
                        Ordering::Equal => {
                            *stop = true;
                            return i;
                        }
                    }
                }
            } else if !self.t.tag.ascend {
                k = -k;
            }
            if if next { k >= 0 } else { k > 0 } {
                begin = i as isize + 1;
            } else {
                if k == 0 && rec == 0 {
                    *stop = true;
                }
                last = Some(i);
                end = i as isize - 1;
            }
        }
        last.unwrap_or(page.keys)
    }

    /// `hb_ntxTagKeyFind()`: sets the page path to a key; `true` when an
    /// equal key (or the record's key) is found.
    fn key_find(&mut self, key: &[u8], mode: Find) -> NtxResult<bool> {
        let (next, prev, rec) = match mode {
            Find::Add(rec) => {
                if self.t.tag.sort_rec {
                    (false, false, rec)
                } else {
                    (true, false, 0)
                }
            }
            Find::Last => (true, true, 0),
            Find::Record(rec) => (false, false, rec),
            Find::Seek => (false, false, 0),
        };
        let mut stop = false;
        let mut out = false;
        self.t.stack.clear();
        let mut num = 0;
        let mut page;
        let mut ikey;
        loop {
            page = self.page_load(num)?;
            ikey = self.page_key_find(&page, key, next, rec, &mut stop);
            self.t.stack.push((page.num, ikey));
            if stop && rec != 0 && self.t.tag.sort_rec {
                break;
            }
            num = page.child(ikey);
            if num == 0 {
                break;
            }
            if self.t.stack.len() > 64 {
                return Err(NtxError::Corrupt);
            }
        }
        if rec != 0 && !self.t.tag.sort_rec {
            let mut i = ikey;
            while i < page.keys {
                if page.rec(i) == rec {
                    if let Some(top) = self.t.stack.last_mut() {
                        top.1 = i;
                    }
                    ikey = i;
                    break;
                }
                i += 1;
            }
        }
        self.t.cur = self.page_key(&page, ikey);
        if rec != 0 {
            if !self.t.tag.sort_rec {
                stop = true;
                while stop && rec != self.t.cur.rec {
                    if !self.next_key()? {
                        out = true;
                        stop = false;
                    } else {
                        stop = self.compare(key, &self.t.cur.key, false) == 0;
                    }
                }
            }
        } else if prev {
            if !self.prev_key()? {
                out = true;
                stop = false;
            } else {
                stop = self.compare(key, &self.t.cur.key, false) == 0;
            }
        } else if !next && !stop && self.t.cur.rec == 0 {
            if !self.next_key()? {
                out = true;
                stop = false;
            } else {
                stop = self.compare(key, &self.t.cur.key, false) == 0;
            }
        }
        self.t.tag_bof = out || self.t.cur.rec == 0;
        self.t.tag_eof = self.t.tag_bof;
        Ok(stop)
    }

    /// Positions on the key of a record; `true` when it is in the index.
    pub fn find_record(&mut self, key: &[u8], rec: u32) -> NtxResult<bool> {
        self.key_find(key, Find::Record(rec))?;
        Ok(self.t.cur.rec == rec && rec != 0)
    }

    /// Seeks a value; `len` is the significant length of `key` (a shorter
    /// character value matches a prefix). Returns whether an equal key was
    /// found; the position is the first key not below the value.
    pub fn seek(&mut self, key: &[u8], last: bool) -> NtxResult<bool> {
        self.key_find(key, if last { Find::Last } else { Find::Seek })
    }

    /// Whether the tree has a root page.
    pub fn has_root(&mut self) -> bool {
        self.tag_header_check()
    }

    /// Whether the page path is set.
    pub fn positioned(&self) -> bool {
        !self.t.stack.is_empty()
    }

    pub fn reset_position(&mut self) {
        self.t.stack.clear();
    }

    // ----- changing the tree ---------------------------------------------------

    /// `hb_ntxPageSplit()`: splits a full page while adding `key` at
    /// `pos`; returns the key that goes to the parent, with the new left
    /// page as its child.
    fn page_split(&mut self, page: &mut Page, key: &Key, pos: usize) -> NtxResult<Key> {
        let mut new = self.page_new(false)?;
        let item_len = self.t.tag.item_len();
        let keys = page.keys + 1;
        let mut half = keys >> 1;
        let mut j = 0;
        while new.keys < half {
            if new.keys == pos {
                let n = new.keys;
                new.set_child(n, key.page);
                new.set_rec(n, key.rec);
                new.set_key(n, &key.key);
            } else {
                let item = page.item_bytes(j);
                let n = new.keys;
                new.set_item(n, &item);
                j += 1;
            }
            new.keys += 1;
        }
        let mut up = Key::default();
        if half == pos {
            up.rec = key.rec;
            up.key = key.key.clone();
            let n = new.keys;
            new.set_child(n, key.page);
        } else {
            up.rec = page.rec(j);
            up.key = page.key(j).to_vec();
            let n = new.keys;
            let child = page.child(j);
            new.set_child(n, child);
            j += 1;
        }
        up.page = new.num;
        let _ = item_len;
        let mut i = 0;
        loop {
            half += 1;
            if half >= keys {
                break;
            }
            if half == pos {
                page.set_child(i, key.page);
                page.set_rec(i, key.rec);
                page.set_key(i, &key.key);
            } else {
                let u = page.off(j);
                let o = page.off(i);
                page.set_off(j, o);
                page.set_off(i, u);
                j += 1;
            }
            i += 1;
        }
        let right = page.child(page.keys);
        let n = page.keys;
        page.set_child(n, 0);
        page.set_child(i, right);
        page.keys = i;
        self.store(new);
        Ok(up)
    }

    /// `hb_ntxPageJoin()`.
    fn page_join(&mut self, base: &mut Page, pos: usize, first: &mut Page, last: &mut Page) {
        let n = first.keys;
        first.set_rec(n, base.rec(pos));
        let k = base.key(pos).to_vec();
        first.set_key(n, &k);
        first.keys += 1;
        base.key_del(pos);
        base.set_child(pos, first.num);
        for i in 0..last.keys {
            let item = last.item_bytes(i);
            let n = first.keys;
            first.set_item(n, &item);
            first.keys += 1;
        }
        let n = first.keys;
        first.set_child(n, last.child(last.keys));
        last.keys = 0;
        self.page_free(last);
    }

    /// `hb_ntxBalancePages()`.
    fn balance_pages(&self, base: &mut Page, pos: usize, first: &mut Page, last: &mut Page) {
        let mv = ((first.keys + last.keys + 1) >> 1) as isize - first.keys as isize;
        if mv == 0 {
            return;
        }
        if mv > 0 {
            let n = first.keys;
            first.set_rec(n, base.rec(pos));
            let k = base.key(pos).to_vec();
            first.set_key(n, &k);
            first.keys += 1;
            let mut i = 0;
            let mut m = mv;
            loop {
                m -= 1;
                if m == 0 {
                    break;
                }
                let item = last.item_bytes(i);
                let n = first.keys;
                first.set_item(n, &item);
                first.keys += 1;
                i += 1;
            }
            base.set_rec(pos, last.rec(i));
            let k = last.key(i).to_vec();
            base.set_key(pos, &k);
            let n = first.keys;
            first.set_child(n, last.child(i));
            i += 1;
            last.keys -= i;
            for j in 0..=last.keys {
                let a = last.off(j);
                let b = last.off(j + i);
                last.set_off(j, b);
                last.set_off(j + i, a);
            }
        } else {
            let shift = (-mv) as usize;
            let mut j = last.keys as isize;
            while j >= 0 {
                let ju = j as usize;
                let a = last.off(ju + shift);
                let b = last.off(ju);
                last.set_off(ju + shift, b);
                last.set_off(ju, a);
                j -= 1;
            }
            let mut i = shift as isize - 1;
            let iu = i as usize;
            last.set_rec(iu, base.rec(pos));
            let k = base.key(pos).to_vec();
            last.set_key(iu, &k);
            last.set_child(iu, first.child(first.keys));
            loop {
                i -= 1;
                if i < 0 {
                    break;
                }
                first.keys -= 1;
                let item = first.item_bytes(first.keys);
                last.set_item(i as usize, &item);
            }
            last.keys += shift;
            first.keys -= 1;
            base.set_rec(pos, first.rec(first.keys));
            let k = first.key(first.keys).to_vec();
            base.set_key(pos, &k);
        }
    }

    /// `hb_ntxTagKeyAdd()`: `false` when the key is not added (a unique
    /// order that has it already).
    pub fn key_add(&mut self, key: &[u8], rec: u32) -> NtxResult<bool> {
        let mut bottom = false;
        if self.t.tag.unique {
            if self.key_find(key, Find::Seek)? {
                return Ok(false);
            }
            bottom = true;
        } else if self.key_find(key, Find::Add(rec))? {
            if self.t.tag.multi_key {
                bottom = true;
            } else {
                return Ok(false);
            }
        }
        if bottom {
            if let Some(&(num, ikey)) = self.t.stack.last() {
                let page = self.page_load(num)?;
                let child = page.child(ikey);
                if child != 0 {
                    let leaf = self.bottom_move(child)?;
                    if let Some(top) = self.t.stack.last_mut() {
                        if top.1 < leaf.keys {
                            top.1 += 1;
                        }
                    }
                }
            }
        }
        let path = std::mem::take(&mut self.t.stack);
        self.t.cur = Key {
            key: key.to_vec(),
            rec,
            page: 0,
        };
        let mut pending = Some(Key {
            key: key.to_vec(),
            rec,
            page: 0,
        });
        let max_keys = usize::from(self.t.tag.max_keys);
        let mut level = path.len();
        while level > 0 {
            level -= 1;
            let Some(item) = pending.take() else {
                break;
            };
            let (num, ikey) = path[level];
            let mut page = self.page_load(num)?;
            if page.keys < max_keys {
                page.key_add(ikey, item.page, item.rec, &item.key);
                self.store(page);
                break;
            }
            if level > 0 {
                // HB_NTX_STRONG_BALANCE: share the keys with a neighbour
                // before splitting.
                let (base_num, base_key) = path[level - 1];
                let mut base = self.page_load(base_num)?;
                let (mut first_i, mut last_i) = (base_key, base_key);
                if last_i < base.keys && base.child(last_i + 1) != 0 {
                    last_i += 1;
                } else if first_i > 0 && base.child(first_i - 1) != 0 {
                    first_i -= 1;
                }
                if first_i != last_i {
                    let (mut first, mut last, pos) = if first_i == base_key {
                        let last = self.page_load(base.child(last_i))?;
                        (page.clone(), last, ikey)
                    } else {
                        let first = self.page_load(base.child(first_i))?;
                        let pos = first.keys + ikey + 1;
                        (first, page.clone(), pos)
                    };
                    if first.keys + last.keys <= (max_keys - 1) << 1 {
                        self.balance_pages(&mut base, first_i, &mut first, &mut last);
                        if first.keys >= pos {
                            first.key_add(pos, item.page, item.rec, &item.key);
                        } else {
                            last.key_add(pos - first.keys - 1, item.page, item.rec, &item.key);
                        }
                        self.store(first);
                        self.store(last);
                        self.store(base);
                        return Ok(true);
                    }
                }
            }
            let up = self.page_split(&mut page, &item, ikey)?;
            self.store(page);
            pending = Some(up);
        }
        if let Some(item) = pending {
            let mut page = self.page_new(false)?;
            page.key_add(0, item.page, item.rec, &item.key);
            page.set_child(1, self.t.tag.root);
            self.t.tag.root = page.num;
            self.t.hdr_changed = true;
            self.store(page);
        }
        Ok(true)
    }

    /// `hb_ntxTagKeyDel()`: `false` when the record's key is not found.
    pub fn key_del(&mut self, key: &[u8], rec: u32) -> NtxResult<bool> {
        if !self.find_record(key, rec)? {
            return Ok(false);
        }
        let Some(&(num, ikey)) = self.t.stack.last() else {
            return Ok(false);
        };
        let mut page = self.page_load(num)?;
        let child = page.child(ikey);
        if child != 0 {
            // An inner key is replaced by its predecessor from a leaf.
            let mut leaf = self.bottom_move(child)?;
            let last = leaf.keys - 1;
            page.set_rec(ikey, leaf.rec(last));
            let k = leaf.key(last).to_vec();
            page.set_key(ikey, &k);
            leaf.key_del(last);
            self.store(page);
            self.store(leaf);
        } else {
            page.key_del(ikey);
            self.store(page);
        }
        let path = std::mem::take(&mut self.t.stack);
        let max_keys = usize::from(self.t.tag.max_keys);
        let mut level = path.len() - 1;
        while level > 0 {
            let page = self.page_load(path[level].0)?;
            if page.keys >= max_keys >> 1 {
                break;
            }
            let (base_num, base_key) = path[level - 1];
            let mut base = self.page_load(base_num)?;
            let (first_i, mut first, mut last) = if base_key < base.keys {
                let last = self.page_load(base.child(base_key + 1))?;
                (base_key, page, last)
            } else if base_key > 0 {
                let first = self.page_load(base.child(base_key - 1))?;
                (base_key - 1, first, page)
            } else {
                break;
            };
            if first.keys + last.keys < max_keys {
                self.page_join(&mut base, first_i, &mut first, &mut last);
                self.store(last);
            } else {
                self.balance_pages(&mut base, first_i, &mut first, &mut last);
                self.store(last);
            }
            self.store(first);
            self.store(base);
            level -= 1;
        }
        let mut root = self.page_load(0)?;
        if root.keys == 0 && root.child(0) != 0 {
            self.t.tag.root = root.child(0);
            self.page_free(&mut root);
            self.store(root);
            self.t.hdr_changed = true;
        }
        self.t.cur = Key::default();
        Ok(true)
    }

    // ----- building ------------------------------------------------------------

    // ----- building ------------------------------------------------------------

    /// Sorts keys in the order of the index: by key, equal keys by record.
    pub fn sort_keys(&self, keys: &mut [(Vec<u8>, u32)]) {
        keys.sort_by(|a, b| {
            let mut k = self.compare(&a.0, &b.0, true);
            if !self.t.tag.ascend {
                k = -k;
            }
            k.cmp(&0).then(a.1.cmp(&b.1))
        });
    }

    /// Builds the tree of the selected order from all its keys
    /// (`hb_ntxSortOut()`): pages are filled from the left and get their
    /// numbers when full, as Clipper writes them. Duplicates are left out
    /// in a unique order.
    pub fn build(&mut self, mut keys: Vec<(Vec<u8>, u32)>) -> NtxResult<()> {
        self.sort_keys(&mut keys);
        let max_keys = usize::from(self.t.tag.max_keys);
        let mut levels: Vec<Page> = Vec::new();
        let mut prev: Option<Vec<u8>> = None;
        for (key, rec) in keys {
            if self.t.tag.unique {
                if prev
                    .as_ref()
                    .is_some_and(|p| self.compare(p, &key, true) == 0)
                {
                    continue;
                }
                prev = Some(key.clone());
            }
            // `hb_ntxSortAddNodeKey()`.
            let mut child = 0;
            let mut level = 0;
            loop {
                if level == levels.len() {
                    let page = self.page_new(true)?;
                    levels.push(page);
                    break;
                }
                if levels[level].keys < max_keys {
                    break;
                }
                let fresh = self.page_new(true)?;
                let mut full = std::mem::replace(&mut levels[level], fresh);
                let n = full.keys;
                full.set_child(n, child);
                child = self.store(full);
                level += 1;
            }
            let page = &mut levels[level];
            let n = page.keys;
            page.set_key(n, &key);
            page.set_rec(n, rec);
            page.set_child(n, child);
            page.keys += 1;
            if self.changed.len() > 512 {
                self.write_pages()?;
            }
        }
        if levels.is_empty() {
            levels.push(self.page_new(true)?);
        }
        let n = levels[0].keys;
        levels[0].set_child(n, 0);
        let half = max_keys >> 1;
        let mut balance = false;
        let mut level = 0;
        let mut levels = levels.into_iter().map(Some).collect::<Vec<_>>();
        while let Some(page) = levels[level].take() {
            let keys = page.keys;
            let num = self.store(page);
            if level + 1 == levels.len() {
                self.t.tag.root = num;
                break;
            }
            if let Some(upper) = levels[level + 1].as_mut() {
                let n = upper.keys;
                upper.set_child(n, num);
            }
            if keys < half {
                balance = true;
            }
            level += 1;
        }
        self.t.hdr_changed = true;
        if balance {
            // Fill the short rightmost pages from their left neighbours.
            let mut num = self.t.tag.root;
            while num != 0 {
                let mut base = self.page_load(num)?;
                num = base.child(base.keys);
                if num != 0 && base.keys > 0 {
                    let mut last = self.page_load(num)?;
                    if last.keys < half {
                        let pos = base.keys - 1;
                        let mut first = self.page_load(base.child(pos))?;
                        self.balance_pages(&mut base, pos, &mut first, &mut last);
                        self.store(first);
                        self.store(last);
                        self.store(base);
                    }
                }
            }
        }
        self.t.stack.clear();
        Ok(())
    }

    /// The header of the selected order is written at the next flush,
    /// with `full` as a whole.
    pub fn mark_header_changed(&mut self, full: bool) {
        self.t.hdr_changed = true;
        if full {
            self.update = true;
        }
    }

    /// Whether changes wait to be written.
    pub fn dirty(&self) -> bool {
        self.idx_changed
            || !self.changed.is_empty()
            || (0..self.tags.len()).any(|i| self.tag_at(i).hdr_changed)
    }

    // ----- counting ----------------------------------------------------------------

    /// Keys in a page and all pages below it (`hb_ntxPageCountKeys()`).
    fn page_count_keys(&mut self, num: u32, depth: usize) -> NtxResult<u32> {
        if depth > 64 {
            return Err(NtxError::Corrupt);
        }
        let page = self.page_load(num)?;
        let mut count = page.keys as u32;
        for i in 0..=page.keys {
            let child = page.child(i);
            if child != 0 {
                count += self.page_count_keys(child, depth + 1)?;
            }
        }
        Ok(count)
    }

    /// `hb_ntxTagCountRelKeyPos()`: the place of the page path between 0
    /// and 1.
    pub fn count_rel_key_pos(&mut self) -> NtxResult<f64> {
        let mut pos = 1.0;
        let depth = self.t.stack.len();
        for level in (0..depth).rev() {
            let (num, ikey) = self.t.stack[level];
            let page = self.page_load(num)?;
            let mut keys = page.keys;
            if page.child(page.keys) != 0 {
                keys += 1;
            } else if level == depth - 1 {
                pos = 0.5;
            }
            if keys != 0 {
                pos = (pos + ikey as f64) / keys as f64;
            }
        }
        if self.t.tag.reversed() {
            pos = 1.0 - pos;
        }
        Ok(pos)
    }

    /// `hb_ntxTagGoToRelKeyPos()`.
    pub fn go_to_rel_key_pos(&mut self, mut pos: f64) -> NtxResult<()> {
        if self.t.tag.reversed() {
            pos = 1.0 - pos;
        }
        self.t.stack.clear();
        let mut num = 0;
        let mut page;
        let mut ikey;
        loop {
            page = self.page_load(num)?;
            if page.keys == 0 {
                ikey = 0;
            } else {
                let mut keys = page.keys;
                if page.child(page.keys) != 0 {
                    keys += 1;
                }
                ikey = (pos * keys as f64) as usize;
                if ikey >= keys {
                    ikey = keys - 1;
                }
                pos = (pos * keys as f64 - ikey as f64).clamp(0.0, 1.0);
            }
            self.t.stack.push((page.num, ikey));
            num = page.child(ikey);
            if num == 0 {
                break;
            }
            if self.t.stack.len() > 64 {
                return Err(NtxError::Corrupt);
            }
        }
        self.t.cur = self.page_key(&page, ikey);
        if pos > 0.75 {
            self.next_key()?;
        } else if pos < 0.25 {
            self.prev_key()?;
        }
        Ok(())
    }
}

impl TagTree for NtxIndex {
    fn st(&self) -> &TagState {
        &self.t
    }

    fn st_mut(&mut self) -> &mut TagState {
        &mut self.t
    }

    fn is_shared(&self) -> bool {
        self.shared
    }

    fn compare(&self, a: &[u8], b: &[u8], exact: bool) -> i32 {
        NtxIndex::compare(self, a, b, exact)
    }

    fn find_key(&mut self, key: &[u8], last: bool) -> IdxResult<bool> {
        self.key_find(key, if last { Find::Last } else { Find::Seek })
    }

    fn top_key(&mut self) -> IdxResult<bool> {
        NtxIndex::top_key(self)
    }

    fn bottom_key(&mut self) -> IdxResult<bool> {
        NtxIndex::bottom_key(self)
    }

    fn next_key(&mut self) -> IdxResult<bool> {
        NtxIndex::next_key(self)
    }

    fn prev_key(&mut self) -> IdxResult<bool> {
        NtxIndex::prev_key(self)
    }

    fn count_all_keys(&mut self) -> IdxResult<u32> {
        let root = self.root()?;
        self.page_count_keys(root, 0)
    }

    /// The position in the page path (`hb_ntxOrdKeyNo()` without a scope).
    fn raw_key_no(&mut self) -> IdxResult<u32> {
        let back = self.t.tag.reversed();
        let path = self.t.stack.clone();
        let mut count = 0;
        let mut first = true;
        for &(num, ikey) in path.iter().rev() {
            let page = self.page_load(num)?;
            if back {
                count += (page.keys - ikey.min(page.keys)) as u32;
                for i in ikey + 1..=page.keys {
                    let child = page.child(i);
                    if child != 0 {
                        count += self.page_count_keys(child, 0)?;
                    }
                }
            } else {
                let upto = ikey + usize::from(first);
                count += upto as u32;
                for i in 0..upto.min(page.keys + 1) {
                    let child = page.child(i);
                    if child != 0 {
                        count += self.page_count_keys(child, 0)?;
                    }
                }
            }
            first = false;
        }
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn index(key_len: u16, unique: bool, ascend: bool) -> (NtxIndex, tempdir::Dir) {
        let dir = tempdir::Dir::new();
        let path = dir.path.join("t.ntx");
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(&path)
            .unwrap();
        let tag = Tag::new("T", false, b"KEY", None, b'C', key_len, 0, ascend, unique);
        let cp = rharbour_runtime::codepage::find("EN").unwrap();
        let mut idx = NtxIndex::new(
            file,
            b"t.ntx".to_vec(),
            path,
            false,
            false,
            cp,
            lock_scheme::CLIP,
        );
        idx.lock_write().unwrap();
        idx.add_tag(tag).unwrap();
        (idx, dir)
    }

    mod tempdir {
        pub struct Dir {
            pub path: std::path::PathBuf,
        }
        impl Dir {
            pub fn new() -> Dir {
                use std::sync::atomic::{AtomicU32, Ordering};
                static N: AtomicU32 = AtomicU32::new(0);
                let path = std::env::temp_dir().join(format!(
                    "rh_ntx_{}_{}",
                    std::process::id(),
                    N.fetch_add(1, Ordering::Relaxed)
                ));
                std::fs::create_dir_all(&path).unwrap();
                Dir { path }
            }
        }
        impl Drop for Dir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.path);
            }
        }
    }

    fn key(n: u32, len: usize) -> Vec<u8> {
        let mut k = format!("{:0w$}", n % 1000, w = 3).into_bytes();
        k.resize(len, b' ');
        k
    }

    fn collect(idx: &mut NtxIndex) -> Vec<(Vec<u8>, u32)> {
        let mut out = Vec::new();
        if idx.top_key().unwrap() {
            out.push((idx.t.cur.key.clone(), idx.t.cur.rec));
            while idx.next_key().unwrap() {
                out.push((idx.t.cur.key.clone(), idx.t.cur.rec));
            }
        }
        out
    }

    fn collect_back(idx: &mut NtxIndex) -> Vec<(Vec<u8>, u32)> {
        let mut out = Vec::new();
        if idx.bottom_key().unwrap() {
            out.push((idx.t.cur.key.clone(), idx.t.cur.rec));
            while idx.prev_key().unwrap() {
                out.push((idx.t.cur.key.clone(), idx.t.cur.rec));
            }
        }
        out.reverse();
        out
    }

    /// Checks the tree shape: key order, page fill and equal leaf depth.
    fn check(idx: &mut NtxIndex) {
        fn walk(idx: &mut NtxIndex, num: u32, depth: usize, leaf: &mut Option<usize>, root: bool) {
            let page = idx.page_load(num).unwrap();
            let max = usize::from(idx.t.tag.max_keys);
            assert!(page.keys <= max);
            if !root {
                assert!(page.keys >= 1, "empty non-root page");
            }
            for i in 0..=page.keys {
                let c = page.child(i);
                if c == 0 {
                    if let Some(d) = leaf {
                        assert_eq!(*d, depth, "leaves at different depths");
                    } else {
                        *leaf = Some(depth);
                    }
                    assert!(
                        (0..=page.keys).all(|j| page.child(j) == 0),
                        "mixed leaf/inner page"
                    );
                    break;
                }
                walk(idx, c, depth + 1, leaf, false);
            }
        }
        let root = idx.t.tag.root;
        let mut leaf = None;
        walk(idx, root, 0, &mut leaf, true);
    }

    fn model_list(model: &BTreeSet<(Vec<u8>, u32)>, ascend: bool) -> Vec<(Vec<u8>, u32)> {
        let mut v: Vec<_> = model.iter().cloned().collect();
        if !ascend {
            v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        }
        v
    }

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
    }

    fn random_run(key_len: u16, ascend: bool, seed: u64, ops: usize) {
        let (mut idx, _dir) = index(key_len, false, ascend);
        idx.build(Vec::new()).unwrap();
        let mut model = BTreeSet::new();
        let mut rng = Rng(seed);
        let mut recs: Vec<(Vec<u8>, u32)> = Vec::new();
        for step in 0..ops {
            let r = rng.next();
            if r % 3 != 0 || recs.is_empty() {
                let rec = step as u32 + 1;
                let k = key((r >> 8) as u32 % 300, usize::from(key_len));
                assert!(idx.key_add(&k, rec).unwrap());
                model.insert((k.clone(), rec));
                recs.push((k, rec));
            } else {
                let i = (r >> 8) as usize % recs.len();
                let (k, rec) = recs.swap_remove(i);
                assert!(idx.key_del(&k, rec).unwrap(), "delete {rec}");
                model.remove(&(k, rec));
            }
            if step % 97 == 0 {
                check(&mut idx);
                assert_eq!(collect(&mut idx), model_list(&model, ascend));
            }
        }
        check(&mut idx);
        let want = model_list(&model, ascend);
        assert_eq!(collect(&mut idx), want);
        assert_eq!(collect_back(&mut idx), want);
        // Through the file again.
        idx.flush().unwrap();
        idx.pages.clear();
        assert_eq!(collect(&mut idx), want);
        // Delete everything.
        for (k, rec) in recs {
            assert!(idx.key_del(&k, rec).unwrap());
        }
        check(&mut idx);
        assert!(collect(&mut idx).is_empty());
    }

    #[test]
    fn random_insert_delete_small_keys() {
        random_run(10, true, 0x1234_5678, 3000);
    }

    #[test]
    fn random_insert_delete_long_keys() {
        random_run(200, true, 0x9e37_79b9, 1500);
    }

    #[test]
    fn random_insert_delete_descending() {
        random_run(20, false, 0xdead_beef, 2000);
    }

    #[test]
    fn bulk_build_matches_sorted_input() {
        for n in [0usize, 1, 5, 47, 48, 49, 50, 100, 1000, 5000] {
            for key_len in [10u16, 100] {
                let (mut idx, _dir) = index(key_len, false, true);
                let mut keys: Vec<_> = (0..n)
                    .map(|i| (key((i * 7919 % 1000) as u32, usize::from(key_len)), i as u32 + 1))
                    .collect();
                idx.build(keys.clone()).unwrap();
                check(&mut idx);
                keys.sort();
                assert_eq!(collect(&mut idx), keys, "n={n} len={key_len}");
                assert_eq!(collect_back(&mut idx), keys);
                // Later changes keep the tree valid.
                for (i, (k, rec)) in keys.iter().enumerate().step_by(3) {
                    assert!(idx.key_del(k, *rec).unwrap(), "{i}");
                }
                check(&mut idx);
            }
        }
    }

    #[test]
    fn seek_and_unique() {
        let (mut idx, _dir) = index(5, true, true);
        let keys: Vec<_> = [b"BBB  ", b"AAA  ", b"BBB  ", b"CCC  "]
            .iter()
            .enumerate()
            .map(|(i, k)| (k.to_vec(), i as u32 + 1))
            .collect();
        idx.build(keys).unwrap();
        assert_eq!(idx.key_count(false).unwrap(), 3);
        assert!(!idx.key_add(b"AAA  ", 9).unwrap());
        assert!(idx.key_add(b"ABC  ", 9).unwrap());
        assert!(idx.seek(b"B", false).unwrap());
        assert_eq!(idx.t.cur.rec, 1);
        assert!(!idx.seek(b"BC", false).unwrap());
        assert_eq!(idx.t.cur.key, b"CCC  ");
        assert!(!idx.seek(b"D", false).unwrap());
        assert!(idx.t.tag_eof);
    }

    #[test]
    fn seek_last_and_record() {
        let (mut idx, _dir) = index(3, false, true);
        let keys: Vec<_> = (1..=200u32).map(|r| (key(r % 7, 3), r)).collect();
        idx.build(keys).unwrap();
        assert!(idx.seek(&key(3, 3), true).unwrap());
        assert_eq!(idx.t.cur.rec, 199);
        assert!(idx.seek(&key(3, 3), false).unwrap());
        assert_eq!(idx.t.cur.rec, 3);
        let all = collect(&mut idx);
        let pos = all.iter().position(|e| e.1 == 117).unwrap() as u32 + 1;
        assert!(idx.find_record(&key(5, 3), 117).unwrap());
        assert_eq!(idx.key_no(false).unwrap(), pos);
    }

    #[test]
    fn header_round_trip() {
        let (mut idx, dir) = index(12, false, false);
        idx.t.tag.for_expr = Some(b"X > 1".to_vec());
        idx.build((1..=300).map(|r| (key(r, 12), r)).collect())
            .unwrap();
        idx.flush().unwrap();
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(dir.path.join("t.ntx"))
            .unwrap();
        let cp = rharbour_runtime::codepage::find("EN").unwrap();
        let mut again = NtxIndex::load(
            file,
            b"t.ntx".to_vec(),
            dir.path.join("t.ntx"),
            "T",
            false,
            false,
            cp,
            0,
        )
        .unwrap();
        assert_eq!(again.t.tag.key_expr, b"KEY");
        assert_eq!(again.t.tag.for_expr.as_deref(), Some(&b"X > 1"[..]));
        assert!(!again.t.tag.ascend);
        assert_eq!(again.t.tag.key_len, 12);
        assert_eq!(again.key_count(false).unwrap(), 300);
        check(&mut again);
    }

    fn open_again(dir: &tempdir::Dir) -> NtxIndex {
        let path = dir.path.join("t.ntx");
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
            .unwrap();
        let cp = rharbour_runtime::codepage::find("EN").unwrap();
        let mut idx = NtxIndex::new(file, b"t.ntx".to_vec(), path, false, false, cp, 0);
        idx.load_tags("T").unwrap();
        idx
    }

    #[test]
    fn compound_tags() {
        let (mut idx, dir) = index(6, false, true);
        idx.build((1..=500).map(|r| (key(r, 6), r)).collect())
            .unwrap();
        assert!(!idx.is_compound());
        for (name, len, n) in [("SECOND", 20u16, 300u32), ("THIRD", 4, 50)] {
            let tag = Tag::new(
                name,
                true,
                name.as_bytes(),
                None,
                b'C',
                len,
                0,
                false,
                false,
            );
            let i = idx.add_tag(tag).unwrap();
            assert!(idx.is_compound());
            idx.select(i);
            idx.build((1..=n).map(|r| (key(r * 7, usize::from(len)), r)).collect())
                .unwrap();
        }
        idx.unlock_write().unwrap();
        drop(idx);
        let mut again = open_again(&dir);
        assert!(again.is_compound());
        assert_eq!(again.tag_count(), 3);
        let names: Vec<_> = (0..3).map(|i| again.tag_at(i).tag.name.clone()).collect();
        assert_eq!(names, ["T", "SECOND", "THIRD"]);
        for (i, n) in [(0usize, 500u32), (1, 300), (2, 50)] {
            again.select(i);
            assert_eq!(again.key_count(false).unwrap(), n, "tag {i}");
            check(&mut again);
        }
        again.select(1);
        assert!(!again.t.tag.ascend);
        let all = collect(&mut again);
        assert!(all.windows(2).all(|w| w[0].0 >= w[1].0));
        // Drop the middle order and change the others.
        again.lock_write().unwrap();
        again.destroy_tag(1).unwrap();
        again.select(1);
        assert_eq!(again.t.tag.name, "THIRD");
        assert!(again.key_add(&key(999, 4), 900).unwrap());
        again.select(0);
        assert!(again.key_del(&key(1, 6), 1).unwrap());
        again.unlock_write().unwrap();
        drop(again);
        let mut third = open_again(&dir);
        assert_eq!(third.tag_count(), 2);
        third.select(1);
        assert_eq!(third.key_count(false).unwrap(), 51);
        check(&mut third);
        third.select(0);
        assert_eq!(third.key_count(false).unwrap(), 499);
        check(&mut third);
        // Replacing an order keeps the others.
        third.lock_write().unwrap();
        let tag = Tag::new("T", true, b"KEY", None, b'C', 6, 0, true, true);
        let i = third.add_tag(tag).unwrap();
        assert_eq!(i, 0);
        third
            .build((1..=10).map(|r| (key(r % 3, 6), r)).collect())
            .unwrap();
        third.unlock_write().unwrap();
        drop(third);
        let mut fourth = open_again(&dir);
        fourth.select(0);
        assert_eq!(fourth.key_count(false).unwrap(), 3);
        fourth.select(1);
        assert_eq!(fourth.key_count(false).unwrap(), 51);
    }

    #[test]
    fn scopes_count_and_position() {
        let (mut idx, _dir) = index(3, false, true);
        idx.build((1..=100).map(|r| (key(r, 3), r)).collect())
            .unwrap();
        let (low, high) = (key(20, 3), key(29, 3));
        idx.set_scope(0, low.clone(), 3, Value::Nil);
        idx.set_scope(1, high.clone(), 3, Value::Nil);
        assert_eq!(idx.key_count(false).unwrap(), 10);
        idx.tag_go_top().unwrap();
        assert_eq!(idx.t.cur.rec, 20);
        idx.tag_go_bottom().unwrap();
        assert_eq!(idx.t.cur.rec, 29);
        idx.tag_skip_next().unwrap();
        assert!(idx.t.tag_eof);
        idx.tag_go_bottom().unwrap();
        assert_eq!(idx.key_no(false).unwrap(), 10);
        // Counting moved before the scope: the next key is its first.
        idx.tag_skip_next().unwrap();
        assert_eq!(idx.t.cur.rec, 20);
        // A prefix scope.
        idx.set_scope(0, b"05".to_vec(), 2, Value::Nil);
        idx.set_scope(1, b"05".to_vec(), 2, Value::Nil);
        assert_eq!(idx.key_count(false).unwrap(), 10);
        idx.tag_go_bottom().unwrap();
        assert_eq!(idx.t.cur.key, b"059");
        // Descending at run time swaps the ends.
        idx.clear_scope(0);
        idx.clear_scope(1);
        idx.t.tag.usr_descend = true;
        idx.set_scope(0, key(60, 3), 3, Value::Nil);
        idx.set_scope(1, key(55, 3), 3, Value::Nil);
        idx.tag_go_top().unwrap();
        assert_eq!(idx.t.cur.rec, 60);
        assert_eq!(idx.key_count(false).unwrap(), 6);
        idx.clear_scope(0);
        idx.clear_scope(1);
        idx.t.tag.usr_descend = false;
        // Relative positions.
        idx.go_to_rel_key_pos(0.5).unwrap();
        let pos = idx.count_rel_key_pos().unwrap();
        assert!((pos - 0.5).abs() < 0.05, "{pos}");
        let rec = idx.t.cur.rec;
        assert!((45..=56).contains(&rec), "{rec}");
    }
}
