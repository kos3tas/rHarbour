//! The Unix terminal driver: ANSI sequences for output, raw mode input
//! with the escape sequences of xterm-like terminals and the Linux
//! console. Characters go out as UTF-8.

use super::glyphs::{byte_of, glyph};
use super::keys::inkey as k;
use super::mouse::{self, Mouse};
use super::{Cell, Device, SC_NONE};
use crate::codepage::Codepage;
use std::collections::VecDeque;
use std::ffi::{c_int, c_short, c_ulong, c_void};
use std::io::{self, Write};

/// `struct termios`, kept opaque: its size and layout differ between
/// systems, `cfmakeraw()` does the changes.
#[repr(C, align(8))]
#[derive(Clone, Copy)]
pub(crate) struct Termios(pub(crate) [u8; 256]);

#[repr(C)]
struct WinSize {
    rows: u16,
    cols: u16,
    x_pixels: u16,
    y_pixels: u16,
}

#[repr(C)]
struct PollFd {
    fd: c_int,
    events: c_short,
    revents: c_short,
}

#[cfg(any(target_os = "linux", target_os = "android"))]
type NfdsT = c_ulong;
#[cfg(not(any(target_os = "linux", target_os = "android")))]
type NfdsT = std::ffi::c_uint;

#[cfg(any(target_os = "linux", target_os = "android"))]
const TIOCGWINSZ: c_ulong = 0x5413;
#[cfg(not(any(target_os = "linux", target_os = "android")))]
const TIOCGWINSZ: c_ulong = 0x4008_7468;

const POLLIN: c_short = 1;
const TCSANOW: c_int = 0;

extern "C" {
    fn isatty(fd: c_int) -> c_int;
    fn tcgetattr(fd: c_int, termios: *mut Termios) -> c_int;
    fn tcsetattr(fd: c_int, action: c_int, termios: *const Termios) -> c_int;
    fn cfmakeraw(termios: *mut Termios);
    fn ioctl(fd: c_int, request: c_ulong, ...) -> c_int;
    fn poll(fds: *mut PollFd, nfds: NfdsT, timeout: c_int) -> c_int;
    fn read(fd: c_int, buf: *mut c_void, count: usize) -> isize;
}

/// DOS color numbers to ANSI ones.
const ANSI: [u8; 8] = [0, 4, 2, 6, 1, 5, 3, 7];

/// How long the rest of an escape sequence may take.
const SEQUENCE_MS: u64 = 40;

pub struct Trm {
    saved: Option<Termios>,
    rows: i32,
    cols: i32,
    /// The color the terminal draws with now.
    color: Option<u8>,
    input: VecDeque<u8>,
    text: Vec<u8>,
    /// The column of the terminal cursor (`iCol` of GTTRM).
    term_col: i32,
    mouse: Mouse,
}

impl Trm {
    /// The terminal, when standard input and output are one.
    pub fn open() -> Option<Trm> {
        // SAFETY: isatty() only reads the descriptor numbers.
        if unsafe { isatty(0) == 0 || isatty(1) == 0 } {
            return None;
        }
        let mut size = WinSize {
            rows: 0,
            cols: 0,
            x_pixels: 0,
            y_pixels: 0,
        };
        // SAFETY: TIOCGWINSZ fills a `struct winsize`.
        let ok = unsafe { ioctl(1, TIOCGWINSZ, &mut size as *mut WinSize) } == 0;
        let (rows, cols) = if ok && size.rows > 0 && size.cols > 0 {
            (i32::from(size.rows), i32::from(size.cols))
        } else {
            (25, 80)
        };
        Some(Trm {
            saved: None,
            rows,
            cols,
            color: None,
            input: VecDeque::new(),
            text: Vec::new(),
            term_col: 0,
            mouse: Mouse::new(),
        })
    }

    /// Reads what standard input has, waiting at most `wait_ms`
    /// milliseconds (`None`: not at all, `u64::MAX`: for ever).
    fn fill(&mut self, wait_ms: Option<u64>) -> bool {
        let timeout = match wait_ms {
            None => 0,
            Some(ms) => ms.min(i32::MAX as u64) as c_int,
        };
        let mut fd = PollFd {
            fd: 0,
            events: POLLIN,
            revents: 0,
        };
        // SAFETY: one valid pollfd.
        if unsafe { poll(&mut fd, 1, timeout) } <= 0 {
            return false;
        }
        let mut buf = [0u8; 256];
        // SAFETY: the buffer is valid for its length.
        let n = unsafe { read(0, buf.as_mut_ptr().cast(), buf.len()) };
        if n <= 0 {
            return false;
        }
        self.input.extend(&buf[..n as usize]);
        true
    }

    /// One key from the bytes read, when they hold a whole one.
    fn parse(&mut self, page: &Codepage) -> Option<i32> {
        let first = *self.input.front()?;
        if first == 0x1B {
            if self.input.len() == 1 && !self.fill(Some(SEQUENCE_MS)) {
                self.input.pop_front();
                return Some(k::ESC);
            }
            return self.escape();
        }
        if first < 0x80 {
            self.input.pop_front();
            return Some(match first {
                0x7F => k::BS,
                0x08 => k::CTRL_BS,
                0x00 => return None,
                _ => i32::from(first),
            });
        }
        // UTF-8: the character in the code page of the program.
        let len = match first {
            0xC0..=0xDF => 2,
            0xE0..=0xEF => 3,
            0xF0..=0xF7 => 4,
            _ => 1,
        };
        while self.input.len() < len && self.fill(Some(SEQUENCE_MS)) {}
        let bytes: Vec<u8> = self.input.drain(..len.min(self.input.len())).collect();
        let ch = std::str::from_utf8(&bytes).ok()?.chars().next()?;
        byte_of(ch, page).map(i32::from)
    }

    /// An escape sequence; the input starts with ESC and has more.
    fn escape(&mut self) -> Option<i32> {
        // Wait a moment for the whole sequence.
        let mut sequence_end = self.sequence_len();
        while sequence_end.is_none() && self.fill(Some(SEQUENCE_MS)) {
            sequence_end = self.sequence_len();
        }
        let Some(len) = sequence_end else {
            // An incomplete sequence: Esc alone.
            self.input.pop_front();
            return Some(k::ESC);
        };
        let bytes: Vec<u8> = self.input.drain(..len).collect();
        if let Some(report) = mouse_report(&bytes) {
            self.mouse_event(report);
            return Some(self.mouse.next_key().unwrap_or(0));
        }
        Some(decode_escape(&bytes).unwrap_or(0))
    }

    /// Updates the mouse with a report of the terminal.
    fn mouse_event(&mut self, (code, x, y, release): (i32, i32, i32, bool)) {
        let (row, col) = (y - 1, x - 1);
        let mut buttons = 0;
        for (index, bit) in [(0, mouse::LEFT), (1, mouse::RIGHT), (2, mouse::MIDDLE)] {
            if self.mouse.button_down(index) {
                buttons |= bit;
            }
        }
        let mut wheel = 0;
        if code & 64 != 0 {
            wheel = if code & 1 == 0 { 1 } else { -1 };
        } else if code & 32 == 0 {
            let bit = match code & 3 {
                0 => mouse::LEFT,
                1 => mouse::MIDDLE,
                2 => mouse::RIGHT,
                // X10 release: no button named.
                _ => {
                    buttons = 0;
                    0
                }
            };
            if release {
                buttons &= !bit;
            } else {
                buttons |= bit;
            }
        }
        self.mouse.report(row, col, buttons, wheel);
    }

    /// Length of the escape sequence at the start of the input, if it is
    /// complete.
    fn sequence_len(&self) -> Option<usize> {
        let b: Vec<u8> = self.input.iter().copied().take(32).collect();
        match b.get(1)? {
            b'[' => {
                // Linux console F1-F5: ESC [ [ A..E.
                if b.get(2) == Some(&b'[') {
                    return b.get(3).map(|_| 4);
                }
                // X10 mouse report: ESC [ M and three bytes.
                if b.get(2) == Some(&b'M') {
                    return (b.len() >= 6).then_some(6);
                }
                let end = b[2..].iter().position(|c| (0x40..=0x7E).contains(c))?;
                Some(end + 3)
            }
            b'O' => b.get(2).map(|_| 3),
            _ => Some(2),
        }
    }
}

/// A mouse report: SGR (`ESC [ < b ; x ; y M|m`) or X10 (`ESC [ M b x y`)
/// as button code, column, row (from 1) and release.
fn mouse_report(seq: &[u8]) -> Option<(i32, i32, i32, bool)> {
    if seq.len() == 6 && seq[2] == b'M' {
        let byte = |i: usize| i32::from(seq[i]) - 32;
        return Some((byte(3), byte(4), byte(5), false));
    }
    if seq.get(2) != Some(&b'<') {
        return None;
    }
    let fin = *seq.last()?;
    if fin != b'M' && fin != b'm' {
        return None;
    }
    let text = std::str::from_utf8(&seq[3..seq.len() - 1]).ok()?;
    let mut parts = text.split(';').map(|p| p.parse::<i32>().ok());
    let (code, x, y) = (parts.next()??, parts.next()??, parts.next()??);
    Some((code, x, y, fin == b'm'))
}

/// The key of a whole escape sequence.
fn decode_escape(seq: &[u8]) -> Option<i32> {
    match seq[1] {
        b'[' if seq.get(2) == Some(&b'[') => match seq[3] {
            b'A'..=b'E' => Some(k::F[usize::from(seq[3] - b'A')]),
            _ => None,
        },
        b'[' => {
            let fin = *seq.last()?;
            let params: Vec<i32> = std::str::from_utf8(&seq[2..seq.len() - 1])
                .ok()?
                .split(';')
                .map(|p| p.parse().unwrap_or(0))
                .collect();
            let modifier = params.get(1).copied().unwrap_or(1).max(1) - 1;
            let mods = Mods {
                shift: modifier & 1 != 0,
                alt: modifier & 2 != 0,
                ctrl: modifier & 4 != 0,
            };
            match fin {
                b'A' => Some(mods.pick(k::UP, k::CTRL_UP, k::ALT_UP)),
                b'B' => Some(mods.pick(k::DOWN, k::CTRL_DOWN, k::ALT_DOWN)),
                b'C' => Some(mods.pick(k::RIGHT, k::CTRL_RIGHT, k::ALT_RIGHT)),
                b'D' => Some(mods.pick(k::LEFT, k::CTRL_LEFT, k::ALT_LEFT)),
                b'H' => Some(mods.pick(k::HOME, k::CTRL_HOME, k::ALT_HOME)),
                b'F' => Some(mods.pick(k::END, k::CTRL_END, k::ALT_END)),
                b'Z' => Some(k::SH_TAB),
                b'P'..=b'S' => Some(mods.function(usize::from(fin - b'P'))),
                b'~' => match params.first().copied().unwrap_or(0) {
                    1 | 7 => Some(mods.pick(k::HOME, k::CTRL_HOME, k::ALT_HOME)),
                    2 => Some(mods.pick(k::INS, k::CTRL_INS, k::ALT_INS)),
                    3 => Some(mods.pick(k::DEL, k::CTRL_DEL, k::ALT_DEL)),
                    4 | 8 => Some(mods.pick(k::END, k::CTRL_END, k::ALT_END)),
                    5 => Some(mods.pick(k::PGUP, k::CTRL_PGUP, k::ALT_PGUP)),
                    6 => Some(mods.pick(k::PGDN, k::CTRL_PGDN, k::ALT_PGDN)),
                    n @ 11..=15 => Some(mods.function((n - 11) as usize)),
                    n @ 17..=21 => Some(mods.function((n - 12) as usize)),
                    23 => Some(mods.function(10)),
                    24 => Some(mods.function(11)),
                    _ => None,
                },
                _ => None,
            }
        }
        b'O' => match seq[2] {
            b'A' => Some(k::UP),
            b'B' => Some(k::DOWN),
            b'C' => Some(k::RIGHT),
            b'D' => Some(k::LEFT),
            b'H' => Some(k::HOME),
            b'F' => Some(k::END),
            c @ b'P'..=b'S' => Some(k::F[usize::from(c - b'P')]),
            _ => None,
        },
        // Alt + key comes as Esc and the key.
        0x1B => Some(k::ESC),
        0x0D => Some(k::ALT_ENTER),
        0x7F | 0x08 => Some(k::ALT_BS),
        0x09 => Some(k::ALT_TAB),
        c => k::alt_char(c),
    }
}

struct Mods {
    shift: bool,
    alt: bool,
    ctrl: bool,
}

impl Mods {
    /// Clipper has no Shift variants of the cursor keys.
    fn pick(&self, plain: i32, ctrl: i32, alt: i32) -> i32 {
        if self.ctrl {
            ctrl
        } else if self.alt {
            alt
        } else {
            plain
        }
    }

    fn function(&self, n: usize) -> i32 {
        if self.ctrl {
            k::CTRL_F[n]
        } else if self.alt {
            k::ALT_F[n]
        } else if self.shift {
            k::SH_F[n]
        } else {
            k::F[n]
        }
    }
}

impl Device for Trm {
    fn name(&self) -> &'static str {
        "TRM"
    }

    fn description(&self) -> &'static str {
        "rHarbour Terminal: ANSI terminal"
    }

    fn size(&self) -> (i32, i32) {
        (self.rows, self.cols)
    }

    fn init(
        &mut self,
        out: &mut dyn Write,
        _page: &Codepage,
    ) -> io::Result<Option<(Vec<Cell>, i32, i32)>> {
        let mut termios = Termios([0; 256]);
        // SAFETY: the buffer is larger than any `struct termios`.
        if unsafe { tcgetattr(0, &mut termios) } == 0 {
            self.saved = Some(termios);
            let mut raw = termios;
            // SAFETY: as above.
            unsafe {
                cfmakeraw(&mut raw);
                tcsetattr(0, TCSANOW, &raw);
            }
        }
        // Mouse: button events with motion (1002), SGR reports (1006).
        out.write_all(b"\x1b[0m\x1b[2J\x1b[?1002h\x1b[?1006h")?;
        Ok(None)
    }

    fn put(
        &mut self,
        out: &mut dyn Write,
        row: i32,
        col: i32,
        cells: &[Cell],
        page: &Codepage,
    ) -> io::Result<()> {
        self.text.clear();
        let _ = write!(self.text, "\x1b[{};{}H", row + 1, col + 1);
        for cell in cells {
            if self.color != Some(cell.color) {
                self.color = Some(cell.color);
                let fg = cell.color & 0x07;
                let bg = (cell.color >> 4) & 0x07;
                let bright_fg = cell.color & 0x08 != 0;
                let bright_bg = cell.color & 0x80 != 0;
                let _ = write!(
                    self.text,
                    "\x1b[0;{};{}m",
                    if bright_fg { 90 } else { 30 } + ANSI[usize::from(fg)],
                    if bright_bg { 100 } else { 40 } + ANSI[usize::from(bg)]
                );
            }
            let mut buf = [0u8; 4];
            self.text
                .extend_from_slice(glyph(cell.ch, page).encode_utf8(&mut buf).as_bytes());
        }
        self.term_col = (col + cells.len() as i32).min(self.cols - 1);
        out.write_all(&self.text)
    }

    fn cursor(&mut self, out: &mut dyn Write, row: i32, col: i32, style: i32) -> io::Result<()> {
        if style == SC_NONE {
            out.write_all(b"\x1b[?25l")
        } else {
            self.term_col = col;
            write!(out, "\x1b[{};{}H\x1b[?25h", row + 1, col + 1)
        }
    }

    fn flush(&mut self, out: &mut dyn Write) -> io::Result<()> {
        out.flush()
    }

    fn read_key(&mut self, wait_ms: Option<u64>, page: &Codepage) -> Option<i32> {
        loop {
            if let Some(key) = self.mouse.next_key() {
                return Some(key);
            }
            if self.input.is_empty() && !self.fill(wait_ms) {
                return None;
            }
            if let Some(key) = self.parse(page) {
                if key != 0 {
                    return Some(key);
                }
            }
            if self.input.is_empty() && wait_ms.is_none() {
                return None;
            }
        }
    }

    fn bell(&mut self, out: &mut dyn Write) -> io::Result<()> {
        out.write_all(&[7])
    }

    fn mouse(&mut self) -> Option<&mut Mouse> {
        Some(&mut self.mouse)
    }

    fn exit(&mut self, out: &mut dyn Write) -> io::Result<()> {
        out.write_all(b"\x1b[?1006l\x1b[?1002l\x1b[0m\x1b[?25h")?;
        // The shell prompt starts on a line of its own.
        if self.term_col > 0 {
            out.write_all(b"\n\r")?;
        }
        out.flush()?;
        if let Some(saved) = &self.saved {
            // SAFETY: restores the attributes read in init().
            unsafe {
                tcsetattr(0, TCSANOW, saved);
            }
        }
        self.color = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_sequences() {
        assert_eq!(decode_escape(b"\x1b[A"), Some(k::UP));
        assert_eq!(decode_escape(b"\x1b[1;5C"), Some(k::CTRL_RIGHT));
        assert_eq!(decode_escape(b"\x1b[5~"), Some(k::PGUP));
        assert_eq!(decode_escape(b"\x1b[6;5~"), Some(k::CTRL_PGDN));
        assert_eq!(decode_escape(b"\x1bOP"), Some(28));
        assert_eq!(decode_escape(b"\x1b[15;2~"), Some(-14));
        assert_eq!(decode_escape(b"\x1b[24~"), Some(-41));
        assert_eq!(decode_escape(b"\x1b[[A"), Some(28));
        assert_eq!(decode_escape(b"\x1bx"), Some(301));
        assert_eq!(decode_escape(b"\x1b[Z"), Some(k::SH_TAB));
    }
}
