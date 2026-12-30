//! Binary `.rbc` format. All integers are little endian.
//!
//! ```text
//! magic "RHBC", u16 version
//! str source_name, str codepage (empty: none)
//! u32 string count, then each: u32 length, bytes
//! u32 symbol count, then each: str
//! u32 static count, u32 init function + 1 (0: none)
//! u32 global count, then each: u32 static, str name
//! u32 function count, then each:
//!   str name, u8 flags (1 = static, 2 = INIT, 4 = EXIT), u16 params,
//!   u16 slots, u16 captured variable count, u16 slot of each,
//!   u32 line, u32 instruction count, instructions
//! u8 1 when debug information follows (compiled with `-b`), else 0:
//!   str code page of the sources (empty: UTF-8)
//!   u32 file count, then each: str path
//!   for each function: u32 file, u8 hidden, u32 slot count, str names
//!   u32 count of statics, then each: str name, str function (empty: none)
//! ```
//! A `.hrb` module is the signature `C0 "HRB"`, u16 0x4852 and then the same.
//!
//! `str` is a u32 length followed by UTF-8 bytes. An instruction is a one
//! byte opcode followed by its operands.

use crate::{DebugInfo, Function, FunctionDebug, Module, Op, Phase, StaticDebug};
use std::fmt;

pub const MAGIC: &[u8; 4] = b"RHBC";
pub const FORMAT_VERSION: u16 = 13;

/// The first bytes of a module for `hb_hrbLoad()` (`hb_hrbSignature()`),
/// the same as in Harbour.
pub const HRB_SIGNATURE: &[u8; 4] = b"\xC0HRB";
/// The version behind the signature. Harbour writes 2 and its own
/// instructions, which rHarbour cannot run.
const HRB_VERSION: u16 = 0x4852;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormatError {
    BadMagic,
    UnsupportedVersion(u16),
    Truncated,
    BadOpcode { offset: usize, opcode: u8 },
    BadUtf8,
    BadDebugInfo,
    TrailingBytes,
    /// A `.hrb` file with the instructions of Harbour or xHarbour.
    OtherCompiler,
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FormatError::BadMagic => write!(f, "not an rHarbour bytecode file"),
            FormatError::UnsupportedVersion(v) => {
                write!(
                    f,
                    "unsupported bytecode format version {v} (expected {FORMAT_VERSION})"
                )
            }
            FormatError::OtherCompiler => write!(
                f,
                "module of another compiler (Harbour or xHarbour); compile its source with rHarbour"
            ),
            FormatError::Truncated => write!(f, "bytecode file is truncated"),
            FormatError::BadOpcode { offset, opcode } => {
                write!(f, "invalid opcode 0x{opcode:02X} at offset {offset}")
            }
            FormatError::BadUtf8 => write!(f, "invalid UTF-8 in a name"),
            FormatError::BadDebugInfo => write!(f, "invalid debug information"),
            FormatError::TrailingBytes => write!(f, "unexpected bytes after the last function"),
        }
    }
}

impl std::error::Error for FormatError {}

mod opcode {
    pub const PUSH_NIL: u8 = 0x01;
    pub const PUSH_TRUE: u8 = 0x02;
    pub const PUSH_FALSE: u8 = 0x03;
    pub const PUSH_INT: u8 = 0x04;
    pub const PUSH_DOUBLE: u8 = 0x05;
    pub const PUSH_STRING: u8 = 0x06;
    pub const PUSH_DATE: u8 = 0x07;
    pub const PUSH_RETURN: u8 = 0x08;
    pub const LOAD_LOCAL: u8 = 0x10;
    pub const STORE_LOCAL: u8 = 0x11;
    pub const DUP: u8 = 0x12;
    pub const POP: u8 = 0x13;
    pub const DUP2: u8 = 0x14;
    pub const LOAD_STATIC: u8 = 0x50;
    pub const STORE_STATIC: u8 = 0x51;
    pub const LOAD_MEMVAR: u8 = 0x52;
    pub const STORE_MEMVAR: u8 = 0x53;
    pub const REF_LOCAL: u8 = 0x54;
    pub const REF_STATIC: u8 = 0x55;
    pub const REF_MEMVAR: u8 = 0x56;
    pub const MAKE_BLOCK: u8 = 0x57;
    pub const MEMVAR_PRIVATE: u8 = 0x58;
    pub const MEMVAR_PUBLIC: u8 = 0x59;
    pub const MEMVAR_PARAM: u8 = 0x5A;
    pub const PUSH_PARAMS: u8 = 0x90;
    pub const PUSH_PARAM_REFS: u8 = 0x91;
    pub const MACRO_LIST: u8 = 0x92;
    pub const LIST_ADD: u8 = 0x93;
    pub const LIST_JOIN: u8 = 0x94;
    pub const CALL_LIST: u8 = 0x95;
    pub const SEND_LIST: u8 = 0x96;
    pub const MACRO_CALL_LIST: u8 = 0x97;
    pub const INDEX_LIST: u8 = 0x98;
    pub const ARRAY_NEW: u8 = 0x18;
    pub const INDEX: u8 = 0x19;
    pub const INDEX_STORE: u8 = 0x1A;
    pub const INDEX_STORE_KEEP: u8 = 0x1B;
    pub const NEGATE: u8 = 0x20;
    pub const NOT: u8 = 0x21;
    pub const ADD: u8 = 0x22;
    pub const SUB: u8 = 0x23;
    pub const MUL: u8 = 0x24;
    pub const DIV: u8 = 0x25;
    pub const MOD: u8 = 0x26;
    pub const POW: u8 = 0x27;
    pub const INC: u8 = 0x28;
    pub const DEC: u8 = 0x29;
    pub const EQUAL: u8 = 0x30;
    pub const EXACT_EQUAL: u8 = 0x31;
    pub const NOT_EQUAL: u8 = 0x32;
    pub const LESS: u8 = 0x33;
    pub const LESS_EQUAL: u8 = 0x34;
    pub const GREATER: u8 = 0x35;
    pub const GREATER_EQUAL: u8 = 0x36;
    pub const IN_STRING: u8 = 0x37;
    pub const FOR_TEST: u8 = 0x38;
    pub const SWITCH_CASE: u8 = 0x39;
    pub const BIT_AND: u8 = 0x3A;
    pub const BIT_OR: u8 = 0x3B;
    pub const BIT_XOR: u8 = 0x3C;
    pub const SHIFT_LEFT: u8 = 0x3D;
    pub const SHIFT_RIGHT: u8 = 0x3E;
    pub const CALL: u8 = 0x40;
    pub const LINE: u8 = 0x41;
    pub const JUMP: u8 = 0x42;
    pub const JUMP_FALSE: u8 = 0x43;
    pub const RETURN: u8 = 0x44;
    pub const SEND: u8 = 0x45;
    pub const PUSH_FUNC: u8 = 0x46;
    pub const SEQ_BEGIN: u8 = 0x60;
    pub const TRY_BEGIN: u8 = 0x61;
    pub const SEQ_END: u8 = 0x62;
    pub const GUARD_BEGIN: u8 = 0x63;
    pub const GUARD_ALWAYS: u8 = 0x99;
    pub const GUARD_END: u8 = 0x64;
    pub const END_FINALLY: u8 = 0x65;
    pub const MACRO_PUSH: u8 = 0x70;
    pub const MACRO_POP: u8 = 0x71;
    pub const MACRO_CALL: u8 = 0x72;
    pub const MACRO_TEXT: u8 = 0x73;
    pub const MACRO_PRIVATE: u8 = 0x74;
    pub const MACRO_PUBLIC: u8 = 0x75;
    pub const LOAD_VAR: u8 = 0x80;
    pub const LOAD_FIELD: u8 = 0x81;
    pub const STORE_FIELD: u8 = 0x82;
    pub const LOAD_ALIASED_FIELD: u8 = 0x83;
    pub const STORE_ALIASED_FIELD: u8 = 0x84;
    pub const LOAD_ALIASED_VAR: u8 = 0x85;
    pub const STORE_ALIASED_VAR: u8 = 0x86;
    pub const PUSH_AREA: u8 = 0x87;
    pub const SELECT_ALIAS: u8 = 0x88;
    pub const SELECT_AREA: u8 = 0x89;
    pub const SWAP_AREA: u8 = 0x8A;
}

struct Writer(Vec<u8>);

impl Writer {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn bytes(&mut self, v: &[u8]) {
        self.u32(v.len() as u32);
        self.0.extend_from_slice(v);
    }
}

/// Serializes a module.
/// Whether data start like a module of `hb_hrbLoad()`.
pub fn is_hrb(data: &[u8]) -> bool {
    data.len() > HRB_SIGNATURE.len() && data.starts_with(HRB_SIGNATURE)
}

/// A `.hrb` file: the signature, a version and the `.rbc` format.
pub fn encode_hrb(module: &Module) -> Vec<u8> {
    let mut data = HRB_SIGNATURE.to_vec();
    data.extend(HRB_VERSION.to_le_bytes());
    data.extend(encode(module));
    data
}

/// Reads a `.hrb` file.
pub fn decode_hrb(data: &[u8]) -> Result<Module, FormatError> {
    if !is_hrb(data) {
        return Err(FormatError::BadMagic);
    }
    let rest = &data[HRB_SIGNATURE.len()..];
    let version = rest.get(..2).ok_or(FormatError::Truncated)?;
    match u16::from_le_bytes([version[0], version[1]]) {
        HRB_VERSION => decode(&rest[2..]),
        0 => Err(FormatError::BadMagic),
        _ => Err(FormatError::OtherCompiler),
    }
}

pub fn encode(module: &Module) -> Vec<u8> {
    use opcode::*;
    let mut w = Writer(Vec::new());
    w.0.extend_from_slice(MAGIC);
    w.u16(FORMAT_VERSION);
    w.bytes(module.source_name.as_bytes());
    w.bytes(module.codepage.as_deref().unwrap_or("").as_bytes());
    w.u32(module.strings.len() as u32);
    for s in &module.strings {
        w.bytes(s);
    }
    w.u32(module.symbols.len() as u32);
    for s in &module.symbols {
        w.bytes(s.as_bytes());
    }
    w.u32(module.static_count);
    w.u32(module.init.map_or(0, |i| i + 1));
    w.u32(module.globals.len() as u32);
    for (slot, name) in &module.globals {
        w.u32(*slot);
        w.bytes(name.as_bytes());
    }
    w.u32(module.thread_statics.len() as u32);
    for slot in &module.thread_statics {
        w.u32(*slot);
    }
    w.u32(module.functions.len() as u32);
    for f in &module.functions {
        w.bytes(f.name.as_bytes());
        w.u8(u8::from(f.is_static)
            | match f.phase {
                Phase::Call => 0,
                Phase::Init => 2,
                Phase::Exit => 4,
            });
        w.u16(f.param_count);
        w.u16(f.slot_count);
        w.u16(f.captures.len() as u16);
        for slot in &f.captures {
            w.u16(*slot);
        }
        w.u32(f.line);
        w.u32(f.code.len() as u32);
        for op in &f.code {
            match op {
                Op::PushNil => w.u8(PUSH_NIL),
                Op::PushReturn => w.u8(PUSH_RETURN),
                Op::PushLogical(true) => w.u8(PUSH_TRUE),
                Op::PushLogical(false) => w.u8(PUSH_FALSE),
                Op::PushInt(v) => {
                    w.u8(PUSH_INT);
                    w.0.extend_from_slice(&v.to_le_bytes());
                }
                Op::PushDouble {
                    value,
                    width,
                    decimals,
                } => {
                    w.u8(PUSH_DOUBLE);
                    w.0.extend_from_slice(&value.to_le_bytes());
                    w.u16(*width);
                    w.u16(*decimals);
                }
                Op::PushString(i) => {
                    w.u8(PUSH_STRING);
                    w.u32(*i);
                }
                Op::PushDate(julian) => {
                    w.u8(PUSH_DATE);
                    w.u32(*julian as u32);
                }
                Op::LoadLocal(s) => {
                    w.u8(LOAD_LOCAL);
                    w.u16(*s);
                }
                Op::StoreLocal(s) => {
                    w.u8(STORE_LOCAL);
                    w.u16(*s);
                }
                Op::LoadStatic(i) => {
                    w.u8(LOAD_STATIC);
                    w.u32(*i);
                }
                Op::StoreStatic(i) => {
                    w.u8(STORE_STATIC);
                    w.u32(*i);
                }
                Op::LoadMemvar(i) => {
                    w.u8(LOAD_MEMVAR);
                    w.u32(*i);
                }
                Op::StoreMemvar(i) => {
                    w.u8(STORE_MEMVAR);
                    w.u32(*i);
                }
                Op::LoadVar(i) => {
                    w.u8(LOAD_VAR);
                    w.u32(*i);
                }
                Op::LoadField(i) => {
                    w.u8(LOAD_FIELD);
                    w.u32(*i);
                }
                Op::StoreField(i) => {
                    w.u8(STORE_FIELD);
                    w.u32(*i);
                }
                Op::LoadAliasedField { alias, field } => {
                    w.u8(LOAD_ALIASED_FIELD);
                    w.u32(*alias);
                    w.u32(*field);
                }
                Op::StoreAliasedField { alias, field } => {
                    w.u8(STORE_ALIASED_FIELD);
                    w.u32(*alias);
                    w.u32(*field);
                }
                Op::LoadAliasedVar(i) => {
                    w.u8(LOAD_ALIASED_VAR);
                    w.u32(*i);
                }
                Op::StoreAliasedVar(i) => {
                    w.u8(STORE_ALIASED_VAR);
                    w.u32(*i);
                }
                Op::PushArea => w.u8(PUSH_AREA),
                Op::SelectAlias(i) => {
                    w.u8(SELECT_ALIAS);
                    w.u32(*i);
                }
                Op::SelectArea => w.u8(SELECT_AREA),
                Op::SwapArea => w.u8(SWAP_AREA),
                Op::RefLocal(s) => {
                    w.u8(REF_LOCAL);
                    w.u16(*s);
                }
                Op::RefStatic(i) => {
                    w.u8(REF_STATIC);
                    w.u32(*i);
                }
                Op::RefMemvar(i) => {
                    w.u8(REF_MEMVAR);
                    w.u32(*i);
                }
                Op::MakeBlock { func, captures } => {
                    w.u8(MAKE_BLOCK);
                    w.u32(*func);
                    w.u16(captures.len() as u16);
                    for slot in captures {
                        w.u16(*slot);
                    }
                }
                Op::MemvarPrivate(i) => {
                    w.u8(MEMVAR_PRIVATE);
                    w.u32(*i);
                }
                Op::MemvarPublic(i) => {
                    w.u8(MEMVAR_PUBLIC);
                    w.u32(*i);
                }
                Op::MemvarParam { symbol, index } => {
                    w.u8(MEMVAR_PARAM);
                    w.u32(*symbol);
                    w.u16(*index);
                }
                Op::Dup => w.u8(DUP),
                Op::Dup2 => w.u8(DUP2),
                Op::ArrayNew(n) => {
                    w.u8(ARRAY_NEW);
                    w.u32(*n);
                }
                Op::PushParams { by_ref } => {
                    w.u8(if *by_ref { PUSH_PARAM_REFS } else { PUSH_PARAMS })
                }
                Op::MacroList => w.u8(MACRO_LIST),
                Op::ListAdd => w.u8(LIST_ADD),
                Op::ListJoin => w.u8(LIST_JOIN),
                Op::CallList(symbol) => {
                    w.u8(CALL_LIST);
                    w.u32(*symbol);
                }
                Op::SendList(symbol) => {
                    w.u8(SEND_LIST);
                    w.u32(*symbol);
                }
                Op::MacroCallList => w.u8(MACRO_CALL_LIST),
                Op::IndexList => w.u8(INDEX_LIST),
                Op::Index => w.u8(INDEX),
                Op::IndexStore => w.u8(INDEX_STORE),
                Op::IndexStoreKeep => w.u8(INDEX_STORE_KEEP),
                Op::Pop => w.u8(POP),
                Op::Negate => w.u8(NEGATE),
                Op::IncDec(true) => w.u8(INC),
                Op::IncDec(false) => w.u8(DEC),
                Op::Not => w.u8(NOT),
                Op::Add => w.u8(ADD),
                Op::Sub => w.u8(SUB),
                Op::Mul => w.u8(MUL),
                Op::Div => w.u8(DIV),
                Op::Mod => w.u8(MOD),
                Op::Pow => w.u8(POW),
                Op::Equal => w.u8(EQUAL),
                Op::ExactEqual => w.u8(EXACT_EQUAL),
                Op::NotEqual => w.u8(NOT_EQUAL),
                Op::Less => w.u8(LESS),
                Op::LessEqual => w.u8(LESS_EQUAL),
                Op::Greater => w.u8(GREATER),
                Op::GreaterEqual => w.u8(GREATER_EQUAL),
                Op::InString => w.u8(IN_STRING),
                Op::BitAnd => w.u8(BIT_AND),
                Op::BitOr => w.u8(BIT_OR),
                Op::BitXor => w.u8(BIT_XOR),
                Op::ShiftLeft => w.u8(SHIFT_LEFT),
                Op::ShiftRight => w.u8(SHIFT_RIGHT),
                Op::ForTest => w.u8(FOR_TEST),
                Op::SwitchCase(v) => {
                    w.u8(SWITCH_CASE);
                    w.0.extend_from_slice(&v.to_le_bytes());
                }
                Op::Call { symbol, argc } => {
                    w.u8(CALL);
                    w.u32(*symbol);
                    w.u16(*argc);
                }
                Op::Line(l) => {
                    w.u8(LINE);
                    w.u32(*l);
                }
                Op::Jump(t) => {
                    w.u8(JUMP);
                    w.u32(*t);
                }
                Op::JumpFalse(t) => {
                    w.u8(JUMP_FALSE);
                    w.u32(*t);
                }
                Op::Return => w.u8(RETURN),
                Op::PushFunc(symbol) => {
                    w.u8(PUSH_FUNC);
                    w.u32(*symbol);
                }
                Op::Send { symbol, argc } => {
                    w.u8(SEND);
                    w.u32(*symbol);
                    w.u16(*argc);
                }
                Op::SeqBegin { recover, is_try } => {
                    w.u8(if *is_try { TRY_BEGIN } else { SEQ_BEGIN });
                    w.u32(*recover);
                }
                Op::SeqEnd => w.u8(SEQ_END),
                Op::GuardBegin { finally, always } => {
                    w.u8(if *always { GUARD_ALWAYS } else { GUARD_BEGIN });
                    w.u32(*finally);
                }
                Op::GuardEnd => w.u8(GUARD_END),
                Op::EndFinally => w.u8(END_FINALLY),
                Op::MacroPush => w.u8(MACRO_PUSH),
                Op::MacroPop => w.u8(MACRO_POP),
                Op::MacroCall(argc) => {
                    w.u8(MACRO_CALL);
                    w.u16(*argc);
                }
                Op::MacroText => w.u8(MACRO_TEXT),
                Op::MacroDeclare { public } => {
                    w.u8(if *public { MACRO_PUBLIC } else { MACRO_PRIVATE })
                }
            }
        }
    }
    match &module.debug {
        None => w.u8(0),
        Some(debug) => {
            w.u8(1);
            encode_debug(&mut w, debug);
        }
    }
    w.0
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], FormatError> {
        let end = self
            .pos
            .checked_add(n)
            .filter(|&e| e <= self.data.len())
            .ok_or(FormatError::Truncated)?;
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }
    fn u8(&mut self) -> Result<u8, FormatError> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, FormatError> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32, FormatError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<[u8; 8], FormatError> {
        Ok(self.take(8)?.try_into().unwrap())
    }
    fn bytes(&mut self) -> Result<Vec<u8>, FormatError> {
        let len = self.u32()? as usize;
        Ok(self.take(len)?.to_vec())
    }
    fn string(&mut self) -> Result<String, FormatError> {
        String::from_utf8(self.bytes()?).map_err(|_| FormatError::BadUtf8)
    }
    /// A count, capped by the remaining input so corrupt files cannot
    /// request huge allocations.
    fn count(&mut self) -> Result<usize, FormatError> {
        let n = self.u32()? as usize;
        if n > self.data.len() - self.pos {
            return Err(FormatError::Truncated);
        }
        Ok(n)
    }
}

/// Parses a module. The result still needs [`crate::verify`].
pub fn decode(data: &[u8]) -> Result<Module, FormatError> {
    use opcode::*;
    let mut r = Reader { data, pos: 0 };
    if r.take(4).map_err(|_| FormatError::BadMagic)? != MAGIC {
        return Err(FormatError::BadMagic);
    }
    let version = r.u16()?;
    if version != FORMAT_VERSION {
        return Err(FormatError::UnsupportedVersion(version));
    }
    let source_name = r.string()?;
    let codepage = Some(r.string()?).filter(|s| !s.is_empty());
    let strings = (0..r.count()?)
        .map(|_| r.bytes())
        .collect::<Result<_, _>>()?;
    let symbols = (0..r.count()?)
        .map(|_| r.string())
        .collect::<Result<_, _>>()?;
    let static_count = r.u32()?;
    let init = r.u32()?.checked_sub(1);
    let globals = (0..r.count()?)
        .map(|_| Ok((r.u32()?, r.string()?)))
        .collect::<Result<_, _>>()?;
    let thread_statics = (0..r.count()?).map(|_| r.u32()).collect::<Result<_, _>>()?;
    let mut functions = Vec::new();
    for _ in 0..r.count()? {
        let name = r.string()?;
        let flags = r.u8()?;
        let phase = match flags & 6 {
            2 => Phase::Init,
            4 => Phase::Exit,
            _ => Phase::Call,
        };
        let param_count = r.u16()?;
        let slot_count = r.u16()?;
        let captures = (0..r.u16()?).map(|_| r.u16()).collect::<Result<_, _>>()?;
        let line = r.u32()?;
        let count = r.count()?;
        let mut code = Vec::with_capacity(count);
        for _ in 0..count {
            let offset = r.pos;
            let op = match r.u8()? {
                PUSH_NIL => Op::PushNil,
                PUSH_RETURN => Op::PushReturn,
                PUSH_TRUE => Op::PushLogical(true),
                PUSH_FALSE => Op::PushLogical(false),
                PUSH_INT => Op::PushInt(i64::from_le_bytes(r.u64()?)),
                PUSH_DOUBLE => Op::PushDouble {
                    value: f64::from_le_bytes(r.u64()?),
                    width: r.u16()?,
                    decimals: r.u16()?,
                },
                PUSH_STRING => Op::PushString(r.u32()?),
                PUSH_DATE => Op::PushDate(r.u32()? as i32),
                LOAD_LOCAL => Op::LoadLocal(r.u16()?),
                STORE_LOCAL => Op::StoreLocal(r.u16()?),
                LOAD_STATIC => Op::LoadStatic(r.u32()?),
                STORE_STATIC => Op::StoreStatic(r.u32()?),
                LOAD_MEMVAR => Op::LoadMemvar(r.u32()?),
                STORE_MEMVAR => Op::StoreMemvar(r.u32()?),
                LOAD_VAR => Op::LoadVar(r.u32()?),
                LOAD_FIELD => Op::LoadField(r.u32()?),
                STORE_FIELD => Op::StoreField(r.u32()?),
                LOAD_ALIASED_FIELD => Op::LoadAliasedField {
                    alias: r.u32()?,
                    field: r.u32()?,
                },
                STORE_ALIASED_FIELD => Op::StoreAliasedField {
                    alias: r.u32()?,
                    field: r.u32()?,
                },
                LOAD_ALIASED_VAR => Op::LoadAliasedVar(r.u32()?),
                STORE_ALIASED_VAR => Op::StoreAliasedVar(r.u32()?),
                PUSH_AREA => Op::PushArea,
                SELECT_ALIAS => Op::SelectAlias(r.u32()?),
                SELECT_AREA => Op::SelectArea,
                SWAP_AREA => Op::SwapArea,
                REF_LOCAL => Op::RefLocal(r.u16()?),
                REF_STATIC => Op::RefStatic(r.u32()?),
                REF_MEMVAR => Op::RefMemvar(r.u32()?),
                MAKE_BLOCK => {
                    let func = r.u32()?;
                    let n = r.u16()?;
                    let captures = (0..n).map(|_| r.u16()).collect::<Result<_, _>>()?;
                    Op::MakeBlock { func, captures }
                }
                MEMVAR_PRIVATE => Op::MemvarPrivate(r.u32()?),
                MEMVAR_PUBLIC => Op::MemvarPublic(r.u32()?),
                MEMVAR_PARAM => Op::MemvarParam {
                    symbol: r.u32()?,
                    index: r.u16()?,
                },
                DUP => Op::Dup,
                DUP2 => Op::Dup2,
                ARRAY_NEW => Op::ArrayNew(r.u32()?),
                PUSH_PARAMS => Op::PushParams { by_ref: false },
                PUSH_PARAM_REFS => Op::PushParams { by_ref: true },
                MACRO_LIST => Op::MacroList,
                LIST_ADD => Op::ListAdd,
                LIST_JOIN => Op::ListJoin,
                CALL_LIST => Op::CallList(r.u32()?),
                SEND_LIST => Op::SendList(r.u32()?),
                MACRO_CALL_LIST => Op::MacroCallList,
                INDEX_LIST => Op::IndexList,
                INDEX => Op::Index,
                INDEX_STORE => Op::IndexStore,
                INDEX_STORE_KEEP => Op::IndexStoreKeep,
                POP => Op::Pop,
                NEGATE => Op::Negate,
                INC => Op::IncDec(true),
                DEC => Op::IncDec(false),
                NOT => Op::Not,
                ADD => Op::Add,
                SUB => Op::Sub,
                MUL => Op::Mul,
                DIV => Op::Div,
                MOD => Op::Mod,
                POW => Op::Pow,
                EQUAL => Op::Equal,
                EXACT_EQUAL => Op::ExactEqual,
                NOT_EQUAL => Op::NotEqual,
                LESS => Op::Less,
                LESS_EQUAL => Op::LessEqual,
                GREATER => Op::Greater,
                GREATER_EQUAL => Op::GreaterEqual,
                IN_STRING => Op::InString,
                BIT_AND => Op::BitAnd,
                BIT_OR => Op::BitOr,
                BIT_XOR => Op::BitXor,
                SHIFT_LEFT => Op::ShiftLeft,
                SHIFT_RIGHT => Op::ShiftRight,
                FOR_TEST => Op::ForTest,
                SWITCH_CASE => Op::SwitchCase(i64::from_le_bytes(r.u64()?)),
                CALL => Op::Call {
                    symbol: r.u32()?,
                    argc: r.u16()?,
                },
                LINE => Op::Line(r.u32()?),
                JUMP => Op::Jump(r.u32()?),
                JUMP_FALSE => Op::JumpFalse(r.u32()?),
                RETURN => Op::Return,
                PUSH_FUNC => Op::PushFunc(r.u32()?),
                SEND => Op::Send {
                    symbol: r.u32()?,
                    argc: r.u16()?,
                },
                SEQ_BEGIN => Op::SeqBegin {
                    recover: r.u32()?,
                    is_try: false,
                },
                TRY_BEGIN => Op::SeqBegin {
                    recover: r.u32()?,
                    is_try: true,
                },
                SEQ_END => Op::SeqEnd,
                GUARD_BEGIN => Op::GuardBegin { finally: r.u32()?, always: false },
                GUARD_ALWAYS => Op::GuardBegin { finally: r.u32()?, always: true },
                GUARD_END => Op::GuardEnd,
                END_FINALLY => Op::EndFinally,
                MACRO_PUSH => Op::MacroPush,
                MACRO_POP => Op::MacroPop,
                MACRO_CALL => Op::MacroCall(r.u16()?),
                MACRO_TEXT => Op::MacroText,
                MACRO_PRIVATE => Op::MacroDeclare { public: false },
                MACRO_PUBLIC => Op::MacroDeclare { public: true },
                opcode => return Err(FormatError::BadOpcode { offset, opcode }),
            };
            code.push(op);
        }
        functions.push(Function {
            name,
            is_static: flags & 1 != 0,
            phase,
            param_count,
            slot_count,
            captures,
            line,
            code,
        });
    }
    let debug = match r.u8()? {
        0 => None,
        1 => Some(Box::new(decode_debug(&mut r, &functions)?)),
        _ => return Err(FormatError::BadDebugInfo),
    };
    if r.pos != data.len() {
        return Err(FormatError::TrailingBytes);
    }
    Ok(Module {
        source_name,
        codepage,
        strings,
        symbols,
        static_count,
        globals,
        thread_statics,
        init,
        functions,
        debug,
    })
}

fn encode_debug(w: &mut Writer, debug: &DebugInfo) {
    w.bytes(debug.source_codepage.as_deref().unwrap_or("").as_bytes());
    w.u32(debug.files.len() as u32);
    for path in &debug.files {
        w.bytes(path.as_bytes());
    }
    for function in &debug.functions {
        w.u32(function.file);
        w.u8(u8::from(function.hidden));
        w.u32(function.slots.len() as u32);
        for name in &function.slots {
            w.bytes(name.as_bytes());
        }
    }
    w.u32(debug.statics.len() as u32);
    for variable in &debug.statics {
        w.bytes(variable.name.as_bytes());
        w.bytes(variable.function.as_deref().unwrap_or("").as_bytes());
    }
}

fn decode_debug(r: &mut Reader, functions: &[Function]) -> Result<DebugInfo, FormatError> {
    let source_codepage = Some(r.string()?).filter(|id| !id.is_empty());
    let files = (0..r.count()?).map(|_| r.string()).collect::<Result<Vec<_>, _>>()?;
    let mut info = DebugInfo {
        files,
        source_codepage,
        ..DebugInfo::default()
    };
    for function in functions {
        let file = r.u32()?;
        let hidden = r.u8()? != 0;
        let slots = (0..r.count()?).map(|_| r.string()).collect::<Result<Vec<_>, _>>()?;
        // A debugger reads the slots of the function by these names.
        if file as usize >= info.files.len() || slots.len() > usize::from(function.slot_count) {
            return Err(FormatError::BadDebugInfo);
        }
        info.functions.push(FunctionDebug { file, slots, hidden });
    }
    for _ in 0..r.count()? {
        info.statics.push(StaticDebug {
            name: r.string()?,
            function: Some(r.string()?).filter(|name| !name.is_empty()),
        });
    }
    Ok(info)
}
