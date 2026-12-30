//! Functions that need the VM: they evaluate codeblocks, inspect the call
//! stack or handle errors.

use crate::launch::Outcome;
use crate::{Fault, Handler, HandlerKind, Unwind, Vm};
use rharbour_runtime::error::{field, gen, new_error_fields};
use rharbour_runtime::rtl::param_errors;
use rharbour_runtime::{ops, ArrayRef, BlockRef, HashRef, RtError, Value};
use std::cmp::Ordering;
use std::io::Write;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Native {
    Eval,
    AEval,
    AScan,
    ASort,
    PCount,
    ProcName,
    ProcLine,
    ProcFile,
    Break,
    Throw,
    ErrorBlock,
    ErrorSys,
    SeqBlock,
    BreakBlock,
    ErrorNew,
    ErrorLevel,
    Quit,
    Type,
    HEval,
    HScan,
    HCopy,
    HMerge,
    EnumStart,
    EnumNext,
    EnumEnd,
    EnumIndex,
    EnumMsg,
}

/// One running FOR EACH loop (`aEnumCollection`, `apEnumVar` and
/// `awEnumIndex` of the xHarbour VM).
pub(crate) struct Enumeration {
    collection: Value,
    /// The loop variable, passed by reference.
    var: Value,
    /// One-based position of the current element; 0 before the first.
    index: usize,
    /// Number of frames when the loop started; a RETURN from inside the
    /// loop leaves it behind.
    depth: usize,
    /// Value given to the variable, to see whether the body assigned it.
    given: Value,
    /// From the last element to the first (DESCEND of Harbour).
    descend: bool,
    steps: Steps,
    /// The other variables and collections of `FOR EACH a, b IN c, d`.
    others: Vec<Enumeration>,
}

/// Who gives the elements of a FOR EACH loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Steps {
    /// The VM, from an array, a string or a hash.
    Items,
    /// The object, asked by `OPERATOR "FOR EACH"` of xHarbour.
    Operator,
    /// The object, by the methods `__enumStart()`, `__enumSkip()` and
    /// `__enumStop()` of Harbour. The value is what the start gave, until
    /// the first step takes it.
    Methods(Option<bool>),
}

impl Enumeration {
    pub(crate) fn values(&self) -> Vec<&Value> {
        std::iter::once(self)
            .chain(&self.others)
            .flat_map(|e| [&e.collection, &e.var, &e.given])
            .collect()
    }

    /// The enumeration of the variable with this cell.
    fn of_cell(&self, cell: rharbour_runtime::CellRef) -> Option<&Self> {
        let mut all = std::iter::once(self).chain(&self.others);
        all.find(|e| matches!(e.var, Value::Ref(c) if c == cell))
    }
}

/// What AScan()/HScan() search: an array or the values of a hash.
#[derive(Clone, Copy)]
enum Seq {
    Array(ArrayRef),
    Hash(HashRef),
}

pub(crate) const NATIVES: &[(&str, Native)] = &[
    ("EVAL", Native::Eval),
    ("AEVAL", Native::AEval),
    ("ASCAN", Native::AScan),
    ("HEVAL", Native::HEval),
    ("HSCAN", Native::HScan),
    ("HCOPY", Native::HCopy),
    ("HMERGE", Native::HMerge),
    ("ASORT", Native::ASort),
    ("PCOUNT", Native::PCount),
    ("PROCNAME", Native::ProcName),
    ("PROCLINE", Native::ProcLine),
    ("PROCFILE", Native::ProcFile),
    ("BREAK", Native::Break),
    ("THROW", Native::Throw),
    ("ERRORBLOCK", Native::ErrorBlock),
    ("ERRORSYS", Native::ErrorSys),
    ("__SEQBLOCK", Native::SeqBlock),
    ("__BREAKBLOCK", Native::BreakBlock),
    ("ERRORNEW", Native::ErrorNew),
    ("ERRORLEVEL", Native::ErrorLevel),
    ("__QUIT", Native::Quit),
    ("TYPE", Native::Type),
    ("__ENUMSTART", Native::EnumStart),
    ("__ENUMNEXT", Native::EnumNext),
    ("__ENUMEND", Native::EnumEnd),
    ("HB_ENUMINDEX", Native::EnumIndex),
    ("__ENUMMSG", Native::EnumMsg),
    // Names of Harbour for the same functions (same arguments).
    ("HB_ASCAN", Native::AScan),
    ("HB_HSCAN", Native::HScan),
    ("HB_HEVAL", Native::HEval),
    ("HB_HMERGE", Native::HMerge),
    ("HB_HCOPY", Native::HCopy),
    ("HB_ASORT", Native::ASort),
];

fn array_arg(args: &[Value], index: usize) -> Option<ArrayRef> {
    match args.get(index) {
        Some(Value::Array(a)) => Some(*a),
        _ => None,
    }
}

fn hash_arg(args: &[Value], index: usize) -> Option<HashRef> {
    match args.get(index) {
        Some(Value::Hash(h)) => Some(*h),
        _ => None,
    }
}

fn block_arg(args: &[Value], index: usize) -> Option<BlockRef> {
    match args.get(index) {
        Some(Value::Block(b)) => Some(*b),
        _ => None,
    }
}

/// A numeric argument as `hb_parnl()` reads it, `None` when it is not
/// numeric (`ISNUM()` false).
fn number_arg(args: &[Value], index: usize) -> Option<i64> {
    args.get(index).and_then(Value::param_num).map(|n| n as i64)
}

fn logical_arg(args: &[Value], index: usize) -> bool {
    matches!(args.get(index), Some(Value::Logical(true)))
}

/// The range of `hb_arrayScan()` and `hb_arrayEval()`. Start and count
/// are unsigned there, so negative values become huge. Returns the
/// zero-based start and the count, or `None` when the start is past the end.
fn scan_range(len: usize, start: Option<i64>, count: Option<i64>) -> Option<(usize, usize)> {
    let len = len as u64;
    let start = match start.map(|s| s as u64) {
        Some(s) if s >= 1 => s,
        _ => 1,
    };
    if start > len {
        return None;
    }
    let count = match count.map(|c| c as u64) {
        Some(c) if c <= len - start => c,
        _ => len - start + 1,
    };
    Some((start as usize - 1, count as usize))
}

/// Order of types when ASort() compares values of different types
/// (`hb_itemIsLess()` in `source/vm/asort.c`).
fn sort_weight(value: &Value) -> u8 {
    match value {
        Value::Array(_) => 1,
        Value::Block(_) => 2,
        Value::String(..) => 3,
        Value::Logical(_) => 4,
        Value::Date(_) => 5,
        Value::Int { .. } | Value::Double { .. } => 6,
        _ => 7,
    }
}

impl Vm {
    pub(crate) fn native(
        &mut self,
        native: Native,
        args: &[Value],
        out: &mut dyn Write,
    ) -> Result<Value, Fault> {
        match native {
            Native::Eval => unreachable!("EVAL is handled by the call instruction"),
            Native::AEval => self.aeval(args, out),
            Native::AScan => self.ascan(args, out),
            Native::ASort => self.asort(args, out),
            Native::PCount => {
                let argc = self.visible_frame().map_or(0, |f| f.argc);
                Ok(Value::int_put(argc as i64))
            }
            Native::ProcName | Native::ProcLine | Native::ProcFile => {
                // PROCNAME( nLevel ): 0 is the function calling it.
                let level = number_arg(args, 0).unwrap_or(0);
                let entry = usize::try_from(level).ok().and_then(|l| self.level(l));
                Ok(match (native, entry) {
                    (Native::ProcName, Some(e)) => Value::string(e.procedure.as_bytes()),
                    (Native::ProcFile, Some(e)) => Value::string(e.module.as_bytes()),
                    (Native::ProcLine, Some(e)) => Value::int_put(i64::from(e.line)),
                    (Native::ProcLine, None) => Value::int_put(0),
                    _ => Value::string(b""),
                })
            }
            // BREAK( [xValue] ) (`source/vm/break.c`).
            Native::Break => Err(Unwind::Break(args.first().cloned().unwrap_or(Value::Nil)).into()),
            Native::Throw => self.throw(args, out),
            // ERRORBLOCK( [bNew] ) → the old block.
            Native::ErrorBlock => {
                let old = self.error_block.clone();
                if let Some(block @ Value::Block(_)) = args.first() {
                    self.error_block = block.clone();
                }
                Ok(old)
            }
            // ERRORSYS() of a program without its own one: sets the
            // default error block.
            Native::ErrorSys => {
                self.error_block = self.default_error_block.clone();
                Ok(Value::Nil)
            }
            // BEGIN SEQUENCE WITH block: the block handles errors until the
            // innermost sequence of the calling function ends.
            Native::SeqBlock => {
                let depth = self.frames.len();
                if let Some(Handler {
                    depth: d,
                    kind: HandlerKind::Seq { saved_block, .. },
                    ..
                }) = self.handlers.last_mut()
                {
                    if *d == depth {
                        if let Some(block @ Value::Block(_)) = args.first() {
                            let old = std::mem::replace(&mut self.error_block, block.clone());
                            saved_block.get_or_insert(old);
                        }
                    }
                }
                Ok(Value::Nil)
            }
            // __BREAKBLOCK() → {| e | Break( e ) } (Harbour).
            Native::BreakBlock => Ok(self.break_block.clone()),
            Native::ErrorNew => Ok(self.error_new(args)),
            // ERRORLEVEL( [nNew] ) → the old exit code.
            Native::ErrorLevel => {
                let old = self.error_level;
                if let Some(n) = number_arg(args, 0) {
                    self.error_level = n as i32;
                }
                Ok(Value::int_put(i64::from(old)))
            }
            // QUIT ends the program with ErrorLevel() as exit code.
            Native::Quit => Err(Unwind::Quit(self.error_level).into()),
            Native::Type => self.type_of(args, out),
            Native::HEval => self.heval(args, out),
            Native::HScan => self.hscan(args, out),
            Native::HCopy => self.hcopy(args, out),
            Native::HMerge => self.hmerge(args, out),
            Native::EnumStart => self.enum_start(args, out),
            Native::EnumMsg => Ok(self.enum_msg(args)),
            Native::EnumNext => Ok(Value::Logical(self.enum_next(out)?)),
            Native::EnumEnd => {
                self.drop_stale_enums();
                self.enum_stop(out)?;
                if let Some(e) = self.enums.pop() {
                    // The variables are cleared, also after EXIT
                    // (HB_P_ENDENUMERATE).
                    for e in std::iter::once(&e).chain(&e.others) {
                        self.enum_write_back(e);
                        if let Value::Ref(cell) = e.var {
                            self.heap.set_cell(cell, Value::Nil);
                        }
                    }
                }
                Ok(Value::Nil)
            }
            // HB_EnumIndex(): position in the innermost FOR EACH, 0 outside.
            Native::EnumIndex => {
                self.drop_stale_enums();
                let index = self.enums.last().map_or(0, |e| e.index);
                Ok(Value::Int {
                    value: index as i64,
                    width: 10,
                })
            }
        }
    }

    /// THROW( oError ) (`source/vm/throw.c`): launches the error object;
    /// the error block's value is the result.
    fn throw(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        match args.first() {
            Some(object @ Value::Object(_)) => {
                match self.launch(object.clone(), true, Some(Rc::from("THROW")), out)? {
                    Outcome::Substitute(value) => Ok(value),
                    _ => Ok(Value::Nil),
                }
            }
            _ => {
                let shown = [args.first().cloned().unwrap_or(Value::Nil)];
                Err(RtError::base(gen::ARG, 9101, "THROW", &shown).into())
            }
        }
    }

    /// ERRORNEW( [cSubSystem], [nGenCode], [nSubCode], [cOperation],
    /// [cDescription], [aArgs], [cModuleName], [cProcName], [nProcLine] )
    /// (`source/vm/errorapi.c`): the place defaults to the caller.
    fn error_new(&mut self, args: &[Value]) -> Value {
        let levels = self.call_stack();
        let mut fields = new_error_fields();
        let string = |i: usize| match args.get(i) {
            Some(v @ Value::String(..)) => Some(v.clone()),
            _ => None,
        };
        let number = |i: usize| number_arg(args, i).map(Value::int_put);
        let caller = levels.first();
        let set = |fields: &mut Vec<Value>, index: usize, value: Option<Value>| {
            if let Some(value) = value {
                fields[index] = value;
            }
        };
        set(&mut fields, field::SUBSYSTEM, string(0));
        set(&mut fields, field::GENCODE, number(1));
        set(&mut fields, field::SUBCODE, number(2));
        set(&mut fields, field::OPERATION, string(3));
        set(&mut fields, field::DESCRIPTION, string(4));
        if let Some(a @ Value::Array(_)) = args.get(5) {
            fields[field::ARGS] = a.clone();
        }
        fields[field::MODULENAME] = string(6)
            .unwrap_or_else(|| Value::string(caller.map_or(&b""[..], |c| c.module.as_bytes())));
        fields[field::PROCNAME] = string(7)
            .unwrap_or_else(|| Value::string(caller.map_or(&b""[..], |c| c.procedure.as_bytes())));
        fields[field::PROCLINE] =
            number(8).unwrap_or_else(|| Value::int_put(caller.map_or(0, |c| i64::from(c.line))));
        fields[field::CALLSTACK] = self.call_stack_array(&levels);
        Value::Object(
            self.heap
                .new_object(rharbour_runtime::error::Class::Error, fields),
        )
    }

    /// AEval( aArray, bBlock, [nStart], [nCount] ) → aArray; the block
    /// gets each element and its index (`hb_arrayEval()`).
    fn aeval(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let (Some(array), Some(block)) = (array_arg(args, 0), block_arg(args, 1)) else {
            // Error arguments as in HB_FUNC( AEVAL ): a wrong array or
            // block shows as NIL.
            let shown: Vec<Value> = (0..4)
                .map(|i| match i {
                    0 if array_arg(args, 0).is_none() => Value::Nil,
                    1 if block_arg(args, 1).is_none() => Value::Nil,
                    _ => args.get(i).cloned().unwrap_or(Value::Nil),
                })
                .collect();
            return Err(RtError::base(gen::ARG, 2017, "AEVAL", &shown).into());
        };
        let len = self.heap.len(array);
        if let Some((start, count)) = scan_range(len, number_arg(args, 2), number_arg(args, 3)) {
            for i in start..start + count {
                let item = self.heap.items(array).get(i).cloned().unwrap_or(Value::Nil);
                self.call_block(
                    Some(Rc::from("AEVAL")),
                    block,
                    &[item, Value::int_put(i as i64 + 1)],
                    out,
                )?;
            }
        }
        Ok(args[0].clone())
    }

    /// AScan( aArray, xValue, [nStart], [nCount], [lExact] ) → position or
    /// 0, following `hb_arrayScan()`.
    fn ascan(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let found = match (array_arg(args, 0), args.get(1)) {
            (Some(array), Some(value)) => self.scan(Seq::Array(array), value, args, out)?,
            _ => 0,
        };
        Ok(Value::int_put(found as i64))
    }

    fn scan(
        &mut self,
        seq: Seq,
        value: &Value,
        args: &[Value],
        out: &mut dyn Write,
    ) -> Result<usize, Unwind> {
        let exact = logical_arg(args, 4);
        let len = match seq {
            Seq::Array(array) => self.heap.len(array),
            Seq::Hash(hash) => self.heap.hash(hash).len(),
        };
        let Some((start, count)) = scan_range(len, number_arg(args, 2), number_arg(args, 3)) else {
            return Ok(0);
        };
        for i in start..start + count {
            // A block gets the element and its position; for a hash the key,
            // the value and the position.
            let (item, block_args) = match seq {
                Seq::Array(array) => {
                    let item = self.heap.items(array).get(i).cloned().unwrap_or(Value::Nil);
                    (item.clone(), vec![item, Value::int_put(i as i64 + 1)])
                }
                Seq::Hash(hash) => {
                    let table = self.heap.hash(hash);
                    let (Some(key), Some(item)) = (table.keys().get(i), table.values().get(i))
                    else {
                        break;
                    };
                    let (key, item) = (key.clone(), item.clone());
                    (item.clone(), vec![key, item, Value::int_put(i as i64 + 1)])
                }
            };
            let via = match seq {
                Seq::Array(_) => "ASCAN",
                Seq::Hash(_) => "HSCAN",
            };
            if self.scan_hit(via, value, &item, &block_args, exact, out)? {
                return Ok(i + 1);
            }
        }
        Ok(0)
    }

    /// `xValue $ aArray` (xHarbour).
    pub(crate) fn array_contains(
        &mut self,
        array: ArrayRef,
        value: &Value,
        out: &mut dyn Write,
    ) -> Result<bool, Unwind> {
        for i in 0..self.heap.len(array) {
            // A block may have made the array shorter.
            let Some(item) = self.heap.items(array).get(i).cloned() else {
                break;
            };
            let block_args = [item.clone(), Value::int_put(i as i64 + 1)];
            if self.scan_hit("ASCAN", value, &item, &block_args, true, out)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether a scan for `value` stops at `item`; a block of the function
    /// `via` gets `block_args`.
    pub(crate) fn scan_hit(
        &mut self,
        via: &str,
        value: &Value,
        item: &Value,
        block_args: &[Value],
        exact: bool,
        out: &mut dyn Write,
    ) -> Result<bool, Unwind> {
        let referenced = matches!(item, Value::Ref(_)).then(|| self.read(item));
        let item = referenced.as_ref().unwrap_or(item);
        Ok(match value {
            Value::Block(block) => {
                let result = self.call_block(Some(Rc::from(via)), *block, block_args, out)?;
                result == Value::Logical(true)
            }
            // The order of the operands matters for SET EXACT OFF.
            Value::String(wanted, _) => match item {
                Value::String(s, _) => {
                    ops::str_cmp(s, wanted.as_ref(), exact, &self.settings) == Ordering::Equal
                }
                _ => false,
            },
            Value::Int { .. } | Value::Double { .. } => {
                item.is_numeric() && item.as_f64() == value.as_f64()
            }
            Value::Array(_) | Value::Object(_) | Value::Hash(_) => exact && item == value,
            Value::Logical(_)
            | Value::Date(_)
            | Value::Timestamp { .. }
            | Value::Nil
            | Value::Func(_)
            | Value::Pointer(_) => item == value,
            Value::Ref(_) => false,
        })
    }

    /// HEval( hHash, bBlock, [nStart], [nCount] ) → hHash; the block gets
    /// the key, the value and the position (`hb_arrayEval()`). Error 2017.
    fn heval(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let (Some(hash), Some(block)) = (hash_arg(args, 0), block_arg(args, 1)) else {
            return Err(RtError::base(gen::ARG, 2017, "HEVAL", &param_errors(args, 4)).into());
        };
        let len = self.heap.hash(hash).len();
        if let Some((start, count)) = scan_range(len, number_arg(args, 2), number_arg(args, 3)) {
            for i in start..start + count {
                let table = self.heap.hash(hash);
                let (Some(key), Some(value)) = (table.keys().get(i), table.values().get(i)) else {
                    break;
                };
                let call = [key.clone(), value.clone(), Value::int_put(i as i64 + 1)];
                self.call_block(Some(Rc::from("HEVAL")), block, &call, out)?;
            }
        }
        Ok(args[0].clone())
    }

    /// HScan( hHash, xValue, [nStart], [nCount], [lExact] ): the position
    /// of a value as AScan() finds it in an array. Error 2017.
    fn hscan(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let (Some(hash), Some(value)) = (hash_arg(args, 0), args.get(1)) else {
            return Err(RtError::base(gen::ARG, 2017, "HSCAN", &param_errors(args, 5)).into());
        };
        let found = self.scan(Seq::Hash(hash), value, args, out)?;
        Ok(Value::int_put(found as i64))
    }

    /// HCopy( hSource, hDest, [nStart], [nCount], [xMode] ) → hDest.
    /// Error 2017.
    fn hcopy(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let (Some(source), Some(dest)) = (hash_arg(args, 0), hash_arg(args, 1)) else {
            return Err(RtError::base(gen::ARG, 2017, "HCOPY", &param_errors(args, 5)).into());
        };
        let len = self.heap.hash(source).len() as i64;
        let start = args
            .get(2)
            .and_then(Value::param_num)
            .map_or(1, |n| n as i64);
        let count = args
            .get(3)
            .and_then(Value::param_num)
            .map_or(len - start + 1, |n| n as i64);
        self.merge(dest, source, start, count, args.get(4), out)?;
        Ok(args[1].clone())
    }

    /// HMerge( hDest, hSource, [xMode] ) → hDest. Error 2017.
    fn hmerge(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let (Some(dest), Some(source)) = (hash_arg(args, 0), hash_arg(args, 1)) else {
            return Err(RtError::base(gen::ARG, 2017, "HMERGE", &param_errors(args, 3)).into());
        };
        let len = self.heap.hash(source).len() as i64;
        self.merge(dest, source, 1, len, args.get(2), out)?;
        Ok(args[0].clone())
    }

    /// `hb_hashMerge()`. Mode 0 adds or replaces, 1 keeps in `dest` only
    /// the keys found in the range of `source` (taking their values), 2
    /// adds missing keys and removes present ones, 3 removes the keys of
    /// `source`; a block decides per pair (key, value, position). The
    /// xHarbour documentation swaps modes 1 and 2; this follows the source.
    /// rHarbour rule: a range outside `source` is clipped (xHarbour reads
    /// past the end).
    fn merge(
        &mut self,
        dest: HashRef,
        source: HashRef,
        start: i64,
        count: i64,
        mode: Option<&Value>,
        out: &mut dyn Write,
    ) -> Result<(), Fault> {
        let block = match mode {
            Some(Value::Block(b)) => Some(*b),
            _ => None,
        };
        let mode = match mode.and_then(Value::param_num) {
            _ if block.is_some() => -1,
            Some(m) if (0.0..=3.0).contains(&m) => m as i64,
            _ => 0,
        };
        if mode == 1 {
            let mut index = 0;
            while index < self.heap.hash(dest).len() {
                let key = self.heap.hash(dest).keys()[index].clone();
                let found = self.heap.hash(source).scan(&key).ok().map(|i| i as i64 + 1);
                match found {
                    Some(pos) if pos >= start && pos <= count + start => {
                        let value = self.heap.hash(source).value_at(pos as usize - 1).clone();
                        self.heap.hash_mut(dest).set_value_at(index, value);
                        index += 1;
                    }
                    _ => self.heap.hash_mut(dest).remove_at(index),
                }
            }
            return Ok(());
        }
        let len = self.heap.hash(source).len() as i64;
        let first = start.max(1);
        let last = (start + count - 1).min(len);
        for pos in first..=last {
            let index = pos as usize - 1;
            let table = self.heap.hash(source);
            let (Some(key), Some(value)) = (table.keys().get(index), table.values().get(index))
            else {
                break;
            };
            let (key, value) = (key.clone(), value.clone());
            let target = self.heap.hash_mut(dest);
            match mode {
                0 => {
                    target.insert(key, value);
                }
                2 => match target.scan(&key) {
                    Ok(at) => target.remove_at(at),
                    Err(_) => {
                        target.insert(key, value);
                    }
                },
                3 => {
                    if let Ok(at) = target.scan(&key) {
                        target.remove_at(at);
                    }
                }
                _ => {
                    let call = [key.clone(), value.clone(), Value::int_put(pos)];
                    let block = block.expect("block mode");
                    let result = self.call_block(None, block, &call, out)?;
                    if result == Value::Logical(true) {
                        self.heap.hash_mut(dest).insert(key, value);
                    }
                }
            }
        }
        Ok(())
    }

    /// ASort( aArray, [nStart], [nCount], [bOrder] ) → aArray: the stable
    /// merge sort of `source/vm/asort.c`, so a block sees the same pairs
    /// in the same order as in xHarbour.
    fn asort(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(array) = array_arg(args, 0) else {
            return Ok(Value::Nil);
        };
        let block = block_arg(args, 3);
        let len = self.heap.len(array);
        let start = match number_arg(args, 1).map(|s| s as u64) {
            Some(s) if s >= 1 => s as usize,
            _ => 1,
        };
        if start <= len {
            let rest = (len - start) as u64;
            let count = match number_arg(args, 2).map(|c| c as u64) {
                Some(c) if c >= 1 && c <= rest => c as usize,
                _ => len - start + 1,
            };
            if count > 1 {
                let indexes: Vec<usize> = (start - 1..start - 1 + count).collect();
                let mut order = self.merge_sort(array, block, &indexes, out)?;
                // The block may have shrunk the array.
                let now = self.heap.len(array);
                order.retain(|&i| i < now);
                let old: Vec<Value> = order
                    .iter()
                    .map(|&i| self.heap.items(array)[i].clone())
                    .collect();
                let items = self.heap.items_mut(array);
                for (k, value) in old.into_iter().enumerate() {
                    items[start - 1 + k] = value;
                }
            }
        }
        Ok(args[0].clone())
    }

    fn merge_sort(
        &mut self,
        array: ArrayRef,
        block: Option<BlockRef>,
        indexes: &[usize],
        out: &mut dyn Write,
    ) -> Result<Vec<usize>, Unwind> {
        if indexes.len() < 2 {
            return Ok(indexes.to_vec());
        }
        let half = indexes.len() >> 1;
        let left = self.merge_sort(array, block, &indexes[..half], out)?;
        let right = self.merge_sort(array, block, &indexes[half..], out)?;
        let mut merged = Vec::with_capacity(indexes.len());
        let (mut i, mut j) = (0, 0);
        while i < left.len() && j < right.len() {
            // The right element goes first only when it is strictly less.
            if self.is_less(array, block, right[j], left[i], out)? {
                merged.push(right[j]);
                j += 1;
            } else {
                merged.push(left[i]);
                i += 1;
            }
        }
        merged.extend_from_slice(&left[i..]);
        merged.extend_from_slice(&right[j..]);
        Ok(merged)
    }

    fn is_less(
        &mut self,
        array: ArrayRef,
        block: Option<BlockRef>,
        first: usize,
        second: usize,
        out: &mut dyn Write,
    ) -> Result<bool, Unwind> {
        let items = self.heap.items(array);
        let (Some(a), Some(b)) = (items.get(first).cloned(), items.get(second).cloned()) else {
            return Ok(false);
        };
        if let Some(block) = block {
            // Clipper takes a numeric result as a logical; anything else
            // counts as true.
            return Ok(
                match self.call_block(Some(Rc::from("ASORT")), block, &[a, b], out)? {
                    Value::Logical(v) => v,
                    Value::Int { value, .. } => value != 0,
                    Value::Double { value, .. } => value != 0.0,
                    _ => true,
                },
            );
        }
        Ok(match (&a, &b) {
            (Value::String(x, _), Value::String(y, _)) => {
                ops::str_cmp(x, y, false, &self.settings) == Ordering::Less
            }
            (Value::Int { value: x, .. }, Value::Int { value: y, .. }) => x < y,
            (Value::Logical(x), Value::Logical(y)) => x < y,
            (Value::Date(x), Value::Date(y)) => x < y,
            _ if a.is_numeric() && b.is_numeric() => a.as_f64() < b.as_f64(),
            _ => sort_weight(&a) < sort_weight(&b),
        })
    }
}

/// First argument of a method `OPERATOR "FOR EACH"` (`hboo.ch`).
const FOREACH_BEGIN: i64 = 1;
const FOREACH_ENUMERATE: i64 = 2;
const FOREACH_END: i64 = 3;

/// FOR EACH (`HB_P_FOREACH`, `HB_P_ENUMERATE`, `HB_P_ENDENUMERATE` in
/// `source/vm/hvm.c`).
impl Vm {
    /// Forgets loops of functions that returned from inside them.
    fn drop_stale_enums(&mut self) {
        let depth = self.frames.len();
        self.enums.retain(|e| e.depth <= depth);
    }

    /// `__EnumStart( @var, collection, [lDescend], [@var2, collection2, ...] )`:
    /// arrays, strings,
    /// hashes and objects of classes made for it can be enumerated;
    /// anything else is error 1602. Always .T.; the loop then ends at once
    /// for a value that is not a collection.
    fn enum_start(&mut self, raw: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.drop_stale_enums();
        let var = raw.first().cloned().unwrap_or(Value::Nil);
        let mut collection = raw.get(1).map(|v| self.read(v)).unwrap_or(Value::Nil);
        let descend = matches!(raw.get(2).map(|v| self.read(v)), Some(Value::Logical(true)));
        let mut steps = Steps::Items;
        if self.overloads(&collection, "__OPFOREACH") {
            // What the operator returns is enumerated.
            let begin = [Value::int_put(FOREACH_BEGIN)];
            collection = self.send_message(collection, "__OPFOREACH", &begin, out)?;
            if self.overloads(&collection, "__OPFOREACH") {
                steps = Steps::Operator;
            }
        } else if self.has_message(&collection, "__ENUMSTART") {
            steps = Steps::Methods(None);
        }
        let ok = steps != Steps::Items ||  matches!(
            collection,
            Value::Array(_) | Value::String(..) | Value::Hash(_)
        );
        self.enums.push(Enumeration {
            collection: collection.clone(),
            var,
            index: 0,
            depth: self.frames.len(),
            given: Value::Nil,
            descend,
            steps,
            others: Vec::new(),
        });
        if ok && raw.len() > 3 {
            for pair in raw[3..].chunks(2) {
                let collection = pair.get(1).map(|v| self.read(v)).unwrap_or(Value::Nil);
                let var = pair[0].clone();
                let depth = self.frames.len();
                if !matches!(
                    collection,
                    Value::Array(_) | Value::String(..) | Value::Hash(_)
                ) {
                    let args = [collection, Value::int_put(1)];
                    return Err(RtError::base(gen::ARG, 1602, "array access", &args).into());
                }
                let level = self.enums.last_mut().expect("just added");
                level.others.push(Enumeration {
                    collection,
                    var,
                    index: 0,
                    depth,
                    given: Value::Nil,
                    descend,
                    steps: Steps::Items,
                    others: Vec::new(),
                });
            }
        }
        if !ok {
            return Err(RtError::base(
                gen::ARG,
                1602,
                "array access",
                &[collection, Value::int_put(1)],
            )
            .into());
        }
        if steps == Steps::Methods(None) {
            let level = self.enums.len() - 1;
            let args = [self.enums[level].var.clone(), Value::Logical(descend)];
            let object = self.enums[level].collection.clone();
            let more = self.send_message(object, "__ENUMSTART", &args, out)?;
            if let Some(e) = self.enums.get_mut(level) {
                e.steps = Steps::Methods(Some(more == Value::Logical(true)));
            }
        }
        Ok(Value::Logical(true))
    }

    /// The object of the innermost loop learns that it ends, also after
    /// EXIT.
    fn enum_stop(&mut self, out: &mut dyn Write) -> Result<(), Fault> {
        let Some(e) = self.enums.last() else {
            return Ok(());
        };
        let object = e.collection.clone();
        match e.steps {
            Steps::Operator => {
                self.send_message(object, "__OPFOREACH", &[Value::int_put(FOREACH_END)], out)?;
            }
            Steps::Methods(_) if self.has_message(&object, "__ENUMSTOP") => {
                self.send_message(object, "__ENUMSTOP", &[], out)?;
            }
            _ => {}
        }
        Ok(())
    }

    /// The variable stands for the array element: an assignment in the
    /// body goes back into the array before the next step.
    fn enum_write_back(&mut self, e: &Enumeration) {
        if e.steps != Steps::Items {
            return;
        }
        let (Value::Array(array), Value::Ref(cell)) = (&e.collection, &e.var) else {
            return;
        };
        let current = self.heap.cell(*cell).clone();
        if current != e.given {
            if let Some(slot) = e
                .index
                .checked_sub(1)
                .and_then(|i| self.heap.items_mut(*array).get_mut(i))
            {
                match slot {
                    // An item `@name`.
                    Value::Ref(cell) => {
                        let cell = *cell;
                        self.heap.set_cell(cell, current);
                    }
                    slot => *slot = current,
                }
            }
        }
    }

    /// `__EnumMsg( @var, cMessage, [xValue] )`: the messages `__enumIndex`,
    /// `__enumValue`, `__enumBase`, `__enumKey`, `__enumIsFirst` and
    /// `__enumIsLast` of a FOR EACH variable (the compiler turns
    /// `var:__enumXxx()` into this call). The loop of the variable, or the
    /// innermost one; NIL outside of FOR EACH.
    fn enum_msg(&mut self, raw: &[Value]) -> Value {
        self.drop_stale_enums();
        let var = raw.first().cloned().unwrap_or(Value::Nil);
        let Some(level) = self
            .enums
            .iter()
            .rposition(|e| matches!(var, Value::Ref(cell) if e.of_cell(cell).is_some()))
            .or(self.enums.len().checked_sub(1))
        else {
            return Value::Nil;
        };
        let message = match raw.get(1).map(|v| self.read(v)) {
            Some(Value::String(m, _)) => m.to_ascii_uppercase(),
            _ => Vec::new(),
        };
        if let (b"BASE", Some(base)) = (message.as_slice(), raw.get(2)) {
            let base = self.read(base);
            let e = &mut self.enums[level];
            let other = e.others.iter_mut().find(|e| e.var == var);
            match other {
                Some(other) => other.collection = base.clone(),
                None => e.collection = base.clone(),
            }
            return base;
        }
        let e = &self.enums[level];
        let e = match var {
            Value::Ref(cell) => e.of_cell(cell).unwrap_or(e),
            _ => e,
        };
        let len = match &e.collection {
            Value::Array(a) => self.heap.items(*a).len(),
            Value::String(s, _) => s.len(),
            Value::Hash(h) => self.heap.hash(*h).len(),
            _ => 0,
        };
        let index = e.index;
        match message.as_slice() {
            b"INDEX" => Value::int_put(index as i64),
            b"ISFIRST" => Value::Logical(index == 1),
            b"ISLAST" => Value::Logical(index == len),
            b"BASE" => e.collection.clone(),
            b"KEY" => match &e.collection {
                Value::Hash(h) => {
                    let hash = self.heap.hash(*h);
                    let pos = if hash.is_aa() { hash.aa_real_pos(index) } else { index };
                    if pos >= 1 && pos <= hash.len() {
                        hash.keys()[pos - 1].clone()
                    } else {
                        Value::Nil
                    }
                }
                _ => Value::int_put(index as i64),
            },
            b"VALUE" => {
                let Value::Ref(cell) = e.var else {
                    return Value::Nil;
                };
                if let Some(new) = raw.get(2).map(|v| self.read(v)) {
                    self.heap.set_cell(cell, new.clone());
                    new
                } else {
                    self.heap.cell(cell).clone()
                }
            }
            _ => Value::Nil,
        }
    }

    /// `__EnumNext()`: moves to the next element and gives it to the
    /// variable; .F. after the last one, and with several collections
    /// after the last one of the shortest.
    fn enum_next(&mut self, out: &mut dyn Write) -> Result<bool, Fault> {
        self.drop_stale_enums();
        if self.enums.last().is_some_and(|e| e.steps != Steps::Items)
            && !self.enum_object_next(out)?
        {
            return Ok(false);
        }
        let Some(mut e) = self.enums.pop() else {
            return Ok(false);
        };
        let mut found = e.steps != Steps::Items || self.enum_item_next(&mut e);
        for other in &mut e.others {
            found = found && self.enum_item_next(other);
        }
        self.enums.push(e);
        Ok(found)
    }

    /// The next element of an array, a string or a hash.
    fn enum_item_next(&mut self, e: &mut Enumeration) -> bool {
        self.enum_write_back(e);
        if e.descend && e.index == 0 {
            e.index = 1 + match &e.collection {
                Value::Array(array) => self.heap.items(*array).len(),
                Value::String(s, _) => s.len(),
                Value::Hash(hash) => self.heap.hash(*hash).len(),
                _ => 0,
            };
        }
        if !e.descend {
            e.index += 1;
        } else if e.index <= 1 {
            return false;
        } else {
            e.index -= 1;
        }
        let next = match &e.collection {
            Value::Array(array) => self.heap.items(*array).get(e.index - 1).cloned(),
            Value::String(s, _) => s.get(e.index - 1).map(|b| Value::string([*b])),
            Value::Hash(hash) => {
                let hash = self.heap.hash(*hash);
                // rHarbour gives the value also outside of the AA mode,
                // where xHarbour makes a HASHENTRY object (classes: M9).
                let pos = if hash.is_aa() {
                    hash.aa_real_pos(e.index)
                } else {
                    e.index
                };
                (pos >= 1 && pos <= hash.len()).then(|| hash.value_at(pos - 1).clone())
            }
            _ => None,
        };
        let found = next.is_some();
        if let Some(value) = next {
            let value = self.heap.deref(&value);
            if let Value::Ref(cell) = e.var {
                self.heap.set_cell(cell, value.clone());
            }
            e.given = value;
        }
        found
    }

    /// The next element of a loop over an object.
    fn enum_object_next(&mut self, out: &mut dyn Write) -> Result<bool, Fault> {
        let level = self.enums.len() - 1;
        let e = &mut self.enums[level];
        e.index += 1;
        let object = e.collection.clone();
        let var = e.var.clone();
        if let Steps::Methods(start) = &mut e.steps {
            if let Some(more) = start.take() {
                return Ok(more);
            }
            let args = [var, Value::Logical(e.descend)];
            let more = self.send_message(object, "__ENUMSKIP", &args, out)?;
            return Ok(more == Value::Logical(true));
        }
        let args = [Value::int_put(FOREACH_ENUMERATE), Value::int_put(e.index as i64)];
        let (depth, height) = (self.frames.len(), self.stack.len());
        match self.send_message(object, "__OPFOREACH", &args, out) {
            // BREAK says that there are no more.
            Err(Fault::Unwind(Unwind::Break(_))) => {
                self.drop_frames(depth);
                self.stack.truncate(height);
                Ok(false)
            }
            Err(fault) => Err(fault),
            Ok(value) => {
                if let Value::Ref(cell) = var {
                    self.heap.set_cell(cell, value);
                }
                Ok(true)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::scan_range;

    #[test]
    fn scan_range_follows_unsigned_rules() {
        assert_eq!(scan_range(5, None, None), Some((0, 5)));
        assert_eq!(scan_range(5, Some(2), Some(2)), Some((1, 2)));
        assert_eq!(scan_range(5, Some(2), Some(9)), Some((1, 4)));
        assert_eq!(scan_range(5, Some(0), Some(0)), Some((0, 0)));
        assert_eq!(scan_range(5, Some(-1), None), None);
        assert_eq!(scan_range(5, Some(2), Some(-1)), Some((1, 4)));
        assert_eq!(scan_range(5, Some(6), None), None);
    }
}
