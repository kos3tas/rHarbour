//! Built-in functions. Each entry names the reference it follows.

use crate::error::RtError;
use crate::numfmt;
use crate::value::Value;
use crate::{Builtin, Ctx};

mod array;
mod cdp;
mod clipper;
mod console;
mod ct;
mod ctwin;
mod datehb;
mod dates;
mod digest;
mod args;
mod extra;
mod files;
pub mod dll;
mod hash;
mod hb;
mod hbcom;
mod inet;
mod json;
mod keys;
mod pscript;
mod math;
mod nanforum;
pub mod memo;
mod paths;
mod process;
mod regex;
mod set;
mod six;
mod string;
mod stringhb;
mod system;
mod zip;
mod ziparc;
mod transform;
mod unicode;
pub mod valexp;
mod vfile;
mod xhb;

pub use ct::State as CtState;
pub(crate) use digest::crc32;
pub use math::{num_round, parse_number, Parsed};

const FUNCTIONS: &[(&str, Builtin)] = &[
    ("STR", str),
    ("VALTYPE", valtype),
    ("__SWITCHEQ", switch_eq),
    ("__ALIASTEXT", alias_text),
    ("HB_DEFAULT", hb_default),
    ("HB_DEFAULTVALUE", hb_default_value),
    ("LEN", len),
    ("EMPTY", empty),
    ("HB_ISNIL", is_nil),
    ("HB_ISNUMERIC", is_numeric),
    ("HB_ISLOGICAL", is_logical),
    ("HB_ISDATE", is_date),
    ("HB_ISDATETIME", is_date),
    ("HB_ISTIMESTAMP", is_timestamp),
    ("HB_ISBLOCK", is_block),
    ("HB_ISPOINTER", is_pointer),
    ("HB_ISSTRING", is_string),
    ("HB_ISCHAR", is_char),
    ("HB_ISMEMO", is_memo),
    ("HB_ISARRAY", is_array),
    ("HB_ISOBJECT", is_object),
    ("HB_ISHASH", is_hash),
    ("HB_ISNULL", is_null),
];

/// Arguments of an error as `hb_paramError()` lists them: exactly `n`
/// values, NIL for the missing ones.
pub fn param_errors(args: &[Value], n: usize) -> Vec<Value> {
    (0..n)
        .map(|i| args.get(i).cloned().unwrap_or(Value::Nil))
        .collect()
}

/// All built-in functions by upper-case name.
pub fn builtins() -> impl Iterator<Item = (&'static str, Builtin)> {
    FUNCTIONS
        .iter()
        .chain(array::FUNCTIONS)
        .chain(cdp::FUNCTIONS)
        .chain(clipper::FUNCTIONS)
        .chain(console::FUNCTIONS)
        .chain(ctwin::FUNCTIONS)
        .chain(math::FUNCTIONS)
        .chain(memo::FUNCTIONS)
        .chain(nanforum::FUNCTIONS)
        .chain(xhb::FUNCTIONS)
        .chain(datehb::FUNCTIONS)
        .chain(dates::FUNCTIONS)
        .chain(digest::FUNCTIONS)
        .chain(args::FUNCTIONS)
        .chain(extra::FUNCTIONS)
        .chain(files::FUNCTIONS)
        .chain(dll::FUNCTIONS)
        .chain(hash::FUNCTIONS)
        .chain(hb::FUNCTIONS)
        .chain(hbcom::FUNCTIONS)
        .chain(inet::FUNCTIONS)
        .chain(json::FUNCTIONS)
        .chain(keys::FUNCTIONS)
        .chain(paths::FUNCTIONS)
        .chain(process::FUNCTIONS)
        .chain(pscript::FUNCTIONS)
        .chain(regex::FUNCTIONS)
        .chain(set::FUNCTIONS)
        .chain(six::FUNCTIONS)
        .chain(stringhb::FUNCTIONS)
        .chain(system::FUNCTIONS)
        .chain(zip::FUNCTIONS)
        .chain(ziparc::FUNCTIONS)
        .chain(string::FUNCTIONS)
        .chain(transform::FUNCTIONS)
        .chain(unicode::FUNCTIONS)
        .chain(valexp::FUNCTIONS)
        .chain(vfile::FUNCTIONS)
        .chain(ct::FUNCTIONS.iter().flat_map(|table| table.iter()))
        .copied()
}

/// Str( nNumber, [nLength], [nDecimals], [lLtrim] ) (`source/rtl/str.c`).
/// The number must be a real number; the length and decimals take any
/// numeric argument (a date, a one-character string). With four
/// arguments a bad length or decimals is ignored.
fn str(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let error = || RtError::arg(1099, "STR", &param_errors(args, 3));
    let Some((num, width, decimals)) = args.first().and_then(Value::num) else {
        return Err(error());
    };
    let count = args.len();
    let number_arg = |index: usize| -> Result<Option<i64>, RtError> {
        if index >= count {
            return Ok(None);
        }
        match args[index].param_num() {
            Some(n) => Ok(Some(n as i64)),
            None if count < 4 => Err(error()),
            None => Ok(None),
        }
    };
    let width_arg = number_arg(1)?;
    let dec_arg = number_arg(2)?.filter(|&d| d != 0);
    let ltrim = matches!(args.get(3), Some(Value::Logical(true)));
    // Str() ignores SET FIXED.
    let text = numfmt::item_str(num, width, decimals, None, width_arg, dec_arg);
    if ltrim {
        let start = text.iter().position(|&b| b != b' ').unwrap_or(text.len());
        return Ok(Value::string(&text[start..]));
    }
    if let (Some(w), Some(d)) = (width_arg, dec_arg) {
        if w == d + 1 {
            return Ok(Value::string(vec![b'*'; w.max(0) as usize]));
        }
    }
    Ok(Value::string(text))
}

/// A test of SWITCH with a string CASE of another length than one, as
/// Harbour compares (`hb_vmSwitch`): strings exactly, integers by value, a
/// one-character string against an integer by its code; other values do
/// not match.
fn switch_eq(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let equal = match (args.first(), args.get(1)) {
        (Some(Value::String(a, _)), Some(Value::String(b, _))) => a == b,
        (Some(Value::Int { value, .. }), Some(Value::Int { value: c, .. })) => value == c,
        (Some(Value::String(a, _)), Some(Value::Int { value: c, .. })) if a.len() == 1 => {
            i64::from(a[0]) == *c
        }
        _ => false,
    };
    Ok(Value::Logical(equal))
}

/// `__AliasText( xAlias, cField )`: the macro text of `(xAlias)->&cField`.
/// A field that is no string goes back as it is, an error of the macro.
fn alias_text(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let field = args.get(1).cloned().unwrap_or(Value::Nil);
    let Value::String(name, _) = &field else {
        return Ok(field);
    };
    let mut text = match args.first() {
        Some(Value::String(alias, _)) => alias.to_vec(),
        Some(alias) if alias.is_numeric() => {
            format!("({})", alias.as_f64().unwrap_or(0.0) as i64).into_bytes()
        }
        _ => return Err(RtError::base(crate::error::gen::ARG, 1065, "&", args)),
    };
    text.extend_from_slice(b"->");
    text.extend_from_slice(name);
    Ok(Value::string(text))
}

/// Type of a value as Harbour's `hb_itemTypeCmp()` compares it: numbers
/// alike, memos as strings, objects as arrays.
fn type_class(value: &Value) -> char {
    match value.type_letter() {
        'M' => 'C',
        'O' => 'A',
        c => c,
    }
}

/// hb_Default( @xVar, xDefault ): sets the variable to `xDefault` when its
/// type differs (Harbour `src/rtl/hbdef.c`).
fn hb_default(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if let Some(default) = args.get(1) {
        let current = args.first().unwrap_or(&Value::Nil);
        if type_class(current) != type_class(default) {
            ctx.set_ref(0, default.clone());
        }
    }
    Ok(Value::Nil)
}

/// hb_DefaultValue( xValue, xDefault ): `xDefault` when the type of the
/// value differs.
fn hb_default_value(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let value = args.first().cloned().unwrap_or(Value::Nil);
    match args.get(1) {
        Some(default) if type_class(&value) != type_class(default) => Ok(default.clone()),
        _ => Ok(value),
    }
}

/// ValType( xValue ).
fn valtype(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let letter = args.first().map_or('U', Value::type_letter);
    Ok(Value::string([letter as u8]))
}

// Type tests of `source/rtl/valtype.c`. `HB_ISDATETIME()` takes a plain
// date too (`hb_param( n, HB_IT_DATETIME )` matches either flag);
// `HB_ISARRAY()` is false for an object.

fn type_test(args: &[Value], test: fn(&Value) -> bool) -> Result<Value, RtError> {
    Ok(Value::Logical(args.first().is_some_and(test)))
}

fn is_nil(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(matches!(args.first(), None | Some(Value::Nil))))
}

fn is_numeric(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    type_test(args, Value::is_numeric)
}

fn is_logical(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    type_test(args, |v| matches!(v, Value::Logical(_)))
}

fn is_date(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    type_test(args, |v| matches!(v, Value::Date(_) | Value::Timestamp { .. }))
}

fn is_timestamp(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    type_test(args, |v| matches!(v, Value::Timestamp { .. }))
}

fn is_block(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    type_test(args, |v| matches!(v, Value::Block(_)))
}

fn is_pointer(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    type_test(args, |v| matches!(v, Value::Func(_) | Value::Pointer(_)))
}

fn is_string(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    type_test(args, |v| matches!(v, Value::String(..)))
}

fn is_char(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    type_test(args, |v| matches!(v, Value::String(_, false)))
}

fn is_memo(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    type_test(args, |v| matches!(v, Value::String(_, true)))
}

fn is_array(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    type_test(args, |v| matches!(v, Value::Array(_)))
}

fn is_object(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    type_test(args, |v| matches!(v, Value::Object(_)))
}

fn is_hash(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    type_test(args, |v| matches!(v, Value::Hash(_)))
}

/// HB_IsNull( cString | aArray | hHash ): .T. when empty; another type
/// is error 1111.
fn is_null(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let empty = match args.first() {
        Some(Value::String(s, _)) => s.is_empty(),
        Some(Value::Array(a)) => ctx.heap.len(*a) == 0,
        Some(Value::Hash(h)) => ctx.heap.hash(*h).is_empty(),
        _ => return Err(RtError::arg(1111, "HB_ISNULL", &param_errors(args, 1))),
    };
    Ok(Value::Logical(empty))
}

/// Len( cString | aArray ): bytes of a string, elements of an array
/// (instance variables of an object).
fn len(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match args.first() {
        Some(Value::String(s, _)) => Ok(Value::int_push(s.len() as i64)),
        Some(Value::Array(a)) => Ok(Value::int_push(ctx.heap.len(*a) as i64)),
        Some(Value::Hash(h)) => Ok(Value::int_push(ctx.heap.hash(*h).len() as i64)),
        Some(Value::Object(o)) => Ok(Value::int_push(ctx.heap.object(*o).fields.len() as i64)),
        _ => Err(RtError::arg(1111, "LEN", args)),
    }
}

/// Empty( xValue ) (`source/rtl/empty.c`). Objects are arrays of their
/// instance variables in xHarbour.
fn empty(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let empty = match args.first() {
        None | Some(Value::Nil) => true,
        Some(Value::Logical(v)) => !v,
        Some(Value::Int { value, .. }) => *value == 0,
        Some(Value::Double { value, .. }) => *value == 0.0,
        Some(Value::Date(julian)) => *julian == 0,
        Some(Value::Timestamp { julian, millis }) => *julian == 0 && *millis == 0,
        Some(Value::String(s, _)) => string::is_blank(s),
        Some(Value::Array(a)) => ctx.heap.len(*a) == 0,
        Some(Value::Object(o)) => ctx.heap.object(*o).fields.is_empty(),
        Some(Value::Hash(h)) => ctx.heap.hash(*h).is_empty(),
        Some(Value::Block(_) | Value::Func(_)) => false,
        Some(Value::Pointer(pointer)) => pointer.address() == 0,
        Some(Value::Ref(cell)) => {
            let value = ctx.heap.cell(*cell).clone();
            return empty(ctx, &[value]);
        }
    };
    Ok(Value::Logical(empty))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Heap, Settings};

    fn call(f: Builtin, args: &[Value]) -> (Result<Value, RtError>, String) {
        let mut settings = Settings::default();
        let mut out = Vec::new();
        let mut heap = Heap::new();
        let result = f(
            &mut Ctx {
                settings: &mut settings,
                heap: &mut heap,
                out: &mut out,
                refs: &[],
                files: &mut crate::fs::Files::default(),
                gt: &mut crate::gt::Gt::default(),
            },
            args,
        );
        (result, String::from_utf8(out).unwrap())
    }

    #[test]
    fn str_function() {
        let text = |args: &[Value]| match call(str, args).0.unwrap() {
            Value::String(s, _) => String::from_utf8(s.to_vec()).unwrap(),
            other => panic!("{other:?}"),
        };
        assert_eq!(text(&[Value::int_const(42)]), "        42");
        assert_eq!(
            text(&[
                Value::double(123.456, 3),
                Value::int_const(8),
                Value::int_const(2)
            ]),
            "  123.46"
        );
        assert_eq!(text(&[Value::int_const(42), Value::int_const(5)]), "   42");
        assert_eq!(
            text(&[Value::int_const(123456), Value::int_const(3)]),
            "***"
        );
        assert!(call(str, &[Value::string("x")]).0.is_err());
    }

    #[test]
    fn valtype_and_len() {
        assert_eq!(
            call(valtype, &[Value::int_const(1)]).0.unwrap(),
            Value::string("N")
        );
        assert_eq!(call(valtype, &[]).0.unwrap(), Value::string("U"));
        assert_eq!(
            call(len, &[Value::string("abc")]).0.unwrap(),
            Value::int_push(3)
        );
    }
}
