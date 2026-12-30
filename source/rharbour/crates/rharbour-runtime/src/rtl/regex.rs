//! Functions of regular expressions (`source/rtl/regex.c`,
//! `source/rtl/regexrpl.prg`) and of wild cards (`source/rtl/strmatch.c`)
//! of xHarbour, with the names that only Harbour has. The engine is in
//! [`crate::regex`].
//!
//! As in xHarbour a compiled expression is a string that begins with
//! `***`; rHarbour keeps the pattern and its flags in it.

use super::param_errors;
use crate::error::RtError;
use crate::regex::{Flags, Regex, Span};
use crate::value::Value;
use crate::{Builtin, Ctx};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("HB_REGEXCOMP", regex_comp),
    ("HB_ISREGEXSTRING", is_regex),
    ("HB_ISREGEX", is_regex),
    ("HB_REGEX", regex),
    ("HB_REGEXATX", regex_atx),
    ("HB_REGEXALL", regex_all),
    ("HB_REGEXSPLIT", regex_split),
    ("HB_REGEXMATCH", regex_match),
    ("HB_REGEXHAS", regex_has),
    ("HB_REGEXLIKE", regex_like),
    ("HB_ATX", atx),
    ("HB_REGEXREPLACE", regex_replace),
    ("HB_REGEXSTRTRAN", regex_strtran),
    ("__MATCH", op_match),
    ("__LIKE", op_like),
    ("WILD2REGEX", wild2regex),
    ("WILDMATCH", wild_match),
    ("HB_WILDMATCH", wild_match),
    ("HB_WILDMATCHI", wild_match_i),
    ("HB_FILEMATCH", file_match),
];

/// Groups that the functions return (`REGEX_MAX_GROUPS`).
const MAX_GROUPS: usize = 16;
/// The start of a compiled expression.
const MARK: &[u8] = b"***";
/// Expressions kept compiled.
const CACHE_SIZE: usize = 64;

fn text(args: &[Value], index: usize) -> Option<&[u8]> {
    match args.get(index) {
        Some(Value::String(s, _)) => Some(s),
        _ => None,
    }
}

fn logical(args: &[Value], index: usize) -> Option<bool> {
    match args.get(index) {
        Some(Value::Logical(v)) => Some(*v),
        _ => None,
    }
}

fn number(args: &[Value], index: usize) -> i64 {
    args.get(index).and_then(Value::param_num).unwrap_or(0.0) as i64
}

type Cache = HashMap<(Vec<u8>, Flags), Option<Rc<Regex>>>;

static COMPILED: crate::threads::Table<RefCell<Cache>> =
    crate::threads::Table::new("regex", RefCell::default);

fn compile(pattern: &[u8], flags: Flags) -> Option<Rc<Regex>> {
    COMPILED.with(|cache| {
        let mut cache = cache.borrow_mut();
        let key = (pattern.to_vec(), flags);
        if let Some(known) = cache.get(&key) {
            return known.clone();
        }
        if cache.len() >= CACHE_SIZE {
            cache.clear();
        }
        let regex = Regex::new(pattern, flags).map(Rc::new);
        cache.insert(key, regex.clone());
        regex
    })
}

fn flags_of(case_sensitive: Option<bool>, new_line: Option<bool>) -> Flags {
    Flags { ignore_case: case_sensitive == Some(false), multi_line: new_line == Some(true) }
}

/// `hb_getregex()`: the expression of a pattern or of a compiled string,
/// whose own flags then count.
fn get_regex(pattern: &[u8], flags: Flags) -> Option<Rc<Regex>> {
    match pattern.strip_prefix(MARK) {
        Some([bits, source @ ..]) => compile(source, Flags { ignore_case: bits & 1 != 0, multi_line: bits & 2 != 0 }),
        _ => compile(pattern, flags),
    }
}

fn error(description: &str, args: &[Value]) -> RtError {
    RtError::arg(3012, "Regex subsystem", args).with_description(description)
}

/// The expression and the string that all the functions begin with.
fn operands(args: &[Value]) -> Result<(Rc<Regex>, &[u8]), RtError> {
    let (Some(pattern), Some(string)) = (text(args, 0), text(args, 1)) else {
        let mut shown = param_errors(args, 4);
        // A value of another type shows as NIL.
        for value in shown.iter_mut().take(2).filter(|v| !matches!(v, Value::String(..))) {
            *value = Value::Nil;
        }
        return Err(error("Wrong parameters", &shown));
    };
    if pattern.is_empty() {
        return Err(error("Invalid regular expression", &param_errors(args, 4)));
    }
    let regex = get_regex(pattern, flags_of(logical(args, 2), logical(args, 3)))
        .ok_or_else(|| error("Invalid Regular expression", &args[..1]))?;
    Ok((regex, string))
}

fn find(regex: &Regex, string: &[u8]) -> Option<Vec<Span>> {
    let mut groups = regex.find(string)?;
    groups.truncate(MAX_GROUPS);
    // Groups after the last one that took part are not returned.
    let last = groups.iter().rposition(Option::is_some).unwrap_or(0);
    groups.truncate(last + 1);
    Some(groups)
}

fn part(string: &[u8], span: Span) -> Value {
    Value::string(span.map_or(&b""[..], |(start, end)| &string[start..end]))
}

/// `{ cMatch, nStart, nEnd }`; `offset` is what precedes `string`.
fn part_at(ctx: &mut Ctx<'_>, string: &[u8], span: Span, offset: usize) -> Value {
    let (start, end) = span.map_or((0, 0), |(start, end)| (offset + start + 1, offset + end));
    let row = vec![part(string, span), Value::int_put(start as i64), Value::int_put(end as i64)];
    ctx.heap.array(row)
}

/// hb_regexComp( cRegex, [lCaseSensitive], [lNewLine] ): an expression
/// ready for repeated use, as a string that begins with `***`.
fn regex_comp(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(pattern) = text(args, 0) else {
        return Err(RtError::arg(3012, "", &param_errors(args, 2))
            .with_description("Wrong parameter count/type"));
    };
    let flags = flags_of(logical(args, 1), logical(args, 2));
    if compile(pattern, flags).is_none() {
        return Err(error("Invalid Regular expression", &param_errors(args, 3)));
    }
    let bits = b'0' | u8::from(flags.ignore_case) | u8::from(flags.multi_line) << 1;
    Ok(Value::string([MARK, &[bits], pattern].concat()))
}

/// hb_isRegexString( xValue ) and hb_isRegex(): whether the value comes
/// from hb_regexComp().
fn is_regex(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(text(args, 0).is_some_and(|s| s.len() > MARK.len() && s.starts_with(MARK))))
}

/// hb_regex( cRegex, cString, [lCaseSensitive], [lNewLine] ): the match
/// and its groups, NIL when there is none.
fn regex(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (regex, string) = operands(args)?;
    let Some(groups) = find(&regex, string) else {
        return Ok(Value::Nil);
    };
    let items = groups.into_iter().map(|span| part(string, span)).collect();
    Ok(ctx.heap.array(items))
}

/// hb_regexAtX( cRegex, cString, [lCaseSensitive], [lNewLine] ): as
/// hb_regex() with positions, `{ { cMatch, nStart, nEnd }, … }`.
fn regex_atx(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (regex, string) = operands(args)?;
    let Some(groups) = find(&regex, string) else {
        return Ok(Value::Nil);
    };
    let items = groups.into_iter().map(|span| part_at(ctx, string, span, 0)).collect();
    Ok(ctx.heap.array(items))
}

/// The matches one after the other, each with its offset in the string.
/// Every search begins on the rest after the last match, where `^` holds
/// again, as in xHarbour. After an empty match rHarbour steps over one
/// character (xHarbour never ends there).
fn matches(regex: &Regex, string: &[u8], limit: usize) -> Vec<(usize, Vec<Span>)> {
    let mut found = Vec::new();
    let mut offset = 0;
    while found.len() < limit {
        let Some(groups) = find(regex, &string[offset..]) else {
            break;
        };
        let (start, end) = groups[0].unwrap_or((0, 0));
        found.push((offset, groups));
        offset += if end > start { end } else { end + 1 };
        if offset >= string.len() {
            break;
        }
    }
    found
}

/// hb_regexAll( cRegex, cString, [lCaseSensitive], [lNewLine], [nMax],
/// [nGetMatch], [lOnlyMatch] ): all matches with their groups. nGetMatch
/// picks the match (1) or a group; with lOnlyMatch .F. each item is
/// `{ cMatch, nStart, nEnd }`.
fn regex_all(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (regex, string) = operands(args)?;
    let limit = usize::try_from(number(args, 4)).ok().filter(|&n| n > 0).unwrap_or(usize::MAX);
    let pick = usize::try_from(number(args, 5)).unwrap_or(0);
    let positions = logical(args, 6) == Some(false);
    let found = matches(&regex, string, limit);
    if found.is_empty() {
        return Ok(Value::Nil);
    }
    let mut rows = Vec::new();
    for (offset, groups) in found {
        let rest = &string[offset..];
        let mut items = Vec::new();
        for &span in &groups {
            items.push(if positions { part_at(ctx, rest, span, offset) } else { part(rest, span) });
        }
        rows.push(if (1..=items.len()).contains(&pick) { items.swap_remove(pick - 1) } else { ctx.heap.array(items) });
    }
    Ok(ctx.heap.array(rows))
}

/// hb_regexSplit( cRegex, cString, [lCaseSensitive], [lNewLine], [nMax] ):
/// the string cut at the matches into at most nMax parts, but at the first
/// match always. Without a match the array has the whole string. An
/// expression that matches nothing cuts between characters.
fn regex_split(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (regex, string) = operands(args)?;
    let limit = number(args, 4);
    let mut parts = Vec::new();
    let mut offset = 0;
    loop {
        let rest = &string[offset..];
        let Some((start, end)) = find(&regex, rest).and_then(|groups| groups[0]) else {
            break;
        };
        let (start, end) = if end == 0 { (1, 1) } else { (start, end) };
        if start >= rest.len() && end >= rest.len() && start == end {
            break;
        }
        parts.push(Value::string(&rest[..start]));
        offset += end;
        if offset >= string.len() || limit != 0 && limit <= parts.len() as i64 + 1 {
            break;
        }
    }
    parts.push(Value::string(&string[offset..]));
    Ok(ctx.heap.array(parts))
}

fn has(args: &[Value]) -> Result<bool, RtError> {
    let (regex, string) = operands(args)?;
    Ok(find(&regex, string).is_some())
}

fn like(args: &[Value]) -> Result<bool, RtError> {
    let (regex, string) = operands(args)?;
    Ok(find(&regex, string).is_some_and(|groups| groups[0] == Some((0, string.len()))))
}

/// hb_regexMatch( cRegex, cString, [lLike] ): whether the expression
/// matches in the string, with .T. the whole string. The third argument
/// is lCaseSensitive too, so .F. ignores the case. Harbour has lLike as
/// the fifth argument, which works as well.
fn regex_match(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let whole = logical(args, 2) == Some(true) || logical(args, 4) == Some(true);
    Ok(Value::Logical(if whole { like(args)? } else { has(args)? }))
}

/// hb_regexHas( cRegex, cString, [lCaseSensitive], [lNewLine] ).
fn regex_has(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    has(args).map(Value::Logical)
}

/// hb_regexLike( cRegex, cString, [lCaseSensitive], [lNewLine] ).
fn regex_like(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    like(args).map(Value::Logical)
}

/// The operator `cString HAS cRegex`.
fn op_match(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let swapped: Vec<Value> = args.iter().rev().cloned().collect();
    has(&swapped).map(Value::Logical)
}

/// The operator `cString LIKE cRegex`.
fn op_like(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let swapped: Vec<Value> = args.iter().rev().cloned().collect();
    like(&swapped).map(Value::Logical)
}

/// hb_AtX( cRegex, cString, [lCaseSensitive], [@nStart], [@nEnd] ): the
/// text of the first match between two positions; they get its position
/// and length, or 0. As in xHarbour the character at nEnd does not count.
fn atx(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let found = atx_find(args)?;
    let (value, start, len) = found.unwrap_or((Value::Nil, 0, 0));
    ctx.set_ref(3, Value::int_put(start));
    ctx.set_ref(4, Value::int_put(len));
    Ok(value)
}

fn atx_find(args: &[Value]) -> Result<Option<(Value, i64, i64)>, RtError> {
    let (Some(pattern), Some(string)) = (text(args, 0), text(args, 1)) else {
        return Ok(None);
    };
    let len = string.len() as i64;
    let mut start = number(args, 3);
    let mut end = number(args, 4);
    if start < 0 || start > len || pattern.is_empty() {
        return Ok(None);
    }
    let regex = get_regex(pattern, flags_of(logical(args, 2), None))
        .ok_or_else(|| error("Invalid Regular expression", &args[..1]))?;
    start = (start - 1).max(0);
    if end > 0 {
        end -= 1;
        if end > len {
            end = if start > 0 { len } else { 0 };
        }
    } else if end < 0 {
        end += len;
    } else if start > 0 {
        end = len;
    }
    if start > end {
        return Ok(None);
    }
    if end == 0 {
        end = len;
    }
    let part = &string[start as usize..end as usize];
    Ok(find(&regex, part).and_then(|groups| groups[0]).map(|(from, to)| {
        (Value::string(&part[from..to]), start + from as i64 + 1, (to - from) as i64)
    }))
}

/// hb_regexReplace( cRegex, cString, cReplace, [lCaseSensitive],
/// [lNewLine], [nMaxMatches], [nGetMatch] ): replaces the matches of an
/// expression without groups. As in xHarbour an expression with groups,
/// or nGetMatch, leaves the string as it is.
fn regex_replace(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let flags = [args.get(3).cloned().unwrap_or(Value::Nil), args.get(4).cloned().unwrap_or(Value::Nil)];
    let mut first: Vec<Value> = param_errors(args, 2);
    first.extend(flags);
    let (regex, string) = operands(&first)?;
    let replace = text(args, 2).unwrap_or(b"");
    if number(args, 6) != 0 {
        return Ok(first[1].clone());
    }
    let limit = usize::try_from(number(args, 5)).ok().filter(|&n| n > 0).unwrap_or(usize::MAX);
    let mut out = Vec::new();
    let mut done = 0;
    for (offset, groups) in matches(&regex, string, limit) {
        if let [Some((start, end))] = groups[..] {
            out.extend_from_slice(&string[done..offset + start]);
            out.extend_from_slice(replace);
            done = offset + end;
        }
    }
    out.extend_from_slice(&string[done..]);
    Ok(Value::string(out))
}

/// The replacement of hb_regexStrTran() with its `$` marks filled in.
fn fill_marks(replace: &[u8], string: &[u8], groups: &[Span]) -> Vec<u8> {
    let group = |n: usize| groups.get(n).copied().flatten().map_or(&b""[..], |(start, end)| &string[start..end]);
    let digit = |i: usize| replace.get(i).filter(|b| b.is_ascii_digit()).map(|b| usize::from(b - b'0'));
    let mut out = Vec::new();
    let mut i = 0;
    while i < replace.len() {
        if replace[i] != b'$' {
            out.push(replace[i]);
            i += 1;
            continue;
        }
        match (replace.get(i + 1), digit(i + 1)) {
            (Some(b'$'), _) => {
                out.push(b'$');
                i += 2;
            }
            (Some(b'&'), _) | (_, Some(0)) => {
                out.extend_from_slice(group(0));
                i += 2;
            }
            (_, Some(tens)) => match digit(i + 2).map(|ones| 10 * tens + ones) {
                // $12 is the group 12 when there is one, else $1 and "2".
                Some(both) if both < groups.len() => {
                    out.extend_from_slice(group(both));
                    i += 3;
                }
                _ => {
                    out.extend_from_slice(group(tens));
                    i += 2;
                }
            },
            // Anything else stays, with the character after it.
            (Some(&other), None) => {
                out.extend_from_slice(&[b'$', other]);
                i += 2;
            }
            (None, None) => {
                out.push(b'$');
                i += 1;
            }
        }
    }
    out
}

/// hb_regexStrTran( cString, cRegex, [cReplace], [nStart], [nCount],
/// [lCaseSensitive], [lNewLine] ): StrTran() with an expression. In the
/// replacement `$&` or `$0` is the match, `$1`… a group and `$$` a dollar
/// sign. nStart is the first match to replace (xHarbour replaces the first
/// one whatever nStart is).
fn regex_strtran(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(string), Some(_)) = (text(args, 0), text(args, 1)) else {
        return Ok(Value::Nil);
    };
    let replace = text(args, 2).unwrap_or(b"");
    let given = |i: usize| args.get(i).filter(|v| v.is_numeric()).map(|_| number(args, i));
    let first = given(3).unwrap_or(1);
    let count = given(4);
    if count == Some(0) {
        return Ok(Value::string(""));
    }
    if first < 1 || count.is_some_and(|n| n < 0) {
        return Ok(args[0].clone());
    }
    let at = |i: usize| args.get(i).cloned().unwrap_or(Value::Nil);
    let (regex, _) = operands(&[at(1), at(0), at(5), at(6)]).map(|(regex, _)| (regex, ()))?;
    let skip = first as usize - 1;
    let limit = count.map_or(usize::MAX, |n| skip.saturating_add(n as usize));
    let mut out = Vec::new();
    let mut done = 0;
    for (offset, groups) in matches(&regex, string, limit).into_iter().skip(skip) {
        let (start, end) = groups[0].unwrap_or((0, 0));
        out.extend_from_slice(&string[done..offset + start]);
        out.extend(fill_marks(replace, &string[offset..], &groups));
        done = offset + end;
    }
    out.extend_from_slice(&string[done..]);
    Ok(Value::string(out))
}

/// Wild2RegEx( cMask, [lCaseSensitive] ): the regular expression of a
/// mask with `*` and `?`, as xHarbour writes it.
fn wild2regex(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let mut out = if logical(args, 1) == Some(true) { b"\\b".to_vec() } else { b"(?i)\\b".to_vec() };
    for (i, &b) in text(args, 0).unwrap_or(b"").iter().enumerate() {
        match b {
            b'*' if i == 0 => out.extend_from_slice(b"[^ ].*"),
            b'*' => out.extend_from_slice(b".*"),
            b'?' => out.extend_from_slice(b".?"),
            b'.' => out.extend_from_slice(b"\\."),
            b => out.push(b),
        }
    }
    out.extend_from_slice(b"\\b");
    Ok(Value::string(out))
}

/// Whether `*` and `?` of a pattern cover a text, all of it when `whole`,
/// otherwise its beginning.
fn covers(pattern: &[u8], text: &[u8], whole: bool) -> bool {
    let (mut p, mut t) = (0, 0);
    // The last star and the text it was tried with.
    let mut star: Option<(usize, usize)> = None;
    loop {
        if p == pattern.len() && (!whole || t == text.len()) {
            return true;
        }
        match pattern.get(p) {
            Some(b'*') => {
                star = Some((p + 1, t));
                p += 1;
                continue;
            }
            Some(&c) if t < text.len() && (c == b'?' || c == text[t]) => {
                p += 1;
                t += 1;
                continue;
            }
            _ => {}
        }
        match star {
            Some((after, from)) if from < text.len() => {
                star = Some((after, from + 1));
                (p, t) = (after, from + 1);
            }
            _ => return false,
        }
    }
}

/// WildMatch( cPattern, cText, [lExact] ) and hb_WildMatch(): whether the
/// pattern covers the beginning of the text, with .T. all of it.
pub(crate) fn wild_match(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(pattern), Some(string)) = (text(args, 0), text(args, 1)) else {
        return Ok(Value::Logical(false));
    };
    Ok(Value::Logical(covers(pattern, string, logical(args, 2) == Some(true))))
}

/// hb_WildMatchI( cPattern, cText ): the whole text without case.
pub(crate) fn wild_match_i(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(pattern), Some(string)) = (text(args, 0), text(args, 1)) else {
        return Ok(Value::Logical(false));
    };
    let page = ctx.settings.codepage;
    let upper = |s: &[u8]| s.iter().map(|&b| page.to_upper(b).to_ascii_uppercase()).collect::<Vec<u8>>();
    Ok(Value::Logical(covers(&upper(pattern), &upper(string), true)))
}

/// hb_FileMatch( cFile, cMask ): whether a file name fits a mask by the
/// rules of the system: on Windows without case.
fn file_match(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(name), Some(mask)) = (text(args, 0), text(args, 1)) else {
        return Ok(Value::Logical(false));
    };
    Ok(Value::Logical(crate::fs::wild_match(mask, name)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wild_cards() {
        assert!(covers(b"a*c", b"abcd", false));
        assert!(!covers(b"a*c", b"abcd", true));
        assert!(covers(b"a*c?", b"abccd", true));
        assert!(covers(b"", b"abc", false));
        assert!(!covers(b"", b"abc", true));
        assert!(covers(b"*", b"", true));
        assert!(!covers(b"?", b"", false));
    }

    #[test]
    fn marks() {
        let groups = [Some((0, 3)), Some((1, 2))];
        assert_eq!(fill_marks(b"<$&|$1|$12|$3|$$|$x|$", b"abc", &groups), b"<abc|b|b2||$|$x|$");
    }
}
