//! String functions (`source/rtl/substr.c`, `left.c`, `right.c`,
//! `trim.c`, `space.c`, `replic.c`, `chrasc.c`, `at.c`, `padr.c`, `padl.c`,
//! `padc.c`, `rat.c`, `strtran.c`, `stuff.c`, `is.c`).

use crate::error::{gen, RtError};
use crate::value::Value;
use crate::{Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("SUBSTR", substr),
    ("LEFT", left),
    ("RIGHT", right),
    ("TRIM", rtrim),
    ("RTRIM", rtrim),
    ("LTRIM", ltrim),
    ("ALLTRIM", alltrim),
    ("SPACE", space),
    ("REPLICATE", replicate),
    ("CHR", chr),
    ("ASC", asc),
    ("AT", at),
    ("PADR", padr),
    ("PAD", padr),
    ("PADL", padl),
    ("PADC", padc),
    ("RAT", rat),
    ("STRTRAN", strtran),
    ("STUFF", stuff),
    ("ISDIGIT", is_digit),
    ("ISALPHA", is_alpha),
    ("ISUPPER", is_upper),
    ("ISLOWER", is_lower),
    ("ISALNUM", is_alnum),
    ("ISSPACE", is_space_fn),
];

fn string_arg(args: &[Value], index: usize) -> Option<&[u8]> {
    match args.get(index) {
        Some(Value::String(s, _)) => Some(s),
        _ => None,
    }
}

/// A numeric argument (`hb_param( n, HB_IT_NUMERIC )`) as `hb_itemGetNS()`
/// reads it: one-character strings give their byte code, dates are
/// accepted but read as 0.
fn number_arg(args: &[Value], index: usize) -> Option<i64> {
    match args.get(index) {
        Some(Value::Int { value, .. }) => Some(*value),
        Some(Value::Double { value, .. }) => Some(*value as i64),
        Some(Value::String(s, _)) if s.len() == 1 => Some(i64::from(s[0])),
        Some(Value::Date(_)) => Some(0),
        _ => None,
    }
}

fn first_args(args: &[Value], n: usize) -> &[Value] {
    &args[..args.len().min(n)]
}

/// Whitespace as `HB_ISSPACE()`: space, tab, line feed, carriage return.
fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r')
}

fn number(n: i64) -> Value {
    Value::int_put(n)
}

/// SubStr( cString, nStart, [nCount] ). Negative values count from the end.
fn substr(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let error = || RtError::arg(1110, "SUBSTR", first_args(args, 3));
    let (Some(text), Some(mut pos)) = (string_arg(args, 0), number_arg(args, 1)) else {
        return Err(error());
    };
    let len = text.len() as i64;
    if pos < 0 {
        pos += len;
        if pos < 1 {
            pos = 0;
        }
    } else if pos > 0 {
        pos -= 1;
    }
    if pos >= len {
        return Ok(Value::string(""));
    }
    let count = if args.len() >= 3 {
        let Some(mut count) = number_arg(args, 2) else {
            return Err(error());
        };
        if count < 0 {
            // xHarbour extension: a negative count is an end position
            // counted from the end of the string.
            count = (len + count + 1) - pos;
            if count == 0 {
                count = 1;
            } else if count < 0 {
                count = 0;
            }
        }
        count.min(len - pos)
    } else {
        len - pos
    };
    if count <= 0 {
        return Ok(Value::string(""));
    }
    Ok(Value::string(&text[pos as usize..(pos + count) as usize]))
}

/// Left( cString, nCount ).
fn left(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match (string_arg(args, 0), number_arg(args, 1)) {
        (Some(text), Some(n)) => Ok(Value::string(
            &text[..n.clamp(0, text.len() as i64) as usize],
        )),
        _ => Err(RtError::arg(1124, "LEFT", first_args(args, 2))),
    }
}

/// Right( cString, nCount ).
fn right(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match (string_arg(args, 0), number_arg(args, 1)) {
        (Some(text), Some(n)) => {
            let n = n.clamp(0, text.len() as i64) as usize;
            Ok(Value::string(&text[text.len() - n..]))
        }
        _ => Err(RtError::arg(1124, "RIGHT", first_args(args, 2))),
    }
}

/// Length without trailing spaces; with `any_space` also tabs and line ends.
fn rtrim_len(text: &[u8], any_space: bool) -> usize {
    let keep = |&b: &u8| if any_space { !is_space(b) } else { b != b' ' };
    text.iter().rposition(keep).map_or(0, |p| p + 1)
}

fn ltrim_start(text: &[u8]) -> usize {
    text.iter()
        .position(|&b| !is_space(b))
        .unwrap_or(text.len())
}

/// Trim()/RTrim( cString, [lAnySpace] ), error 1100.
fn rtrim(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(text) = string_arg(args, 0) else {
        return Err(RtError::arg(1100, "TRIM", first_args(args, 1)));
    };
    let any_space = matches!(args.get(1), Some(Value::Logical(true)));
    Ok(Value::string(&text[..rtrim_len(text, any_space)]))
}

/// LTrim( cString ), error 1101. Removes spaces, tabs and line ends.
fn ltrim(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(text) = string_arg(args, 0) else {
        return Err(RtError::arg(1101, "LTRIM", first_args(args, 1)));
    };
    Ok(Value::string(&text[ltrim_start(text)..]))
}

/// AllTrim( cString, [lAnySpace] ), error 2022 (Clipper 5.3).
pub(super) fn alltrim(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(text) = string_arg(args, 0) else {
        return Err(RtError::arg(2022, "ALLTRIM", first_args(args, 1)));
    };
    let any_space = matches!(args.get(1), Some(Value::Logical(true)));
    let text = &text[..rtrim_len(text, any_space)];
    Ok(Value::string(&text[ltrim_start(text)..]))
}

/// Space( nCount ), error 1105.
fn space(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match number_arg(args, 0) {
        Some(n) => Ok(Value::string(vec![b' '; n.max(0) as usize])),
        None => Err(RtError::arg(1105, "SPACE", first_args(args, 1))),
    }
}

/// Replicate( cString, nCount ), errors 1106 and 1234 (result too long).
fn replicate(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(text), Some(times)) = (string_arg(args, 0), number_arg(args, 1)) else {
        return Err(RtError::arg(1106, "REPLICATE", first_args(args, 2)));
    };
    if times <= 0 {
        return Ok(Value::string(""));
    }
    if (text.len() as i128) * (times as i128) >= i128::from(u32::MAX) {
        return Err(RtError::subst(
            gen::STROVERFLOW,
            1234,
            "REPLICATE",
            first_args(args, 2),
        ));
    }
    Ok(Value::string(text.repeat(times as usize)))
}

/// Chr( nCode ): one byte, the code modulo 256.
fn chr(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match args.first().and_then(Value::param_num) {
        Some(n) => Ok(Value::string([(n as i64 as i32) as u8])),
        None => Err(RtError::arg(1104, "CHR", first_args(args, 1))),
    }
}

/// Asc( cString ): code of the first byte, 0 for an empty string.
fn asc(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match string_arg(args, 0) {
        Some(text) => Ok(number(text.first().map_or(0, |&b| i64::from(b)))),
        None => Err(RtError::arg(1107, "ASC", first_args(args, 1))),
    }
}

/// Position of `sub` in `text` counted from 1 (`hb_strAt`); 0 when absent
/// or when `sub` is empty.
pub(crate) fn str_at(sub: &[u8], text: &[u8]) -> usize {
    if sub.is_empty() || sub.len() > text.len() {
        return 0;
    }
    text.windows(sub.len())
        .position(|w| w == sub)
        .map_or(0, |p| p + 1)
}

/// At( cSearch, cString, [nStart], [nEnd] ); the range is an xHarbour
/// extension.
pub(super) fn at(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(sub), Some(text)) = (string_arg(args, 0), string_arg(args, 1)) else {
        return Err(RtError::arg(1108, "AT", first_args(args, 2)));
    };
    let len = text.len() as i64;
    let mut start = number_arg(args, 2).unwrap_or(1);
    let mut end = number_arg(args, 3).unwrap_or(len);
    if start < 0 {
        start = (start + len).max(0);
    } else if start > 0 {
        start -= 1;
    }
    if end < 0 {
        end += len + 1;
    }
    end = end.min(len);
    if start >= end {
        return Ok(number(0));
    }
    let found = str_at(sub, &text[start as usize..end as usize]);
    Ok(number(if found > 0 { found as i64 + start } else { 0 }))
}

/// Text of a value to pad (`hb_itemPadConv`): strings as they are,
/// numbers without leading spaces, nothing for other types.
fn pad_text(ctx: &Ctx<'_>, value: Option<&Value>) -> Option<Vec<u8>> {
    match value? {
        Value::String(s, _) => Some(s.to_vec()),
        v @ Value::Date(_) => Some(v.to_display_bytes(ctx.settings)),
        v @ (Value::Int { .. } | Value::Double { .. }) => {
            let text = v.to_display_bytes(ctx.settings);
            let start = text.iter().position(|&b| b != b' ').unwrap_or(text.len());
            Some(text[start..].to_vec())
        }
        _ => None,
    }
}

enum Align {
    Left,
    Right,
    Center,
}

fn pad(ctx: &Ctx<'_>, args: &[Value], align: Align) -> Value {
    let Some(width) = number_arg(args, 1) else {
        return Value::string("");
    };
    let Some(text) = pad_text(ctx, args.first()) else {
        return Value::string("");
    };
    if width <= text.len() as i64 {
        return Value::string(&text[..width.max(0) as usize]);
    }
    // An empty fill string pads with a zero byte, as in xHarbour.
    let fill = match string_arg(args, 2) {
        Some(f) => f.first().copied().unwrap_or(0),
        None => b' ',
    };
    let extra = width as usize - text.len();
    let before = match align {
        Align::Left => 0,
        Align::Right => extra,
        Align::Center => extra / 2,
    };
    let mut out = vec![fill; before];
    out.extend_from_slice(&text);
    out.resize(width as usize, fill);
    Value::string(out)
}

/// PadR( xValue, nLength, [cFill] ) and Pad().
pub(super) fn padr(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(pad(ctx, args, Align::Left))
}

/// PadL( xValue, nLength, [cFill] ).
pub(super) fn padl(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(pad(ctx, args, Align::Right))
}

/// PadC( xValue, nLength, [cFill] ).
pub(super) fn padc(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(pad(ctx, args, Align::Center))
}

/// RAt( cSearch, cString, [nStart], [nEnd] ): last position of `cSearch`
/// that starts at or after `nEnd` and ends at or before `nStart`.
fn rat(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(sub), Some(text)) = (string_arg(args, 0), string_arg(args, 1)) else {
        return Ok(number(0));
    };
    if sub.is_empty() || text.is_empty() {
        return Ok(number(0));
    }
    let len = text.len() as i64;
    let mut start = number_arg(args, 2).unwrap_or(0);
    // xHarbour reads past the string for a start beyond its end; rHarbour
    // rule: the start is limited to the length.
    if start <= 0 || start > len {
        start = len;
    }
    let end = number_arg(args, 3).filter(|&e| e > 0).unwrap_or(1);
    let sub_len = sub.len() as i64;
    let mut i = start - sub_len + 1;
    while i >= end {
        let from = (i - 1) as usize;
        if text[from..].starts_with(sub) {
            return Ok(number(i));
        }
        i -= 1;
    }
    Ok(number(0))
}

/// StrTran( cString, cSearch, [cReplace], [nStart], [nCount] ), error
/// 1126. `nStart` is the first occurrence to replace, `nCount` how many.
pub(super) fn strtran(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(text), Some(seek)) = (string_arg(args, 0), string_arg(args, 1)) else {
        return Err(RtError::arg(1126, "STRTRAN", &super::param_errors(args, 3)));
    };
    let unchanged = || {
        Ok(Value::String(
            match &args[0] {
                Value::String(s, _) => s.clone(),
                _ => unreachable!("checked above"),
            },
            false,
        ))
    };
    if seek.is_empty() || seek.len() > text.len() {
        return unchanged();
    }
    // Negative numbers become huge unsigned values in xHarbour.
    let start = number_arg(args, 3).unwrap_or(1);
    if start == 0 {
        return Ok(Value::string(""));
    }
    let start = if start < 0 { u64::MAX } else { start as u64 };
    let replace = string_arg(args, 2).unwrap_or(b"");
    let count = match number_arg(args, 4) {
        Some(0) => return unchanged(),
        Some(n) if n < 0 => u64::MAX,
        Some(n) => n as u64,
        None => u64::MAX,
    };
    let mut out = Vec::with_capacity(text.len());
    let mut found = 0u64;
    let mut replaced = 0u64;
    let mut i = 0;
    while i < text.len() {
        if replaced < count && text[i..].starts_with(seek) {
            found += 1;
            if found >= start {
                replaced += 1;
                out.extend_from_slice(replace);
                i += seek.len();
                continue;
            }
        }
        out.push(text[i]);
        i += 1;
    }
    if found == 0 {
        return unchanged();
    }
    Ok(Value::string(out))
}

/// Stuff( cString, nStart, nDelete, cInsert ): an empty string unless all
/// four arguments have the right types.
fn stuff(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(text), Some(pos), Some(delete), Some(insert)) = (
        string_arg(args, 0),
        number_arg(args, 1),
        number_arg(args, 2),
        string_arg(args, 3),
    ) else {
        return Ok(Value::string(""));
    };
    let len = text.len();
    // Negative values are huge unsigned numbers in xHarbour.
    let pos = if pos < 0 { usize::MAX } else { pos as usize };
    let pos = pos.saturating_sub(1).min(len);
    let delete = if delete < 0 {
        usize::MAX
    } else {
        delete as usize
    };
    let delete = delete.min(len - pos);
    let mut out = Vec::with_capacity(len - delete + insert.len());
    out.extend_from_slice(&text[..pos]);
    out.extend_from_slice(insert);
    out.extend_from_slice(&text[pos + delete..]);
    Ok(Value::string(out))
}

/// First byte of a string argument; None for other types and empty
/// strings (the C code tests the terminating zero).
fn first_byte(args: &[Value]) -> Option<u8> {
    string_arg(args, 0).and_then(|s| s.first().copied())
}

/// IsDigit( cString ): the first character is 0-9.
fn is_digit(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(
        first_byte(args).is_some_and(|b| b.is_ascii_digit()),
    ))
}

/// IsAlpha( cString ): an ASCII letter or a letter of the code page.
fn is_alpha(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let page = ctx.settings.codepage;
    Ok(Value::Logical(first_byte(args).is_some_and(|b| {
        b.is_ascii_alphabetic() || page.is_upper(b) || page.is_lower(b)
    })))
}

/// IsUpper( cString ).
fn is_upper(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let page = ctx.settings.codepage;
    Ok(Value::Logical(first_byte(args).is_some_and(|b| {
        b.is_ascii_uppercase() || page.is_upper(b)
    })))
}

/// IsLower( cString ).
fn is_lower(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let page = ctx.settings.codepage;
    Ok(Value::Logical(first_byte(args).is_some_and(|b| {
        b.is_ascii_lowercase() || page.is_lower(b)
    })))
}

/// IsAlNum( cString ): ASCII letters and digits only.
fn is_alnum(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(
        first_byte(args).is_some_and(|b| b.is_ascii_alphanumeric()),
    ))
}

/// IsSpace( cString ): C `isspace()`, including vertical tab and form feed.
fn is_space_fn(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(first_byte(args).is_some_and(|b| {
        matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
    })))
}

/// Whether a string holds only spaces, tabs and line ends (`hb_strEmpty`).
pub(crate) fn is_blank(text: &[u8]) -> bool {
    text.iter().all(|&b| is_space(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Heap, Settings};

    fn call(f: Builtin, args: &[Value]) -> Value {
        let mut settings = Settings::default();
        let mut heap = Heap::new();
        let mut out = Vec::new();
        f(
            &mut Ctx {
                settings: &mut settings,
                heap: &mut heap,
                out: &mut out,
                refs: &[],
                files: &mut crate::fs::Files::default(),
                gt: &mut crate::gt::Gt::default(),
            },
            args,
        )
        .unwrap()
    }

    fn s(text: &str) -> Value {
        Value::string(text)
    }

    fn n(value: i64) -> Value {
        Value::int_const(value)
    }

    #[test]
    fn strtran_counts_occurrences() {
        assert_eq!(call(strtran, &[s("a.b.c"), s(".")]), s("abc"));
        assert_eq!(call(strtran, &[s("a.b.c"), s("."), s("--")]), s("a--b--c"));
        assert_eq!(
            call(strtran, &[s("aaaa"), s("a"), s("b"), n(2), n(2)]),
            s("abba")
        );
        assert_eq!(call(strtran, &[s("abc"), s("x"), s("y"), n(0)]), s(""));
        assert_eq!(call(strtran, &[s("abc"), s("b"), s("y"), n(0)]), s(""));
    }

    #[test]
    fn stuff_and_rat() {
        assert_eq!(
            call(stuff, &[s("ABCDEF"), n(2), n(3), s("xyz")]),
            s("AxyzEF")
        );
        assert_eq!(call(stuff, &[s("ABC"), n(10), n(1), s("x")]), s("ABCx"));
        assert_eq!(call(stuff, &[s("ABC"), n(2), n(-1), s("x")]), s("Ax"));
        assert_eq!(call(rat, &[s("a"), s("banana")]), Value::int_put(6));
        assert_eq!(call(rat, &[s("an"), s("banana"), n(4)]), Value::int_put(2));
        assert_eq!(call(rat, &[s(""), s("banana")]), Value::int_put(0));
    }
}
