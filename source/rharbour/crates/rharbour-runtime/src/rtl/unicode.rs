//! UTF-8 strings (`src/rtl/cdpapihb.c`, `strutf8.c` of Harbour) and the
//! functions that work with bytes (`hb_B*()`) and characters (`hb_U*()`)
//! whatever the code page is (`chruni.c`, `padx.c`). The code pages of
//! rHarbour have one byte for a character, so both kinds count the same.

use super::cdp::is_utf8;
use super::hb::find_page;
use crate::codepage::Codepage;
use crate::error::RtError;
use crate::value::Value;
use crate::{Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("HB_STRISUTF8", hb_strisutf8),
    ("HB_UTF8CHR", hb_utf8chr),
    ("HB_UTF8ASC", hb_utf8asc),
    ("HB_UTF8AT", hb_utf8at),
    ("HB_UTF8RAT", hb_utf8rat),
    ("HB_UTF8SUBSTR", hb_utf8substr),
    ("HB_UTF8LEFT", hb_utf8left),
    ("HB_UTF8RIGHT", hb_utf8right),
    ("HB_UTF8PEEK", hb_utf8peek),
    ("HB_UTF8POKE", hb_utf8poke),
    ("HB_UTF8STUFF", hb_utf8stuff),
    ("HB_UTF8LEN", hb_utf8len),
    ("HB_UTF8STRTRAN", super::string::strtran),
    ("HB_UCHAR", hb_uchar),
    ("HB_UCODE", hb_ucode),
    ("HB_UPEEK", hb_upeek),
    ("HB_UPOKE", hb_upoke),
    ("HB_BCHAR", hb_bchar),
    ("HB_BCODE", hb_bcode),
    ("HB_BPEEK", hb_bpeek),
    ("HB_BPOKE", hb_bpoke),
    ("HB_ULEN", hb_ulen),
    ("HB_BLEN", hb_blen),
    ("HB_USUBSTR", hb_usubstr),
    ("HB_BSUBSTR", hb_bsubstr),
    ("HB_ULEFT", hb_uleft),
    ("HB_BLEFT", hb_bleft),
    ("HB_URIGHT", hb_bright),
    ("HB_BRIGHT", hb_bright),
    ("HB_UAT", hb_uat),
    ("HB_BAT", hb_bat),
    ("HB_BRAT", hb_brat),
    ("HB_USTUFF", hb_bstuff),
    ("HB_BSTUFF", hb_bstuff),
    ("HB_UPADL", super::string::padl),
    ("HB_UPADR", super::string::padr),
    ("HB_UPADC", super::string::padc),
    ("HB_BPADL", super::string::padl),
    ("HB_BPADR", super::string::padr),
    ("HB_BPADC", super::string::padc),
    ("HB_CDPINFO", hb_cdpinfo),
    ("HB_CDPISUTF8", hb_cdpisutf8),
    ("HB_CDPCHARMAX", hb_cdpcharmax),
    ("HB_CDPISCHARIDX", hb_cdpischaridx),
    ("ANSITOWIDE", ansitowide),
    ("WIDETOANSI", widetoansi),
];

fn text(args: &[Value], index: usize) -> Option<&[u8]> {
    match args.get(index) {
        Some(Value::String(text, _)) => Some(text),
        _ => None,
    }
}

/// A numeric argument (`HB_ISNUM()`).
fn number(args: &[Value], index: usize) -> Option<i64> {
    args.get(index)
        .filter(|v| v.is_numeric())
        .and_then(Value::as_f64)
        .map(|n| n as i64)
}

fn int(n: usize) -> Value {
    Value::int_put(n as i64)
}

// ----- UTF-8 ---------------------------------------------------------------

const REPLACEMENT: u32 = 0xfffd;

/// The first character of UTF-8 text and its length in bytes; a damaged
/// one is U+FFFD.
fn first_char(text: &[u8]) -> (u32, usize) {
    let lead = text[0];
    let (extra, least) = match lead {
        0..=0x7f => return (u32::from(lead), 1),
        0xc0..=0xdf => (1, 0x80),
        0xe0..=0xef => (2, 0x800),
        0xf0..=0xf7 => (3, 0x1_0000),
        0xf8..=0xfb => (4, 0x20_0000),
        0xfc..=0xfd => (5, 0x400_0000),
        _ => return (REPLACEMENT, 1),
    };
    let mut code = u32::from(lead) & (0x3f >> extra);
    let mut len = 1;
    while len <= extra && text.get(len).is_some_and(|c| c & 0xc0 == 0x80) {
        code = code << 6 | u32::from(text[len] & 0x3f);
        len += 1;
    }
    if len > extra && code >= least {
        return (code, len);
    }
    // Skip what cannot begin another character.
    let mut missing = extra + 1 - len;
    while missing > 0 && text.get(len).is_some_and(|c| !matches!(c, 0..=0x7f | 0xc2..=0xf4)) {
        len += 1;
        missing -= 1;
    }
    (REPLACEMENT, len)
}

/// Characters of UTF-8 text with the places where they start.
fn chars(text: &[u8]) -> impl Iterator<Item = (usize, u32)> + '_ {
    let mut at = 0;
    std::iter::from_fn(move || {
        let rest = text.get(at..).filter(|r| !r.is_empty())?;
        let (code, len) = first_char(rest);
        let start = at;
        at += len;
        Some((start, code))
    })
}

/// The byte where character `n` (from 0) starts, the length of the text
/// past its end.
fn offset(text: &[u8], n: usize) -> usize {
    chars(text).nth(n).map_or(text.len(), |(at, _)| at)
}

fn encode(code: i64) -> Vec<u8> {
    let c = u32::try_from(code)
        .ok()
        .and_then(char::from_u32)
        .unwrap_or(char::REPLACEMENT_CHARACTER);
    c.to_string().into_bytes()
}

fn error(name: &str, args: &[Value]) -> RtError {
    RtError::arg(3012, name, args)
}

/// hb_StrIsUTF8( cText ): whether the text has characters outside ASCII
/// and all are valid UTF-8.
fn hb_strisutf8(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let text = text(args, 0).unwrap_or(b"");
    Ok(Value::Logical(
        !text.is_ascii() && std::str::from_utf8(text).is_ok(),
    ))
}

/// hb_UTF8Chr( nCode ): a character as UTF-8.
fn hb_utf8chr(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match number(args, 0) {
        Some(code) => Ok(Value::string(encode(code))),
        None => Err(error("HB_UTF8CHR", args)),
    }
}

/// hb_UTF8Asc( cText ): the code of the first character, 0 for "".
fn hb_utf8asc(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match text(args, 0) {
        Some(b"") => Ok(Value::int_put(0)),
        Some(text) => Ok(Value::int_put(i64::from(first_char(text).0))),
        None => Err(error("HB_UTF8ASC", args)),
    }
}

/// The first or the last place of `needle` among characters `start` to
/// `end` of the text, 0 when it is not there.
fn find(needle: &[u8], hay: &[u8], start: i64, end: i64, last: bool) -> usize {
    let needle: Vec<u32> = chars(needle).map(|(_, c)| c).collect();
    let hay: Vec<u32> = chars(hay).map(|(_, c)| c).collect();
    // Negative numbers are large ones, as in the C source.
    let from = usize::try_from(start).map_or(hay.len(), |n| n.max(1) - 1);
    let to = usize::try_from(end).map_or(hay.len(), |n| n.min(hay.len()));
    if needle.is_empty() || from >= to {
        return 0;
    }
    let mut windows = hay[from..to].windows(needle.len());
    let found = if last {
        windows.rposition(|w| w == needle)
    } else {
        windows.position(|w| w == needle)
    };
    found.map_or(0, |i| from + i + 1)
}

fn utf8_find(name: &str, args: &[Value], last: bool) -> Result<Value, RtError> {
    let (Some(needle), Some(hay)) = (text(args, 0), text(args, 1)) else {
        return Err(error(name, args));
    };
    let start = number(args, 2).unwrap_or(1);
    let end = number(args, 3).unwrap_or(hay.len() as i64);
    Ok(int(find(needle, hay, start, end, last)))
}

/// hb_UTF8At( cSub, cText, [nFrom], [nTo] ), hb_UTF8RAt(): the first and
/// the last place of the text, counted in characters.
fn hb_utf8at(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    utf8_find("HB_UTF8AT", args, false)
}

fn hb_utf8rat(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    utf8_find("HB_UTF8RAT", args, true)
}

/// `count` characters from character `from` (from 0).
fn utf8_part(text: &[u8], from: usize, count: usize) -> Value {
    let start = offset(text, from);
    let rest = &text[start..];
    Value::string(&rest[..offset(rest, count)])
}

/// hb_UTF8SubStr( cText, [nStart], [nCount] ): counted in characters; a
/// negative start counts from the end.
fn hb_utf8substr(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let source = text(args, 0);
    let numeric = |i: usize| args.len() <= i || number(args, i).is_some();
    let (Some(source), true, true) = (source, numeric(1), numeric(2)) else {
        return Err(error("HB_UTF8SUBSTR", args));
    };
    let mut from = number(args, 1).unwrap_or(0);
    if from < 0 {
        from = (from + chars(source).count() as i64).max(0);
    } else if from > 0 {
        from -= 1;
    }
    let count = number(args, 2).unwrap_or(source.len() as i64).max(0);
    Ok(utf8_part(source, from as usize, count as usize))
}

/// hb_UTF8Left( cText, nCount ), hb_UTF8Right( cText, nCount ).
fn hb_utf8left(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match (text(args, 0), number(args, 1)) {
        (Some(text), Some(count)) => Ok(utf8_part(text, 0, count.max(0) as usize)),
        _ => Err(error("HB_UTF8LEFT", args)),
    }
}

fn hb_utf8right(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match (text(args, 0), number(args, 1)) {
        (Some(text), Some(count)) => {
            let from = chars(text).count().saturating_sub(count.max(0) as usize);
            Ok(Value::string(&text[offset(text, from)..]))
        }
        _ => Err(error("HB_UTF8RIGHT", args)),
    }
}

/// hb_UTF8Peek( cText, nPos ): the code of a character, 0 past the end.
fn hb_utf8peek(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match (text(args, 0), number(args, 1)) {
        (Some(text), Some(n)) => {
            let code = usize::try_from(n - 1)
                .ok()
                .and_then(|n| chars(text).nth(n))
                .map_or(0, |(_, code)| code);
            Ok(Value::int_put(i64::from(code)))
        }
        _ => Err(error("HB_UTF8PEEK", args)),
    }
}

/// hb_UTF8Poke( [@]cText, nPos, nCode ): the text with one character
/// replaced; a variable passed by reference changes too.
fn hb_utf8poke(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(source), Some(n), Some(code)) = (text(args, 0), number(args, 1), number(args, 2))
    else {
        return Err(error("HB_UTF8POKE", args));
    };
    let place = usize::try_from(n - 1)
        .ok()
        .and_then(|n| chars(source).nth(n));
    let Some((at, _)) = place else {
        return Ok(args[0].clone());
    };
    let (_, len) = first_char(&source[at..]);
    let out = Value::string([&source[..at], &encode(code), &source[at + len..]].concat());
    ctx.set_ref(0, out.clone());
    Ok(out)
}

/// hb_UTF8Stuff( cText, nPos, nDelete, cInsert ).
fn hb_utf8stuff(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(source), Some(at), Some(delete), Some(insert)) = (
        text(args, 0),
        number(args, 1),
        number(args, 2),
        text(args, 3),
    ) else {
        return Err(error("HB_UTF8STUFF", args));
    };
    let place = |text: &[u8], n: i64| {
        // A negative number is a large one, as in the C source.
        offset(text, usize::try_from(n).unwrap_or(usize::MAX))
    };
    let at = if at == 0 { 0 } else { place(source, at - 1) };
    let rest = &source[at..];
    let end = place(rest, delete);
    Ok(Value::string(
        [&source[..at], insert, &rest[end..]].concat(),
    ))
}

/// hb_UTF8Len( cText ): the number of characters.
fn hb_utf8len(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match text(args, 0) {
        Some(text) => Ok(int(chars(text).count())),
        None => Err(error("HB_UTF8LEN", args)),
    }
}

// ----- characters of the code page and bytes -------------------------------

fn char_error(name: &str, args: &[Value]) -> RtError {
    RtError::arg(1111, name, args)
}

/// hb_UChar( nCode ): the character of a Unicode code in the code page, ""
/// when it does not have it.
fn hb_uchar(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match number(args, 0) {
        Some(code) => {
            let byte = ctx.settings.codepage.from_unicode(u32::from(code as u16));
            Ok(Value::string(byte.as_slice()))
        }
        None => Err(char_error("HB_UCHAR", args)),
    }
}

/// The byte of a Unicode code, `?` for a character the page does not have.
fn page_byte(ctx: &Ctx<'_>, code: i64) -> u8 {
    let code = u32::from(code as u16);
    ctx.settings.codepage.from_unicode(code).unwrap_or(b'?')
}

/// hb_UCode( cText ): the Unicode code of the first character.
fn hb_ucode(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match text(args, 0) {
        Some(text) => Ok(unicode_of(ctx, text.first().copied())),
        None => Err(char_error("HB_UCODE", args)),
    }
}

fn unicode_of(ctx: &Ctx<'_>, byte: Option<u8>) -> Value {
    let page = ctx.settings.codepage;
    Value::int_put(byte.map_or(0, |b| i64::from(page.to_unicode(b))))
}

fn byte_at(args: &[Value], name: &str) -> Result<Option<u8>, RtError> {
    match (text(args, 0), number(args, 1)) {
        (Some(text), Some(n)) => Ok(usize::try_from(n - 1)
            .ok()
            .and_then(|n| text.get(n))
            .copied()),
        _ => Err(char_error(name, args)),
    }
}

/// hb_UPeek( cText, nPos ): the Unicode code of a character.
fn hb_upeek(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let byte = byte_at(args, "HB_UPEEK")?;
    Ok(unicode_of(ctx, byte))
}

/// hb_BPeek( cText, nPos ): the value of a byte, 0 past the end.
fn hb_bpeek(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let byte = byte_at(args, "HB_BPEEK")?;
    Ok(Value::int_put(i64::from(byte.unwrap_or(0))))
}

/// hb_BChar( nCode ): one byte.
fn hb_bchar(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match number(args, 0) {
        Some(code) => Ok(Value::string([code as u8])),
        None => Err(char_error("HB_BCHAR", args)),
    }
}

/// hb_BCode( cText ): the value of the first byte, 0 for "".
fn hb_bcode(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match text(args, 0) {
        Some(text) => Ok(Value::int_put(text.first().map_or(0, |&b| i64::from(b)))),
        None => Err(char_error("HB_BCODE", args)),
    }
}

fn poke(ctx: &mut Ctx<'_>, args: &[Value], name: &str, byte: Option<u8>) -> Result<Value, RtError> {
    let (Some(source), Some(n), Some(byte)) = (text(args, 0), number(args, 1), byte) else {
        return Err(char_error(name, args));
    };
    let mut out = source.to_vec();
    if let Some(place) = usize::try_from(n - 1).ok().and_then(|n| out.get_mut(n)) {
        *place = byte;
    }
    let out = Value::string(out);
    ctx.set_ref(0, out.clone());
    Ok(out)
}

/// hb_UPoke( [@]cText, nPos, nCode ), hb_BPoke( [@]cText, nPos, nByte ):
/// the text with one character replaced; a variable passed by reference
/// changes too.
fn hb_upoke(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let byte = number(args, 2).map(|code| page_byte(ctx, code));
    poke(ctx, args, "HB_UPOKE", byte)
}

fn hb_bpoke(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    poke(ctx, args, "HB_BPOKE", number(args, 2).map(|n| n as u8))
}

fn len(args: &[Value], name: &str) -> Result<Value, RtError> {
    match text(args, 0) {
        Some(text) => Ok(int(text.len())),
        None => Err(char_error(name, args)),
    }
}

/// hb_ULen( cText ), hb_BLen( cText ).
fn hb_ulen(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    len(args, "HB_ULEN")
}

fn hb_blen(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    len(args, "HB_BLEN")
}

fn substr(args: &[Value], name: &str) -> Result<Value, RtError> {
    let (Some(text), Some(from)) = (text(args, 0), number(args, 1)) else {
        return Err(RtError::arg(1110, name, args));
    };
    let count = match (args.len(), number(args, 2)) {
        (..=2, _) => text.len(),
        (_, Some(n)) => n.max(0) as usize,
        _ => return Err(RtError::arg(1110, name, args)),
    };
    let from = if from < 0 {
        (from + text.len() as i64).max(0) as usize
    } else {
        (from.max(1) as usize - 1).min(text.len())
    };
    let rest = &text[from..];
    Ok(Value::string(&rest[..count.min(rest.len())]))
}

/// hb_USubStr( cText, nStart, [nCount] ), hb_BSubStr().
fn hb_usubstr(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    substr(args, "HB_USUBSTR")
}

fn hb_bsubstr(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    substr(args, "HB_BSUBSTR")
}

fn left(args: &[Value], name: &str) -> Result<Value, RtError> {
    match (text(args, 0), number(args, 1)) {
        (Some(text), Some(n)) => Ok(Value::string(&text[..text.len().min(n.max(0) as usize)])),
        _ => Err(RtError::arg(1124, name, args)),
    }
}

/// hb_ULeft( cText, nCount ), hb_BLeft().
fn hb_uleft(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    left(args, "HB_ULEFT")
}

fn hb_bleft(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    left(args, "HB_BLEFT")
}

/// hb_URight( cText, nCount ), hb_BRight(): "" for wrong arguments.
fn hb_bright(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let text = text(args, 0).unwrap_or(b"");
    let count = number(args, 1).unwrap_or(0).max(0) as usize;
    Ok(Value::string(&text[text.len().saturating_sub(count)..]))
}

/// The part of the text that arguments 3 and 4 select; negative numbers
/// are large ones, as in the C source.
fn range(args: &[Value], text_len: usize) -> Option<(usize, usize)> {
    let clip = |n: i64| usize::try_from(n).map_or(text_len, |n| n.min(text_len));
    let from = clip(number(args, 2).map_or(0, |n| if n > 0 { n - 1 } else { n }));
    let to = number(args, 3).map_or(text_len, clip);
    (from < to).then_some((from, to))
}

fn at(args: &[Value], name: &str) -> Result<Value, RtError> {
    let (Some(sub), Some(hay)) = (text(args, 0), text(args, 1)) else {
        return Err(RtError::arg(1108, name, args));
    };
    let place = range(args, hay.len()).and_then(|(from, to)| {
        let place = if sub.is_empty() {
            None
        } else {
            hay[from..to].windows(sub.len()).position(|w| w == sub)
        };
        place.map(|i| from + i + 1)
    });
    Ok(int(place.unwrap_or(0)))
}

/// hb_UAt( cSub, cText, [nFrom], [nTo] ), hb_BAt().
fn hb_uat(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    at(args, "HB_UAT")
}

fn hb_bat(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    at(args, "HB_BAT")
}

/// hb_BRAt( cSub, cText, [nFrom], [nTo] ): the last place, 0 for wrong
/// arguments.
fn hb_brat(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(sub), Some(hay)) = (text(args, 0), text(args, 1)) else {
        return Ok(Value::int_put(0));
    };
    let from = (number(args, 2).unwrap_or(1).max(1) - 1) as usize;
    let to = number(args, 3).map_or(hay.len(), |n| (n.max(0) as usize).min(hay.len()));
    let place = (!sub.is_empty() && from < to).then_some((from, to));
    Ok(int(place
        .and_then(|(from, to)| {
            let last = hay[from..to].windows(sub.len()).rposition(|w| w == sub)?;
            Some(from + last + 1)
        })
        .unwrap_or(0)))
}

/// hb_BStuff( cText, nPos, nDelete, cInsert ), hb_UStuff(): "" for wrong
/// arguments.
fn hb_bstuff(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(source), Some(at), Some(delete), Some(insert)) = (
        text(args, 0),
        number(args, 1),
        number(args, 2),
        text(args, 3),
    ) else {
        return Ok(Value::string(""));
    };
    let clip = |n: i64, max: usize| usize::try_from(n).map_or(max, |n| n.min(max));
    let at = if at == 0 { 0 } else { clip(at - 1, source.len()) };
    let rest = &source[at..];
    let delete = clip(delete, rest.len());
    Ok(Value::string(
        [&source[..at], insert, &rest[delete..]].concat(),
    ))
}

// ----- code pages ----------------------------------------------------------

/// The code page of the first argument, the current one without it.
fn page(ctx: &Ctx<'_>, args: &[Value]) -> Option<&'static Codepage> {
    match text(args, 0) {
        Some(id) => find_page(id),
        None => Some(ctx.settings.codepage),
    }
}

/// hb_cdpInfo( [cId] ): the character set of a code page, "" for an
/// unknown one. Harbour gives a longer description.
fn hb_cdpinfo(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if is_utf8(args, 0) {
        return Ok(Value::string("UTF-8"));
    }
    Ok(Value::string(page(ctx, args).map_or("", |p| p.unicode.id)))
}

/// hb_cdpIsUTF8( [cId] ).
fn hb_cdpisutf8(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(is_utf8(args, 0)))
}

/// hb_cdpCharMax( [cId] ): the greatest code of a character.
fn hb_cdpcharmax(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::int_put(if is_utf8(args, 0) { 0xffff } else { 0xff }))
}

/// hb_cdpIsCharIdx( [cId], [lNew] ): whether strings are indexed by
/// characters of more bytes; no code page of rHarbour is.
fn hb_cdpischaridx(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(false))
}

/// AnsiToWide( cText ): the text of the current code page as UTF-16.
fn ansitowide(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let page = ctx.settings.codepage;
    let out: Vec<u8> = text(args, 0)
        .unwrap_or(b"")
        .iter()
        .flat_map(|&b| page.to_unicode(b).to_le_bytes())
        .collect();
    Ok(Value::string(out))
}

/// WideToAnsi( cWide ): back to the current code page, up to a zero
/// character; NIL for another type.
fn widetoansi(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(wide) = text(args, 0) else {
        return Ok(Value::Nil);
    };
    let units = wide
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&u| u != 0);
    let out: Vec<u8> = char::decode_utf16(units)
        .map(|c| {
            let code = c.map_or(REPLACEMENT, u32::from);
            ctx.settings.codepage.from_unicode(code).unwrap_or(b'?')
        })
        .collect();
    Ok(Value::string(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damaged_text() {
        let codes = |t: &[u8]| chars(t).map(|(_, c)| c).collect::<Vec<_>>();
        assert_eq!(codes("aé€😀".as_bytes()), [97, 0xe9, 0x20ac, 0x1f600]);
        assert_eq!(codes(b"\x80a"), [REPLACEMENT, 97]);
        assert_eq!(codes(b"\xe2\x82a"), [REPLACEMENT, 97]);
        assert_eq!(codes(b"\xc0\x80b"), [REPLACEMENT, 98]);
        assert_eq!(codes(b"\xf0"), [REPLACEMENT]);
    }

    #[test]
    fn places() {
        assert_eq!(find("é".as_bytes(), "aébé".as_bytes(), 1, 9, false), 2);
        assert_eq!(find("é".as_bytes(), "aébé".as_bytes(), 1, 9, true), 4);
        assert_eq!(find("é".as_bytes(), "aébé".as_bytes(), 3, 3, false), 0);
    }
}
