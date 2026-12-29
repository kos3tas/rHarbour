//! Mouse state of a device driver and the `Inkey()` codes of its events
//! (as the mouse of xHarbour's GTTRM and GTWIN: a move, the wheel, then
//! the buttons that changed; a press soon after the last press of the
//! same button is a double click).

use super::keys::inkey as k;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

pub const LEFT: u8 = 1;
pub const RIGHT: u8 = 2;
pub const MIDDLE: u8 = 4;

/// Default double click time of xHarbour (`iDoubleClickSpeed`).
pub const DOUBLE_CLICK_MS: i32 = 168;

pub struct Mouse {
    pub row: i32,
    pub col: i32,
    /// Double click time in milliseconds (`MDblClk()`).
    pub double_ms: i32,
    buttons: u8,
    last_press: [Option<Instant>; 3],
    keys: VecDeque<i32>,
}

impl Mouse {
    pub fn new() -> Self {
        Mouse {
            row: 0,
            col: 0,
            double_ms: DOUBLE_CLICK_MS,
            buttons: 0,
            last_press: [None; 3],
            keys: VecDeque::new(),
        }
    }

    /// One report of the device: the position, the buttons held now and
    /// a wheel turn (positive: forward).
    pub fn report(&mut self, row: i32, col: i32, buttons: u8, wheel: i32) {
        if (row, col) != (self.row, self.col) {
            self.row = row;
            self.col = col;
            self.keys.push_back(k::K_MOUSEMOVE);
        }
        if wheel > 0 {
            self.keys.push_back(K_MWFORWARD);
        } else if wheel < 0 {
            self.keys.push_back(K_MWBACKWARD);
        }
        let buttons_keys = [
            (LEFT, K_LBUTTONDOWN, K_LDBLCLK, K_LBUTTONUP),
            (RIGHT, K_RBUTTONDOWN, K_RDBLCLK, K_RBUTTONUP),
            (MIDDLE, K_MBUTTONDOWN, K_MDBLCLK, K_MBUTTONUP),
        ];
        for (index, (bit, down, double, up)) in buttons_keys.into_iter().enumerate() {
            if (buttons ^ self.buttons) & bit == 0 {
                continue;
            }
            if buttons & bit != 0 {
                let now = Instant::now();
                let limit = Duration::from_millis(self.double_ms.max(0) as u64);
                let is_double = self.last_press[index]
                    .is_some_and(|last| now.duration_since(last) <= limit);
                self.last_press[index] = Some(now);
                self.keys.push_back(if is_double { double } else { down });
            } else {
                self.keys.push_back(up);
            }
        }
        self.buttons = buttons;
    }

    pub fn next_key(&mut self) -> Option<i32> {
        self.keys.pop_front()
    }

    /// `hb_mouseButtonState()`: 0 left, 1 right, 2 middle.
    pub fn button_down(&self, button: i32) -> bool {
        let bit = match button {
            0 => LEFT,
            1 => RIGHT,
            2 => MIDDLE,
            _ => 0,
        };
        self.buttons & bit != 0
    }
}

impl Default for Mouse {
    fn default() -> Self {
        Self::new()
    }
}

pub const K_LBUTTONDOWN: i32 = 1002;
pub const K_LBUTTONUP: i32 = 1003;
pub const K_RBUTTONDOWN: i32 = 1004;
pub const K_RBUTTONUP: i32 = 1005;
pub const K_LDBLCLK: i32 = 1006;
pub const K_RDBLCLK: i32 = 1007;
pub const K_MBUTTONDOWN: i32 = 1008;
pub const K_MBUTTONUP: i32 = 1009;
pub const K_MDBLCLK: i32 = 1010;
pub const K_MWFORWARD: i32 = 1014;
pub const K_MWBACKWARD: i32 = 1015;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_then_buttons_and_double_click() {
        let mut m = Mouse::new();
        m.report(3, 5, LEFT, 0);
        assert_eq!(m.next_key(), Some(k::K_MOUSEMOVE));
        assert_eq!(m.next_key(), Some(K_LBUTTONDOWN));
        assert!(m.button_down(0));
        m.report(3, 5, 0, 0);
        assert_eq!(m.next_key(), Some(K_LBUTTONUP));
        m.report(3, 5, LEFT, 0);
        assert_eq!(m.next_key(), Some(K_LDBLCLK));
        m.report(3, 5, LEFT, -1);
        assert_eq!(m.next_key(), Some(K_MWBACKWARD));
        assert_eq!(m.next_key(), None);
    }
}
