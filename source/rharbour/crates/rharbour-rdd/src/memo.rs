//! Memo files of the DBF drivers: DBT and FPT.
//!
//! Follows `source/rdd/dbffpt/dbffpt1.c` of xHarbour (commit `13f796c`):
//! the memo file header, the list of free blocks (the "garbage
//! collector" of SIX and FlexFile memos), the encoding of values other
//! than strings (FlexFile and SIX items) and the copy of memo blocks
//! during PACK. SMT memo files and variable length fields (`V`) are not
//! supported.

use crate::dbf::{le16, le32, os_error, read_at, write_at};
use crate::edbf;
use rharbour_runtime::codepage::{self, Codepage};
use rharbour_runtime::{Heap, Value};
use std::fs::File;
use std::io;

/// `DB_MEMO_*` memo types.
pub mod memo_type {
    pub const NONE: u8 = 0;
    pub const DBT: u8 = 1;
    pub const FPT: u8 = 2;
    pub const SMT: u8 = 3;
}

/// `DB_MEMOVER_*` memo versions.
pub mod memo_version {
    pub const STD: u8 = 1;
    pub const SIX: u8 = 2;
    pub const FLEX: u8 = 3;
    pub const CLIP: u8 = 4;
}

use memo_type::{DBT, FPT, SMT};
use memo_version::{CLIP, FLEX, SIX};

pub const DBT_DEFBLOCKSIZE: u32 = 512;
pub const FPT_DEFBLOCKSIZE: u32 = 64;
pub const SMT_DEFBLOCKSIZE: u32 = 32;

/// Size of the FPT header (`FPTHEADER`).
const HEADER_SIZE: usize = 1024;
/// Size of the header of an FPT block (`FPTBLOCK`).
const BLOCK_HEADER: u32 = 8;
const SIX_ITEM_BUFSIZE: usize = 14;
const MAX_SIXFREEBLOCKS: usize = 82;
const MAX_FLEXFREEBLOCKS: usize = 126;
const FLEXGCPAGE_SIZE: u32 = 1010;

// Offsets in the FPT header.
const NGCITEMS: usize = 18;
const RESERVED2: usize = 20;
const SIGNATURE2: usize = 512;
const FLEXREV: usize = 524;
const FLEXDIR: usize = 528;
const COUNTER: usize = 532;
const FLEXSIZE: usize = 540;

/// Types of FPT blocks (`FPTIT_*` of `include/hbrddfpt.h`).
mod item {
    pub const DUMMY: u32 = 0xDEAD_BEAF;
    pub const BINARY: u32 = 0x0000;
    pub const PICT: u32 = 0x0000;
    pub const TEXT: u32 = 0x0001;
    pub const SIX_NIL: u16 = 0x0000;
    pub const SIX_LNUM: u32 = 0x0002;
    pub const SIX_DNUM: u32 = 0x0008;
    pub const SIX_LDATE: u32 = 0x0020;
    pub const SIX_LOG: u32 = 0x0080;
    pub const SIX_CHAR: u32 = 0x0400;
    pub const SIX_ARRAY: u32 = 0x8000;
    pub const FLEX_GC: u32 = 1000;
    pub const FLEX_UNUSED: u32 = 1001;
    pub const FLEX_ARRAY: u32 = 1002;
    pub const FLEX_NIL: u32 = 1006;
    pub const FLEX_TRUE: u32 = 1007;
    pub const FLEX_FALSE: u32 = 1008;
    pub const FLEX_LDATE: u32 = 1009;
    pub const FLEX_CHAR: u32 = 1010;
    pub const FLEX_UCHAR: u32 = 1011;
    pub const FLEX_SHORT: u32 = 1012;
    pub const FLEX_USHORT: u32 = 1013;
    pub const FLEX_LONG: u32 = 1014;
    pub const FLEX_ULONG: u32 = 1015;
    pub const FLEX_DOUBLE: u32 = 1016;
    pub const FLEX_LDOUBLE: u32 = 1017;
}

/// Items inside FlexFile arrays (`FPTIT_FLEXAR_*`).
mod flexar {
    pub const NIL: u8 = 0x00;
    pub const UCHAR: u8 = 0x01;
    pub const CHAR: u8 = 0x02;
    pub const SHORT: u8 = 0x03;
    pub const USHORT: u8 = 0x04;
    pub const LONG: u8 = 0x05;
    pub const STR: u8 = 0x07;
    pub const DOUBLE: u8 = 0x09;
    pub const DATEX: u8 = 0x0A;
    pub const LOGIC: u8 = 0x0B;
    pub const ARAY: u8 = 0x0C;
    pub const DATEJ: u8 = 0x0E;
    pub const DOUBLE2: u8 = 0x0F;
    pub const UCHAR1: u8 = 0x11;
    pub const CHAR1: u8 = 0x12;
    pub const SHORT1: u8 = 0x13;
    pub const USHORT1: u8 = 0x14;
    pub const LONG1: u8 = 0x15;
    pub const NUL: u8 = 0x18;
    pub const TRUE: u8 = 0x19;
    pub const FALSE: u8 = 0x1A;
    pub const LDOUBLE: u8 = 0x1B;
    pub const UCHAR2: u8 = 0x1C;
    pub const CHAR2: u8 = 0x1D;
    pub const SHORT2: u8 = 0x1E;
    pub const USHORT2: u8 = 0x1F;
    pub const LONG2: u8 = 0x20;
    pub const ULONG2: u8 = 0x21;
}

/// Nesting limit of arrays stored in memos. *rHarbour rule*: xHarbour
/// recurses without a limit and crashes on an array that contains itself.
const MAX_DEPTH: usize = 1000;

/// A failure of a memo operation: an `EDBF_*` subcode and the OS error.
#[derive(Debug)]
pub struct MemoError {
    pub sub_code: u16,
    pub os_code: u16,
}

impl MemoError {
    fn new(sub_code: u16) -> Self {
        MemoError { sub_code, os_code: 0 }
    }

    fn io(sub_code: u16, error: &io::Error) -> Self {
        MemoError {
            sub_code,
            os_code: os_error(error),
        }
    }
}

type MResult<T> = Result<T, MemoError>;

/// What reading and writing field values needs from the runtime.
pub struct FieldCtx<'a> {
    /// Code page of strings in the program.
    pub runtime: &'static Codepage,
    /// SET DECIMALS, for numbers read without decimals.
    pub decimals: u16,
    pub heap: &'a mut Heap,
}

fn be32(bytes: &[u8]) -> u32 {
    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

fn le_f64(bytes: &[u8]) -> f64 {
    f64::from_le_bytes(bytes[..8].try_into().expect("8 bytes"))
}

/// `hb_itemPutNI()` and friends: an integer with the default width.
fn int_default(value: i64) -> Value {
    Value::int_push(value)
}

/// `hb_itemPutNILen()`: a width outside 1..=99 means the default one.
fn int_width(value: i64, width: i32) -> Value {
    if (1..=99).contains(&width) {
        Value::Int {
            value,
            width: width as u16,
        }
    } else {
        Value::int_push(value)
    }
}

/// `hb_itemGetNLen()`: the width and decimals of a number.
fn num_len(value: &Value) -> (i32, i32) {
    match value {
        Value::Int { width, .. } => (i32::from(*width), 0),
        Value::Double { width, decimals, .. } => (i32::from(*width), i32::from(*decimals)),
        _ => (0, 0),
    }
}

/// `HB_LIM_INT8/16/32`.
fn lim8(v: i64) -> bool {
    i8::try_from(v).is_ok()
}

fn lim16(v: i64) -> bool {
    i16::try_from(v).is_ok()
}

fn lim32(v: i64) -> bool {
    i32::try_from(v).is_ok()
}

/// Items of an array or the fields of an object (an object is an array
/// in xHarbour).
fn array_items(value: &Value, heap: &Heap) -> Option<Vec<Value>> {
    match value {
        Value::Array(a) => Some(heap.items(*a).to_vec()),
        Value::Object(o) => Some(heap.object(*o).fields.clone()),
        _ => None,
    }
}

/// Writes the header of a new or emptied memo file
/// (`hb_fptCreateMemFile()` after the file is open).
pub(crate) fn init_file(file: &mut File, kind: u8, version: u8, block_size: u32) -> io::Result<()> {
    let mut header = [0u8; HEADER_SIZE];
    let mut size = 512usize;
    if version == SIX {
        header[8..16].copy_from_slice(b"SIxMemo\0");
    } else {
        header[8..16].copy_from_slice(b"Harbour\0");
        if version == FLEX || version == CLIP {
            header[SIGNATURE2..SIGNATURE2 + 11].copy_from_slice(b"FlexFile3\x03\0");
            size = HEADER_SIZE;
        }
    }
    let block_size = block_size.max(1);
    let next = (size as u32).div_ceil(block_size);
    if kind == SMT || kind == DBT {
        header[0..4].copy_from_slice(&next.to_le_bytes());
        header[4..8].copy_from_slice(&block_size.to_le_bytes());
    } else {
        header[0..4].copy_from_slice(&next.to_be_bytes());
        header[4..8].copy_from_slice(&block_size.to_be_bytes());
    }
    write_at(file, &header[..size], 0)?;
    let len = (next as usize * block_size as usize).saturating_sub(size);
    let zeros = [0u8; HEADER_SIZE];
    while len > size {
        let chunk = (len - size).min(HEADER_SIZE);
        write_at(file, &zeros[..chunk], size as u64)?;
        size += chunk;
    }
    file.set_len(size as u64)
}

/// The version and block size of an open memo file (the header part of
/// `hb_fptOpenMemFile()`); a block size of 0 means a corrupted file.
pub(crate) fn read_header(file: &mut File, kind: u8) -> (u8, u32) {
    if kind == DBT {
        return (memo_version::STD, DBT_DEFBLOCKSIZE);
    }
    let mut header = [0u8; HEADER_SIZE];
    let mut version = 0;
    let mut block_size = 0;
    if matches!(read_at(file, &mut header, 0), Ok(n) if n >= 512) {
        version = memo_version::STD;
        block_size = if kind == SMT { le32(&header[4..]) } else { be32(&header[4..]) };
        if block_size > 0x10000 && block_size & 0xFFFF != 0 {
            block_size &= 0xFFFF;
        }
        if &header[8..15] == b"SIxMemo" {
            version = SIX;
        } else if &header[8..20] == b"Made by CLIP" {
            version = CLIP;
        }
        if version != SIX && &header[SIGNATURE2..SIGNATURE2 + 10] == b"FlexFile3\x03" {
            let size = u32::from(le16(&header[FLEXSIZE..]));
            version = FLEX;
            if size != 0 && block_size == 0 {
                block_size = size;
            }
        }
    }
    (version, block_size)
}

#[derive(Clone, Copy, Debug)]
struct GcItem {
    offset: u32,
    size: u32,
    changed: bool,
}

/// The free block list of a memo file (`MEMOGCTABLE`).
struct Gc {
    kind: u8,
    changed: u8,
    next: u32,
    prev: u32,
    rev: u32,
    dir: u32,
    counter: u32,
    size: u32,
    max: usize,
    items: Vec<GcItem>,
    header: [u8; HEADER_SIZE],
}

impl Gc {
    /// `hb_fptSortGCitems()`: by size, keeping the order of equal ones.
    fn sort(&mut self) {
        if self.items.windows(2).any(|w| w[0].size > w[1].size) {
            self.changed |= 2;
            self.items.sort_by_key(|item| item.size);
        }
    }

    /// `hb_fptPackGCitems()`: joins neighbouring free blocks and gives
    /// back the ones at the end of the file.
    fn pack(&mut self) {
        let mut i = 0;
        while i < self.items.len() {
            let current = self.items[i];
            let mut restart = false;
            if current.offset != 0 && current.size != 0 {
                let end = current.offset.wrapping_add(current.size);
                if end == self.next {
                    self.next -= current.size;
                    self.items[i].offset = 0;
                    self.items[i].size = 0;
                    self.changed |= 2;
                    restart = true;
                } else {
                    for j in i + 1..self.items.len() {
                        if end == self.items[j].offset {
                            self.items[i].size = self.items[i].size.wrapping_add(self.items[j].size);
                            self.items[i].changed = true;
                            self.items[j].offset = 0;
                            self.items[j].size = 0;
                            self.changed |= 2;
                            restart = true;
                            break;
                        }
                    }
                }
            }
            i = if restart { 0 } else { i + 1 };
        }
        self.items.retain(|item| item.offset != 0 && item.size != 0);
    }
}

/// An open memo file.
pub struct Memo {
    file: File,
    /// File name with the extension, as opened.
    pub name: Vec<u8>,
    pub kind: u8,
    pub version: u8,
    pub block_size: u32,
}

impl Memo {
    pub(crate) fn file_ref(&self) -> &File {
        &self.file
    }

    pub(crate) fn new(file: File, name: Vec<u8>, kind: u8, version: u8, block_size: u32) -> Memo {
        Memo {
            file,
            name,
            kind,
            version,
            block_size,
        }
    }

    pub(crate) fn file(&mut self) -> &mut File {
        &mut self.file
    }

    fn offset(&self, block: u32) -> u64 {
        u64::from(block) * u64::from(self.block_size)
    }

    fn write(&mut self, data: &[u8], offset: u64) -> MResult<()> {
        write_at(&mut self.file, data, offset).map_err(|e| MemoError::io(edbf::WRITE, &e))
    }

    /// Reads exactly `buffer.len()` bytes.
    fn read_exact(&mut self, buffer: &mut [u8], offset: u64, sub_code: u16) -> MResult<()> {
        match read_at(&mut self.file, buffer, offset) {
            Ok(n) if n == buffer.len() => Ok(()),
            Ok(_) => Err(MemoError::new(sub_code)),
            Err(e) => Err(MemoError::io(sub_code, &e)),
        }
    }

    fn file_len(&self) -> u64 {
        self.file.metadata().map_or(0, |m| m.len())
    }

    /// `hb_fptReadGCdata()`.
    fn read_gc(&mut self) -> MResult<Gc> {
        let mut gc = Gc {
            kind: 0,
            changed: 0,
            next: 0,
            prev: 0,
            rev: 0,
            dir: 0,
            counter: 0,
            size: 0,
            max: 0,
            items: Vec::new(),
            header: [0; HEADER_SIZE],
        };
        match read_at(&mut self.file, &mut gc.header, 0) {
            Ok(n) if n >= 512 => {}
            Ok(_) => return Err(MemoError::new(edbf::READ)),
            Err(e) => return Err(MemoError::io(edbf::READ, &e)),
        }
        gc.next = if self.kind == SMT || self.kind == DBT {
            le32(&gc.header)
        } else {
            be32(&gc.header)
        };
        gc.prev = gc.next;
        if self.version == SIX || self.kind == SMT {
            gc.kind = SIX;
            gc.max = MAX_SIXFREEBLOCKS;
            let count = usize::from(le16(&gc.header[NGCITEMS..]));
            if count > gc.max {
                return Err(MemoError::new(edbf::CORRUPT));
            }
            for i in 0..count {
                let at = RESERVED2 + i * 6;
                gc.items.push(GcItem {
                    size: u32::from(le16(&gc.header[at..])),
                    offset: le32(&gc.header[at + 2..]),
                    changed: false,
                });
            }
        } else if self.kind == FPT && (self.version == FLEX || self.version == CLIP) {
            gc.kind = FLEX;
            gc.max = MAX_FLEXFREEBLOCKS;
            gc.rev = le32(&gc.header[FLEXREV..]);
            gc.dir = le32(&gc.header[FLEXDIR..]);
            gc.counter = le32(&gc.header[COUNTER..]);
            if gc.dir != 0 {
                let mut block = [0u8; 8];
                let ok = matches!(read_at(&mut self.file, &mut block, u64::from(gc.dir)), Ok(8));
                if !ok || be32(&block) != item::FLEX_GC {
                    return Err(MemoError::new(edbf::CORRUPT));
                }
                gc.size = be32(&block[4..]);
                if u64::from(gc.size) > self.file_len() || gc.size < 2 {
                    return Err(MemoError::new(edbf::CORRUPT));
                }
                let mut page = vec![0u8; gc.size as usize];
                let ok = matches!(read_at(&mut self.file, &mut page, u64::from(gc.dir) + 8), Ok(n) if n == page.len());
                if !ok {
                    return Err(MemoError::new(edbf::CORRUPT));
                }
                gc.max = ((gc.size - 2) >> 3) as usize;
                let count = usize::from(le16(&page).wrapping_sub(3) >> 2).min(gc.max);
                let block_size = self.block_size.max(1);
                for i in 0..count {
                    gc.items.push(GcItem {
                        offset: le32(&page[i * 8 + 2..]) / block_size,
                        size: le32(&page[i * 8 + 6..]) / block_size,
                        changed: false,
                    });
                }
            }
        }
        gc.sort();
        Ok(gc)
    }

    /// `hb_fptWriteGCitems()`: marks the changed free blocks as unused.
    fn write_gc_items(&mut self, gc: &mut Gc) -> MResult<()> {
        let mut result = Ok(());
        for i in 0..gc.items.len() {
            if gc.items[i].changed {
                let bytes = u64::from(gc.items[i].size) * u64::from(self.block_size);
                if (self.version == FLEX || self.version == CLIP) && bytes >= u64::from(BLOCK_HEADER) {
                    let mut block = [0u8; 8];
                    block[..4].copy_from_slice(&item::FLEX_UNUSED.to_be_bytes());
                    block[4..].copy_from_slice(&((bytes as u32).wrapping_sub(BLOCK_HEADER)).to_be_bytes());
                    let offset = self.offset(gc.items[i].offset);
                    if let Err(e) = self.write(&block, offset) {
                        result = Err(e);
                    }
                }
                gc.items[i].changed = false;
            }
        }
        result
    }

    /// `hb_fptGCfreeBlock()`.
    fn free_block(&mut self, gc: &mut Gc, offset: u32, byte_size: u32, raw: bool) -> MResult<()> {
        let mut result = Ok(());
        if self.kind == DBT {
            return Ok(());
        }
        let mut byte_size = byte_size;
        if self.kind == FPT && !raw {
            if byte_size == 0 {
                let mut block = [0u8; 8];
                let at = self.offset(offset);
                if matches!(read_at(&mut self.file, &mut block, at), Ok(8)) {
                    byte_size = be32(&block[4..]).wrapping_add(BLOCK_HEADER);
                }
            } else {
                byte_size = byte_size.wrapping_add(BLOCK_HEADER);
            }
        }
        let mut offset = offset;
        let mut size = byte_size.div_ceil(self.block_size.max(1));
        if size == 0 {
            return Err(MemoError::new(edbf::CORRUPT));
        }
        if offset.wrapping_add(size) == gc.next {
            gc.next -= size;
            gc.changed |= 1;
            gc.pack();
        } else {
            let mut changed = false;
            for it in gc.items.iter_mut() {
                if it.offset.wrapping_add(it.size) == offset {
                    offset = it.offset;
                    it.size = it.size.wrapping_add(size);
                    size = it.size;
                    it.changed = true;
                    changed = true;
                    break;
                }
                if it.offset == offset.wrapping_add(size) {
                    it.offset = offset;
                    it.size = it.size.wrapping_add(size);
                    size = it.size;
                    it.changed = true;
                    changed = true;
                    break;
                }
            }
            if !changed {
                if gc.items.len() <= gc.max {
                    gc.items.push(GcItem {
                        offset,
                        size,
                        changed: true,
                    });
                    changed = true;
                } else if gc.items[0].size < size {
                    if gc.next == gc.items[0].offset.wrapping_add(gc.items[0].size) {
                        gc.next -= gc.items[0].size;
                    } else if gc.items[0].changed {
                        result = self.write_gc_items(gc);
                    }
                    gc.items[0] = GcItem {
                        offset,
                        size,
                        changed: true,
                    };
                    changed = true;
                }
            }
            if changed {
                gc.changed |= 2;
                gc.pack();
                gc.sort();
            }
        }
        result
    }

    /// `hb_fptGCgetFreeBlock()`: the first free block big enough, or a
    /// new one at the end of the file.
    fn get_free_block(&self, gc: &mut Gc, byte_size: u32, raw: bool) -> u32 {
        let bs = self.block_size.max(1);
        let size = if self.kind == SMT || raw {
            byte_size.div_ceil(bs)
        } else if self.kind == FPT {
            byte_size.wrapping_add(BLOCK_HEADER).div_ceil(bs)
        } else if self.kind == DBT {
            byte_size.wrapping_add(bs) / bs
        } else {
            byte_size.div_ceil(bs)
        };
        for i in 0..gc.items.len() {
            if gc.items[i].size >= size {
                let offset = gc.items[i].offset;
                gc.items[i].offset += size;
                gc.items[i].size -= size;
                if gc.items[i].size == 0 {
                    // Only the offsets and sizes move, as in xHarbour.
                    for k in i + 1..gc.items.len() {
                        gc.items[k - 1].offset = gc.items[k].offset;
                        gc.items[k - 1].size = gc.items[k].size;
                    }
                    gc.items.pop();
                } else {
                    gc.items[i].changed = true;
                    gc.sort();
                }
                gc.changed |= 2;
                return offset;
            }
        }
        let offset = gc.next;
        gc.next = gc.next.wrapping_add(size);
        gc.changed |= 1;
        offset
    }

    /// `hb_fptWriteGCdata()`.
    fn write_gc(&mut self, gc: &mut Gc) -> MResult<()> {
        if gc.changed == 0 {
            return Ok(());
        }
        let mut result = Ok(());
        let mut header_size = 512;
        let bs = self.block_size.max(1);
        if gc.kind == SIX {
            let count = gc.items.len().min(gc.max);
            gc.header[NGCITEMS..NGCITEMS + 2].copy_from_slice(&(count as u16).to_le_bytes());
            gc.header[RESERVED2..SIGNATURE2].fill(0);
            let first = gc.items.len() - count;
            for (n, it) in gc.items[first..].iter().enumerate() {
                let at = RESERVED2 + n * 6;
                gc.header[at..at + 2].copy_from_slice(&(it.size as u16).to_le_bytes());
                gc.header[at + 2..at + 6].copy_from_slice(&it.offset.to_le_bytes());
            }
        } else if gc.kind == FLEX {
            header_size = HEADER_SIZE;
            gc.counter = gc.counter.wrapping_add(1);
            if gc.items.is_empty() && gc.dir != 0 {
                let mut offset = gc.dir;
                let mut size = gc.size.div_ceil(bs);
                if gc.rev != 0 {
                    size <<= 1;
                    if gc.dir > gc.rev {
                        offset = gc.rev;
                    }
                }
                offset /= bs;
                if offset.wrapping_add(size) == gc.next {
                    gc.dir = 0;
                    gc.rev = 0;
                    gc.next -= size;
                }
            } else if !gc.items.is_empty() && gc.dir == 0 {
                gc.size = FLEXGCPAGE_SIZE;
                gc.dir = self.get_free_block(gc, gc.size, false).wrapping_mul(bs);
                gc.rev = self.get_free_block(gc, gc.size, false).wrapping_mul(bs);
                gc.changed |= 2;
            }
            if gc.dir != 0 && gc.changed > 1 {
                let count = gc.items.len().min(gc.max);
                let mut block = [0u8; 8];
                block[..4].copy_from_slice(&item::FLEX_GC.to_be_bytes());
                block[4..].copy_from_slice(&gc.size.to_be_bytes());
                let mut page = vec![0xADu8; gc.size as usize];
                page[..2].copy_from_slice(&(((count as u16) << 2) + 3).to_le_bytes());
                let first = gc.items.len() - count;
                for (n, it) in gc.items[first..].iter().enumerate() {
                    page[n * 8 + 2..n * 8 + 6].copy_from_slice(&it.offset.wrapping_mul(bs).to_le_bytes());
                    page[n * 8 + 6..n * 8 + 10].copy_from_slice(&it.size.wrapping_mul(bs).to_le_bytes());
                }
                let dir = u64::from(gc.dir);
                match self.write(&block, dir).and_then(|_| self.write(&page, dir + 8)) {
                    Err(e) => result = Err(e),
                    Ok(()) if gc.rev != 0 => {
                        for (n, it) in gc.items[first..].iter().enumerate() {
                            // xHarbour casts the size to 16 bits here.
                            let size = u32::from(it.size as u16).wrapping_mul(bs);
                            page[n * 8 + 2..n * 8 + 6].copy_from_slice(&size.to_le_bytes());
                            page[n * 8 + 6..n * 8 + 10].copy_from_slice(&it.offset.wrapping_mul(bs).to_le_bytes());
                        }
                        let rev = u64::from(gc.rev);
                        if let Err(e) = self.write(&block, rev).and_then(|_| self.write(&page, rev + 8)) {
                            result = Err(e);
                        }
                    }
                    Ok(()) => {}
                }
            }
            gc.header[FLEXREV..FLEXREV + 4].copy_from_slice(&gc.rev.to_le_bytes());
            gc.header[FLEXDIR..FLEXDIR + 4].copy_from_slice(&gc.dir.to_le_bytes());
            gc.header[COUNTER..COUNTER + 4].copy_from_slice(&gc.counter.to_le_bytes());
        }
        if gc.changed > 1 && result.is_ok() {
            result = self.write_gc_items(gc);
        }
        if result.is_ok() {
            if self.kind == SMT || self.kind == DBT {
                gc.header[..4].copy_from_slice(&gc.next.to_le_bytes());
            } else {
                gc.header[..4].copy_from_slice(&gc.next.to_be_bytes());
            }
            let header = gc.header;
            result = self.write(&header[..header_size], 0);
            if result.is_ok() && gc.next < gc.prev {
                let _ = self.file.set_len(self.offset(gc.next));
            }
        }
        gc.changed = 0;
        result
    }

    /// `hb_fptWriteMemo()`: frees the old block, stores `data` with its
    /// block type and returns the new block number (0 for none).
    pub(crate) fn write_memo(&mut self, old_block: u32, old_size: u32, data: &[u8], kind: u32) -> MResult<u32> {
        let len = data.len() as u32;
        let write = len != 0
            || (self.kind == FPT && kind != item::TEXT && kind != item::BINARY && kind != item::DUMMY);
        if old_block == 0 && !write {
            return Ok(0);
        }
        let mut gc = self.read_gc()?;
        if old_block > 0 {
            self.free_block(&mut gc, old_block, old_size, kind == item::DUMMY)?;
        }
        let mut stored = 0;
        if write {
            stored = self.get_free_block(&mut gc, len, kind == item::DUMMY);
            let mut offset = self.offset(stored);
            if self.kind == FPT && kind != item::DUMMY {
                let mut block = [0u8; 8];
                block[..4].copy_from_slice(&kind.to_be_bytes());
                block[4..].copy_from_slice(&len.to_be_bytes());
                self.write(&block, offset)?;
                offset += u64::from(BLOCK_HEADER);
            }
            if len > 0 {
                self.write(data, offset)?;
                offset += u64::from(len);
            }
            if self.kind == DBT {
                let _ = write_at(&mut self.file, b"\x1A\x1A", offset);
            } else if self.version == FLEX && (len + BLOCK_HEADER) % self.block_size.max(1) != 0 {
                let blocks = (len + BLOCK_HEADER).div_ceil(self.block_size.max(1));
                let at = self.offset(stored + blocks) - 1;
                let _ = write_at(&mut self.file, b"\xAF", at);
            }
        }
        self.write_gc(&mut gc)?;
        Ok(stored)
    }

    /// Length of a DBT memo: the bytes up to the first 0x1A
    /// (`hb_fptGetMemoLen()`).
    fn dbt_len(&mut self, block: u32) -> u32 {
        let mut offset = self.offset(block);
        let mut size = 0u32;
        let mut buffer = [0u8; DBT_DEFBLOCKSIZE as usize];
        loop {
            let n = read_at(&mut self.file, &mut buffer, offset).unwrap_or(0);
            offset += n as u64;
            if n == 0 {
                break;
            }
            let u = buffer[..n].iter().position(|b| *b == 0x1A).unwrap_or(n);
            size = size.wrapping_add(u as u32);
            if u != buffer.len() {
                break;
            }
        }
        size
    }

    /// `hb_fptGetMemoLen()`.
    pub(crate) fn memo_len(&mut self, block: u32) -> u32 {
        if block == 0 {
            return 0;
        }
        if self.kind == DBT {
            return self.dbt_len(block);
        }
        let mut header = [0u8; 8];
        let at = self.offset(block);
        if matches!(read_at(&mut self.file, &mut header, at), Ok(8)) {
            be32(&header[4..])
        } else {
            0
        }
    }

    /// The block type, the offset of the data and the bytes of a memo
    /// (`hb_fptGetMemo()` copying to a file).
    pub(crate) fn raw(&mut self, block: u32) -> MResult<(u32, Vec<u8>)> {
        if block == 0 {
            return Ok((0, Vec::new()));
        }
        let mut offset = self.offset(block);
        let (kind, size) = if self.kind == FPT {
            let mut header = [0u8; 8];
            self.read_exact(&mut header, offset, edbf::READ)?;
            offset += u64::from(BLOCK_HEADER);
            (be32(&header), be32(&header[4..]))
        } else {
            (item::BINARY, self.dbt_len(block))
        };
        if offset + u64::from(size) > self.file_len() {
            return Err(MemoError::new(edbf::READ));
        }
        let mut buffer = vec![0u8; size as usize];
        if size != 0 {
            self.read_exact(&mut buffer, offset, edbf::READ)?;
        }
        Ok((kind, buffer))
    }

    /// `DBS_BLOB_OFFSET`: where the data of a block start.
    pub(crate) fn data_offset(&self, block: u32) -> u64 {
        self.offset(block) + if self.kind == FPT { u64::from(BLOCK_HEADER) } else { 0 }
    }

    /// `hb_fptGetMemoType()`: the type of the value in a block.
    pub(crate) fn type_letter(&mut self, block: u32, vfp: bool) -> &'static str {
        if block == 0 || self.kind != FPT {
            return "M";
        }
        let mut header = [0u8; 8];
        let at = self.offset(block);
        if !matches!(read_at(&mut self.file, &mut header, at), Ok(8)) {
            return "U";
        }
        match be32(&header) {
            0 => "M",
            item::TEXT | item::SIX_CHAR => "M",
            // `FPTIT_OBJ` of Visual FoxPro is text as well.
            item::SIX_LNUM if vfp => "M",
            item::SIX_LNUM | item::SIX_DNUM => "N",
            item::SIX_LDATE | item::FLEX_LDATE => "D",
            item::SIX_LOG | item::FLEX_TRUE | item::FLEX_FALSE => "L",
            item::SIX_ARRAY | item::FLEX_ARRAY => "A",
            item::FLEX_CHAR..=item::FLEX_LDOUBLE => "N",
            _ => "U",
        }
    }

    /// `hb_fptGetMemo()`: the value stored at `block`.
    pub(crate) fn get(
        &mut self,
        block: u32,
        binary: bool,
        vfp: bool,
        page: &'static Codepage,
        ctx: &mut FieldCtx,
    ) -> MResult<Value> {
        // Text comes back as a memo (`hb_itemSetCMemo()` in
        // `hb_fptGetMemo()`), pictures and SIx items as plain values.
        if block == 0 {
            return Ok(Value::memo(""));
        }
        let mut offset = self.offset(block);
        let (kind, size) = if self.kind == FPT {
            let mut header = [0u8; 8];
            self.read_exact(&mut header, offset, edbf::READ)?;
            offset += u64::from(BLOCK_HEADER);
            (be32(&header), be32(&header[4..]))
        } else {
            (item::BINARY, self.dbt_len(block))
        };
        if offset + u64::from(size) > self.file_len() {
            return Err(MemoError::new(edbf::READ));
        }
        // FPT buffers have at least 8 zeroed bytes, as in xHarbour.
        let mut buffer = vec![0u8; (size as usize).max(if self.kind == FPT { 8 } else { 0 })];
        if size != 0 {
            self.read_exact(&mut buffer[..size as usize], offset, edbf::READ)?;
        }
        let data = &buffer[..size as usize];
        let text = |data: &[u8]| -> Value {
            if binary || std::ptr::eq(page, ctx.runtime) {
                Value::memo(data)
            } else {
                Value::memo(codepage::translate(data, page, ctx.runtime))
            }
        };
        if self.kind == DBT {
            return Ok(text(data));
        }
        let value = match kind {
            item::SIX_LNUM if vfp => text(data),
            item::SIX_LNUM | item::SIX_DNUM | item::SIX_LDATE | item::SIX_LOG | item::SIX_CHAR | item::SIX_ARRAY => {
                let mut pos = 0;
                self.read_six(data, &mut pos, binary, page, ctx, 0)?
            }
            item::FLEX_ARRAY => {
                let mut pos = 0;
                self.read_flex(data, &mut pos, true, binary, page, ctx, 0)?
            }
            item::FLEX_NIL => Value::Nil,
            item::FLEX_TRUE => Value::Logical(true),
            item::FLEX_FALSE => Value::Logical(false),
            item::FLEX_LDATE => Value::Date(le32(&buffer) as i32),
            item::FLEX_CHAR => int_default(i64::from(buffer[0] as i8)),
            item::FLEX_UCHAR => int_default(i64::from(buffer[0])),
            item::FLEX_SHORT => int_default(i64::from(le16(&buffer) as i16)),
            item::FLEX_USHORT => int_default(i64::from(le16(&buffer))),
            item::FLEX_LONG => int_default(i64::from(le32(&buffer) as i32)),
            item::FLEX_ULONG => int_default(i64::from(le32(&buffer))),
            item::FLEX_DOUBLE => Value::double(le_f64(&buffer), ctx.decimals),
            // xHarbour cannot convert 10 byte long doubles either.
            item::FLEX_LDOUBLE => Value::double(0.0, ctx.decimals),
            item::TEXT => text(data),
            item::PICT => Value::string(data),
            _ => Value::Nil,
        };
        Ok(value)
    }

    /// `hb_fptReadSixItem()`.
    fn read_six(
        &self,
        data: &[u8],
        pos: &mut usize,
        binary: bool,
        page: &'static Codepage,
        ctx: &mut FieldCtx,
        depth: usize,
    ) -> MResult<Value> {
        let rest = &data[(*pos).min(data.len())..];
        if rest.len() < SIX_ITEM_BUFSIZE || depth > MAX_DEPTH {
            return Err(MemoError::new(edbf::CORRUPT));
        }
        let mut advance = SIX_ITEM_BUFSIZE;
        let value = match u32::from(le16(rest)) {
            item::SIX_LNUM => int_default(i64::from(le32(&rest[6..]) as i32)),
            item::SIX_DNUM => Value::double_len(
                le_f64(&rest[6..]),
                i32::from(le16(&rest[2..])),
                i32::from(le16(&rest[4..])),
                ctx.decimals,
            ),
            item::SIX_LDATE => Value::Date(le32(&rest[6..]) as i32),
            item::SIX_LOG => Value::Logical(le16(&rest[6..]) != 0),
            item::SIX_CHAR => {
                let mut len = le32(&rest[2..]) as usize;
                if self.version == SIX {
                    len &= 0xFFFF;
                }
                let body = &rest[SIX_ITEM_BUFSIZE..];
                if body.len() < len {
                    return Err(MemoError::new(edbf::CORRUPT));
                }
                advance += len;
                let bytes = &body[..len];
                if binary || std::ptr::eq(page, ctx.runtime) {
                    Value::string(bytes)
                } else {
                    Value::string(codepage::translate(bytes, page, ctx.runtime))
                }
            }
            item::SIX_ARRAY => {
                let mut len = le32(&rest[2..]) as usize;
                if self.version == SIX {
                    len &= 0xFFFF;
                }
                *pos += SIX_ITEM_BUFSIZE;
                let mut items = Vec::new();
                for _ in 0..len {
                    items.push(self.read_six(data, pos, binary, page, ctx, depth + 1)?);
                }
                return Ok(ctx.heap.array(items));
            }
            v if v == u32::from(item::SIX_NIL) => Value::Nil,
            _ => return Err(MemoError::new(edbf::CORRUPT)),
        };
        *pos += advance;
        Ok(value)
    }

    /// `hb_fptReadFlexItem()`; `root` reads the array of a FLEX_ARRAY
    /// block, whose type byte is not stored.
    #[allow(clippy::too_many_arguments)]
    fn read_flex(
        &self,
        data: &[u8],
        pos: &mut usize,
        root: bool,
        binary: bool,
        page: &'static Codepage,
        ctx: &mut FieldCtx,
        depth: usize,
    ) -> MResult<Value> {
        let corrupt = || MemoError::new(edbf::CORRUPT);
        if depth > MAX_DEPTH {
            return Err(corrupt());
        }
        let kind = if root {
            flexar::ARAY
        } else if *pos < data.len() {
            *pos += 1;
            data[*pos - 1]
        } else {
            return Err(corrupt());
        };
        let rest = &data[(*pos).min(data.len())..];
        let need = |n: usize| if rest.len() >= n { Ok(()) } else { Err(corrupt()) };
        // A number with a width and decimals (`..2` items).
        let with_dec = |value: f64, len: u8, dec: u8, ctx: &FieldCtx| -> Value {
            let (len, dec) = (i32::from(len), i32::from(dec));
            if dec != 0 {
                Value::double_len(value, len - dec - 1, dec, ctx.decimals)
            } else {
                int_width(value as i64, len)
            }
        };
        let (value, used) = match kind {
            flexar::NIL => (Value::Nil, 0),
            flexar::TRUE => (Value::Logical(true), 0),
            flexar::FALSE => (Value::Logical(false), 0),
            flexar::LOGIC => {
                need(1)?;
                (Value::Logical(rest[0] != 0), 1)
            }
            flexar::DATEJ | flexar::DATEX => {
                need(4)?;
                (Value::Date(le32(rest) as i32), 4)
            }
            flexar::CHAR => {
                need(1)?;
                (int_default(i64::from(rest[0] as i8)), 1)
            }
            flexar::CHAR1 => {
                need(2)?;
                (int_width(i64::from(rest[0] as i8), i32::from(rest[1])), 2)
            }
            flexar::CHAR2 => {
                need(3)?;
                (with_dec(f64::from(rest[0] as i8), rest[1], rest[2], ctx), 3)
            }
            flexar::UCHAR => {
                need(1)?;
                (int_default(i64::from(rest[0])), 1)
            }
            flexar::UCHAR1 => {
                need(2)?;
                (int_width(i64::from(rest[0]), i32::from(rest[1])), 2)
            }
            flexar::UCHAR2 => {
                need(3)?;
                (with_dec(f64::from(rest[0]), rest[1], rest[2], ctx), 3)
            }
            flexar::SHORT => {
                need(2)?;
                (int_default(i64::from(le16(rest) as i16)), 2)
            }
            flexar::SHORT1 => {
                need(3)?;
                (int_width(i64::from(le16(rest) as i16), i32::from(rest[2])), 3)
            }
            flexar::SHORT2 => {
                need(4)?;
                (with_dec(f64::from(le16(rest) as i16), rest[2], rest[3], ctx), 4)
            }
            flexar::USHORT => {
                need(2)?;
                (int_default(i64::from(le16(rest))), 2)
            }
            flexar::USHORT1 => {
                need(3)?;
                (int_width(i64::from(le16(rest)), i32::from(rest[2])), 3)
            }
            flexar::USHORT2 => {
                need(4)?;
                (with_dec(f64::from(le16(rest)), rest[2], rest[3], ctx), 4)
            }
            flexar::LONG => {
                need(4)?;
                (int_default(i64::from(le32(rest) as i32)), 4)
            }
            flexar::LONG1 => {
                need(5)?;
                (int_width(i64::from(le32(rest) as i32), i32::from(rest[4])), 5)
            }
            flexar::LONG2 => {
                need(6)?;
                (with_dec(f64::from(le32(rest) as i32), rest[4], rest[5], ctx), 6)
            }
            flexar::ULONG2 => {
                need(6)?;
                (with_dec(f64::from(le32(rest)), rest[4], rest[5], ctx), 6)
            }
            flexar::DOUBLE => {
                need(8)?;
                (Value::double(le_f64(rest), ctx.decimals), 8)
            }
            flexar::DOUBLE2 => {
                need(10)?;
                let (len, dec) = (i32::from(rest[0]), i32::from(rest[1]));
                let len = if dec != 0 { len - dec - 1 } else { len };
                (Value::double_len(le_f64(&rest[2..]), len, dec, ctx.decimals), 10)
            }
            flexar::LDOUBLE => {
                need(10)?;
                (Value::double(0.0, ctx.decimals), 10)
            }
            flexar::NUL => (Value::string(""), 0),
            flexar::STR => {
                need(2)?;
                let len = usize::from(le16(rest));
                if rest.len() - 2 < len {
                    return Err(corrupt());
                }
                let bytes = &rest[2..2 + len];
                let value = if binary || std::ptr::eq(page, ctx.runtime) {
                    Value::string(bytes)
                } else {
                    Value::string(codepage::translate(bytes, page, ctx.runtime))
                };
                (value, 2 + len)
            }
            flexar::ARAY => {
                need(2)?;
                let len = usize::from(le16(rest));
                if rest.len() - 2 < len {
                    return Err(corrupt());
                }
                *pos += 2;
                let mut items = Vec::with_capacity(len);
                for _ in 0..len {
                    items.push(self.read_flex(data, pos, false, binary, page, ctx, depth + 1)?);
                }
                return Ok(ctx.heap.array(items));
            }
            _ => return Err(corrupt()),
        };
        *pos += used;
        Ok(value)
    }

    /// The block type and bytes that `hb_fptPutMemo()` stores for a
    /// value.
    pub(crate) fn encode(&self, value: &Value, binary: bool, page: &'static Codepage, ctx: &FieldCtx) -> MResult<(u32, Vec<u8>)> {
        let to_table = |bytes: &[u8]| -> Vec<u8> {
            if binary || std::ptr::eq(page, ctx.runtime) {
                bytes.to_vec()
            } else {
                codepage::translate(bytes, ctx.runtime, page)
            }
        };
        if let Value::String(text, _) = value {
            return Ok((item::TEXT, to_table(text)));
        }
        if self.kind == DBT {
            return Err(MemoError::new(edbf::DATATYPE));
        }
        if self.version == SIX {
            if matches!(value, Value::Nil) {
                return Ok((u32::from(item::SIX_NIL), Vec::new()));
            }
            let mut buffer = Vec::new();
            self.store_six(value, &mut buffer, &to_table, ctx.heap, 0);
            return Ok((u32::from(le16(&buffer)), buffer));
        }
        if self.version != FLEX {
            return Err(MemoError::new(edbf::DATATYPE));
        }
        let encoded = match value {
            Value::Array(_) | Value::Object(_) => {
                let mut buffer = Vec::new();
                store_flex(value, &mut buffer, &to_table, ctx.heap, 0);
                // FlexFile does not store the type byte of the array.
                buffer.remove(0);
                (item::FLEX_ARRAY, buffer)
            }
            Value::Nil => (item::FLEX_NIL, Vec::new()),
            Value::Logical(flag) => (if *flag { item::FLEX_TRUE } else { item::FLEX_FALSE }, Vec::new()),
            Value::Date(julian) => (item::FLEX_LDATE, julian.to_le_bytes().to_vec()),
            Value::Int { value, .. } => {
                let v = *value;
                if lim8(v) {
                    (item::FLEX_CHAR, vec![v as u8])
                } else if lim16(v) {
                    (item::FLEX_SHORT, (v as u16).to_le_bytes().to_vec())
                } else if lim32(v) {
                    (item::FLEX_LONG, (v as u32).to_le_bytes().to_vec())
                } else {
                    (item::FLEX_DOUBLE, (v as f64).to_le_bytes().to_vec())
                }
            }
            Value::Double { value, .. } => (item::FLEX_DOUBLE, value.to_le_bytes().to_vec()),
            _ => (item::BINARY, Vec::new()),
        };
        Ok(encoded)
    }

    /// `hb_fptStoreSixItem()`.
    fn store_six(&self, value: &Value, out: &mut Vec<u8>, to_table: &dyn Fn(&[u8]) -> Vec<u8>, heap: &Heap, depth: usize) {
        let start = out.len();
        out.resize(start + SIX_ITEM_BUFSIZE, 0);
        let slot = start;
        let put16 = |out: &mut Vec<u8>, at: usize, v: u16| out[slot + at..slot + at + 2].copy_from_slice(&v.to_le_bytes());
        let put32 = |out: &mut Vec<u8>, at: usize, v: u32| out[slot + at..slot + at + 4].copy_from_slice(&v.to_le_bytes());
        let put64 = |out: &mut Vec<u8>, at: usize, v: f64| out[slot + at..slot + at + 8].copy_from_slice(&v.to_le_bytes());
        if let Some(items) = array_items(value, heap).filter(|_| depth < MAX_DEPTH) {
            put16(out, 0, item::SIX_ARRAY as u16);
            let mut len = items.len();
            if self.version == SIX {
                len = len.min(0xFFFF);
            }
            put32(out, 2, len as u32);
            for item in &items[..len] {
                self.store_six(item, out, to_table, heap, depth + 1);
            }
            return;
        }
        match value {
            Value::Int { value: v, .. } => {
                let (width, dec) = num_len(value);
                if lim32(*v) {
                    put16(out, 0, item::SIX_LNUM as u16);
                    put16(out, 2, width as u16);
                    put16(out, 4, dec as u16);
                    put32(out, 6, *v as u32);
                } else {
                    put16(out, 0, item::SIX_DNUM as u16);
                    put16(out, 2, width as u16);
                    put16(out, 4, dec as u16);
                    put64(out, 6, *v as f64);
                }
            }
            Value::Double { value: v, .. } => {
                let (width, dec) = num_len(value);
                put16(out, 0, item::SIX_DNUM as u16);
                put16(out, 2, width as u16);
                put16(out, 4, dec as u16);
                put64(out, 6, *v);
            }
            Value::Date(julian) => {
                put16(out, 0, item::SIX_LDATE as u16);
                put32(out, 6, *julian as u32);
            }
            Value::Logical(flag) => {
                put16(out, 0, item::SIX_LOG as u16);
                out[slot + 6] = u8::from(*flag);
            }
            Value::String(text, _) => {
                put16(out, 0, item::SIX_CHAR as u16);
                let mut len = text.len();
                if self.version == SIX {
                    len = len.min(0xFFFF);
                }
                put32(out, 2, len as u32);
                out.extend_from_slice(&to_table(&text[..len]));
            }
            _ => put16(out, 0, item::SIX_NIL),
        }
    }

    /// Copies the memo of `block` into the temporary memo file of PACK
    /// (`hb_fptDoPackRec()`); returns the block number there, 0 when the
    /// memo is empty.
    pub(crate) fn pack_copy(&mut self, block: u32, target: &mut File, target_block_size: u32) -> MResult<u32> {
        let size = if self.kind == DBT {
            let len = self.memo_len(block);
            if len != 0 {
                len + 1
            } else {
                0
            }
        } else {
            let mut header = [0u8; 8];
            let at = self.offset(block);
            if matches!(read_at(&mut self.file, &mut header, at), Ok(8)) {
                be32(&header[4..]).wrapping_add(BLOCK_HEADER)
            } else {
                0
            }
        };
        if size == 0 {
            return Ok(0);
        }
        let from = self.offset(block);
        let pos = target.metadata().map_or(0, |m| m.len());
        let bs = u64::from(target_block_size.max(1));
        let new_block = pos.div_ceil(bs);
        copy_file(&mut self.file, from, target, new_block * bs, u64::from(size))?;
        Ok(new_block as u32)
    }
}

/// `hb_fptCopyToFile()`.
pub(crate) fn copy_file(source: &mut File, from: u64, target: &mut File, to: u64, size: u64) -> MResult<()> {
    let mut buffer = vec![0u8; size.min(0x10000) as usize];
    let mut written = 0u64;
    while written < size {
        let chunk = (size - written).min(buffer.len() as u64) as usize;
        let n = match read_at(source, &mut buffer[..chunk], from + written) {
            Ok(0) => return Err(MemoError::new(edbf::READ)),
            Ok(n) => n,
            Err(e) => return Err(MemoError::io(edbf::READ, &e)),
        };
        write_at(target, &buffer[..n], to + written).map_err(|e| MemoError::io(edbf::WRITE, &e))?;
        written += n as u64;
    }
    Ok(())
}

/// `hb_fptStoreFlexItem()`.
fn store_flex(value: &Value, out: &mut Vec<u8>, to_table: &dyn Fn(&[u8]) -> Vec<u8>, heap: &Heap, depth: usize) {
    if let Some(items) = array_items(value, heap).filter(|_| depth < MAX_DEPTH) {
        let len = items.len() & 0xFFFF;
        out.push(flexar::ARAY);
        out.extend_from_slice(&(len as u16).to_le_bytes());
        for item in &items[..len] {
            store_flex(item, out, to_table, heap, depth + 1);
        }
        return;
    }
    match value {
        Value::String(text, _) => {
            let len = text.len().min(0xFFFF);
            if len == 0 {
                out.push(flexar::NUL);
            } else {
                out.push(flexar::STR);
                out.extend_from_slice(&(len as u16).to_le_bytes());
                out.extend_from_slice(&to_table(&text[..len]));
            }
        }
        Value::Date(julian) => {
            out.push(flexar::DATEJ);
            out.extend_from_slice(&julian.to_le_bytes());
        }
        Value::Int { value: v, .. } => {
            let (width, dec) = num_len(value);
            let v = *v;
            if lim8(v) {
                out.extend_from_slice(&[flexar::CHAR1, v as u8, width as u8]);
            } else if lim16(v) {
                out.push(flexar::SHORT1);
                out.extend_from_slice(&(v as u16).to_le_bytes());
                out.push(width as u8);
            } else if lim32(v) {
                out.push(flexar::LONG1);
                out.extend_from_slice(&(v as u32).to_le_bytes());
                out.push(width as u8);
            } else {
                out.extend_from_slice(&[flexar::DOUBLE2, width as u8, dec as u8]);
                out.extend_from_slice(&(v as f64).to_le_bytes());
            }
        }
        Value::Double { value: v, .. } => {
            let (mut width, dec) = num_len(value);
            if dec != 0 {
                width += dec + 1;
            }
            out.extend_from_slice(&[flexar::DOUBLE2, width as u8, dec as u8]);
            out.extend_from_slice(&v.to_le_bytes());
        }
        Value::Logical(flag) => out.push(if *flag { flexar::TRUE } else { flexar::FALSE }),
        _ => out.push(flexar::NIL),
    }
}

/// Default extension of a memo type (`hb_memoDefaultFileExt()`).
pub fn default_ext(kind: u8) -> &'static str {
    match kind {
        DBT => ".dbt",
        SMT => ".smt",
        _ => ".fpt",
    }
}

/// The memo settings of a driver (`DBFDATA` of `hbrdddbf.h`) and the
/// SET values the drivers read (`_SET_MBLOCKSIZE`, `_SET_MFILEEXT`).
#[derive(Clone, Debug, Default)]
pub struct MemoConfig {
    /// The driver keeps memos at all (the plain `DBF` driver does not).
    pub supported: bool,
    /// `bMemoType` of the driver; 0 means FPT where a type is needed.
    pub kind: u8,
    /// `szMemoExt` of the driver; empty when not set.
    pub ext: Vec<u8>,
    /// `ulMemoBlockSize` of the driver; 0 when not set.
    pub block_size: u32,
    /// `bMemoExtType` of the driver; 0 when not set.
    pub version: u8,
    /// SET MBLOCKSIZE.
    pub set_block_size: i64,
    /// SET MFILEEXT.
    pub set_ext: Vec<u8>,
}

impl MemoConfig {
    /// `RDDI_MEMOTYPE`.
    pub fn rddi_type(&self) -> u8 {
        if self.kind != 0 {
            self.kind
        } else {
            FPT
        }
    }

    /// `RDDI_MEMOVERSION`.
    pub fn rddi_version(&self) -> u8 {
        if self.version != 0 {
            self.version
        } else {
            FLEX
        }
    }

    /// `RDDI_MEMOBLOCKSIZE`.
    pub fn rddi_block_size(&self) -> u32 {
        let set = self.set_block_size;
        if self.block_size != 0 {
            self.block_size
        } else if set > 0 && (set <= 0x10000 || set & 0xFFFF == 0) && set <= i64::from(u32::MAX) {
            set as u32
        } else if self.kind == DBT {
            DBT_DEFBLOCKSIZE
        } else if self.kind == SMT {
            SMT_DEFBLOCKSIZE
        } else {
            FPT_DEFBLOCKSIZE
        }
    }

    /// `RDDI_MEMOEXT`.
    pub fn rddi_ext(&self) -> Vec<u8> {
        if !self.ext.is_empty() {
            self.ext.clone()
        } else if self.kind == FPT && !self.set_ext.is_empty() {
            self.set_ext.clone()
        } else {
            default_ext(self.rddi_type()).as_bytes().to_vec()
        }
    }

    /// `DBI_MEMOEXT` of an area whose memo file is not open.
    pub fn area_ext(&self, area_kind: u8) -> Vec<u8> {
        if !self.ext.is_empty() {
            self.ext.clone()
        } else if area_kind == FPT && !self.set_ext.is_empty() {
            self.set_ext.clone()
        } else if area_kind == DBT || area_kind == FPT || area_kind == SMT {
            default_ext(area_kind).as_bytes().to_vec()
        } else {
            default_ext(self.rddi_type()).as_bytes().to_vec()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gc_pack_joins_and_trims() {
        let mut gc = Gc {
            kind: FLEX,
            changed: 0,
            next: 20,
            prev: 20,
            rev: 0,
            dir: 0,
            counter: 0,
            size: 0,
            max: 126,
            items: vec![
                GcItem { offset: 5, size: 2, changed: false },
                GcItem { offset: 7, size: 3, changed: false },
                GcItem { offset: 18, size: 2, changed: false },
            ],
            header: [0; HEADER_SIZE],
        };
        gc.pack();
        assert_eq!(gc.next, 18);
        assert_eq!(gc.items.len(), 1);
        assert_eq!((gc.items[0].offset, gc.items[0].size), (5, 5));
        assert_eq!(gc.changed, 2);
    }
}
