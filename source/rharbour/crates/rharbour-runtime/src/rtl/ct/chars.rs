//! CT functions that change or list the characters of a string
//! (`source/ct/` of xHarbour: `addascii.c`, `asciisum.c`, `charevod.c`,
//! `charlist.c`, `charone.c`, `charop.c`, `charsort.c`, `charswap.c`,
//! `ctchksum.c`, `ctpad.c`, `justify.c`, `pack.c`, `range.c`, `remove.c`,
//! `replace.c`, `strswap.c`, `tab.c`, `wordrepl.c`, `wordtoch.c`,
//! `spread.prg`, `ctstr.c`).

use std::cmp::Ordering;

use super::strings::search_exact;
use super::{bad, bad_value, by_ref, char_of, double, int, logical, long, no_result, num, size, store, text};
use crate::error::RtError;
use crate::value::Value;
use crate::{Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("ADDASCII", add_ascii),
    ("ASCIISUM", ascii_sum),
    ("CHARADD", char_add),
    ("CHARAND", char_and),
    ("CHAREVEN", char_even),
    ("CHARHIST", char_hist),
    ("CHARLIST", char_list),
    ("CHARNOLIST", char_no_list),
    ("CHARNOT", char_not),
    ("CHARODD", char_odd),
    ("CHARONE", char_one),
    ("CHAROR", char_or),
    ("CHARPACK", char_pack),
    ("CHARRLL", char_rll),
    ("CHARRLR", char_rlr),
    ("CHARSHL", char_shl),
    ("CHARSHR", char_shr),
    ("CHARSLIST", char_s_list),
    ("CHARSORT", char_sort),
    ("CHARSPREAD", char_spread),
    ("CHARSUB", char_sub),
    ("CHARSWAP", char_swap),
    ("CHARUNPACK", char_unpack),
    ("CHARXOR", char_xor),
    ("CHECKSUM", check_sum),
    ("CSETREF", cset_ref),
    ("EXPAND", expand),
    ("JUSTLEFT", just_left),
    ("JUSTRIGHT", just_right),
    ("PADLEFT", pad_left),
    ("PADRIGHT", pad_right),
    ("RANGEREM", range_rem),
    ("RANGEREPL", range_repl),
    ("REMALL", rem_all),
    ("REMLEFT", rem_left),
    ("REMRIGHT", rem_right),
    ("REPLALL", repl_all),
    ("REPLLEFT", repl_left),
    ("REPLRIGHT", repl_right),
    ("STRSWAP", str_swap),
    ("TABEXPAND", tab_expand),
    ("TABPACK", tab_pack),
    ("WORDONE", word_one),
    ("WORDREPL", word_repl),
    ("WORDSWAP", word_swap),
    ("WORDTOCHAR", word_to_char),
];

fn empty() -> Value {
    Value::string("")
}

const FALSE: Value = Value::Logical(false);

/// `value`, or `silent` when `CSetRef()` suppresses the result.
fn unless_ref(ctx: &Ctx<'_>, index: usize, value: Value, silent: Value) -> Value {
    if no_result(ctx, index) {
        silent
    } else {
        value
    }
}

/// CSetRef( [lNoResult] ): with .T. the functions that change an argument
/// passed by reference do not return the result; returns the previous
/// setting.
fn cset_ref(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let old = Value::Logical(ctx.settings.ct.no_result);
    if let Some(new) = logical(args, 0) {
        ctx.settings.ct.no_result = new;
    } else if !args.is_empty() {
        return bad_value(ctx, args, "CSETREF", 1, old);
    }
    Ok(old)
}

/// AddAscii( [@]cString, nValue, [nPosition], [lCarryOver] ): adds to the
/// character at a position (the last by default), with a carry to the
/// characters on its left.
fn add_ascii(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(s) = text(args, 0) else {
        let value = unless_ref(ctx, 0, empty(), FALSE);
        return bad(ctx, args, "ADDASCII", 4, value);
    };
    let pos = size(args, 2).unwrap_or(s.len());
    if pos > s.len() || num(args, 1).is_none() || s.is_empty() {
        let value = unless_ref(ctx, 0, Value::string(s), FALSE);
        return bad_value(ctx, args, "ADDASCII", 4, value);
    }
    let mut value = long(args, 1);
    let mut out = s.to_vec();
    if logical(args, 3) == Some(true) {
        for c in out[..pos].iter_mut().rev() {
            if value == 0 {
                break;
            }
            let sum = i64::from(*c) + value % 256;
            value /= 256;
            value += i64::from(sum > 255) - i64::from(sum < 0);
            *c = sum as u8;
        }
    } else if pos > 0 {
        out[pos - 1] = (i64::from(out[pos - 1]) + value) as u8;
    }
    Ok(store(ctx, 0, Value::string(out), FALSE))
}

/// AsciiSum( cString ): sum of the character codes.
fn ascii_sum(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match text(args, 0) {
        Some(s) => Ok(int(s.iter().map(|&b| i64::from(b)).sum::<i64>() as i32 as i64)),
        None => bad(ctx, args, "ASCIISUM", 1, int(0)),
    }
}

/// CheckSum( cString ): sum of all pairs of neighbouring characters read
/// as 16-bit numbers, with the length in the highest byte.
fn check_sum(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let s = text(args, 0).unwrap_or_default();
    let mut sum = 0u32;
    for (i, &b) in s.iter().enumerate() {
        let next = s.get(i + 1).copied().unwrap_or(0);
        sum = sum.wrapping_add(u32::from(b) + u32::from(next) * 256);
    }
    let result = (sum & 0x00FF_FFFF) | ((s.len() as u32 & 0xFF) << 24);
    Ok(if result <= i32::MAX as u32 {
        int(i64::from(result))
    } else {
        double(ctx, f64::from(result))
    })
}

/// CharAdd(), CharSub(), CharAnd(), CharOr() and CharXor(): combines the
/// characters of two strings; the second one repeats.
fn combine(
    ctx: &mut Ctx<'_>,
    args: &[Value],
    name: &str,
    op: fn(u8, u8) -> u8,
) -> Result<Value, RtError> {
    let Some(s) = text(args, 0) else {
        return bad(ctx, args, name, args.len(), Value::Nil);
    };
    if s.is_empty() {
        return Ok(unless_ref(ctx, 0, empty(), Value::Nil));
    }
    let Some(second) = text(args, 1) else {
        let result = store(ctx, 0, Value::string(s), Value::Nil);
        return bad_value(ctx, args, name, args.len(), result);
    };
    let second = if second.is_empty() { &[0][..] } else { second };
    let out: Vec<u8> = s
        .iter()
        .zip(second.iter().cycle())
        .map(|(&a, &b)| op(a, b))
        .collect();
    Ok(store(ctx, 0, Value::string(out), Value::Nil))
}

/// CharAdd( [@]cString1, cString2 ).
fn char_add(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    combine(ctx, args, "CHARADD", u8::wrapping_add)
}

/// CharSub( [@]cString1, cString2 ).
fn char_sub(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    combine(ctx, args, "CHARSUB", u8::wrapping_sub)
}

/// CharAnd( [@]cString1, cString2 ).
fn char_and(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    combine(ctx, args, "CHARAND", |a, b| a & b)
}

/// CharOr( [@]cString1, cString2 ).
fn char_or(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    combine(ctx, args, "CHAROR", |a, b| a | b)
}

/// CharXor( [@]cString1, cString2 ).
fn char_xor(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    combine(ctx, args, "CHARXOR", |a, b| a ^ b)
}

/// CharNot() and the shifts: changes each character on its own.
fn shift(
    ctx: &mut Ctx<'_>,
    args: &[Value],
    name: &str,
    op: fn(u8, u32) -> u8,
) -> Result<Value, RtError> {
    let Some(s) = text(args, 0) else {
        return bad(ctx, args, name, args.len(), Value::Nil);
    };
    if s.is_empty() {
        return Ok(unless_ref(ctx, 0, empty(), Value::Nil));
    }
    // rHarbour rule: a negative number of bits shifts nothing.
    let bits = (long(args, 1) % 8).max(0) as u32;
    let out: Vec<u8> = s.iter().map(|&b| op(b, bits)).collect();
    Ok(store(ctx, 0, Value::string(out), Value::Nil))
}

/// CharNot( [@]cString ): inverts all bits.
fn char_not(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    shift(ctx, args, "CHARNOT", |b, _| !b)
}

/// CharSHL( [@]cString, nBits ).
fn char_shl(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    shift(ctx, args, "CHARSHL", |b, n| b << n)
}

/// CharSHR( [@]cString, nBits ).
fn char_shr(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    shift(ctx, args, "CHARSHR", |b, n| b >> n)
}

/// CharRLL( [@]cString, nBits ).
fn char_rll(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    shift(ctx, args, "CHARRLL", u8::rotate_left)
}

/// CharRLR( [@]cString, nBits ).
fn char_rlr(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    shift(ctx, args, "CHARRLR", u8::rotate_right)
}

fn every_second(ctx: &Ctx<'_>, args: &[Value], name: &str, first: usize) -> Result<Value, RtError> {
    let Some(s) = text(args, 0) else {
        return bad(ctx, args, name, 1, empty());
    };
    if s.is_empty() {
        return bad_value(ctx, args, name, 1, empty());
    }
    let out: Vec<u8> = s.iter().skip(first).step_by(2).copied().collect();
    Ok(Value::string(out))
}

/// CharEven( cString ): characters at even positions.
fn char_even(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    every_second(ctx, args, "CHAREVEN", 1)
}

/// CharOdd( cString ): characters at odd positions.
fn char_odd(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    every_second(ctx, args, "CHARODD", 0)
}

fn counts(args: &[Value]) -> [u32; 256] {
    let mut counts = [0; 256];
    for &b in text(args, 0).unwrap_or_default() {
        counts[usize::from(b)] += 1;
    }
    counts
}

/// CharList( cString ): the different characters in order of appearance.
fn char_list(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let mut out = Vec::new();
    for &b in text(args, 0).unwrap_or_default() {
        if !out.contains(&b) {
            out.push(b);
        }
    }
    Ok(Value::string(out))
}

/// CharSList( cString ): the different characters in order of code.
fn char_s_list(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let counts = counts(args);
    let out: Vec<u8> = (0..=255u8).filter(|&b| counts[usize::from(b)] > 0).collect();
    Ok(Value::string(out))
}

/// CharNoList( cString ): the characters that are not in the string.
fn char_no_list(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let counts = counts(args);
    let out: Vec<u8> = (0..=255u8).filter(|&b| counts[usize::from(b)] == 0).collect();
    Ok(Value::string(out))
}

/// CharHist( cString ): array of 256 counts of the characters.
fn char_hist(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let items = counts(args).iter().map(|&n| int(i64::from(n))).collect();
    Ok(ctx.heap.array(items))
}

/// Characters and string of CharOne() and WordOne().
fn one_args(args: &[Value]) -> Option<(Option<&[u8]>, &[u8])> {
    let first = text(args, 0)?;
    Some(match text(args, 1) {
        Some(s) => (Some(first), s),
        None => (None, first),
    })
}

/// CharOne( [cSet], cString ): successive equal characters only once; with
/// a set only the characters of the set.
fn char_one(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some((set, s)) = one_args(args) else {
        return bad(ctx, args, "CHARONE", 2, empty());
    };
    let mut out: Vec<u8> = Vec::with_capacity(s.len());
    for &b in s {
        if out.last() != Some(&b) || set.is_some_and(|set| !set.contains(&b)) {
            out.push(b);
        }
    }
    Ok(Value::string(out))
}

/// WordOne( cSet, cString ): CharOne() with pairs of characters. Like in
/// xHarbour, without a set the string stays as it is.
fn word_one(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some((set, s)) = one_args(args) else {
        return bad(ctx, args, "WORDONE", 2, empty());
    };
    let set = set.unwrap_or_default();
    if s.len() <= 3 || set.len() < 2 {
        return Ok(Value::string(s));
    }
    let mut out = s[..2].to_vec();
    let mut last = &s[..2];
    let mut pairs = s[2..].chunks_exact(2);
    for pair in &mut pairs {
        if pair != last || !set.chunks_exact(2).any(|p| p == pair) {
            last = pair;
            out.extend_from_slice(pair);
        }
    }
    out.extend_from_slice(pairs.remainder());
    Ok(Value::string(out))
}

/// `strncmp()`: the comparison ends at Chr(0).
fn strncmp(a: &[u8], b: &[u8]) -> Ordering {
    for (x, y) in a.iter().zip(b) {
        if x != y {
            return x.cmp(y);
        }
        if *x == 0 {
            break;
        }
    }
    Ordering::Equal
}

/// CharSort( [@]cString, [nElementLen], [nCompareLen], [nIgnore],
/// [nElementOffset], [nSortLen], [lDescending] ): sorts the elements of a
/// string.
fn char_sort(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(s) = text(args, 0) else {
        let value = unless_ref(ctx, 0, empty(), FALSE);
        return bad(ctx, args, "CHARSORT", 7, value);
    };
    let element = size(args, 1).unwrap_or(1);
    let compare = size(args, 2).unwrap_or(element);
    let ignore = size(args, 3).unwrap_or(0);
    let offset = size(args, 4).unwrap_or(0);
    let length = size(args, 5).unwrap_or(s.len().wrapping_sub(ignore));
    let descending = logical(args, 6) == Some(true);
    let fits = |a: usize, b: usize, limit: usize| a.checked_add(b).is_some_and(|n| n <= limit);
    if element == 0
        || compare > element
        || !fits(ignore, element, s.len())
        || !fits(offset, compare, element)
        || !fits(length, ignore, s.len())
    {
        let value = unless_ref(ctx, 0, empty(), FALSE);
        return bad_value(ctx, args, "CHARSORT", 7, value);
    }
    let end = ignore + length / element * element;
    let mut elements: Vec<&[u8]> = s[ignore..end].chunks_exact(element).collect();
    elements.sort_by(|a, b| {
        let order = strncmp(&a[offset..offset + compare], &b[offset..offset + compare]);
        if descending {
            order.reverse()
        } else {
            order
        }
    });
    let mut out = s[..ignore].to_vec();
    out.extend(elements.concat());
    out.extend_from_slice(&s[end..]);
    Ok(store(ctx, 0, Value::string(out), FALSE))
}

/// CharSwap( [@]cString ): exchanges the characters of each pair.
fn char_swap(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    swap(ctx, args, "CHARSWAP", 2)
}

/// WordSwap( [@]cString, [lCharSwap] ): exchanges the pairs in each four
/// characters, with .T. also the characters of the pairs.
fn word_swap(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    swap(ctx, args, "WORDSWAP", 4)
}

fn swap(ctx: &mut Ctx<'_>, args: &[Value], name: &str, step: usize) -> Result<Value, RtError> {
    let Some(s) = text(args, 0) else {
        let value = unless_ref(ctx, 0, empty(), FALSE);
        return bad(ctx, args, name, step / 2, value);
    };
    if s.is_empty() {
        return Ok(unless_ref(ctx, 0, empty(), Value::Nil));
    }
    let reverse = step == 2 || logical(args, 1) == Some(true);
    let mut out = s.to_vec();
    for group in out.chunks_exact_mut(step) {
        if reverse {
            group.reverse();
        } else {
            group.rotate_left(2);
        }
    }
    Ok(store(ctx, 0, Value::string(out), FALSE))
}

/// StrSwap( [@]cString1, [@]cString2 ): exchanges the beginnings of two
/// strings.
fn str_swap(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(a), Some(b)) = (text(args, 0), text(args, 1)) else {
        return bad(ctx, args, "STRSWAP", 2, empty());
    };
    if a.is_empty() || b.is_empty() {
        return bad(ctx, args, "STRSWAP", 2, empty());
    }
    let n = a.len().min(b.len());
    if by_ref(ctx, 0) {
        ctx.set_ref(0, Value::string([&b[..n], &a[n..]].concat()));
    }
    if by_ref(ctx, 1) {
        ctx.set_ref(1, Value::string([&a[..n], &b[n..]].concat()));
    }
    Ok(empty())
}

/// CharPack( cString, [nMethod] ): packs repeated characters, if that
/// makes the string shorter.
fn char_pack(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let s = text(args, 0).unwrap_or_default();
    if long(args, 1) == 0 {
        let mut out = vec![158, 158];
        let mut rest = s;
        while let Some(&c) = rest.first() {
            let count = rest.iter().take(255).take_while(|&&b| b == c).count();
            out.extend_from_slice(&[0, count as u8, c]);
            rest = &rest[count..];
        }
        if out.len() < s.len() {
            return Ok(Value::string(out));
        }
    }
    Ok(Value::string(s))
}

/// CharUnpack( cPacked, [nMethod] ): the string packed by CharPack().
fn char_unpack(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let s = text(args, 0).unwrap_or_default();
    let packed = match s {
        [158, 158, rest @ ..] if long(args, 1) == 0 => rest,
        _ => return Ok(Value::string(s)),
    };
    let mut out = Vec::new();
    for group in packed.chunks_exact(3) {
        if group[0] != 0 {
            return Ok(Value::string(s));
        }
        out.resize(out.len() + usize::from(group[1]), group[2]);
    }
    Ok(Value::string(out))
}

/// JustLeft( [@]cString, [cChar | nChar] ): moves leading characters to
/// the end.
fn just_left(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    justify(ctx, args, "JUSTLEFT", true)
}

/// JustRight( [@]cString, [cChar | nChar] ): moves trailing characters to
/// the beginning.
fn just_right(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    justify(ctx, args, "JUSTRIGHT", false)
}

fn justify(ctx: &mut Ctx<'_>, args: &[Value], name: &str, left: bool) -> Result<Value, RtError> {
    let Some(s) = text(args, 0) else {
        let value = unless_ref(ctx, 0, empty(), Value::Nil);
        return bad(ctx, args, name, args.len(), value);
    };
    if s.is_empty() {
        return Ok(unless_ref(ctx, 0, empty(), Value::Nil));
    }
    let c = char_of(args, 1).unwrap_or(b' ');
    let mut out = s.to_vec();
    if left {
        let n = s.iter().take_while(|&&b| b == c).count();
        out.rotate_left(n);
    } else {
        let n = s.iter().rev().take_while(|&&b| b == c).count();
        out.rotate_right(n);
    }
    Ok(store(ctx, 0, Value::string(out), Value::Nil))
}

/// PadLeft( cString, nLength, [cChar | nChar] ): fills or cuts the string
/// on the left.
fn pad_left(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    pad(ctx, args, "PADLEFT", true)
}

/// PadRight( cString, nLength, [cChar | nChar] ).
fn pad_right(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    pad(ctx, args, "PADRIGHT", false)
}

fn pad(ctx: &Ctx<'_>, args: &[Value], name: &str, left: bool) -> Result<Value, RtError> {
    let (Some(s), Some(_)) = (text(args, 0), num(args, 1)) else {
        return bad(ctx, args, name, 3, empty());
    };
    let length = long(args, 1);
    if length <= 0 {
        return bad_value(ctx, args, name, 3, empty());
    }
    let length = length as usize;
    let c = char_of(args, 2).unwrap_or(b' ');
    let mut out = s.to_vec();
    if !left {
        out.resize(length, c);
    } else if length > s.len() {
        out.splice(..0, std::iter::repeat(c).take(length - s.len()));
    } else {
        out.drain(..s.len() - length);
    }
    Ok(Value::string(out))
}

/// Whether a character is between two others; a range whose end is below
/// its start goes over the end of the character set.
fn in_range(c: u8, from: u8, to: u8) -> bool {
    if to < from {
        c >= from || c <= to
    } else {
        (from..=to).contains(&c)
    }
}

/// RangeRem( cFrom | nFrom, cTo | nTo, cString ): removes a range of
/// characters.
fn range_rem(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(from), Some(to), Some(s)) = (char_of(args, 0), char_of(args, 1), text(args, 2)) else {
        let value = Value::string(text(args, 2).unwrap_or_default());
        return bad(ctx, args, "RANGEREM", 3, value);
    };
    let out: Vec<u8> = s.iter().copied().filter(|&b| !in_range(b, from, to)).collect();
    Ok(Value::string(out))
}

/// RangeRepl( cFrom | nFrom, cTo | nTo, [@]cString, cChar | nChar ):
/// replaces a range of characters.
fn range_repl(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(from), Some(to), Some(s), Some(c)) =
        (char_of(args, 0), char_of(args, 1), text(args, 2), char_of(args, 3))
    else {
        let value = Value::string(text(args, 2).unwrap_or_default());
        let value = unless_ref(ctx, 2, value, Value::Nil);
        return bad(ctx, args, "RANGEREPL", 4, value);
    };
    let out: Vec<u8> = s
        .iter()
        .map(|&b| if in_range(b, from, to) { c } else { b })
        .collect();
    Ok(store(ctx, 2, Value::string(out), Value::Nil))
}

/// Numbers of the characters `c` at the start and at the end, 0 for the
/// sides that are not wanted.
fn edges(s: &[u8], c: u8, left: bool, right: bool) -> (usize, usize) {
    let start = if left { s.iter().take_while(|&&b| b == c).count() } else { 0 };
    let end = if right { s[start..].iter().rev().take_while(|&&b| b == c).count() } else { 0 };
    (start, end)
}

fn remove(ctx: &Ctx<'_>, args: &[Value], name: &str, left: bool, right: bool) -> Result<Value, RtError> {
    let Some(s) = text(args, 0) else {
        return bad(ctx, args, name, 2, empty());
    };
    let (start, end) = edges(s, char_of(args, 1).unwrap_or(b' '), left, right);
    Ok(Value::string(&s[start..s.len() - end]))
}

/// RemAll( cString, [cChar | nChar] ): removes characters on both sides.
fn rem_all(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    remove(ctx, args, "REMALL", true, true)
}

/// RemLeft( cString, [cChar | nChar] ).
fn rem_left(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    remove(ctx, args, "REMLEFT", true, false)
}

/// RemRight( cString, [cChar | nChar] ).
fn rem_right(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    remove(ctx, args, "REMRIGHT", false, true)
}

fn replace(
    ctx: &mut Ctx<'_>,
    args: &[Value],
    name: &str,
    left: bool,
    right: bool,
) -> Result<Value, RtError> {
    let (Some(s), Some(new)) = (text(args, 0), char_of(args, 1)) else {
        let value = unless_ref(ctx, 0, empty(), Value::Nil);
        return bad(ctx, args, name, 3, value);
    };
    if s.is_empty() {
        return Ok(unless_ref(ctx, 0, empty(), Value::Nil));
    }
    let (start, end) = edges(s, char_of(args, 2).unwrap_or(b' '), left, right);
    let mut out = s.to_vec();
    out[..start].fill(new);
    out[s.len() - end..].fill(new);
    Ok(store(ctx, 0, Value::string(out), Value::Nil))
}

/// ReplAll( [@]cString, cNew | nNew, [cChar | nChar] ): replaces leading
/// and trailing characters.
fn repl_all(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    replace(ctx, args, "REPLALL", true, true)
}

/// ReplLeft( [@]cString, cNew | nNew, [cChar | nChar] ).
fn repl_left(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    replace(ctx, args, "REPLLEFT", true, false)
}

/// ReplRight( [@]cString, cNew | nNew, [cChar | nChar] ).
fn repl_right(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    replace(ctx, args, "REPLRIGHT", false, true)
}

/// Common arguments of TabExpand() and TabPack().
struct Tabs<'a> {
    width: usize,
    fill: u8,
    eol: &'a [u8],
    tab: u8,
    /// Chr(141), the soft end of line, is an ordinary character.
    soft_ignored: bool,
}

impl<'a> Tabs<'a> {
    fn new(args: &'a [Value]) -> Self {
        Self {
            width: match long(args, 1) {
                n if n > 0 => n as usize,
                _ => 8,
            },
            fill: char_of(args, 2).unwrap_or(b' '),
            eol: match text(args, 3) {
                Some(s) if !s.is_empty() => s,
                _ => crate::EOL.as_bytes(),
            },
            tab: char_of(args, 4).unwrap_or(b'\t'),
            soft_ignored: logical(args, 5) == Some(true),
        }
    }
}

/// TabExpand( cString, [nWidth], [cFill | nFill], [cEOL], [cTab | nTab],
/// [lIgnore141] ): replaces tabs with spaces.
fn tab_expand(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(s) = text(args, 0) else {
        return bad(ctx, args, "TABEXPAND", 6, empty());
    };
    let tabs = Tabs::new(args);
    let mut out = Vec::with_capacity(s.len());
    let mut column = 0;
    let mut i = 0;
    while let Some(&c) = s.get(i) {
        i += 1;
        if c == tabs.tab {
            let n = tabs.width - column % tabs.width;
            out.resize(out.len() + n, tabs.fill);
            column += n;
        } else if c == 141 {
            out.push(c);
            column = if tabs.soft_ignored { column + 1 } else { 0 };
        } else if s[i - 1..].starts_with(tabs.eol) {
            out.extend_from_slice(tabs.eol);
            i += tabs.eol.len() - 1;
            column = 0;
        } else {
            out.push(c);
            column += 1;
        }
    }
    Ok(Value::string(out))
}

/// TabPack( cString, [nWidth], [cFill | nFill], [cEOL], [cTab | nTab],
/// [lIgnore141] ): replaces spaces with tabs. The rules of xHarbour are
/// kept: after a character that is not a space the column returns to the
/// start of the tab one column earlier.
fn tab_pack(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(s) = text(args, 0) else {
        return bad(ctx, args, "TABPACK", 6, empty());
    };
    let tabs = Tabs::new(args);
    let last = tabs.width - 1;
    let mut out = Vec::with_capacity(s.len());
    // Column inside the tab and spaces that are not written yet.
    let mut column = 0;
    let mut spaces = 0;
    let mut i = 0;
    let flush = |out: &mut Vec<u8>, spaces: &mut usize| {
        out.resize(out.len() + *spaces, tabs.fill);
        *spaces = 0;
    };
    while let Some(&c) = s.get(i) {
        i += 1;
        if c == tabs.fill {
            if column == last {
                out.push(tabs.tab);
                spaces = 0;
                column = 0;
            } else {
                spaces += 1;
                column += 1;
            }
        } else if c == tabs.tab {
            out.push(c);
            spaces = 0;
            column = 0;
        } else if c == 141 && !tabs.soft_ignored {
            flush(&mut out, &mut spaces);
            out.push(c);
            column = 0;
        } else if s[i - 1..].starts_with(tabs.eol) {
            flush(&mut out, &mut spaces);
            out.extend_from_slice(tabs.eol);
            i += tabs.eol.len() - 1;
            column = 0;
        } else if c == tabs.eol[0] {
            // Like in xHarbour, waiting spaces stay waiting.
            out.push(c);
            column = 0;
        } else {
            for _ in 0..spaces {
                column += 1;
                if column == last {
                    column = 0;
                }
            }
            flush(&mut out, &mut spaces);
            out.push(c);
            column += 1;
            if column == last {
                column = 0;
            }
        }
    }
    flush(&mut out, &mut spaces);
    Ok(Value::string(out))
}

/// WordRepl( cSearch, [@]cString, cReplace, [lMode] ): CharRepl() with
/// pairs of characters. Without `lMode` only pairs at odd positions are
/// replaced.
fn word_repl(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (search, repl) = (
        text(args, 0).unwrap_or_default(),
        text(args, 2).unwrap_or_default(),
    );
    let s = match text(args, 1) {
        Some(s) if search.len() >= 2 && repl.len() >= 2 => s,
        other => {
            let value = Value::string(other.unwrap_or_default());
            let value = unless_ref(ctx, 1, value, FALSE);
            return bad(ctx, args, "WORDREPL", 4, value);
        }
    };
    let anywhere = logical(args, 3) == Some(true);
    let step = if ctx.settings.ct.at_mupa { 1 } else { 2 };
    let mut out = s.to_vec();
    for (i, word) in search.chunks_exact(2).enumerate() {
        // rHarbour rule: the last pair of a shorter replacement repeats
        // (xHarbour reads behind it).
        let new = &repl[i.min(repl.len() / 2 - 1) * 2..][..2];
        let mut from = 0;
        while let Some(p) = search_exact(&s[from..], word) {
            let at = from + p;
            if anywhere {
                out[at..at + 2].copy_from_slice(new);
                from = at + step;
            } else if at % 2 == 0 {
                out[at..at + 2].copy_from_slice(new);
                from = at + 2;
            } else {
                from = at + 1;
            }
        }
    }
    Ok(store(ctx, 1, Value::string(out), FALSE))
}

/// WordToChar( cSearch, cString, cReplace ): replaces pairs of characters
/// with single ones. With `CSetAtMuPa( .T. )` a replaced character can
/// make a new pair.
fn word_to_char(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (search, repl) = (
        text(args, 0).unwrap_or_default(),
        text(args, 2).unwrap_or_default(),
    );
    let s = match text(args, 1) {
        Some(s) if s.len() >= 2 && search.len() >= 2 && !repl.is_empty() => s,
        other => {
            let value = Value::string(other.unwrap_or_default());
            return bad(ctx, args, "WORDTOCHAR", 3, value);
        }
    };
    let again = ctx.settings.ct.at_mupa;
    let mut out = vec![s[0]];
    let mut blocked = false;
    for &c in &s[1..] {
        let last = out.len() - 1;
        let found = if blocked {
            None
        } else {
            search_exact(search, &[out[last], c]).filter(|p| p % 2 == 0)
        };
        if let Some(p) = found {
            out[last] = repl[(p / 2).min(repl.len() - 1)];
            blocked = !again;
        } else {
            out.push(c);
            blocked = false;
        }
    }
    Ok(Value::string(out))
}

/// Expand( cString, [nCount | cChar], [cChar | nChar] ): characters (one
/// by default, spaces) between the characters of a string (`spread.prg`).
fn expand(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(s) = text(args, 0) else {
        return Ok(empty());
    };
    let (count, fill) = match text(args, 1) {
        Some(c) => (1, c.first().copied()),
        None => {
            let count = num(args, 1).map_or(1, |_| long(args, 1).max(0) as usize);
            (count, Some(char_of(args, 2).unwrap_or(b' ')))
        }
    };
    let mut out = Vec::new();
    for (i, &b) in s.iter().enumerate() {
        if i > 0 {
            if let Some(fill) = fill {
                out.resize(out.len() + count, fill);
            }
        }
        out.push(b);
    }
    Ok(Value::string(out))
}

/// CharSpread( cString, nLength, [cChar | nChar] ): spreads the words of a
/// string to a length by adding characters between them; the last gap
/// takes the rest (`spread.prg`).
fn char_spread(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(s), Some(_)) = (text(args, 0), num(args, 1)) else {
        return Ok(args.first().cloned().unwrap_or(Value::Nil));
    };
    // rHarbour rule: a space by default, as in CT (xHarbour fails).
    let c = char_of(args, 2).unwrap_or(b' ');
    let length = long(args, 1).max(0) as usize;
    let starts: Vec<usize> = (0..s.len())
        .filter(|&i| s[i] != c && (i == 0 || s[i - 1] == c))
        .collect();
    if length <= s.len() || starts.len() < 2 {
        return Ok(Value::string(s));
    }
    let mut rest = length - s.len();
    let gap = rest / (starts.len() - 1);
    let mut out = s[..starts[1]].to_vec();
    for (i, &start) in starts.iter().enumerate().skip(1) {
        let last = i == starts.len() - 1;
        let end = if last { s.len() } else { starts[i + 1] };
        out.resize(out.len() + if last { rest } else { gap }, c);
        out.extend_from_slice(&s[start..end]);
        rest -= if last { rest } else { gap };
    }
    Ok(Value::string(out))
}
