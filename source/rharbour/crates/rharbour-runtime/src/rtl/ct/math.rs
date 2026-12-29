//! CT trigonometry, finance, conversion and bit functions (`source/ct/` of
//! xHarbour: `trig.c`, `finan.c`, `num1.c`, `exponent.c`, `ftoc.c`,
//! `misc1.c`, `misc2.c`, `blank.c`, `intneg.c`, `numlohi.c`, `numcount.c`,
//! `bit1.c`, `bit3.c`, `ctmath.c` and `numconv.prg`).

use super::numbers::{bits, cton, ntoc, unary};
use super::{bad, bad_value, by_ref, double, int, logical, long, num, text};
use crate::error::RtError;
use crate::value::Value;
use crate::{date, Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("ASIN", asin),
    ("ACOS", acos),
    ("ATN2", atn2),
    ("COT", cot),
    ("SINH", sinh),
    ("COSH", cosh),
    ("TANH", tanh),
    ("FV", fv),
    ("PV", pv),
    ("PAYMENT", payment),
    ("PERIODS", periods),
    ("RATE", rate),
    ("CELSIUS", celsius),
    ("FAHRENHEIT", fahrenheit),
    ("INFINITY", infinity),
    ("MANTISSA", mantissa),
    ("EXPONENT", exponent),
    ("SETPREC", set_prec),
    ("GETPREC", get_prec),
    ("FTOC", ftoc),
    ("CTOF", ctof),
    ("XTOC", xtoc),
    ("LTON", lton),
    ("LTOC", ltoc),
    ("BITTOC", bit_to_c),
    ("CTOBIT", c_to_bit),
    ("NUMLOW", num_low),
    ("NUMHIGH", num_high),
    ("INTNEG", int_neg),
    ("INTPOS", int_pos),
    ("NUMCOUNT", num_count),
    ("NUMROL", num_rol),
    ("NUMMIRR", num_mirr),
    ("NUMANDX", num_and_x),
    ("NUMORX", num_or_x),
    ("NUMXORX", num_xor_x),
    ("NUMNOTX", num_not_x),
    ("NUMROLX", num_rol_x),
    ("NUMMIRRX", num_mirr_x),
    ("COMPLEMENT", complement),
    ("NUL", nul),
    ("BLANK", blank),
    ("INVERTATTR", invert_attr),
];

type Outcome = Result<Value, RtError>;

/// ASin( nSine ): the angle in radians.
fn asin(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    unary(ctx, args, "ASIN", f64::asin)
}

/// ACos( nCosine ): the angle in radians.
fn acos(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    unary(ctx, args, "ACOS", f64::acos)
}

/// Atn2( nSine, nCosine ): the angle of a point in radians.
fn atn2(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    match (num(args, 0), num(args, 1)) {
        (Some(y), Some(x)) => Ok(double(ctx, y.atan2(x))),
        _ => bad(ctx, args, "ATN2", 2, double(ctx, 0.0)),
    }
}

/// Cot( nRadians ).
fn cot(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    unary(ctx, args, "COT", |n| 1.0 / n.tan())
}

/// SinH( nArea ).
fn sinh(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    unary(ctx, args, "SINH", f64::sinh)
}

/// CosH( nArea ).
fn cosh(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    unary(ctx, args, "COSH", f64::cosh)
}

/// TanH( nArea ).
fn tanh(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    unary(ctx, args, "TANH", f64::tanh)
}

/// A financial function of three numbers.
fn finance(ctx: &Ctx<'_>, args: &[Value], name: &str, f: fn(f64, f64, f64) -> f64) -> Outcome {
    match (num(args, 0), num(args, 1), num(args, 2)) {
        (Some(a), Some(b), Some(c)) => Ok(double(ctx, f(a, b, c))),
        _ => bad(ctx, args, name, 3, double(ctx, 0.0)),
    }
}

/// FV( nDeposit, nInterest, nPeriods ): the capital saved by regular
/// deposits.
fn fv(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    finance(ctx, args, "FV", |deposit, interest, periods| {
        if interest == 0.0 {
            deposit * periods
        } else {
            deposit * ((1.0 + interest).powf(periods) - 1.0) / interest
        }
    })
}

/// PV( nPayment, nInterest, nPeriods ): the loan that the payments
/// repay.
fn pv(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    finance(ctx, args, "PV", |payment, interest, periods| {
        if interest == 0.0 {
            payment * periods
        } else {
            payment * (1.0 - (1.0 + interest).powf(-periods)) / interest
        }
    })
}

/// Payment( nLoan, nInterest, nPeriods ): the regular payment of a loan.
fn payment(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    finance(ctx, args, "PAYMENT", |loan, interest, periods| {
        if interest == 0.0 {
            loan / periods
        } else {
            loan * interest / (1.0 - (1.0 + interest).powf(-periods))
        }
    })
}

/// Periods( nLoan, nPayment, nInterest ): the number of payments, -1 when
/// they do not cover the interest.
fn periods(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    finance(ctx, args, "PERIODS", |loan, payment, interest| {
        if payment <= loan * interest {
            -1.0
        } else if interest == 0.0 {
            loan / payment
        } else {
            -(1.0 - loan * interest / payment).ln() / (1.0 + interest).ln()
        }
    })
}

/// Rate( nLoan, nPayment, nPeriods ): the interest of a loan. xHarbour
/// looks for it in steps of 1 % a year (0.000833333 a month), ten times
/// smaller after each step too far, up to 85 % a month; the result has
/// the same rounding.
fn rate(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    finance(ctx, args, "RATE", |loan, payment, periods| {
        const STEP: f64 = 0.000833333;
        let mut steps = 1.0;
        let mut scale = 1.0;
        // rHarbour rule: a payment without an answer ends when the scale
        // vanishes (the loop of xHarbour does not end).
        while steps < 1020.0 && scale > 0.0 {
            let interest = steps * STEP;
            let growth = (1.0 + interest).powf(periods);
            let needed = loan * (growth * interest / (growth - 1.0));
            if needed > payment {
                steps -= scale;
                scale *= 0.1;
                if needed - payment < 0.00001 {
                    break;
                }
            } else {
                steps += scale;
            }
        }
        steps * STEP
    })
}

/// Celsius( nFahrenheit ).
fn celsius(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    unary(ctx, args, "CELSIUS", |n| (5.0 / 9.0) * (n - 32.0))
}

/// Fahrenheit( nCelsius ).
fn fahrenheit(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    unary(ctx, args, "FAHRENHEIT", |n| (9.0 / 5.0) * n + 32.0)
}

/// Infinity( [lLargest] ): the largest number of Clipper, or the largest
/// one the system has.
fn infinity(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let largest = logical(args, 0) == Some(true);
    Ok(double(ctx, if largest { f64::MAX } else { 93_786_976_294_838_206_460.0 }))
}

/// Bits of a double without the sign and the exponent.
const FRACTION: u64 = 0x800F_FFFF_FFFF_FFFF;

/// Mantissa( nNumber ): between 1 and 2, with the sign of the number.
fn mantissa(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let n = num(args, 0).unwrap_or(0.0);
    let result = if n == 0.0 {
        n
    } else {
        f64::from_bits((n.to_bits() & FRACTION) | (1023 << 52))
    };
    Ok(double(ctx, result))
}

/// Exponent( nNumber ): the power of two.
fn exponent(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let n = num(args, 0).unwrap_or(0.0);
    Ok(int(if n == 0.0 {
        0
    } else {
        (n.to_bits() >> 52 & 0x7FF) as i64 - 1023
    }))
}

/// SetPrec( nDigits ): 1 to 16; only `GetPrec()` uses it, as in xHarbour.
fn set_prec(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    match num(args, 0).map(|_| long(args, 0)) {
        Some(digits @ 1..=16) => {
            ctx.settings.ct.precision = Some(digits as u8);
            Ok(nothing())
        }
        _ => bad_value(ctx, args, "SETPREC", 1, nothing()),
    }
}

/// GetPrec().
fn get_prec(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let digits = int(i64::from(ctx.settings.ct.precision.unwrap_or(16)));
    if args.is_empty() {
        Ok(digits)
    } else {
        bad_value(ctx, args, "GETPREC", 1, digits)
    }
}

fn nothing() -> Value {
    Value::string("")
}

/// FToC( nNumber ): the eight bytes of the number in memory.
fn ftoc(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    Ok(Value::string(num(args, 0).unwrap_or(0.0).to_le_bytes()))
}

/// CToF( cNumber ): the number of `FToC()`.
fn ctof(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let bytes = text(args, 0).and_then(|s| s.first_chunk::<8>());
    Ok(double(ctx, bytes.map_or(0.0, |b| f64::from_le_bytes(*b))))
}

/// XToC( xValue ): strings as they are, dates as `DToS()`, numbers as
/// `FToC()`, logical values as "T" and "F".
fn xtoc(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    match args.first() {
        Some(Value::String(s, _)) => Ok(Value::string(s)),
        Some(Value::Date(julian) | Value::Timestamp { julian, .. }) => {
            Ok(Value::string(date::to_dtos(*julian)))
        }
        Some(Value::Logical(_)) => ltoc(ctx, args),
        _ if num(args, 0).is_some() => ftoc(ctx, args),
        _ => Ok(nothing()),
    }
}

/// LToN( lValue ): 1 or 0.
fn lton(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    Ok(int(i64::from(logical(args, 0) == Some(true))))
}

/// LToC( lValue ): "T" or "F".
fn ltoc(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    Ok(Value::string(if logical(args, 0) == Some(true) { "T" } else { "F" }))
}

/// The last 16 characters.
fn last_16(s: &[u8]) -> &[u8] {
    &s[s.len().saturating_sub(16)..]
}

/// BitToC( nInteger, cPattern, [lSpaces] ): the characters of the pattern
/// whose bits are set, the last one for bit 1; with lSpaces others are
/// spaces.
fn bit_to_c(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let number = args.first().cloned().unwrap_or(Value::Nil);
    let binary = ntoc(ctx, &[number, Value::int_put(2), Value::int_put(16)])?;
    let Value::String(binary, _) = binary else {
        return Ok(nothing());
    };
    let pattern = last_16(text(args, 1).unwrap_or(b""));
    let spaces = logical(args, 2) == Some(true);
    let mut out = Vec::new();
    for (i, &bit) in binary.iter().rev().enumerate() {
        if bit == b'1' {
            out.extend(pattern.len().checked_sub(i + 1).map(|at| pattern[at]));
        } else if spaces {
            out.push(b' ');
        }
    }
    out.reverse();
    let skip = out.len().saturating_sub(pattern.len());
    Ok(Value::string(&out[skip..]))
}

/// CToBit( cString, cPattern ): the number whose bits say which
/// characters of the pattern are in the string.
fn c_to_bit(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let chars = last_16(text(args, 0).unwrap_or(b""));
    let pattern = last_16(text(args, 1).unwrap_or(b""));
    let digits: Vec<u8> = pattern
        .iter()
        .map(|c| if chars.contains(c) { b'1' } else { b'0' })
        .collect();
    cton(ctx, &[Value::string(digits), Value::int_put(2)])
}

/// NumLow( xNumber ): the lower byte.
fn num_low(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    Ok(int(i64::from(bits(args, 0).unwrap_or(0) & 0xFF)))
}

/// NumHigh( xNumber ): the higher byte of 16 bits.
fn num_high(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    Ok(int(i64::from(bits(args, 0).unwrap_or(0) >> 8 & 0xFF)))
}

/// The number of IntNeg() and IntPos() in 16 bits; 0 for one below
/// -32767.
fn word(args: &[Value]) -> u16 {
    let n = bits(args, 0).unwrap_or(0);
    if n < -32767 {
        0
    } else {
        n as u16
    }
}

/// IntNeg( xNumber, [l32bit] ): an integer read with a sign.
fn int_neg(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    Ok(int(if logical(args, 1) == Some(true) {
        i64::from(bits(args, 0).unwrap_or(0))
    } else {
        i64::from(word(args) as i16)
    }))
}

/// IntPos( xNumber, [l32bit] ): an integer read without a sign.
fn int_pos(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    Ok(int(if logical(args, 1) == Some(true) {
        i64::from(bits(args, 0).unwrap_or(0) as u32)
    } else {
        i64::from(word(args))
    }))
}

/// NumCount( [nNumber], [lSet] ): adds to a counter, or sets it.
fn num_count(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let counter = &mut ctx.settings.ct.counter;
    if num(args, 0).is_some() {
        let n = long(args, 0) as i32;
        *counter = if logical(args, 1) == Some(true) {
            n
        } else {
            counter.wrapping_add(n)
        };
    }
    Ok(int(i64::from(*counter)))
}

/// The lower `width` bits of `n` (1 to 32) as a mask.
fn mask(width: u32) -> u32 {
    if width >= 32 {
        u32::MAX
    } else {
        (1 << width) - 1
    }
}

/// `n` with its lower `width` bits rotated to the left.
fn rotate(n: u32, count: u32, width: u32) -> u32 {
    let low = n & mask(width);
    let count = count % width;
    let turned = if count == 0 {
        low
    } else {
        low << count | low >> (width - count)
    };
    n & !mask(width) | turned & mask(width)
}

/// `n` with its lower `width` bits in the opposite order.
fn mirror(n: u32, width: u32) -> u32 {
    n & !mask(width) | n.reverse_bits() >> (32 - width)
}

/// 8 bits for .T., otherwise 16.
fn byte_or_word(args: &[Value], index: usize) -> u32 {
    if logical(args, index) == Some(true) {
        8
    } else {
        16
    }
}

/// NumRoL( xNumber, xCount, [l8bit] ): 16 or 8 bits rotated to the left.
fn num_rol(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let n = bits(args, 0).unwrap_or(0) as u16;
    let count = bits(args, 1).unwrap_or(0) as u16;
    let width = byte_or_word(args, 2);
    Ok(int(i64::from(rotate(u32::from(n), u32::from(count), width))))
}

/// NumMirr( xNumber, [l8bit] ): 16 or 8 bits in the opposite order.
fn num_mirr(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let n = bits(args, 0).unwrap_or(0) as u16;
    Ok(int(i64::from(mirror(u32::from(n), byte_or_word(args, 1)))))
}

/// The number of bits of the Num…X() functions: 32 for NIL and 0.
fn bit_count(args: &[Value]) -> u32 {
    match long(args, 0) as u16 {
        0 => 32,
        n if n > 32 => u32::from(n) % 32,
        n => u32::from(n),
    }
}

/// Num…X( [nBits], xNumber1, xNumber2, ... ): an operation on `nBits`
/// bits, the result has the sign of the highest one; NIL for a bad
/// argument.
fn op_x(args: &[Value], numbers: std::ops::Range<usize>, op: fn(i32, i32) -> i32) -> Value {
    if !matches!(args.first(), None | Some(Value::Nil)) && num(args, 0).is_none() {
        return Value::Nil;
    }
    let mut numbers = numbers.map(|index| bits(args, index));
    let Some(Some(mut result)) = numbers.next() else {
        return Value::Nil;
    };
    for n in numbers {
        let Some(n) = n else {
            return Value::Nil;
        };
        result = op(result, n);
    }
    signed(result as u32, bit_count(args))
}

/// The lower `width` bits read with a sign.
fn signed(n: u32, width: u32) -> Value {
    if width == 0 {
        return int(0);
    }
    let shift = 32 - width;
    int(i64::from((n << shift) as i32 >> shift))
}

/// NumAndX( [nBits], xNumber1, xNumber2, ... ).
fn num_and_x(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    Ok(op_x(args, 1..args.len().max(2), |a, b| a & b))
}

/// NumOrX( [nBits], xNumber1, xNumber2, ... ).
fn num_or_x(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    Ok(op_x(args, 1..args.len().max(2), |a, b| a | b))
}

/// NumXorX( [nBits], xNumber1, xNumber2 ).
fn num_xor_x(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    Ok(op_x(args, 1..3, |a, b| a ^ b))
}

/// NumNotX( [nBits], xNumber ).
fn num_not_x(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let Some(n) = bits(args, 1) else {
        return Ok(Value::Nil);
    };
    let size_ok = matches!(args.first(), None | Some(Value::Nil)) || num(args, 0).is_some();
    Ok(if size_ok {
        signed(!n as u32, bit_count(args))
    } else {
        Value::Nil
    })
}

/// NumRoLX( [nBits], xNumber, xCount ).
fn num_rol_x(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let Some(n) = bits(args, 1) else {
        return Ok(Value::Nil);
    };
    let count = bits(args, 2).unwrap_or(0) as u16;
    let width = bit_count(args);
    let turned = match width {
        0 => n,
        _ => rotate(n as u32, u32::from(count), width) as i32,
    };
    Ok(int(i64::from(turned)))
}

/// NumMirrX( [nBits], xNumber ).
fn num_mirr_x(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let Some(n) = bits(args, 1) else {
        return Ok(Value::Nil);
    };
    let turned = match bit_count(args) {
        0 => n,
        width => mirror(n as u32, width) as i32,
    };
    Ok(int(i64::from(turned)))
}

/// Complement( xValue ): the opposite value of the same type, for
/// descending indexes; NIL for other types.
fn complement(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    /// `DToC( Complement( date ) )` of CT turns the order of dates.
    const DATES: i32 = 4_537_847;
    Ok(match args.first() {
        Some(Value::String(s, _)) => Value::string(s.iter().map(|b| !b).collect::<Vec<u8>>()),
        Some(Value::Date(julian) | Value::Timestamp { julian, .. }) => Value::Date(DATES - julian),
        Some(Value::Logical(b)) => Value::Logical(!b),
        _ => match num(args, 0) {
            Some(n) => double(ctx, -n),
            None => Value::Nil,
        },
    })
}

/// Nul( [xAnything] ): an empty string.
fn nul(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Outcome {
    Ok(nothing())
}

/// Blank( xValue, [lSpaces] ): an empty value of the same type; a string
/// of spaces of the same length with lSpaces.
fn blank(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let empty = match args.first() {
        Some(Value::String(s, _)) if logical(args, 1) == Some(true) => {
            Value::string(vec![b' '; s.len()])
        }
        Some(Value::String(..)) => nothing(),
        Some(Value::Date(_) | Value::Timestamp { .. }) => Value::Date(0),
        Some(Value::Array(array)) => {
            if by_ref(ctx, 0) {
                ctx.heap.items_mut(*array).clear();
            }
            ctx.heap.array(Vec::new())
        }
        _ if num(args, 0).is_some() => int(0),
        _ => Value::Logical(false),
    };
    if !matches!(empty, Value::Array(_)) && !matches!(args.first(), None | Some(Value::Nil)) {
        ctx.set_ref(0, empty.clone());
    }
    Ok(if ctx.settings.ct.no_result { Value::Nil } else { empty })
}

/// InvertAttr( cnColor ): the foreground and the background exchanged,
/// the blink bit with the intensity.
fn invert_attr(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let color = match text(args, 0) {
        Some(s) => crate::gt::color_to_n(s) as i64,
        None => long(args, 0),
    };
    Ok(int(((color & 15) << 4) + (color >> 4 & 15)))
}
