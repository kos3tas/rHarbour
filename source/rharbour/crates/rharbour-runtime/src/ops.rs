//! Operators with xHarbour semantics (`source/vm/hvm.c`): result types,
//! widths, decimals and error codes follow the reference VM.

use crate::error::{gen, RtError};
use crate::hash::{self, Hash};
use crate::heap::{HashRef, Heap};
use crate::value::Value;
use crate::Settings;
use std::cmp::Ordering;

fn concat(left: &[u8], right: &[u8]) -> Value {
    let mut bytes = Vec::with_capacity(left.len() + right.len());
    bytes.extend_from_slice(left);
    bytes.extend_from_slice(right);
    Value::string(bytes)
}

/// Result of an arithmetic operation on doubles (`hb_vmPushNumType`).
fn num_type(value: f64, decimals: u16, any_double: bool, settings: &Settings) -> Value {
    if decimals > 0 || any_double {
        Value::double(value, decimals)
    } else if value >= i64::MIN as f64 && value < i64::MAX as f64 {
        Value::int_push(value as i64)
    } else {
        Value::double(value, settings.decimals)
    }
}

fn both_numeric(a: &Value, b: &Value) -> Option<(f64, f64, u16, u16, bool)> {
    let any_double = matches!(a, Value::Double { .. }) || matches!(b, Value::Double { .. });
    Some((
        a.as_f64()?,
        b.as_f64()?,
        a.decimals(),
        b.decimals(),
        any_double,
    ))
}

/// Single character shifted by a number: `"A" + 1` is `"B"` in xHarbour.
fn char_shift(c: u8, delta: f64) -> Value {
    let code = (i64::from(c) + delta as i64).rem_euclid(256) as u8;
    Value::string([code])
}

/// Value of a number or a date (its julian day) where xHarbour treats
/// dates as numeric (`HB_IS_NUMERIC`, `hb_itemGetND`).
fn numeric(value: &Value) -> Option<f64> {
    match value {
        Value::Date(julian) => Some(f64::from(*julian)),
        _ => value.as_f64(),
    }
}

/// `hb_itemGetNL()` of a number: doubles are cut towards zero.
fn whole_days(value: &Value) -> i64 {
    match value {
        Value::Int { value, .. } => *value,
        _ => value.as_f64().unwrap_or(0.0) as i64,
    }
}

/// A date from a day count, kept within the julian range of `i32`.
fn date_value(julian: i64) -> Value {
    Value::Date(julian.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32)
}

/// Day and milliseconds of a date or timestamp, and whether it is a
/// timestamp (`HB_IS_TIMEFLAG`).
fn date_time(value: &Value) -> Option<(i64, i64, bool)> {
    match value {
        Value::Date(julian) => Some((i64::from(*julian), 0, false)),
        Value::Timestamp { julian, millis } => Some((i64::from(*julian), i64::from(*millis), true)),
        _ => None,
    }
}

/// `hb_vmTimeStampPut()`: a timestamp with the time carried into days.
fn timestamp(julian: i64, millis: i64) -> Value {
    let day = crate::date::MILLIS_PER_DAY;
    let julian = julian + millis.div_euclid(day);
    Value::Timestamp {
        julian: julian.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
        millis: millis.rem_euclid(day) as i32,
    }
}

/// `hb_vmTimeStampAdd()`: a timestamp moved by a number of days; whole
/// numbers keep the time, fractions move it.
fn timestamp_add(julian: i64, millis: i64, days: &Value) -> Value {
    match days {
        Value::Int { value, .. } => timestamp(julian + value, millis),
        _ => {
            let d = days.as_f64().unwrap_or(0.0);
            let whole = d.trunc();
            let part = ((d - whole) * crate::date::MILLIS_PER_DAY as f64).round() as i64;
            timestamp(julian + whole as i64, millis + part)
        }
    }
}

/// `+` and `-` with a timestamp (`hb_vmSumDate()`, `hb_vmMinus()`).
fn timestamp_arith(a: &Value, b: &Value, minus: bool) -> Option<Result<Value, RtError>> {
    let (x, y) = (date_time(a), date_time(b));
    if !x.is_some_and(|t| t.2) && !y.is_some_and(|t| t.2) {
        return None;
    }
    let error = || {
        let (code, op) = if minus { (1082, "-") } else { (1081, "+") };
        Err(RtError::arg(code, op, &[a.clone(), b.clone()]))
    };
    Some(match (x, y, minus) {
        (Some((j1, t1, _)), Some((j2, t2, _)), false) => Ok(timestamp(j1 + j2, t1 + t2)),
        (Some((j1, t1, _)), Some((j2, t2, _)), true) => {
            let (days, time) = (j1 - j2, t1 - t2);
            Ok(if time != 0 {
                let diff = days as f64 + time as f64 / crate::date::MILLIS_PER_DAY as f64;
                Value::double(diff, 6)
            } else {
                Value::int_put(days)
            })
        }
        (Some((j, t, _)), None, false) | (None, Some((j, t, _)), false) => {
            let n = if x.is_some() { b } else { a };
            if n.is_numeric() {
                Ok(timestamp_add(j, t, n))
            } else {
                error()
            }
        }
        (Some((j, t, _)), None, true) if b.is_numeric() => {
            let negated = match b {
                Value::Int { value, width } => Value::Int {
                    value: -value,
                    width: *width,
                },
                _ => Value::double(-b.as_f64().unwrap_or(0.0), 0),
            };
            Ok(timestamp_add(j, t, &negated))
        }
        _ => error(),
    })
}

pub fn add(a: &Value, b: &Value) -> Result<Value, RtError> {
    if let Some(result) = timestamp_arith(a, b, false) {
        return result;
    }
    match (a, b) {
        (Value::String(x, _), Value::String(y, _)) => Ok(concat(x, y)),
        // Adding two dates adds their day numbers, as CA-Clipper does.
        (Value::Date(x), Value::Date(y)) => Ok(date_value(i64::from(*x) + i64::from(*y))),
        (Value::Date(x), n) | (n, Value::Date(x)) if n.is_numeric() => {
            Ok(date_value(i64::from(*x) + whole_days(n)))
        }
        (Value::String(x, _), n) if x.len() == 1 && n.is_numeric() => {
            Ok(char_shift(x[0], n.as_f64().unwrap()))
        }
        (Value::Int { value: x, .. }, Value::Int { value: y, .. }) => Ok(match x.checked_add(*y) {
            Some(sum) => Value::int_put(sum),
            None => Value::double(*x as f64 + *y as f64, 0),
        }),
        _ => match both_numeric(a, b) {
            Some((x, y, dx, dy, _)) => Ok(Value::double(x + y, dx.max(dy))),
            None => Err(RtError::arg(1081, "+", &[a.clone(), b.clone()])),
        },
    }
}

pub fn sub(a: &Value, b: &Value, settings: &Settings) -> Result<Value, RtError> {
    if let Some(result) = timestamp_arith(a, b, true) {
        return result;
    }
    match (a, b) {
        // Trailing spaces of the left string move to the end of the result.
        (Value::String(x, _), Value::String(y, _)) => {
            let kept = x.iter().rposition(|&c| c != b' ').map_or(0, |p| p + 1);
            let mut bytes = Vec::with_capacity(x.len() + y.len());
            bytes.extend_from_slice(&x[..kept]);
            bytes.extend_from_slice(y);
            bytes.resize(x.len() + y.len(), b' ');
            Ok(Value::string(bytes))
        }
        (Value::Date(x), n) if n.is_numeric() => Ok(sub_days(*x, n)),
        (Value::String(x, _), n) if x.len() == 1 && n.is_numeric() => {
            Ok(char_shift(x[0], -n.as_f64().unwrap()))
        }
        (Value::Date(_), _) | (_, Value::Date(_))
            if numeric(a).is_some() && numeric(b).is_some() =>
        {
            let (x, y) = (numeric(a).unwrap(), numeric(b).unwrap());
            Ok(num_type(
                x - y,
                a.decimals().max(b.decimals()),
                false,
                settings,
            ))
        }
        (Value::Int { value: x, .. }, Value::Int { value: y, .. }) => Ok(match x.checked_sub(*y) {
            Some(diff) => Value::int_push(diff),
            None => Value::double(*x as f64 - *y as f64, 0),
        }),
        _ => match both_numeric(a, b) {
            Some((x, y, dx, dy, any_double)) => {
                Ok(num_type(x - y, dx.max(dy), any_double, settings))
            }
            None => Err(RtError::arg(1082, "-", &[a.clone(), b.clone()])),
        },
    }
}

/// `hb_vmSubDate()`: a fraction of a day moves the date back one more
/// day; the time of day it would give is dropped for a date.
fn sub_days(julian: i32, days: &Value) -> Value {
    let mut julian = i64::from(julian);
    match days {
        Value::Int { value, .. } => julian -= value,
        _ => {
            let n = days.as_f64().unwrap_or(0.0);
            let whole = n.trunc();
            let mut time = -((n - whole) * 86_400_000.0) as i64;
            let mut whole = whole as i64;
            if time < 0 {
                time += 86_400_000;
                whole += 1;
            }
            julian -= whole - time.div_euclid(86_400_000);
        }
    }
    date_value(julian.max(0))
}

pub fn mul(a: &Value, b: &Value, settings: &Settings) -> Result<Value, RtError> {
    match both_numeric(a, b) {
        Some((x, y, dx, dy, any_double)) => Ok(num_type(x * y, dx + dy, any_double, settings)),
        None => Err(RtError::arg(1083, "*", &[a.clone(), b.clone()])),
    }
}

pub fn div(a: &Value, b: &Value, settings: &Settings) -> Result<Value, RtError> {
    match both_numeric(a, b) {
        Some((_, 0.0, ..)) => Err(RtError::subst(
            gen::ZERODIV,
            1340,
            "/",
            &[a.clone(), b.clone()],
        )),
        Some((x, y, ..)) => Ok(Value::double(x / y, settings.decimals)),
        None => Err(RtError::arg(1084, "/", &[a.clone(), b.clone()])),
    }
}

pub fn modulo(a: &Value, b: &Value, settings: &Settings) -> Result<Value, RtError> {
    let zero_div = || RtError::subst(gen::ZERODIV, 1341, "%", &[a.clone(), b.clone()]);
    match (a, b) {
        (Value::Int { value: x, .. }, Value::Int { value: y, .. }) => {
            if *y == 0 {
                return Err(zero_div());
            }
            let rest = x.wrapping_rem(*y);
            Ok(if settings.decimals == 0 {
                Value::int_push(rest)
            } else {
                Value::double(rest as f64, settings.decimals)
            })
        }
        _ => match both_numeric(a, b) {
            Some((_, 0.0, ..)) => Err(zero_div()),
            Some((x, y, ..)) => Ok(Value::double(x % y, settings.decimals)),
            None => Err(RtError::arg(1085, "%", &[a.clone(), b.clone()])),
        },
    }
}

pub fn power(a: &Value, b: &Value, settings: &Settings) -> Result<Value, RtError> {
    match both_numeric(a, b) {
        Some((x, y, ..)) => Ok(Value::double(x.powf(y), settings.decimals)),
        None => Err(RtError::arg(1088, "^", &[a.clone(), b.clone()])),
    }
}

pub fn negate(a: &Value) -> Result<Value, RtError> {
    match a {
        Value::Int { value, .. } => Ok(match value.checked_neg() {
            Some(v) => Value::int_push(v),
            None => Value::double(-(*value as f64), 0),
        }),
        Value::Double {
            value, decimals, ..
        } => Ok(Value::double(-value, *decimals)),
        _ => Err(RtError::arg(1080, "-", std::slice::from_ref(a))),
    }
}

/// `++` and `--` (`hb_vmInc()`, `hb_vmDec()`): numbers, dates and
/// one-character strings (the next or previous byte). Errors 1086/1087.
pub fn inc_dec(a: &Value, increment: bool) -> Result<Value, RtError> {
    let step: i64 = if increment { 1 } else { -1 };
    match a {
        Value::String(s, _) if s.len() == 1 => Ok(Value::string([s[0].wrapping_add(step as u8)])),
        Value::Date(julian) => Ok(Value::Date(julian.wrapping_add(step as i32))),
        Value::Int { value, .. } => Ok(match value.checked_add(step) {
            Some(v) => Value::int_push(v),
            None => Value::double(*value as f64 + step as f64, 0),
        }),
        Value::Double {
            value, decimals, ..
        } => Ok(Value::double(value + step as f64, *decimals)),
        _ if increment => Err(RtError::arg(1086, "++", std::slice::from_ref(a))),
        _ => Err(RtError::arg(1087, "--", std::slice::from_ref(a))),
    }
}

pub fn not(a: &Value) -> Result<Value, RtError> {
    match a {
        Value::Logical(v) => Ok(Value::Logical(!v)),
        _ => Err(RtError::arg(1077, ".NOT.", std::slice::from_ref(a))),
    }
}

/// SWITCH test (`HB_P_SWITCHCASE`): an integer equal to the constant, or a
/// one-character string whose code is the constant; any other value is
/// error 1604.
pub fn switch_case(a: &Value, constant: i64) -> Result<Value, RtError> {
    match a {
        Value::Int { value, .. } => Ok(Value::Logical(*value == constant)),
        Value::String(text, _) if text.len() == 1 => {
            Ok(Value::Logical(i64::from(text[0]) == constant))
        }
        _ => Err(RtError::arg(1604, "SWITCH", std::slice::from_ref(a))),
    }
}

/// `hb_itemStrCmp`: compares at most the length of the right string unless
/// the comparison is exact or SET EXACT is ON.
pub fn str_cmp(first: &[u8], second: &[u8], force_exact: bool, settings: &Settings) -> Ordering {
    let (mut len1, mut len2) = (first.len(), second.len());
    let mut exact = force_exact;
    if !force_exact && settings.exact {
        while len1 > len2 && first[len1 - 1] == b' ' {
            len1 -= 1;
        }
        while len2 > len1 && second[len2 - 1] == b' ' {
            len2 -= 1;
        }
        exact = true;
    }
    let min = len1.min(len2);
    if min > 0 && settings.codepage.sorts() {
        return settings
            .codepage
            .compare(&first[..len1], &second[..len2], exact);
    }
    if min > 0 {
        match first[..min].cmp(&second[..min]) {
            Ordering::Equal => {}
            other => return other,
        }
        if len1 != len2 && (exact || len2 > len1) {
            return len1.cmp(&len2);
        }
        Ordering::Equal
    } else if len1 != len2 {
        if exact {
            len1.cmp(&len2)
        } else if len2 == 0 {
            Ordering::Equal
        } else {
            Ordering::Less
        }
    } else {
        Ordering::Equal
    }
}

/// `=` (`exact == false`) and `==` (`exact == true`).
pub fn equal(a: &Value, b: &Value, exact: bool, settings: &Settings) -> Result<bool, RtError> {
    match (a, b) {
        (Value::Nil, other) => Ok(matches!(other, Value::Nil)),
        (_, Value::Nil) => Ok(false),
        (Value::String(x, _), Value::String(y, _)) => Ok(if exact {
            x == y
        } else {
            str_cmp(x, y, false, settings) == Ordering::Equal
        }),
        (Value::Int { value: x, .. }, Value::Int { value: y, .. }) => Ok(x == y),
        (Value::Logical(x), Value::Logical(y)) => Ok(x == y),
        (Value::Date(x), Value::Date(y)) => Ok(x == y),
        // Two timestamps compare day and time, otherwise only the days.
        _ if date_time(a).is_some() && date_time(b).is_some() => {
            Ok(date_time_order(a, b) == Some(Ordering::Equal))
        }
        // Only `==` compares arrays: by identity.
        (Value::Pointer(x), Value::Pointer(y)) => Ok(x == y),
        (Value::Func(x), Value::Func(y)) => Ok(x == y),
        (Value::Array(x), Value::Array(y)) if exact => Ok(x == y),
        (Value::Block(x), Value::Block(y)) if exact => Ok(x == y),
        (Value::Object(x), Value::Object(y)) if exact => Ok(x == y),
        // Hashes: `==` compares identity, `=` is always false.
        (Value::Hash(x), Value::Hash(y)) => Ok(exact && x == y),
        _ => match (numeric(a), numeric(b)) {
            (Some(x), Some(y)) => Ok(x == y),
            _ => {
                let (code, op) = if exact { (1070, "==") } else { (1071, "=") };
                Err(RtError::arg(code, op, &[a.clone(), b.clone()]))
            }
        },
    }
}

pub fn not_equal(a: &Value, b: &Value, settings: &Settings) -> Result<bool, RtError> {
    match (a, b) {
        (Value::Nil, other) => Ok(!matches!(other, Value::Nil)),
        (_, Value::Nil) => Ok(true),
        (Value::Hash(x), Value::Hash(y)) => Ok(x != y),
        _ => equal(a, b, false, settings)
            .map(|eq| !eq)
            .map_err(|_| RtError::arg(1072, "<>", &[a.clone(), b.clone()])),
    }
}

/// Order of two dates or timestamps: the time counts only when both
/// have one.
fn date_time_order(a: &Value, b: &Value) -> Option<Ordering> {
    let ((j1, t1, f1), (j2, t2, f2)) = (date_time(a)?, date_time(b)?);
    Some(if f1 && f2 {
        (j1, t1).cmp(&(j2, t2))
    } else {
        j1.cmp(&j2)
    })
}

/// Ordering comparisons `<`, `<=`, `>`, `>=`.
pub fn compare(a: &Value, b: &Value, op: &str, settings: &Settings) -> Result<bool, RtError> {
    let ordering = match (a, b) {
        (Value::String(x, _), Value::String(y, _)) => Some(str_cmp(x, y, false, settings)),
        (Value::Int { value: x, .. }, Value::Int { value: y, .. }) => Some(x.cmp(y)),
        (Value::Logical(x), Value::Logical(y)) => Some(x.cmp(y)),
        (Value::Date(x), Value::Date(y)) => Some(x.cmp(y)),
        _ if date_time(a).is_some() && date_time(b).is_some() => date_time_order(a, b),
        _ => match (numeric(a), numeric(b)) {
            (Some(x), Some(y)) => x.partial_cmp(&y),
            _ => None,
        },
    };
    let code = match op {
        "<" => 1073,
        "<=" => 1074,
        ">" => 1075,
        _ => 1076,
    };
    let ordering = ordering.ok_or_else(|| RtError::arg(code, op, &[a.clone(), b.clone()]))?;
    Ok(match op {
        "<" => ordering == Ordering::Less,
        "<=" => ordering != Ordering::Greater,
        ">" => ordering == Ordering::Greater,
        _ => ordering != Ordering::Less,
    })
}

/// `$`: true when the left string occurs in the right one.
pub fn instring(a: &Value, b: &Value) -> Result<bool, RtError> {
    match (a, b) {
        (Value::String(sub, _), Value::String(text, _)) => {
            Ok(!sub.is_empty() && text.windows(sub.len()).any(|w| w == &sub[..]))
        }
        _ => Err(RtError::arg(1109, "$", &[a.clone(), b.clone()])),
    }
}

/// `&`, `|` and `^^` (`hb_vmBitAnd()` and its siblings): two numbers give an
/// integer, a string on the left gives a string of the same length (a
/// shorter right string repeats), a number and a string give the number
/// combined with every byte.
pub fn bit_operation(a: &Value, b: &Value, op: &str) -> Result<Value, RtError> {
    let bits = |x: i64, y: i64| match op {
        "&" => x & y,
        "|" => x | y,
        _ => x ^ y,
    };
    let integer = |v: &Value| numeric(v).map(|_| whole_number(v));
    match (a, b) {
        (Value::String(left, _), Value::String(right, _)) => {
            if right.is_empty() {
                return Ok(a.clone());
            }
            let bytes = left.iter().zip(right.iter().cycle());
            Ok(Value::string(
                bytes.map(|(x, y)| bits(i64::from(*x), i64::from(*y)) as u8).collect::<Vec<u8>>(),
            ))
        }
        (Value::String(left, _), _) if integer(b).is_some() => {
            let value = whole_number(b);
            Ok(Value::string(
                left.iter().map(|x| bits(i64::from(*x), value) as u8).collect::<Vec<u8>>(),
            ))
        }
        (_, Value::String(right, _)) if integer(a).is_some() => {
            let start = whole_number(a);
            // A single character is the number of its code; in a longer
            // string the bytes have a sign.
            if let ([c], false) = (&right[..], matches!(a, Value::Date(_))) {
                return Ok(Value::int_push(bits(start, i64::from(*c))));
            }
            Ok(Value::int_push(
                right.iter().rev().fold(start, |n, c| bits(n, i64::from(*c as i8))),
            ))
        }
        _ => match (integer(a), integer(b)) {
            (Some(x), Some(y)) => Ok(Value::int_push(bits(x, y))),
            _ => Err(RtError::arg(1088, op, &[a.clone(), b.clone()])),
        },
    }
}

/// `<<` and `>>` of two numbers (`hb_vmBitShiftLeft()`).
pub fn bit_shift(a: &Value, b: &Value, op: &str) -> Result<Value, RtError> {
    let integer = |v: &Value| match v {
        Value::String(text, _) if text.len() == 1 => Some(i64::from(text[0])),
        _ => numeric(v).map(|_| whole_number(v)),
    };
    let (Some(value), Some(count)) = (integer(a), integer(b)) else {
        return Err(RtError::arg(1601, op, &[a.clone(), b.clone()]));
    };
    Ok(Value::int_put(if op == "<<" {
        value.wrapping_shl(count as u32)
    } else {
        value.wrapping_shr(count as u32)
    }))
}

/// `hb_itemGetNInt()` of a number or a date.
fn whole_number(value: &Value) -> i64 {
    match value {
        Value::Int { value, .. } => *value,
        _ => numeric(value).unwrap_or(0.0) as i64,
    }
}

/// FOR loop test (`hb_vmForTest`).
pub fn for_test(counter: &Value, end: &Value, step: &Value) -> Result<bool, RtError> {
    let bad = |v: &Value| RtError::arg(1073, "<", std::slice::from_ref(v));
    let step = step.as_f64().ok_or_else(|| bad(step))?;
    let end_value = numeric(end).ok_or_else(|| bad(end))?;
    let current = numeric(counter).ok_or_else(|| bad(counter))?;
    Ok(if step >= 0.0 {
        current <= end_value
    } else {
        current >= end_value
    })
}

/// Condition of IF/WHILE/FOR and the short-circuit operators.
pub fn condition(a: &Value) -> Result<bool, RtError> {
    match a {
        Value::Logical(v) => Ok(*v),
        _ => Err(RtError::base(
            gen::ARG,
            1066,
            "conditional",
            std::slice::from_ref(a),
        )),
    }
}

/// Index value as `hb_vmArrayPush` reads it: a number or a one-byte string.
fn index_number(index: &Value) -> Option<i64> {
    match index {
        Value::Int { value, .. } => Some(*value),
        Value::Double { value, .. } => Some(*value as i64),
        Value::String(s, _) if s.len() == 1 => Some(i64::from(s[0])),
        _ => None,
    }
}

/// `base[index]` (`hb_vmArrayPush`). Negative indexes count from the end
/// and strings can be indexed too, as xHarbour extensions.
pub fn index(heap: &Heap, base: &Value, index: &Value) -> Result<Value, RtError> {
    if let Value::Hash(h) = base {
        if hash::is_key(index) {
            return match hash_slot(heap.hash(*h), index) {
                Some(slot) => Ok(heap.hash(*h).value_at(slot).clone()),
                None => Err(hash_access(base, index)),
            };
        }
    }
    let access = || {
        RtError::base(
            gen::BOUND,
            1132,
            "array access",
            &[base.clone(), index.clone()],
        )
    };
    let Some(mut position) = index_number(index) else {
        return Err(RtError::arg(
            1068,
            "array access",
            &[base.clone(), index.clone()],
        ));
    };
    match base {
        Value::Array(array) => {
            let len = heap.len(*array) as i64;
            if position < 0 {
                if len == 0 && position == -1 {
                    return Ok(Value::Nil);
                }
                position += len + 1;
            }
            if position > 0 && position <= len {
                // An item `@name` of an array literal is a reference.
                Ok(heap.deref(&heap.items(*array)[(position - 1) as usize]))
            } else {
                Err(access())
            }
        }
        Value::String(text, _) => {
            let len = text.len() as i64;
            if position > 0 {
                position -= 1;
            } else if position < 0 {
                if len == 0 {
                    return Ok(Value::string(""));
                }
                position = (position + len).max(0);
            }
            Ok(match text.get(position as usize) {
                Some(&byte) => Value::string([byte]),
                None => Value::string(""),
            })
        }
        // Objects are arrays of their instance variables, as in xHarbour.
        Value::Object(object) => {
            let fields = &heap.object(*object).fields;
            let len = fields.len() as i64;
            if position < 0 {
                position += len + 1;
            }
            if position > 0 && position <= len {
                Ok(fields[(position - 1) as usize].clone())
            } else {
                Err(access())
            }
        }
        Value::Nil if position == -1 => Ok(Value::Nil),
        _ => Err(RtError::base(
            gen::ARG,
            1068,
            "array access",
            &[base.clone(), index.clone()],
        )),
    }
}

/// Index of the pair that `hash[key]` reads or changes, if any. A number
/// in associative array mode is the position in insertion order,
/// negative from the end (`hb_vmArrayPush()`, `hb_vmArrayPop()`).
fn hash_slot(hash: &Hash, key: &Value) -> Option<usize> {
    if hash.is_aa() && key.is_numeric() {
        let mut n = key.as_f64().unwrap_or(0.0) as i64;
        if n < 0 {
            n += hash.len() as i64 + 1;
        }
        let real = if n >= 1 {
            hash.aa_real_pos(n as usize)
        } else {
            0
        };
        return real.checked_sub(1);
    }
    hash.scan(key).ok()
}

/// Error 1132 of a missing hash key (EG_BOUND, not substitutable).
fn hash_access(base: &Value, index: &Value) -> RtError {
    RtError::base(
        gen::BOUND,
        1132,
        "array access",
        &[base.clone(), index.clone()],
    )
}

/// Adds a missing key with the default value before `hash[key]` reads it,
/// when `hb_HAutoAdd()` asks for it.
pub fn hash_default(heap: &mut Heap, base: &Value, key: &Value) {
    let Value::Hash(h) = base else {
        return;
    };
    let table = heap.hash(*h);
    if !table.add_on_access || !hash::is_key(key) || hash_slot(table, key).is_some() {
        return;
    }
    let value = match table.default.clone() {
        Some(Value::Array(array)) => Value::Array(heap.clone_array(array)),
        Some(Value::Hash(inner)) => {
            let copy = heap.hash(inner).clone();
            Value::Hash(heap.new_hash(copy))
        }
        other => other.unwrap_or(Value::Nil),
    };
    heap.hash_mut(*h).insert(key.clone(), value);
}

/// Error 1131 of `hb_hashAdd()` when auto add is off.
pub fn hash_no_auto_add() -> RtError {
    RtError::base(gen::BOUND, 1131, "array dimension", &[])
        .with_description("Hash key not found and Auto Add turned off")
}

/// Adds or sets a pair as `hb_hashAdd()` does, honouring auto add.
pub fn hash_add(heap: &mut Heap, hash: HashRef, key: Value, value: Value) -> Result<(), RtError> {
    let table = heap.hash_mut(hash);
    if table.scan(&key).is_err() && !table.auto_add {
        return Err(hash_no_auto_add());
    }
    table.insert(key, value);
    Ok(())
}

/// Hash operands of `+`, `-` and `$` (`hb_vmPlus()`, `hb_vmMinus()`,
/// `hb_vmInstringOrArray()`); `None` when the operator does not apply.
/// `hash + hash` merges into a copy of the left one; `hash - x` removes
/// the keys of a hash, the elements of an array or one key from a copy.
/// A single key that is missing gives NIL, as in the xHarbour source (its
/// documentation promises a copy).
pub fn hash_binary(
    heap: &mut Heap,
    op: &str,
    a: &Value,
    b: &Value,
) -> Option<Result<Value, RtError>> {
    let new = |heap: &mut Heap, hash: Hash| Some(Ok(Value::Hash(heap.new_hash(hash))));
    match (op, a, b) {
        ("+", Value::Hash(x), Value::Hash(y)) => {
            let mut result = heap.hash(*x).clone();
            let right = heap.hash(*y);
            for (key, value) in right.keys().iter().zip(right.values()) {
                result.insert(key.clone(), value.clone());
            }
            new(heap, result)
        }
        ("-", Value::Hash(x), Value::Hash(_) | Value::Array(_)) => {
            let mut result = heap.hash(*x).clone();
            let keys = match b {
                Value::Hash(y) => heap.hash(*y).keys().to_vec(),
                Value::Array(y) => heap.items(*y).to_vec(),
                _ => unreachable!(),
            };
            for key in keys.iter().filter(|k| hash::is_key(k)) {
                if let Ok(index) = result.scan(key) {
                    result.remove_at(index);
                }
            }
            new(heap, result)
        }
        ("-", Value::Hash(x), key) if hash::is_key(key) => match heap.hash(*x).scan(key) {
            Ok(index) => {
                let mut result = heap.hash(*x).clone();
                result.remove_at(index);
                new(heap, result)
            }
            Err(_) => Some(Ok(Value::Nil)),
        },
        ("$", key, Value::Hash(y)) if hash::is_key(key) => {
            Some(Ok(Value::Logical(heap.hash(*y).scan(key).is_ok())))
        }
        ("$", Value::Hash(x), Value::Hash(y)) if heap.hash(*x).len() == 1 => {
            let pair = heap.hash(*x);
            let (key, value) = (pair.keys()[0].clone(), pair.values()[0].clone());
            let found = heap.hash(*y).get(&key).cloned();
            Some(match found {
                Some(other) => {
                    equal(&value, &other, true, &Settings::default()).map(Value::Logical)
                }
                None => Ok(Value::Logical(false)),
            })
        }
        _ => None,
    }
}

/// `base[index] := value` (`hb_vmArrayPop`) for arrays.
pub fn index_store(
    heap: &mut Heap,
    base: &Value,
    index: &Value,
    value: Value,
) -> Result<(), RtError> {
    if let Value::Hash(h) = base {
        if hash::is_key(index) {
            let table = heap.hash(*h);
            if table.is_aa() && index.is_numeric() {
                let Some(slot) = hash_slot(table, index) else {
                    return Err(hash_access(base, index));
                };
                heap.hash_mut(*h).set_value_at(slot, value);
                return Ok(());
            }
            return hash_add(heap, *h, index.clone(), value);
        }
    }
    if let Value::Object(object) = base {
        let len = heap.object(*object).fields.len() as i64;
        let position = index_number(index).map(|p| if p < 0 { p + len + 1 } else { p });
        return match position {
            Some(p) if p > 0 && p <= len => {
                heap.object_mut(*object).fields[(p - 1) as usize] = value;
                Ok(())
            }
            Some(_) => Err(RtError::base(gen::BOUND, 1133, "array assign", std::slice::from_ref(index))),
            None => Err(RtError::base(gen::ARG, 1069, "array assign", &[base.clone(), index.clone(), value])),
        };
    }
    let Value::Array(array) = base else {
        return Err(RtError::base(
            gen::ARG,
            1069,
            "array assign",
            &[base.clone(), index.clone(), value],
        ));
    };
    let Some(mut position) = index_number(index) else {
        return Err(RtError::base(
            gen::ARG,
            1069,
            "array assign",
            &[base.clone(), index.clone(), value],
        ));
    };
    let len = heap.len(*array) as i64;
    if position < 0 {
        position += len + 1;
    }
    if position > 0 && position <= len {
        let slot = (position - 1) as usize;
        match &heap.items(*array)[slot] {
            // An item `@name` changes the variable.
            Value::Ref(cell) => {
                let cell = *cell;
                heap.set_cell(cell, value);
            }
            _ => heap.items_mut(*array)[slot] = value,
        }
        Ok(())
    } else {
        Err(RtError::base(
            gen::BOUND,
            1133,
            "array assign",
            std::slice::from_ref(index),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s() -> Settings {
        Settings::default()
    }

    fn shown(v: Value) -> String {
        String::from_utf8(v.to_display_bytes(&s())).unwrap()
    }

    #[test]
    fn increment_and_decrement() {
        assert_eq!(
            inc_dec(&Value::int_const(5), true).unwrap(),
            Value::int_push(6)
        );
        assert_eq!(
            inc_dec(&Value::string("B"), false).unwrap(),
            Value::string("A")
        );
        assert_eq!(
            inc_dec(&Value::string([255u8]), true).unwrap(),
            Value::string([0u8])
        );
        assert_eq!(inc_dec(&Value::Date(10), true).unwrap(), Value::Date(11));
        assert_eq!(
            shown(inc_dec(&Value::double(1.5, 1), false).unwrap()).trim(),
            "0.5"
        );
        let error = inc_dec(&Value::string("AB"), true).unwrap_err();
        assert_eq!((error.sub_code, &*error.operation), (1086, "++"));
        let error = inc_dec(&Value::Nil, false).unwrap_err();
        assert_eq!((error.sub_code, &*error.operation), (1087, "--"));
    }

    #[test]
    fn arithmetic_widths() {
        assert_eq!(
            shown(add(&Value::int_const(1), &Value::int_const(2)).unwrap()),
            "         3"
        );
        assert_eq!(
            shown(div(&Value::int_const(10), &Value::int_const(4), &s()).unwrap()),
            "         2.50"
        );
        assert_eq!(
            shown(mul(&Value::double(1.5, 1), &Value::double(2.25, 2), &s()).unwrap()),
            "         3.375"
        );
        assert_eq!(
            shown(sub(&Value::double(5.5, 1), &Value::int_const(2), &s()).unwrap()),
            "         3.5"
        );
        assert_eq!(
            shown(modulo(&Value::int_const(17), &Value::int_const(5), &s()).unwrap()),
            "         2.00"
        );
        assert_eq!(
            shown(power(&Value::int_const(2), &Value::int_const(10), &s()).unwrap()),
            "      1024.00"
        );
        assert_eq!(shown(negate(&Value::int_const(5)).unwrap()), "        -5");
    }

    #[test]
    fn integer_overflow_becomes_double() {
        let big = Value::int_const(i64::MAX);
        assert!(matches!(
            add(&big, &Value::int_const(1)).unwrap(),
            Value::Double { decimals: 0, .. }
        ));
    }

    #[test]
    fn string_operators() {
        assert_eq!(
            add(&Value::string("ab"), &Value::string("cd")).unwrap(),
            Value::string("abcd")
        );
        assert_eq!(
            sub(&Value::string("ab  "), &Value::string("cd"), &s()).unwrap(),
            Value::string("abcd  ")
        );
        assert_eq!(
            add(&Value::string("A"), &Value::int_const(1)).unwrap(),
            Value::string("B")
        );
        assert!(instring(&Value::string("22345"), &Value::string("012223456789")).unwrap());
        assert!(!instring(&Value::string(""), &Value::string("abc")).unwrap());
    }

    #[test]
    fn string_comparison_respects_exact() {
        let st = s();
        let abc = Value::string("abc");
        let ab = Value::string("ab");
        assert!(equal(&abc, &ab, false, &st).unwrap());
        assert!(!equal(&ab, &abc, false, &st).unwrap());
        assert!(!equal(&abc, &ab, true, &st).unwrap());
        assert!(equal(&abc, &Value::string(""), false, &st).unwrap());
        let exact = Settings { exact: true, ..s() };
        assert!(!equal(&abc, &ab, false, &exact).unwrap());
        assert!(equal(&Value::string("ab  "), &ab, false, &exact).unwrap());
        assert!(compare(&ab, &abc, "<", &st).unwrap());
    }

    #[test]
    fn array_indexing() {
        let mut heap = Heap::new();
        let a = heap.array(vec![Value::int_const(10), Value::int_const(20)]);
        let i = Value::int_const;
        assert_eq!(index(&heap, &a, &i(2)).unwrap(), i(20));
        assert_eq!(index(&heap, &a, &i(-2)).unwrap(), i(10));
        assert_eq!(index(&heap, &a, &i(3)).unwrap_err().sub_code, 1132);
        assert_eq!(index(&heap, &a, &Value::Nil).unwrap_err().sub_code, 1068);
        index_store(&mut heap, &a, &i(-1), i(5)).unwrap();
        assert_eq!(index(&heap, &a, &i(2)).unwrap(), i(5));
        assert_eq!(
            index_store(&mut heap, &a, &i(0), i(5))
                .unwrap_err()
                .sub_code,
            1133
        );
        let s = Value::string("abc");
        assert_eq!(index(&heap, &s, &i(2)).unwrap(), Value::string("b"));
        assert_eq!(index(&heap, &s, &i(0)).unwrap(), Value::string("a"));
        assert_eq!(index(&heap, &s, &i(-1)).unwrap(), Value::string("c"));
        assert_eq!(index(&heap, &s, &i(9)).unwrap(), Value::string(""));
        let b = heap.array(Vec::new());
        assert!(equal(&a, &a, true, &s_()).unwrap());
        assert!(!equal(&a, &b, true, &s_()).unwrap());
        assert_eq!(equal(&a, &a, false, &s_()).unwrap_err().sub_code, 1071);
    }

    fn s_() -> Settings {
        Settings::default()
    }

    #[test]
    fn nil_comparisons_and_errors() {
        let st = s();
        assert!(equal(&Value::Nil, &Value::Nil, false, &st).unwrap());
        assert!(!equal(&Value::int_const(1), &Value::Nil, false, &st).unwrap());
        assert!(not_equal(&Value::int_const(1), &Value::Nil, &st).unwrap());
        let error = add(&Value::int_const(1), &Value::string("x")).unwrap_err();
        assert_eq!(error.to_string(), "Error BASE/1081  Argument error: +");
        assert!(error.can_substitute());
        assert_eq!(error.args.len(), 2);
        let error = div(&Value::int_const(1), &Value::int_const(0), &st).unwrap_err();
        assert_eq!(error.sub_code, 1340);
    }
}
