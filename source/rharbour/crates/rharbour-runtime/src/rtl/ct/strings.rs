//! CT string functions (`source/ct/` of xHarbour: `charonly.c`,
//! `charmirr.c`, `charmix.c`, `charrepl.c`, `atrepl.c`, `count.c`,
//! `pos2.c`, `ascpos.c`, `ctstr.c`, `ctmisc.prg`).

use super::{bad, bad_value, by_ref, find, int, logical, long, num, store, text};
use crate::error::RtError;
use crate::rtl::string::{alltrim, padc};
use crate::value::Value;
use crate::{Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("CENTER", center),
    ("CHARONLY", char_only),
    ("WORDONLY", word_only),
    ("CHARREM", char_rem),
    ("WORDREM", word_rem),
    ("CHARMIRR", char_mirr),
    ("CHARMIX", char_mix),
    ("CHARREPL", char_repl),
    ("ATREPL", at_repl),
    ("COUNTLEFT", count_left),
    ("COUNTRIGHT", count_right),
    ("POSDEL", pos_del),
    ("POSINS", pos_ins),
    ("POSREPL", pos_repl),
    ("ASCPOS", asc_pos),
    ("VALPOS", val_pos),
    ("SETATLIKE", set_at_like),
    ("CSETATMUPA", cset_at_mupa),
];

/// Center( [cText], [nWidth], [cFill], [lMode] ): the trimmed text centred
/// (`ctmisc.prg`). The width defaults to the screen line around the
/// cursor; without `lMode` trailing spaces are cut.
fn center(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let value = match args.first() {
        None | Some(Value::Nil) => Value::string(""),
        Some(v) => v.clone(),
    };
    let width = match args.get(1) {
        None | Some(Value::Nil) => {
            let max = i64::from(ctx.gt.max_col());
            let col = i64::from(ctx.gt.pos().1 as i16);
            Value::int_put(max + 1 - col * 2)
        }
        Some(v) => v.clone(),
    };
    let trimmed = alltrim(ctx, &[value])?;
    let fill = args.get(2).cloned().unwrap_or(Value::Nil);
    let padded = padc(ctx, &[trimmed, width, fill])?;
    if logical(args, 3) == Some(true) {
        return Ok(padded);
    }
    let Value::String(s, _) = &padded else {
        return Ok(padded);
    };
    let end = s.iter().rposition(|&b| b != b' ').map_or(0, |p| p + 1);
    Ok(Value::string(&s[..end]))
}

#[derive(Clone, Copy, PartialEq)]
enum Only {
    Keep,
    Remove,
}

/// CharOnly(), WordOnly(), CharRem(), WordRem() (`do_charonly`): keeps or
/// removes the characters (pairs of characters for words) of the set.
fn only(ctx: &Ctx<'_>, args: &[Value], name: &str, mode: Only, step: usize) -> Result<Value, RtError> {
    let (Some(set), Some(s)) = (text(args, 0), text(args, 1)) else {
        return bad(ctx, args, name, 2, Value::string(""));
    };
    Ok(only_set(set, s, mode, step))
}

fn only_set(set: &[u8], s: &[u8], mode: Only, step: usize) -> Value {
    if s.is_empty() {
        return Value::string("");
    }
    if set.is_empty() {
        return Value::string(if mode == Only::Keep { &[][..] } else { s });
    }
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i + step <= s.len() {
        let unit = &s[i..i + step];
        // Only the first occurrence in the set counts, and for words it
        // must start on a pair.
        let in_set = find(set, unit).is_some_and(|p| p % step == 0);
        if in_set == (mode == Only::Keep) {
            out.extend_from_slice(unit);
        }
        i += step;
    }
    if step == 2 && s.len() % 2 == 1 {
        out.push(s[s.len() - 1]);
    }
    Value::string(out)
}

/// CharOnly( cSet, cString ).
fn char_only(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    only(ctx, args, "CHARONLY", Only::Keep, 1)
}

/// WordOnly( cSet, cString ).
fn word_only(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    only(ctx, args, "WORDONLY", Only::Keep, 2)
}

/// CharRem( cSet, cString ).
fn char_rem(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    only(ctx, args, "CHARREM", Only::Remove, 1)
}

/// WordRem( cSet, cString ).
fn word_rem(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    only(ctx, args, "WORDREM", Only::Remove, 2)
}

/// CharMirr( cString, [lDontMirrorSpaces] ): the string reversed; with
/// `lDontMirrorSpaces` trailing spaces stay at the end. A string passed by
/// reference gets the result too.
fn char_mirr(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let nothing = silent(ctx, 0).unwrap_or_else(|| Value::string(""));
    let Some(s) = text(args, 0) else {
        return bad(ctx, args, "CHARMIRR", 2, nothing);
    };
    if s.is_empty() {
        return bad_value(ctx, args, "CHARMIRR", 2, nothing);
    }
    let keep = if logical(args, 1) == Some(true) {
        s.iter().rev().take_while(|&&b| b == b' ').count()
    } else {
        0
    };
    let body = &s[..s.len() - keep];
    let mut out: Vec<u8> = body.iter().rev().copied().collect();
    out.resize(s.len(), b' ');
    Ok(store(ctx, 0, Value::string(out), Value::Logical(false)))
}

/// The result of a function that `CSetRef( .T. )` makes silent, because
/// argument `index` gets it by reference.
fn silent(ctx: &Ctx<'_>, index: usize) -> Option<Value> {
    super::no_result(ctx, index).then_some(Value::Logical(false))
}

/// CharMix( cString1, [cString2] ): characters of both strings in turn;
/// the second repeats, a space when it is not a string.
fn char_mix(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(first) = text(args, 0) else {
        return bad(ctx, args, "CHARMIX", 2, Value::string(""));
    };
    if first.is_empty() {
        return bad_value(ctx, args, "CHARMIX", 2, Value::string(""));
    }
    let second: &[u8] = match text(args, 1) {
        Some([]) => return bad_value(ctx, args, "CHARMIX", 2, Value::string(first)),
        Some(s) => s,
        None => b" ",
    };
    let mut out = Vec::with_capacity(first.len() * 2);
    for (i, &b) in first.iter().enumerate() {
        out.push(b);
        out.push(second[i % second.len()]);
    }
    Ok(Value::string(out))
}

/// CharRepl( cSearch, cString, cReplace, [lMode] ): replaces each
/// character of `cSearch` with the character at the same place in
/// `cReplace` (its last character when shorter). Without `lMode` the
/// replacements are done one after another, so a replaced character can
/// be replaced again.
fn char_repl(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(search), Some(s), Some(repl)) = (text(args, 0), text(args, 1), text(args, 2))
    else {
        return char_repl_error(ctx, args);
    };
    if search.is_empty() || repl.is_empty() {
        return char_repl_error(ctx, args);
    }
    if s.is_empty() {
        return Ok(silent(ctx, 1).unwrap_or_else(|| Value::string("")));
    }
    let once = logical(args, 3) == Some(true);
    let mut out = s.to_vec();
    for (i, &c) in search.iter().enumerate() {
        let r = repl[i.min(repl.len() - 1)];
        let source: &[u8] = if once { s } else { &out.clone() };
        for (j, &b) in source.iter().enumerate() {
            if b == c {
                out[j] = r;
            }
        }
    }
    Ok(store(ctx, 1, Value::string(out), Value::Logical(false)))
}

/// Bad arguments of CharRepl(): the string as it is.
fn char_repl_error(ctx: &Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let same = Value::string(text(args, 1).unwrap_or_default());
    bad(ctx, args, "CHARREPL", args.len(), silent(ctx, 1).unwrap_or(same))
}

/// The first match without the rules of `SetAtLike()`.
pub(super) fn search_exact(s: &[u8], sub: &[u8]) -> Option<usize> {
    find(s, sub)
}

/// Search of `AtRepl()` by `SetAtLike()`: exact, or with a wildcard
/// character. Like xHarbour's `ct_at_wildcard_forward`, the wildcard
/// search does not try the last possible position.
pub(super) fn search_forward(ctx: &Ctx<'_>, s: &[u8], sub: &[u8]) -> Option<usize> {
    let state = &ctx.settings.ct;
    if !state.at_like {
        return find(s, sub);
    }
    let wild = state.at_like_char.unwrap_or(b'?');
    if sub.is_empty() || s.len() < sub.len() {
        return None;
    }
    (0..s.len() - sub.len()).find(|&p| {
        sub.iter()
            .zip(&s[p..])
            .all(|(&m, &c)| m == wild || m == c)
    })
}

pub(super) fn search_backward(ctx: &Ctx<'_>, s: &[u8], sub: &[u8]) -> Option<usize> {
    let state = &ctx.settings.ct;
    let wild = state.at_like.then(|| state.at_like_char.unwrap_or(b'?'));
    if sub.is_empty() || s.len() < sub.len() {
        return None;
    }
    (0..=s.len() - sub.len()).rev().find(|&p| {
        sub.iter()
            .zip(&s[p..])
            .all(|(&m, &c)| Some(m) == wild || m == c)
    })
}

/// AtRepl( cSearch, cString, [cReplace], [nCounter], [lMode], [nIgnore] ):
/// replaces all matches, all up to the `nCounter`th, or with `lMode` only
/// the `nCounter`th (the last one for 0). `CSetAtMuPa()` lets matches
/// overlap.
fn at_repl(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(search), Some(s)) = (text(args, 0), text(args, 1)) else {
        let same = Value::string(text(args, 1).unwrap_or_default());
        return bad(ctx, args, "ATREPL", 6, same);
    };
    let ignore = if num(args, 5).is_some() {
        long(args, 5).max(0) as usize
    } else {
        0
    };
    if ignore >= s.len() {
        return bad_value(ctx, args, "ATREPL", 6, Value::string(s));
    }
    let repl = text(args, 2).unwrap_or_default();
    let only_nth = logical(args, 4) == Some(true);
    let mut counter = if num(args, 3).is_some() {
        long(args, 3) as u32 as u64
    } else {
        0
    };
    if !only_nth && counter == 0 {
        counter = u64::MAX;
    }
    let mut out = s.to_vec();
    if counter == 0 {
        // The last match.
        if let Some(p) = search_backward(ctx, &out[ignore..], search) {
            let at = ignore + p;
            out.splice(at..at + search.len(), repl.iter().copied());
        }
        return Ok(Value::string(out));
    }
    let overlap = ctx.settings.ct.at_mupa;
    let mut from = ignore;
    let mut matches = 0u64;
    while matches < counter {
        let Some(p) = search_forward(ctx, &out[from.min(out.len())..], search) else {
            break;
        };
        let at = from + p;
        matches += 1;
        if !only_nth || matches == counter {
            out.splice(at..at + search.len(), repl.iter().copied());
            from = if overlap { at + 1 } else { at + repl.len() };
        } else {
            from = if overlap { at + 1 } else { at + search.len() };
        }
    }
    Ok(Value::string(out))
}

/// The character counted by CountLeft()/CountRight(): the first character
/// of a string, a code, or a space.
fn count_char(args: &[Value]) -> u8 {
    match args.get(1) {
        Some(Value::String(s, _)) if !s.is_empty() => s[0],
        _ if num(args, 1).is_some() => (long(args, 1) % 256) as u8,
        _ => b' ',
    }
}

/// CountLeft( cString, [cChar | nChar] ).
fn count_left(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(s) = text(args, 0) else {
        return bad(ctx, args, "COUNTLEFT", 2, int(0));
    };
    let c = count_char(args);
    Ok(int(s.iter().take_while(|&&b| b == c).count() as i64))
}

/// CountRight( cString, [cChar | nChar] ).
fn count_right(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(s) = text(args, 0) else {
        return bad(ctx, args, "COUNTRIGHT", 2, int(0));
    };
    let c = count_char(args);
    Ok(int(s.iter().rev().take_while(|&&b| b == c).count() as i64))
}

/// A position argument: `None` for NIL or 0.
fn position(args: &[Value], index: usize) -> Option<usize> {
    num(args, index)
        .map(|_| long(args, index))
        .filter(|&n| n != 0)
        .map(|n| n.max(0) as usize)
}

/// PosDel( cString, [nStart], [nLength] ): deletes `nLength` (1)
/// characters, by default at the end.
fn pos_del(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(s) = text(args, 0) else {
        return bad(ctx, args, "POSDEL", 3, Value::string(""));
    };
    let len = if num(args, 2).is_some() {
        long(args, 2).max(0) as usize
    } else {
        1
    };
    if s.len() <= len {
        return Ok(Value::string(""));
    }
    let start = position(args, 1).unwrap_or(s.len() - len + 1).max(1);
    // rHarbour rule: a start beyond the string deletes nothing (xHarbour
    // reads past the string).
    let first = (start - 1).min(s.len());
    let mut out = s[..first].to_vec();
    if s.len() > first + len {
        out.extend_from_slice(&s[first + len..]);
    }
    Ok(Value::string(out))
}

/// PosIns( cString, cInsert, [nStart] ): inserts before position `nStart`,
/// by default before the last character.
fn pos_ins(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(s) = text(args, 0) else {
        return bad(ctx, args, "POSINS", 3, Value::string(""));
    };
    let insert = match text(args, 1) {
        Some(i) if !i.is_empty() => i,
        _ => return Ok(Value::string(s)),
    };
    let start = position(args, 2).unwrap_or(s.len()).max(1);
    if start > s.len() + 1 {
        return bad_value(ctx, args, "POSINS", 3, Value::string(s));
    }
    let mut out = s[..start - 1].to_vec();
    out.extend_from_slice(insert);
    out.extend_from_slice(&s[start - 1..]);
    Ok(Value::string(out))
}

/// PosRepl( cString, cReplace, [nStart] ): overwrites from position
/// `nStart`, by default so that the replacement ends the string.
fn pos_repl(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(s) = text(args, 0) else {
        let nothing = silent(ctx, 0).unwrap_or_else(|| Value::string(""));
        return bad(ctx, args, "POSREPL", 3, nothing);
    };
    let repl = match text(args, 1) {
        Some(r) if !r.is_empty() => r,
        _ => return Ok(silent(ctx, 0).unwrap_or_else(|| Value::string(s))),
    };
    let default = if repl.len() > s.len() {
        1
    } else {
        s.len() - repl.len() + 1
    };
    let start = position(args, 2).unwrap_or(default).max(1);
    if start > s.len() + 1 {
        let same = silent(ctx, 0).unwrap_or_else(|| Value::string(s));
        return bad_value(ctx, args, "POSREPL", 3, same);
    }
    let mut out = s[..start - 1].to_vec();
    out.extend_from_slice(repl);
    if s.len() > out.len() {
        out.extend_from_slice(&s[out.len()..]);
    }
    Ok(store(ctx, 0, Value::string(out), Value::Logical(false)))
}

/// The character at position `nPos` (the last by default) for AscPos()
/// and ValPos().
fn char_at(args: &[Value]) -> Option<u8> {
    let s = text(args, 0)?;
    let pos = if num(args, 1).is_some() {
        long(args, 1)
    } else {
        s.len() as i64
    };
    if pos <= 0 || pos as usize > s.len() {
        return None;
    }
    Some(s[pos as usize - 1])
}

/// AscPos( cString, [nPos] ): code of a character.
fn asc_pos(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if text(args, 0).is_none() {
        return bad(ctx, args, "ASCPOS", 1, int(0));
    }
    Ok(int(char_at(args).map_or(0, i64::from)))
}

/// ValPos( cString, [nPos] ): value of a digit, 0 for other characters.
fn val_pos(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if text(args, 0).is_none() {
        return bad(ctx, args, "VALPOS", 1, int(0));
    }
    let value = char_at(args)
        .filter(u8::is_ascii_digit)
        .map_or(0, |b| i64::from(b - b'0'));
    Ok(int(value))
}

/// SetAtLike( [nMode], [cWildcard | @cWildcard] ): 0 exact search, 1 with
/// a wildcard character; returns the previous mode.
fn set_at_like(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let old = int(i64::from(ctx.settings.ct.at_like));
    if num(args, 0).is_some() {
        match long(args, 0) {
            0 => ctx.settings.ct.at_like = false,
            1 => ctx.settings.ct.at_like = true,
            _ => return bad_value(ctx, args, "SETATLIKE", 2, old),
        }
    }
    if let Some(c) = text(args, 1) {
        if by_ref(ctx, 1) {
            let current = ctx.settings.ct.at_like_char.unwrap_or(b'?');
            ctx.set_ref(1, Value::string([current]));
        } else if let Some(&first) = c.first() {
            ctx.settings.ct.at_like_char = Some(first);
        }
    } else if args.len() > 1 {
        return bad_value(ctx, args, "SETATLIKE", 2, old);
    }
    Ok(old)
}

/// CSetAtMuPa( [lOverlap] ): matches of the AT functions may overlap;
/// returns the previous setting.
fn cset_at_mupa(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let old = Value::Logical(ctx.settings.ct.at_mupa);
    if let Some(new) = logical(args, 0) {
        ctx.settings.ct.at_mupa = new;
    } else if !args.is_empty() {
        return bad_value(ctx, args, "CSETATMUPA", 1, old);
    }
    Ok(old)
}
