//! String and number functions that Harbour and xHarbour add to Clipper
//! (`strxor.c`, `strrepl.c`, `hbstrfmt.c`, `strc.c`, `ati.c`, `rat.c`,
//! `val.c`, `hbntos.c`, `hbascii.c`, `hbbyte.c`; `is.c` of xHarbour).

use super::hb::{int, text};
use super::math::parse_number;
use crate::codepage::Codepage;
use crate::error::RtError;
use crate::numfmt;
use crate::value::Value;
use crate::{Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("HB_STRXOR", hb_strxor),
    ("HB_STRCLEAR", hb_strclear),
    ("HB_STRSHRINK", hb_strshrink),
    ("HB_STRREPLACE", hb_strreplace),
    ("HB_STRFORMAT", hb_strformat),
    ("HB_STRDECODESCAPE", hb_strdecodescape),
    ("HB_STRCDECODE", hb_strcdecode),
    ("ATI", ati),
    ("HB_ATI", hb_ati),
    ("HB_RAT", hb_rat),
    ("HB_VAL", hb_val),
    ("HB_NTOC", hb_ntoc),
    ("HB_ASCIIUPPER", hb_asciiupper),
    ("HB_ASCIILOWER", hb_asciilower),
    ("HB_ASCIIISALPHA", |_, args| first_is(args, |b| b.is_ascii_alphabetic())),
    ("HB_ASCIIISUPPER", |_, args| first_is(args, |b| b.is_ascii_uppercase())),
    ("HB_ASCIIISLOWER", |_, args| first_is(args, |b| b.is_ascii_lowercase())),
    ("HB_ASCIIISDIGIT", |_, args| first_is(args, |b| b.is_ascii_digit())),
    ("ISASCII", |_, args| first_is(args, |b| b.is_ascii())),
    ("ISCNTRL", |_, args| first_is(args, |b| b.is_ascii_control())),
    ("ISGRAPH", |_, args| first_is(args, |b| b.is_ascii_graphic())),
    ("ISPRINT", |_, args| first_is(args, |b| b == b' ' || b.is_ascii_graphic())),
    ("ISPUNCT", |_, args| first_is(args, |b| b.is_ascii_punctuation())),
    ("ISXDIGIT", |_, args| first_is(args, |b| b.is_ascii_hexdigit())),
    ("ISNULL", isnull),
    ("HB_BYTESWAPI", |_, args| byte_swap(args, "HB_BYTESWAPI", |n| (n as i16).swap_bytes().into())),
    ("HB_BYTESWAPW", |_, args| byte_swap(args, "HB_BYTESWAPW", |n| (n as u16).swap_bytes().into())),
    ("HB_BYTESWAPL", |_, args| byte_swap(args, "HB_BYTESWAPL", |n| (n as i32).swap_bytes().into())),
    ("HB_BYTESWAPU", |_, args| byte_swap(args, "HB_BYTESWAPU", |n| (n as u32).swap_bytes().into())),
    ("HB_BYTESWAPLL", |_, args| byte_swap(args, "HB_BYTESWAPLL", i64::swap_bytes)),
];

type Result<T> = std::result::Result<T, RtError>;

fn number(args: &[Value], index: usize) -> Option<i64> {
    args.get(index).filter(|a| a.is_numeric()).and_then(Value::as_f64).map(|n| n as i64)
}

fn string(bytes: impl Into<Vec<u8>>) -> Result<Value> {
    Ok(Value::string(bytes.into()))
}

// ----- characters ----------------------------------------------------------

/// A test of the first character; `Chr( 0 )` stands for the one of an empty
/// string, .F. for another type.
fn first_is(args: &[Value], test: fn(u8) -> bool) -> Result<Value> {
    Ok(Value::Logical(text(args, 0).is_some_and(|s| test(s.first().copied().unwrap_or(0)))))
}

fn hb_asciiupper(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    match text(args, 0) {
        Some(s) => string(s.to_ascii_uppercase()),
        None => Err(RtError::arg(1102, "HB_ASCIIUPPER", args)),
    }
}

fn hb_asciilower(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    match text(args, 0) {
        Some(s) => string(s.to_ascii_lowercase()),
        None => Err(RtError::arg(1103, "HB_ASCIILOWER", args)),
    }
}

/// IsNull( [xValue] ): whether the value is missing. (The empty values that
/// SQL drivers of xHarbour mark as null do not exist here.)
fn isnull(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    Ok(Value::Logical(args.is_empty()))
}

/// `hb_ByteSwap*()`: the bytes of an integer in the opposite order.
fn byte_swap(args: &[Value], name: &'static str, swap: fn(i64) -> i64) -> Result<Value> {
    match number(args, 0) {
        Some(n) => Ok(int(swap(n))),
        None => Err(RtError::arg(1089, name, args)),
    }
}

// ----- whole strings -------------------------------------------------------

/// hb_StrXor( cText, cKey | nByte ): every byte changed by the key, which
/// repeats.
fn hb_strxor(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let key = match args.get(1) {
        Some(Value::String(key, _)) => key.to_vec(),
        Some(v) if v.is_numeric() => vec![number(args, 1).unwrap_or(0) as u8],
        _ => return Err(RtError::arg(3012, "HB_STRXOR", args)),
    };
    let Some(s) = text(args, 0) else {
        return Err(RtError::arg(3012, "HB_STRXOR", args));
    };
    if key.is_empty() {
        return string(s);
    }
    string(s.iter().zip(key.iter().cycle()).map(|(b, k)| b ^ k).collect::<Vec<_>>())
}

/// hb_StrClear( @cText ): the string filled with `Chr( 0 )`.
fn hb_strclear(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let by_ref = matches!(ctx.refs.first(), Some(Value::Ref(_)));
    match text(args, 0) {
        Some(s) if by_ref => {
            ctx.set_ref(0, Value::string(vec![0; s.len()]));
            Ok(Value::Logical(true))
        }
        _ => Ok(Value::Logical(false)),
    }
}

/// hb_StrShrink( cText, [nCount] ): the text without the last characters.
fn hb_strshrink(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let s = text(args, 0).unwrap_or(b"");
    let count = number(args, 1).unwrap_or(1).max(0) as usize;
    string(&s[..s.len().saturating_sub(count)])
}

/// hb_StrReplace( cText, cFrom | aFrom | hPairs, [cTo | aTo] ): replaces
/// characters (a string) or texts (an array, the keys of a hash) in one
/// pass; the first one that fits wins, one without a counterpart is left
/// out.
fn hb_strreplace(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let to_text = |v: &Value| if let Value::String(s, _) = v { s.to_vec() } else { Vec::new() };
    let bad = || RtError::arg(3012, "HB_STRREPLACE", args);
    let source = text(args, 0).ok_or_else(bad)?;
    let bytes = |s: &[u8]| s.iter().map(|&b| vec![b]).collect::<Vec<_>>();
    let (from, to): (Vec<Vec<u8>>, Vec<Vec<u8>>) = match (args.get(1), args.get(2)) {
        (Some(Value::Hash(h)), None | Some(Value::Nil)) => {
            let h = ctx.heap.hash(*h);
            (h.keys().iter().map(to_text).collect(), h.values().iter().map(to_text).collect())
        }
        (Some(from @ (Value::String(..) | Value::Array(_))), to) => {
            let list = |v: &Value| match v {
                Value::String(s, _) => bytes(s),
                Value::Array(a) => ctx.heap.items(*a).iter().map(to_text).collect(),
                _ => Vec::new(),
            };
            (list(from), to.map(list).unwrap_or_default())
        }
        _ => return Err(bad()),
    };
    // Which entries begin with each byte, so that a long text is not
    // compared with the whole list at every place.
    let mut starts: Vec<Vec<usize>> = vec![Vec::new(); 256];
    for (i, f) in from.iter().enumerate() {
        if let Some(&b) = f.first() {
            starts[usize::from(b)].push(i);
        }
    }
    let mut out = Vec::with_capacity(source.len());
    let mut i = 0;
    while i < source.len() {
        match starts[usize::from(source[i])].iter().find(|&&n| source[i..].starts_with(&from[n])) {
            Some(&n) => {
                out.extend_from_slice(to.get(n).map_or(&b""[..], Vec::as_slice));
                i += from[n].len();
            }
            None => {
                out.push(source[i]);
                i += 1;
            }
        }
    }
    string(out)
}

// ----- hb_StrFormat() ------------------------------------------------------

/// The flags, width and precision of one `%` specification.
#[derive(Default)]
struct Spec {
    left: bool,
    plus: bool,
    space: bool,
    zero: bool,
    width: usize,
    decimals: Option<usize>,
}

impl Spec {
    /// A number with its sign in the given width.
    fn number(&self, negative: bool, digits: &[u8], zero: bool) -> Vec<u8> {
        let sign: &[u8] = match (negative, self.plus, self.space) {
            (true, ..) => b"-",
            (_, true, _) => b"+",
            (.., true) => b" ",
            _ => b"",
        };
        let fill = self.width.saturating_sub(sign.len() + digits.len());
        if self.left {
            [sign, digits, &vec![b' '; fill]].concat()
        } else if zero {
            [sign, &vec![b'0'; fill], digits].concat()
        } else {
            [&vec![b' '; fill], sign, digits].concat()
        }
    }

    fn padded(&self, text: &[u8]) -> Vec<u8> {
        let fill = vec![b' '; self.width.saturating_sub(text.len())];
        if self.left {
            [text, &fill].concat()
        } else {
            [&fill, text].concat()
        }
    }

    fn convert(&self, kind: u8, value: Option<&Value>) -> Vec<u8> {
        match kind {
            b'c' => self.padded(&[value.and_then(Value::as_f64).map_or(0, |n| n as i64 as u8)]),
            b's' => {
                let s = match value {
                    Some(Value::String(s, _)) => &s[..],
                    _ => b"",
                };
                self.padded(&s[..s.len().min(self.decimals.unwrap_or(usize::MAX))])
            }
            b'f' => self.fraction(value),
            _ => self.integer(kind, value),
        }
    }

    fn integer(&self, kind: u8, value: Option<&Value>) -> Vec<u8> {
        let text = match value {
            Some(Value::Logical(true)) => b"1".to_vec(),
            Some(v) if v.is_numeric() && kind == b'd' => number_text(v, 25, 0),
            Some(v) if v.is_numeric() => {
                let n = match v {
                    Value::Int { value, .. } => *value,
                    v => v.as_f64().unwrap_or(0.0) as i64,
                };
                (if kind == b'x' { format!("{n:x}") } else { format!("{n:X}") }).into_bytes()
            }
            _ => b"0".to_vec(),
        };
        let digits = text.strip_prefix(b"-").unwrap_or(&text);
        let mut full = vec![b'0'; self.decimals.unwrap_or(0).saturating_sub(digits.len())];
        full.extend_from_slice(digits);
        self.number(digits.len() < text.len(), &full, self.zero && self.decimals.is_none())
    }

    fn fraction(&self, value: Option<&Value>) -> Vec<u8> {
        let text = match value.filter(|v| v.is_numeric()) {
            Some(v) => {
                let own = v.num().map_or(0, |(_, _, d)| usize::from(d));
                number_text(v, 255, self.decimals.unwrap_or(own).min(253) as i64)
            }
            None => b"0".to_vec(),
        };
        let digits = text.strip_prefix(b"-").unwrap_or(&text);
        self.number(digits.len() < text.len(), digits, self.zero)
    }
}

/// `Str()` of a number without the spaces before it.
fn number_text(value: &Value, width: i64, decimals: i64) -> Vec<u8> {
    let Some((num, w, d)) = value.num() else {
        return b"0".to_vec();
    };
    let text = numfmt::item_str(num, w, d, None, Some(width), Some(decimals).filter(|&d| d != 0));
    text.trim_ascii_start().to_vec()
}

/// hb_StrFormat( cFormat, xValue... ): `%[n$][flags][width][.decimals]` and
/// one of `c d x X f s`; a specification it does not know stays as it is.
fn hb_strformat(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let Some(format) = text(args, 0) else {
        return Err(RtError::arg(1099, "HB_STRFORMAT", args));
    };
    string(format_text(format, &args[1..]))
}

/// The digits at `at`, which moves behind them.
fn digits(format: &[u8], at: &mut usize) -> Option<usize> {
    let start = *at;
    let mut n = 0usize;
    while let Some(d) = format.get(*at).filter(|b| b.is_ascii_digit()) {
        n = n.saturating_mul(10).saturating_add(usize::from(d - b'0'));
        *at += 1;
    }
    // A longer line than this is a mistake in the format.
    (*at > start).then_some(n.min(1 << 24))
}

fn format_text(format: &[u8], values: &[Value]) -> Vec<u8> {
    let mut out = Vec::with_capacity(format.len() + 16);
    let mut next = 0;
    let mut i = 0;
    while i < format.len() {
        if format[i] != b'%' {
            out.push(format[i]);
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        if format.get(i) == Some(&b'%') {
            out.push(b'%');
            i += 1;
            continue;
        }
        let mut position = None;
        let mut at = i;
        if let Some(n @ 1..) = digits(format, &mut at) {
            if format.get(at) == Some(&b'$') {
                position = Some(n);
                i = at + 1;
            }
        }
        let mut spec = Spec::default();
        while let Some(&flag) = format.get(i) {
            match flag {
                b'-' => spec.left = true,
                b'+' => spec.plus = true,
                b' ' => spec.space = true,
                b'0' => spec.zero = true,
                _ => break,
            }
            i += 1;
        }
        spec.width = digits(format, &mut i).unwrap_or(0);
        if format.get(i) == Some(&b'.') {
            i += 1;
            spec.decimals = Some(digits(format, &mut i).unwrap_or(0));
        }
        match format.get(i) {
            Some(&kind) if b"cdxXfs".contains(&kind) => {
                let n = position.unwrap_or_else(|| {
                    next += 1;
                    next
                });
                out.extend(spec.convert(kind, values.get(n - 1)));
                i += 1;
            }
            _ => out.extend_from_slice(&format[start..i]),
        }
    }
    out
}

// ----- escape sequences ----------------------------------------------------

/// `hb_strRemEscSeq()`: the escape sequences of C replaced.
fn unescape(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        let b = text[i];
        i += 1;
        if b != b'\\' {
            out.push(b);
            continue;
        }
        let Some(&code) = text.get(i) else {
            break;
        };
        i += 1;
        out.push(match code {
            b'r' => b'\r',
            b'n' => b'\n',
            b't' => b'\t',
            b'b' => 8,
            b'f' => 12,
            b'v' => 11,
            b'a' => 7,
            b'0'..=b'7' => {
                let mut n = code - b'0';
                for _ in 0..2 {
                    let Some(d @ b'0'..=b'7') = text.get(i) else {
                        break;
                    };
                    n = n << 3 | (d - b'0');
                    i += 1;
                }
                n
            }
            b'x' => {
                let mut n = 0u8;
                while let Some(d) = text.get(i).and_then(|&b| (b as char).to_digit(16)) {
                    n = n << 4 | d as u8;
                    i += 1;
                }
                n
            }
            other => other,
        });
    }
    out
}

/// hb_StrDecodEscape( cText ).
fn hb_strdecodescape(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    match text(args, 0) {
        Some(s) => string(unescape(s)),
        None => Err(RtError::arg(1099, "HB_STRDECODESCAPE", args)),
    }
}

/// hb_StrCDecode( cText, [@lContinue] ): the strings of a C source (`"a"
/// "b\n"`) as one; NIL when there is something else. An open quote is
/// allowed only with lContinue passed by reference, which tells about it
/// and lets the next call go on inside of the string.
fn hb_strcdecode(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let Some(source) = text(args, 0) else {
        return Err(RtError::arg(1099, "HB_STRCDECODE", args));
    };
    let mut inside = matches!(args.get(1), Some(Value::Logical(true)));
    if source.is_empty() {
        return Ok(if inside { args[0].clone() } else { Value::Nil });
    }
    let mut rest = source;
    let mut out = Vec::new();
    while !rest.is_empty() {
        if !inside {
            rest = rest.trim_ascii_start();
            match rest.split_first() {
                Some((b'"', tail)) => rest = tail,
                Some(_) => return Ok(Value::Nil),
                None => break,
            }
        }
        let mut end = 0;
        while end < rest.len() && rest[end] != b'"' {
            end += if rest[end] == b'\\' { 2 } else { 1 };
        }
        let end = end.min(rest.len());
        out.extend(unescape(&rest[..end]));
        inside = end == rest.len();
        rest = rest.get(end + 1..).unwrap_or(b"");
    }
    let by_ref = matches!(ctx.refs.get(1), Some(Value::Ref(_)));
    if inside && !by_ref {
        return Ok(Value::Nil);
    }
    ctx.set_ref(1, Value::Logical(inside));
    string(out)
}

// ----- search --------------------------------------------------------------

/// Position from 0 of `find` in `text` without regard to case.
fn find_no_case(page: &Codepage, find: &[u8], text: &[u8]) -> Option<usize> {
    if find.is_empty() {
        return None;
    }
    let upper = |s: &[u8]| s.iter().map(|&b| page.to_upper(b)).collect::<Vec<_>>();
    let (find, text) = (upper(find), upper(text));
    text.windows(find.len()).position(|w| w == find)
}

/// AtI( cFind, cText, [nStart], [nEnd] ) of xHarbour: a negative position
/// counts from the end.
fn ati(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let (Some(find), Some(s)) = (text(args, 0), text(args, 1)) else {
        return Err(RtError::arg(1108, "AT", &super::param_errors(args, 2)));
    };
    let len = s.len() as i64;
    let start = match number(args, 2) {
        Some(n) if n < 0 => (n + len).max(0),
        Some(n) => (n - 1).max(0),
        None => 0,
    };
    let end = match number(args, 3) {
        Some(n) if n < 0 => n + len + 1,
        Some(n) => n.min(len),
        None => len,
    };
    if start >= end {
        return Ok(int(0));
    }
    let found = find_no_case(ctx.settings.codepage, find, &s[start as usize..end as usize]);
    Ok(int(found.map_or(0, |p| p as i64 + start + 1)))
}

/// hb_AtI( cFind, cText, [nStart], [nEnd] ) of Harbour.
fn hb_ati(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let (Some(find), Some(s)) = (text(args, 0), text(args, 1)) else {
        return Err(RtError::arg(1108, "HB_ATI", args));
    };
    let start = (number(args, 2).unwrap_or(1) - 1).max(0) as usize;
    let end = number(args, 3).map_or(s.len(), |n| s.len().min(n.max(0) as usize));
    let found = s
        .get(start..end)
        .and_then(|part| find_no_case(ctx.settings.codepage, find, part))
        .map_or(0, |p| p + start + 1);
    Ok(int(found as i64))
}

/// hb_RAt( cFind, cText, [nStart], [nEnd] ): the last occurrence inside of
/// the range.
fn hb_rat(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let find = text(args, 0).unwrap_or(b"");
    let s = text(args, 1).unwrap_or(b"");
    let start = (number(args, 2).unwrap_or(1) - 1).max(0) as usize;
    let end = number(args, 3).map_or(s.len(), |n| s.len().min(n.max(0) as usize));
    let found = match s.get(start..end) {
        Some(part) if !find.is_empty() => part.windows(find.len()).rposition(|w| w == find),
        _ => None,
    };
    Ok(int(found.map_or(0, |p| (p + start + 1) as i64)))
}

// ----- numbers -------------------------------------------------------------

/// hb_Val( cText, [nLen] ): Val() with the length of the text, or nLen, as
/// the length of the number.
fn hb_val(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let Some(s) = text(args, 0) else {
        return Err(RtError::arg(1098, "HB_VAL", args));
    };
    let parsed = parse_number(s);
    let mut len = number(args, 1).unwrap_or(s.len() as i64);
    if parsed.int.is_none() && parsed.decimals > 0 {
        len -= i64::from(parsed.decimals) + 1;
    }
    let mut width = i64::from(parsed.width);
    if len > width {
        width = len;
    } else if len > 0 {
        let spaces = s.iter().take_while(|&&b| b == b' ').count() as i64;
        width = (width - spaces).max(len);
    }
    let width = width.clamp(0, 255) as i32;
    Ok(match parsed.int {
        Some(value) => Value::int_len(value, width),
        None => Value::double_len(parsed.double, width, parsed.decimals, ctx.settings.decimals),
    })
}

/// hb_ntoc( nNumber, [nDecimals] ): all digits of a number, without spaces
/// and zeros at the end.
fn hb_ntoc(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    match args.first() {
        Some(Value::Int { value, .. }) => string(value.to_string()),
        Some(v) if v.is_numeric() => {
            let max = number(args, 1).filter(|&d| d >= 0).map_or(usize::MAX, |d| d as usize);
            string(double_text(v.as_f64().unwrap_or(0.0), max))
        }
        _ => string(""),
    }
}

/// The number with at most 16 significant digits and `max` decimals;
/// without decimals it is cut, not rounded, as Harbour does.
fn double_text(value: f64, max: usize) -> String {
    let rounded: f64 = format!("{value:.15e}").parse().unwrap_or(value);
    let text = rounded.to_string();
    let text = match text.find('.') {
        Some(dot) if text.len() - dot - 1 > max => {
            if max == 0 {
                text[..dot].to_string()
            } else {
                let text = format!("{rounded:.max$}");
                text.trim_end_matches('0').trim_end_matches('.').to_string()
            }
        }
        _ => text,
    };
    if text == "-0" { "0".to_string() } else { text }
}

#[cfg(test)]
mod tests {
    use super::{double_text, format_text, unescape};
    use crate::value::Value;

    #[test]
    fn formats() {
        let run = |format: &str, values: &[Value]| String::from_utf8(format_text(format.as_bytes(), values)).unwrap();
        assert_eq!(run("%2$s-%1$s %5s|%-4s|%.2s%%", &["a", "b"].map(Value::string)), "b-a     a|b   |%");
        assert_eq!(run("%+05d %x %.3d %z", &[42, 255, -7].map(Value::int_put)), "+0042 ff -007 %z");
        assert_eq!(run("%08.2f|%f", &[Value::double(-1.255, 3), Value::int_put(3)]), "-0001.26|3");
    }

    #[test]
    fn escapes() {
        assert_eq!(unescape(br"a\n\101\x41\q\"), b"a\nAAq");
    }

    #[test]
    fn shortest_numbers() {
        assert_eq!(double_text(0.1 + 0.2, 99), "0.3");
        assert_eq!(double_text(-1.50, 99), "-1.5");
        assert_eq!(double_text(2.678, 1), "2.7");
        assert_eq!(double_text(100.0, 99), "100");
    }
}
