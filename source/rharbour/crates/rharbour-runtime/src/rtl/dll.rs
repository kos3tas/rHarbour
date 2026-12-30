//! Calls of functions in libraries of the system (DLL, `.so`): the
//! functions of Harbour (`src/vm/dynlibhb.c`, `src/rtl/hbdynhb.c`,
//! `src/rtl/hbdyn.c`, `contrib/hbxpp/dllx.c`) and of xHarbour
//! (`source/rtl/dllcall.c`, `source/vm/dynlibhb.c`).

use crate::dynlib::{self, Arg, Ret, Returned};
use crate::error::{gen, RtError};
use crate::pointer::Pointer;
use crate::value::Value;
use crate::{codepage, fs, Builtin, Codepage, Ctx, Settings};
use std::cell::RefCell;
use std::rc::Rc;

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("HB_LIBLOAD", hb_lib_load),
    ("LIBLOAD", lib_load),
    ("DLLLOAD", lib_load),
    ("LOADLIBRARY", lib_load),
    ("HB_LIBFREE", lib_free),
    ("LIBFREE", lib_free),
    ("DLLUNLOAD", lib_free),
    ("FREELIBRARY", lib_free),
    ("HB_LIBERROR", lib_error),
    ("LIBERROR", lib_error),
    ("HB_LIBGETFUNSYM", |_, _| Ok(Value::Nil)),
    ("GETPROCADDRESS", get_proc_address),
    ("GETLASTERROR", get_last_error),
    ("WAPI_GETLASTERROR", get_last_error),
    ("SETLASTERROR", set_last_error),
    ("WAPI_SETLASTERROR", set_last_error),
    ("HB_DYNCALL", hb_dyn_call),
    ("DLLPREPARECALL", dll_prepare_call),
    ("__DLLRESULT", dll_result),
    // The name in the library: that after EXPORTED AS or FROM, else the
    // name of the function (hbdll.ch).
    ("__DLLNAME", |_, args| Ok(args.last().cloned().unwrap_or(Value::Nil))),
];

/// Functions the VM runs itself, because the called function may change
/// strings passed by value ([`take_changed`]).
pub const CALLS: &[(&str, Builtin)] = &[
    ("DLLCALL", dll_call),
    ("CALLDLL", call_dll),
    ("DLLEXECUTECALL", dll_execute_call),
];

/// A string and what a called function made of it.
pub type Change = (crate::bytes::Bytes, Value);

thread_local! {
    static CHANGED: RefCell<Vec<Change>> = const { RefCell::new(Vec::new()) };
}

/// Strings changed by the last of [`CALLS`]. In xHarbour a function gets
/// the memory of the string itself and may write into it, so the change
/// shows in every variable that shares the string.
pub fn take_changed() -> Vec<Change> {
    CHANGED.take()
}

// Types of C (`HB_DYN_CTYPE_*` in hbdyn.ch): the kind in the lowest digit,
// 0x10 for unsigned, 0x100 for a pointer to it.
const CHAR: i64 = 1;
const SHORT: i64 = 2;
const INT: i64 = 3;
const LONG: i64 = 4;
const LLONG: i64 = 5;
const FLOAT: i64 = 6;
const DOUBLE: i64 = 7;
const BOOL: i64 = 8;
const VOID: i64 = 9;
const STRUCTURE: i64 = 10;
const UNSIGNED: i64 = 0x10;
const POINTER: i64 = 0x100;
const TYPE_MASK: i64 = 0xFFFF;

const ENC_UTF8: i64 = 0x1_0000;
const ENC_UTF16: i64 = 0x2_0000;
const ENC_RAW: i64 = 0x4_0000;
const ENC_MASK: i64 = 0xF_0000;
/// Not of hbdyn.ch: see [`take_changed`].
const OPT_WRITE_BACK: i64 = 0x1000_0000;
const OPT_NULLTERM: i64 = 0x100_0000;

/// Flags of DllCall(): the result is a `float` or a `double`.
const DC_RETVAL_MATH4: i64 = 0x100;
const DC_RETVAL_MATH8: i64 = 0x200;

/// Bytes after a buffer passed by reference, for functions that end a full
/// one with a NUL.
const SLACK: usize = 16;

/// What DllPrepareCall() found; a library it loaded goes with it.
struct Prepared {
    flags: i64,
    library: Option<usize>,
}

impl Drop for Prepared {
    fn drop(&mut self) {
        if let Some(library) = self.library {
            dynlib::free(library);
        }
    }
}

fn load(name: &[u8], ctx: &Ctx<'_>) -> usize {
    dynlib::load(&fs::os_path(name, ctx.settings.codepage))
}

/// `hb_libLoad( cName )`: a pointer, or NIL when there is no such library.
fn hb_lib_load(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let handle = lib_load(ctx, args)?;
    Ok(match &handle {
        Value::Pointer(p) if p.address() == 0 => Value::Nil,
        _ => handle,
    })
}

/// `DllLoad( cName )`, `LoadLibrary()`, `LibLoad()` of xHarbour: a null
/// pointer when there is no such library.
fn lib_load(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::pointer(match args.first() {
        Some(Value::String(name, _)) => load(name, ctx),
        _ => 0,
    }))
}

/// `hb_libFree( pLibrary )`: all copies of the pointer become null.
fn lib_free(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(match args.first() {
        Some(Value::Pointer(library)) => dynlib::free(library.release()),
        _ => false,
    }))
}

/// `hb_libError()`: why the last operation failed (empty on Windows).
fn lib_error(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string(dynlib::error_text().unwrap_or_default()))
}

fn get_last_error(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::int_put(dynlib::last_error().into()))
}

/// `SetLastError( nCode )`: returns the old code, as in xHarbour.
fn set_last_error(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let code = args.first().map_or(0, integer) as u32;
    Ok(Value::int_put(dynlib::set_last_error(code).into()))
}

/// The address of a function given by its name, also with the `A` of the
/// ANSI functions of Windows, or by its number.
fn find_function(library: usize, function: Option<&Value>) -> usize {
    match function {
        Some(Value::String(name, _)) => match dynlib::symbol(library, name) {
            0 => {
                let first = dynlib::last_error();
                match dynlib::symbol(library, &[name, b"A".as_slice()].concat()) {
                    0 => {
                        dynlib::set_last_error(first);
                        0
                    }
                    address => address,
                }
            }
            address => address,
        },
        Some(number) if number.is_numeric() => dynlib::ordinal(library, integer(number) as u16),
        _ => 0,
    }
}

/// `GetProcAddress( pLibrary, cName | nOrdinal )`.
fn get_proc_address(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let library = args.first().map_or(0, address);
    Ok(Value::pointer(find_function(library, args.get(1))))
}

fn address(value: &Value) -> usize {
    match value {
        Value::Pointer(pointer) => pointer.address(),
        _ => 0,
    }
}

/// `hb_itemGetNInt()`: numbers cut to whole ones, dates as their day.
fn integer(value: &Value) -> i64 {
    match value {
        Value::Int { value, .. } => *value,
        Value::Double { value, .. } => *value as i64,
        Value::Date(julian) | Value::Timestamp { julian, .. } => i64::from(*julian),
        Value::Logical(v) => i64::from(*v),
        _ => 0,
    }
}

fn real(value: &Value) -> f64 {
    value.as_f64().unwrap_or(0.0)
}

/// An integer cut to its C type.
fn cut(value: i64, ctype: i64) -> i64 {
    let long = if cfg!(windows) || usize::BITS == 32 { INT } else { LLONG };
    let kind = match ctype & 0xF {
        LONG => long,
        kind => kind,
    };
    match (kind, ctype & UNSIGNED != 0) {
        (CHAR, false) => i64::from(value as i8),
        (CHAR, true) => i64::from(value as u8),
        (SHORT, false) => i64::from(value as i16),
        (SHORT, true) => i64::from(value as u16),
        (INT, false) => i64::from(value as i32),
        (INT, true) => i64::from(value as u32),
        _ => value,
    }
}

/// The code page strings have in the system (`SET OSCODEPAGE`), if other
/// than that of the program.
fn os_page(settings: &Settings) -> Option<&'static Codepage> {
    let id = std::str::from_utf8(&settings.more.os_codepage).ok()?;
    codepage::find(id).filter(|page| *page != settings.codepage)
}

fn encode(text: &[u8], encoding: i64, settings: &Settings) -> Vec<u8> {
    match encoding {
        ENC_UTF8 => codepage::to_utf8(settings.codepage, text),
        ENC_UTF16 => {
            let utf8 = codepage::to_utf8(settings.codepage, text);
            String::from_utf8_lossy(&utf8)
                .encode_utf16()
                .flat_map(u16::to_ne_bytes)
                .collect()
        }
        ENC_RAW => text.to_vec(),
        _ => match os_page(settings) {
            Some(page) => codepage::translate(text, settings.codepage, page),
            None => text.to_vec(),
        },
    }
}

fn decode(bytes: &[u8], encoding: i64, settings: &Settings) -> Vec<u8> {
    match encoding {
        ENC_UTF8 => codepage::from_utf8(settings.codepage, bytes),
        ENC_UTF16 => {
            let units: Vec<u16> = bytes
                .chunks_exact(2)
                .map(|pair| u16::from_ne_bytes([pair[0], pair[1]]))
                .collect();
            codepage::from_utf8(settings.codepage, String::from_utf16_lossy(&units).as_bytes())
        }
        ENC_RAW => bytes.to_vec(),
        _ => match os_page(settings) {
            Some(page) => codepage::translate(bytes, page, settings.codepage),
            None => bytes.to_vec(),
        },
    }
}

/// The bytes at `address` up to the ending NUL.
///
/// # Safety
/// There must be such a text at the address.
unsafe fn read_text(address: usize, encoding: i64) -> Vec<u8> {
    let unit = if encoding == ENC_UTF16 { 2 } else { 1 };
    let start = address as *const u8;
    let mut length = 0;
    while (0..unit).any(|i| *start.add(length + i) != 0) {
        length += unit;
    }
    std::slice::from_raw_parts(start, length).to_vec()
}

/// A parameter while the function runs. The memory a pointer leads to is
/// here: `slot` for a number by reference, `buffer` for a text.
struct Param {
    ctype: i64,
    encoding: i64,
    null_term: bool,
    by_ref: bool,
    /// Characters of a text passed by reference.
    length: usize,
    slot: Box<[u64; 2]>,
    buffer: Vec<u64>,
}

impl Param {
    fn buffer_bytes(&self) -> &[u8] {
        let length = self.buffer.len() * 8;
        unsafe { std::slice::from_raw_parts(self.buffer.as_ptr().cast(), length) }
    }

    /// Copies a text with a NUL behind it into memory of its own.
    fn hold(&mut self, text: &[u8]) -> Arg {
        self.buffer = vec![0; (text.len() + SLACK).div_ceil(8)];
        let target: *mut u8 = self.buffer.as_mut_ptr().cast();
        unsafe { std::ptr::copy_nonoverlapping(text.as_ptr(), target, text.len()) };
        Arg::Int(target as usize as u64)
    }

    /// The parameter of the C function for a value (`hb_u64par()`).
    fn pass(&mut self, value: &Value, settings: &Settings) -> Arg {
        let arg = match self.ctype {
            FLOAT => Arg::Float(real(value) as f32),
            DOUBLE => Arg::Double(real(value)),
            BOOL => Arg::Int(u64::from(match value {
                Value::Logical(v) => *v,
                other => integer(other) != 0,
            })),
            t if (CHAR..=LONG).contains(&(t & !UNSIGNED)) => Arg::Int(cut(integer(value), t) as u64),
            t if t & !UNSIGNED == LLONG => Arg::Wide(integer(value) as u64),
            STRUCTURE => {
                let Value::String(bytes, _) = value else {
                    return Arg::Int(0);
                };
                self.length = bytes.len();
                return self.hold(bytes);
            }
            t if t & !UNSIGNED == CHAR | POINTER => {
                let text = match value {
                    Value::String(text, _) => text.as_ref(),
                    // The address of a text the program got elsewhere.
                    Value::Pointer(pointer) => return Arg::Int(pointer.address() as u64),
                    _ => return Arg::Int(0),
                };
                self.length = text.len();
                let text = encode(text, self.encoding, settings);
                return self.hold(&text);
            }
            t if t & POINTER != 0 => Arg::Int(address(value) as u64),
            _ => return Arg::Int(0),
        };
        if !self.by_ref {
            return arg;
        }
        self.slot[0] = match arg {
            Arg::Int(v) | Arg::Wide(v) => v,
            Arg::Double(v) => v.to_bits(),
            Arg::Float(v) => v.to_bits().into(),
        };
        Arg::Int(self.slot.as_ptr() as usize as u64)
    }

    /// The value of a parameter passed by reference after the call.
    fn back(&self, settings: &Settings) -> Value {
        // The function may have written another number of bytes than the
        // slot has; all is read by the type.
        let bits = unsafe { std::ptr::read_volatile(self.slot.as_ptr()) };
        let returned = |float| Returned { int: bits, float };
        match self.ctype {
            STRUCTURE => Value::string(&self.buffer_bytes()[..self.length]),
            t if t & !UNSIGNED == CHAR | POINTER => {
                if self.buffer.is_empty() {
                    return Value::Nil;
                }
                let start = self.buffer.as_ptr() as usize;
                if self.null_term {
                    let text = unsafe { read_text(start, self.encoding) };
                    return Value::string(decode(&text, self.encoding, settings));
                }
                let unit = if self.encoding == ENC_UTF16 { 2 } else { 1 };
                let bytes = self.buffer_bytes();
                let length = (self.length * unit).min(bytes.len());
                Value::string(decode(&bytes[..length], self.encoding, settings))
            }
            FLOAT => to_value(FLOAT, 0, returned(f32::from_bits(bits as u32).into()), settings),
            DOUBLE => to_value(DOUBLE, 0, returned(f64::from_bits(bits)), settings),
            t => to_value(t, self.encoding, returned(0.0), settings),
        }
    }
}

/// The value of a result (`hb_u64ret()`); an unknown type is a number.
fn to_value(ctype: i64, encoding: i64, result: Returned, settings: &Settings) -> Value {
    let int = result.int as i64;
    match ctype {
        VOID => Value::Nil,
        BOOL => Value::Logical(int as i32 != 0),
        FLOAT | DOUBLE => Value::double(result.float, settings.decimals),
        t if t & !UNSIGNED == CHAR | POINTER => match result.int as usize {
            0 => Value::string(""),
            start => Value::string(decode(&unsafe { read_text(start, encoding) }, encoding, settings)),
        },
        t if t & POINTER != 0 => Value::pointer(result.int as usize),
        t => {
            let value = cut(int, t);
            // An unsigned number of 64 bits may not fit.
            if t == LLONG | UNSIGNED && value < 0 {
                Value::double(value as u64 as f64, 0)
            } else {
                Value::int_put(value)
            }
        }
    }
}

/// The C type a value is passed as when the program names none
/// (`hb_hbtoctype()`).
fn default_type(value: &Value) -> i64 {
    match value {
        Value::Logical(_) => BOOL,
        Value::Int { .. } | Value::Date(_) => LONG,
        Value::Double { .. } => DOUBLE,
        Value::String(..) => CHAR | POINTER,
        Value::Pointer(_) => VOID | POINTER,
        Value::Nil => VOID,
        _ => 0,
    }
}

/// `hb_dynCall()`: calls the function with the arguments from `first` on;
/// `types` are the flags of each of them.
fn dyn_call(
    ctx: &mut Ctx<'_>,
    name: &str,
    function: usize,
    flags: i64,
    args: &[Value],
    first: usize,
    types: Option<&[i64]>,
) -> Result<Value, RtError> {
    if function == 0 {
        return Ok(Value::Nil);
    }
    let passed = args.get(first..).unwrap_or(&[]);
    if passed.len() > dynlib::MAX_PARAMS {
        return Err(RtError::base(gen::LIMIT, 2010, name, args));
    }
    let mut params = Vec::with_capacity(passed.len());
    let mut raw = Vec::with_capacity(passed.len());
    for (i, value) in passed.iter().enumerate() {
        let own = types.map_or(flags & !TYPE_MASK, |types| types.get(i).copied().unwrap_or(0));
        let given = own & TYPE_MASK;
        let mut param = Param {
            ctype: if given == 0 { default_type(value) } else { given },
            encoding: own & ENC_MASK,
            null_term: own & OPT_NULLTERM != 0,
            by_ref: matches!(ctx.refs.get(first + i), Some(Value::Ref(_))),
            length: 0,
            slot: Box::new([0; 2]),
            buffer: Vec::new(),
        };
        let mut arg = param.pass(value, ctx.settings);
        if given == 0 && !param.by_ref {
            if let Value::Int { value, .. } = value {
                // rHarbour rule: a handle of 64 bits kept in a number
                // reaches the function whole also on Windows.
                arg = Arg::Int(*value as u64);
            }
        }
        raw.push(arg);
        params.push(param);
    }
    let kind = flags & TYPE_MASK;
    let ret = match kind {
        FLOAT => Ret::Float,
        DOUBLE => Ret::Double,
        _ => Ret::Int,
    };
    let Some(result) = (unsafe { dynlib::call(function, &raw, ret) }) else {
        return Err(RtError::base(gen::UNSUPPORTED, 2010, name, args));
    };
    for (i, param) in params.iter().enumerate() {
        if param.by_ref {
            let value = param.back(ctx.settings);
            ctx.set_ref(first + i, value);
        } else if let (true, Value::String(text, _)) = (flags & OPT_WRITE_BACK != 0, &passed[i]) {
            let now = &param.buffer_bytes()[..param.length];
            if now != text.as_ref() {
                CHANGED.with_borrow_mut(|changed| changed.push((text.clone(), Value::string(now))));
            }
        }
    }
    Ok(to_value(kind, flags & ENC_MASK, result, ctx.settings))
}

/// `hb_DynCall( { cFunction, pLibrary | cLibrary [, nFlags [, nArgFlags,
/// ...]] } [, xArg, ...] )`; the array may hold a pointer of
/// `GetProcAddress()` instead of the first two. NIL when there is no such
/// function.
fn hb_dyn_call(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(Value::Array(target)) = args.first() else {
        return Ok(Value::Nil);
    };
    let target = ctx.heap.items(*target).to_vec();
    let mut loaded = 0;
    let (function, rest) = match target.as_slice() {
        [Value::String(name, _), library, rest @ ..] => {
            let handle = match library {
                Value::String(library, _) => {
                    loaded = load(library, ctx);
                    loaded
                }
                other => address(other),
            };
            (dynlib::symbol(handle, name), rest)
        }
        // rHarbour extension.
        [Value::Pointer(function), rest @ ..] => (function.address(), rest),
        _ => return Ok(Value::Nil),
    };
    let flags = rest.first().map_or(0, integer);
    let types: Option<Vec<i64>> = (rest.len() > 1).then(|| rest[1..].iter().map(integer).collect());
    let result = dyn_call(ctx, "HB_DYNCALL", function, flags, args, 1, types.as_deref());
    dynlib::free(loaded);
    result
}

/// A call of xHarbour's DllCall() family (`DllExec()`): the parameters go
/// by the types of the values; the result is a number.
fn dll_exec(
    ctx: &mut Ctx<'_>,
    name: &str,
    function: usize,
    flags: i64,
    args: &[Value],
    first: usize,
) -> Result<Value, RtError> {
    let result = match (flags & DC_RETVAL_MATH8 != 0, flags & DC_RETVAL_MATH4 != 0) {
        (true, _) => DOUBLE,
        (_, true) => FLOAT,
        _ => LLONG,
    };
    CHANGED.take();
    let result = dyn_call(ctx, name, function, result | ENC_RAW | OPT_WRITE_BACK, args, first, None)?;
    for (i, before) in args.iter().enumerate().skip(first) {
        // A logical or NIL passed by reference comes back as a number.
        if matches!(ctx.refs.get(i), Some(Value::Ref(_))) {
            match before {
                Value::Nil => ctx.set_ref(i, Value::int_put(0)),
                Value::Logical(_) => {
                    let now = ctx.heap.deref(&ctx.refs[i]);
                    ctx.set_ref(i, Value::int_put(integer(&now)));
                }
                _ => {}
            }
        }
    }
    // The upper half of the register has no meaning for a function of a
    // 32-bit result; -1 comes back as -1.
    Ok(match result {
        Value::Int { value, .. } if value >> 32 == 0 => Value::int_put(i64::from(value as i32)),
        other => other,
    })
}

/// `DllCall( cLibrary | pLibrary, nFlags, cFunction | nOrdinal [, xArg,
/// ...] )`: NIL when there is no such library or function.
fn dll_call(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (library, loaded) = match args.first() {
        Some(Value::String(name, _)) => {
            let library = load(name, ctx);
            (library, library)
        }
        other => (other.map_or(0, address), 0),
    };
    let function = find_function(library, args.get(2));
    let flags = args.get(1).map_or(0, integer);
    let result = dll_exec(ctx, "DLLCALL", function, flags, args, 3);
    dynlib::free(loaded);
    result
}

/// `__DllResult( cType )`: the flags of DllCall() for a function declared
/// with a result of this C type (hbdll.ch).
fn dll_result(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let name = match args.first() {
        Some(Value::String(name, _)) => name.to_ascii_uppercase(),
        _ => Vec::new(),
    };
    Ok(Value::int_put(match name.as_slice() {
        b"DOUBLE" => DC_RETVAL_MATH8,
        b"FLOAT" | b"SINGLE" => DC_RETVAL_MATH4,
        _ => 0,
    }))
}

/// `CallDll( pFunction [, xArg, ...] )`: a function by its address.
fn call_dll(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let function = args.first().map_or(0, address);
    dll_exec(ctx, "CALLDLL", function, 0, args, 1)
}

/// `DllPrepareCall( cLibrary | pLibrary, nFlags, cFunction | nOrdinal )`:
/// a pointer for DllExecuteCall(). Error 2010 when it is not found
/// (Harbour; xHarbour shows a message box).
fn dll_prepare_call(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let error = |text: &str| RtError::base(gen::ARG, 2010, "DLLPREPARECALL", args).with_description(text);
    let (library, owned) = match args.first() {
        Some(Value::String(name, _)) => {
            let library = load(name, ctx);
            (library, true)
        }
        other => (other.map_or(0, address), false),
    };
    if library == 0 {
        return Err(error(if owned { "Invalid library name" } else { "Invalid library handle" }));
    }
    let prepared = Prepared {
        flags: args.get(1).map_or(0, integer),
        library: owned.then_some(library),
    };
    match find_function(library, args.get(2)) {
        0 => Err(error("Invalid function name")),
        function => Ok(Value::Pointer(Rc::new(Pointer::owning(function, prepared)))),
    }
}

/// `DllExecuteCall( pPrepared [, xArg, ...] )`.
fn dll_execute_call(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(Value::Pointer(pointer)) = args.first() else {
        return Ok(Value::Nil);
    };
    match pointer.with(|prepared: &Prepared| prepared.flags) {
        Some(flags) => dll_exec(ctx, "DLLEXECUTECALL", pointer.address(), flags, args, 1),
        None => Ok(Value::Nil),
    }
}
