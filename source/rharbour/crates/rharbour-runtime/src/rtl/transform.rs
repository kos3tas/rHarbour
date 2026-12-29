//! Transform( xValue, cPicture ) (`source/rtl/transfrm.c`). The port keeps
//! the quirks of the reference, including the odd results of unusual
//! pictures; comments name them where they are not obvious.

use crate::date;
use crate::error::RtError;
use crate::numfmt::{self, Num};
use crate::value::Value;
use crate::{Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[("TRANSFORM", transform)];

/// Picture function flags (`PF_*`).
const LEFT: u16 = 0x0001; // @B
const CREDIT: u16 = 0x0002; // @C
const DEBIT: u16 = 0x0004; // @X
const PADL: u16 = 0x0008; // @L, @0
const PARNEG: u16 = 0x0010; // @(
const REMAIN: u16 = 0x0020; // @R
const UPPER: u16 = 0x0040; // @!
const DATE: u16 = 0x0080; // @D
const BRITISH: u16 = 0x0100; // @E, also exchanges . and ,
const EMPTY: u16 = 0x0200; // @Z
const NUMDATE: u16 = 0x0400; // with @D: a dot is a separator
const WIDTH: u16 = 0x0800; // @S
const PARNEGWOS: u16 = 0x1000; // @)
const NUMBERS: u16 = 0x2000; // @9

fn is_digit(b: u8) -> bool {
    b.is_ascii_digit()
}

/// The function part of a picture: flags, the @S width and the template
/// that follows.
fn parse_functions(picture: &[u8]) -> (u16, usize, &[u8]) {
    let mut flags = 0;
    let mut width = 0usize;
    if picture.first() != Some(&b'@') {
        return (0, 0, picture);
    }
    let mut i = 1;
    let mut done = false;
    while i < picture.len() && !done {
        match picture[i].to_ascii_uppercase() {
            b'9' => {
                let rest = &picture[i..];
                if rest.len() == 1 || rest.contains(&b' ') || rest.contains(&b'\t') {
                    flags |= NUMBERS;
                } else {
                    // A template starting right after the @.
                    break;
                }
            }
            b'\t' | b' ' => done = true,
            b'!' => flags |= UPPER,
            b'(' => flags |= PARNEG,
            b')' => flags |= PARNEGWOS,
            b'L' | b'0' => flags |= PADL,
            b'B' => flags |= LEFT,
            b'C' => flags |= CREDIT,
            b'D' => flags |= DATE | NUMDATE,
            b'E' => flags |= BRITISH,
            b'R' => flags |= REMAIN,
            b'S' => {
                flags |= WIDTH;
                width = 0;
                while i + 1 < picture.len() && is_digit(picture[i + 1]) {
                    i += 1;
                    width = width
                        .saturating_mul(10)
                        .saturating_add(usize::from(picture[i] - b'0'));
                }
            }
            b'X' => flags |= DEBIT,
            b'Z' => flags |= EMPTY,
            _ => {}
        }
        i += 1;
    }
    (flags, width, &picture[i..])
}

pub(super) fn transform(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let value = args.first().cloned().unwrap_or(Value::Nil);
    let error = || {
        let mut err_args = vec![value.clone()];
        err_args.extend(args.get(1).cloned());
        if err_args.len() < 2 {
            err_args.push(Value::Nil);
        }
        RtError::arg(1122, "TRANSFORM", &err_args)
    };
    let picture = match args.get(1) {
        Some(Value::String(p, _)) if !p.is_empty() => p.clone(),
        Some(Value::String(..)) | Some(Value::Nil) | None => {
            return plain(ctx, &value).ok_or_else(error);
        }
        Some(_) => return Err(error()),
    };
    let (mut flags, width_s, template) = parse_functions(&picture);
    let (result, negative) = match &value {
        Value::String(text, _) => (string_picture(ctx, text, &picture, flags, template), false),
        Value::Date(julian) => (date_picture(ctx, *julian, flags), false),
        // A timestamp: the date as a date picture, then ` hh:mm:ss.ccc`.
        Value::Timestamp { julian, millis } => {
            let mut text = date_picture(ctx, *julian, flags);
            let t = date::time_str(*millis);
            text.push(b' ');
            text.extend_from_slice(&[t[0], t[1], b':', t[2], t[3], b':', t[4], t[5]]);
            text.extend_from_slice(&t[6..10]);
            (text, false)
        }
        Value::Int { .. } | Value::Double { .. } => {
            numeric_picture(ctx, &value, &mut flags, template)
        }
        Value::Logical(v) => (logical_picture(*v, flags, template), false),
        _ => return Err(error()),
    };
    let mut result = result;
    let len = result.len();
    if flags & LEFT != 0 {
        // Trim left and pad with spaces; a leading "(" of @( stays.
        let keep = usize::from(flags & PARNEG != 0 && negative && flags & PARNEGWOS == 0);
        let mut first = keep;
        while first < len && result[first] == b' ' {
            first += 1;
        }
        if first < len {
            result.copy_within(first..len, keep);
            let from = len - first + keep;
            for b in &mut result[from..] {
                *b = b' ';
            }
        }
    }
    if flags & EMPTY != 0 {
        result.iter_mut().for_each(|b| *b = b' ');
    }
    if flags & WIDTH != 0 && width_s > 0 && result.len() > width_s {
        result.truncate(width_s);
    }
    Ok(Value::string(result))
}

/// Transform() with an empty or NIL picture.
fn plain(ctx: &Ctx<'_>, value: &Value) -> Option<Value> {
    Some(match value {
        Value::String(..) => value.clone(),
        Value::Date(julian) => Value::string(date::format(
            &date::to_dtos(*julian),
            &ctx.settings.date_format,
        )),
        Value::Timestamp { .. } => Value::string(value.to_display_bytes(ctx.settings)),
        Value::Int { .. } | Value::Double { .. } => {
            let (num, width, decimals) = value.num()?;
            let fixed = ctx.settings.fixed.then_some(ctx.settings.decimals);
            Value::string(numfmt::item_str(num, width, decimals, fixed, None, None))
        }
        Value::Logical(v) => Value::string(if *v { "T" } else { "F" }),
        _ => return None,
    })
}

/// The date format as a template of `9`s, `X`s or other placeholders.
fn date_template(placeholder: u8, format: &[u8]) -> Vec<u8> {
    date::format(&[placeholder; 8], format)
}

fn string_picture(
    ctx: &Ctx<'_>,
    text: &[u8],
    picture: &[u8],
    flags: u16,
    template: &[u8],
) -> Vec<u8> {
    let page = ctx.settings.codepage;
    let upper = |b: u8| page.to_upper(b);
    let mut template = template.to_vec();
    let dated = flags & DATE != 0 || (flags & BRITISH != 0 && flags & REMAIN != 0);
    // @9 works only without another template.
    if flags & NUMBERS != 0 && template.is_empty() && flags & (DATE | BRITISH) == 0 {
        template = vec![b'9'; text.len()];
    }
    if dated {
        template = date_template(b'X', &ctx.settings.date_format);
    }
    // CA-Clipper's special case of "@E" with short strings.
    if flags & BRITISH != 0 && text.len() <= 3 {
        let pic = picture.to_ascii_uppercase();
        if matches!(&pic[..], b"@E" | b"@E ." | b"@E ,") {
            match text {
                [_, _, _] => return vec![0, 0, b'/'],
                b".." => return vec![0, 0],
                b"." => return vec![0],
                _ => {}
            }
        }
    }
    let mut result = Vec::with_capacity(text.len() + template.len());
    let mut pos = 0;
    let mut any_template = false;
    let mut rest = template.len();
    if !template.is_empty() {
        let mut p = 0;
        while rest > 0 {
            let c = template[p];
            if pos < text.len() {
                match c {
                    b'!' => {
                        result.push(upper(text[pos]));
                        pos += 1;
                        any_template = true;
                    }
                    b'#' | b'9' | b'a' | b'A' | b'l' | b'L' | b'n' | b'N' | b'x' | b'X' => {
                        let b = text[pos];
                        result.push(if flags & UPPER != 0 { upper(b) } else { b });
                        pos += 1;
                        any_template = true;
                    }
                    b'y' | b'Y' => {
                        let yes = matches!(text[pos], b't' | b'T' | b'y' | b'Y');
                        result.push(if yes { b'Y' } else { b'N' });
                        pos += 1;
                        any_template = true;
                    }
                    _ => {
                        result.push(c);
                        if flags & REMAIN == 0 {
                            pos += 1;
                        }
                    }
                }
            } else if flags & REMAIN == 0 {
                break;
            } else {
                result.push(match c {
                    b'!' | b'#' | b'9' | b'a' | b'A' | b'l' | b'L' | b'n' | b'N' | b'x' | b'X'
                    | b'y' | b'Y' => b' ',
                    _ => c,
                });
            }
            p += 1;
            rest -= 1;
        }
        if flags & REMAIN != 0 && !any_template {
            // The reference copies from the start of the string here, not
            // from the current position.
            let count = text.len().saturating_sub(pos);
            for &b in &text[..count] {
                result.push(if flags & UPPER != 0 { upper(b) } else { b });
            }
        }
    } else {
        let mut found = false;
        for &b in text {
            if flags & BRITISH != 0 {
                match b {
                    b',' => result.push(b'.'),
                    b'.' => {
                        if !found && !result.is_empty() {
                            result.push(b',');
                            found = true;
                        }
                    }
                    _ => result.push(if flags & UPPER != 0 { upper(b) } else { b }),
                }
            } else {
                result.push(if flags & UPPER != 0 { upper(b) } else { b });
            }
        }
    }
    if flags & REMAIN != 0 {
        result.resize(result.len() + rest, b' ');
    }
    if dated && flags & BRITISH != 0 && result.len() >= 5 {
        // Day and month change places.
        result.swap(0, 3);
        result.swap(1, 4);
    }
    result
}

/// The @E variant of a date format: day and month change places.
fn british_format(format: &[u8], century: bool) -> &'static [u8] {
    let long: &[(&[u8], &[u8])] = &[
        (b"mm/dd/yyyy", b"DD/MM/YYYY"),
        (b"yyyy.mm.dd", b"YYYY.DD.MM"),
        (b"dd/mm/yyyy", b"MM/DD/YYYY"),
        (b"dd.mm.yyyy", b"MM.DD.YYYY"),
        (b"dd-mm-yyyy", b"MM-DD-YYYY"),
        (b"yyyy/mm/dd", b"YYYY/DD/MM"),
        (b"mm-dd-yyyy", b"DD-MM-YYYY"),
    ];
    let short: &[(&[u8], &[u8])] = &[
        (b"mm/dd/yy", b"DD/MM/YY"),
        (b"yy.mm.dd", b"YY.DD.MM"),
        (b"dd/mm/yy", b"MM/DD/YY"),
        (b"dd.mm.yy", b"MM.DD.YY"),
        (b"dd-mm-yy", b"MM-DD-YY"),
        (b"yy/mm/dd", b"YY/DD/MM"),
        (b"mm-dd-yy", b"DD-MM-YY"),
    ];
    let (table, default): (_, &'static [u8]) = if century {
        (long, b"DD/MM/YYYY")
    } else {
        (short, b"DD/MM/YY")
    };
    table
        .iter()
        .find(|(from, _)| *from == format)
        .map_or(default, |(_, to)| to)
}

fn date_picture(ctx: &Ctx<'_>, julian: i32, flags: u16) -> Vec<u8> {
    let settings = &ctx.settings;
    let format: Vec<u8> = if flags & BRITISH != 0 {
        british_format(&settings.date_format, settings.century).to_vec()
    } else {
        settings.date_format.clone()
    };
    let mut result = date::format(&date::to_dtos(julian), &format);
    if flags & REMAIN != 0 {
        // @R inserts the separators of the date format once more, in a
        // buffer of 13 characters.
        let layout: &[u8] = if flags & BRITISH != 0 {
            if settings.century {
                b"DD/MM/YYYY"
            } else {
                b"DD/MM/YY"
            }
        } else {
            &settings.date_format
        };
        let template = date_template(b'9', layout);
        for (n, &c) in template.iter().enumerate() {
            if c != b'9' {
                let at = n.min(result.len());
                result.insert(at, c);
            }
        }
        result.truncate(13);
    }
    result
}

/// Number with a picture. Returns the text and whether the value counts
/// as negative for @( and @B (the reference reads the double value, which
/// stays 0 for integers beyond 32 bits).
fn numeric_picture(
    ctx: &Ctx<'_>,
    value: &Value,
    flags: &mut u16,
    template: &[u8],
) -> (Vec<u8>, bool) {
    let (num, orig_width, orig_dec) = value.num().expect("numeric");
    let (orig_width, orig_dec) = (i64::from(orig_width), i64::from(orig_dec));
    // A "long" item in xHarbour: an integer beyond 32 bits.
    let long = match num {
        Num::Int(v) if i32::try_from(v).is_err() => Some(v),
        _ => None,
    };
    let d_value = if long.is_some() {
        0.0
    } else {
        value.as_f64().expect("numeric")
    };
    let mut template = template.to_vec();
    if *flags & NUMBERS != 0 && template.is_empty() && *flags & (DATE | BRITISH) == 0 {
        let size = (orig_width + orig_dec + i64::from(orig_dec != 0)).max(0) as usize;
        template = vec![b'9'; size];
        if orig_dec != 0 {
            let dot = size - orig_dec as usize - 1;
            template[dot] = b'.';
        }
    }
    if *flags & DATE != 0 {
        template = date_template(b'9', &ctx.settings.date_format);
    }
    let is_digit_place = |c: u8| matches!(c, b'9' | b'#' | b'$' | b'*');
    let mut width: i64 = 0;
    let mut found = false;
    let mut i = 0;
    while i < template.len() && !found {
        if template[i] == b'.' {
            found = true;
        } else if is_digit_place(template[i]) {
            width += 1;
        }
        i += 1;
    }
    let mut dec: i64 = 0;
    if found {
        width += 1;
        let mut true_dec = false;
        for &c in &template[i..] {
            if is_digit_place(c) {
                true_dec = true;
                width += 1;
                dec += 1;
            }
        }
        if !true_dec {
            width += 1;
            dec += 1;
        }
    }
    let negative_abs = *flags & (DEBIT | PARNEG | PARNEGWOS) != 0;
    let (d_push, ll_push) = match long {
        Some(v) if negative_abs && v < 0 => (0.0, v.wrapping_neg()),
        Some(v) => (0.0, v),
        None if negative_abs && d_value < 0.0 => (-d_value, 0),
        None => (d_value, 0),
    };
    if (d_push != 0.0 || ll_push != 0) && *flags & EMPTY != 0 {
        *flags &= !EMPTY;
    }
    if width == 0 {
        width = orig_width;
        dec = orig_dec;
    }
    let mut width2 = 0;
    let mut adjust = false;
    if dec > 0 && width - dec == 1 && !template.is_empty() {
        width2 = width;
        width += 1;
        adjust = true;
    }
    let mut text = match long {
        // The reference formats the original value here, sign included.
        Some(v) => numfmt::item_str(Num::Int(v), 0, 0, None, Some(width), Some(dec)),
        None => {
            let w = width
                + if !template.is_empty() || dec == 0 {
                    0
                } else {
                    dec + 1
                };
            numfmt::item_str(Num::Double(d_push), 0, 0, None, Some(w), Some(dec))
        }
    };
    if adjust && width2 > 0 {
        let from = 1.min(text.len());
        let to = (1 + width2 as usize).min(text.len());
        text = text[from..to].to_vec();
    }
    let at = |text: &[u8], i: usize| text.get(i).copied().unwrap_or(0);
    let mut count = usize::from(adjust && width2 > 0);
    if *flags & PADL != 0 {
        let mut i = 0;
        while i < text.len() && text[i] == b' ' && (i as i64) < width {
            text[i] = b'0';
            i += 1;
        }
    }
    let mut result: Vec<u8>;
    if !template.is_empty() {
        result = vec![0; template.len()];
        let mut init = false;
        for (i, &c) in template.iter().enumerate() {
            if !init && is_digit_place(c) {
                init = true;
            }
            result[i] = if c == b'9' || c == b'#' {
                if (count as i64) < width {
                    count += 1;
                    at(&text, count - 1)
                } else {
                    b' '
                }
            } else if c == b'.' && init {
                count += 1;
                if *flags & BRITISH != 0 {
                    b','
                } else if *flags & NUMDATE != 0 {
                    c
                } else {
                    at(&text, count - 1)
                }
            } else if c == b'$' || c == b'*' {
                count += 1;
                if at(&text, count - 1) == b' ' {
                    c
                } else {
                    at(&text, count - 1)
                }
            } else if c == b',' && init {
                if count > 0 && is_digit(at(&text, count - 1)) {
                    if *flags & BRITISH != 0 {
                        b'.'
                    } else {
                        b','
                    }
                } else {
                    let mut place = if i > 0 && result[i - 1] == b'*' {
                        b'*'
                    } else {
                        b' '
                    };
                    if i > 0 && result[i - 1] == b'-' {
                        result[i - 1] = b' ';
                        place = b'-';
                    }
                    place
                }
            } else {
                c
            };
        }
    } else {
        result = text.clone();
        if *flags & BRITISH != 0 {
            for b in &mut result {
                if *b == b'.' {
                    *b = b',';
                }
            }
        }
    }
    let pic = |i: usize| template.get(i).copied().unwrap_or(0);
    let negative = d_value < 0.0;
    if *flags & PARNEG != 0 && negative && *flags & PARNEGWOS == 0 {
        let len = result.len();
        let mut dollar = false;
        let mut c = 0;
        while c < len {
            let r = result[c];
            if is_digit(r) && r != b'0' && (c == 0 || !is_digit(pic(c))) {
                // Overflow: the digits become stars.
                for b in &mut result[c + 1..len] {
                    if is_digit(*b) {
                        *b = b'*';
                    }
                }
                break;
            } else if !is_digit(r) || (r == b'0' && !is_digit(pic(c))) {
                dollar = pic(c) == b'$';
                break;
            }
            c += 1;
        }
        if dollar && len >= 2 {
            result[0] = b'$';
            result[1] = b'(';
        } else if len >= 1 {
            result[0] = b'(';
        }
        result.push(b')');
    }
    if *flags & PARNEGWOS != 0 && negative {
        let len = result.len();
        let mut c = 0;
        while c < len {
            let r = result[c];
            if is_digit(r) && r != b'0' && (c == 0 || !is_digit(pic(c))) {
                for b in &mut result[c + 1..len] {
                    if is_digit(*b) {
                        *b = b'*';
                    }
                }
                break;
            } else if !is_digit(r) || (r == b'0' && !is_digit(pic(c))) {
                // The bracket goes right before the first non-space.
                if let Some(k) = (c..len).find(|&k| result[k] != b' ') {
                    if k > 0 {
                        result[k - 1] = b'(';
                    } else if pic(k) != b'$' {
                        result[0] = b'(';
                    } else {
                        result[0] = b'$';
                        if let Some(u) = (k + 1..len).find(|&u| result[u] != b' ') {
                            result[u - 1] = b'(';
                        }
                    }
                }
                break;
            }
            c += 1;
        }
        result.push(b')');
    }
    if *flags & CREDIT != 0 && d_value > 0.0 {
        result.extend_from_slice(b" CR");
    }
    if *flags & DEBIT != 0 && negative {
        result.extend_from_slice(b" DB");
    }
    (result, negative)
}

fn logical_picture(value: bool, flags: u16, template: &[u8]) -> Vec<u8> {
    let mut result = Vec::new();
    let mut done = false;
    let mut p = 0;
    loop {
        let (c, last) = match template.get(p) {
            Some(&c) => (c, false),
            None if !done => (b'L', true),
            None => break,
        };
        result.push(match c {
            b'y' | b'Y' if !done => {
                done = true;
                if value {
                    b'Y'
                } else {
                    b'N'
                }
            }
            b'#' | b'l' | b'L' if !done => {
                done = true;
                if value {
                    b'T'
                } else {
                    b'F'
                }
            }
            b'y' | b'Y' | b'#' | b'l' | b'L' => b' ',
            other => other,
        });
        p += 1;
        if last || flags & REMAIN == 0 {
            break;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Heap, Settings};

    fn t(value: Value, picture: &str) -> String {
        let mut settings = Settings::default();
        let mut heap = Heap::new();
        let mut out = Vec::new();
        let result = transform(
            &mut Ctx {
                settings: &mut settings,
                heap: &mut heap,
                out: &mut out,
                refs: &[],
                files: &mut crate::fs::Files::default(),
                gt: &mut crate::gt::Gt::default(),
            },
            &[value, Value::string(picture)],
        )
        .unwrap();
        let Value::String(s, _) = result else {
            panic!("{result:?}")
        };
        String::from_utf8_lossy(&s).into_owned()
    }

    #[test]
    fn numbers() {
        let n = |v: f64, d: u16| Value::double(v, d);
        assert_eq!(t(n(1234.5, 2), "9,999.99"), "1,234.50");
        assert_eq!(t(n(1234.5, 2), "@E 9,999.99"), "1.234,50");
        assert_eq!(t(Value::int_const(42), "99999"), "   42");
        assert_eq!(t(Value::int_const(42), "@L 99999"), "00042");
        assert_eq!(t(n(-5.5, 1), "@( 999.9"), "( 5.5)");
        assert_eq!(t(n(-5.5, 1), "@) 999.9"), " (5.5)");
        assert_eq!(t(Value::int_const(0), "@Z 999"), "   ");
        assert_eq!(t(Value::int_const(12), "@C 999"), " 12 CR");
        assert_eq!(t(Value::int_const(-12), "@X 999"), " 12 DB");
        assert_eq!(t(Value::int_const(123456), "999"), "***");
        assert_eq!(t(n(12.5, 1), "$$$9.99"), "$$12.50");
        assert_eq!(t(n(0.5, 2), ".99"), ".50");
        assert_eq!(t(Value::int_const(7), "@B 999"), "7  ");
    }

    #[test]
    fn strings_and_logicals() {
        assert_eq!(t(Value::string("abc"), "@!"), "ABC");
        assert_eq!(t(Value::string("abcdef"), "!!-XX"), "AB-de");
        assert_eq!(t(Value::string("1234"), "@R 99-99"), "12-34");
        assert_eq!(t(Value::string("abcdef"), "@S3"), "abc");
        assert_eq!(t(Value::Logical(true), "Y"), "Y");
        assert_eq!(t(Value::Logical(false), "L"), "F");
        assert_eq!(t(Value::Logical(true), "@R [Y]"), "[Y]");
    }
}
