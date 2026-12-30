//! CT date and time functions (`source/ct/datetime.c`, `dattime2.c`,
//! `dattime3.c`, `cttime.prg` of xHarbour).

use super::{date_of, int, logical, long, num, text, today};
use crate::date;
use crate::error::RtError;
use crate::lang::Language;
use crate::value::Value;
use crate::{Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("BOM", bom),
    ("EOM", eom),
    ("BOQ", boq),
    ("EOQ", eoq),
    ("BOY", boy),
    ("EOY", eoy),
    ("WOM", wom),
    ("DMY", dmy),
    ("MDY", mdy),
    ("ADDMONTH", add_month),
    ("DOY", doy),
    ("ISLEAP", is_leap),
    ("DAYSTOMONTH", days_to_month),
    ("DAYSINMONTH", days_in_month),
    ("QUARTER", quarter),
    ("LASTDAYOM", last_day_om),
    ("NTOCDOW", ntoc_dow),
    ("NTOCMONTH", ntoc_month),
    ("CTODOW", ctod_dow),
    ("CTOMONTH", ctod_month),
    ("WEEK", week),
    ("TIMEVALID", time_valid),
    ("SETTIME", set_time),
    ("TIMETOSEC", time_to_sec),
    ("SECTOTIME", sec_to_time),
    ("WAITPERIOD", wait_period),
    ("MILLISEC", millisec),
];

fn is_leap_year(year: i32) -> bool {
    (year & 3 == 0 && year % 100 != 0) || year % 400 == 0
}

fn month_days(month: i32, leap: bool) -> i32 {
    match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// The date of argument 1 as the functions of `datetime.c` take it: today
/// for NIL, the empty date for other types.
fn date_or_today(args: &[Value]) -> i32 {
    match args.first() {
        None | Some(Value::Nil) => today(),
        _ => date_of(args, 0).unwrap_or(0),
    }
}

/// The date of argument 1 when it is a date (`ISDATE()`), else today.
fn date_given(args: &[Value]) -> i32 {
    date_of(args, 0).unwrap_or_else(today)
}

fn encode(year: i32, month: i32, day: i32) -> i32 {
    date::encode(i64::from(year), i64::from(month), i64::from(day))
}

/// Applies `f` to the year and month of a non-empty date.
fn with_date(args: &[Value], f: impl Fn(i32, i32) -> i32) -> Value {
    let julian = date_or_today(args);
    if julian == 0 {
        return Value::Date(0);
    }
    let (y, m, _) = date::decode(julian);
    Value::Date(f(y, m))
}

/// BoM( [dDate] ): first day of the month.
fn bom(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(with_date(args, |y, m| encode(y, m, 1)))
}

/// The day before the first day of month `m` + 1.
fn end_of(y: i32, m: i32) -> i32 {
    if m > 12 {
        encode(y + 1, 1, 1) - 1
    } else {
        encode(y, m, 1) - 1
    }
}

/// EoM( [dDate] ): last day of the month.
fn eom(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(with_date(args, |y, m| end_of(y, m + 1)))
}

/// BoQ( [dDate] ): first day of the quarter.
fn boq(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(with_date(args, |y, m| encode(y, m - (m - 1) % 3, 1)))
}

/// EoQ( [dDate] ): last day of the quarter.
fn eoq(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(with_date(args, |y, m| end_of(y, m + 3 - (m - 1) % 3)))
}

/// BoY( [dDate] ): first day of the year.
fn boy(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(with_date(args, |y, _| encode(y, 1, 1)))
}

/// EoY( [dDate] ): last day of the year.
fn eoy(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(with_date(args, |y, _| encode(y + 1, 1, 1) - 1))
}

/// Day of week of a date, 1 for Sunday.
fn dow(y: i32, m: i32, d: i32) -> i32 {
    date::day_of_week(encode(y, m, d))
}

/// WoM( [dDate] ): week of the month.
fn wom(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let julian = date_or_today(args);
    if julian == 0 {
        return Ok(int(0));
    }
    let (y, m, d) = date::decode(julian);
    let w = d + dow(y, m, 1) - 1;
    Ok(int(if w > 0 {
        i64::from((w - dow(y, m, d)) / 7 + 1)
    } else {
        0
    }))
}

fn year_text(ctx: &Ctx<'_>, year: i32) -> String {
    if ctx.settings.century {
        format!("{year:04}")
    } else {
        format!("{:02}", year % 100)
    }
}

/// Dmy( [dDate], [lPeriod] ): "1. January 2026" style text of a date.
fn dmy(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (y, m, d) = date::decode(date_given(args));
    if !(1..=12).contains(&m) {
        return Ok(Value::string(""));
    }
    let month = ctx.settings.language.month(i64::from(m));
    let period = if logical(args, 1) == Some(true) { "." } else { "" };
    let mut result = format!("{d}{period} ").into_bytes();
    result.extend(month);
    result.extend(format!(" {}", year_text(ctx, y)).bytes());
    Ok(Value::string(result))
}

/// Mdy( [dDate] ): "January 1 2026" style text of a date.
fn mdy(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (y, m, d) = date::decode(date_given(args));
    if !(1..=12).contains(&m) {
        return Ok(Value::string(""));
    }
    let month = ctx.settings.language.month(i64::from(m));
    let mut result = month;
    result.extend(format!(" {d} {}", year_text(ctx, y)).bytes());
    Ok(Value::string(result))
}

/// AddMonth( [dDate], nMonths ): the same day `nMonths` later, the last
/// day of a shorter month.
fn add_month(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (julian, months) = if let Some(j) = date_of(args, 0) {
        (j, long(args, 1))
    } else if num(args, 0).is_some() {
        (today(), long(args, 0))
    } else {
        return Ok(Value::Date(0));
    };
    let (mut y, m, mut d) = date::decode(julian);
    let total = i64::from(m) - 1 + months;
    y += total.div_euclid(12) as i32;
    let m = total.rem_euclid(12) as i32 + 1;
    d = d.min(month_days(m, is_leap_year(y)));
    Ok(Value::Date(encode(y, m, d)))
}

/// Doy( [dDate] ): day of the year.
fn doy(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let julian = date_given(args);
    let (y, _, _) = date::decode(julian);
    Ok(int(i64::from(julian - encode(y, 1, 1) + 1)))
}

/// IsLeap( [dDate] ).
fn is_leap(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let julian = date_of(args, 0).filter(|&j| j != 0).unwrap_or_else(today);
    Ok(Value::Logical(is_leap_year(date::decode(julian).0)))
}

fn month_arg(args: &[Value]) -> (i32, bool) {
    let month = if num(args, 0).is_some() {
        long(args, 0) as i32
    } else {
        0
    };
    (month, logical(args, 1) == Some(true))
}

/// DaysToMonth( nMonth, [lLeap] ): days of the year before the month.
fn days_to_month(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    const BEFORE: [i32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let (month, leap) = month_arg(args);
    let days = if (1..=12).contains(&month) {
        BEFORE[month as usize - 1] + i32::from(leap && month > 2)
    } else {
        0
    };
    Ok(int(i64::from(days)))
}

/// DaysInMonth( nMonth, [lLeap] ).
fn days_in_month(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (month, leap) = month_arg(args);
    Ok(int(i64::from(month_days(month, leap))))
}

/// Quarter( [dDate] ): 0 for the empty date.
fn quarter(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let julian = date_of(args, 0).unwrap_or_else(today);
    if julian == 0 {
        return Ok(int(0));
    }
    Ok(int(i64::from((date::decode(julian).1 + 2) / 3)))
}

/// LastDayOM( [dDate | nMonth] ): days of the month. A month number counts
/// February as 28 days.
fn last_day_om(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (month, leap) = if let Some(j) = date_of(args, 0) {
        let j = if j == 0 { today() } else { j };
        let (y, m, _) = date::decode(j);
        (m, is_leap_year(y))
    } else if num(args, 0).is_some() {
        (long(args, 0) as i32, false)
    } else {
        (0, false)
    };
    let days = if (1..=12).contains(&month) {
        month_days(month, leap)
    } else {
        0
    };
    Ok(int(i64::from(days)))
}

/// NToCDoW( nDay ): name of the day, 1 for Sunday.
fn ntoc_dow(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string(ctx.settings.language.day(long(args, 0))))
}

/// NToCMonth( nMonth ).
fn ntoc_month(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string(ctx.settings.language.month(long(args, 0))))
}

/// Number of the name that starts with the argument (the whole name with
/// SET EXACT), ignoring case; 0 if none.
fn name_number(ctx: &Ctx<'_>, args: &[Value], count: i64, name: fn(&Language, i64) -> Vec<u8>) -> Value {
    let Some(given) = text(args, 0) else {
        return int(0);
    };
    let page = ctx.settings.codepage;
    let upper = |text: &[u8]| -> Vec<u8> { text.iter().map(|&b| page.to_upper(b)).collect() };
    let given = upper(given);
    let found = (1..=count).find(|&n| {
        let name = upper(&name(&ctx.settings.language, n));
        if ctx.settings.exact {
            name == given
        } else {
            name.starts_with(&given)
        }
    });
    int(found.unwrap_or(0))
}

/// CToDoW( cDay ).
fn ctod_dow(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(name_number(ctx, args, 7, Language::day))
}

/// CToMonth( cMonth ).
fn ctod_month(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(name_number(ctx, args, 12, Language::month))
}

/// Week( [dDate], [lSWN] ): week of the year. `lSWN` counts simple weeks
/// from 1 January; otherwise the week with the Thursday of the date (a
/// European date format, starting with "d", begins weeks on Monday, others
/// on Sunday).
fn week(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let simple = logical(args, 1) == Some(true);
    let julian = match date_of(args, 0) {
        Some(0) => return Ok(int(0)),
        Some(j) => j,
        None => today(),
    };
    let day_of_year = |j: i32| j - encode(date::decode(j).0, 1, 1) + 1;
    if simple {
        return Ok(int(i64::from((day_of_year(julian) - 1) / 7 + 1)));
    }
    let dow = date::day_of_week(julian);
    let monday_first = matches!(ctx.settings.date_format.first(), Some(b'd' | b'D'));
    let thursday = if monday_first {
        julian + 3 - (dow + 5) % 7
    } else {
        julian + 4 - dow
    };
    Ok(int(i64::from((day_of_year(thursday) - 1) / 7 + 1)))
}

/// Parts of a valid time "hh[:mm[:ss[:hh|ttt]]]" (`_hb_timeValid`).
fn time_parts(time: &[u8]) -> Option<Vec<i32>> {
    if ![2, 5, 8, 11, 12].contains(&time.len()) {
        return None;
    }
    for (i, &b) in time.iter().enumerate() {
        let ok = if i < 11 && i % 3 == 2 {
            b == b':'
        } else {
            b.is_ascii_digit()
        };
        if !ok {
            return None;
        }
    }
    const MAX: [i32; 4] = [23, 59, 59, 999];
    let mut parts = Vec::new();
    for (i, start) in (0..time.len()).step_by(3).enumerate() {
        // Each part is read as two digits, as xHarbour does.
        let value = i32::from(time[start] - b'0') * 10 + i32::from(time[start + 1] - b'0');
        if value > MAX[i] {
            return None;
        }
        parts.push(value);
    }
    Some(parts)
}

/// TimeValid( cTime ).
/// SetTime( cTime ): sets the time of day of the system clock
/// ("hh[:mm[:ss[:cc]]]"); .T. on success. Outside of Windows rHarbour
/// does not change the clock and gives .F. (xHarbour sets it on Linux).
fn set_time(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(parts) = text(args, 0).and_then(time_parts) else {
        return Ok(Value::Logical(false));
    };
    let part = |i: usize| parts.get(i).copied().unwrap_or(0) as u16;
    Ok(Value::Logical(crate::disk::set_time(part(0), part(1), part(2), part(3) * 10)))
}

fn time_valid(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(
        text(args, 0).is_some_and(|t| time_parts(t).is_some()),
    ))
}

fn seconds_today() -> f64 {
    date::seconds_today()
}

/// TimeToSec( [cTime] ): seconds since midnight, -1 for an invalid time,
/// the current time for no string.
fn time_to_sec(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(time) = text(args, 0) else {
        let secs = seconds_today();
        if secs.fract() == 0.0 {
            return Ok(int(secs as i64));
        }
        return Ok(Value::double((secs * 100.0).round() / 100.0, 2));
    };
    if time_parts(time).is_none() {
        return Ok(int(-1));
    }
    let field = |from: usize, len: usize| -> f64 {
        std::str::from_utf8(&time[from..from + len])
            .ok()
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(0.0)
    };
    let mut secs = field(0, 2) * 3600.0;
    if time.len() >= 5 {
        secs += field(3, 2) * 60.0;
    }
    if time.len() >= 8 {
        secs += field(6, 2);
    }
    let decimals = match time.len() {
        11 => {
            secs += field(9, 2) / 100.0;
            2
        }
        12 => {
            secs += field(9, 3) / 1000.0;
            3
        }
        _ => 0,
    };
    if secs.fract() == 0.0 {
        return Ok(int(secs as i64));
    }
    let scale = 10f64.powi(decimals);
    Ok(Value::double((secs * scale).round() / scale, decimals as u16))
}

/// SecToTime( [nSeconds], [lHundredths], [lThousandths] ): "hh:mm:ss",
/// with ":hh" or ":ttt".
fn sec_to_time(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let given = args.first().filter(|v| v.is_numeric()).and_then(Value::as_f64);
    let secs = given.unwrap_or_else(seconds_today);
    // xHarbour takes the fraction from the argument itself, so NIL gives 0.
    let fraction = given.unwrap_or(0.0);
    let mut tail = String::new();
    if logical(args, 1) == Some(true) {
        tail = format!(":{:02}", ((fraction * 100.0) % 100.0).round() as i64);
    }
    if logical(args, 2) == Some(true) {
        tail = format!(":{:03}", ((fraction * 1000.0) % 1000.0).round() as i64);
    }
    let whole = (secs % 86400.0) as i64;
    Ok(Value::string(format!(
        "{:02}:{:02}:{:02}{tail}",
        whole / 3600 % 100,
        whole / 60 % 60,
        whole % 60
    )))
}

/// WaitPeriod( [nHundredths] ): starts a period, then tells whether it
/// still runs.
fn wait_period(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let mut now = seconds_today();
    let state = &mut ctx.settings.ct;
    if !args.is_empty() {
        state.wait_set = now;
        state.wait_until = now + num(args, 0).unwrap_or(0.0) / 100.0;
    }
    if now < state.wait_set {
        now += 86400.0;
    }
    Ok(Value::Logical(now < state.wait_until))
}

/// MilliSec( nDelay ): waits `nDelay` milliseconds.
fn millisec(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let millis = num(args, 0).unwrap_or(0.0);
    if millis > 0.0 {
        crate::threads::sleep(std::time::Duration::from_secs_f64(millis / 1000.0));
    }
    Ok(Value::string(""))
}
