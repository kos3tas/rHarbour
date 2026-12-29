//! Date and time functions of Harbour (`src/rtl/dateshb.c`, `datec.c`,
//! `dates.c`, `src/common/hbdate.c`) and the small time functions that
//! Harbour and xHarbour share (`ampm.c`, `samples.c`, `seconds.c`).

use super::dates::{date_parts, timestamp_arg, DAYS};
use crate::clock;
use crate::date::{self, MILLIS_PER_DAY};
use crate::error::RtError;
use crate::value::Value;
use crate::{Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("HB_DATE", hb_date),
    ("HB_DATETIME", hb_datetime),
    ("HB_CTOD", hb_ctod),
    ("HB_DTOC", hb_dtoc),
    ("HB_CDAY", hb_cday),
    ("HB_WEEK", hb_week),
    ("HB_DTOT", hb_dtot),
    ("HB_TTOD", hb_ttod),
    ("HB_TTOC", hb_ttoc),
    ("HB_CTOT", hb_ctot),
    ("HB_TTOS", hb_ttos),
    ("HB_STOT", hb_stot),
    ("HB_TSTOSTR", hb_tstostr),
    ("HB_STRTOTS", hb_strtots),
    ("HB_HOUR", hb_hour),
    ("HB_MINUTE", hb_minute),
    ("HB_SEC", hb_sec),
    ("HB_TTON", hb_tton),
    ("HB_TTOMSEC", hb_ttomsec),
    ("HB_TTOSEC", hb_ttosec),
    ("HB_TTOMIN", hb_ttomin),
    ("HB_TTOHOUR", hb_ttohour),
    ("HB_NTOT", hb_ntot),
    ("HB_NTOMSEC", hb_ntomsec),
    ("HB_NTOSEC", hb_ntosec),
    ("HB_NTOMIN", hb_ntomin),
    ("HB_NTOHOUR", hb_ntohour),
    ("HB_SECTOT", hb_sectot),
    ("HB_MSECTOT", hb_msectot),
    ("HB_UTCOFFSET", hb_utcoffset),
    ("HB_TSTOUTC", hb_tstoutc),
    ("HB_UTCTOTS", hb_utctots),
    ("HB_SECONDSCPU", secondscpu),
    ("SECONDSCPU", secondscpu),
    ("HB_CLOCKS2SECS", hb_clocks2secs),
    ("AMPM", ampm),
    ("DAYS", days),
    ("ELAPTIME", elaptime),
    ("TSSECS", tssecs),
    ("TSTRING", tstring),
];

const SECS_PER_DAY: f64 = 86_400.0;

fn text(args: &[Value], index: usize) -> Option<&[u8]> {
    match args.get(index) {
        Some(Value::String(text, _)) => Some(text),
        _ => None,
    }
}

fn number(args: &[Value], index: usize) -> i64 {
    args.get(index)
        .and_then(Value::param_num)
        .map_or(0, |n| n as i64)
}

fn numeric_arg(args: &[Value], name: &str) -> Result<f64, RtError> {
    args.first()
        .filter(|v| v.is_numeric())
        .and_then(Value::as_f64)
        .ok_or_else(|| RtError::arg(3012, name, args))
}

/// `hb_timeStampUnpackDT()`: days with a fraction to a timestamp, rounded
/// to milliseconds.
pub(super) fn unpack(days: f64) -> Value {
    let millis = (days * MILLIS_PER_DAY as f64 + 0.5) as i64;
    Value::Timestamp {
        julian: (millis / MILLIS_PER_DAY) as i32,
        millis: (millis % MILLIS_PER_DAY) as i32,
    }
}

fn pack(julian: i32, millis: i32) -> f64 {
    f64::from(julian) + f64::from(millis) / MILLIS_PER_DAY as f64
}

/// hb_Date( [nYear, nMonth, nDay] ): today or the date of the parts.
fn hb_date(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Date(if args.is_empty() {
        date::today()
    } else {
        date::encode(number(args, 0), number(args, 1), number(args, 2))
    }))
}

/// hb_DateTime( [nYear, nMonth, nDay, nHour, nMinute, nSecond, nMSec] ).
fn hb_datetime(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    super::dates::datetime(ctx, args)
}

/// hb_CToD( cDate, [cDateFormat] ), error 1119.
fn hb_ctod(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(source) = text(args, 0) else {
        return Err(RtError::arg(1119, "HB_CTOD", args));
    };
    let format = text(args, 1).unwrap_or(&ctx.settings.date_format);
    Ok(Value::Date(date::ctod(source, format, ctx.settings.epoch)))
}

/// hb_DToC( dDate, [cDateFormat] ), error 1118.
fn hb_dtoc(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (julian, _) = timestamp_arg(args, 1118, "HB_DTOC")?;
    let format = text(args, 1).unwrap_or(&ctx.settings.date_format);
    Ok(Value::string(date::format(&date::to_dtos(julian), format)))
}

/// hb_CDay( nDay ), error 1117: the name of a day of the week, 1 is
/// Sunday.
fn hb_cday(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if !args.first().is_some_and(Value::is_numeric) {
        return Err(RtError::arg(1117, "HB_CDAY", args));
    }
    let name = usize::try_from(number(args, 0) - 1)
        .ok()
        .and_then(|i| DAYS.get(i));
    Ok(Value::string(name.map_or("", |n| n)))
}

/// Year, week and day of the week (1 is Monday) of ISO 8601; zeros for
/// the empty date.
fn iso_week(julian: i32) -> (i32, i32, i32) {
    // 0001-01-01 is the first day hb_dateDecWeek() takes.
    if julian < 1_721_060 {
        return (0, 0, 0);
    }
    let day = julian % 7 + 1;
    let thursday = julian + 4 - day;
    let (year, _, _) = date::decode(thursday);
    let week = (thursday - date::encode(i64::from(year), 1, 1)) / 7 + 1;
    (year, week, day)
}

fn from_iso_week(year: i64, week: i64, day: i64) -> i32 {
    if !(1..=53).contains(&week) || !(1..=7).contains(&day) {
        return 0;
    }
    let first = i64::from(date::encode(year, 1, 1));
    (first + (week - 1) * 7 + day - (first + 3) % 7 + 2) as i32
}

/// hb_Week( dDate, [@nYear], [@nDayOfWeek] ), error 3012: the week of ISO
/// 8601.
fn hb_week(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (julian, _) = timestamp_arg(args, 3012, "HB_WEEK")?;
    let (year, week, day) = iso_week(julian);
    ctx.set_ref(1, Value::int_put(i64::from(year)));
    ctx.set_ref(2, Value::int_put(i64::from(day)));
    Ok(Value::int_put(i64::from(week)))
}

/// hb_DToT( dDate, [cTime | nSeconds] ): the date with a time.
fn hb_dtot(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (julian, _) = timestamp_arg(args, 3012, "HB_DTOT")?;
    let millis = match args.get(1) {
        Some(Value::String(time, _)) => parse(time).1,
        Some(v) if v.is_numeric() => (v.as_f64().unwrap_or(0.0) * 1000.0).max(0.0) as i32,
        _ => 0,
    };
    Ok(Value::Timestamp { julian, millis })
}

/// hb_TToD( tValue, [@nSeconds | @cTime], [cTimeFormat] ): the date; the
/// second argument takes the time.
fn hb_ttod(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (julian, millis) = timestamp_arg(args, 3012, "HB_TTOD")?;
    let time = match text(args, 2) {
        Some(b"") => Value::string(format_time(millis, &ctx.settings.time_format)),
        Some(format) => Value::string(format_time(millis, format)),
        None => Value::double(f64::from(millis) / 1000.0, ctx.settings.decimals),
    };
    ctx.set_ref(1, time);
    Ok(Value::Date(julian))
}

/// hb_TToC( tValue, [cDateFormat], [cTimeFormat] ).
fn hb_ttoc(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (julian, millis) = timestamp_arg(args, 3012, "HB_TTOC")?;
    let date_format = text(args, 1).unwrap_or(&ctx.settings.date_format);
    let time_format = text(args, 2).unwrap_or(&ctx.settings.time_format);
    let mut out = date::format(&date::to_dtos(julian), date_format);
    if !out.is_empty() {
        out.push(b' ');
    }
    out.extend(format_time(millis, time_format));
    Ok(Value::string(out))
}

/// hb_CToT( cValue, [cDateFormat], [cTimeFormat] ).
fn hb_ctot(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(source) = text(args, 0) else {
        return Err(RtError::arg(3012, "HB_CTOT", args));
    };
    let date_format = text(args, 1).unwrap_or(&ctx.settings.date_format);
    let time_format = text(args, 2).unwrap_or(&ctx.settings.time_format);
    let (d, m, y, end) = date_parts(source, date_format, ctx.settings.epoch);
    Ok(Value::Timestamp {
        julian: date::encode(y, m, d),
        millis: read_time(&source[end..], time_format),
    })
}

/// hb_TToS( tValue ): `YYYYMMDDhhmmssccc`, zeros for the empty date.
fn hb_ttos(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (julian, millis) = timestamp_arg(args, 3012, "HB_TTOS")?;
    let (y, m, d) = date::decode(julian);
    let mut out = format!("{y:04}{m:02}{d:02}").into_bytes();
    out.extend(date::time_str(millis).iter().filter(|&&c| c != b'.'));
    Ok(Value::string(out))
}

/// hb_SToT( [cValue] ): reads `YYYYMMDDhhmmssccc`, the end may be left
/// out.
fn hb_stot(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let source = text(args, 0).unwrap_or(b"");
    let digits = source.iter().take_while(|c| c.is_ascii_digit()).count();
    let mut julian = 0;
    let mut time = source;
    if digits >= 8 && (digits == 8 || digits >= 10) {
        julian = date::from_dtos(&source[..8]);
        time = &source[8..];
    }
    // Whole pairs, then one to three digits of the fraction; no time when
    // a pair is not complete.
    let digits = time.iter().take(10).take_while(|c| c.is_ascii_digit()).count();
    let whole = digits % 2 == 0 || digits > 6;
    let time = &time[..if whole { digits } else { 0 }];
    let pair = |i: usize| -> i64 {
        time.get(i..i + 2)
            .map_or(0, |p| i64::from(p[0] - b'0') * 10 + i64::from(p[1] - b'0'))
    };
    let fraction = time.get(6..).unwrap_or(b"");
    let millis = (0..3).fold(0, |n, i| {
        n * 10 + fraction.get(i).map_or(0, |c| i64::from(c - b'0'))
    });
    Ok(Value::Timestamp {
        julian,
        millis: date::time_encode(pair(0), pair(2), pair(4), millis),
    })
}

/// `YYYY-MM-DD hh:mm:ss.ccc`, as `hb_timeStampStr()` writes it.
fn to_iso(julian: i32, millis: i32) -> String {
    let (y, m, d) = date::decode(julian);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}.{:03}",
        millis / 3_600_000,
        millis / 60_000 % 60,
        millis / 1000 % 60,
        millis % 1000
    )
}

/// The same without its empty parts: only the date, only the time, no
/// zero seconds.
pub(super) fn to_iso_short(julian: i32, millis: i32) -> String {
    let full = to_iso(julian, millis);
    match (julian, millis) {
        (0, 0) => "00:00".to_owned(),
        (_, 0) => full[..10].to_owned(),
        _ => {
            let mut short = full.trim_end_matches('0');
            if let Some(whole) = short.strip_suffix('.') {
                short = whole.strip_suffix(":00").unwrap_or(whole);
            }
            short[if julian == 0 { 11 } else { 0 }..].to_owned()
        }
    }
}

/// hb_TSToStr( tValue, [lShort] ): `YYYY-MM-DD hh:mm:ss.ccc`; .T. leaves
/// out the empty parts.
fn hb_tstostr(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (julian, millis) = timestamp_arg(args, 3012, "HB_TSTOSTR")?;
    Ok(Value::string(
        if matches!(args.get(1), Some(Value::Logical(true))) {
            to_iso_short(julian, millis)
        } else {
            to_iso(julian, millis)
        },
    ))
}

/// hb_StrToTS( cValue, [@lUTC] ): reads a date and time in the forms of
/// ISO 8601; the second argument tells whether a time zone was given (the
/// value is then in UTC).
fn hb_strtots(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(source) = text(args, 0) else {
        return Err(RtError::arg(3012, "HB_STRTOTS", args));
    };
    let (julian, millis, utc) = parse(source);
    ctx.set_ref(1, Value::Logical(utc));
    Ok(Value::Timestamp { julian, millis })
}

/// A reader over the bytes of a date or a time; [`Cursor::peek`] gives 0
/// at the end.
struct Cursor<'a> {
    text: &'a [u8],
    at: usize,
}

impl Cursor<'_> {
    fn peek(&self, ahead: usize) -> u8 {
        self.text.get(self.at + ahead).copied().unwrap_or(0)
    }

    fn digit(&self, ahead: usize) -> bool {
        self.peek(ahead).is_ascii_digit()
    }

    fn spaces(&mut self) {
        while self.peek(0).is_ascii_whitespace() {
            self.at += 1;
        }
    }

    /// A number of at most `max` digits.
    fn number(&mut self, max: usize) -> i64 {
        let mut n = 0;
        for _ in 0..max {
            if !self.digit(0) {
                break;
            }
            n = n * 10 + i64::from(self.peek(0) - b'0');
            self.at += 1;
        }
        n
    }

    /// Exactly `count` digits `ahead`, not followed by another one.
    fn fixed(&self, ahead: usize, count: usize) -> Option<i64> {
        let mut n = 0;
        for i in ahead..ahead + count {
            if !self.digit(i) {
                return None;
            }
            n = n * 10 + i64::from(self.peek(i) - b'0');
        }
        Some(n)
    }

    fn word(&self, word: &[u8]) -> bool {
        (0..word.len()).all(|i| self.peek(i).eq_ignore_ascii_case(&word[i]))
    }
}

/// Milliseconds, seconds east of UTC, and whether a zone was given.
type Time = (i64, i64, bool);

/// The milliseconds since midnight of a time text.
pub(super) fn time_millis(text: &[u8]) -> Option<i32> {
    parse_time(text).map(|(millis, _, _)| millis as i32)
}

/// `h[:mm[:ss[.ccc]]]` with `AM`/`PM`, `Z` or `[UTC]±hh[[:]mm]`; an hour
/// alone is not a time.
fn parse_time(text: &[u8]) -> Option<Time> {
    let mut c = Cursor { text, at: 0 };
    c.spaces();
    if !c.digit(0) {
        return None;
    }
    let mut hour = c.number(2);
    let (mut minute, mut second, mut millis) = (0, 0, 0);
    let mut parts = 0;
    if c.peek(0) == b':' && c.digit(1) {
        c.at += 1;
        minute = c.number(2);
        parts += 1;
        if c.peek(0) == b':' && c.digit(1) {
            c.at += 1;
            second = c.number(2);
            if c.peek(0) == b'.' && c.digit(1) {
                c.at += 1;
                for scale in [100, 10, 1] {
                    millis += c.number(1) * scale;
                }
                c.number(6);
            }
        }
    }
    let (mut offset, mut zone) = (0, false);
    if parts > 0 && c.word(b"Z") {
        zone = true;
        c.at += 1;
    } else {
        c.spaces();
        let pm = c.word(b"PM");
        if pm || c.word(b"AM") {
            c.at += 2;
            parts += 1;
            hour = match (hour, pm) {
                (0, _) => return None,
                (12, false) => 0,
                (12, true) => 12,
                (h, true) => h + 12,
                (h, false) => h,
            };
        } else {
            if c.word(b"UTC") && matches!(c.peek(3), b'+' | b'-') {
                c.at += 3;
            }
            if matches!(c.peek(0), b'+' | b'-') && c.digit(1) {
                let sign = if c.peek(0) == b'-' { -1 } else { 1 };
                c.at += 1;
                offset = c.number(2) * 60;
                if c.peek(0) == b':' && c.digit(1) {
                    c.at += 1;
                }
                if (b'0'..=b'5').contains(&c.peek(0)) && c.digit(1) {
                    offset += c.number(2);
                }
                offset *= 60 * sign;
                zone = true;
            }
        }
    }
    c.spaces();
    (c.at == text.len()
        && parts > 0
        && hour < 24
        && minute < 60
        && second < 60
        && offset.abs() <= 43_200)
        .then_some((
            ((hour * 60 + minute) * 60 + second) * 1000 + millis,
            offset,
            zone,
        ))
}

/// A date at the start: `YYYY-MM-DD` (also with `/` or `.`), the week
/// `YYYY-Www-D` or the day of the year `YYYY-DDD`; its julian day and
/// length. `0000-00-00` is the empty date.
fn parse_date(text: &[u8]) -> Option<(i32, usize)> {
    let c = Cursor { text, at: 0 };
    let year = c.fixed(0, 4)?;
    let mark = c.peek(4);
    if !matches!(mark, b'-' | b'/' | b'.') {
        return None;
    }
    if c.peek(7) == mark && !c.digit(10) {
        if let (Some(month), Some(day)) = (c.fixed(5, 2), c.fixed(8, 2)) {
            let julian = date::encode(year, month, day);
            return (julian != 0 || (year, month, day) == (0, 0, 0)).then_some((julian, 10));
        }
    }
    if c.peek(5).eq_ignore_ascii_case(&b'W') && c.peek(8) == mark && !c.digit(10) {
        let julian = from_iso_week(year, c.fixed(6, 2)?, c.fixed(9, 1)?);
        return (julian != 0).then_some((julian, 10));
    }
    if mark == b'-' && !c.digit(8) {
        let day = c.fixed(5, 3)?;
        let first = date::encode(year, 1, 1);
        let julian = first + day as i32 - 1;
        let same_year = i64::from(date::decode(julian).0) == year;
        return (first != 0 && day > 0 && same_year).then_some((julian, 8));
    }
    None
}

/// `hb_timeStampStrGetDTU()`: a date, a time or both, moved to UTC when it
/// has a time zone; zeros for the parts that cannot be read.
fn parse(text: &[u8]) -> (i32, i32, bool) {
    let start = text
        .iter()
        .position(|c| !c.is_ascii_whitespace())
        .unwrap_or(text.len());
    let mut rest = &text[start..];
    let mut julian = 0;
    if rest.len() > 4 && rest[..4].iter().all(u8::is_ascii_digit) && b"-/.".contains(&rest[4]) {
        let Some((day, len)) = parse_date(rest) else {
            return (0, 0, false);
        };
        julian = day;
        rest = &rest[len..];
        if rest.first().is_some_and(|c| b"Tt".contains(c)) {
            if rest.get(1).is_some_and(u8::is_ascii_digit) {
                rest = &rest[1..];
            }
        } else if rest.first().is_some_and(|c| b",;".contains(c)) {
            rest = &rest[1..];
        }
    }
    let Some((mut millis, offset, zone)) = parse_time(rest) else {
        return (julian, 0, false);
    };
    millis -= offset * 1000;
    if millis < 0 {
        millis += MILLIS_PER_DAY;
        julian -= 1;
    } else if millis >= MILLIS_PER_DAY {
        millis -= MILLIS_PER_DAY;
        julian += 1;
    }
    (julian, millis as i32, zone)
}

/// `hb_timeFormat()` of Harbour: `H`, `M`, `S`, `F` (the fraction, up to
/// four digits) and `P` or `PM`; the first 16 characters. `C`, the
/// fraction in xHarbour's SET TIME FORMAT, works as `F`.
fn format_time(millis: i32, format: &[u8]) -> Vec<u8> {
    let format: Vec<u8> = format[..format.len().min(16)]
        .iter()
        .map(u8::to_ascii_uppercase)
        .collect();
    let mut hour = millis / 3_600_000;
    let twelve = format.contains(&b'P');
    let pm = hour >= 12;
    if twelve {
        hour = (hour + 11) % 12 + 1;
    }
    let mut out = Vec::new();
    let mut used = [false; 5];
    let mut i = 0;
    while i < format.len() {
        let c = if format[i] == b'C' { b'F' } else { format[i] };
        let count = format[i..].iter().take_while(|&&x| x == format[i]).count();
        let mut rest = count;
        if let Some(field) = b"HMSFP".iter().position(|&f| f == c) {
            if !std::mem::replace(&mut used[field], true) {
                let two = if count > 2 { 1 } else { count };
                let (value, digits) = match c {
                    b'H' if count == 2 && twelve && hour < 10 => {
                        out.push(b' ');
                        rest -= 1;
                        (hour, 1)
                    }
                    b'H' => (hour, two),
                    b'M' => (millis / 60_000 % 60, two),
                    b'S' => (millis / 1000 % 60, two),
                    b'F' => {
                        let ms = millis % 1000;
                        match count {
                            2 => ((ms + 5) / 10, 2),
                            3 => (ms, 3),
                            4 => (ms * 10, 4),
                            _ => ((ms + 50) / 100, 1),
                        }
                    }
                    _ => {
                        out.push(if pm { b'P' } else { b'A' });
                        rest -= 1;
                        // "PM" is the P and the M after it, "PP" gives M
                        // for the second P.
                        if rest > 0 {
                            out.push(b'M');
                            rest -= 1;
                        }
                        (0, 0)
                    }
                };
                if digits > 0 {
                    let whole = format!("{value:0digits$}").into_bytes();
                    out.extend_from_slice(&whole[whole.len() - digits..]);
                    rest -= digits.min(rest);
                }
            }
        }
        out.extend(std::iter::repeat(format[i]).take(rest));
        i += count;
    }
    out
}

/// `hb_timeUnformat()`: the parts of a time in the order of the format;
/// 0 when one is out of range.
fn read_time(text: &[u8], format: &[u8]) -> i32 {
    let format = &format[..format.len().min(16)];
    let mut c = Cursor { text, at: 0 };
    let mut parts: [Option<i64>; 4] = [None; 4];
    let mut pm = None;
    for &f in &format[..format.len().min(text.len())] {
        if c.at >= text.len() {
            break;
        }
        let field = match f.to_ascii_uppercase() {
            b'H' => 0,
            b'M' => 1,
            b'S' => 2,
            b'F' | b'C' => 3,
            b'P' if pm.is_none() => {
                while c.at < text.len() && !c.digit(0) && !b"PpAa".contains(&c.peek(0)) {
                    c.at += 1;
                }
                pm = match c.peek(0).to_ascii_uppercase() {
                    b'P' => Some(true),
                    b'A' => Some(false),
                    _ => None,
                };
                continue;
            }
            _ => continue,
        };
        if parts[field].is_some() {
            continue;
        }
        while c.at < text.len() && !c.digit(0) {
            c.at += 1;
        }
        let start = c.at;
        let mut n = c.number(9);
        if field == 3 {
            for _ in c.at - start..3 {
                n *= 10;
            }
            for _ in 3..c.at - start {
                n /= 10;
            }
        }
        c.number(usize::MAX);
        parts[field] = Some(n);
    }
    let [mut hour, minute, second, millis] = parts.map(|p| p.unwrap_or(0));
    hour = match (hour, pm) {
        (0, Some(_)) => 24, // out of range, as in Harbour
        (12, Some(false)) => 0,
        (h, Some(true)) if h != 12 => h + 12,
        (h, _) => h,
    };
    date::time_encode(hour, minute, second, millis)
}

/// hb_Hour( tValue ), hb_Minute( tValue ): width 3.
fn hb_hour(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (_, millis) = timestamp_arg(args, 3012, "HB_HOUR")?;
    Ok(Value::int_len(i64::from(millis / 3_600_000), 3))
}

fn hb_minute(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (_, millis) = timestamp_arg(args, 3012, "HB_MINUTE")?;
    Ok(Value::int_len(i64::from(millis / 60_000 % 60), 3))
}

/// hb_Sec( tValue ): seconds with three decimals.
fn hb_sec(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (_, millis) = timestamp_arg(args, 3012, "HB_SEC")?;
    let seconds = f64::from(millis % 60_000) / 1000.0;
    Ok(Value::double_len(seconds, 3, 3, ctx.settings.decimals))
}

/// hb_TToN( tValue ): days with a fraction.
fn hb_tton(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (julian, millis) = timestamp_arg(args, 3012, "HB_TTON")?;
    Ok(Value::double(pack(julian, millis), ctx.settings.decimals))
}

/// hb_TToMSec(), hb_TToSec(), hb_TToMin(), hb_TToHour(): a timestamp as a
/// number of the units.
fn hb_ttomsec(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    units(ctx, args, "HB_TTOMSEC", 1.0)
}

fn hb_ttosec(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    units(ctx, args, "HB_TTOSEC", 1000.0)
}

fn hb_ttomin(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    units(ctx, args, "HB_TTOMIN", 60_000.0)
}

fn hb_ttohour(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    units(ctx, args, "HB_TTOHOUR", 3_600_000.0)
}

fn units(ctx: &Ctx<'_>, args: &[Value], name: &str, unit: f64) -> Result<Value, RtError> {
    let (julian, millis) = timestamp_arg(args, 3012, name)?;
    let days = f64::from(julian) * (MILLIS_PER_DAY as f64 / unit);
    Ok(Value::double(
        days + f64::from(millis) / unit,
        ctx.settings.decimals,
    ))
}

/// hb_NToT( nDays ), hb_SecToT( nSeconds ), hb_MSecToT( nMSec ).
fn hb_ntot(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(unpack(numeric_arg(args, "HB_NTOT")?))
}

fn hb_sectot(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(unpack(numeric_arg(args, "HB_SECTOT")? / SECS_PER_DAY))
}

fn hb_msectot(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(unpack(
        numeric_arg(args, "HB_MSECTOT")? / MILLIS_PER_DAY as f64,
    ))
}

/// hb_NToMSec(), hb_NToSec(), hb_NToMin(), hb_NToHour(): days as a number
/// of the units.
fn hb_ntomsec(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let days = numeric_arg(args, "HB_NTOMSEC")?;
    Ok(Value::int_put((days * MILLIS_PER_DAY as f64) as i64))
}

fn hb_ntosec(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let days = numeric_arg(args, "HB_NTOSEC")?;
    Ok(Value::double(days * SECS_PER_DAY, ctx.settings.decimals))
}

fn hb_ntomin(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let days = numeric_arg(args, "HB_NTOMIN")?;
    Ok(Value::double(days * 1440.0, ctx.settings.decimals))
}

fn hb_ntohour(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let days = numeric_arg(args, "HB_NTOHOUR")?;
    Ok(Value::double(days * 24.0, ctx.settings.decimals))
}

/// Seconds since 1970-01-01 of a date and time read as UTC.
fn as_utc(julian: i32, millis: i32) -> i64 {
    i64::from(julian - date::encode(1970, 1, 1)) * 86_400 + i64::from(millis / 1000)
}

/// Seconds the local zone is east of UTC at a local time.
fn local_offset(julian: i32, millis: i32) -> i64 {
    let (y, m, d) = date::decode(julian);
    clock::unix_secs(
        i64::from(y),
        i64::from(m),
        i64::from(d),
        i64::from(millis / 1000),
    )
    .map_or(0, |utc| as_utc(julian, millis) - utc)
}

fn shifted(julian: i32, millis: i32, seconds: i64) -> Value {
    let total = i64::from(julian) * MILLIS_PER_DAY + i64::from(millis) + seconds * 1000;
    Value::Timestamp {
        julian: total.div_euclid(MILLIS_PER_DAY) as i32,
        millis: total.rem_euclid(MILLIS_PER_DAY) as i32,
    }
}

/// hb_UTCOffset( [tLocal] ): seconds of the local time zone east of UTC,
/// now or at a local time.
fn hb_utcoffset(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::int_put(match timestamp_arg(args, 3012, "") {
        Ok((julian, millis)) => local_offset(julian, millis),
        Err(_) => super::digest::utc_offset(),
    }))
}

/// hb_TSToUTC( tLocal ), error 3012 (also for a date).
fn hb_tstoutc(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match args.first() {
        Some(&Value::Timestamp { julian, millis }) => {
            Ok(shifted(julian, millis, -local_offset(julian, millis)))
        }
        _ => Err(RtError::arg(3012, "HB_TSTOUTC", args)),
    }
}

/// hb_UTCToTS( tUTC, [@nOffset] ), error 3012 (also for a date).
fn hb_utctots(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(&Value::Timestamp { julian, millis }) = args.first() else {
        return Err(RtError::arg(3012, "HB_UTCTOTS", args));
    };
    let utc = as_utc(julian, millis);
    let (y, m, d, secs) = clock::local_time(utc);
    let offset = as_utc(date::encode(y, m, d), 0) + secs - utc;
    ctx.set_ref(1, Value::int_put(offset));
    Ok(shifted(julian, millis, offset))
}

/// hb_SecondsCPU( [nMode] ), SecondsCPU( [nMode] ): seconds of processor
/// time: 1 of the program, 2 of the system for it, 3 (default) both; 11 to
/// 13 the same with the ended child processes.
fn secondscpu(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let mode = number(args, 0);
    let children = (11..=13).contains(&mode);
    let mode = if children { mode - 10 } else { mode };
    let mode = if (1..=3).contains(&mode) { mode } else { 3 };
    let (user, system) = clock::cpu_secs(children);
    let mut seconds = 0.0;
    if mode & 1 != 0 {
        seconds += user;
    }
    if mode & 2 != 0 {
        seconds += system;
    }
    Ok(Value::double(seconds, ctx.settings.decimals))
}

/// hb_Clocks2Secs( nClocks ): ticks of the C clock as seconds.
fn hb_clocks2secs(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let per_second = if cfg!(windows) { 1000.0 } else { 1_000_000.0 };
    Ok(Value::double(
        number(args, 0) as f64 / per_second,
        ctx.settings.decimals,
    ))
}

/// `hb_strVal()` cut to a whole number.
fn whole(text: &[u8]) -> i64 {
    let n = super::parse_number(text);
    n.int.unwrap_or(n.double as i64)
}

/// AmPm( cTime ): the time on the 12-hour clock with ` am` or ` pm`.
fn ampm(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let mut time = text(args, 0).unwrap_or(b"").to_vec();
    let hour = i64::from(whole(&time) as u16);
    let morning = hour < 12 || hour == 24;
    let shown = match hour {
        0 | 24 => Some("12".to_owned()),
        // Only the last two digits fit, as in the original.
        13.. => Some(format!("{:2}", (hour - 12) % 100)),
        _ => None,
    };
    if let Some(shown) = shown {
        time.resize(time.len().max(2), b' ');
        time[..2].copy_from_slice(shown.as_bytes());
    }
    time.extend_from_slice(if morning { b" am" } else { b" pm" });
    Ok(Value::string(time))
}

/// Days( nSeconds ): whole days in the seconds.
fn days(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::int_put(number(args, 0) / 86_400))
}

/// `hb_TimeStrToSec()`: `hh:mm:ss` as seconds.
fn time_secs(args: &[Value], index: usize) -> i64 {
    let time = text(args, index).unwrap_or(b"");
    let part = |from: usize, unit: i64| time.get(from..).map_or(0, |t| whole(t) * unit);
    let mut secs = part(0, 3600);
    if time.len() >= 4 {
        secs += part(3, 60);
    }
    if time.len() >= 7 {
        secs += part(6, 1);
    }
    secs
}

fn secs_text(secs: i64) -> Value {
    Value::string(format!(
        "{:02}:{:02}:{:02}",
        secs / 3600 % 24,
        secs / 60 % 60,
        secs % 60
    ))
}

/// ElapTime( cStart, cEnd ): the time between, across midnight too.
fn elaptime(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (start, end) = (time_secs(args, 0), time_secs(args, 1));
    let day = if end < start { 86_400 } else { 0 };
    Ok(secs_text(day + end - start))
}

/// TsSecs( cTime ): `hh:mm:ss` as seconds.
fn tssecs(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::int_put(time_secs(args, 0)))
}

/// TString( nSeconds ): seconds as `hh:mm:ss`.
fn tstring(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(secs_text(number(args, 0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weeks() {
        let week = |y, m, d| iso_week(date::encode(y, m, d));
        assert_eq!(week(2021, 1, 3), (2020, 53, 7));
        assert_eq!(week(2021, 1, 4), (2021, 1, 1));
        assert_eq!(week(2026, 12, 28), (2026, 53, 1));
        assert_eq!(from_iso_week(2026, 53, 1), date::encode(2026, 12, 28));
    }

    #[test]
    fn iso_texts() {
        let day = date::encode(2026, 12, 28);
        assert_eq!(parse(b"2026-12-28"), (day, 0, false));
        assert_eq!(parse(b" 2026-12-28T01:30+02:00 "), (day - 1, 84_600_000, true));
        assert_eq!(parse(b"2026-W53-1 1:02:03.4567 pm"), (day, 46_923_456, false));
        assert_eq!(parse(b"2026-362, 10:00Z"), (day, 36_000_000, true));
        assert_eq!(parse(b"2026-13-28 10:00"), (0, 0, false));
        assert_eq!(parse(b"10"), (0, 0, false));
    }
}
