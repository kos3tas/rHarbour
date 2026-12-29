//! The debugger's own screen: text in Unicode, boxes and keys over a
//! [`Gt`] that borrows the device of the program.

use rharbour_runtime::codepage::{self, Codepage};
use rharbour_runtime::gt::{self, color_to_n, key, Gt};
use std::io::Write;

/// Block cursor of the source window (`SC_SPECIAL1`).
pub const BLOCK_CURSOR: i32 = 3;

/// Rows and columns, both ends included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub top: i32,
    pub left: i32,
    pub bottom: i32,
    pub right: i32,
}

impl Rect {
    pub fn new(top: i32, left: i32, bottom: i32, right: i32) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }

    /// Rows inside the frame.
    pub fn rows(&self) -> usize {
        (self.bottom - self.top - 1).max(0) as usize
    }

    /// Columns inside the frame.
    pub fn cols(&self) -> usize {
        (self.right - self.left - 1).max(0) as usize
    }

    pub fn contains(&self, row: i32, col: i32) -> bool {
        (self.top..=self.bottom).contains(&row) && (self.left..=self.right).contains(&col)
    }
}

/// The attribute of a color string; a wrong one is white on black.
pub fn attribute(text: &str) -> u8 {
    u8::try_from(color_to_n(text.as_bytes())).unwrap_or(7)
}

/// Whether a code page has the characters of frames.
fn has_frames(page: &Codepage) -> bool {
    page.from_unicode(u32::from('┌')) == Some(0xDA) && page.from_unicode(u32::from('║')) == Some(0xBA)
}

/// The code page of the debugger's screen: one with frames that has the
/// characters of the sources. Those of the program come first.
pub fn choose_page(preferred: &[&'static Codepage], texts: &[&str]) -> &'static Codepage {
    let mut wanted: Vec<u32> = texts
        .iter()
        .flat_map(|text| text.chars())
        .map(u32::from)
        .filter(|code| *code >= 0x80)
        .collect();
    // Values of a program in a page without frames (CSWIN) have its
    // letters.
    for page in preferred.iter().filter(|page| !has_frames(page)) {
        let letters = (0x80..=0xFF).filter(|byte| page.is_alpha(*byte));
        wanted.extend(letters.map(|byte| u32::from(page.to_unicode(byte))));
    }
    wanted.sort_unstable();
    wanted.dedup();
    let known = ["EN", "CS852"].into_iter().chain(codepage::ids());
    let known = known.filter_map(codepage::find);
    preferred
        .iter()
        .copied()
        .chain(known)
        .filter(|page| has_frames(page))
        .min_by_key(|page| wanted.iter().filter(|c| page.from_unicode(**c).is_none()).count())
        .unwrap_or_else(codepage::default_page)
}

pub struct Screen {
    pub gt: Gt,
}

impl Screen {
    pub fn new(gt: Gt) -> Self {
        let mut screen = Self { gt };
        // Drawn as a whole by `show`.
        screen.gt.disp_begin();
        screen
    }

    pub fn max_row(&self) -> i32 {
        self.gt.max_row()
    }

    pub fn max_col(&self) -> i32 {
        self.gt.max_col()
    }

    /// The bytes of a text on this screen, one for each character.
    fn bytes(&self, text: &str) -> Vec<u8> {
        text.chars()
            .map(|ch| match u32::from(ch) {
                // Pictures of control characters, as the VM gives them.
                code @ 0x2400..=0x241F => (code - 0x2400) as u8,
                code @ 0..=0x1F => code as u8,
                code => self.gt.page.from_unicode(code).unwrap_or(match ch {
                    // The arrow of a PC screen is in every page.
                    '√' => 0x10,
                    '…' => b'>',
                    _ => b'?',
                }),
            })
            .collect()
    }

    /// The character a typed key stands for.
    pub fn char_of(&self, key: i32) -> Option<char> {
        let byte = u8::try_from(key).ok().filter(|byte| *byte >= 32 && *byte != 127)?;
        char::from_u32(u32::from(self.gt.page.to_unicode(byte))).filter(|c| !c.is_control())
    }

    pub fn text(&mut self, row: i32, col: i32, text: &str, color: u8) {
        let bytes = self.bytes(text);
        self.gt.put_text_color(&mut std::io::sink(), row, col, &bytes, Some(color));
    }

    /// A text cut or filled with spaces to `width`.
    pub fn field(&mut self, row: i32, col: i32, text: &str, width: usize, color: u8) {
        let mut shown: String = text.chars().take(width).collect();
        let length = shown.chars().count();
        shown.extend(std::iter::repeat(' ').take(width - length));
        self.text(row, col, &shown, color);
    }

    pub fn fill(&mut self, area: Rect, color: u8) {
        let Rect {
            top,
            left,
            bottom,
            right,
        } = area;
        self.gt
            .scroll(&mut std::io::sink(), top, left, bottom, right, 0, 0, Some(color), None);
    }

    /// An empty window with a title.
    pub fn window(&mut self, area: Rect, title: &str, double: bool, color: u8) {
        self.fill(area, color);
        self.frame(area, double, color);
        self.text(area.top, area.left + 1, "[■]", color);
        if !title.is_empty() {
            let room = area.cols().saturating_sub(8);
            let length = title.chars().count();
            // The end of a long path says more than its start.
            let title: String = title.chars().skip(length.saturating_sub(room)).collect();
            let half = |n: i32| f64::from(n) / 2.0;
            let width = title.chars().count() as i32 + 2;
            let col = f64::from(area.left) + half(area.right - area.left) - half(width);
            let col = (col as i32).max(area.left + 5);
            self.text(area.top, col, &format!(" {title} "), color);
        }
    }

    pub fn frame(&mut self, area: Rect, double: bool, color: u8) {
        let frame = if double { gt::B_DOUBLE } else { gt::B_SINGLE };
        let sides = [area.top, area.left, area.bottom, area.right];
        self.gt.frame(&mut std::io::sink(), sides, frame, Some(color), false);
    }

    pub fn shadow(&mut self, area: Rect) {
        self.gt
            .draw_shadow(&mut std::io::sink(), area.top, area.left, area.bottom, area.right, 8);
    }

    pub fn cursor(&mut self, row: i32, col: i32, style: i32) {
        self.gt.set_pos(&mut std::io::sink(), row, col);
        self.gt.set_cursor_style(&mut std::io::sink(), style);
    }

    /// Everything on the screen, to put it back under a closed window.
    pub fn save(&self) -> Vec<u8> {
        self.gt.save(0, 0, self.max_row(), self.max_col())
    }

    pub fn restore(&mut self, saved: &[u8]) {
        let (bottom, right) = (self.max_row(), self.max_col());
        self.gt.rest(&mut std::io::sink(), 0, 0, bottom, right, saved);
    }

    pub fn show(&mut self, out: &mut dyn Write) {
        self.gt.show(out);
    }

    /// Shows the screen and waits for a key; with `seconds` it gives 0
    /// when none came in time.
    pub fn key(&mut self, out: &mut dyn Write, seconds: Option<f64>) -> i32 {
        self.show(out);
        loop {
            let (wait, limit) = match seconds {
                None => (true, 0.0),
                Some(seconds) => (seconds >= 0.01, seconds),
            };
            let key = self.gt.inkey(out, wait, limit, key::INKEY_ALL & !key::INKEY_MOVE);
            if key != 0 || seconds.is_some() {
                return key;
            }
        }
    }

    pub fn mouse(&mut self) -> (i32, i32) {
        self.gt.mouse_pos()
    }
}

/// Moves a selection among `len` items shown on `rows` rows by a key;
/// `false` when the key does not move it.
pub fn move_in_list(key: i32, current: &mut usize, len: usize, rows: usize) -> bool {
    let last = len.saturating_sub(1);
    let page = rows.max(1);
    *current = match key {
        key::UP | gt::mouse::K_MWFORWARD => current.saturating_sub(1),
        key::DOWN | gt::mouse::K_MWBACKWARD => (*current + 1).min(last),
        key::PGUP => current.saturating_sub(page),
        key::PGDN => (*current + page).min(last),
        key::HOME | key::CTRL_HOME | key::CTRL_PGUP => 0,
        key::END | key::CTRL_END | key::CTRL_PGDN => last,
        _ => return false,
    };
    true
}

/// Moves the first shown item so that the current one is visible.
pub fn scroll_to(first: &mut usize, current: usize, len: usize, rows: usize) {
    let rows = rows.max(1);
    if current >= *first + rows {
        *first = current + 1 - rows;
    }
    *first = (*first).min(current).min(len.saturating_sub(1));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_has_frames_and_the_letters_of_the_source() {
        let page = |id| codepage::find(id).unwrap();
        assert_eq!(choose_page(&[page("EN")], &["plain"]).id, "EN");
        assert_eq!(choose_page(&[page("EN")], &["Příliš žluťoučký kůň"]).id, "CS852");
        assert_eq!(choose_page(&[page("CSWIN")], &["plain"]).id, "CS852");
        assert_eq!(choose_page(&[page("CS852")], &["kůň"]).id, "CS852");
    }

    #[test]
    fn lists_scroll() {
        let (mut current, mut first) = (0, 0);
        assert!(move_in_list(key::PGDN, &mut current, 10, 4));
        scroll_to(&mut first, current, 10, 4);
        assert_eq!((current, first), (4, 1));
        assert!(move_in_list(key::END, &mut current, 10, 4));
        scroll_to(&mut first, current, 10, 4);
        assert_eq!((current, first), (9, 6));
        assert!(move_in_list(key::UP, &mut current, 0, 4) && !move_in_list(65, &mut current, 9, 4));
    }
}
