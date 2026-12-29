//! The Alert() dialog (`hb_gt_def_Alert()` in `source/rtl/hbgtcore.c`).

use super::{key, Backend, Gt, SC_NONE};
use std::io::Write;

/// The message broken into lines for the box, and the width of the
/// longest line. A line breaks at the last space within three quarters
/// of the screen, else at the first space past that, else before the
/// character that does not fit.
fn wrap(message: &[u8], max_width: usize) -> (Vec<Vec<u8>>, usize) {
    let def_width = ((max_width * 3) >> 2).max(1);
    let mut shown: Vec<u8> = Vec::with_capacity(message.len());
    let (mut current, mut width, mut last) = (0usize, 0usize, 0usize);
    // Positions of breaking spaces in the message; 0 is none.
    let (mut space1, mut space2) = (0usize, 0usize);
    let mut at = 0usize;
    while at < message.len() {
        let c = message[at];
        if c == b'\n' {
            if current > max_width {
                shown.truncate(last);
            } else {
                width = width.max(current);
                current = 0;
                space1 = 0;
                space2 = 0;
                shown.push(b'\n');
                last = shown.len();
            }
        } else {
            if c == b' ' {
                if current <= def_width {
                    space1 = at;
                } else if current <= max_width && space2 == 0 {
                    space2 = at;
                }
            }
            shown.push(c);
            current += 1;
            let space = if current > def_width && space1 != 0 {
                Some(space1)
            } else if current > max_width && space2 != 0 {
                Some(space2)
            } else {
                None
            };
            let breaks = match space {
                // Back to the space, which the line break replaces.
                Some(space) => {
                    let back = at - space + 1;
                    current -= back;
                    shown.truncate(shown.len() - back);
                    at = space;
                    true
                }
                // No space: the last character goes to the next line.
                None if current > max_width => {
                    current -= 1;
                    shown.pop();
                    at -= 1;
                    true
                }
                None => false,
            };
            if breaks {
                width = width.max(current);
                current = 0;
                space1 = 0;
                space2 = 0;
                shown.push(b'\n');
                last = shown.len();
            }
        }
        at += 1;
    }
    width = width.max(current);
    let lines = shown.split(|&c| c == b'\n').map(<[u8]>::to_vec).collect();
    (lines, width)
}

impl Gt {
    /// Whether Alert() draws a box (`HB_GTI_FULLSCREEN`) and reads keys
    /// (`HB_GTI_KBDSUPPORT`): not on a stream.
    fn full_screen(&self) -> bool {
        !self.is_stream()
    }

    /// `hb_gtAlert()`: the message with buttons; returns the chosen
    /// button (from 1), 0 for Esc. `delay` seconds without a key choose
    /// the first button (0 waits for ever).
    pub fn alert(
        &mut self,
        out: &mut dyn Write,
        message: &[u8],
        options: &[Vec<u8>],
        color_norm: u8,
        color_high: u8,
        delay: f64,
    ) -> i32 {
        if options.is_empty() {
            return 0;
        }
        self.start(out);
        if self.full_screen() && self.height > 4 && self.width > 4 {
            if self.ctw_active() {
                return self.ctw_alert(out, message, options, color_norm, color_high, delay);
            }
            self.alert_box(out, message, options, color_norm, color_high, delay)
        } else {
            self.alert_line(out, message, options, delay)
        }
    }

    fn alert_box(
        &mut self,
        out: &mut dyn Write,
        message: &[u8],
        options: &[Vec<u8>],
        color_norm: u8,
        color_high: u8,
        mut delay: f64,
    ) -> i32 {
        let max_width = (self.width - 4) as usize;
        let (mut lines, mut width) = wrap(message, max_width);
        let def_width = ((max_width * 3) >> 2).max(1);
        if lines.len() == 1 && width < def_width {
            width += 4.min(def_width - width);
        }
        let buttons_width = options
            .iter()
            .map(|o| o.len() + 4)
            .sum::<usize>()
            .min(max_width);
        width = width.max(buttons_width);
        let max_lines = (self.height - 4) as usize;
        lines.truncate(max_lines);
        let count = lines.len() as i32;
        let width = width as i32;
        let top = (self.height - count - 4) >> 1;
        let left = (self.width - width - 4) >> 1;
        let bottom = top + count + 3;
        let right = left + width + 3;
        let norm = if color_norm == 0 { 0x4F } else { color_norm };
        let high = if color_high == 0 { 0x1F } else { color_high };

        let disp_count = self.disp_count;
        if disp_count == 0 {
            self.disp_count += 1;
        }
        let (row, col) = (self.row, self.col);
        let style = self.cursor_style;
        self.cursor_style = SC_NONE;
        let saved = self.save(top, left, bottom, right);
        self.draw_box(top, left, bottom, right, super::B_SINGLE, norm);
        self.draw_box(top + 1, left + 1, bottom - 1, right - 1, b"         ", norm);
        for (i, line) in lines.iter().enumerate() {
            let line_row = top + 1 + i as i32;
            if line_row >= bottom - 1 {
                break;
            }
            let len = line.len().min(width as usize);
            if len > 0 {
                let line_col = left + ((width - len as i32 + 1) >> 1) + 2;
                self.put_text(line_row, line_col, norm, &line[..len]);
            }
        }
        let mut pos = 1usize;
        let mut chosen = 0;
        while chosen == 0 {
            let mut button_col = left + ((width - buttons_width as i32) >> 1) + 3;
            for (i, option) in options.iter().enumerate() {
                let color = if i + 1 == pos { high } else { norm };
                self.put_text(bottom - 1, button_col, color, b" ");
                self.put_text(bottom - 1, button_col + 1, color, option);
                self.put_text(
                    bottom - 1,
                    button_col + 1 + option.len() as i32,
                    color,
                    b" ",
                );
                button_col += option.len() as i32 + 4;
            }
            self.disp_count = 0;
            self.flush(out);
            let key = self.inkey(out, true, delay, key::INKEY_ALL);
            if key == key::ESC {
                break;
            } else if key == key::ENTER || key == 32 || key == 0 {
                chosen = pos;
            } else if key == key::LEFT || key == key::SH_TAB {
                pos = if pos == 1 { options.len() } else { pos - 1 };
                delay = 0.0;
            } else if key == key::RIGHT || key == key::TAB {
                pos = if pos == options.len() { 1 } else { pos + 1 };
                delay = 0.0;
            } else if (32..=255).contains(&key) {
                let up = self.page.to_upper(key as u8);
                if let Some(i) = options
                    .iter()
                    .position(|o| o.first().is_some_and(|&c| self.page.to_upper(c) == up))
                {
                    chosen = i + 1;
                }
            }
        }
        self.restore(top, left, bottom, right, &saved);
        self.row = row;
        self.col = col;
        self.cursor_style = style;
        self.flush(out);
        self.disp_count = disp_count;
        chosen as i32
    }

    /// Alert() on a stream: the message and the buttons on one line.
    fn alert_line(
        &mut self,
        out: &mut dyn Write,
        message: &[u8],
        options: &[Vec<u8>],
        delay: f64,
    ) -> i32 {
        let eol = crate::EOL.as_bytes();
        let mut text = Vec::new();
        for (i, part) in message.split(|&c| c == b'\n').enumerate() {
            if i > 0 {
                text.extend_from_slice(eol);
            }
            text.extend_from_slice(part);
        }
        text.extend_from_slice(b" (");
        for (i, option) in options.iter().enumerate() {
            if i > 0 {
                text.extend_from_slice(b", ");
            }
            text.extend_from_slice(option);
        }
        text.extend_from_slice(b") ");
        let _ = self.write_con(out, &text);
        // Without keyboard support no key is read: the first button.
        let keyboard = !matches!(self.backend, Backend::Stream { .. });
        let mut chosen = 0;
        let mut key = 0;
        while chosen == 0 {
            key = if keyboard {
                self.inkey(out, true, delay, key::INKEY_ALL)
            } else {
                0
            };
            if key == 0 {
                chosen = 1;
            } else if key == key::ESC {
                break;
            } else if (32..=255).contains(&key) {
                let up = self.page.to_upper(key as u8);
                if let Some(i) = options
                    .iter()
                    .position(|o| o.first().is_some_and(|&c| self.page.to_upper(c) == up))
                {
                    chosen = i as i32 + 1;
                }
            }
        }
        if (32..=255).contains(&key) {
            let _ = self.write_con(out, &[key as u8]);
        }
        chosen
    }
}

#[cfg(test)]
mod tests {
    use super::wrap;

    fn lines(text: &str, max: usize) -> Vec<String> {
        wrap(text.as_bytes(), max)
            .0
            .into_iter()
            .map(|l| String::from_utf8(l).unwrap())
            .collect()
    }

    #[test]
    fn wraps_at_spaces() {
        assert_eq!(lines("Hello", 76), ["Hello"]);
        assert_eq!(lines("one\ntwo", 76), ["one", "two"]);
        assert_eq!(lines("aaa bbb ccc", 8), ["aaa", "bbb", "ccc"]);
        assert_eq!(lines("aaa bbb ccc", 12), ["aaa bbb", "ccc"]);
        assert_eq!(lines("abcdefghij", 4), ["abcd", "efgh", "ij"]);
    }
}
