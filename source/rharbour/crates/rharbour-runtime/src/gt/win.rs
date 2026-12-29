//! The Windows console driver: the screen is written with
//! `WriteConsoleOutputW()`, keys come from `ReadConsoleInputW()`.

use super::glyphs::{byte_of, glyph};
use super::keys::inkey as k;
use super::mouse::{self, Mouse};
use super::{Cell, Device, SC_NONE};
use crate::codepage::Codepage;
use std::ffi::c_void;
use std::io::{self, Write};

type Handle = *mut c_void;

const STD_INPUT_HANDLE: u32 = -10i32 as u32;
const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
const ENABLE_PROCESSED_INPUT: u32 = 0x0001;
const ENABLE_LINE_INPUT: u32 = 0x0002;
const ENABLE_ECHO_INPUT: u32 = 0x0004;
const ENABLE_MOUSE_INPUT: u32 = 0x0010;
const ENABLE_QUICK_EDIT_MODE: u32 = 0x0040;
const ENABLE_EXTENDED_FLAGS: u32 = 0x0080;
const KEY_EVENT: u16 = 0x0001;
const MOUSE_EVENT: u16 = 0x0002;
const MOUSE_WHEELED: u32 = 0x0004;
const WAIT_OBJECT_0: u32 = 0;
const INFINITE: u32 = 0xFFFF_FFFF;

const RIGHT_ALT_PRESSED: u32 = 0x0001;
const LEFT_ALT_PRESSED: u32 = 0x0002;
const RIGHT_CTRL_PRESSED: u32 = 0x0004;
const LEFT_CTRL_PRESSED: u32 = 0x0008;
const SHIFT_PRESSED: u32 = 0x0010;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Coord {
    x: i16,
    y: i16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct SmallRect {
    left: i16,
    top: i16,
    right: i16,
    bottom: i16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct BufferInfo {
    size: Coord,
    cursor: Coord,
    attributes: u16,
    window: SmallRect,
    maximum: Coord,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct CharInfo {
    ch: u16,
    attributes: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CursorInfo {
    size: u32,
    visible: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct KeyEvent {
    key_down: i32,
    repeat: u16,
    virtual_key: u16,
    scan_code: u16,
    ch: u16,
    control: u32,
}

/// `MOUSE_EVENT_RECORD`: shares the union of [`InputRecord`] with
/// [`KeyEvent`] (both 16 bytes, aligned to 4).
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct MouseEvent {
    position: Coord,
    buttons: u32,
    control: u32,
    flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct InputRecord {
    kind: u16,
    _pad: u16,
    key: KeyEvent,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetStdHandle(which: u32) -> Handle;
    fn GetConsoleMode(handle: Handle, mode: *mut u32) -> i32;
    fn SetConsoleMode(handle: Handle, mode: u32) -> i32;
    fn GetConsoleScreenBufferInfo(handle: Handle, info: *mut BufferInfo) -> i32;
    fn WriteConsoleOutputW(
        handle: Handle,
        buffer: *const CharInfo,
        size: Coord,
        at: Coord,
        region: *mut SmallRect,
    ) -> i32;
    fn ReadConsoleOutputW(
        handle: Handle,
        buffer: *mut CharInfo,
        size: Coord,
        at: Coord,
        region: *mut SmallRect,
    ) -> i32;
    fn SetConsoleCursorPosition(handle: Handle, at: Coord) -> i32;
    fn GetConsoleCursorInfo(handle: Handle, info: *mut CursorInfo) -> i32;
    fn SetConsoleCursorInfo(handle: Handle, info: *const CursorInfo) -> i32;
    fn ReadConsoleInputW(handle: Handle, buffer: *mut InputRecord, len: u32, read: *mut u32)
        -> i32;
    fn GetNumberOfConsoleInputEvents(handle: Handle, count: *mut u32) -> i32;
    fn WaitForSingleObject(handle: Handle, ms: u32) -> u32;
    fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
    fn Beep(frequency: u32, duration: u32) -> i32;
}

/// Virtual key codes.
mod vk {
    pub const BACK: u16 = 0x08;
    pub const TAB: u16 = 0x09;
    pub const RETURN: u16 = 0x0D;
    pub const ESCAPE: u16 = 0x1B;
    pub const PRIOR: u16 = 0x21;
    pub const NEXT: u16 = 0x22;
    pub const END: u16 = 0x23;
    pub const HOME: u16 = 0x24;
    pub const LEFT: u16 = 0x25;
    pub const UP: u16 = 0x26;
    pub const RIGHT: u16 = 0x27;
    pub const DOWN: u16 = 0x28;
    pub const INSERT: u16 = 0x2D;
    pub const DELETE: u16 = 0x2E;
    pub const F1: u16 = 0x70;
    pub const F12: u16 = 0x7B;
}

pub struct Win {
    output: Handle,
    input: Handle,
    input_mode: u32,
    cursor: Option<CursorInfo>,
    window: SmallRect,
    rows: i32,
    cols: i32,
    mouse: Mouse,
}

impl Win {
    /// The console, when standard input and output are one.
    pub fn open() -> Option<Win> {
        // SAFETY: plain Win32 calls with valid out pointers.
        unsafe {
            let output = GetStdHandle(STD_OUTPUT_HANDLE);
            let input = GetStdHandle(STD_INPUT_HANDLE);
            let mut mode = 0;
            if GetConsoleMode(output, &mut mode) == 0 {
                return None;
            }
            let mut input_mode = 0;
            if GetConsoleMode(input, &mut input_mode) == 0 {
                return None;
            }
            let mut info = BufferInfo::default();
            if GetConsoleScreenBufferInfo(output, &mut info) == 0 {
                return None;
            }
            let rows = i32::from(info.window.bottom - info.window.top) + 1;
            let cols = i32::from(info.window.right - info.window.left) + 1;
            Some(Win {
                output,
                input,
                input_mode,
                cursor: None,
                window: info.window,
                rows,
                cols,
                mouse: Mouse::new(),
            })
        }
    }

    /// Updates the mouse with a console mouse record.
    fn mouse_event(&mut self, event: &MouseEvent) {
        let row = i32::from(event.position.y - self.window.top);
        let col = i32::from(event.position.x - self.window.left);
        let mut wheel = 0;
        if event.flags & MOUSE_WHEELED != 0 {
            // The high word is the signed distance.
            wheel = if (event.buttons as i32) >> 16 > 0 { 1 } else { -1 };
        }
        let mut buttons = 0;
        // FROM_LEFT_1ST_BUTTON, RIGHTMOST_BUTTON, FROM_LEFT_2ND_BUTTON.
        for (flag, bit) in [(1, mouse::LEFT), (2, mouse::RIGHT), (4, mouse::MIDDLE)] {
            if event.buttons & flag != 0 {
                buttons |= bit;
            }
        }
        if wheel != 0 {
            // A wheel record does not report the buttons.
            for (index, bit) in [(0, mouse::LEFT), (1, mouse::RIGHT), (2, mouse::MIDDLE)] {
                if self.mouse.button_down(index) {
                    buttons |= bit;
                } else {
                    buttons &= !bit;
                }
            }
        }
        self.mouse.report(row, col, buttons, wheel);
    }

    fn translate(&self, event: &KeyEvent, page: &Codepage) -> Option<i32> {
        let control = event.control;
        let alt = control & (LEFT_ALT_PRESSED | RIGHT_ALT_PRESSED) != 0;
        let ctrl = control & (LEFT_CTRL_PRESSED | RIGHT_CTRL_PRESSED) != 0;
        let shift = control & SHIFT_PRESSED != 0;
        // AltGr is Ctrl + right Alt: it types characters.
        let alt_gr = control & RIGHT_ALT_PRESSED != 0 && control & LEFT_CTRL_PRESSED != 0;
        let pick = |plain: i32, c: i32, a: i32| {
            if ctrl && !alt_gr {
                c
            } else if alt && !alt_gr {
                a
            } else {
                plain
            }
        };
        let key = match event.virtual_key {
            vk::UP => pick(k::UP, k::CTRL_UP, k::ALT_UP),
            vk::DOWN => pick(k::DOWN, k::CTRL_DOWN, k::ALT_DOWN),
            vk::LEFT => pick(k::LEFT, k::CTRL_LEFT, k::ALT_LEFT),
            vk::RIGHT => pick(k::RIGHT, k::CTRL_RIGHT, k::ALT_RIGHT),
            vk::HOME => pick(k::HOME, k::CTRL_HOME, k::ALT_HOME),
            vk::END => pick(k::END, k::CTRL_END, k::ALT_END),
            vk::PRIOR => pick(k::PGUP, k::CTRL_PGUP, k::ALT_PGUP),
            vk::NEXT => pick(k::PGDN, k::CTRL_PGDN, k::ALT_PGDN),
            vk::INSERT => pick(k::INS, k::CTRL_INS, k::ALT_INS),
            vk::DELETE => pick(k::DEL, k::CTRL_DEL, k::ALT_DEL),
            vk::BACK => pick(k::BS, k::CTRL_BS, k::ALT_BS),
            vk::RETURN => pick(k::ENTER, k::CTRL_ENTER, k::ALT_ENTER),
            vk::ESCAPE => pick(k::ESC, k::ESC, k::ALT_ESC),
            vk::TAB if shift => k::SH_TAB,
            vk::TAB => pick(k::TAB, k::CTRL_TAB, k::ALT_TAB),
            f @ vk::F1..=vk::F12 => {
                let n = usize::from(f - vk::F1);
                if ctrl {
                    k::CTRL_F[n]
                } else if alt {
                    k::ALT_F[n]
                } else if shift {
                    k::SH_F[n]
                } else {
                    k::F[n]
                }
            }
            _ => {
                if alt && !alt_gr {
                    // Alt + letter or digit by the key, whatever the layout
                    // types.
                    let code = event.virtual_key;
                    let ch = match code {
                        0x30..=0x39 | 0x41..=0x5A => code as u8,
                        _ => char::from_u32(u32::from(event.ch))
                            .filter(char::is_ascii)
                            .map_or(0, |c| c as u8),
                    };
                    return k::alt_char(ch);
                }
                if event.ch == 0 {
                    return None;
                }
                let ch = char::from_u32(u32::from(event.ch))?;
                return byte_of(ch, page).map(i32::from);
            }
        };
        Some(key)
    }
}

impl Device for Win {
    fn name(&self) -> &'static str {
        "WIN"
    }

    fn description(&self) -> &'static str {
        "rHarbour Terminal: Windows console"
    }

    fn size(&self) -> (i32, i32) {
        (self.rows, self.cols)
    }

    fn init(
        &mut self,
        _out: &mut dyn Write,
        page: &Codepage,
    ) -> io::Result<Option<(Vec<Cell>, i32, i32)>> {
        // SAFETY: the handles are console handles checked in open().
        unsafe {
            let raw = (self.input_mode
                & !(ENABLE_LINE_INPUT
                    | ENABLE_ECHO_INPUT
                    | ENABLE_PROCESSED_INPUT
                    | ENABLE_QUICK_EDIT_MODE))
                | ENABLE_MOUSE_INPUT
                | ENABLE_EXTENDED_FLAGS;
            SetConsoleMode(self.input, raw);
            let mut cursor = CursorInfo {
                size: 25,
                visible: 1,
            };
            if GetConsoleCursorInfo(self.output, &mut cursor) != 0 {
                self.cursor = Some(cursor);
            }
            // The screen starts with what the console shows.
            let count = (self.rows * self.cols) as usize;
            let mut buffer = vec![CharInfo::default(); count];
            let mut region = self.window;
            let size = Coord {
                x: self.cols as i16,
                y: self.rows as i16,
            };
            let mut info = BufferInfo::default();
            GetConsoleScreenBufferInfo(self.output, &mut info);
            if ReadConsoleOutputW(
                self.output,
                buffer.as_mut_ptr(),
                size,
                Coord::default(),
                &mut region,
            ) == 0
            {
                return Ok(None);
            }
            let cells = buffer
                .iter()
                .map(|c| Cell {
                    ch: char::from_u32(u32::from(c.ch))
                        .and_then(|ch| byte_of(ch, page))
                        .unwrap_or(b' '),
                    color: c.attributes as u8,
                    attr: 0,
                })
                .collect();
            let row = i32::from(info.cursor.y - self.window.top);
            let col = i32::from(info.cursor.x - self.window.left);
            Ok(Some((cells, row, col)))
        }
    }

    fn put(
        &mut self,
        out: &mut dyn Write,
        row: i32,
        col: i32,
        cells: &[Cell],
        page: &Codepage,
    ) -> io::Result<()> {
        // Standard output written before must come first.
        out.flush()?;
        let buffer: Vec<CharInfo> = cells
            .iter()
            .map(|c| CharInfo {
                ch: {
                    let mut units = [0u16; 2];
                    glyph(c.ch, page).encode_utf16(&mut units)[0]
                },
                attributes: u16::from(c.color),
            })
            .collect();
        let mut region = SmallRect {
            left: self.window.left + col as i16,
            top: self.window.top + row as i16,
            right: self.window.left + (col + cells.len() as i32 - 1) as i16,
            bottom: self.window.top + row as i16,
        };
        let size = Coord {
            x: cells.len() as i16,
            y: 1,
        };
        // SAFETY: the buffer holds `size` cells.
        unsafe {
            WriteConsoleOutputW(
                self.output,
                buffer.as_ptr(),
                size,
                Coord::default(),
                &mut region,
            );
        }
        Ok(())
    }

    fn cursor(&mut self, _out: &mut dyn Write, row: i32, col: i32, style: i32) -> io::Result<()> {
        // SAFETY: console handle and valid structures.
        unsafe {
            let size = match style {
                2 => 50,
                3 => 99,
                4 => 66,
                _ => 25,
            };
            let info = CursorInfo {
                size,
                visible: i32::from(style != SC_NONE),
            };
            SetConsoleCursorInfo(self.output, &info);
            if style != SC_NONE {
                SetConsoleCursorPosition(
                    self.output,
                    Coord {
                        x: self.window.left + col as i16,
                        y: self.window.top + row as i16,
                    },
                );
            }
        }
        Ok(())
    }

    fn flush(&mut self, out: &mut dyn Write) -> io::Result<()> {
        out.flush()
    }

    fn read_key(&mut self, wait_ms: Option<u64>, page: &Codepage) -> Option<i32> {
        let deadline =
            wait_ms.map(|ms| std::time::Instant::now() + std::time::Duration::from_millis(ms));
        loop {
            if let Some(key) = self.mouse.next_key() {
                return Some(key);
            }
            let mut count = 0;
            // SAFETY: console input handle.
            unsafe {
                GetNumberOfConsoleInputEvents(self.input, &mut count);
            }
            if count == 0 {
                let left = deadline?.saturating_duration_since(std::time::Instant::now());
                if left.is_zero() {
                    return None;
                }
                let ms = left.as_millis().min(u128::from(INFINITE - 1)) as u32;
                // SAFETY: console input handle.
                if unsafe { WaitForSingleObject(self.input, ms) } != WAIT_OBJECT_0 {
                    return None;
                }
                continue;
            }
            let mut record = InputRecord::default();
            let mut read = 0;
            // SAFETY: one record.
            if unsafe { ReadConsoleInputW(self.input, &mut record, 1, &mut read) } == 0 || read == 0
            {
                return None;
            }
            if record.kind == MOUSE_EVENT {
                // SAFETY: a mouse record holds a MOUSE_EVENT_RECORD.
                let event: MouseEvent =
                    unsafe { std::mem::transmute::<KeyEvent, MouseEvent>(record.key) };
                self.mouse_event(&event);
                continue;
            }
            if record.kind == KEY_EVENT && record.key.key_down != 0 {
                if let Some(key) = self.translate(&record.key, page) {
                    return Some(key);
                }
            }
        }
    }

    fn mouse(&mut self) -> Option<&mut Mouse> {
        Some(&mut self.mouse)
    }

    fn bell(&mut self, _out: &mut dyn Write) -> io::Result<()> {
        // SAFETY: no pointers.
        unsafe {
            Beep(700, 160);
        }
        Ok(())
    }

    fn exit(&mut self, _out: &mut dyn Write) -> io::Result<()> {
        // SAFETY: restores what init() changed.
        unsafe {
            SetConsoleMode(self.input, self.input_mode);
            if let Some(cursor) = &self.cursor {
                SetConsoleCursorInfo(self.output, cursor);
            }
        }
        Ok(())
    }
}

/// Waits for a key when this process is alone in its console, that is when
/// it was started from the desktop: the window would close at once and take
/// an error message with it.
pub(super) fn hold_console() {
    let mut list = [0u32; 2];
    // SAFETY: plain console calls with buffers that outlive them.
    unsafe {
        if GetConsoleProcessList(list.as_mut_ptr(), list.len() as u32) != 1 {
            return;
        }
        let input = GetStdHandle(STD_INPUT_HANDLE);
        let mut mode = 0;
        if GetConsoleMode(input, &mut mode) == 0 {
            return;
        }
        eprint!("\r\nPress any key to close this window . . .");
        loop {
            let mut record = InputRecord::default();
            let mut read = 0;
            if ReadConsoleInputW(input, &mut record, 1, &mut read) == 0
                || (record.kind == KEY_EVENT && record.key.key_down != 0)
            {
                return;
            }
        }
    }
}
