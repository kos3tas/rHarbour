//! Date functions (`source/rtl/dateshb.c`, `datec.c`, `seconds.c`).

use crate::date;
use crate::error::RtError;
use crate::value::Value;
use crate::{Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("DATE", today),
    ("CTOD", ctod),
    ("DTOC", dtoc),
    ("DTOS", dtos),
    ("STOD", stod),
    ("YEAR", year),
    ("MONTH", month),
    ("DAY", day),
    ("DOW", dow),
    ("CMONTH", cmonth),
    ("CDOW", cdow),
    ("TIME", time),
    ("SECONDS", seconds),
    ("DATETIME", datetime),
    // Timestamp literals `{^ … hh:mm:ss }` of the parser.
    ("__DATETIMELIT", datetime),
    ("TTOD", ttod),
    ("TTOS", ttos),
    ("TTOC", ttoc),
    ("HOUR", hour),
    ("MINUTE", minute),
    ("SECS", secs),
    ("STOT", stot),
    ("CTOT", ctot),
];

/// English month and day names (`source/lang/msgen.c`).
pub(super) const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
pub(super) const DAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

use super::param_errors as first_args;

/// The julian day of a date argument (also of a timestamp), or the
/// argument error.
fn date_arg(args: &[Value], sub_code: u16, name: &str) -> Result<i32, RtError> {
    match args.first() {
        Some(Value::Date(julian) | Value::Timestamp { julian, .. }) => Ok(*julian),
        _ => Err(RtError::arg(sub_code, name, &first_args(args, 1))),
    }
}

/// Date(): today in local time.
fn today(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Date(date::today()))
}

/// CToD( cDate ), error 1119: reads the date as SET DATE FORMAT orders
/// day, month and year; two-digit years follow SET EPOCH.
fn ctod(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match args.first() {
        Some(Value::String(text, _)) => Ok(Value::Date(date::ctod(
            text,
            &ctx.settings.date_format,
            ctx.settings.epoch,
        ))),
        _ => Err(RtError::arg(1119, "CTOD", &first_args(args, 1))),
    }
}

/// DToC( dDate ), error 1118.
fn dtoc(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let julian = date_arg(args, 1118, "DTOC")?;
    Ok(Value::string(date::format(
        &date::to_dtos(julian),
        &ctx.settings.date_format,
    )))
}

/// DToS( dDate ), error 1120: `YYYYMMDD`, spaces for the empty date.
fn dtos(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let julian = date_arg(args, 1120, "DTOS")?;
    Ok(Value::string(date::to_dtos(julian)))
}

/// SToD( [cDate] ): the first eight characters as `YYYYMMDD`; the empty
/// date for anything else.
pub(super) fn stod(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Date(match args.first() {
        Some(Value::String(text, _)) => date::from_dtos(text),
        _ => 0,
    }))
}

/// Year( dDate ), error 1112; width 5.
fn year(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (y, _, _) = date::decode(date_arg(args, 1112, "YEAR")?);
    Ok(Value::int_len(i64::from(y), 5))
}

/// Month( dDate ), error 1113; width 3.
fn month(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (_, m, _) = date::decode(date_arg(args, 1113, "MONTH")?);
    Ok(Value::int_len(i64::from(m), 3))
}

/// Day( dDate ), error 1114; width 3.
fn day(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (_, _, d) = date::decode(date_arg(args, 1114, "DAY")?);
    Ok(Value::int_len(i64::from(d), 3))
}

/// DoW( dDate ), error 1115: 1 for Sunday, 0 for the empty date.
fn dow(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let julian = date_arg(args, 1115, "DOW")?;
    Ok(Value::int_len(i64::from(date::day_of_week(julian)), 3))
}

/// CMonth( dDate ), error 1116.
fn cmonth(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (_, m, _) = date::decode(date_arg(args, 1116, "CMONTH")?);
    let name = usize::try_from(m - 1)
        .ok()
        .and_then(|i| MONTHS.get(i))
        .map_or("", |n| n);
    Ok(Value::string(name))
}

/// CDoW( dDate ), error 1117.
fn cdow(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let julian = date_arg(args, 1117, "CDOW")?;
    let name = usize::try_from(date::day_of_week(julian) - 1)
        .ok()
        .and_then(|i| DAYS.get(i))
        .map_or("", |n| n);
    Ok(Value::string(name))
}

/// Time(): `hh:mm:ss` of the local clock.
fn time(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    let secs = date::seconds_today() as i64;
    Ok(Value::string(format!(
        "{:02}:{:02}:{:02}",
        secs / 3600,
        secs / 60 % 60,
        secs % 60
    )))
}

/// Seconds(): seconds since local midnight.
fn seconds(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::double(date::seconds_today(), ctx.settings.decimals))
}

/// Day and milliseconds of a timestamp argument (`ISDATETIME()` takes
/// dates too), or the argument error.
pub(super) fn timestamp_arg(args: &[Value], sub_code: u16, name: &str) -> Result<(i32, i32), RtError> {
    match args.first() {
        Some(Value::Date(julian)) => Ok((*julian, 0)),
        Some(Value::Timestamp { julian, millis }) => Ok((*julian, *millis)),
        _ => Err(RtError::arg(sub_code, name, &first_args(args, 1))),
    }
}

/// `hb_datetimeDecStr()`: `YYYYMMDDhhmmss.ccc`.
pub(super) fn timestamp_str(julian: i32, millis: i32) -> Vec<u8> {
    let mut text = date::to_dtos(julian).to_vec();
    text.extend_from_slice(&date::time_str(millis));
    text
}

/// DateTime( [nYear, nMonth, nDay, nHour, nMinute, nSecond, nMSec] ):
/// now, or the timestamp of the parts (an invalid time is midnight).
pub(super) fn datetime(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if args.is_empty() {
        let (y, m, d, millis) = crate::clock::local_now();
        return Ok(Value::Timestamp {
            julian: date::encode(y, m, d),
            millis: millis as i32,
        });
    }
    let n = |i: usize| {
        args.get(i)
            .and_then(Value::param_num)
            .map_or(0, |v| v as i64)
    };
    Ok(Value::Timestamp {
        julian: date::encode(n(0), n(1), n(2)),
        millis: date::time_encode(n(3), n(4), n(5), n(6)),
    })
}

/// TToD( tValue ), error 1120: the date part.
fn ttod(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (julian, _) = timestamp_arg(args, 1120, "TTOD")?;
    Ok(Value::Date(julian))
}

/// TToS( tValue ), error 1120: `YYYYMMDDhhmmss.ccc`.
fn ttos(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (julian, millis) = timestamp_arg(args, 1120, "TTOS")?;
    Ok(Value::string(timestamp_str(julian, millis)))
}

/// TToC( tValue, [2 | .F.] ), error 1118: as SET DATE FORMAT and SET TIME
/// FORMAT show it; 2 or .F. leaves the date out.
fn ttoc(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (julian, millis) = timestamp_arg(args, 1118, "TTOC")?;
    let time_only = match args.get(1) {
        Some(Value::Logical(flag)) => !flag,
        Some(v) => v.param_num() == Some(2.0),
        None => false,
    };
    let mut text = Vec::new();
    if !time_only {
        text = date::format(&date::to_dtos(julian), &ctx.settings.date_format);
        text.push(b' ');
    }
    text.extend(date::time_format(millis, &ctx.settings.time_format));
    Ok(Value::string(text))
}

/// Hour( tValue ), Minute( tValue ), error 1112; width 2.
fn hour(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (_, millis) = timestamp_arg(args, 1112, "HOUR")?;
    Ok(Value::int_len(i64::from(millis / 3_600_000), 2))
}

fn minute(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (_, millis) = timestamp_arg(args, 1112, "MINUTE")?;
    Ok(Value::int_len(i64::from(millis / 60_000 % 60), 2))
}

/// Secs( tValue ): seconds with three decimals. rHarbour reports error
/// 1112 for other values; xHarbour passes them to TsSecs().
fn secs(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (_, millis) = timestamp_arg(args, 1112, "SECS")?;
    let seconds = f64::from(millis % 60_000) / 1000.0;
    Ok(Value::double_len(seconds, 6, 3, ctx.settings.decimals))
}

/// SToT( cValue ), error 1119: `YYYYMMDD[hhmmss[.ccc]]`, at least eight
/// characters.
fn stot(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match args.first() {
        Some(Value::String(text, _)) if text.len() >= 8 => Ok(Value::Timestamp {
            julian: date::from_dtos(&text[..8]),
            millis: date::time_from_str(&text[8..]),
        }),
        _ => Err(RtError::arg(1119, "STOT", &first_args(args, 1))),
    }
}

/// `hb_datectod()` of `dateshb.c`: day, month and year in the order of
/// SET DATE FORMAT, and where the date ends (the whole length when
/// nothing follows it).
pub(super) fn date_parts(text: &[u8], format: &[u8], epoch: i32) -> (i64, i64, i64, usize) {
    let (mut d_pos, mut m_pos, mut y_pos) = (0i32, 0i32, 0i32);
    for &c in format {
        let place = |a: i32, b: i32| {
            if a == 0 && b == 0 {
                1
            } else if a == 0 || b == 0 {
                2
            } else {
                3
            }
        };
        match c.to_ascii_uppercase() {
            b'D' if d_pos == 0 => d_pos = place(m_pos, y_pos),
            b'M' if m_pos == 0 => m_pos = place(d_pos, y_pos),
            b'Y' if y_pos == 0 => y_pos = place(m_pos, d_pos),
            _ => {}
        }
    }
    let (mut d, mut m, mut y) = (0i64, 0i64, 0i64);
    let mut non_digit = 1;
    let mut fin = text.len();
    for (i, &c) in text.iter().enumerate() {
        if c.is_ascii_digit() {
            let v = i64::from(c - b'0');
            if d_pos == 1 {
                d = d * 10 + v;
            } else if m_pos == 1 {
                m = m * 10 + v;
            } else if y_pos == 1 {
                y = y * 10 + v;
            }
            non_digit = 0;
        } else if d > 0 && m > 0 && y > 0 {
            fin = i;
            break;
        } else if c != b' ' {
            if non_digit == 0 {
                d_pos -= 1;
                m_pos -= 1;
                y_pos -= 1;
            }
            non_digit += 1;
        }
    }
    if (0..100).contains(&y) {
        let (low, century) = (i64::from(epoch % 100), i64::from(epoch / 100));
        y += century * 100 + if y >= low { 0 } else { 100 };
    }
    (d, m, y, fin)
}

/// `hb_timectot()` of `dateshb.c`: hours, minutes and seconds in the
/// order of SET TIME FORMAT; `AM`/`PM` where the format has `PM`.
fn time_parts(text: &[u8], format: &[u8]) -> (i64, i64, f64) {
    let (mut h_pos, mut m_pos, mut s_pos, mut c_pos, mut p_pos) = (0i32, 0, 0, 0, 0);
    let mut next = 1;
    let mut i = 0;
    while i < format.len() {
        let c = format[i].to_ascii_uppercase();
        if c == b'H' && h_pos == 0 {
            h_pos = next;
            next += 1;
        } else if c == b'M' && m_pos == 0 {
            m_pos = next;
            next += 1;
        }
        // S falls through to C and P in the C source.
        if c == b'S' && s_pos == 0 {
            s_pos = next;
            next += 1;
        }
        if matches!(c, b'S' | b'C') && c_pos == 0 && s_pos != 0 {
            c_pos = s_pos;
        }
        if matches!(c, b'S' | b'C' | b'P')
            && p_pos == 0
            && format.get(i + 1).map(u8::to_ascii_uppercase) == Some(b'M')
        {
            p_pos = next;
            next += 1;
            i += 1;
        }
        i += 1;
    }
    let (mut h, mut m, mut s) = (0i64, 0i64, 0f64);
    let mut divisor = 10.0;
    let mut non_digit = 1;
    let mut pm = 0;
    let mut i = 0;
    while i < text.len() {
        let c = text[i];
        let shift = |h: &mut i32, m: &mut i32, s: &mut i32, cc: &mut i32, p: &mut i32| {
            *h -= 1;
            *m -= 1;
            *s -= 1;
            *cc -= 1;
            *p -= 1;
        };
        if c.is_ascii_digit() {
            let v = c - b'0';
            if h_pos == 1 {
                h = h * 10 + i64::from(v);
            } else if m_pos == 1 {
                m = m * 10 + i64::from(v);
            } else if s_pos == 1 {
                s = s * 10.0 + f64::from(v);
            } else if c_pos == 1 {
                s += f64::from(v) / divisor;
                divisor *= 10.0;
            }
            non_digit = 0;
        } else if c == b'.' && s_pos == 1 && c_pos > 0 {
            s_pos = 0;
        } else if matches!(c, b'A' | b'P') && p_pos == 1 && text.get(i + 1) == Some(&b'M') {
            pm = if c == b'P' { 1 } else { -1 };
            i += 1;
            shift(&mut h_pos, &mut m_pos, &mut s_pos, &mut c_pos, &mut p_pos);
        } else if c != b' ' {
            if h > 0 && m > 0 && s > 0.0 {
                break;
            }
            if non_digit == 0 {
                shift(&mut h_pos, &mut m_pos, &mut s_pos, &mut c_pos, &mut p_pos);
            }
            non_digit += 1;
        } else if p_pos > 1 && h_pos < 1 && m_pos < 1 && s_pos < 2 && c_pos < 2 {
            s_pos = 0;
            c_pos = 0;
            p_pos -= 1;
        } else if h > 0 && m > 0 && s > 0.0 {
            break;
        }
        i += 1;
    }
    if pm != 0 {
        h %= 12;
        if pm == 1 {
            h += 12;
        }
    }
    if h > 23 || m > 59 || s >= 60.0 {
        return (0, 0, 0.0);
    }
    (h, m, s)
}

/// CToT( cText, [2 | .F.] ), error 1119: a timestamp read as SET DATE
/// FORMAT and SET TIME FORMAT order it; 2 or .F. reads only a time (on
/// 1899-12-30). An invalid date gives the empty timestamp.
fn ctot(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(Value::String(text, _)) = args.first() else {
        return Err(RtError::arg(1119, "CTOT", &first_args(args, 1)));
    };
    let time_only = match args.get(1) {
        Some(Value::Logical(flag)) => !flag,
        Some(v) => v.param_num() == Some(2.0),
        None => false,
    };
    let (d, m, y, time_start) = if time_only {
        (30, 12, 1899, 0)
    } else {
        let (d, m, y, fin) = date_parts(text, &ctx.settings.date_format, ctx.settings.epoch);
        (d, m, y, fin + 1)
    };
    let (mut h, mut mi, mut s) = (0, 0, 0.0);
    if time_start <= text.len() {
        let rest = &text[time_start.min(text.len())..];
        let mut part = rest[..rest.len().min(12)].to_vec();
        part.resize(12, b' ');
        (h, mi, s) = time_parts(&part, &ctx.settings.time_format);
    }
    let julian = date::encode(y, m, d);
    let millis = if julian == 0 {
        0
    } else {
        (((h * 60 + mi) * 60) as f64 * 1000.0 + s * 1000.0) as i32
    };
    Ok(Value::Timestamp { julian, millis })
}
