//! CT number, bit and colour functions and encryption (`source/ct/` of
//! xHarbour: `numconv.prg`, `ctmath2.c`, `trig.c`, `bit1.c`, `bit2.c`,
//! `ctcrypt.c`, `color.prg`, `ctrand.prg`), and the random numbers of
//! `source/rtl/hbrandom.c`.

use super::{bad, double, int, logical, long, num, random, seed, text};
use crate::error::RtError;
use crate::value::Value;
use crate::{Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("NTOC", ntoc),
    ("CTON", cton),
    ("FLOOR", floor),
    ("CEILING", ceiling),
    ("SIGN", sign),
    ("LOG10", log10),
    ("FACT", fact),
    ("PI", pi),
    ("SIN", sin),
    ("COS", cos),
    ("TAN", tan),
    ("ATAN", atan),
    ("RTOD", rtod),
    ("DTOR", dtor),
    ("ISBIT", is_bit),
    ("SETBIT", set_bit),
    ("CLEARBIT", clear_bit),
    ("NUMAND", num_and),
    ("NUMOR", num_or),
    ("NUMXOR", num_xor),
    ("NUMNOT", num_not),
    ("CRYPT", crypt),
    ("NTOCOLOR", ntocolor),
    ("COLORTON", colorton),
    ("RANDOM", ct_random),
    ("RAND", rand),
    ("HB_RANDOM", hb_random),
    ("HB_RANDOMINT", hb_random_int),
    ("HB_RANDOMSEED", hb_random_seed),
];

const DIGITS: &[u8; 36] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// Upper-case text without leading and trailing spaces.
fn upper_trim(s: &[u8]) -> Vec<u8> {
    let start = s.iter().position(|&b| b != b' ').unwrap_or(s.len());
    let end = s.iter().rposition(|&b| b != b' ').map_or(start, |p| p + 1);
    s[start..end].to_ascii_uppercase()
}

/// Value of the leading digits of `s` in `base`.
fn parse_base(s: &[u8], base: u32) -> f64 {
    let mut n = 0.0;
    for &b in s {
        match DIGITS.iter().position(|&d| d == b) {
            Some(d) if (d as u32) < base => n = n * f64::from(base) + d as f64,
            _ => break,
        }
    }
    n
}

/// A base argument: 10 by default.
fn base_arg(args: &[Value], index: usize) -> Option<i64> {
    match args.get(index) {
        None | Some(Value::Nil) => Some(10),
        _ => num(args, index).map(|_| long(args, index)),
    }
}

/// NToC( xNumber, [nBase], [nLength], [cPad] ): a number (or a
/// hexadecimal string) written in another base; negative numbers as 32
/// bits unsigned.
pub(super) fn ntoc(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let mut value = match args.first() {
        Some(Value::String(s, _)) => parse_base(&upper_trim(s), 16),
        _ => num(args, 0).unwrap_or(0.0),
    };
    let Some(base) = base_arg(args, 1).filter(|b| (2..=36).contains(b)) else {
        return Ok(Value::string(""));
    };
    if value < 0.0 {
        value += 4_294_967_296.0;
    }
    let mut digits = Vec::new();
    if value == 0.0 {
        digits.push(b'0');
    } else if value > 0.0 {
        let mut n = value.trunc();
        while n > 0.0 {
            let d = (n % base as f64) as usize;
            digits.push(DIGITS[d]);
            n = (n / base as f64).trunc();
        }
        if digits.is_empty() {
            digits.push(b'0');
        }
        digits.reverse();
    }
    if num(args, 2).is_some() {
        let width = long(args, 2).max(0) as usize;
        let pad: Option<&[u8]> = match args.get(3) {
            None | Some(Value::Nil) => Some(b" "),
            _ => text(args, 3),
        };
        if digits.len() > width {
            digits = vec![b'*'; width];
        } else if let Some(pad) = pad {
            let mut out = pad.repeat(width - digits.len());
            out.extend_from_slice(&digits);
            digits = out;
        }
    }
    Ok(Value::string(digits))
}

/// CToN( cNumber, [nBase], [lMode] ): value of a number written in a base;
/// `lMode` reads 16 bits signed.
pub(super) fn cton(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(s), Some(base)) = (text(args, 0), base_arg(args, 1)) else {
        return Ok(int(0));
    };
    if !(2..=36).contains(&base) {
        return Ok(int(0));
    }
    let mut n = parse_base(&upper_trim(s), base as u32);
    if logical(args, 2) == Some(true) && n > 32767.0 {
        n -= 65536.0;
    }
    Ok(Value::num_len(n, 0, 0, 0))
}

/// `hb_retnlen( d, 0, 0 )`.
fn whole(n: f64) -> Value {
    Value::num_len(n, 0, 0, 0)
}

/// Floor( nNumber ).
fn floor(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match num(args, 0) {
        Some(n) => Ok(whole(n.floor())),
        None => bad(ctx, args, "FLOOR", 1, double(ctx, 0.0)),
    }
}

/// Ceiling( nNumber ).
fn ceiling(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match num(args, 0) {
        Some(n) => Ok(whole(n.ceil())),
        None => bad(ctx, args, "CEILING", 1, double(ctx, 0.0)),
    }
}

/// Sign( nNumber ): -1, 0 or 1.
fn sign(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(n) = num(args, 0) else {
        return bad(ctx, args, "SIGN", 1, int(0));
    };
    Ok(int(if n > 0.0 {
        1
    } else if n < 0.0 {
        -1
    } else {
        0
    }))
}

/// Log10( nNumber ).
fn log10(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(match num(args, 0) {
        Some(n) if n > 0.0 => double(ctx, n.log10()),
        Some(_) => Value::double_len(f64::NEG_INFINITY, -1, -1, ctx.settings.decimals),
        None => return bad(ctx, args, "LOG10", 1, int(0)),
    })
}

/// Fact( nNumber ): factorial of 0..21, -1 for others.
fn fact(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(_) = num(args, 0) else {
        return bad(ctx, args, "FACT", 1, double(ctx, 0.0));
    };
    let n = long(args, 0);
    if !(0..22).contains(&n) {
        return Ok(double(ctx, -1.0));
    }
    Ok(double(ctx, (1..=n).map(|i| i as f64).product()))
}

/// A function of one number; other types are an argument error with the
/// value 0.
pub(super) fn unary(ctx: &Ctx<'_>, args: &[Value], name: &str, f: fn(f64) -> f64) -> Result<Value, RtError> {
    match num(args, 0) {
        Some(n) => Ok(double(ctx, f(n))),
        None => bad(ctx, args, name, 1, double(ctx, 0.0)),
    }
}

/// Pi().
fn pi(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(double(ctx, std::f64::consts::PI))
}

/// Sin( nRadians ).
fn sin(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    unary(ctx, args, "SIN", f64::sin)
}

/// Cos( nRadians ).
fn cos(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    unary(ctx, args, "COS", f64::cos)
}

/// Tan( nRadians ).
fn tan(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    unary(ctx, args, "TAN", f64::tan)
}

/// Atan( nNumber ).
fn atan(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    unary(ctx, args, "ATAN", f64::atan)
}

/// RToD( nRadians ): degrees.
fn rtod(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    unary(ctx, args, "RTOD", |n| 180.0 / std::f64::consts::PI * n)
}

/// DToR( nDegrees ): radians.
fn dtor(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    unary(ctx, args, "RTOD", |n| std::f64::consts::PI / 180.0 * n)
}

/// `hb_hextonum()`: a hexadecimal string after leading spaces, 0 if any
/// other character follows.
fn hex_to_num(s: &[u8]) -> u64 {
    let mut n: u64 = 0;
    for &b in s.iter().skip_while(|&&b| b == b' ') {
        let Some(d) = (b as char).to_digit(16) else {
            return 0;
        };
        n = (n << 4) + u64::from(d);
    }
    n
}

/// A 32-bit argument of the bit functions: a number or a hexadecimal
/// string (`__getparam`).
pub(super) fn bits(args: &[Value], index: usize) -> Option<i32> {
    match args.get(index) {
        Some(Value::String(s, _)) => Some(hex_to_num(s) as i32),
        _ => num(args, index).map(|_| long(args, index) as i32),
    }
}

/// A 32-bit result: -1 as an integer, others unsigned as a double.
fn unsigned(ctx: &Ctx<'_>, n: i32) -> Value {
    if n == -1 {
        int(-1)
    } else {
        double(ctx, f64::from(n as u32))
    }
}

/// IsBit( xNumber, [nBit] ): tests bit `nBit` (1 by default).
fn is_bit(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let bit_ok = matches!(args.get(1), None | Some(Value::Nil)) || num(args, 1).is_some();
    let (Some(n), true) = (bits(args, 0), bit_ok) else {
        return Ok(Value::Logical(false));
    };
    let bit = if num(args, 1).is_some() { long(args, 1) } else { 1 };
    // rHarbour rule: bits outside 1..32 are clear (undefined in C).
    let set = (1..=32).contains(&bit) && (n as u32) & (1u32 << (bit - 1)) != 0;
    Ok(Value::Logical(set))
}

/// SetBit() and ClearBit(): changes bits 1..32; -1 for a bad argument.
fn change_bits(ctx: &Ctx<'_>, args: &[Value], set: bool) -> Value {
    let Some(mut n) = bits(args, 0) else {
        return int(-1);
    };
    for index in 1..args.len() {
        let bit = long(args, index);
        if num(args, index).is_none() || !(1..=32).contains(&bit) {
            return int(-1);
        }
        let mask = 1i32.wrapping_shl(bit as u32 - 1);
        n = if set { n | mask } else { n & !mask };
    }
    unsigned(ctx, n)
}

/// SetBit( xNumber, nBit, ... ).
fn set_bit(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(change_bits(ctx, args, true))
}

/// ClearBit( xNumber, nBit, ... ).
fn clear_bit(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(change_bits(ctx, args, false))
}

/// NumAnd(), NumOr(), NumXor() of two or more numbers or hexadecimal
/// strings; -1 for a bad argument.
fn num_op(ctx: &Ctx<'_>, args: &[Value], op: fn(i32, i32) -> i32) -> Value {
    if args.len() < 2 {
        return int(-1);
    }
    let mut result = 0;
    let Some(mut first) = bits(args, 0) else {
        return int(-1);
    };
    for index in 1..args.len() {
        let Some(n) = bits(args, index) else {
            return int(-1);
        };
        result = op(first, n);
        first = result;
    }
    if result > 0 {
        int(i64::from(result))
    } else {
        double(ctx, f64::from(result as u32))
    }
}

/// NumAnd( xNumber1, xNumber2, ... ).
fn num_and(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(num_op(ctx, args, |a, b| a & b))
}

/// NumOr( xNumber1, xNumber2, ... ).
fn num_or(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(num_op(ctx, args, |a, b| a | b))
}

/// NumXor( xNumber1, xNumber2, ... ).
fn num_xor(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(num_op(ctx, args, |a, b| a ^ b))
}

/// NumNot( xNumber ): the lower 16 bits inverted.
fn num_not(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(match bits(args, 0) {
        Some(n) => int(i64::from(!n as u16)),
        None => int(-1),
    })
}

/// Crypt( cString, cKey ): encrypts or decrypts (the same operation) with
/// the algorithm of CA-Tools; a key shorter than 2 bytes gives "".
fn crypt(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let key = text(args, 1).unwrap_or_default();
    if key.len() < 2 {
        return Ok(Value::string(""));
    }
    let data = text(args, 0).unwrap_or_default();
    let lo = |w: u16| (w & 0xFF) as u8;
    let hi = |w: u16| (w >> 8) as u8;
    let make = |l: u8, h: u8| u16::from(l) | (u16::from(h) << 8);
    let mut seed2 = (u16::from(key[0]) | (u16::from(key[1]) << 8)) ^ (key.len() as u16);
    let mut seed1: u16 = 0xAAAA;
    let mut out = Vec::with_capacity(data.len());
    for (i, &byte) in data.iter().enumerate() {
        let mixed = byte ^ key[i % key.len()];
        let mut t2 = make(lo(seed2) ^ hi(seed2), hi(seed2));
        t2 = t2.rotate_right(u32::from(lo(t2)) % 16);
        t2 ^= seed1;
        t2 = t2.wrapping_add(16);
        seed2 = t2;
        let mut rounds = (t2 & 0x1E) + 2;
        let mut t1 = seed1;
        // `rounds` is even; the C loop counts it down twice a pass.
        loop {
            rounds -= 1;
            t1 = t1.rotate_right(u32::from(lo(rounds)) % 16);
            t1 = t1.swap_bytes();
            t1 = make(lo(t1) ^ 0xFF, hi(t1));
            t1 = t1.rotate_left(1);
            t1 ^= 0xAAAA;
            t1 = make(lo(t1).rotate_left(1), hi(t1));
            rounds -= 1;
            if rounds == 0 {
                break;
            }
        }
        seed1 = t1;
        out.push(mixed ^ lo(t1));
    }
    Ok(Value::string(out))
}

const COLOR_LETTERS: [&str; 8] = ["N", "B", "G", "BG", "R", "BR", "GR", "W"];

/// NToColor( nAttribute, [lLetters] ): "nn/nn" or "W+/B*" text of a colour
/// attribute.
fn ntocolor(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(n) = args.first().filter(|v| v.is_numeric()).and_then(Value::as_f64) else {
        return Ok(Value::string(""));
    };
    if !(0.0..256.0).contains(&n) {
        return Ok(Value::string(""));
    }
    let fore = (n % 16.0) as usize;
    let back = (n / 16.0) as usize;
    if logical(args, 1) != Some(true) {
        return Ok(Value::string(format!("{fore:02}/{back:02}")));
    }
    Ok(Value::string(format!(
        "{}{}/{}{}",
        COLOR_LETTERS[fore % 8],
        if fore > 7 { "+" } else { "" },
        COLOR_LETTERS[back % 8],
        if back > 7 { "*" } else { "" }
    )))
}

/// Colour number of letters ("B", "GR", "W" ...).
fn letters_value(s: &[u8]) -> i64 {
    let s = s.to_ascii_uppercase();
    let has = |c: u8| s.contains(&c);
    i64::from(has(b'B')) + 2 * i64::from(has(b'G')) + 4 * i64::from(has(b'R')) + 7 * i64::from(has(b'W'))
}

fn trim(s: &[u8]) -> &[u8] {
    let start = s.iter().position(|&b| b != b' ').unwrap_or(s.len());
    let end = s.iter().rposition(|&b| b != b' ').map_or(start, |p| p + 1);
    &s[start..end]
}

/// ColorToN( cColor ): attribute of the first colour of a colour string.
fn colorton(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if let Some(v) = args.first().filter(|v| v.is_numeric()) {
        return Ok(v.clone());
    }
    let Some(color) = text(args, 0) else {
        return Ok(int(0));
    };
    let color = match color.iter().position(|&b| b == b',') {
        Some(p) => &color[..p],
        None => color,
    };
    let (mut fore, mut back) = match color.iter().position(|&b| b == b'/') {
        Some(p) => (trim(&color[..p]).to_vec(), trim(&color[p + 1..]).to_vec()),
        None => (color.to_vec(), Vec::new()),
    };
    let mut strip = |c: u8| -> bool {
        let found = fore.contains(&c) || back.contains(&c);
        fore.retain(|&b| b != c);
        back.retain(|&b| b != c);
        found
    };
    let high = strip(b'+');
    let blink = strip(b'*');
    let val = |s: &[u8]| -> i64 {
        let digits: Vec<u8> = trim(s).iter().take_while(|b| b.is_ascii_digit()).copied().collect();
        std::str::from_utf8(&digits).ok().and_then(|d| d.parse().ok()).unwrap_or(0)
    };
    let (nf, nb) = (val(&fore), val(&back));
    if nf > 0 || nb > 0 {
        return Ok(int(nf + nb * 16));
    }
    if fore.len() > 2 || back.len() > 2 {
        return Ok(int(0));
    }
    let (mut f, mut b) = (letters_value(&fore), letters_value(&back));
    if f > 7 || b > 7 {
        return Ok(int(0));
    }
    f += if high { 8 } else { 0 };
    b += if blink { 8 } else { 0 };
    Ok(int(f + b * 16))
}

/// Random( [lMode] ): a number 0..65535, with .F. -32768..32767.
fn ct_random(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (low, high) = if logical(args, 0) == Some(false) {
        (-32768i64, 32767i64)
    } else {
        (0, 65535)
    };
    let r = random(&mut ctx.settings.ct);
    Ok(int(low + (r * (high - low + 1) as f64) as i64))
}

/// Rand( [nSeed] ): a number in 0..1.
fn rand(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if num(args, 0).is_some() {
        seed(&mut ctx.settings.ct, Some(long(args, 0)));
    }
    let r = random(&mut ctx.settings.ct);
    Ok(double(ctx, r))
}

/// hb_Random( [nMax] | [nMin, nMax] ): a number in 0..1, 0..nMax or
/// nMin..nMax.
fn hb_random(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let r = random(&mut ctx.settings.ct);
    let value = match (num(args, 0), num(args, 1)) {
        (None, _) => r,
        (Some(max), None) => r * max,
        (Some(a), Some(b)) => {
            let (low, high) = if b > a { (a, b) } else { (b, a) };
            r * (high - low) + low
        }
    };
    Ok(double(ctx, value))
}

/// hb_RandomInt( [nMax] | [nMin, nMax] ): 0 or 1, 1..nMax or nMin..nMax.
fn hb_random_int(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let r = random(&mut ctx.settings.ct);
    let value = match (num(args, 0), num(args, 1)) {
        (None, _) => i64::from(r < 0.5),
        (Some(max), None) => 1 + (r * max.trunc()) as i64,
        (Some(a), Some(b)) => {
            let (low, high) = if a > b { (b as i64, a as i64) } else { (a as i64, b as i64) };
            low + (r * (high - low + 1) as f64) as i64
        }
    };
    Ok(int(value))
}

/// hb_RandomSeed( [nSeed] ).
fn hb_random_seed(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let value = num(args, 0).map(|_| long(args, 0));
    seed(&mut ctx.settings.ct, value);
    Ok(Value::Nil)
}
