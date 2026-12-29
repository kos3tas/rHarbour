//! Values as text and back: `hb_CStr()`, `hb_StrToExp()` and the parts of
//! `hb_ValToExp()` for simple values (`src/rtl/cstr.prg`, `strtoexp.c`,
//! `valtoexp.prg` of Harbour), and the serialized form of simple values
//! (`source/rtl/hbsrlraw.c` of xHarbour). Arrays, hashes and objects are
//! walked by the VM, which knows the classes.

use super::datehb::to_iso_short;
use super::param_errors;
use crate::date::{self, MILLIS_PER_DAY};
use crate::error::RtError;
use crate::value::Value;
use crate::{Builtin, Ctx, Settings};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("HB_CSTR", hb_cstr),
    ("HB_VALTOSTR", hb_valtostr),
    ("HB_STRTOEXP", hb_strtoexp),
    ("HB_CREATELEN8", hb_createlen8),
    ("HB_GETLEN8", hb_getlen8),
    ("HB_SERIALIZESIMPLE", hb_serializesimple),
    ("HB_DESERIALIZESIMPLE", hb_deserializesimple),
    ("HB_SERIALNEXT", hb_serialnext),
    ("HB_DESERIALBEGIN", hb_deserialbegin),
    ("__VMITEMID", vm_itemid),
];

/// A string as a literal: `"…"`, `'…'` or `[…]`, whichever the text does
/// not use, else `e"…"` with escapes (also when `escape` asks for it).
pub fn str_to_exp(text: &[u8], escape: bool) -> Vec<u8> {
    let has = |c: u8| text.contains(&c);
    let control = has(b'\r') || has(b'\n') || has(0);
    let (open, close) = match (has(b'"'), has(b'\''), has(b']')) {
        _ if control || escape => (b'e', b'"'),
        (false, ..) => (b'"', b'"'),
        (_, false, _) => (b'\'', b'\''),
        (.., false) => (b'[', b']'),
        _ => (b'e', b'"'),
    };
    let mut out = vec![open];
    if open != b'e' {
        out.extend_from_slice(text);
    } else {
        out.push(b'"');
        for &c in text {
            match c {
                b'\r' => out.extend_from_slice(b"\\r"),
                b'\n' => out.extend_from_slice(b"\\n"),
                0 => out.extend_from_slice(b"\\000"),
                b'\\' | b'"' => out.extend_from_slice(&[b'\\', c]),
                _ => out.push(c),
            }
        }
    }
    out.push(close);
    out
}

fn date_literal(julian: i32) -> Vec<u8> {
    if julian == 0 {
        return b"0d00000000".to_vec();
    }
    [b"0d".as_slice(), &date::to_dtos(julian)].concat()
}

/// A simple value as an expression that gives it back; `None` for arrays,
/// hashes and objects.
pub fn simple_to_exp(value: &Value, settings: &Settings) -> Option<Vec<u8>> {
    Some(match value {
        Value::Nil => b"NIL".to_vec(),
        Value::String(text, _) => str_to_exp(text, false),
        Value::Logical(true) => b".T.".to_vec(),
        Value::Logical(false) => b".F.".to_vec(),
        Value::Int { .. } | Value::Double { .. } => {
            value.to_display_bytes(settings).trim_ascii_start().to_vec()
        }
        Value::Date(julian) => date_literal(*julian),
        Value::Timestamp { julian, millis } => {
            format!("t\"{}\"", to_iso_short(*julian, *millis)).into_bytes()
        }
        Value::Block(_) => b"{|| ... }".to_vec(),
        Value::Array(_) | Value::Hash(_) | Value::Object(_) | Value::Ref(_) => return None,
        Value::Func(_) => b"<symbol>".to_vec(),
        Value::Pointer(_) => b"<pointer>".to_vec(),
    })
}

/// hb_CStr( xValue ): a value as text, strings as they are, numbers with
/// the spaces of Str().
fn hb_cstr(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let value = args.first().unwrap_or(&Value::Nil);
    Ok(match value {
        Value::String(..) => value.clone(),
        Value::Int { .. } | Value::Double { .. } => {
            Value::string(value.to_display_bytes(ctx.settings))
        }
        Value::Object(o) => Value::string(format!("{{ {} Object }}", ctx.heap.class_name(*o))),
        Value::Array(a) => {
            Value::string(format!("{{ Array of {} Items }}", ctx.heap.items(*a).len()))
        }
        Value::Hash(h) => {
            Value::string(format!("{{ Hash of {} Items }}", ctx.heap.hash(*h).len()))
        }
        _ => Value::string(simple_to_exp(value, ctx.settings).unwrap_or_default()),
    })
}

/// hb_ValToStr( xValue ), error 1099 without an argument: a value as `?`
/// shows it.
fn hb_valtostr(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match args.first() {
        Some(Value::Logical(l)) => Ok(Value::string(if *l { ".T." } else { ".F." })),
        Some(value) => Ok(Value::string(value.to_display_bytes(ctx.settings))),
        None => Err(RtError::arg(1099, "HB_VALTOSTR", &param_errors(args, 1))),
    }
}

/// hb_StrToExp( cText, [lEscape] ): the text as a literal, NIL for
/// another type.
fn hb_strtoexp(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let escape = matches!(args.get(1), Some(Value::Logical(true)));
    Ok(match args.first() {
        Some(Value::String(text, _)) => Value::string(str_to_exp(text, escape)),
        _ => Value::Nil,
    })
}

/// Eight bytes, the highest first.
pub fn len8(n: i64) -> [u8; 8] {
    n.to_be_bytes()
}

/// The number in the first eight bytes.
pub fn get_len8(data: &[u8]) -> Option<i64> {
    let bytes = data.get(..8)?;
    Some(i64::from_be_bytes(bytes.try_into().ok()?))
}

/// HB_CreateLen8( nLen ): the number as eight bytes; HB_CreateLen8( @c,
/// nLen ) writes them over the beginning of a string.
fn hb_createlen8(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match (args.first(), args.get(1).and_then(Value::param_num)) {
        (Some(v), _) if v.is_numeric() => {
            Ok(Value::string(len8(v.as_f64().map_or(0, |n| n as i64))))
        }
        (Some(Value::String(text, _)), Some(n)) if text.len() >= 8 => {
            let mut text = text.to_vec();
            text[..8].copy_from_slice(&len8(n as i64));
            ctx.set_ref(0, Value::string(text));
            Ok(Value::Nil)
        }
        _ => Ok(Value::Nil),
    }
}

/// HB_GetLen8( cText ): the number in the first eight bytes, -1 for a
/// shorter text.
fn hb_getlen8(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::int_put(match args.first() {
        Some(Value::String(text, _)) => get_len8(text).unwrap_or(-1),
        _ => -1,
    }))
}

/// A simple value in the serialized form; `None` for other values.
pub fn put_simple(value: &Value) -> Option<Vec<u8>> {
    Some(match value {
        Value::String(text, _) => {
            let mut out = Vec::with_capacity(text.len() + 9);
            out.push(b'C');
            out.extend(len8(text.len() as i64));
            out.extend_from_slice(text);
            out
        }
        Value::Logical(l) => vec![b'L', if *l { b'T' } else { b'F' }],
        Value::Int { value, .. } => {
            let small = i32::try_from(*value).is_ok();
            let long = !(-999_999_999..=9_999_999_999).contains(value);
            let kind = match (small, long) {
                (true, _) => b'I',
                (_, false) => b'L',
                (_, true) => b'X',
            };
            let mut out = vec![b'N', kind];
            out.extend(len8(*value));
            if kind == b'X' {
                // xHarbour writes 20 bytes, the last ten without a meaning.
                out.resize(20, 0);
            }
            out
        }
        Value::Double { value, .. } => {
            let mut out = b"ND".to_vec();
            out.extend(value.to_le_bytes());
            out
        }
        Value::Date(julian) | Value::Timestamp { julian, millis: 0 } => {
            let mut out = vec![b'D'];
            out.extend(len8(i64::from(*julian)));
            out
        }
        Value::Timestamp { julian, millis } => {
            let days = f64::from(*julian) + f64::from(*millis) / MILLIS_PER_DAY as f64;
            let mut out = vec![b'T'];
            out.extend(days.to_le_bytes());
            out
        }
        Value::Nil => vec![b'Z'],
        _ => return None,
    })
}

/// A simple value read from the serialized form; `None` when the data is
/// damaged or too long.
pub fn get_simple(data: &[u8], max_len: Option<i64>, set_decimals: u16) -> Option<Value> {
    let float = |at: usize| -> Option<f64> {
        Some(f64::from_le_bytes(data.get(at..at + 8)?.try_into().ok()?))
    };
    Some(match data.first()? {
        b'C' => {
            let len = usize::try_from(get_len8(&data[1..])?).ok()?;
            if max_len.is_some_and(|max| max > 0 && len as i64 > max) {
                return None;
            }
            Value::string(data.get(9..)?.get(..len)?)
        }
        b'L' => Value::Logical(*data.get(1)? == b'T'),
        b'N' => match data.get(1)? {
            b'I' | b'L' | b'X' => Value::int_put(get_len8(&data[2..])?),
            _ => Value::double(float(2)?, set_decimals),
        },
        b'D' => Value::Date(get_len8(&data[1..])? as i32),
        b'T' => super::datehb::unpack(float(1)?),
        b'Z' => Value::Nil,
        _ => return None,
    })
}

/// The length of the serialized value at the beginning; `None` when the
/// data is damaged.
pub fn serial_len(data: &[u8]) -> Option<usize> {
    // Values still to be passed over; containers add theirs.
    let mut waiting = 1usize;
    let mut at = 0usize;
    while waiting > 0 {
        waiting -= 1;
        let rest = data.get(at..)?;
        let count = |from: usize| -> Option<usize> {
            usize::try_from(get_len8(rest.get(from..)?)?)
                .ok()
                .filter(|&n| n <= rest.len())
        };
        at += match rest.first()? {
            b'C' | b'Q' => count(1)? + 9,
            b'L' => 2,
            b'N' if rest.get(1) == Some(&b'X') => 20,
            b'N' | b'R' => 10,
            b'D' | b'T' => 9,
            b'A' => {
                waiting += count(1)?;
                9
            }
            b'H' => {
                waiting += count(1)? * 2;
                9
            }
            b'O' => {
                waiting += count(1)? * 2 + 1;
                9
            }
            b'B' => count(2)? + 10,
            b'Z' => 1,
            _ => return None,
        };
    }
    (at <= data.len()).then_some(at)
}

/// HB_SerializeSimple( xValue ): a value other than an array, a hash, a
/// block or an object; NIL for these.
fn hb_serializesimple(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let value = args.first().and_then(put_simple);
    Ok(value.map_or(Value::Nil, Value::string))
}

/// HB_DeserializeSimple( cData, [nMaxLen] ): the value back; NIL for a
/// string longer than nMaxLen and for data that is not a simple value.
fn hb_deserializesimple(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(Value::String(data, _)) = args.first() else {
        return Ok(Value::Nil);
    };
    let max = args.get(1).and_then(Value::param_num).map(|n| n as i64);
    Ok(get_simple(data, max, ctx.settings.decimals).unwrap_or(Value::Nil))
}

/// HB_SerialNext( cData ): the length of the first serialized value, 0
/// when there is none.
fn hb_serialnext(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(Value::String(data, _)) = args.first() else {
        return Ok(Value::Nil);
    };
    Ok(Value::int_put(serial_len(data).unwrap_or(0) as i64))
}

/// HB_DeserialBegin( cData ): the data with the position of the next value
/// in front, for HB_DeserialNext().
fn hb_deserialbegin(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(Value::String(data, _)) = args.first() else {
        return Ok(Value::Nil);
    };
    Ok(Value::string([len8(9).as_slice(), data].concat()))
}

/// __vmItemID( xValue ): a number that two values share when they are the
/// same array, hash, block or object; NIL for other values.
fn vm_itemid(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let id = args.first().and_then(|v| ctx.heap.identity(v));
    Ok(id.map_or(Value::Nil, |id| Value::int_put(i64::from(id) + 1)))
}
