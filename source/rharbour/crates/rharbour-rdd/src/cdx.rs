//! CDX index files (FoxPro compound index as written by DBFCDX).
//!
//! The layout follows `hbrddcdx.h` and `dbfcdx1.c` of xHarbour: a file of
//! 512 byte pages. The structural (compound) tag at offset 0 lists the
//! tags of the file: its keys are the tag names and its record numbers
//! the offsets of the tag headers. Every tag is a B+ tree: the leaves hold
//! all keys in ascending order (key, then record) in a compressed form,
//! the interior pages hold the last key of each child page. Descending
//! orders are walked backwards; the keys are stored the same way.
//!
//! The code is written anew from the description of the format; the tree
//! is kept valid for other programs, its page split points may differ
//! from xHarbour's.

use crate::dbf::{read_at, write_at};
use crate::ntx::{idx_lock_data, tag_name_eq, Key, NtxError, Tag, TagState, MAX_TAGNAME};
use crate::tagtree::{IdxResult, TagTree};
use rharbour_runtime::codepage::Codepage;
use rharbour_runtime::flock::{self, LockMode};
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io;
use std::rc::Rc;
use std::path::PathBuf;

/// Page size (`CDX_PAGELEN`).
pub const PAGE: usize = 512;
/// Decoded pages kept in memory; few in the tests, so that they also meet
/// pages that have left it.
const NODE_CACHE: usize = if cfg!(test) { 8 } else { 4096 };
/// Tag header size (`CDX_HEADERLEN`).
pub const HEADER: usize = 1024;
/// The longest key (`CDX_MAXKEY`).
pub const MAX_KEY: usize = 240;
/// Room for the key and FOR expressions together (`CDX_HEADEREXPLEN`).
pub const EXP_POOL: usize = HEADER - PAGE;
/// Interior page key space (`CDX_INT_FREESPACE`).
const INT_FREE: usize = PAGE - 12;
/// Leaf page key space (`CDX_EXT_FREESPACE`).
const EXT_FREE: usize = PAGE - 24;
/// No page (`CDX_DUMMYNODE`).
const NONE: u32 = 0xFFFF_FFFF;
/// Deepest tree walked before the file counts as broken.
const MAX_DEPTH: usize = 64;

/// Page kinds (`CDX_NODE_*`).
mod node {
    pub const ROOT: u16 = 1;
    pub const LEAF: u16 = 2;
}

/// Tag options of the header (`CDX_TYPE_*`).
pub mod opt {
    pub const UNIQUE: u8 = 0x01;
    pub const TEMPORARY: u8 = 0x02;
    pub const CUSTOM: u8 = 0x04;
    pub const FORFILTER: u8 = 0x08;
    pub const COMPACT: u8 = 0x20;
    pub const COMPOUND: u8 = 0x40;
    pub const STRUCTURE: u8 = 0x80;
}

// Tag header fields (`CDXTAGHEADER`).
const T_ROOT: usize = 0;
const T_FREE: usize = 4;
const T_VERSION: usize = 8;
const T_KEY_SIZE: usize = 12;
const T_OPT: usize = 14;
const T_SIG: usize = 15;
const T_IGNORE_CASE: usize = 499;
const T_DESCEND: usize = 502;
const T_FOR_POS: usize = 504;
const T_FOR_LEN: usize = 506;
const T_KEY_POS: usize = 508;
const T_KEY_LEN: usize = 510;
const T_POOL: usize = 512;

fn le16(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn le32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn be32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn put16(b: &mut [u8], at: usize, v: u16) {
    b[at..at + 2].copy_from_slice(&v.to_le_bytes());
}

fn put32(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn put_be32(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_be_bytes());
}

fn read_error(e: &io::Error) -> NtxError {
    NtxError::Read(rharbour_runtime::fs::dos_error(e))
}

fn write_error(e: &io::Error) -> NtxError {
    NtxError::Write(rharbour_runtime::fs::dos_error(e))
}

/// `HB_DBL2ORD`: a number as 8 bytes that sort like the number.
pub fn dbl_key(d: f64) -> [u8; 8] {
    let d = if d == 0.0 { 0.0 } else { d };
    let mut b = d.to_be_bytes();
    if d >= 0.0 {
        b[0] ^= 0x80;
    } else {
        for x in b.iter_mut() {
            *x ^= 0xFF;
        }
    }
    b
}

/// `HB_ORD2DBL`.
pub fn key_dbl(k: &[u8]) -> f64 {
    let mut b = [0u8; 8];
    let n = k.len().min(8);
    b[..n].copy_from_slice(&k[..n]);
    if b[0] & 0x80 != 0 {
        b[0] ^= 0x80;
    } else {
        for x in b.iter_mut() {
            *x ^= 0xFF;
        }
    }
    f64::from_be_bytes(b)
}

/// Bits needed for a number up to `len` (the loop of
/// `hb_cdxPageLeafInitSpace()`).
fn bits_for(mut len: usize) -> u8 {
    let mut bits = 0;
    while len != 0 {
        bits += 1;
        len >>= 1;
    }
    bits
}

/// One page of a tag tree, decoded.
#[derive(Clone, Debug)]
struct Node {
    num: u32,
    attr: u16,
    left: u32,
    right: u32,
    keys: Vec<Vec<u8>>,
    recs: Vec<u32>,
    /// Child pages of an interior page.
    childs: Vec<u32>,
}

impl Node {
    fn new(num: u32, attr: u16) -> Node {
        Node {
            num,
            attr,
            left: NONE,
            right: NONE,
            keys: Vec::new(),
            recs: Vec::new(),
            childs: Vec::new(),
        }
    }

    fn leaf(&self) -> bool {
        self.attr & node::LEAF != 0
    }

    fn len(&self) -> usize {
        self.keys.len()
    }
}

/// How the keys of a leaf are packed (`ReqByte`, `RNBits`…).
struct LeafLayout {
    req: usize,
    rn_bits: u8,
    bits: u8,
    free: usize,
}

/// Duplicate and trailing counts of the keys of a leaf.
fn leaf_counts(keys: &[Vec<u8>], trail: u8) -> Vec<(usize, usize)> {
    let mut out = Vec::with_capacity(keys.len());
    for (i, key) in keys.iter().enumerate() {
        let len = key.len();
        let trl = key.iter().rev().take_while(|&&c| c == trail).count();
        let dup = if i == 0 {
            0
        } else {
            let prev = &keys[i - 1];
            let common = key.iter().zip(prev.iter()).take_while(|(a, b)| a == b).count();
            common.min(len - trl)
        };
        out.push((dup, trl));
    }
    out
}

/// The packing of a leaf, `None` when the keys do not fit
/// (`hb_cdxPageCalcLeafSpace()`).
fn leaf_layout(keys: &[Vec<u8>], recs: &[u32], key_len: usize, trail: u8) -> Option<LeafLayout> {
    let bits = bits_for(key_len);
    let mut req = 3usize;
    let mut rn_bits = 24u32.saturating_sub(2 * u32::from(bits));
    let max_rec = recs.iter().copied().max().unwrap_or(0);
    while rn_bits < 32 && u64::from(max_rec) > (1u64 << rn_bits) - 1 {
        req += 1;
        rn_bits += 8;
    }
    let counts = leaf_counts(keys, trail);
    let mut used = 0usize;
    for &(dup, trl) in &counts {
        used += req + key_len - dup - trl;
    }
    (used <= EXT_FREE).then(|| LeafLayout {
        req,
        rn_bits: rn_bits as u8,
        bits,
        free: EXT_FREE - used,
    })
}

/// `hb_cdxPageLeafDecode()`.
fn leaf_decode(buf: &[u8], count: usize, key_len: usize, trail: u8) -> NtxResultLeaf {
    let rn_mask = le32(buf, 14);
    let dc_mask = usize::from(buf[18]);
    let tc_mask = usize::from(buf[19]);
    let dc_bits = u32::from(buf[21]);
    let tc_bits = u32::from(buf[22]);
    let req = usize::from(buf[23]);
    if !(3..=6).contains(&req) || dc_bits + tc_bits > 16 || count * req > EXT_FREE {
        return Err(NtxError::Corrupt);
    }
    let pool = &buf[24..24 + EXT_FREE];
    let shift = 16 - tc_bits - dc_bits;
    let mut keys: Vec<Vec<u8>> = Vec::with_capacity(count);
    let mut recs = Vec::with_capacity(count);
    let mut end = EXT_FREE;
    for i in 0..count {
        let at = i * req;
        let mut raw = [0u8; 4];
        let n = req.min(4);
        raw[..n].copy_from_slice(&pool[at..at + n]);
        recs.push(u32::from_le_bytes(raw) & rn_mask);
        let bits = usize::from(le16(pool, at + req - 2)) >> shift;
        let dup = if i == 0 { 0 } else { bits & dc_mask };
        let trl = (bits >> dc_bits) & tc_mask;
        if dup + trl > key_len {
            return Err(NtxError::Corrupt);
        }
        let new = key_len - dup - trl;
        if new > end || end - new < (i + 1) * req {
            return Err(NtxError::Corrupt);
        }
        let mut key = Vec::with_capacity(key_len);
        if dup > 0 {
            key.extend_from_slice(&keys[i - 1][..dup]);
        }
        end -= new;
        key.extend_from_slice(&pool[end..end + new]);
        key.resize(key_len, trail);
        keys.push(key);
    }
    Ok((keys, recs))
}

type NtxResultLeaf = Result<(Vec<Vec<u8>>, Vec<u32>), NtxError>;

/// `hb_cdxPageLeafEncode()` with the page header fields.
fn leaf_encode(buf: &mut [u8], keys: &[Vec<u8>], recs: &[u32], key_len: usize, trail: u8) -> bool {
    let Some(layout) = leaf_layout(keys, recs, key_len, trail) else {
        return false;
    };
    let bits = u32::from(layout.bits);
    let rn_mask: u32 = if layout.rn_bits >= 32 { u32::MAX } else { (1u32 << layout.rn_bits) - 1 };
    let mask = ((1u32 << bits) - 1) as u8;
    put16(buf, 12, layout.free as u16);
    put32(buf, 14, rn_mask);
    buf[18] = mask;
    buf[19] = mask;
    buf[20] = layout.rn_bits;
    buf[21] = layout.bits;
    buf[22] = layout.bits;
    buf[23] = layout.req as u8;
    let pool = &mut buf[24..24 + EXT_FREE];
    pool.fill(0);
    let counts = leaf_counts(keys, trail);
    let shift = 16 - 2 * bits;
    let mut end = EXT_FREE;
    for (i, key) in keys.iter().enumerate() {
        let (dup, trl) = counts[i];
        let at = i * layout.req;
        let flags = (((trl as u32) << bits) | dup as u32) << shift;
        let mut rec = u64::from(recs[i]);
        for j in 0..layout.req {
            let mut b = (rec & 0xff) as u8;
            if j == layout.req - 2 {
                b |= (flags & 0xff) as u8;
            } else if j == layout.req - 1 {
                b |= ((flags >> 8) & 0xff) as u8;
            }
            pool[at + j] = b;
            rec >>= 8;
        }
        let new = key_len - dup - trl;
        end -= new;
        pool[end..end + new].copy_from_slice(&key[dup..dup + new]);
    }
    true
}

/// An open CDX file with its tags (`CDXINDEX`).
pub struct CdxIndex {
    pub file: File,
    /// File name as opened, with the extension (`szFileName`).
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
    /// The structural index of the table (named after it).
    pub production: bool,
    /// The selected tag.
    pub t: TagState,
    tags: Vec<TagState>,
    active: usize,
    /// The structural tag that lists the tags (`pCompound`).
    structure: TagState,
    /// `structure` is the one in `t` now.
    in_structure: bool,
    /// Head of the free page list (`freePage`).
    free_page: u32,
    /// The update counter at offset 8 (`ulVersion`).
    version: u32,
    /// Next page at the end of the file; `None` until known
    /// (`nextAvail`).
    next_avail: Option<u32>,
    /// Freed pages waiting to be written with their link.
    freed: Vec<(u32, u32)>,
    /// Decoded pages; the walks share them, a change takes one out.
    nodes: HashMap<u32, Rc<Node>>,
    /// Encoded pages waiting to be written.
    changed: BTreeMap<u32, Box<[u8; PAGE]>>,
    /// The file was written (`fChanged`).
    file_changed: bool,
    lock_read: u32,
    lock_write: u32,
    lock_pos: u64,
}

/// A new tag description for the structural tag.
fn structure_tag(name: &str) -> TagState {
    let mut tag = Tag::new(name, true, b"", None, b'C', MAX_TAGNAME as u16, 0, true, false);
    tag.cdx = true;
    tag.max_keys = (INT_FREE / (MAX_TAGNAME + 8)) as u16;
    TagState {
        tag,
        ..TagState::default()
    }
}

/// Reads a tag header (`hb_cdxTagLoad()`); the expressions are compiled by
/// the caller.
fn tag_load(h: &[u8], name: &str, file_size: u64) -> IdxResult<Tag> {
    let root = le32(h, T_ROOT);
    let key_len = usize::from(le16(h, T_KEY_SIZE));
    let for_pos = usize::from(le16(h, T_FOR_POS));
    let mut for_len = usize::from(le16(h, T_FOR_LEN));
    let key_pos = usize::from(le16(h, T_KEY_POS));
    let mut key_len_e = usize::from(le16(h, T_KEY_LEN));
    let pool = &h[T_POOL..T_POOL + EXP_POOL];
    if root == 0
        || root as usize % PAGE != 0
        || u64::from(root) >= file_size
        || key_len > MAX_KEY
        || key_len == 0
        || for_pos + for_len > EXP_POOL
        || key_pos + key_len_e > EXP_POOL
    {
        return Err(NtxError::Corrupt);
    }
    if key_len_e == 0 {
        key_len_e = if for_pos >= key_pos { for_pos } else { EXP_POOL } - key_pos;
    }
    if for_len == 0 {
        for_len = if for_pos <= key_pos { key_pos } else { EXP_POOL } - for_pos;
    }
    let trim = |b: &[u8]| -> Vec<u8> {
        let end = b.iter().position(|c| *c == 0).unwrap_or(b.len());
        let mut v = b[..end].to_vec();
        while v.last() == Some(&b' ') {
            v.pop();
        }
        while v.first() == Some(&b' ') {
            v.remove(0);
        }
        v
    };
    let key_expr = trim(&pool[key_pos..key_pos + key_len_e]);
    let for_expr = (pool.get(for_pos).is_some_and(|c| *c != 0))
        .then(|| trim(&pool[for_pos..for_pos + for_len]))
        .filter(|f| !f.is_empty());
    let opts = h[T_OPT];
    let descend = le16(h, T_DESCEND) != 0;
    let mut tag = Tag::new(
        name,
        true,
        &key_expr,
        for_expr.as_deref(),
        0,
        key_len as u16,
        0,
        true,
        opts & opt::UNIQUE != 0,
    );
    tag.cdx = true;
    tag.usr_descend = descend;
    tag.cdx_descend = descend;
    tag.temporary = opts & opt::TEMPORARY != 0;
    tag.custom = opts & opt::CUSTOM != 0;
    tag.partial = tag.temporary || tag.custom;
    tag.template = tag.custom;
    tag.multi_key = tag.custom;
    tag.ignore_case = h[T_SIG] == 1 && h[T_IGNORE_CASE] == 1;
    tag.root = root;
    tag.max_keys = (INT_FREE / (key_len + 8)) as u16;
    tag.signature = u16::from(opts);
    Ok(tag)
}

impl CdxIndex {
    /// An index without tags (`hb_cdxIndexNew()`).
    pub fn new(
        file: File,
        file_name: Vec<u8>,
        path: PathBuf,
        shared: bool,
        readonly: bool,
        codepage: &'static Codepage,
        lock_scheme: u8,
    ) -> CdxIndex {
        CdxIndex {
            file,
            file_name,
            path,
            shared,
            readonly,
            codepage,
            lock_scheme,
            temporary: false,
            production: false,
            t: TagState::default(),
            tags: Vec::new(),
            active: 0,
            structure: structure_tag(""),
            in_structure: false,
            free_page: 0,
            version: 0,
            next_avail: None,
            freed: Vec::new(),
            nodes: HashMap::new(),
            changed: BTreeMap::new(),
            file_changed: false,
            lock_read: 0,
            lock_write: 0,
            lock_pos: 0,
        }
    }

    /// `hb_cdxIndexLoad()`: reads the structural tag and the tags it
    /// lists, in the order of their headers in the file. `name` is the
    /// name of the structural tag (the file's base name).
    pub fn load_tags(&mut self, name: &str) -> IdxResult<()> {
        let size = self.file.metadata().map_err(|e| read_error(&e))?.len();
        if size <= HEADER as u64 {
            return Err(NtxError::Corrupt);
        }
        self.lock_read()?;
        let result = self.load_tags_locked(name, size);
        self.unlock_read();
        result
    }

    fn load_tags_locked(&mut self, name: &str, size: u64) -> IdxResult<()> {
        let mut h = [0u8; HEADER];
        self.read_page(0, &mut h)?;
        let mut stag = tag_load(&h, name, size)?;
        stag.key_type = b'C';
        stag.key_len = MAX_TAGNAME as u16;
        stag.max_keys = (INT_FREE / (MAX_TAGNAME + 8)) as u16;
        stag.usr_descend = false;
        stag.unique = false;
        self.structure = TagState {
            tag: stag,
            ..TagState::default()
        };
        self.structure.head_block = 0;
        self.free_page = le32(&h, T_FREE);
        self.version = u32::from_be_bytes([h[T_VERSION], h[T_VERSION + 1], h[T_VERSION + 2], h[T_VERSION + 3]]);
        let mut list = Vec::new();
        self.enter_structure();
        let walk = (|| -> IdxResult<()> {
            self.top_key_raw()?;
            while self.t.cur.rec != 0 {
                let mut tag_name = self.t.cur.key.clone();
                while tag_name.last() == Some(&b' ') {
                    tag_name.pop();
                }
                list.push((String::from_utf8_lossy(&tag_name).into_owned(), self.t.cur.rec));
                if !self.next_key_raw()? {
                    break;
                }
            }
            Ok(())
        })();
        self.leave_structure();
        walk?;
        list.sort_by_key(|(_, block)| *block);
        for (tag_name, block) in list {
            if block as usize % PAGE != 0 || u64::from(block) >= size {
                return Err(NtxError::Corrupt);
            }
            let mut th = [0u8; HEADER];
            self.read_page(block, &mut th)?;
            let tag = tag_load(&th, &tag_name, size)?;
            let mut state = TagState {
                tag,
                ..TagState::default()
            };
            state.head_block = block;
            self.push_tag(state);
        }
        self.select(0);
        Ok(())
    }

    /// The locking scheme the header demands: none for CDX.
    pub fn header_lock_scheme(&self) -> Option<u8> {
        None
    }

    /// A CDX file always lists its tags.
    pub fn is_compound(&self) -> bool {
        true
    }

    pub fn is_large(&self) -> bool {
        false
    }

    /// The update counter of the file (`ulVersion`).
    pub fn version(&self) -> u32 {
        self.version
    }

    pub fn read_locked(&self) -> bool {
        self.lock_read > 0
    }

    pub fn write_locked(&self) -> bool {
        self.lock_write > 0
    }

    /// The name of the structural tag.
    pub fn structure_name(&self) -> &str {
        &self.structure.tag.name
    }

    // ----- the list of tags ----------------------------------------------------

    pub fn tag_count(&self) -> usize {
        self.tags.len()
    }

    pub fn active(&self) -> usize {
        self.active
    }

    pub fn tag_at(&self, i: usize) -> &TagState {
        if i == self.active && !self.in_structure {
            &self.t
        } else {
            &self.tags[i]
        }
    }

    pub fn tag_at_mut(&mut self, i: usize) -> &mut TagState {
        if i == self.active && !self.in_structure {
            &mut self.t
        } else {
            &mut self.tags[i]
        }
    }

    pub fn select(&mut self, i: usize) {
        if i != self.active && i < self.tags.len() {
            self.park();
            self.unpark(i);
        }
    }

    fn park(&mut self) {
        if !self.tags.is_empty() {
            std::mem::swap(&mut self.t, &mut self.tags[self.active]);
        }
    }

    fn unpark(&mut self, i: usize) {
        if self.tags.is_empty() {
            self.active = 0;
        } else {
            self.active = i.min(self.tags.len() - 1);
            std::mem::swap(&mut self.t, &mut self.tags[self.active]);
        }
    }

    fn push_tag(&mut self, state: TagState) -> usize {
        self.park();
        self.tags.push(state);
        let i = self.tags.len() - 1;
        self.unpark(i);
        i
    }

    /// Works on the structural tag: it goes into `t`.
    fn enter_structure(&mut self) {
        self.park();
        std::mem::swap(&mut self.t, &mut self.structure);
        self.in_structure = true;
    }

    fn leave_structure(&mut self) {
        std::mem::swap(&mut self.t, &mut self.structure);
        self.in_structure = false;
        let i = self.active;
        self.unpark(i);
    }

    pub fn find_tag_by_name(&self, name: &[u8]) -> Option<usize> {
        (0..self.tags.len()).find(|&i| tag_name_eq(self.tag_at(i).tag.name.as_bytes(), name))
    }

    /// CDX has no small limit of tags.
    pub fn can_add_tag(&self, _name: &[u8]) -> bool {
        true
    }

    /// The key of a tag name in the structural tag.
    fn name_key(name: &str) -> Vec<u8> {
        let mut key: Vec<u8> = name.bytes().take(MAX_TAGNAME).map(|c| c.to_ascii_uppercase()).collect();
        key.resize(MAX_TAGNAME, b' ');
        key
    }

    /// Starts a new file: the structural tag named `name` and no tags
    /// (`hb_cdxIndexCreateStruct()` after the file was truncated). The
    /// index must be locked for writing.
    pub fn create_structure(&mut self, name: &str) -> IdxResult<()> {
        self.file.set_len(0).map_err(|e| write_error(&e))?;
        self.nodes.clear();
        self.changed.clear();
        self.freed.clear();
        self.free_page = 0;
        self.next_avail = Some(0);
        self.version = 0;
        self.file_changed = true;
        self.park();
        self.tags.clear();
        self.unpark(0);
        self.t = TagState::default();
        let upper: String = name.chars().take(MAX_TAGNAME).collect::<String>().to_ascii_uppercase();
        self.structure = structure_tag(&upper);
        let block = self.alloc_header()?;
        self.structure.head_block = block;
        self.enter_structure();
        let result = self.new_root();
        self.t.hdr_changed = true;
        self.leave_structure();
        result
    }

    /// Adds a new tag or replaces the one with its name
    /// (`hb_cdxIndexAddTag()`); the new tag is selected and the caller
    /// builds it. The index must be locked for writing.
    pub fn add_tag(&mut self, mut tag: Tag) -> IdxResult<usize> {
        tag.cdx = true;
        tag.ascend = true;
        tag.name = tag.name.chars().take(MAX_TAGNAME).collect::<String>().to_ascii_uppercase();
        tag.max_keys = (INT_FREE / (usize::from(tag.key_len) + 8)) as u16;
        if let Some(i) = self.find_tag_by_name(tag.name.as_bytes()) {
            self.destroy_tag(i)?;
        }
        let block = self.alloc_header()?;
        let name = tag.name.clone();
        let mut state = TagState {
            tag,
            ..TagState::default()
        };
        state.head_block = block;
        state.hdr_changed = true;
        let i = self.push_tag(state);
        self.new_root()?;
        self.enter_structure();
        let result = self.key_add_raw(&Self::name_key(&name), block);
        self.leave_structure();
        result?;
        self.file_changed = true;
        Ok(i)
    }

    /// Drops tag `i` from the file and the list (`hb_cdxIndexDelTag()`).
    /// The pages are freed only when the file is not shared.
    pub fn destroy_tag(&mut self, i: usize) -> IdxResult<()> {
        self.select(i);
        let name = self.t.tag.name.clone();
        let block = self.t.head_block;
        self.enter_structure();
        let result = self.key_del_raw(&Self::name_key(&name), block);
        self.leave_structure();
        let removed = result?;
        if removed && !self.shared {
            if self.tag_header_check() {
                let root = self.t.tag.root;
                self.free_tree(root, 0)?;
            }
            self.free_block(block);
            self.free_block(block + PAGE as u32);
        }
        self.t.hdr_changed = false;
        self.park();
        self.tags.remove(i);
        self.unpark(0);
        self.file_changed = true;
        Ok(())
    }

    // ----- comparing keys ------------------------------------------------------

    /// `hb_cdxValCompare()`: `a` may be a shorter value.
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

    /// Key and record order of the tree.
    fn compare_rec(&self, a: &[u8], ar: u32, b: &[u8], br: u32) -> i32 {
        match self.compare(a, b, true) {
            0 => match ar.cmp(&br) {
                Ordering::Less => -1,
                Ordering::Equal => 0,
                Ordering::Greater => 1,
            },
            k => k,
        }
    }

    /// The first of `len` sorted keys for which `past` holds, `len` when
    /// there is none. The keys are bisected; a collation with digraphs or
    /// with bytes outside of its alphabet does not order the beginnings of
    /// keys like the whole keys, so there every key is asked.
    fn first_index(&self, len: usize, past: impl Fn(usize) -> bool) -> usize {
        if self.t.tag.key_type == b'C' && !self.codepage.orders_prefixes() {
            return (0..len).find(|&i| past(i)).unwrap_or(len);
        }
        let (mut low, mut high) = (0, len);
        while low < high {
            let middle = (low + high) / 2;
            if past(middle) {
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        low
    }

    fn trail(&self) -> u8 {
        if self.t.tag.key_type == b'C' {
            b' '
        } else {
            0
        }
    }

    // ----- pages -----------------------------------------------------------------

    fn read_page(&mut self, at: u32, buf: &mut [u8]) -> IdxResult<()> {
        let n = read_at(&self.file, buf, u64::from(at)).map_err(|e| read_error(&e))?;
        if n < buf.len() {
            return Err(NtxError::Corrupt);
        }
        Ok(())
    }

    fn write_page(&mut self, at: u32, buf: &[u8]) -> IdxResult<()> {
        write_at(&self.file, buf, u64::from(at)).map_err(|e| write_error(&e))?;
        self.file_changed = true;
        Ok(())
    }

    /// `hb_cdxTagOpen()`: the root of the selected tag from its header
    /// when not known.
    pub fn tag_header_check(&mut self) -> bool {
        if self.t.tag.root == 0 || self.t.tag.root == NONE {
            let mut h = [0u8; 4];
            let at = u64::from(self.t.head_block);
            if read_at(&self.file, &mut h, at).is_ok_and(|n| n == 4) {
                self.t.tag.root = le32(&h, 0);
            }
        }
        self.t.tag.root != 0 && self.t.tag.root != NONE
    }

    fn root(&mut self) -> IdxResult<u32> {
        if self.tag_header_check() {
            Ok(self.t.tag.root)
        } else {
            Err(NtxError::Corrupt)
        }
    }

    /// `hb_cdxPageLoad()`: page 0 stands for the root.
    fn node(&mut self, num: u32) -> IdxResult<Rc<Node>> {
        let num = if num == 0 { self.root()? } else { num };
        if let Some(n) = self.nodes.get(&num) {
            return Ok(Rc::clone(n));
        }
        if num == NONE || num as usize % PAGE != 0 {
            return Err(NtxError::Corrupt);
        }
        let mut buf = [0u8; PAGE];
        self.read_page(num, &mut buf)?;
        let attr = le16(&buf, 0);
        let count = usize::from(le16(&buf, 2));
        let key_len = usize::from(self.t.tag.key_len);
        let mut n = Node::new(num, attr);
        n.left = le32(&buf, 4);
        n.right = le32(&buf, 8);
        if attr & node::LEAF != 0 {
            let trail = self.trail();
            let (keys, recs) = leaf_decode(&buf, count, key_len, trail)?;
            n.keys = keys;
            n.recs = recs;
        } else {
            let item = key_len + 8;
            if count * item > INT_FREE || count == 0 {
                return Err(NtxError::Corrupt);
            }
            for i in 0..count {
                let at = 12 + i * item;
                n.keys.push(buf[at..at + key_len].to_vec());
                n.recs.push(be32(&buf, at + key_len));
                n.childs.push(be32(&buf, at + key_len + 4));
            }
        }
        if self.nodes.len() > NODE_CACHE {
            // A changed page is not in the file yet.
            let changed = &self.changed;
            self.nodes.retain(|n, _| changed.contains_key(n));
        }
        let n = Rc::new(n);
        self.nodes.insert(num, Rc::clone(&n));
        Ok(n)
    }

    /// A page to change; [`CdxIndex::store`] puts it back.
    fn node_mut(&mut self, num: u32) -> IdxResult<Node> {
        Ok(Rc::unwrap_or_clone(self.node(num)?))
    }

    /// Keeps a changed page for the next flush; it is encoded now, with
    /// the key length of the tag it belongs to.
    fn store(&mut self, n: Node) -> IdxResult<()> {
        let buf = self.encode(&n)?;
        self.changed.insert(n.num, Box::new(buf));
        self.nodes.insert(n.num, Rc::new(n));
        Ok(())
    }

    /// Encodes a page (`hb_cdxPageStore()`).
    fn encode(&self, n: &Node) -> IdxResult<[u8; PAGE]> {
        let mut buf = [0u8; PAGE];
        put16(&mut buf, 0, n.attr);
        put16(&mut buf, 2, n.len() as u16);
        put32(&mut buf, 4, n.left);
        put32(&mut buf, 8, n.right);
        let key_len = usize::from(self.t.tag.key_len);
        if n.leaf() {
            if !leaf_encode(&mut buf, &n.keys, &n.recs, key_len, self.trail()) {
                return Err(NtxError::Corrupt);
            }
        } else {
            let item = key_len + 8;
            for i in 0..n.len() {
                let at = 12 + i * item;
                buf[at..at + key_len].copy_from_slice(&n.keys[i][..key_len]);
                put_be32(&mut buf, at + key_len, n.recs[i]);
                put_be32(&mut buf, at + key_len + 4, n.childs[i]);
            }
        }
        Ok(buf)
    }

    /// Writes the changed pages.
    fn write_nodes(&mut self) -> IdxResult<()> {
        let changed = std::mem::take(&mut self.changed);
        for (num, buf) in changed {
            self.write_page(num, &buf[..])?;
        }
        Ok(())
    }

    /// The end of the file, where new pages go.
    fn end_of_file(&mut self) -> IdxResult<u32> {
        if let Some(at) = self.next_avail {
            return Ok(at);
        }
        let size = self.file.metadata().map_err(|e| read_error(&e))?.len();
        let size = size.div_ceil(PAGE as u64) * PAGE as u64;
        Ok(size as u32)
    }

    /// `hb_cdxIndexGetAvailPage()` for a tree page.
    fn alloc_page(&mut self) -> IdxResult<u32> {
        if self.free_page != 0 && self.free_page != NONE {
            let page = self.free_page;
            if let Some(k) = self.freed.iter().position(|(p, _)| *p == page) {
                self.free_page = self.freed.remove(k).1;
            } else {
                let mut b = [0u8; 4];
                self.read_page(page, &mut b)?;
                self.free_page = le32(&b, 0);
            }
            self.file_changed = true;
            return Ok(page);
        }
        let at = self.end_of_file()?;
        self.next_avail = Some(at + PAGE as u32);
        Ok(at)
    }

    /// `hb_cdxIndexGetAvailPage()` for a tag header: two new zeroed pages
    /// at the end.
    fn alloc_header(&mut self) -> IdxResult<u32> {
        let at = self.end_of_file()?;
        self.next_avail = Some(at + HEADER as u32);
        self.write_page(at, &[0u8; HEADER])?;
        Ok(at)
    }

    /// `hb_cdxIndexPutAvailPage()`.
    fn free_block(&mut self, page: u32) {
        if page == 0 || page == NONE {
            return;
        }
        self.nodes.remove(&page);
        self.changed.remove(&page);
        self.freed.push((page, self.free_page));
        self.free_page = page;
        self.file_changed = true;
    }

    /// Frees all pages of a tree.
    fn free_tree(&mut self, num: u32, depth: usize) -> IdxResult<()> {
        if depth > MAX_DEPTH {
            return Err(NtxError::Corrupt);
        }
        let n = self.node(num)?;
        if !n.leaf() {
            for &c in &n.childs {
                self.free_tree(c, depth + 1)?;
            }
        }
        self.free_block(n.num);
        Ok(())
    }

    /// An empty root leaf for the selected tag.
    fn new_root(&mut self) -> IdxResult<()> {
        let num = self.alloc_page()?;
        let n = Node::new(num, node::ROOT | node::LEAF);
        self.store(n)?;
        self.t.tag.root = num;
        self.t.hdr_changed = true;
        self.t.stack.clear();
        Ok(())
    }

    /// `hb_cdxTagHeaderStore()`.
    fn header_store(&mut self, state_is_structure: bool) -> IdxResult<()> {
        let st = &self.t;
        let tag = &st.tag;
        let mut h = [0u8; HEADER];
        put32(&mut h, T_ROOT, tag.root);
        put16(&mut h, T_KEY_SIZE, tag.key_len);
        let mut opts = opt::COMPACT | opt::COMPOUND;
        if state_is_structure {
            opts |= opt::STRUCTURE;
        }
        if tag.unique {
            opts |= opt::UNIQUE;
        }
        if tag.for_expr.is_some() {
            opts |= opt::FORFILTER;
        }
        if tag.temporary {
            opts |= opt::TEMPORARY;
        }
        if tag.custom {
            opts |= opt::CUSTOM;
        }
        h[T_OPT] = opts;
        h[T_SIG] = 1;
        if tag.cdx_descend {
            put16(&mut h, T_DESCEND, 1);
        }
        if tag.ignore_case {
            h[T_IGNORE_CASE] = 1;
        }
        let key = &tag.key_expr;
        let for_expr: &[u8] = tag.for_expr.as_deref().unwrap_or(b"");
        if key.len() + for_expr.len() <= EXP_POOL - 2 {
            put16(&mut h, T_KEY_POS, 0);
            put16(&mut h, T_KEY_LEN, key.len() as u16 + 1);
            put16(&mut h, T_FOR_POS, key.len() as u16 + 1);
            put16(&mut h, T_FOR_LEN, for_expr.len() as u16 + 1);
            h[T_POOL..T_POOL + key.len()].copy_from_slice(key);
            let at = T_POOL + key.len() + 1;
            h[at..at + for_expr.len()].copy_from_slice(for_expr);
        }
        if st.head_block == 0 {
            put32(&mut h, T_FREE, self.free_page);
            h[T_VERSION..T_VERSION + 4].copy_from_slice(&self.version.to_be_bytes());
        }
        let block = st.head_block;
        self.write_page(block, &h)?;
        self.t.hdr_changed = false;
        Ok(())
    }

    /// Writes the freed pages with their links.
    fn write_freed(&mut self) -> IdxResult<()> {
        let freed = std::mem::take(&mut self.freed);
        for (page, next) in freed {
            let mut buf = [0u8; PAGE];
            put32(&mut buf, 0, next);
            self.write_page(page, &buf)?;
        }
        Ok(())
    }

    /// Writes changed pages and headers (`hb_cdxIndexFlushBuffers()`).
    pub fn flush(&mut self) -> IdxResult<()> {
        let mut result = self.write_nodes();
        if result.is_ok() && self.t.hdr_changed && !self.tags.is_empty() {
            result = self.header_store(false);
        }
        for i in 0..self.tags.len() {
            if result.is_err() || i == self.active || !self.tags[i].hdr_changed {
                continue;
            }
            let keep = self.active;
            self.select(i);
            result = self.header_store(false);
            self.select(keep);
        }
        if result.is_ok() && self.structure.hdr_changed {
            self.enter_structure();
            result = self.header_store(true);
            self.leave_structure();
        }
        result?;
        self.write_freed()
    }

    /// Whether changes wait to be written.
    pub fn dirty(&self) -> bool {
        !self.changed.is_empty()
            || !self.freed.is_empty()
            || self.structure.hdr_changed
            || (0..self.tags.len()).any(|i| self.tag_at(i).hdr_changed)
    }

    pub fn mark_header_changed(&mut self, _full: bool) {
        self.t.hdr_changed = true;
    }

    /// Before the tags are built again (`hb_cdxIndexReindex()`): the file
    /// is emptied, the tags keep their descriptions and get new headers.
    pub fn reindex_start(&mut self) -> IdxResult<()> {
        let name = self.structure.tag.name.clone();
        let keep: Vec<TagState> = {
            self.park();
            let tags = std::mem::take(&mut self.tags);
            self.unpark(0);
            tags
        };
        self.create_structure(&name)?;
        for mut state in keep {
            let block = self.alloc_header()?;
            state.head_block = block;
            state.hdr_changed = true;
            state.tag.root = 0;
            state.key_count = 0;
            state.stack.clear();
            let name = state.tag.name.clone();
            let i = self.push_tag(state);
            self.select(i);
            self.new_root()?;
            self.enter_structure();
            let result = self.key_add_raw(&Self::name_key(&name), block);
            self.leave_structure();
            result?;
        }
        self.select(0);
        Ok(())
    }

    /// Truncation of the whole file (`ZAP`): the tags are emptied.
    pub fn trunc(&mut self) -> IdxResult<()> {
        self.reindex_start()
    }

    // ----- locks ---------------------------------------------------------------

    /// `hb_cdxIndexCheckVersion()`: buffers are dropped when another
    /// program changed the file.
    fn check_version(&mut self) -> IdxResult<()> {
        let mut b = [0u8; 8];
        let n = read_at(&self.file, &mut b, 4).map_err(|e| read_error(&e))?;
        if n < 8 {
            if self.lock_write > 0 && self.file.metadata().is_ok_and(|m| m.len() == 0) {
                b = [0; 8];
            } else {
                return Err(NtxError::Corrupt);
            }
        }
        let free = le32(&b, 0);
        let version = u32::from_be_bytes([b[4], b[5], b[6], b[7]]);
        if self.shared && (version != self.version || free != self.free_page) {
            self.next_avail = None;
            self.version = version;
            self.free_page = free;
            self.discard();
        }
        Ok(())
    }

    /// `hb_cdxIndexDiscardBuffers()`.
    fn discard(&mut self) {
        self.nodes.clear();
        self.changed.clear();
        self.t.tag.root = 0;
        self.t.stack.clear();
        for st in self.tags.iter_mut() {
            st.tag.root = 0;
            st.stack.clear();
        }
        self.structure.tag.root = 0;
        self.structure.stack.clear();
    }

    pub fn lock_read(&mut self) -> IdxResult<()> {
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
        if let Err(error) = self.check_version() {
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

    pub fn lock_write(&mut self) -> IdxResult<()> {
        self.lock_write_check(true)
    }

    /// `hb_cdxIndexLockWrite()`.
    pub fn lock_write_check(&mut self, check: bool) -> IdxResult<()> {
        if self.lock_write > 0 || !self.shared {
            self.lock_write += 1;
            if self.lock_write == 1 && self.next_avail.is_none() && check {
                self.check_version()?;
            }
            return Ok(());
        }
        let (pos, pool) = idx_lock_data(self.lock_scheme);
        self.lock_pos = 0;
        if !flock::lock(&self.file, pos, pool + 1, LockMode::EXCLUSIVE_WAIT) {
            return Err(NtxError::Lock);
        }
        self.lock_write += 1;
        if check {
            if let Err(error) = self.check_version() {
                self.lock_write -= 1;
                self.raw_unlock();
                return Err(error);
            }
        }
        Ok(())
    }

    /// `hb_cdxIndexUnLockWrite()`: the counter at offset 8 grows when a
    /// shared file was written.
    pub fn unlock_write(&mut self) -> IdxResult<()> {
        if self.lock_write > 1 {
            self.lock_write -= 1;
            return Ok(());
        }
        let mut result = self.flush();
        self.lock_write = self.lock_write.saturating_sub(1);
        if result.is_ok() && self.file_changed {
            let mut b = [0u8; 8];
            put32(&mut b, 0, self.free_page);
            if self.shared {
                self.version = self.version.wrapping_add(1);
                b[4..8].copy_from_slice(&self.version.to_be_bytes());
                result = write_at(&self.file, &b, 4).map(|_| ()).map_err(|e| write_error(&e));
            } else {
                result = write_at(&self.file, &b[..4], 4).map(|_| ()).map_err(|e| write_error(&e));
            }
            self.file_changed = false;
        }
        if self.lock_write == 0 && self.shared {
            self.raw_unlock();
        }
        result
    }

    fn raw_unlock(&mut self) {
        let (pos, pool) = idx_lock_data(self.lock_scheme);
        if self.lock_pos != 0 {
            flock::unlock(&self.file, pos + self.lock_pos, 1);
        } else {
            flock::unlock(&self.file, pos, pool + 1);
        }
    }

    pub fn tag_lock_read(&mut self) -> IdxResult<()> {
        self.lock_read()?;
        if !self.tag_header_check() {
            self.unlock_read();
            return Err(NtxError::Corrupt);
        }
        Ok(())
    }

    pub fn tag_lock_write(&mut self) -> IdxResult<()> {
        self.lock_write()?;
        if !self.tag_header_check() {
            let _ = self.unlock_write();
            return Err(NtxError::Corrupt);
        }
        Ok(())
    }

    // ----- walking the tree ----------------------------------------------------

    fn empty_key(&self) -> Key {
        Key {
            key: vec![0; usize::from(self.t.tag.key_len)],
            rec: 0,
            page: 0,
        }
    }

    fn set_cur(&mut self, n: &Node, i: usize) {
        if i < n.len() {
            // The buffer of the last key is used again.
            let cur = &mut self.t.cur;
            cur.key.clear();
            cur.key.extend_from_slice(&n.keys[i]);
            cur.rec = n.recs[i];
            cur.page = n.num;
        } else {
            self.t.cur = self.empty_key();
        }
    }

    /// Down the first children from page `num` to a leaf.
    fn descend_first(&mut self, mut num: u32) -> IdxResult<Rc<Node>> {
        loop {
            let n = self.node(num)?;
            self.t.stack.push((n.num, 0));
            if n.leaf() {
                return Ok(n);
            }
            if self.t.stack.len() > MAX_DEPTH || n.childs.is_empty() {
                return Err(NtxError::Corrupt);
            }
            num = n.childs[0];
        }
    }

    fn descend_last(&mut self, mut num: u32) -> IdxResult<Rc<Node>> {
        loop {
            let n = self.node(num)?;
            let last = n.len().saturating_sub(1);
            self.t.stack.push((n.num, last));
            if n.leaf() {
                return Ok(n);
            }
            if self.t.stack.len() > MAX_DEPTH || n.childs.is_empty() {
                return Err(NtxError::Corrupt);
            }
            num = n.childs[last];
        }
    }

    fn top_key_raw(&mut self) -> IdxResult<bool> {
        self.t.stack.clear();
        let n = self.descend_first(0)?;
        self.set_cur(&n, 0);
        Ok(n.len() != 0)
    }

    fn bottom_key_raw(&mut self) -> IdxResult<bool> {
        self.t.stack.clear();
        let n = self.descend_last(0)?;
        let last = n.len().saturating_sub(1);
        self.set_cur(&n, last);
        Ok(n.len() != 0)
    }

    fn next_key_raw(&mut self) -> IdxResult<bool> {
        let Some(&(num, i)) = self.t.stack.last() else {
            return Ok(false);
        };
        let n = self.node(num)?;
        if i + 1 < n.len() {
            let level = self.t.stack.len() - 1;
            self.t.stack[level].1 = i + 1;
            self.set_cur(&n, i + 1);
            return Ok(true);
        }
        let mut level = self.t.stack.len() - 1;
        loop {
            if level == 0 {
                return Ok(false);
            }
            level -= 1;
            let (pnum, pi) = self.t.stack[level];
            let p = self.node(pnum)?;
            if pi + 1 < p.len() {
                self.t.stack.truncate(level + 1);
                self.t.stack[level].1 = pi + 1;
                let leaf = self.descend_first(p.childs[pi + 1])?;
                self.set_cur(&leaf, 0);
                return Ok(leaf.len() != 0);
            }
        }
    }

    fn prev_key_raw(&mut self) -> IdxResult<bool> {
        let Some(&(num, i)) = self.t.stack.last() else {
            return Ok(false);
        };
        let n = self.node(num)?;
        if i > 0 && i <= n.len() {
            let level = self.t.stack.len() - 1;
            self.t.stack[level].1 = i - 1;
            self.set_cur(&n, i - 1);
            return Ok(true);
        }
        let mut level = self.t.stack.len() - 1;
        loop {
            if level == 0 {
                return Ok(false);
            }
            level -= 1;
            let (pnum, pi) = self.t.stack[level];
            if pi > 0 {
                let p = self.node(pnum)?;
                self.t.stack.truncate(level + 1);
                self.t.stack[level].1 = pi - 1;
                let leaf = self.descend_last(p.childs[pi - 1])?;
                let last = leaf.len().saturating_sub(1);
                self.set_cur(&leaf, last);
                return Ok(leaf.len() != 0);
            }
        }
    }

    /// The page path to the first key not below `key` (prefix compare)
    /// or, with `last`, to the last key not above it
    /// (`hb_cdxTagKeyFind()` with `CDX_IGNORE_REC_NUM`/`CDX_MAX_REC_NUM`).
    fn seek_path(&mut self, key: &[u8], last: bool) -> IdxResult<bool> {
        self.t.stack.clear();
        let mut num = 0;
        loop {
            let n = self.node(num)?;
            let pos = self.first_index(n.len(), |i| {
                let c = self.compare(key, &n.keys[i], false);
                if last {
                    c < 0
                } else {
                    c <= 0
                }
            });
            if n.leaf() {
                if last {
                    self.t.stack.push((n.num, pos));
                    if pos == 0 {
                        // The previous key may sit in the leaf before.
                        if !self.prev_key_raw()? {
                            self.t.cur = self.empty_key();
                            return Ok(false);
                        }
                    } else {
                        let level = self.t.stack.len() - 1;
                        self.t.stack[level].1 = pos - 1;
                        self.set_cur(&n, pos - 1);
                    }
                } else {
                    self.t.stack.push((n.num, pos));
                    if pos < n.len() {
                        self.set_cur(&n, pos);
                    } else {
                        let level = self.t.stack.len() - 1;
                        self.t.stack[level].1 = n.len().saturating_sub(1);
                        if n.len() == 0 || !self.next_key_raw()? {
                            self.t.cur = self.empty_key();
                            return Ok(false);
                        }
                    }
                }
                return Ok(self.compare(key, &self.t.cur.key, false) == 0);
            }
            let child = pos.min(n.len() - 1);
            self.t.stack.push((n.num, child));
            if self.t.stack.len() > MAX_DEPTH {
                return Err(NtxError::Corrupt);
            }
            num = n.childs[child];
        }
    }

    /// The page path to a key and record, or to the place where it goes;
    /// `true` when it is there.
    fn record_path(&mut self, key: &[u8], rec: u32) -> IdxResult<bool> {
        self.t.stack.clear();
        let mut num = 0;
        loop {
            let n = self.node(num)?;
            let pos = self.first_index(n.len(), |i| {
                self.compare_rec(key, rec, &n.keys[i], n.recs[i]) <= 0
            });
            if n.leaf() {
                self.t.stack.push((n.num, pos));
                let found = pos < n.len() && self.compare_rec(key, rec, &n.keys[pos], n.recs[pos]) == 0;
                self.set_cur(&n, pos);
                return Ok(found);
            }
            let child = pos.min(n.len() - 1);
            self.t.stack.push((n.num, child));
            if self.t.stack.len() > MAX_DEPTH {
                return Err(NtxError::Corrupt);
            }
            num = n.childs[child];
        }
    }

    /// Positions on the key of a record; `true` when it is in the index.
    ///
    /// A record missing from the index leaves the place at the next key,
    /// EOF past the last one (`hb_cdxTagKeyFind()`).
    pub fn find_record(&mut self, key: &[u8], rec: u32) -> IdxResult<bool> {
        let found = self.record_path(key, rec)?;
        if !found && self.t.cur.rec == 0 && !self.next_key_raw()? {
            self.t.cur = self.empty_key();
        }
        self.t.tag_bof = false;
        self.t.tag_eof = self.t.cur.rec == 0;
        Ok(found)
    }

    /// Seeks a value (see [`NtxIndex::seek`](crate::ntx::NtxIndex::seek)).
    pub fn seek(&mut self, key: &[u8], last: bool) -> IdxResult<bool> {
        TagTree::find_key(self, key, last)
    }

    pub fn has_root(&mut self) -> bool {
        self.tag_header_check()
    }

    pub fn positioned(&self) -> bool {
        !self.t.stack.is_empty()
    }

    pub fn reset_position(&mut self) {
        self.t.stack.clear();
    }

    // ----- changing the tree -----------------------------------------------------

    /// `hb_cdxTagKeyAdd()`: `false` when the key is not added.
    pub fn key_add(&mut self, key: &[u8], rec: u32) -> IdxResult<bool> {
        if self.t.tag.unique {
            if self.seek_path(key, false)? {
                return Ok(false);
            }
        } else if self.record_path(key, rec)? && !(self.t.tag.custom && self.t.tag.multi_key) {
            return Ok(false);
        }
        self.key_add_raw(key, rec)?;
        self.t.key_count = 0;
        self.record_path(key, rec)?;
        Ok(true)
    }

    /// Inserts a key into the tree of the selected tag.
    fn key_add_raw(&mut self, key: &[u8], rec: u32) -> IdxResult<()> {
        let mut key = key.to_vec();
        key.resize(usize::from(self.t.tag.key_len), self.trail());
        self.record_path(&key, rec)?;
        let path = self.t.stack.clone();
        let Some(&(leaf_num, pos)) = path.last() else {
            return Err(NtxError::Corrupt);
        };
        let mut n = self.node_mut(leaf_num)?;
        n.keys.insert(pos, key);
        n.recs.insert(pos, rec);
        self.fix_up(path, n)
    }

    /// Puts a changed page back and updates the pages above it: splits a
    /// page that is too full, carries the last key of a child up.
    fn fix_up(&mut self, path: Vec<(u32, usize)>, mut n: Node) -> IdxResult<()> {
        let mut level = path.len() - 1;
        loop {
            let split = self.split_if_needed(&mut n)?;
            let is_root = level == 0;
            let child_last = n.len().checked_sub(1).map(|i| (n.keys[i].clone(), n.recs[i]));
            let child_num = n.num;
            let child_empty = n.len() == 0;
            if is_root {
                if let Some(right) = split {
                    // A new root above the two halves.
                    n.attr &= !node::ROOT;
                    let (lk, lr) = child_last.clone().unwrap_or_default();
                    let rk = right.keys.last().cloned().unwrap_or_default();
                    let rr = right.recs.last().copied().unwrap_or(0);
                    let root_num = self.alloc_page()?;
                    let mut root = Node::new(root_num, node::ROOT);
                    root.keys = vec![lk, rk];
                    root.recs = vec![lr, rr];
                    root.childs = vec![n.num, right.num];
                    self.store(n)?;
                    self.store(right)?;
                    self.store(root)?;
                    self.t.tag.root = root_num;
                    self.t.hdr_changed = true;
                } else if child_empty && !n.leaf() {
                    n.attr = node::ROOT | node::LEAF;
                    n.childs.clear();
                    self.store(n)?;
                } else {
                    self.store(n)?;
                }
                return Ok(());
            }
            let (pnum, pi) = path[level - 1];
            let mut p = self.node_mut(pnum)?;
            if child_empty {
                // The page is dropped from its level.
                self.unlink(&n)?;
                self.free_block(child_num);
                p.keys.remove(pi);
                p.recs.remove(pi);
                p.childs.remove(pi);
            } else {
                let (k, r) = child_last.unwrap_or_default();
                let unchanged = p.keys[pi] == k && p.recs[pi] == r;
                self.store(n)?;
                if let Some(right) = split {
                    let rk = right.keys.last().cloned().unwrap_or_default();
                    let rr = right.recs.last().copied().unwrap_or(0);
                    let rn = right.num;
                    self.store(right)?;
                    p.keys[pi] = k;
                    p.recs[pi] = r;
                    p.keys.insert(pi + 1, rk);
                    p.recs.insert(pi + 1, rr);
                    p.childs.insert(pi + 1, rn);
                } else if unchanged {
                    return Ok(());
                } else {
                    p.keys[pi] = k;
                    p.recs[pi] = r;
                }
            }
            n = p;
            level -= 1;
        }
    }

    /// Removes a page from the links of its level.
    fn unlink(&mut self, n: &Node) -> IdxResult<()> {
        if n.left != NONE {
            let mut l = self.node_mut(n.left)?;
            l.right = n.right;
            self.store(l)?;
        }
        if n.right != NONE {
            let mut r = self.node_mut(n.right)?;
            r.left = n.left;
            self.store(r)?;
        }
        Ok(())
    }

    /// Whether a page holds too much.
    fn overfull(&self, n: &Node) -> bool {
        if n.leaf() {
            leaf_layout(&n.keys, &n.recs, usize::from(self.t.tag.key_len), self.trail()).is_none()
        } else {
            n.len() > usize::from(self.t.tag.max_keys)
        }
    }

    /// Splits a page that holds too much; the upper half goes to a new
    /// page on its right.
    fn split_if_needed(&mut self, n: &mut Node) -> IdxResult<Option<Node>> {
        if !self.overfull(n) {
            return Ok(None);
        }
        let mut mid = n.len() / 2;
        let fits = |s: &Self, keys: &[Vec<u8>], recs: &[u32], leaf: bool| -> bool {
            if leaf {
                leaf_layout(keys, recs, usize::from(s.t.tag.key_len), s.trail()).is_some()
            } else {
                keys.len() <= usize::from(s.t.tag.max_keys)
            }
        };
        let leaf = n.leaf();
        while mid > 1 && !fits(self, &n.keys[..mid], &n.recs[..mid], leaf) {
            mid -= 1;
        }
        while mid + 1 < n.len() && !fits(self, &n.keys[mid..], &n.recs[mid..], leaf) {
            mid += 1;
        }
        let num = self.alloc_page()?;
        let mut right = Node::new(num, n.attr & !node::ROOT);
        right.keys = n.keys.split_off(mid);
        right.recs = n.recs.split_off(mid);
        if !leaf {
            right.childs = n.childs.split_off(mid);
        }
        right.left = n.num;
        right.right = n.right;
        if n.right != NONE {
            let mut r = self.node_mut(n.right)?;
            r.left = num;
            self.store(r)?;
        }
        n.right = num;
        Ok(Some(right))
    }

    /// `hb_cdxTagKeyDel()`: `false` when the record's key is not found.
    pub fn key_del(&mut self, key: &[u8], rec: u32) -> IdxResult<bool> {
        let removed = self.key_del_raw(key, rec)?;
        if removed {
            self.t.key_count = 0;
            self.t.cur.rec = 0;
        }
        Ok(removed)
    }

    fn key_del_raw(&mut self, key: &[u8], rec: u32) -> IdxResult<bool> {
        let mut key = key.to_vec();
        key.resize(usize::from(self.t.tag.key_len), self.trail());
        if !self.record_path(&key, rec)? {
            return Ok(false);
        }
        let path = self.t.stack.clone();
        let &(leaf_num, pos) = path.last().ok_or(NtxError::Corrupt)?;
        let mut n = self.node_mut(leaf_num)?;
        n.keys.remove(pos);
        n.recs.remove(pos);
        self.fix_up(path, n)?;
        self.t.stack.clear();
        Ok(true)
    }

    // ----- building --------------------------------------------------------------

    /// Sorts keys in the order of the tree: by key, then by record.
    pub fn sort_keys(&self, keys: &mut [(Vec<u8>, u32)]) {
        keys.sort_by(|a, b| self.compare(&a.0, &b.0, true).cmp(&0).then(a.1.cmp(&b.1)));
    }

    /// Builds the tree of the selected tag from all its keys
    /// (`hb_cdxTagDoIndex()`): full leaves from the left, then the levels
    /// above. Duplicates are left out in a unique tag.
    pub fn build(&mut self, mut keys: Vec<(Vec<u8>, u32)>) -> IdxResult<()> {
        self.sort_keys(&mut keys);
        let key_len = usize::from(self.t.tag.key_len);
        let trail = self.trail();
        if self.tag_header_check() {
            let root = self.t.tag.root;
            self.free_tree(root, 0)?;
        }
        // Leaves.
        let mut leaves: Vec<Node> = Vec::new();
        let mut cur = Node::new(0, node::LEAF);
        let mut prev: Option<Vec<u8>> = None;
        for (mut key, rec) in keys {
            key.resize(key_len, trail);
            if self.t.tag.unique {
                if prev.as_ref().is_some_and(|p| self.compare(p, &key, true) == 0) {
                    continue;
                }
                prev = Some(key.clone());
            }
            cur.keys.push(key);
            cur.recs.push(rec);
            if leaf_layout(&cur.keys, &cur.recs, key_len, trail).is_none() {
                let k = cur.keys.pop().unwrap_or_default();
                let r = cur.recs.pop().unwrap_or(0);
                leaves.push(std::mem::replace(&mut cur, Node::new(0, node::LEAF)));
                cur.keys.push(k);
                cur.recs.push(r);
            }
        }
        leaves.push(cur);
        let mut level = leaves;
        let mut leaf_level = true;
        loop {
            for n in level.iter_mut() {
                n.num = self.alloc_page()?;
            }
            let count = level.len();
            for i in 0..count {
                level[i].left = if i == 0 { NONE } else { level[i - 1].num };
                level[i].right = if i + 1 == count { NONE } else { level[i + 1].num };
            }
            if count == 1 {
                let mut root = level.pop().unwrap_or_else(|| Node::new(0, node::LEAF));
                root.attr |= node::ROOT;
                self.t.tag.root = root.num;
                self.store(root)?;
                break;
            }
            let max = usize::from(self.t.tag.max_keys).max(2);
            let mut upper: Vec<Node> = Vec::new();
            let mut parent = Node::new(0, 0);
            for n in level {
                if parent.len() == max {
                    upper.push(std::mem::replace(&mut parent, Node::new(0, 0)));
                }
                let last = n.len() - 1;
                parent.keys.push(n.keys[last].clone());
                parent.recs.push(n.recs[last]);
                parent.childs.push(n.num);
                self.store(n)?;
            }
            upper.push(parent);
            level = upper;
            leaf_level = false;
        }
        let _ = leaf_level;
        self.t.hdr_changed = true;
        self.t.stack.clear();
        self.t.key_count = 0;
        Ok(())
    }

    // ----- positions ---------------------------------------------------------------

    /// Keys of all leaves before page `upto` (all leaves without it).
    fn count_leaves(&mut self, upto: Option<u32>) -> IdxResult<u32> {
        let saved = std::mem::take(&mut self.t.stack);
        let first = self.descend_first(0);
        self.t.stack = saved;
        let mut n = first?;
        let mut count = 0u32;
        let mut guard = 0usize;
        loop {
            if Some(n.num) == upto {
                break;
            }
            count += n.len() as u32;
            if n.right == NONE {
                break;
            }
            guard += 1;
            if guard > 50_000_000 {
                return Err(NtxError::Corrupt);
            }
            n = self.node(n.right)?;
        }
        Ok(count)
    }

    /// `hb_cdxPageReadNextUniqKey()`: the first key after the keys equal
    /// to the current one; the place stays when there is none.
    fn next_unique_raw(&mut self) -> IdxResult<bool> {
        let saved = (self.t.stack.clone(), self.t.cur.clone());
        let key = self.t.cur.key.clone();
        loop {
            if !self.next_key_raw()? {
                (self.t.stack, self.t.cur) = saved;
                return Ok(false);
            }
            if self.compare(&self.t.cur.key, &key, true) != 0 {
                return Ok(true);
            }
        }
    }

    /// `hb_cdxPageReadPrevUniqKey()`: the last key before the keys equal
    /// to the current one; the place stays when there is none.
    fn prev_unique_raw(&mut self) -> IdxResult<bool> {
        let saved = (self.t.stack.clone(), self.t.cur.clone());
        let key = self.t.cur.key.clone();
        loop {
            if !self.prev_key_raw()? {
                (self.t.stack, self.t.cur) = saved;
                return Ok(false);
            }
            if self.compare(&self.t.cur.key, &key, true) != 0 {
                return Ok(true);
            }
        }
    }

    /// With `usr_unique`, moves to the first record of the current key
    /// in the order's direction (`fAfter` in `hb_cdxTagKeyRead()`): the
    /// first record in the file for an ascending order, the last for a
    /// descending one.
    fn unique_align(&mut self, found: bool) -> IdxResult<bool> {
        if !found || !self.t.tag.usr_unique {
            return Ok(found);
        }
        if self.t.tag.reversed() {
            if self.next_unique_raw()? {
                self.prev_key_raw()?;
            } else {
                self.bottom_key_raw()?;
            }
        } else if self.prev_unique_raw()? {
            self.next_key_raw()?;
        } else {
            self.top_key_raw()?;
        }
        Ok(true)
    }

    /// `hb_cdxCountRelKeyPos()`: the place of the page path between 0 and
    /// 1.
    pub fn count_rel_key_pos(&mut self) -> IdxResult<f64> {
        let mut pos = 0.5;
        let path = self.t.stack.clone();
        for &(num, i) in path.iter().rev() {
            let n = self.node(num)?;
            let keys = n.len().max(1);
            pos = (pos + i as f64) / keys as f64;
        }
        if self.t.tag.reversed() {
            pos = 1.0 - pos;
        }
        Ok(pos)
    }

    /// `hb_cdxGoToRelKeyPos()`.
    pub fn go_to_rel_key_pos(&mut self, mut pos: f64) -> IdxResult<()> {
        if self.t.tag.reversed() {
            pos = 1.0 - pos;
        }
        self.t.stack.clear();
        let mut num = 0;
        loop {
            let n = self.node(num)?;
            let keys = n.len();
            let mut i = if keys == 0 { 0 } else { (pos * keys as f64) as usize };
            if keys != 0 && i >= keys {
                i = keys - 1;
            }
            pos = (pos * keys as f64 - i as f64).clamp(0.0, 1.0);
            self.t.stack.push((n.num, i));
            if n.leaf() {
                self.set_cur(&n, i);
                return Ok(());
            }
            if self.t.stack.len() > MAX_DEPTH {
                return Err(NtxError::Corrupt);
            }
            num = n.childs[i];
        }
    }
}

impl TagTree for CdxIndex {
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
        CdxIndex::compare(self, a, b, exact)
    }

    fn find_key(&mut self, key: &[u8], last: bool) -> IdxResult<bool> {
        let found = self.seek_path(key, last)?;
        self.t.tag_bof = self.t.cur.rec == 0;
        self.t.tag_eof = self.t.tag_bof;
        Ok(found && self.t.cur.rec != 0)
    }

    fn top_key(&mut self) -> IdxResult<bool> {
        let found = self.top_key_raw()?;
        self.unique_align(found)
    }

    fn bottom_key(&mut self) -> IdxResult<bool> {
        let found = self.bottom_key_raw()?;
        self.unique_align(found)
    }

    fn next_key(&mut self) -> IdxResult<bool> {
        if !self.t.tag.usr_unique {
            return self.next_key_raw();
        }
        let found = self.next_unique_raw()?;
        self.unique_align(found)
    }

    fn prev_key(&mut self) -> IdxResult<bool> {
        if !self.t.tag.usr_unique {
            return self.prev_key_raw();
        }
        let found = self.prev_unique_raw()?;
        self.unique_align(found)
    }

    fn count_all_keys(&mut self) -> IdxResult<u32> {
        self.count_leaves(None)
    }

    fn raw_key_no(&mut self) -> IdxResult<u32> {
        let Some(&(num, i)) = self.t.stack.last() else {
            return Ok(0);
        };
        if self.t.cur.rec == 0 {
            return Ok(0);
        }
        let before = self.count_leaves(Some(num))? + i as u32 + 1;
        if self.t.tag.reversed() {
            let all = self.count_leaves(None)?;
            Ok(all + 1 - before)
        } else {
            Ok(before)
        }
    }
}

/// A pseudo random number for the shared lock pool (as in `ntx.rs`).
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lock_scheme;

    struct Dir {
        path: PathBuf,
    }

    impl Dir {
        fn new() -> Dir {
            use std::sync::atomic::{AtomicU32, Ordering as AtOrd};
            static N: AtomicU32 = AtomicU32::new(0);
            let path = std::env::temp_dir().join(format!(
                "rh_cdx_{}_{}",
                std::process::id(),
                N.fetch_add(1, AtOrd::Relaxed)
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

    fn open(dir: &Dir, create: bool) -> CdxIndex {
        let path = dir.path.join("t.cdx");
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(create)
            .open(&path)
            .unwrap();
        let cp = rharbour_runtime::codepage::find("EN").unwrap();
        CdxIndex::new(file, b"t.cdx".to_vec(), path, false, false, cp, lock_scheme::VFP)
    }

    fn tag(name: &str, len: u16, kind: u8) -> Tag {
        let mut t = Tag::new(name, true, b"KEY", None, kind, len, 0, true, false);
        t.cdx = true;
        t
    }

    fn key(n: u32, len: usize) -> Vec<u8> {
        let mut k = format!("K{:05}", n % 5000).into_bytes();
        k.resize(len, b' ');
        k
    }

    fn walk(idx: &mut CdxIndex) -> Vec<(Vec<u8>, u32)> {
        let mut out = Vec::new();
        if idx.top_key().unwrap() {
            loop {
                out.push((idx.t.cur.key.clone(), idx.t.cur.rec));
                if !idx.next_key().unwrap() {
                    break;
                }
            }
        }
        out
    }

    fn walk_back(idx: &mut CdxIndex) -> Vec<(Vec<u8>, u32)> {
        let mut out = Vec::new();
        if idx.bottom_key().unwrap() {
            loop {
                out.push((idx.t.cur.key.clone(), idx.t.cur.rec));
                if !idx.prev_key().unwrap() {
                    break;
                }
            }
        }
        out.reverse();
        out
    }


    /// Checks the tree of the selected tag: parent keys are the last keys
    /// of their children, pages of a level are linked, keys are sorted.
    fn check(idx: &mut CdxIndex) {
        let root = idx.root().unwrap();
        let r = idx.node(root).unwrap();
        assert!(r.attr & node::ROOT != 0);
        let mut level = vec![root];
        loop {
            let nodes: Vec<Rc<Node>> = level.iter().map(|&n| idx.node(n).unwrap()).collect();
            for (i, n) in nodes.iter().enumerate() {
                assert_eq!(n.left, if i == 0 { NONE } else { nodes[i - 1].num });
                assert_eq!(n.right, if i + 1 == nodes.len() { NONE } else { nodes[i + 1].num });
                for j in 1..n.len() {
                    assert!(idx.compare_rec(&n.keys[j - 1], n.recs[j - 1], &n.keys[j], n.recs[j]) < 0);
                }
                if i > 0 || n.num != root {
                    assert_eq!(n.attr & node::ROOT, 0);
                }
            }
            if nodes[0].leaf() {
                break;
            }
            let mut next = Vec::new();
            for n in &nodes {
                for (j, &c) in n.childs.iter().enumerate() {
                    let child = idx.node(c).unwrap();
                    assert_eq!(child.keys.last().unwrap(), &n.keys[j]);
                    assert_eq!(*child.recs.last().unwrap(), n.recs[j]);
                    next.push(c);
                }
            }
            level = next;
        }
    }

    #[test]
    fn numbers_as_keys() {
        let vals = [-1e10, -2.5, -1.0, -0.0, 0.0, 1e-9, 1.0, 2.5, 1e10];
        let keys: Vec<[u8; 8]> = vals.iter().map(|v| dbl_key(*v)).collect();
        for w in keys.windows(2) {
            assert!(w[0] <= w[1]);
        }
        for v in vals {
            assert_eq!(key_dbl(&dbl_key(v)), if v == 0.0 { 0.0 } else { v });
        }
    }

    #[test]
    fn leaf_round_trip() {
        let keys: Vec<Vec<u8>> = ["AB  ", "ABC ", "ABCD", "B   ", "    "]
            .iter()
            .map(|s| s.as_bytes().to_vec())
            .collect();
        let mut sorted = keys.clone();
        sorted.sort();
        let recs = vec![1, 70_000, 3, 4_000_000, 5];
        let mut buf = [0u8; PAGE];
        assert!(leaf_encode(&mut buf, &sorted, &recs, 4, b' '));
        let (k, r) = leaf_decode(&buf, sorted.len(), 4, b' ').unwrap();
        assert_eq!(k, sorted);
        assert_eq!(r, recs);
    }

    #[test]
    fn insert_delete_reload() {
        let dir = Dir::new();
        let mut idx = open(&dir, true);
        idx.lock_write().unwrap();
        idx.create_structure("T").unwrap();
        idx.add_tag(tag("NAME", 12, b'C')).unwrap();
        let mut expect = Vec::new();
        let mut x: u32 = 12345;
        for rec in 1..=3000u32 {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
            let k = key(x >> 8, 12);
            assert!(idx.key_add(&k, rec).unwrap());
            expect.push((k, rec));
        }
        expect.sort();
        assert_eq!(walk(&mut idx), expect);
        assert_eq!(walk_back(&mut idx), expect);
        check(&mut idx);
        assert_eq!(idx.count_all_keys().unwrap(), 3000);
        // Delete every other key.
        let mut keep = Vec::new();
        for (i, (k, r)) in expect.iter().enumerate() {
            if i % 2 == 0 {
                assert!(idx.key_del(k, *r).unwrap());
            } else {
                keep.push((k.clone(), *r));
            }
        }
        assert_eq!(walk(&mut idx), keep);
        check(&mut idx);
        assert!(!idx.key_del(&expect[0].0, expect[0].1).unwrap());
        // Seek.
        let probe = keep[100].0.clone();
        assert!(idx.seek(&probe[..6], false).unwrap());
        assert_eq!(idx.t.cur.key[..6], probe[..6]);
        idx.unlock_write().unwrap();
        drop(idx);
        let mut idx = open(&dir, false);
        idx.load_tags("T").unwrap();
        assert_eq!(idx.tag_count(), 1);
        assert_eq!(idx.t.tag.name, "NAME");
        idx.t.tag.key_type = b'C';
        idx.lock_read().unwrap();
        assert_eq!(walk(&mut idx), keep);
        idx.unlock_read();
    }

    #[test]
    fn build_many_tags() {
        let dir = Dir::new();
        let mut idx = open(&dir, true);
        idx.lock_write().unwrap();
        idx.create_structure("T").unwrap();
        for (n, name) in ["ONE", "TWO", "THREE"].iter().enumerate() {
            idx.add_tag(tag(name, 8, b'N')).unwrap();
            let keys: Vec<(Vec<u8>, u32)> = (1..=5000u32)
                .map(|r| (dbl_key(f64::from((r * 7919 + n as u32) % 10007) - 5000.0).to_vec(), r))
                .collect();
            idx.build(keys).unwrap();
        }
        idx.unlock_write().unwrap();
        drop(idx);
        let mut idx = open(&dir, false);
        idx.load_tags("T").unwrap();
        let names: Vec<String> = (0..idx.tag_count()).map(|i| idx.tag_at(i).tag.name.clone()).collect();
        assert_eq!(names, ["ONE", "TWO", "THREE"]);
        idx.select(1);
        idx.t.tag.key_type = b'N';
        idx.lock_write().unwrap();
        let all = walk(&mut idx);
        check(&mut idx);
        assert_eq!(all.len(), 5000);
        for w in all.windows(2) {
            assert!(key_dbl(&w[0].0) <= key_dbl(&w[1].0));
        }
        // Destroying a tag keeps the others.
        idx.destroy_tag(0).unwrap();
        idx.unlock_write().unwrap();
        drop(idx);
        let mut idx = open(&dir, false);
        idx.load_tags("T").unwrap();
        let names: Vec<String> = (0..idx.tag_count()).map(|i| idx.tag_at(i).tag.name.clone()).collect();
        assert_eq!(names, ["TWO", "THREE"]);
    }
}
