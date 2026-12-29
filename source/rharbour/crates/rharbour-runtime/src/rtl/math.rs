//! Numeric functions (`source/rtl/abs.c`, `round.c`, `minmax.c`, `mod.c`,
//! `math.c`, `strzero.c`, `val.c`; `source/common/hbstr.c` for rounding
//! and number parsing).

use crate::error::{gen, RtError};
use crate::numfmt::{self, Num};
use crate::value::Value;
use crate::{Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("ABS", abs),
    ("INT", int),
    ("ROUND", round),
    ("MAX", max),
    ("MIN", min),
    ("MOD", modulo),
    ("SQRT", sqrt),
    ("EXP", exp),
    ("LOG", log),
    ("STRZERO", strzero),
    ("VAL", val),
];

use super::param_errors as first_args;

/// A numeric argument (`hb_param( n, HB_IT_NUMERIC )`): a number, a date
/// or a one-character string.
fn num_arg(args: &[Value], index: usize) -> Option<f64> {
    args.get(index).and_then(Value::param_num)
}

/// `HB_DBLFL_PREC_FACTOR`: pushes values like 2.9999999999999996 over the
/// edge before they are cut, as CA-Clipper 5.3 does.
const PREC_FACTOR: f64 = 1.000_000_000_000_000_2;

/// `hb_numPow10()`.
fn pow10(precision: i32) -> f64 {
    10f64.powi(precision)
}

/// `hb_numRound()`: rounds half away from zero.
pub fn num_round(value: f64, decimals: i32) -> f64 {
    if value == 0.0 {
        return 0.0;
    }
    let (power, mut complete) = if decimals < 0 {
        let power = pow10(-decimals);
        (power, value / power * 10.0)
    } else {
        let power = pow10(decimals);
        (power, value * power * 10.0)
    };
    if value < 0.0 {
        complete -= 5.0;
    } else {
        complete += 5.0;
    }
    complete /= 10.0;
    complete *= PREC_FACTOR;
    let whole = complete.trunc();
    if decimals < 0 {
        whole * power
    } else {
        whole / power
    }
}

/// `hb_numInt()`.
fn num_int(value: f64) -> f64 {
    (value * PREC_FACTOR).trunc()
}

/// Abs( nNumber ), error 1089. Keeps the width of non-negative numbers.
fn abs(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match args.first() {
        Some(&Value::Int { value, width }) => Ok(if value >= 0 {
            Value::int_len(value, i32::from(width))
        } else {
            match value.checked_neg() {
                Some(v) => Value::int_put(v),
                None => Value::double(-(value as f64), 0),
            }
        }),
        Some(&Value::Double {
            value, decimals, ..
        }) => Ok(Value::double(value.abs(), decimals)),
        // Dates and one-character strings count as doubles.
        Some(v) => match v.param_num() {
            Some(n) => Ok(Value::double(n.abs(), 0)),
            None => Err(RtError::arg(1089, "ABS", &first_args(args, 1))),
        },
        None => Err(RtError::arg(1089, "ABS", &first_args(args, 1))),
    }
}

/// Int( nNumber ), error 1090. Cuts the decimals, keeps the width.
fn int(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match args.first() {
        Some(v @ Value::Int { .. }) => Ok(v.clone()),
        Some(v) if v.param_num().is_some() => {
            let width = match v {
                Value::Double { width, .. } => i32::from(*width),
                _ => 0,
            };
            Ok(Value::num_len(
                num_int(v.param_num().expect("numeric")),
                width,
                0,
                ctx.settings.decimals,
            ))
        }
        _ => Err(RtError::arg(1090, "INT", &first_args(args, 1))),
    }
}

/// Round( nNumber, nDecimals ), error 1094.
fn round(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(value), Some(decimals)) = (num_arg(args, 0), num_arg(args, 1)) else {
        return Err(RtError::arg(1094, "ROUND", &first_args(args, 2)));
    };
    let decimals = decimals as i32;
    if matches!(args[0], Value::Int { .. }) && decimals == 0 {
        return Ok(args[0].clone());
    }
    Ok(Value::num_len(
        num_round(value, decimals),
        0,
        decimals.max(0),
        ctx.settings.decimals,
    ))
}

/// Max()/Min() of two dates, numbers or logical values (`minmax.c`).
fn pick(args: &[Value], larger: bool, sub_code: u16, name: &str) -> Result<Value, RtError> {
    let choose_first = |first_ge: bool, first_le: bool| if larger { first_ge } else { first_le };
    match (args.first(), args.get(1)) {
        (Some(&Value::Date(a)), Some(&Value::Date(b))) => {
            Ok(Value::Date(if choose_first(a >= b, a <= b) {
                a
            } else {
                b
            }))
        }
        (Some(&Value::Int { value: a, .. }), Some(&Value::Int { value: b, .. })) => {
            Ok(Value::int_put(if choose_first(a >= b, a <= b) {
                a
            } else {
                b
            }))
        }
        (Some(a), Some(b)) if a.is_numeric() && b.is_numeric() => {
            let (x, y) = (a.as_f64().expect("numeric"), b.as_f64().expect("numeric"));
            Ok(if choose_first(x >= y, x <= y) {
                Value::double(x, a.decimals())
            } else {
                Value::double(y, b.decimals())
            })
        }
        (Some(&Value::Logical(a)), Some(&Value::Logical(b))) => {
            Ok(Value::Logical(if larger { a | b } else { a & b }))
        }
        _ => Err(RtError::arg(sub_code, name, &first_args(args, 2))),
    }
}

/// Max( xValue1, xValue2 ), error 1093.
fn max(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    pick(args, true, 1093, "MAX")
}

/// Min( xValue1, xValue2 ), error 1092.
fn min(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    pick(args, false, 1092, "MIN")
}

/// Mod( nDividend, nDivisor ): the CA-Clipper modulus, whose result has
/// the sign of the divisor. Errors are those of the `%` operator.
fn modulo(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(value), Some(base)) = (num_arg(args, 0), num_arg(args, 1)) else {
        return Err(RtError::arg(1085, "%", &first_args(args, 2)));
    };
    if base == 0.0 {
        // After the error block the dividend is returned, whatever the
        // block gives back.
        let result = Value::double(value, args[0].decimals());
        return Err(
            RtError::subst(gen::ZERODIV, 1341, "%", &first_args(args, 2)).with_result(result),
        );
    }
    let mut result = value % base;
    if result != 0.0 && (if value > 0.0 { base < 0.0 } else { base > 0.0 }) {
        result += base;
    }
    Ok(Value::double(result, ctx.settings.decimals))
}

/// Sqrt( nNumber ), error 1097; 0 for numbers not above zero.
fn sqrt(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match num_arg(args, 0) {
        Some(n) => Ok(Value::double(
            if n <= 0.0 { 0.0 } else { n.sqrt() },
            ctx.settings.decimals,
        )),
        None => Err(RtError::arg(1097, "SQRT", &first_args(args, 1))),
    }
}

/// Exp( nExponent ), error 1096.
fn exp(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match num_arg(args, 0) {
        Some(n) => {
            let result = n.exp();
            Ok(if result.is_infinite() {
                // hb_retndlen( HUGE_VAL, -1, -1 )
                Value::double_len(result, -1, -1, ctx.settings.decimals)
            } else {
                Value::double(result, ctx.settings.decimals)
            })
        }
        None => Err(RtError::arg(1096, "EXP", &first_args(args, 1))),
    }
}

/// Log( nNumber ), error 1095; minus infinity for numbers not above zero.
fn log(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match num_arg(args, 0) {
        Some(n) if n <= 0.0 => Ok(Value::double_len(
            f64::NEG_INFINITY,
            -1,
            -1,
            ctx.settings.decimals,
        )),
        Some(n) => Ok(Value::double(n.ln(), ctx.settings.decimals)),
        None => Err(RtError::arg(1095, "LOG", &first_args(args, 1))),
    }
}

/// StrZero( nNumber, [nLength], [nDecimals] ): Str() with leading zeros,
/// the minus sign first. Error 9999.
fn strzero(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if args.is_empty() || args.len() > 3 {
        return Ok(Value::Nil);
    }
    let error = || RtError::arg(9999, "STRZERO", &first_args(args, 3));
    // `hb_param( 1, HB_IT_NUMERIC )`: a date or a one-character string is
    // formatted as its number with no default width.
    let (num, width, decimals) = match &args[0] {
        Value::Date(julian) => (Num::Int(i64::from(*julian)), 0, 0),
        Value::String(s, _) if s.len() == 1 => (Num::Int(i64::from(s[0])), 0, 0),
        value => value.num().ok_or_else(error)?,
    };
    let number_arg = |index: usize| -> Result<Option<i64>, RtError> {
        match args.get(index) {
            None => Ok(None),
            Some(v) => v.param_num().map(|n| Some(n as i64)).ok_or_else(error),
        }
    };
    let width_arg = number_arg(1)?;
    let dec_arg = number_arg(2)?.filter(|&d| d != 0);
    let mut text = numfmt::item_str(num, width, decimals, None, width_arg, dec_arg);
    let negative = text.iter().position(|&b| b == b'-');
    if let Some(minus) = negative {
        text[minus] = b' ';
    }
    for byte in text.iter_mut() {
        if *byte != b' ' {
            break;
        }
        *byte = b'0';
    }
    if negative.is_some() {
        text[0] = b'-';
    }
    Ok(Value::string(text))
}

/// Number parsed by `Val()` (`hb_str2number()` without pcode rules).
#[derive(Debug, PartialEq)]
pub struct Parsed {
    pub int: Option<i64>,
    pub double: f64,
    pub width: i32,
    pub decimals: i32,
}

/// `hb_valStrnToNum()`: leading whitespace, a sign, digits and one dot;
/// parsing stops at the first other character.
pub fn parse_number(text: &[u8]) -> Parsed {
    let len = text.len();
    let mut pos = 0;
    while pos < len && matches!(text[pos], b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) {
        pos += 1;
    }
    let mut negative = false;
    if pos < len && text[pos] == b'-' {
        negative = true;
        pos += 1;
    } else if pos < len && text[pos] == b'+' {
        pos += 1;
    }
    let mut long: i64 = 0;
    let mut big = 0f64;
    let mut is_double = false;
    let mut has_dot = false;
    let mut width = pos as i32;
    let mut decimals = 0;
    let mut rest_decimals = 0;
    while pos < len {
        let c = text[pos];
        if c.is_ascii_digit() {
            let digit = i64::from(c - b'0');
            if is_double {
                big = big * 10.0 + digit as f64;
            } else if let Some(next) = long.checked_mul(10).and_then(|v| v.checked_add(digit)) {
                long = next;
            } else {
                big = long as f64 * 10.0 + digit as f64;
                is_double = true;
            }
            if has_dot {
                decimals += 1;
            } else {
                width += 1;
            }
        } else if c == b'.' && !has_dot {
            has_dot = true;
        } else {
            // The width still counts the characters up to a later dot.
            while !has_dot && pos < len {
                let skipped = text[pos];
                pos += 1;
                if skipped == b'.' {
                    has_dot = true;
                } else {
                    width += 1;
                }
            }
            if has_dot {
                rest_decimals = (len - pos) as i32;
            }
            break;
        }
        pos += 1;
    }
    if negative {
        if is_double {
            big = -big;
        } else {
            long = -long;
        }
    }
    if !is_double && has_dot {
        big = long as f64;
        is_double = true;
    }
    if decimals > 0 {
        big /= pow10(decimals);
    }
    let all_decimals = decimals + rest_decimals;
    let width = if width > 10 {
        if is_double {
            i32::from(crate::value::double_length(big))
        } else {
            long_length(long)
        }
    } else if all_decimals == 0 {
        len as i32
    } else if width == 0 {
        1
    } else if negative && width == 1 && (if is_double { big != 0.0 } else { long != 0 }) {
        2
    } else {
        width
    };
    Parsed {
        int: (!is_double).then_some(long),
        double: big,
        width,
        decimals: all_decimals,
    }
}

/// `HB_LONG_LENGTH()`.
fn long_length(value: i64) -> i32 {
    if !(-999_999_999..=9_999_999_999).contains(&value) {
        20
    } else {
        10
    }
}

/// Val( cNumber ), error 1098.
fn val(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(Value::String(text, _)) = args.first() else {
        return Err(RtError::arg(1098, "VAL", args));
    };
    let parsed = parse_number(text);
    Ok(match parsed.int {
        Some(value) => Value::int_len(value, parsed.width),
        None => Value::double_len(
            parsed.double,
            parsed.width,
            parsed.decimals,
            ctx.settings.decimals,
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounding_half_away_from_zero() {
        assert_eq!(num_round(2.5, 0), 3.0);
        assert_eq!(num_round(-2.5, 0), -3.0);
        assert_eq!(num_round(1.005, 2), 1.01);
        assert_eq!(num_round(1234.0, -2), 1200.0);
        assert_eq!(num_int(2.9999999999999996), 3.0);
    }

    #[test]
    fn parses_like_val() {
        let p = parse_number(b"123");
        assert_eq!((p.int, p.width, p.decimals), (Some(123), 3, 0));
        let p = parse_number(b"  12.50");
        assert_eq!((p.int, p.double, p.width, p.decimals), (None, 12.5, 4, 2));
        let p = parse_number(b"12a.34");
        assert_eq!((p.int, p.double, p.width, p.decimals), (None, 12.0, 3, 2));
        let p = parse_number(b"-5");
        assert_eq!((p.int, p.width), (Some(-5), 2));
        let p = parse_number(b"");
        assert_eq!((p.int, p.width), (Some(0), 0));
    }
}
