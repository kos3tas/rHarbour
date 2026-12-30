//! Numeric literal evaluation.
//!
//! Width and decimals follow the xHarbour compiler (`hb_compStrToNumErr`
//! in `source/common/hbstr.c`): a literal with fewer than ten integer
//! digits gets the default width of 10, a longer one keeps its own width.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Number {
    Int(i64),
    Double {
        value: f64,
        width: u16,
        decimals: u16,
    },
}

/// Default display width of a double, `HB_DBL_LENGTH` in xHarbour.
pub fn double_length(value: f64) -> u16 {
    if !(-999_999_999.0..=9_999_999_999.0).contains(&value) {
        20
    } else {
        10
    }
}

/// Evaluates a literal produced by the lexer (`123`, `1.50`, `.5`, `0x1F`,
/// `0b101`).
pub fn parse_number(text: &str) -> Option<Number> {
    if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        return u64::from_str_radix(hex, 16)
            .ok()
            .map(|v| Number::Int(v as i64));
    }
    if let Some(bits) = text.strip_prefix("0b").or_else(|| text.strip_prefix("0B")) {
        return u64::from_str_radix(bits, 2)
            .ok()
            .map(|v| Number::Int(v as i64));
    }
    let (int_part, frac_part) = match text.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (text, None),
    };
    if !int_part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    match frac_part {
        None => match int_part.parse::<i64>() {
            Ok(value) => Some(Number::Int(value)),
            // Too large for an integer: becomes a double, like in xHarbour.
            Err(_) => {
                let value: f64 = int_part.parse().ok()?;
                Some(Number::Double {
                    value,
                    width: literal_width(value, int_part.len(), 0),
                    decimals: 0,
                })
            }
        },
        Some(frac) => {
            if !frac.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let value: f64 = format!(
                "{}.{}",
                if int_part.is_empty() { "0" } else { int_part },
                frac
            )
            .parse()
            .ok()?;
            let decimals = frac.len() as u16;
            Some(Number::Double {
                value,
                width: literal_width(value, int_part.len(), decimals),
                decimals,
            })
        }
    }
}

fn literal_width(value: f64, int_digits: usize, decimals: u16) -> u16 {
    if int_digits < 10 {
        double_length(value)
    } else {
        int_digits as u16 + u16::from(decimals == 0)
    }
}

/// Julian day of a date literal, 0 for an invalid date (`hb_dateEncode()`
/// in xHarbour's `source/common/hbdate.c`; the runtime has the same
/// function in `rharbour_runtime::date`).
pub fn julian_day(year: i64, month: i64, day: i64) -> i32 {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integers() {
        assert_eq!(parse_number("0"), Some(Number::Int(0)));
        assert_eq!(parse_number("123"), Some(Number::Int(123)));
        assert_eq!(parse_number("0xFF"), Some(Number::Int(255)));
    }

    #[test]
    fn doubles_take_default_or_own_width() {
        assert_eq!(
            parse_number("3.25"),
            Some(Number::Double {
                value: 3.25,
                width: 10,
                decimals: 2
            })
        );
        assert_eq!(
            parse_number(".5"),
            Some(Number::Double {
                value: 0.5,
                width: 10,
                decimals: 1
            })
        );
        assert_eq!(
            parse_number("10."),
            Some(Number::Double {
                value: 10.0,
                width: 10,
                decimals: 0
            })
        );
        assert_eq!(
            parse_number("12345678901.5"),
            Some(Number::Double {
                value: 12345678901.5,
                width: 11,
                decimals: 1
            })
        );
    }

    #[test]
    fn huge_integer_becomes_double() {
        assert_eq!(
            parse_number("123456789012345678901"),
            Some(Number::Double {
                value: 123456789012345678901.0,
                width: 22,
                decimals: 0
            })
        );
    }
}
