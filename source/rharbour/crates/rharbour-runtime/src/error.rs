//! Runtime errors and the xHarbour `Error` object.
//!
//! A failing operation returns an [`RtError`]; the VM turns it into an
//! `Error` object on the heap and hands it to the error block, as
//! `hb_errLaunch()` in xHarbour's `source/vm/errorapi.c` does.

use crate::heap::Heap;
use crate::lang::Language;
use crate::value::Value;
use std::fmt;

/// Generic error codes (`include/error.ch`).
pub mod gen {
    pub const ARG: u16 = 1;
    pub const BOUND: u16 = 2;
    pub const STROVERFLOW: u16 = 3;
    pub const NUMOVERFLOW: u16 = 4;
    pub const ZERODIV: u16 = 5;
    pub const NUMERR: u16 = 6;
    pub const SYNTAX: u16 = 7;
    pub const NOFUNC: u16 = 12;
    pub const NOMETHOD: u16 = 13;
    pub const NOVAR: u16 = 14;
    pub const NOALIAS: u16 = 15;
    pub const NOVARMETHOD: u16 = 16;
    pub const BADALIAS: u16 = 17;
    pub const DUPALIAS: u16 = 18;
    pub const NOOBJECT: u16 = 19;
    pub const CREATE: u16 = 20;
    pub const OPEN: u16 = 21;
    pub const READ: u16 = 23;
    pub const WRITE: u16 = 24;
    pub const UNSUPPORTED: u16 = 30;
    pub const LIMIT: u16 = 31;
    pub const CORRUPTION: u16 = 32;
    pub const DATATYPE: u16 = 33;
    pub const DATAWIDTH: u16 = 34;
    pub const NOTABLE: u16 = 35;
    pub const NOORDER: u16 = 36;
    pub const SHARED: u16 = 37;
    pub const UNLOCKED: u16 = 38;
    pub const READONLY: u16 = 39;
    pub const APPENDLOCK: u16 = 40;
    pub const LOCK: u16 = 41;
}

/// Error flags (`EF_*` in `include/error.ch`).
pub mod flags {
    pub const CAN_RETRY: u8 = 1;
    pub const CAN_SUBSTITUTE: u8 = 2;
    pub const CAN_DEFAULT: u8 = 4;
}

/// Severity levels (`ES_*` in `include/error.ch`).
pub mod severity {
    pub const WARNING: u16 = 1;
    pub const ERROR: u16 = 2;
}

#[derive(Clone, Debug, PartialEq)]
pub struct RtError {
    pub gen_code: u16,
    pub subsystem: &'static str,
    pub sub_code: u16,
    pub description: Box<str>,
    pub operation: Box<str>,
    pub args: Vec<Value>,
    /// `EF_*` flags. An error with [`flags::CAN_SUBSTITUTE`] is launched
    /// by `hb_errLaunchSubst()`: the value of the error block replaces the
    /// result of the failed operation.
    pub flags: u8,
    pub severity: u16,
    /// Code of the system; an `HRESULT` is shown with its sign.
    pub os_code: u32,
    pub file_name: Box<str>,
    /// Result of the failed operation once the error block returns,
    /// whatever the block gives back (`MOD()` after a zero division).
    pub result: Option<Box<Value>>,
    /// Texts of Windows in its code page, shown instead of those above.
    pub native: Option<Box<Native>>,
}

/// Texts of an error given by a foreign component.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Native {
    pub subsystem: Option<Vec<u8>>,
    pub description: Option<Vec<u8>>,
    pub file_name: Option<Vec<u8>>,
}

impl RtError {
    /// A BASE subsystem error with the standard description of `gen_code`
    /// and no flags (`hb_errRT_BASE()`).
    pub fn base(
        gen_code: u16,
        sub_code: u16,
        operation: impl Into<String>,
        args: &[Value],
    ) -> Self {
        Self {
            gen_code,
            subsystem: "BASE",
            sub_code,
            description: description(gen_code).into(),
            operation: operation.into().into_boxed_str(),
            args: args.to_vec(),
            flags: 0,
            severity: severity::ERROR,
            os_code: 0,
            file_name: "".into(),
            result: None,
            native: None,
        }
    }

    /// A BASE error whose result can be substituted
    /// (`hb_errRT_BASE_Subst()`).
    pub fn subst(
        gen_code: u16,
        sub_code: u16,
        operation: impl Into<String>,
        args: &[Value],
    ) -> Self {
        Self::base(gen_code, sub_code, operation, args).with_flags(flags::CAN_SUBSTITUTE)
    }

    /// An argument error (EG_ARG) whose result can be substituted, the
    /// usual error of operators and library functions.
    pub fn arg(sub_code: u16, operation: &str, args: &[Value]) -> Self {
        Self::subst(gen::ARG, sub_code, operation, args)
    }

    pub fn with_flags(mut self, flags: u8) -> Self {
        self.flags = flags;
        self
    }

    pub fn with_result(mut self, value: Value) -> Self {
        self.result = Some(Box::new(value));
        self
    }

    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into().into_boxed_str();
        self
    }

    pub fn can_substitute(&self) -> bool {
        self.flags & flags::CAN_SUBSTITUTE != 0
    }
}

/// English descriptions from xHarbour's `source/lang/msgen.c`.
pub fn description(gen_code: u16) -> &'static str {
    const TEXTS: [&str; 52] = [
        "Unknown error",
        "Argument error",
        "Bound error",
        "String overflow",
        "Numeric overflow",
        "Zero divisor",
        "Numeric error",
        "Syntax error",
        "Operation too complex",
        "",
        "",
        "Memory low",
        "Undefined function",
        "No exported method",
        "Variable does not exist",
        "Alias does not exist",
        "No exported variable",
        "Illegal characters in alias",
        "Alias already in use",
        "",
        "Create error",
        "Open error",
        "Close error",
        "Read error",
        "Write error",
        "Print error",
        "",
        "",
        "",
        "",
        "Operation not supported",
        "Limit exceeded",
        "Corruption detected",
        "Data type error",
        "Data width error",
        "Workarea not in use",
        "Workarea not indexed",
        "Exclusive required",
        "Lock required",
        "Write not allowed",
        "Append lock failed",
        "Lock Failure",
        "",
        "",
        "",
        "",
        "array access",
        "array assign",
        "array dimension",
        "not an array",
        "conditional",
        "Invalid self",
    ];
    TEXTS
        .get(usize::from(gen_code))
        .copied()
        .unwrap_or("Unknown error")
}

/// Instance variables of the `Error` class (`HB_TERROR_*` in xHarbour).
pub mod field {
    pub const ARGS: usize = 0;
    pub const CANDEFAULT: usize = 1;
    pub const CANRETRY: usize = 2;
    pub const CANSUBST: usize = 3;
    pub const CARGO: usize = 4;
    pub const DESCRIPTION: usize = 5;
    pub const FILENAME: usize = 6;
    pub const GENCODE: usize = 7;
    pub const OPERATION: usize = 8;
    pub const OSCODE: usize = 9;
    pub const SEVERITY: usize = 10;
    pub const SUBCODE: usize = 11;
    pub const SUBSYSTEM: usize = 12;
    pub const TRIES: usize = 13;
    pub const FLAGS: usize = 14;
    pub const PROCNAME: usize = 15;
    pub const PROCLINE: usize = 16;
    pub const MODULENAME: usize = 17;
    pub const CALLSTACK: usize = 18;
    pub const COUNT: usize = 19;
}

/// The class of an object value: the built-in `Error` class or a class of
/// the VM's class engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Error,
    /// A class of the class engine, by handle (from 1).
    User(u16),
    /// A super object (`::Super`): the object, its only field, seen as
    /// an instance of the class of the handle.
    Super(u16),
}

/// Instance variables of a new `Error` object as `hb_errClassCreate()`
/// creates them: NIL, except the xHarbour additions.
pub fn new_error_fields() -> Vec<Value> {
    let mut fields = vec![Value::Nil; field::COUNT];
    fields[field::PROCNAME] = Value::string("");
    fields[field::PROCLINE] = Value::int_put(0);
    fields[field::MODULENAME] = Value::string("");
    fields
}

/// Where an error happened: `ProcName`, `ProcLine` and `ModuleName` of the
/// new object.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ErrorPlace {
    pub procedure: String,
    pub line: u32,
    pub module: String,
}

/// Fills a new `Error` object from a runtime error (`hb_errRT_New()`).
/// `args` is the array of arguments, or NIL. The standard descriptions are
/// in the language of the program.
pub fn error_fields(error: &RtError, args: Value, place: &ErrorPlace, language: &Language) -> Vec<Value> {
    let mut fields = new_error_fields();
    fields[field::SEVERITY] = Value::int_put(i64::from(error.severity));
    fields[field::SUBSYSTEM] = Value::string(error.subsystem.as_bytes());
    fields[field::GENCODE] = Value::int_put(i64::from(error.gen_code));
    fields[field::SUBCODE] = Value::int_put(i64::from(error.sub_code));
    fields[field::DESCRIPTION] = Value::string(language.error_description(error.gen_code, &error.description));
    fields[field::OPERATION] = Value::string(language.error_operation(&error.operation));
    fields[field::OSCODE] = Value::int_put(i64::from(error.os_code as i32));
    if !error.file_name.is_empty() {
        fields[field::FILENAME] = Value::string(error.file_name.as_bytes());
    }
    if let Some(native) = &error.native {
        let texts = [
            (field::SUBSYSTEM, &native.subsystem),
            (field::DESCRIPTION, &native.description),
            (field::FILENAME, &native.file_name),
        ];
        for (index, text) in texts {
            if let Some(text) = text {
                fields[index] = Value::string(text.as_slice());
            }
        }
    }
    set_flags(&mut fields, error.flags);
    fields[field::ARGS] = args;
    fields[field::PROCNAME] = Value::string(place.procedure.as_bytes());
    fields[field::PROCLINE] = Value::int_put(i64::from(place.line));
    fields[field::MODULENAME] = Value::string(place.module.as_bytes());
    fields
}

/// `hb_errPutFlags()`: the flags and the three logical fields.
pub fn set_flags(fields: &mut [Value], value: u8) {
    let value = value & (flags::CAN_RETRY | flags::CAN_SUBSTITUTE | flags::CAN_DEFAULT);
    fields[field::FLAGS] = Value::int_put(i64::from(value));
    fields[field::CANRETRY] = Value::Logical(value & flags::CAN_RETRY != 0);
    fields[field::CANDEFAULT] = Value::Logical(value & flags::CAN_DEFAULT != 0);
    fields[field::CANSUBST] = Value::Logical(value & flags::CAN_SUBSTITUTE != 0);
}

/// `hb_arrayGetNI()` of a field: numbers as integers, anything else 0.
pub fn number_field(fields: &[Value], index: usize) -> i64 {
    fields[index].as_f64().map_or(0, |n| n as i64)
}

/// `hb_arrayGetCPtr()` of a field: strings, anything else "".
pub fn string_field(fields: &[Value], index: usize) -> Vec<u8> {
    match &fields[index] {
        Value::String(s, _) => s.to_vec(),
        _ => Vec::new(),
    }
}

/// CStr() of xHarbour's `source/rtl/cstr.prg`, used in the argument list
/// of the default error handler.
pub fn cstr(value: &Value, heap: &Heap) -> Vec<u8> {
    match value {
        Value::Nil => b"NIL".to_vec(),
        Value::Logical(v) => if *v { b".T." } else { b".F." }.to_vec(),
        Value::Block(_) => b"{|| Block }".to_vec(),
        Value::Date(julian) => crate::date::to_dtos(*julian).to_vec(),
        Value::Array(a) => format!("{{ Array of {} Items }}", heap.len(*a)).into_bytes(),
        Value::Object(o) => format!("{{ {} Object }}", heap.class_name(*o)).into_bytes(),
        Value::Hash(h) => format!("{{ Hash of {} Items }}", heap.hash(*h).len()).into_bytes(),
        _ => value.to_display_bytes(&Default::default()),
    }
}

/// The message of DefError(): ErrorMessage() and Arguments() of
/// `source/rtl/errorsys.prg`, with the DOS error last.
pub fn default_message(fields: &[Value], heap: &Heap) -> Vec<u8> {
    let severity = number_field(fields, field::SEVERITY);
    let mut text = Vec::new();
    text.extend_from_slice(if severity > i64::from(severity::WARNING) {
        b"Error "
    } else {
        b"Warning "
    });
    match &fields[field::SUBSYSTEM] {
        Value::String(s, _) => text.extend_from_slice(s),
        _ => text.extend_from_slice(b"???"),
    }
    if fields[field::SUBCODE].is_numeric() {
        text.extend_from_slice(format!("/{}", number_field(fields, field::SUBCODE)).as_bytes());
    } else {
        text.extend_from_slice(b"/???");
    }
    if let Value::String(s, _) = &fields[field::DESCRIPTION] {
        text.extend_from_slice(b"  ");
        text.extend_from_slice(s);
    }
    let file_name = string_field(fields, field::FILENAME);
    let operation = string_field(fields, field::OPERATION);
    if !is_empty_text(&file_name) {
        text.extend_from_slice(b": ");
        text.extend_from_slice(&file_name);
    } else if !is_empty_text(&operation) {
        text.extend_from_slice(b": ");
        text.extend_from_slice(&operation);
    }
    if let Value::Array(args) = &fields[field::ARGS] {
        text.extend_from_slice(b" Arguments: (");
        for (i, arg) in heap.items(*args).iter().enumerate() {
            text.extend_from_slice(
                format!(" [{:>2}] = Type: {}", i + 1, arg.type_letter()).as_bytes(),
            );
            if !matches!(arg, Value::Nil) {
                text.extend_from_slice(b" Val: ");
                text.extend_from_slice(&cstr(arg, heap));
            }
        }
        text.push(b')');
    }
    let os_code = number_field(fields, field::OSCODE);
    if os_code != 0 {
        text.extend_from_slice(format!(" (DOS Error {os_code})").as_bytes());
    }
    text
}

/// Empty() of a string: nothing but blanks.
fn is_empty_text(text: &[u8]) -> bool {
    text.iter()
        .all(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
}

impl fmt::Display for RtError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Error {}/{}  {}",
            self.subsystem, self.sub_code, self.description
        )?;
        if !self.file_name.is_empty() {
            write!(f, ": {}", self.file_name)
        } else if !self.operation.is_empty() {
            write!(f, ": {}", self.operation)
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_follows_def_error() {
        let mut heap = Heap::new();
        let error = RtError::arg(1081, "+", &[]);
        let args = heap.array(vec![Value::int_const(1), Value::string("a"), Value::Nil]);
        let fields = error_fields(&error, args, &ErrorPlace::default(), &Language::default());
        assert_eq!(
            String::from_utf8(default_message(&fields, &heap)).unwrap(),
            "Error BASE/1081  Argument error: + Arguments: ( [ 1] = Type: N Val:          1 [ 2] = Type: C Val: a [ 3] = Type: U)"
        );
        assert_eq!(fields[field::CANSUBST], Value::Logical(true));
    }

    #[test]
    fn low_severity_is_a_warning() {
        let heap = Heap::new();
        let mut fields = new_error_fields();
        fields[field::SUBSYSTEM] = Value::string("MYSYS");
        fields[field::SUBCODE] = Value::int_put(7);
        assert_eq!(default_message(&fields, &heap), b"Warning MYSYS/7");
    }
}
