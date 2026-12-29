//! Number to text conversion with Clipper rounding rules.
//!
//! Behaviour follows `hb_itemStrBuf()` and `hb_itemStr()` in xHarbour's
//! `source/vm/itemapi.c`: digits are produced from the binary value with 16
//! significant digits, rounded half up, and a value that does not fit the
//! width is shown as asterisks.

/// The numeric payload being formatted.
#[derive(Clone, Copy, Debug)]
pub enum Num {
    Int(i64),
    Double(f64),
}

const PRECISION: i32 = 16;

/// Formats `num` into exactly `size` bytes with `dec` decimal places.
pub fn str_buf(num: Num, size: i32, dec: i32) -> Vec<u8> {
    if size <= 0 {
        return Vec::new();
    }
    let size_u = size as usize;
    let mut buf = vec![b' '; size_u];
    let dec = dec.max(0);
    let mut pos: i32 = size;
    let mut dot: i32 = 0;
    if dec > 0 {
        dot = size - dec - 1;
        pos = dot;
    }

    match num {
        Num::Double(value) => {
            if !value.is_finite() {
                pos = -1;
            } else {
                pos = format_double(&mut buf, value, size, dec, dot, pos);
            }
        }
        Num::Int(value) => {
            let negative = value < 0;
            let mut rest = value;
            loop {
                let cond = pos > 0;
                pos -= 1;
                if !cond {
                    break;
                }
                buf[pos as usize] = b'0' + (rest % 10).unsigned_abs() as u8;
                rest /= 10;
                if rest == 0 {
                    break;
                }
            }
            if negative {
                let cond = pos > 0;
                pos -= 1;
                if cond {
                    buf[pos as usize] = b'-';
                }
            }
            if pos > 0 {
                buf[..pos as usize].fill(b' ');
            }
            if dec > 0 && pos >= 0 {
                buf[(size - dec) as usize..].fill(b'0');
            }
        }
    }

    if pos < 0 {
        buf.fill(b'*');
    } else if dot > 0 {
        buf[dot as usize] = b'.';
    }
    buf
}

/// Splits `x` into fractional and integral parts, like C `modf`.
fn modf(x: f64) -> (f64, f64) {
    let int = x.trunc();
    (x - int, int)
}

fn format_double(buf: &mut [u8], value: f64, size: i32, dec: i32, dot: i32, mut pos: i32) -> i32 {
    let negative = value < 0.0;
    let (mut fract, mut int) = modf(value.abs());
    let mut first: i32 = -1;

    // Integer digits, right to left.
    loop {
        let cond = pos > 0;
        pos -= 1;
        if !cond {
            break;
        }
        let (f, i) = modf(int / 10.0 + 0.01);
        int = i;
        let digit = f * 10.0;
        buf[pos as usize] = b'0' + (digit + 0.01) as u8;
        if buf[pos as usize] != b'0' {
            first = pos;
        }
        if int < 1.0 {
            break;
        }
    }
    if pos > 0 {
        buf[..pos as usize].fill(b' ');
    }

    // Decimal digits, left to right, limited to the significant precision.
    if dec > 0 && pos >= 0 {
        pos = dot + 1;
        while pos < size {
            let (f, digit) = modf(fract * 10.0);
            fract = f;
            buf[pos as usize] = b'0' + (digit + 0.01) as u8;
            if first < 0 {
                if buf[pos as usize] != b'0' {
                    first = pos - 1;
                }
            } else if pos - first >= PRECISION {
                break;
            }
            pos += 1;
        }
    }

    if pos < 0 {
        return pos;
    }

    // Round the last digit and zero the places beyond the precision.
    let mut zeros = 0;
    if first >= 0 {
        zeros = size - first - PRECISION;
        if dec > 0 {
            zeros -= 1;
        }
    }
    let (f, digit) = modf(fract * 10.0);
    fract = f;
    let mut last = (digit + 0.01) as i32;
    // x.xxxx4999999… is treated as x.xxxx5, as in Clipper.
    if last == 4 && zeros < 0 {
        let mut i = -zeros;
        while i > 0 {
            let (f, digit) = modf(fract * 10.0);
            fract = f;
            if digit + 0.01 < 9.0 && (i != 1 || digit < 2.0) {
                break;
            }
            i -= 1;
        }
        if i == 0 {
            last = 5;
        }
    }
    let mut carry = last >= 5;

    pos = size;
    loop {
        let cond = pos > 0;
        pos -= 1;
        if !cond {
            break;
        }
        if dec == 0 || pos != dot {
            let p = pos as usize;
            if zeros > 0 {
                if dec == 0 || pos <= dot + 1 {
                    carry = buf[p] >= b'5';
                }
                buf[p] = b'0';
                zeros -= 1;
            } else if carry {
                if buf[p] == b'9' {
                    buf[p] = b'0';
                } else {
                    if buf[p] < b'0' {
                        buf[p] = b'1';
                        first = pos;
                    } else {
                        buf[p] += 1;
                        if first < 0 {
                            first = pos;
                        }
                    }
                    break;
                }
            } else {
                break;
            }
        }
    }
    if negative && first >= 0 && pos >= 0 {
        // No room for the sign means overflow, as for a missing digit.
        pos = if dot > 0 && first >= dot {
            dot - 2
        } else {
            first - 1
        };
        if pos >= 0 {
            buf[pos as usize] = b'-';
        }
    }
    // A carry that ran out of room leaves `pos` at -1, which means overflow.
    pos
}

/// `hb_itemStr()`: width and decimals default to the item's own, `width`
/// overrides them (decimals become 0), `dec` adds decimals inside the width.
pub fn item_str(
    num: Num,
    item_width: u16,
    item_dec: u16,
    fixed: Option<u16>,
    width: Option<i64>,
    dec: Option<i64>,
) -> Vec<u8> {
    let mut w = i32::from(item_width).min(90);
    let mut d = i32::from(item_dec);
    if let Some(set_decimals) = fixed {
        d = i32::from(set_decimals);
    }
    if let Some(width) = width {
        w = if width < 1 {
            10
        } else {
            width.min(i32::MAX as i64) as i32
        };
        d = 0;
    }
    if let Some(dec) = dec {
        if dec < 0 {
            d = 0;
        } else if dec > 0 {
            d = dec.min(i32::MAX as i64 / 2) as i32;
            w -= d + 1;
        }
    }
    if w == 0 {
        return Vec::new();
    }
    let size = if d > 0 { w + d + 1 } else { w };
    str_buf(num, size, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(num: Num, size: i32, dec: i32) -> String {
        String::from_utf8(str_buf(num, size, dec)).unwrap()
    }

    #[test]
    fn integers() {
        assert_eq!(s(Num::Int(10), 10, 0), "        10");
        assert_eq!(s(Num::Int(-5), 10, 0), "        -5");
        assert_eq!(s(Num::Int(0), 10, 0), "         0");
        assert_eq!(s(Num::Int(12), 6, 2), " 12.00");
        assert_eq!(s(Num::Int(123456), 3, 0), "***");
        assert_eq!(s(Num::Int(-12), 2, 0), "**");
    }

    #[test]
    fn doubles_round_half_up() {
        assert_eq!(s(Num::Double(3.25), 13, 2), "         3.25");
        assert_eq!(s(Num::Double(2.5), 13, 2), "         2.50");
        assert_eq!(s(Num::Double(2.675), 6, 2), "  2.68");
        assert_eq!(s(Num::Double(8.995), 6, 2), "  9.00");
        assert_eq!(s(Num::Double(-0.5), 6, 2), " -0.50");
        assert_eq!(s(Num::Double(1.0 / 3.0), 13, 2), "         0.33");
        assert_eq!(s(Num::Double(-123.456), 10, 2), "   -123.46");
        assert_eq!(s(Num::Double(99.99), 4, 1), "****");
        assert_eq!(s(Num::Double(9.96), 4, 1), "10.0");
        assert_eq!(s(Num::Double(f64::INFINITY), 5, 0), "*****");
        assert_eq!(s(Num::Double(-1234.0), 4, 0), "****");
        assert_eq!(s(Num::Double(-0.5), 4, 1), "-0.5");
    }

    #[test]
    fn item_str_rules() {
        let str_of = |num, w, d, fixed, width, dec| {
            String::from_utf8(item_str(num, w, d, fixed, width, dec)).unwrap()
        };
        assert_eq!(
            str_of(Num::Double(123.456), 10, 3, None, None, None),
            "       123.456"
        );
        assert_eq!(
            str_of(Num::Double(123.456), 10, 3, None, Some(6), None),
            "   123"
        );
        assert_eq!(
            str_of(Num::Double(123.456), 10, 3, None, Some(8), Some(2)),
            "  123.46"
        );
        assert_eq!(
            str_of(Num::Int(7), 10, 0, Some(2), None, None),
            "         7.00"
        );
        assert_eq!(
            str_of(Num::Int(7), 10, 0, None, Some(0), None),
            "         7"
        );
    }
}
