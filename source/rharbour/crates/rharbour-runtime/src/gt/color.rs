//! Color strings (`hb_gt_def_ColorDecode()`, `hb_gt_def_StringToColors()`,
//! `hb_gt_def_ColorsToString()` in `source/rtl/hbgtcore.c`).
//!
//! A color is a number: bits 0-2 foreground, bit 3 bright (`+`), bits 4-6
//! background, bit 7 blink (`*`), 0x0800 and 0x8000 underline (`U`) of
//! the foreground and the background.

use super::{CLR_BACKGROUND, CLR_BORDER, CLR_COUNT, CLR_ENHANCED, CLR_STANDARD, CLR_UNSELECTED};

/// Decodes one color up to a comma. Returns the color (`None` for an
/// empty one) and the rest after the comma, if there is a comma.
fn decode(text: &[u8]) -> (Option<i32>, Option<&[u8]>) {
    let mut color: i32 = 0;
    let mut count: i32 = 0;
    let mut fore = true;
    let mut i = 0;
    while i < text.len() {
        let c = text[i];
        i += 1;
        match c {
            0 => break,
            b'*' => color |= 0x80,
            b'+' => color |= 0x08,
            b'/' => {
                if !fore {
                    color = ((color >> 4) & 0x0F07) | (color & 0x88);
                } else {
                    fore = false;
                }
            }
            b'b' | b'B' => color |= if fore { 0x01 } else { 0x10 },
            b'g' | b'G' => color |= if fore { 0x02 } else { 0x20 },
            b'r' | b'R' => color |= if fore { 0x04 } else { 0x40 },
            b'w' | b'W' => color |= if fore { 0x07 } else { 0x70 },
            b'n' | b'N' => color &= if fore { 0xFFF8 } else { 0xFF8F },
            b'i' | b'I' => {
                fore = false;
                color &= 0x88;
                color |= 0x70;
            }
            b'x' | b'X' => color &= 0x88,
            b'u' | b'U' => {
                if fore {
                    color = (color & 0xF0F8) | 0x0801;
                } else {
                    color = (color & 0x0F8F) | 0x8010;
                }
            }
            b',' => {
                let value = (count != 0).then_some(color);
                return (value, Some(&text[i..]));
            }
            b'0'..=b'9' => {
                let mut n = i32::from(c - b'0');
                while i < text.len() && text[i].is_ascii_digit() {
                    n = n.wrapping_mul(10).wrapping_add(i32::from(text[i] - b'0'));
                    i += 1;
                }
                n &= 0x0F;
                if fore {
                    color = (color & 0xF0F8) | n;
                } else {
                    color = (color & 0x0F8F) | (n << 4);
                }
            }
            _ => count -= 1,
        }
        count += 1;
    }
    ((count != 0).then_some(color), None)
}

/// `hb_gtColorToN()`: the first color of a string, -1 when empty.
pub fn color_to_n(text: &[u8]) -> i32 {
    decode(text).0.unwrap_or(-1)
}

/// `hb_gt_def_StringToColors()`: an empty string sets the defaults;
/// empty entries keep the colors they had.
pub(super) fn string_to_colors(text: &[u8], colors: &mut Vec<i32>) {
    if colors.is_empty() {
        *colors = vec![0; CLR_COUNT];
    }
    if text.is_empty() || text[0] == 0 {
        colors[CLR_STANDARD] = 0x07;
        colors[CLR_ENHANCED] = 0x70;
        colors[CLR_BORDER] = 0;
        colors[CLR_BACKGROUND] = 0;
        colors[CLR_UNSELECTED] = 0x70;
        return;
    }
    let mut rest = Some(text);
    let mut pos = 0;
    while let Some(part) = rest {
        let (color, next) = decode(part);
        if pos == colors.len() {
            colors.push(0);
        }
        if let Some(color) = color {
            colors[pos] = color;
            if pos == CLR_ENHANCED && colors.len() > CLR_UNSELECTED {
                colors[CLR_UNSELECTED] = color;
            }
        }
        pos += 1;
        rest = next;
    }
}

/// `hb_gt_def_ColorsToString()`: "+" goes to the foreground, "*" to the
/// background (`W+/B*`).
pub fn colors_to_string(colors: &[i32]) -> Vec<u8> {
    let mut text = Vec::new();
    for (index, &color) in colors.iter().enumerate() {
        if index > 0 {
            text.push(b',');
        }
        let mut part = color & 7;
        for half in 0..2 {
            let underline = if half == 0 { 0x0800 } else { 0x8000 };
            if color & underline == 0 {
                match part {
                    7 => text.push(b'W'),
                    0 => text.push(b'N'),
                    _ => {
                        if part & 1 != 0 {
                            text.push(b'B');
                        }
                        if part & 2 != 0 {
                            text.push(b'G');
                        }
                        if part & 4 != 0 {
                            text.push(b'R');
                        }
                    }
                }
            } else {
                text.push(b'U');
            }
            if half == 0 {
                if color & 0x08 != 0 {
                    text.push(b'+');
                }
                text.push(b'/');
            } else if color & 0x80 != 0 {
                text.push(b'*');
            }
            part = (color >> 4) & 7;
        }
    }
    text
}

/// `HB_NToColor()`.
pub fn n_to_color(color: i32) -> Vec<u8> {
    colors_to_string(&[color])
}

/// `HB_ColorIndex()`: entry `index` of a color string without the
/// spaces around it, empty when there is none.
pub fn color_index(text: &[u8], index: i32) -> Vec<u8> {
    let end_of = |t: &[u8]| t.iter().position(|&b| b == 0).unwrap_or(t.len());
    let text = &text[..end_of(text)];
    let mut index = index;
    let mut pos = 0;
    while pos < text.len() && index > 0 {
        if text[pos] == b',' {
            index -= 1;
        }
        pos += 1;
    }
    if index != 0 {
        return Vec::new();
    }
    while pos < text.len() && text[pos] == b' ' {
        pos += 1;
    }
    let mut len = 0;
    while pos + len < text.len() && text[pos + len] != b',' {
        len += 1;
    }
    while len > 0 && text[pos + len - 1] == b' ' {
        len -= 1;
    }
    text[pos..pos + len].to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(text: &str) -> String {
        let mut colors = Vec::new();
        string_to_colors(b"", &mut colors);
        string_to_colors(text.as_bytes(), &mut colors);
        String::from_utf8(colors_to_string(&colors)).unwrap()
    }

    #[test]
    fn default_colors() {
        assert_eq!(set(""), "W/N,N/W,N/N,N/N,N/W");
    }

    #[test]
    fn color_strings_round_trip() {
        assert_eq!(set("W+/B,GR+/R"), "W+/B,GR+/R,N/N,N/N,GR+/R");
        assert_eq!(set("B*/W"), "B/W*,N/W,N/N,N/N,N/W");
        assert_eq!(set(",,,,,R/G"), "W/N,N/W,N/N,N/N,N/W,R/G");
        assert_eq!(set("I"), "N/W,N/W,N/N,N/N,N/W");
        assert_eq!(set("15/1"), "W+/B,N/W,N/N,N/N,N/W");
        assert_eq!(set("U/N"), "U/N,N/W,N/N,N/N,N/W");
    }

    #[test]
    fn color_numbers() {
        assert_eq!(color_to_n(b"W+/B"), 0x1F);
        assert_eq!(color_to_n(b""), -1);
        assert_eq!(color_to_n(b"N/N"), 0);
        assert_eq!(n_to_color(0x4E), b"GR+/R");
    }

    #[test]
    fn color_index_entries() {
        assert_eq!(color_index(b"W/N, N/W ,R/G", 1), b"N/W");
        assert_eq!(color_index(b"W/N", 3), b"");
    }
}
