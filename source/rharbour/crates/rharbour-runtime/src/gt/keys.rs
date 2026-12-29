//! The keyboard buffer (`hb_gt_def_Inkey*()` in `source/rtl/hbgtcore.c`)
//! and the key codes of `inkey.ch`.

use std::collections::VecDeque;

/// Key codes of `inkey.ch` used by the runtime and the drivers.
pub mod inkey {
    pub const INKEY_MOVE: i32 = 1;
    pub const INKEY_LDOWN: i32 = 2;
    pub const INKEY_LUP: i32 = 4;
    pub const INKEY_RDOWN: i32 = 8;
    pub const INKEY_RUP: i32 = 16;
    pub const INKEY_MMIDDLE: i32 = 32;
    pub const INKEY_MWHEEL: i32 = 64;
    pub const INKEY_KEYBOARD: i32 = 128;
    pub const INKEY_ALL: i32 = 255;

    pub const UP: i32 = 5;
    pub const DOWN: i32 = 24;
    pub const LEFT: i32 = 19;
    pub const RIGHT: i32 = 4;
    pub const HOME: i32 = 1;
    pub const END: i32 = 6;
    pub const PGUP: i32 = 18;
    pub const PGDN: i32 = 3;
    pub const CTRL_UP: i32 = 397;
    pub const CTRL_DOWN: i32 = 401;
    pub const CTRL_LEFT: i32 = 26;
    pub const CTRL_RIGHT: i32 = 2;
    pub const CTRL_HOME: i32 = 29;
    pub const CTRL_END: i32 = 23;
    pub const CTRL_PGUP: i32 = 31;
    pub const CTRL_PGDN: i32 = 30;
    pub const ALT_UP: i32 = 408;
    pub const ALT_DOWN: i32 = 416;
    pub const ALT_LEFT: i32 = 411;
    pub const ALT_RIGHT: i32 = 413;
    pub const ALT_HOME: i32 = 407;
    pub const ALT_END: i32 = 415;
    pub const ALT_PGUP: i32 = 409;
    pub const ALT_PGDN: i32 = 417;
    pub const ENTER: i32 = 13;
    pub const ESC: i32 = 27;
    pub const CTRL_ENTER: i32 = 10;
    pub const ALT_ENTER: i32 = 284;
    pub const ALT_ESC: i32 = 257;
    pub const INS: i32 = 22;
    pub const DEL: i32 = 7;
    pub const BS: i32 = 8;
    pub const TAB: i32 = 9;
    pub const SH_TAB: i32 = 271;
    pub const CTRL_INS: i32 = 402;
    pub const CTRL_DEL: i32 = 403;
    pub const CTRL_BS: i32 = 127;
    pub const CTRL_TAB: i32 = 404;
    pub const ALT_INS: i32 = 418;
    pub const ALT_DEL: i32 = 419;
    pub const ALT_BS: i32 = 270;
    pub const ALT_TAB: i32 = 421;
    pub const ALT_C: i32 = 302;
    pub const ALT_D: i32 = 288;
    pub const K_MOUSEMOVE: i32 = 1001;

    /// Alt + letter, `A` to `Z` (`K_ALT_A` …).
    pub const ALT_LETTERS: [i32; 26] = [
        286, 304, 302, 288, 274, 289, 290, 291, 279, 292, 293, 294, 306, 305, 280, 281, 272, 275,
        287, 276, 278, 303, 273, 301, 277, 300,
    ];
    /// Alt + digit, `0` to `9`.
    pub const ALT_DIGITS: [i32; 10] = [385, 376, 377, 378, 379, 380, 381, 382, 383, 384];

    /// F1 to F12 without and with Shift, Ctrl and Alt.
    pub const F: [i32; 12] = [28, -1, -2, -3, -4, -5, -6, -7, -8, -9, -40, -41];
    pub const SH_F: [i32; 12] = [-10, -11, -12, -13, -14, -15, -16, -17, -18, -19, -42, -43];
    pub const CTRL_F: [i32; 12] = [-20, -21, -22, -23, -24, -25, -26, -27, -28, -29, -44, -45];
    pub const ALT_F: [i32; 12] = [-30, -31, -32, -33, -34, -35, -36, -37, -38, -39, -46, -47];

    /// The key of Alt with a character, if it has one.
    pub fn alt_char(ch: u8) -> Option<i32> {
        match ch {
            b'a'..=b'z' => Some(ALT_LETTERS[usize::from(ch - b'a')]),
            b'A'..=b'Z' => Some(ALT_LETTERS[usize::from(ch - b'A')]),
            b'0'..=b'9' => Some(ALT_DIGITS[usize::from(ch - b'0')]),
            b'-' => Some(386),
            b'=' => Some(387),
            b'[' => Some(282),
            b']' => Some(283),
            b'\\' => Some(299),
            b';' => Some(295),
            b'\'' => Some(296),
            b',' => Some(307),
            b'.' => Some(308),
            b'/' => Some(309),
            b'`' => Some(297),
            _ => None,
        }
    }
}

/// Typeahead size by default (`HB_DEFAULT_INKEY_BUFSIZE`).
pub const DEFAULT_TYPEAHEAD: usize = 50;

/// What the head of the keyboard buffer holds.
pub enum Check {
    Key(i32),
    /// A zero key or a masked event was taken away.
    Dropped,
    Empty,
}

/// Keys waiting for `Inkey()`: the text of `KEYBOARD` first, then the
/// keys read from the device.
pub struct Keyboard {
    /// `__Keyboard()` text, consumed first (`StrBuffer`).
    text: VecDeque<i32>,
    /// Keys from the device (`inkeyBuffer`); full, the newest replaces the
    /// last one, as in Clipper.
    buffer: VecDeque<i32>,
    capacity: usize,
    last_put: i32,
    /// `LastKey()`.
    pub last: i32,
}

impl Keyboard {
    pub fn new() -> Self {
        Keyboard {
            text: VecDeque::new(),
            buffer: VecDeque::new(),
            capacity: DEFAULT_TYPEAHEAD,
            last_put: 0,
            last: 0,
        }
    }

    /// `hb_gt_def_InkeyPut()`.
    pub fn put(&mut self, key: i32) {
        // Repeated mouse moves are kept once.
        if key == inkey::K_MOUSEMOVE && self.last_put == key && !self.buffer.is_empty() {
            return;
        }
        self.last_put = key;
        // The ring keeps one slot free; a full one overwrites its newest.
        if self.buffer.len() + 1 >= self.capacity.max(2) {
            self.buffer.pop_back();
        }
        self.buffer.push_back(key);
    }

    /// `hb_gt_def_InkeyIns()`: a key before those that wait.
    pub fn insert(&mut self, key: i32) {
        if self.buffer.len() + 1 >= self.capacity.max(2) {
            self.buffer.pop_back();
        }
        self.buffer.push_front(key);
    }

    /// `__Keyboard()` text: `;` becomes Enter.
    pub fn put_text(&mut self, text: &[u8]) {
        self.text.extend(text.iter().map(|&b| {
            if b == b';' {
                inkey::ENTER
            } else {
                i32::from(b)
            }
        }));
    }

    /// `__Keyboard( nKey )`: one key into the text.
    pub fn put_code(&mut self, key: i32) {
        self.text.push_back(key);
    }

    /// `hb_gt_def_InkeyReset()`: empties the buffers and takes the new
    /// typeahead size.
    pub fn reset(&mut self, typeahead: i64) {
        self.text.clear();
        self.buffer.clear();
        self.capacity = (typeahead.max(0) as usize).max(DEFAULT_TYPEAHEAD);
    }

    /// The next key allowed by `mask`; keys the mask filters out are
    /// dropped (`hb_gt_def_InkeyNextCheck()`).
    /// `hb_gt_def_InkeyNextCheck()`: the key at the head of the buffer.
    /// A zero key (`KEYBOARD Chr( 0 )`) or an event outside `mask` is
    /// dropped and gives [`Check::Dropped`].
    pub fn check(&mut self, mask: i32) -> Check {
        if let Some(&key) = self.text.front() {
            if key == 0 {
                self.text.pop_front();
                return Check::Dropped;
            }
            return Check::Key(key);
        }
        match self.buffer.front() {
            None => Check::Empty,
            Some(&key) if filter(key, mask) => Check::Key(key),
            Some(_) => {
                self.buffer.pop_front();
                Check::Dropped
            }
        }
    }

    /// The next key without taking it (`NextKey()`): 0 when the head of
    /// the buffer was dropped.
    pub fn peek(&mut self, mask: i32) -> Option<i32> {
        match self.check(mask) {
            Check::Key(key) => Some(key),
            _ => None,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty() && self.buffer.is_empty()
    }

    pub fn pop(&mut self) {
        if self.text.pop_front().is_none() {
            self.buffer.pop_front();
        }
    }
}

impl Default for Keyboard {
    fn default() -> Self {
        Self::new()
    }
}

/// `hb_gt_def_InkeyFilter()`: whether `mask` lets the key through.
pub fn filter(key: i32, mask: i32) -> bool {
    use inkey::*;
    let kind = match key {
        1001 | 1011 | 1012 | 1013 | 1016 => INKEY_MOVE,
        1002 | 1006 => INKEY_LDOWN,
        1003 => INKEY_LUP,
        1004 | 1007 => INKEY_RDOWN,
        1005 => INKEY_RUP,
        1008..=1010 => INKEY_MMIDDLE,
        1014 | 1015 => INKEY_MWHEEL,
        _ => INKEY_KEYBOARD,
    };
    kind & mask != 0 && key != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_comes_first_and_semicolon_is_enter() {
        let mut keys = Keyboard::new();
        keys.put(65);
        keys.put_text(b"x;");
        assert_eq!(keys.peek(inkey::INKEY_ALL), Some(120));
        keys.pop();
        assert_eq!(keys.peek(inkey::INKEY_ALL), Some(13));
        keys.pop();
        assert_eq!(keys.peek(inkey::INKEY_ALL), Some(65));
    }

    #[test]
    fn mask_drops_mouse_events() {
        let mut keys = Keyboard::new();
        keys.put(1002);
        keys.put(66);
        assert_eq!(keys.peek(inkey::INKEY_KEYBOARD), None);
        assert_eq!(keys.peek(inkey::INKEY_KEYBOARD), Some(66));
    }
}
