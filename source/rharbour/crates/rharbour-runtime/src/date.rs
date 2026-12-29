//! Dates as julian day numbers (`source/common/hbdate.c`). Day 0 is the
//! empty date.

/// Julian day of 0000/01/01 (`HB_STR_DATE_BASE`).
const STR_DATE_BASE: i64 = 1_721_060;

/// `hb_dateEncode()`: 0 for an invalid date.
pub fn encode(year: i64, month: i64, day: i64) -> i32 {
    const DAY_LIMIT: [i64; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if !(0..=9999).contains(&year) || !(1..=12).contains(&month) || day < 1 {
        return 0;
    }
    let leap = year & 3 == 0 && (year % 100 != 0 || year % 400 == 0);
    if day > DAY_LIMIT[(month - 1) as usize] && !(day == 29 && month == 2 && leap) {
        return 0;
    }
    let factor = if month < 3 { -1 } else { 0 };
    ((factor + 4800 + year) * 1461 / 4 + (month - 2 - factor * 12) * 367 / 12
        - (factor + 4900 + year) / 100 * 3 / 4
        + day
        - 32075) as i32
}

/// `hb_dateDecode()`: year, month and day; zeros before year 0.
pub fn decode(julian: i32) -> (i32, i32, i32) {
    let mut j = i64::from(julian);
    if j < STR_DATE_BASE {
        return (0, 0, 0);
    }
    j += 68569;
    let w = j * 4 / 146_097;
    j -= (146_097 * w + 3) / 4;
    let x = 4000 * (j + 1) / 1_461_001;
    j -= 1461 * x / 4 - 31;
    let v = 80 * j / 2447;
    let u = v / 11;
    let year = x + u + (w - 49) * 100;
    let month = v + 2 - u * 12;
    let day = j - 2447 * v / 80;
    (year as i32, month as i32, day as i32)
}

/// `hb_dateDecStr()`: `YYYYMMDD`, eight spaces for the empty date.
pub fn to_dtos(julian: i32) -> [u8; 8] {
    if julian <= 0 {
        return [b' '; 8];
    }
    let (year, month, day) = decode(julian);
    if year < 0 || month <= 0 || day <= 0 {
        return [b'0'; 8];
    }
    let digit = |n: i32| b'0' + (n % 10) as u8;
    [
        digit(year / 1000),
        digit(year / 100),
        digit(year / 10),
        digit(year),
        digit(month / 10),
        digit(month),
        digit(day / 10),
        digit(day),
    ]
}

/// `hb_dateEncStr()`: the first eight bytes as `YYYYMMDD`. Non-digits
/// take part in the arithmetic as in xHarbour, so they usually give an
/// invalid, empty date.
pub fn from_dtos(text: &[u8]) -> i32 {
    if text.len() < 8 {
        return 0;
    }
    let d = |i: usize| i64::from(text[i]) - i64::from(b'0');
    let year = ((d(0) * 10 + d(1)) * 10 + d(2)) * 10 + d(3);
    let month = d(4) * 10 + d(5);
    let day = d(6) * 10 + d(7);
    encode(year, month, day)
}

/// Milliseconds in a day (`HB_MILLISECS_PER_DAY`).
pub const MILLIS_PER_DAY: i64 = 86_400_000;

/// `hb_timeStampEncode()`: milliseconds since midnight, 0 when a part is
/// out of range.
pub fn time_encode(hour: i64, minute: i64, second: i64, millis: i64) -> i32 {
    if (0..24).contains(&hour)
        && (0..60).contains(&minute)
        && (0..60).contains(&second)
        && (0..1000).contains(&millis)
    {
        (((hour * 60 + minute) * 60 + second) * 1000 + millis) as i32
    } else {
        0
    }
}

/// `hb_timeDecStr()`: `hhmmss.ccc`.
pub fn time_str(millis: i32) -> [u8; 10] {
    let m = millis.max(0);
    let text = format!(
        "{:02}{:02}{:02}.{:03}",
        m / 3_600_000,
        m / 60_000 % 60,
        m / 1000 % 60,
        m % 1000
    );
    let mut out = [b'0'; 10];
    out.copy_from_slice(&text.as_bytes()[..10]);
    out
}

/// `hb_timeEncStr()` for `hhmmss[.ccc]`: missing digits count as 0.
pub fn time_from_str(text: &[u8]) -> i32 {
    let num = |range: std::ops::Range<usize>| -> i64 {
        text.get(range)
            .unwrap_or(b"")
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .fold(0, |n, b| n * 10 + i64::from(b - b'0'))
    };
    let millis = if text.get(6) == Some(&b'.') {
        let digits: Vec<u8> = text[7..]
            .iter()
            .take(3)
            .take_while(|b| b.is_ascii_digit())
            .copied()
            .collect();
        let mut padded = digits.clone();
        padded.resize(3, b'0');
        padded.iter().fold(0, |n, b| n * 10 + i64::from(b - b'0'))
    } else {
        0
    };
    time_encode(num(0..2), num(2..4), num(4..6), millis)
}

/// `hb_timeFormat()`: a time laid out by a format such as `hh:mm:ss.ccc`
/// or `hh:mm pm`. Runs of `H`, `M`, `S` take the two digits (a single
/// letter only the second), `C` up to three decimals, `PM` (or `AM`) after
/// `P` switches to a 12-hour clock. At most 15 characters are used.
pub fn time_format(millis: i32, time_format: &[u8]) -> Vec<u8> {
    let time = time_str(millis);
    let fmt = &time_format[..time_format.len().min(15)];
    let size = fmt.len();
    let mut out: Vec<u8> = Vec::with_capacity(size);
    let (mut used_h, mut used_m, mut used_s, mut used_c, mut used_pm) =
        (false, false, false, false, false);
    let (mut pos_h, mut pos_pm): (Option<usize>, Option<usize>) = (None, None);
    let mut cut: Option<usize> = None;
    let mut i = 0;
    while i < size {
        let digit = fmt[i].to_ascii_uppercase();
        let mut count = 1;
        while i + count < size && fmt[i + count].to_ascii_uppercase() == digit {
            count += 1;
        }
        i += count;
        let field = |out: &mut Vec<u8>, used: bool, first: usize, count: usize| {
            let mut rest = count;
            if !used {
                if count >= 2 {
                    out.push(time[first]);
                    rest -= 1;
                }
                out.push(time[first + 1]);
                rest -= 1;
            }
            out.extend(std::iter::repeat(digit).take(rest));
        };
        match digit {
            b'H' => {
                if !used_h {
                    pos_h = Some(out.len());
                }
                field(&mut out, used_h, 0, count);
                used_h = true;
            }
            b'M' if pos_pm.is_some_and(|p| p + 1 == out.len()) => {
                used_pm = true;
                out.push(b'M');
                out.extend(std::iter::repeat(b'M').take(count - 1));
            }
            b'M' => {
                field(&mut out, used_m, 2, count);
                used_m = true;
            }
            b'S' => {
                field(&mut out, used_s, 4, count);
                used_s = true;
            }
            b'C' => {
                let take = if used_c { 0 } else { count.min(3) };
                out.extend_from_slice(&time[7..7 + take]);
                if !used_c && count >= 4 {
                    // xHarbour copies the end of its time string, a NUL,
                    // that ends the text here.
                    cut.get_or_insert(out.len());
                }
                out.extend(std::iter::repeat(b'C').take(count - take));
                used_c = true;
            }
            b'P' => {
                pos_pm = Some(out.len());
                out.push(b'P');
                out.extend(std::iter::repeat(b'P').take(count - 1));
            }
            _ => out.extend(std::iter::repeat(fmt[i - count]).take(count)),
        }
    }
    if let (true, Some(h), Some(pm)) = (used_pm, pos_h, pos_pm) {
        if h + 1 < out.len() {
            if out[h] == b'2' || (out[h] == b'1' && out[h + 1] > b'1') {
                // 12..23 → 00..11 (bytes, as xHarbour does it).
                let hours = (out[h] - b'0') * 10 + (out[h + 1] - b'0') - 12;
                out[h] = b'0' + hours / 10;
                out[h + 1] = b'0' + hours % 10;
                out[pm] = b'P';
            } else {
                out[pm] = b'A';
            }
            if out[h] == b'0' && out[h + 1] == b'0' {
                out[h] = b'1';
                out[h + 1] = b'2';
            }
        }
    }
    if let Some(cut) = cut {
        out.truncate(cut);
    }
    out
}

/// `hb_dateFormat()`: a date in `YYYYMMDD` form (or blank) laid out by a
/// format such as `mm/dd/yyyy`. At most ten characters of the format
/// are used.
pub fn format(dtos: &[u8; 8], date_format: &[u8]) -> Vec<u8> {
    let size = date_format.len().min(10);
    let mut out = Vec::with_capacity(size);
    let (mut used_d, mut used_m, mut used_y) = (false, false, false);
    let upper = |pos: usize| date_format.get(pos).map_or(0, u8::to_ascii_uppercase);
    let mut pos = 0;
    while out.len() < size {
        let letter = upper(pos);
        pos += 1;
        let mut count = 1;
        while upper(pos) == letter && out.len() < size {
            pos += 1;
            if out.len() + count < size {
                count += 1;
            }
        }
        // Bytes of YYYYMMDD shown by a field of `count` letters: day and
        // month repeat their tens digit, the year shows its last digits.
        let (used, picks): (&mut bool, &[usize]) = match (letter, count) {
            (b'D', 2) => (&mut used_d, &[6, 7]),
            (b'D', 3) => (&mut used_d, &[6, 6, 7]),
            (b'D', 4) => (&mut used_d, &[6, 6, 6, 7]),
            (b'D', _) => (&mut used_d, &[7]),
            (b'M', 2) => (&mut used_m, &[4, 5]),
            (b'M', 3) => (&mut used_m, &[4, 4, 5]),
            (b'M', 4) => (&mut used_m, &[4, 4, 4, 5]),
            (b'M', _) => (&mut used_m, &[5]),
            (b'Y', 2) => (&mut used_y, &[2, 3]),
            (b'Y', 3) => (&mut used_y, &[1, 2, 3]),
            (b'Y', 4) => (&mut used_y, &[0, 1, 2, 3]),
            (b'Y', _) => (&mut used_y, &[3]),
            _ => {
                for _ in 0..count {
                    if out.len() < size {
                        out.push(letter);
                    }
                }
                continue;
            }
        };
        if !*used {
            for &i in picks {
                if out.len() < size {
                    out.push(dtos[i]);
                    count -= 1;
                }
            }
        }
        for _ in 0..count {
            if out.len() < size {
                out.push(letter);
            }
        }
        *used = true;
    }
    out
}

/// `hb_dateJulianDOW()`: 1 for Sunday, 0 for the empty date.
pub fn day_of_week(julian: i32) -> i32 {
    if i64::from(julian) >= STR_DATE_BASE {
        ((i64::from(julian) + 1) % 7 + 1) as i32
    } else {
        0
    }
}

/// `hb_datectod()`: reads day, month and year in the order the date
/// format gives; two-digit years follow SET EPOCH.
pub fn ctod(text: &[u8], date_format: &[u8], epoch: i32) -> i32 {
    let (mut d_pos, mut m_pos, mut y_pos) = (0i32, 0i32, 0i32);
    for &c in date_format {
        match c {
            b'D' | b'd' if d_pos == 0 => {
                d_pos = if m_pos == 0 && y_pos == 0 {
                    1
                } else if m_pos == 0 || y_pos == 0 {
                    2
                } else {
                    3
                };
            }
            b'M' | b'm' if m_pos == 0 => {
                m_pos = if d_pos == 0 && y_pos == 0 {
                    1
                } else if d_pos == 0 || y_pos == 0 {
                    2
                } else {
                    3
                };
            }
            b'Y' | b'y' if y_pos == 0 => {
                y_pos = if m_pos == 0 && d_pos == 0 {
                    1
                } else if m_pos == 0 || d_pos == 0 {
                    2
                } else {
                    3
                };
            }
            _ => {}
        }
    }
    let (mut day, mut month, mut year) = (0i64, 0i64, 0i64);
    let mut non_digit = 1;
    for &c in text {
        if c.is_ascii_digit() {
            let digit = i64::from(c - b'0');
            if d_pos == 1 {
                day = day * 10 + digit;
            } else if m_pos == 1 {
                month = month * 10 + digit;
            } else if y_pos == 1 {
                year = year * 10 + digit;
            }
            non_digit = 0;
        } else if day > 0 && month > 0 && year > 0 {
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
    if (0..100).contains(&year) {
        let epoch = i64::from(epoch);
        let (low, century) = (epoch % 100, epoch / 100);
        year += if year >= low {
            century * 100
        } else {
            century * 100 + 100
        };
    }
    encode(year, month, day)
}

/// Today from the system clock, in local time.
pub fn today() -> i32 {
    let (year, month, day, _) = crate::clock::local_now();
    encode(year, month, day)
}

/// Seconds since local midnight, with milliseconds.
pub fn seconds_today() -> f64 {
    let (.., millis) = crate::clock::local_now();
    millis as f64 / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_and_decode() {
        let j = encode(2026, 12, 15);
        assert_eq!(decode(j), (2026, 12, 15));
        assert_eq!(encode(2026, 2, 29), 0);
        assert_eq!(decode(encode(2024, 2, 29)), (2024, 2, 29));
        assert_eq!(encode(1970, 1, 1), 2_440_588);
        assert_eq!(&to_dtos(j), b"20261215");
        assert_eq!(from_dtos(b"20261215"), j);
        assert_eq!(&to_dtos(0), b"        ");
    }

    #[test]
    fn formats() {
        let d = to_dtos(encode(2026, 3, 5));
        assert_eq!(format(&d, b"mm/dd/yy"), b"03/05/26");
        assert_eq!(format(&d, b"dd.mm.yyyy"), b"05.03.2026");
        assert_eq!(format(&d, b"yyyy-mm-dd"), b"2026-03-05");
        assert_eq!(format(&to_dtos(0), b"mm/dd/yy"), b"  /  /  ");
    }

    #[test]
    fn ctod_follows_format_and_epoch() {
        assert_eq!(ctod(b"03/05/26", b"mm/dd/yy", 1900), encode(1926, 3, 5));
        assert_eq!(ctod(b"03/05/26", b"mm/dd/yy", 1950), encode(2026, 3, 5));
        assert_eq!(ctod(b"5.3.2026", b"dd.mm.yyyy", 1900), encode(2026, 3, 5));
        assert_eq!(ctod(b"", b"mm/dd/yy", 1900), 0);
        assert_eq!(ctod(b"13/01/26", b"mm/dd/yy", 1900), 0);
    }
}
