//! CT functions that search in strings and compare them (`source/ct/` of
//! xHarbour: `atadjust.c`, `atnum.c`, `maxline.c`, `numat.c`, `numline.c`,
//! `pos1.c`, `pos2.c`, `posdiff.c`, `relation.c`, `strdiff.c`,
//! `like.prg`, `misc2.c`).

use super::strings::{search_backward, search_exact, search_forward};
use super::{bad, bad_value, char_of, int, logical, long, no_result, num, size, store, text};
use crate::error::RtError;
use crate::value::Value;
use crate::{Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("AFTERATNUM", after_at_num),
    ("ATADJUST", at_adjust),
    ("ATNUM", at_num),
    ("BEFORATNUM", befor_at_num),
    ("CHARRELA", char_rela),
    ("CHARRELREP", char_rel_rep),
    ("LIKE", like),
    ("MAXLINE", max_line),
    ("NUMAT", num_at),
    ("NUMLINE", num_line),
    ("POSALPHA", pos_alpha),
    ("POSCHAR", pos_char),
    ("POSDIFF", pos_diff),
    ("POSEQUAL", pos_equal),
    ("POSLOWER", pos_lower),
    ("POSRANGE", pos_range),
    ("POSUPPER", pos_upper),
    ("STRDIFF", str_diff),
];

fn empty() -> Value {
    Value::string("")
}

/// Position of the match number `counter` (0 for the last one). The next
/// search starts behind a match, or one character behind its start after
/// `CSetAtMuPa( .T. )`.
fn nth(ctx: &Ctx<'_>, s: &[u8], sub: &[u8], counter: u32) -> Option<usize> {
    if counter == 0 {
        return search_backward(ctx, s, sub);
    }
    let step = if ctx.settings.ct.at_mupa { 1 } else { sub.len() };
    let mut at = search_forward(ctx, s, sub)?;
    for _ in 1..counter {
        let from = at + step;
        at = from + search_forward(ctx, &s[from..], sub)?;
    }
    Some(at)
}

/// The counter argument; 0 or none means the last match.
fn counter(args: &[Value], index: usize) -> u32 {
    long(args, index) as u32
}

/// AtNum(), AfterAtNum() and BeforAtNum(): the string, the position of the
/// match and its length.
enum Match<'a> {
    Found(&'a [u8], usize, usize),
    None,
    /// The error goes to `CSetArgErr()`; `true` for wrong types.
    Bad(bool),
}

fn at<'a>(ctx: &Ctx<'_>, args: &'a [Value]) -> Match<'a> {
    let (Some(sub), Some(s)) = (text(args, 0), text(args, 1)) else {
        return Match::Bad(true);
    };
    let ignore = size(args, 3).unwrap_or(0);
    if ignore >= s.len() {
        return Match::Bad(false);
    }
    match nth(ctx, &s[ignore..], sub, counter(args, 2)) {
        Some(p) => Match::Found(s, ignore + p, sub.len()),
        None => Match::None,
    }
}

fn at_result(
    ctx: &Ctx<'_>,
    args: &[Value],
    name: &str,
    none: Value,
    result: fn(&[u8], usize, usize) -> Value,
) -> Result<Value, RtError> {
    match at(ctx, args) {
        Match::Found(s, p, len) => Ok(result(s, p, len)),
        Match::None => Ok(none),
        Match::Bad(true) => bad(ctx, args, name, 4, none),
        Match::Bad(false) => bad_value(ctx, args, name, 4, none),
    }
}

/// AtNum( cSearch, cString, [nCounter], [nIgnore] ): position of a match,
/// the last one by default.
fn at_num(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    at_result(ctx, args, "ATNUM", int(0), |_, p, _| int(p as i64 + 1))
}

/// AfterAtNum( cSearch, cString, [nCounter], [nIgnore] ): the rest of the
/// string behind a match.
fn after_at_num(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    at_result(ctx, args, "AFTERATNUM", empty(), |s, p, len| Value::string(&s[p + len..]))
}

/// BeforAtNum( cSearch, cString, [nCounter], [nIgnore] ): the string
/// before a match.
fn befor_at_num(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    at_result(ctx, args, "BEFORATNUM", empty(), |s, p, _| Value::string(&s[..p]))
}

/// NumAt( cSearch, cString, [nIgnore] ): number of matches.
fn num_at(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(sub), Some(s)) = (text(args, 0), text(args, 1)) else {
        return bad(ctx, args, "NUMAT", 3, int(0));
    };
    let ignore = size(args, 2).unwrap_or(0);
    if ignore >= s.len() {
        return bad_value(ctx, args, "NUMAT", 3, int(0));
    }
    let step = if ctx.settings.ct.at_mupa { 1 } else { sub.len() };
    let mut rest = &s[ignore..];
    let mut count = 0;
    while let Some(p) = search_forward(ctx, rest, sub) {
        count += 1;
        rest = &rest[p + step..];
    }
    Ok(int(count))
}

/// AtAdjust( cSearch, cString, nColumn, [nCounter], [nIgnore],
/// [cFill | nFill] ): moves the rest of the string from a match to a
/// column by adding or removing fill characters. Like in xHarbour and
/// Harbour, the ignored beginning is not part of the result.
fn at_adjust(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(sub), Some(s), Some(column)) = (text(args, 0), text(args, 1), size(args, 2)) else {
        let value = Value::string(text(args, 1).unwrap_or_default());
        return bad(ctx, args, "ATADJUST", 6, value);
    };
    let ignore = size(args, 4).unwrap_or(0);
    if ignore >= s.len() {
        return bad_value(ctx, args, "ATADJUST", 6, Value::string(s));
    }
    let s = &s[ignore..];
    if column == 0 {
        return bad_value(ctx, args, "ATADJUST", 6, Value::string(s));
    }
    let column = column - 1;
    let Some(p) = nth(ctx, s, sub, counter(args, 3)) else {
        return Ok(Value::string(s));
    };
    let fill = char_of(args, 5).unwrap_or(b' ');
    let mut out = s.to_vec();
    if p > column {
        // Only fill characters can be removed.
        if s[column..p].iter().all(|&b| b == fill) {
            out.drain(column..p);
        }
    } else if column <= i32::MAX as usize {
        out.splice(p..p, std::iter::repeat(fill).take(column - p));
    }
    Ok(Value::string(out))
}

/// First position from which both `a` in `s` and `b` in `t` start.
fn common(a: &[u8], s: &[u8], b: &[u8], t: &[u8], mut from: usize) -> Option<usize> {
    loop {
        let p = from + search_exact(s.get(from..)?, a)?;
        let q = from + search_exact(t.get(from..)?, b)?;
        if p == q {
            return Some(p);
        }
        from = p.max(q);
    }
}

/// CharRela( cSearch1, cString1, cSearch2, cString2 ): the first position
/// where both strings have their match. rHarbour rule: works as CT
/// documents it (xHarbour and Harbour swap the arguments of the search and
/// return nonsense).
fn char_rela(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(a), Some(s), Some(b), Some(t)) =
        (text(args, 0), text(args, 1), text(args, 2), text(args, 3))
    else {
        return bad(ctx, args, "CHARRELA", 4, int(0));
    };
    Ok(int(common(a, s, b, t, 0).map_or(0, |p| p as i64 + 1)))
}

/// CharRelRep( cSearch1, cString1, cSearch2, [@]cString2, cReplace ):
/// replaces in the second string at the positions of CharRela(). A
/// shorter `cSearch2` or `cReplace` repeats its last character.
fn char_rel_rep(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(a), Some(s), Some(b), Some(t), Some(repl)) =
        (text(args, 0), text(args, 1), text(args, 2), text(args, 3), text(args, 4))
    else {
        let value = if no_result(ctx, 3) { Value::Nil } else { empty() };
        return bad(ctx, args, "CHARRELREP", 5, value);
    };
    let mut out = t.to_vec();
    if let (Some(&b_last), Some(&r_last)) = (b.last(), repl.last()) {
        let mut from = 0;
        while let Some(p) = common(a, s, b, t, from) {
            for i in 0..a.len().min(t.len() - p) {
                if t[p + i] == b.get(i).copied().unwrap_or(b_last) {
                    out[p + i] = repl.get(i).copied().unwrap_or(r_last);
                }
            }
            from = p + 1;
        }
    }
    Ok(store(ctx, 3, Value::string(out), Value::Nil))
}

/// Like( cPattern, cString ): whether the whole string matches a pattern
/// with `*` and `?`.
fn like(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let args = [
        args.first().cloned().unwrap_or(Value::Nil),
        args.get(1).cloned().unwrap_or(Value::Nil),
        Value::Logical(true),
    ];
    crate::rtl::regex::wild_match(ctx, &args)
}

/// Lines ending with CR or CR LF, as MaxLine() and NumLine() split them:
/// the length of the first one and the length with its end.
fn line(s: &[u8]) -> (usize, usize) {
    match s.iter().position(|&b| b == 13) {
        Some(p) if s.get(p + 1) == Some(&10) => (p, p + 2),
        Some(p) => (p, p + 1),
        None => (s.len(), s.len()),
    }
}

/// MaxLine( cText ): length of the longest line.
fn max_line(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let mut rest = text(args, 0).unwrap_or_default();
    let mut longest = 0;
    while !rest.is_empty() {
        let (len, next) = line(rest);
        longest = longest.max(len);
        rest = &rest[next..];
    }
    Ok(int(longest as i64))
}

/// NumLine( cText, [nWidth] ): number of lines when longer ones are cut
/// at a width (80 by default).
fn num_line(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    // rHarbour rule: at least one character on a line (xHarbour never
    // ends with a width of 0).
    let width = num(args, 1).map_or(80, |_| long(args, 1).max(1) as usize);
    let mut rest = text(args, 0).unwrap_or_default();
    let mut lines = 0;
    while !rest.is_empty() {
        let (len, next) = line(rest);
        rest = &rest[if len > width { width } else { next }..];
        lines += 1;
    }
    Ok(int(lines))
}

/// The search of PosAlpha(), PosLower(), PosUpper() and PosRange(): the
/// first character that is (or with `lMode` is not) of a kind. `first` is
/// the index of the string argument.
fn position(args: &[Value], first: usize, kind: impl Fn(u8) -> bool) -> Value {
    let s = text(args, first).unwrap_or_default();
    let inverse = logical(args, first + 1) == Some(true);
    let ignore = size(args, first + 2).unwrap_or(0).min(s.len());
    let found = s[ignore..].iter().position(|&b| kind(b) != inverse);
    int(found.map_or(0, |p| (ignore + p) as i64 + 1))
}

/// PosAlpha( cString, [lMode], [nIgnore] ): first letter.
fn pos_alpha(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if text(args, 0).is_none() {
        return bad(ctx, args, "POSALPHA", 3, int(0));
    }
    Ok(position(args, 0, |b| ctx.settings.codepage.is_alpha(b)))
}

/// PosLower( cString, [lMode], [nIgnore] ): first lower-case letter.
fn pos_lower(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if text(args, 0).is_none() {
        return bad(ctx, args, "POSLOWER", 3, int(0));
    }
    Ok(position(args, 0, |b| ctx.settings.codepage.is_lower(b)))
}

/// PosUpper( cString, [lMode], [nIgnore] ): first upper-case letter.
fn pos_upper(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if text(args, 0).is_none() {
        return bad(ctx, args, "POSUPPER", 3, int(0));
    }
    Ok(position(args, 0, |b| ctx.settings.codepage.is_upper(b)))
}

/// PosRange( cFrom, cTo, cString, [lMode], [nIgnore] ): first character
/// of a range.
fn pos_range(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(from), Some(to), Some(_)) = (text(args, 0), text(args, 1), text(args, 2)) else {
        return bad(ctx, args, "POSRANGE", 5, int(0));
    };
    match (from.first(), to.first()) {
        (Some(from), Some(to)) => Ok(position(args, 2, |b| (from..=to).contains(&&b))),
        _ => Ok(int(0)),
    }
}

/// PosChar( [@]cString, cChar | nChar, [nPosition] ): replaces the
/// character at a position, the last by default.
fn pos_char(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let s = text(args, 0).unwrap_or_default();
    let (Some(c), false) = (char_of(args, 1), s.is_empty()) else {
        let value = if no_result(ctx, 0) { Value::Nil } else { Value::string(s) };
        return bad(ctx, args, "POSCHAR", 3, value);
    };
    let pos = size(args, 2).filter(|&p| p != 0).unwrap_or(s.len());
    let mut out = s.to_vec();
    // rHarbour rule: a position outside the string changes nothing
    // (xHarbour writes there).
    if let Some(b) = out.get_mut(pos - 1) {
        *b = c;
    }
    Ok(store(ctx, 0, Value::string(out), Value::Nil))
}

/// PosDiff( cString1, cString2, [nIgnore] ): first position where the
/// strings differ.
fn pos_diff(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (a, b) = match (text(args, 0), text(args, 1)) {
        (Some(a), Some(b)) => (a, b),
        (None, None) => return bad(ctx, args, "POSDIFF", 3, int(0)),
        _ => return bad(ctx, args, "POSDIFF", 3, int(1)),
    };
    let ignore = size(args, 2).unwrap_or(0);
    let length = a.len().min(b.len());
    if ignore > length {
        return bad_value(ctx, args, "POSDIFF", 3, int(0));
    }
    let found = (ignore..length).find(|&i| a[i] != b[i]);
    Ok(int(match found {
        Some(p) => p as i64 + 1,
        None if a.len() != b.len() => length as i64 + 1,
        None => 0,
    }))
}

/// PosEqual( cString1, cString2, [nCompare], [nIgnore] ): first position
/// from which `nCompare` characters are equal, by default all of them.
fn pos_equal(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(a), Some(b)) = (text(args, 0), text(args, 1)) else {
        return bad(ctx, args, "POSEQUAL", 4, int(0));
    };
    let length = a.len().min(b.len());
    let ignore = size(args, 3).unwrap_or(0);
    let compare = size(args, 2).unwrap_or(length.wrapping_sub(ignore));
    let fits = compare.checked_add(ignore).is_some_and(|n| n <= length);
    if compare == 0 || ignore > length || !fits {
        return bad_value(ctx, args, "POSEQUAL", 4, int(0));
    }
    let found = (ignore..=length - compare).find(|&i| a[i..i + compare] == b[i..i + compare]);
    Ok(int(found.map_or(0, |p| p as i64 + 1)))
}

/// StrDiff( cString1, cString2, [nReplace], [nDelete], [nInsert] ): the
/// lowest price of changing the first string to the second one
/// (Levenshtein distance; prices 3, 6 and 1 by default). `SetAtLike( 1 )`
/// makes the wildcard character equal to any other.
fn str_diff(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (a, b) = match (text(args, 0), text(args, 1)) {
        (None, None) => return bad(ctx, args, "STRDIFF", 5, int(0)),
        (a, b) => (a.unwrap_or_default(), b.unwrap_or_default()),
    };
    if (a.len() as f64 + 1.0) * (b.len() as f64 + 1.0) * 4.0 >= f64::from(u32::MAX) {
        return bad_value(ctx, args, "STRDIFF", 5, int(-1));
    }
    let price = |index: usize, default: i64| num(args, index).map_or(default, |_| long(args, index));
    let (replace, delete, insert) = (price(2, 3), price(3, 6), price(4, 1));
    let state = &ctx.settings.ct;
    let wild = state.at_like.then(|| state.at_like_char.unwrap_or(b'?'));
    let mut row: Vec<i64> = (0..=b.len() as i64).map(|i| i * insert).collect();
    for &x in a {
        let mut diagonal = row[0];
        row[0] += delete;
        for (j, &y) in b.iter().enumerate() {
            let same = x == y || Some(x) == wild || Some(y) == wild;
            let replaced = diagonal + if same { 0 } else { replace };
            diagonal = row[j + 1];
            row[j + 1] = replaced.min(diagonal + delete).min(row[j] + insert);
        }
    }
    Ok(int(i64::from(row[b.len()] as i32)))
}
