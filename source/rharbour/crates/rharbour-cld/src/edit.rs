//! One line of text being typed: the command line and the input boxes.

use crate::screen::Screen;
use rharbour_runtime::gt::{key, SC_NORMAL, SC_SPECIAL2};

/// Ctrl+Y deletes the line, Ctrl+T the word to the right, as in a GET.
const CTRL_Y: i32 = 25;
const CTRL_T: i32 = 20;

#[derive(Clone, Debug, Default)]
pub struct Line {
    text: Vec<char>,
    at: usize,
    /// First shown character.
    first: usize,
    overwrite: bool,
}

impl Line {
    pub fn new(text: &str) -> Self {
        let mut line = Self::default();
        line.set(text);
        line
    }

    pub fn text(&self) -> String {
        self.text.iter().collect()
    }

    pub fn is_empty(&self) -> bool {
        self.text.iter().all(|c| *c == ' ')
    }

    /// A new text with the cursor behind it.
    pub fn set(&mut self, text: &str) {
        self.text = text.chars().collect();
        self.at = self.text.len();
        self.first = 0;
    }

    /// Edits by a key; `false` when the key does not belong here.
    pub fn key(&mut self, key: i32, screen: &Screen) -> bool {
        match key {
            key::LEFT => self.at = self.at.saturating_sub(1),
            key::RIGHT => self.at = (self.at + 1).min(self.text.len()),
            key::HOME => self.at = 0,
            key::END => self.at = self.text.len(),
            key::INS => self.overwrite = !self.overwrite,
            key::DEL if self.at < self.text.len() => {
                self.text.remove(self.at);
            }
            key::BS if self.at > 0 => {
                self.at -= 1;
                self.text.remove(self.at);
            }
            key::DEL | key::BS => {}
            CTRL_Y => self.set(""),
            CTRL_T => {
                let rest = &self.text[self.at..];
                let word = rest.iter().take_while(|c| **c != ' ').count();
                let spaces = rest[word..].iter().take_while(|c| **c == ' ').count();
                self.text.drain(self.at..self.at + word + spaces);
            }
            _ => match screen.char_of(key) {
                Some(ch) => {
                    if self.overwrite && self.at < self.text.len() {
                        self.text[self.at] = ch;
                    } else {
                        self.text.insert(self.at, ch);
                    }
                    self.at += 1;
                }
                None => return false,
            },
        }
        true
    }

    /// Draws the line on `width` columns; gives the column of the cursor
    /// and its shape.
    pub fn draw(&mut self, screen: &mut Screen, row: i32, col: i32, width: usize, color: u8) -> (i32, i32) {
        let width = width.max(1);
        if self.at < self.first {
            self.first = self.at;
        } else if self.at >= self.first + width {
            self.first = self.at + 1 - width;
        }
        let shown: String = self.text.iter().skip(self.first).collect();
        screen.field(row, col, &shown, width, color);
        let style = if self.overwrite { SC_SPECIAL2 } else { SC_NORMAL };
        (col + (self.at - self.first) as i32, style)
    }
}
