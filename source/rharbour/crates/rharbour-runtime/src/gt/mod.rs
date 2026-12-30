//! The terminal (GT) layer: a screen buffer with a cursor and colors, the
//! keyboard buffer, and the drivers that show the screen
//! (`source/rtl/hbgtcore.c`, `source/rtl/gtapi.c`).
//!
//! The core keeps the screen in memory as xHarbour does; a driver only
//! draws the cells that changed. Drivers:
//!
//! - `CGI`: a raw stream (`source/rtl/gtcgi/gtcgi.c`); console output is
//!   written as it comes and the screen buffer is not updated by it.
//! - `DUMP`: rHarbour test driver; the screen stays in memory and is
//!   printed when the program ends.
//! - `TRM`: a Unix terminal driven by ANSI sequences.
//! - `WIN`: the Windows console.

mod alert;
mod color;
mod ctwin;
pub mod ext;
mod glyphs;
mod keys;
pub mod mouse;
#[cfg(unix)]
pub(crate) mod trm;
#[cfg(windows)]
mod win;

pub use color::{color_index, color_to_n, colors_to_string, n_to_color};
pub use ctwin::wbox_frame;
pub use keys::filter as key_passes;
pub use keys::inkey as key;

/// Typeahead size by default.
pub fn keys_default_typeahead() -> i64 {
    keys::DEFAULT_TYPEAHEAD as i64
}

use crate::codepage::Codepage;
use crate::Display;
use std::io::{self, Write};

/// How long, in milliseconds, a wait for a key lets the other threads run
/// before it looks at the keyboard again.
const KEY_SLICE: u64 = 10;

/// Cursor shapes (`setcurs.ch`).
pub const SC_NONE: i32 = 0;
pub const SC_NORMAL: i32 = 1;
pub const SC_SPECIAL2: i32 = 4;

/// Color indexes of the color string (`color.ch`).
pub const CLR_STANDARD: usize = 0;
pub const CLR_ENHANCED: usize = 1;
pub const CLR_BORDER: usize = 2;
pub const CLR_BACKGROUND: usize = 3;
pub const CLR_UNSELECTED: usize = 4;
const CLR_COUNT: usize = 5;

/// Cell attribute of box drawing characters (`HB_GT_ATTR_BOX`).
const ATTR_BOX: u8 = 0x01;

/// Frames of DispBox(): single and double lines (`hbapigt.h`).
pub const B_SINGLE: &[u8] = b"\xDA\xC4\xBF\xB3\xD9\xC4\xC0\xB3";
pub const B_DOUBLE: &[u8] = b"\xC9\xCD\xBB\xBA\xBC\xCD\xC8\xBA";

/// One character cell of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub ch: u8,
    pub color: u8,
    pub attr: u8,
}

/// A driver that shows the screen on a real device.
pub trait Device {
    /// Short name as `hb_gtVersion( 0 )` gives it.
    fn name(&self) -> &'static str;
    /// Description as `hb_gtVersion( 1 )` gives it.
    fn description(&self) -> &'static str;
    /// Rows and columns of the device.
    fn size(&self) -> (i32, i32);
    /// Takes over the device. May return what the device shows now, as
    /// rows of cells, and the cursor position.
    fn init(
        &mut self,
        out: &mut dyn Write,
        page: &Codepage,
    ) -> io::Result<Option<(Vec<Cell>, i32, i32)>>;
    /// Draws `cells` at `row`, `col`.
    fn put(
        &mut self,
        out: &mut dyn Write,
        row: i32,
        col: i32,
        cells: &[Cell],
        page: &Codepage,
    ) -> io::Result<()>;
    /// Places the cursor; `style` is one of the `SC_*` shapes.
    fn cursor(&mut self, out: &mut dyn Write, row: i32, col: i32, style: i32) -> io::Result<()>;
    /// Makes the drawing visible.
    fn flush(&mut self, out: &mut dyn Write) -> io::Result<()>;
    /// The next key (an `Inkey()` code), waiting at most `wait_ms`
    /// milliseconds (`None`: do not wait).
    fn read_key(&mut self, wait_ms: Option<u64>, page: &Codepage) -> Option<i32>;
    fn bell(&mut self, out: &mut dyn Write) -> io::Result<()>;
    /// The mouse of the device, if it has one.
    fn mouse(&mut self) -> Option<&mut mouse::Mouse> {
        None
    }
    /// Gives the device back to the system.
    fn exit(&mut self, out: &mut dyn Write) -> io::Result<()>;
}

/// Keeps the console window of a program started from the desktop open
/// until a key is pressed (Windows), so that its error can be read.
pub fn hold_console() {
    #[cfg(windows)]
    win::hold_console();
}

/// How the screen reaches the user.
enum Backend {
    /// GTCGI: raw stream; row and column of the stream.
    Stream { row: i32, col: i32 },
    /// The screen stays in memory and is printed at exit.
    Dump,
    /// A real screen.
    Device(Box<dyn Device>),
}

/// The terminal: screen buffer, cursor, colors and keyboard.
pub struct Gt {
    backend: Backend,
    height: i32,
    width: i32,
    cells: Vec<Cell>,
    /// What the device shows now, to draw only the changes.
    shown: Vec<Option<Cell>>,
    /// The cursor the device shows now: row, column, style.
    shown_cursor: Option<(i32, i32, i32)>,
    row: i32,
    col: i32,
    colors: Vec<i32>,
    color_index: usize,
    cursor_style: i32,
    blink: bool,
    disp_count: u32,
    clear_char: u8,
    clear_color: u8,
    /// Code page of the characters in the cells.
    pub page: &'static Codepage,
    /// Translation of stream output (`HB_SetDispCP()`).
    pub display: Option<Display>,
    pub keys: keys::Keyboard,
    /// Keys and their new codes of `SetKXLat()`, 0 for a key turned off.
    pub translation: Vec<(i32, i32)>,
    started: bool,
    /// `__XSaveScreen()`: the screen and the cursor.
    pub saved: Option<(Vec<u8>, i32, i32)>,
    /// The last ACCEPT input (`__AcceptStr()`).
    pub accepted: Vec<u8>,
    /// SET ALTERNATE TO and SET EXTRA TO files.
    pub alt_file: Option<std::fs::File>,
    pub extra_file: Option<std::fs::File>,
    /// SET PRINTER TO device and the print head position.
    pub printer: crate::printer::Printer,
    /// Values set by `hb_gtInfo()` that this terminal does not act on.
    pub info: Vec<(i64, crate::value::Value)>,
    /// SET CANCEL: Alt+C from the device ends the program.
    pub cancel: bool,
    /// Alt+C was pressed with SET CANCEL on (`hb_vmRequestCancel()`);
    /// the VM ends the program.
    pub cancel_request: bool,
    /// A debugger is connected and SET DEBUG is on: Alt+D stops in it.
    pub debug: bool,
    /// Alt+D was pressed.
    pub debug_request: bool,
    /// Set while a wait for a key may be interrupted by the debugger,
    /// which then raises the flag.
    pub interrupt: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    /// MSetCursor(): only remembered, as a terminal shows its own pointer.
    mouse_visible: bool,
    double_click_ms: i32,
    /// CT windows, once a window function started them.
    ctw: Option<Box<ctwin::Ctw>>,
}

impl Default for Gt {
    fn default() -> Self {
        Self::cgi()
    }
}

impl Gt {
    fn new(backend: Backend, height: i32, width: i32) -> Self {
        let mut gt = Gt {
            backend,
            height,
            width,
            cells: Vec::new(),
            shown: Vec::new(),
            shown_cursor: None,
            row: 0,
            col: 0,
            colors: Vec::new(),
            color_index: CLR_STANDARD,
            cursor_style: SC_NORMAL,
            blink: true,
            disp_count: 0,
            clear_char: b' ',
            clear_color: 0x07,
            page: crate::codepage::default_page(),
            display: None,
            keys: keys::Keyboard::new(),
            translation: Vec::new(),
            started: false,
            saved: None,
            accepted: Vec::new(),
            alt_file: None,
            extra_file: None,
            printer: crate::printer::Printer::default(),
            info: Vec::new(),
            cancel: true,
            cancel_request: false,
            debug: false,
            debug_request: false,
            interrupt: None,
            mouse_visible: false,
            double_click_ms: mouse::DOUBLE_CLICK_MS,
            ctw: None,
        };
        gt.resize(height, width);
        gt.set_color_str(b"");
        gt
    }

    /// The raw stream driver (GTCGI), 25 rows of 80 columns.
    pub fn cgi() -> Self {
        Self::new(Backend::Stream { row: 0, col: 0 }, 25, 80)
    }

    /// The test driver: the screen is printed when the program ends.
    pub fn dump(height: i32, width: i32) -> Self {
        Self::new(Backend::Dump, height.max(1), width.max(1))
    }

    /// A driver for a real screen.
    pub fn device(device: Box<dyn Device>) -> Self {
        let (height, width) = device.size();
        Self::new(Backend::Device(device), height.max(1), width.max(1))
    }

    /// The screen driver of this system when the program runs on a
    /// terminal, otherwise `None`.
    pub fn terminal() -> Option<Self> {
        #[cfg(unix)]
        {
            trm::Trm::open().map(|d| Self::device(Box::new(d)))
        }
        #[cfg(windows)]
        {
            win::Win::open().map(|d| Self::device(Box::new(d)))
        }
        #[cfg(not(any(unix, windows)))]
        {
            None
        }
    }

    /// A driver by its name (`CGI`, `DUMP`, `TRM`, `WIN`), case
    /// insensitive.
    pub fn by_name(name: &str) -> Option<Self> {
        match name.to_ascii_uppercase().as_str() {
            "CGI" => Some(Self::cgi()),
            "DUMP" => Some(Self::dump(25, 80)),
            #[cfg(unix)]
            "TRM" => Self::terminal(),
            #[cfg(windows)]
            "WIN" => Self::terminal(),
            _ => None,
        }
    }

    /// Whether `name` is a driver of this system.
    pub fn is_driver(name: &str) -> bool {
        let name = name.to_ascii_uppercase();
        matches!(name.as_str(), "CGI" | "DUMP")
            || (cfg!(unix) && name == "TRM")
            || (cfg!(windows) && name == "WIN")
    }

    fn resize(&mut self, height: i32, width: i32) {
        self.height = height;
        self.width = width;
        let blank = Cell {
            ch: self.clear_char,
            color: self.clear_color,
            attr: 0,
        };
        self.cells = vec![blank; (height * width) as usize];
        self.shown = vec![None; (height * width) as usize];
    }

    /// `hb_gtVersion()`.
    pub fn version(&self, kind: i32) -> &'static str {
        match (&self.backend, kind) {
            (Backend::Stream { .. }, 0) => "CGI",
            (Backend::Stream { .. }, _) => "Harbour Terminal: Raw stream console",
            (Backend::Dump, 0) => "DUMP",
            (Backend::Dump, _) => "rHarbour Terminal: screen dump at exit",
            (Backend::Device(d), 0) => d.name(),
            (Backend::Device(d), _) => d.description(),
        }
    }

    fn is_stream(&self) -> bool {
        matches!(self.backend, Backend::Stream { .. })
    }

    /// Takes over the device before the first output.
    fn start(&mut self, out: &mut dyn Write) {
        if self.started {
            return;
        }
        self.started = true;
        if let Backend::Device(device) = &mut self.backend {
            if let Ok(Some((cells, row, col))) = device.init(out, self.page) {
                if cells.len() == self.cells.len() {
                    self.cells.clone_from(&cells);
                    self.shown = cells.into_iter().map(Some).collect();
                }
                self.row = row;
                self.col = col;
            }
        }
    }

    // ----- two screens on one device --------------------------------------

    /// Whether there is a real screen; a debugger needs one.
    pub fn has_device(&self) -> bool {
        matches!(self.backend, Backend::Device(_))
    }

    /// A screen of the same size without a device, for a debugger that
    /// takes the device from the program with [`Gt::take_device`].
    pub fn sibling(&self) -> Self {
        let mut gt = Self::dump(self.height, self.width);
        gt.page = self.page;
        gt.cancel = false;
        gt
    }

    /// Takes over the device of another screen. That one goes on in
    /// memory only and nothing of it is lost. Nothing is drawn before the
    /// next output of this screen.
    pub fn take_device(&mut self, out: &mut dyn Write, from: &mut Gt) {
        // The program's screen may start with what the device shows.
        from.start(out);
        self.backend = std::mem::replace(&mut from.backend, Backend::Dump);
        self.started = true;
        self.shown_cursor = None;
        self.shown = std::mem::take(&mut from.shown);
        from.shown = vec![None; from.cells.len()];
        // The same byte is another character in another code page.
        if self.shown.len() != self.cells.len() || self.page != from.page {
            self.shown = vec![None; self.cells.len()];
        }
    }

    /// Shows the whole screen, even between DispBegin() and DispEnd().
    pub fn show(&mut self, out: &mut dyn Write) {
        let _ = self.refresh(out);
        let _ = out.flush();
    }

    /// Copies what the user sees on another screen, with the cursor.
    pub fn copy_screen(&mut self, from: &Gt) {
        self.cells = (0..from.height)
            .flat_map(|row| (0..from.width).map(move |col| (row, col)))
            .map(|(row, col)| from.screen_cell(row, col))
            .collect();
        self.page = from.page;
        let (row, col, style) = from.screen_cursor();
        (self.row, self.col, self.cursor_style) = (row, col, style);
    }

    /// Gives the device to `run`, another program in the same terminal,
    /// and draws the screen again after it.
    pub fn outside<R>(&mut self, out: &mut dyn Write, run: impl FnOnce() -> R) -> R {
        if let Backend::Device(device) = &mut self.backend {
            let _ = device.exit(out);
            let _ = out.flush();
        }
        let result = run();
        if let Backend::Device(device) = &mut self.backend {
            let _ = device.init(out, self.page);
        }
        self.shown.fill(None);
        self.shown_cursor = None;
        self.show(out);
        result
    }

    // ----- size, position, colors ---------------------------------------

    /// Rows and columns of the whole screen.
    pub fn screen_size(&self) -> (i32, i32) {
        (self.height, self.width)
    }

    /// MaxRow(): of the current CT window inside its margins.
    pub fn max_row(&self) -> i32 {
        match self.ctw_window() {
            Some(w) => w.height - w.top_margin - w.bottom_margin - 1,
            None => self.height - 1,
        }
    }

    pub fn max_col(&self) -> i32 {
        match self.ctw_window() {
            Some(w) => w.width - w.left_margin - w.right_margin - 1,
            None => self.width - 1,
        }
    }

    pub fn pos(&self) -> (i32, i32) {
        (self.row, self.col)
    }

    /// `hb_gtSetPos()`.
    pub fn set_pos(&mut self, out: &mut dyn Write, row: i32, col: i32) {
        self.locate(row, col);
        self.flush(out);
    }

    /// `HB_GTSELF_SETPOS()` without drawing: CT windows limit the
    /// position by their own rules.
    fn locate(&mut self, row: i32, col: i32) {
        if self.ctw_active() {
            self.ctw_locate(row, col);
        } else {
            self.row = row;
            self.col = col;
        }
    }

    pub fn is_color(&self) -> bool {
        !self.is_stream()
    }

    /// The color of the current color index (`GetColor()`).
    pub fn color(&self) -> u8 {
        self.colors
            .get(self.color_index)
            .map_or(self.clear_color, |&c| c as u8)
    }

    /// The color string (`hb_gtGetColorStr()`).
    pub fn color_str(&self) -> Vec<u8> {
        colors_to_string(&self.colors)
    }

    /// `hb_gtSetColorStr()`: also selects the standard color.
    pub fn set_color_str(&mut self, text: &[u8]) {
        color::string_to_colors(text, &mut self.colors);
        self.color_index = CLR_STANDARD;
    }

    /// ColorSelect().
    pub fn color_select(&mut self, index: i32) {
        if index >= 0 && (index as usize) < self.colors.len() {
            self.color_index = index as usize;
        }
    }

    pub fn cursor_style(&self) -> i32 {
        self.cursor_style
    }

    /// `hb_gtSetCursor()`: styles above SC_SPECIAL2 are ignored.
    pub fn set_cursor_style(&mut self, out: &mut dyn Write, style: i32) {
        if (SC_NONE..=SC_SPECIAL2).contains(&style) {
            self.cursor_style = style;
            self.flush(out);
        }
    }

    pub fn blink(&self) -> bool {
        self.blink
    }

    pub fn set_blink(&mut self, blink: bool) {
        self.blink = blink;
    }

    pub fn disp_count(&self) -> u32 {
        self.disp_count
    }

    pub fn disp_begin(&mut self) {
        self.disp_count += 1;
    }

    pub fn disp_end(&mut self, out: &mut dyn Write) {
        self.disp_count = self.disp_count.saturating_sub(1);
        self.flush(out);
    }

    // ----- cells --------------------------------------------------------

    fn index(&self, row: i32, col: i32) -> Option<usize> {
        (row >= 0 && col >= 0 && row < self.height && col < self.width)
            .then(|| (row * self.width + col) as usize)
    }

    /// The cell at `row`, `col`, if it is on the screen
    /// (`HB_GTSELF_GETCHAR()`): in a CT window inside its margins, on the
    /// screen what the windows show.
    pub fn cell(&self, row: i32, col: i32) -> Option<Cell> {
        match &self.ctw {
            Some(ctw) if ctw.current != 0 => ctw.window_cell(row, col),
            Some(ctw) => ctw.screen_cell(row, col, self.base_cell(row, col)),
            None => self.base_cell(row, col),
        }
    }

    /// The cell of the screen under the CT windows.
    fn base_cell(&self, row: i32, col: i32) -> Option<Cell> {
        self.index(row, col).map(|i| self.cells[i])
    }

    /// The cell that the device shows (`HB_GTSELF_GETSCRCHAR()`).
    fn screen_cell(&self, row: i32, col: i32) -> Cell {
        let base = self.base_cell(row, col);
        let cell = match &self.ctw {
            Some(ctw) => ctw.screen_cell(row, col, base).or(base),
            None => base,
        };
        cell.unwrap_or(Cell {
            ch: self.clear_char,
            color: self.clear_color,
            attr: 0,
        })
    }

    /// `HB_GTSELF_PUTCHAR()`.
    fn put_cell(&mut self, row: i32, col: i32, cell: Cell) -> bool {
        if let Some(ctw) = &mut self.ctw {
            if let Some(written) = ctw.put(row, col, cell) {
                return written;
            }
        }
        match self.index(row, col) {
            Some(i) => {
                self.cells[i] = cell;
                true
            }
            None => false,
        }
    }

    /// `hb_gtPutChar()`: one cell; false off the screen or the window.
    pub fn put(&mut self, out: &mut dyn Write, row: i32, col: i32, cell: Cell) -> bool {
        self.start(out);
        let written = self.put_cell(row, col, cell);
        self.flush(out);
        written
    }

    /// `hb_gtPutScrChar()`: text at a position of the screen, whatever CT
    /// window is current; a window there takes it.
    pub fn put_text_screen(&mut self, out: &mut dyn Write, row: i32, col: i32, text: &[u8], color: u8) {
        self.start(out);
        let current = self.ctw.as_mut().map(|ctw| std::mem::take(&mut ctw.current));
        self.put_text(row, col, color, text);
        if let (Some(ctw), Some(current)) = (&mut self.ctw, current) {
            ctw.current = current;
        }
        self.flush(out);
    }

    fn put_text(&mut self, row: i32, mut col: i32, color: u8, text: &[u8]) {
        for &ch in text {
            if !self.put_cell(row, col, Cell { ch, color, attr: 0 }) {
                break;
            }
            col += 1;
        }
    }

    fn replicate(&mut self, row: i32, mut col: i32, color: u8, attr: u8, ch: u8, len: i32) {
        let mut len = len;
        if col < 0 {
            len = (len + col).max(0);
            col = 0;
        }
        for _ in 0..len {
            if !self.put_cell(row, col, Cell { ch, color, attr }) {
                break;
            }
            col += 1;
        }
    }

    // ----- output -------------------------------------------------------

    /// `hb_gtWriteCon()`: console output (`?`, `QOut()`), with control
    /// characters, line wrap and scrolling.
    pub fn write_con(&mut self, out: &mut dyn Write, text: &[u8]) -> io::Result<()> {
        self.start(out);
        if self.is_stream() {
            return self.stream_write_con(out, text);
        }
        self.core_write_con(out, text)
    }

    /// `hb_gtWrite()`: text at the cursor (`DevOut()`, `DispOut()`).
    pub fn write(&mut self, out: &mut dyn Write, text: &[u8]) -> io::Result<()> {
        self.start(out);
        if self.is_stream() {
            return self.stream_write_con(out, text);
        }
        let (row, col) = (self.row, self.col);
        self.core_write_at(row, col, text);
        self.flush(out);
        Ok(())
    }

    /// `hb_gtWriteAt()`: text at a position (`DispOutAt()`).
    pub fn write_at(
        &mut self,
        out: &mut dyn Write,
        row: i32,
        col: i32,
        text: &[u8],
    ) -> io::Result<()> {
        self.start(out);
        if self.is_stream() {
            return self.stream_write_at(out, row, col, text);
        }
        self.core_write_at(row, col, text);
        self.flush(out);
        Ok(())
    }

    /// `hb_gtPutText()`: text in a color without moving the cursor.
    pub fn put_text_color(
        &mut self,
        out: &mut dyn Write,
        row: i32,
        col: i32,
        text: &[u8],
        color: Option<u8>,
    ) {
        self.start(out);
        let color = color.unwrap_or_else(|| self.color());
        self.put_text(row, col, color, text);
        self.flush(out);
    }

    /// `hb_gt_def_WriteAt()`: the text is cut at the right edge, the
    /// cursor goes after it even when that is off the screen.
    fn core_write_at(&mut self, row: i32, col: i32, text: &[u8]) {
        let fits = (self.max_col() - col + 1).max(0) as usize;
        let color = self.color();
        self.put_text(row, col, color, &text[..text.len().min(fits)]);
        self.locate(row, col + text.len() as i32);
    }

    /// `hb_gt_def_WriteCon()`, and `hb_ctw_gt_WriteCon()` once CT windows
    /// started: there a row above the screen is not special.
    fn core_write_con(&mut self, out: &mut dyn Write, text: &[u8]) -> io::Result<()> {
        let ctw = self.ctw_active();
        let max_row = self.max_row();
        let max_col = self.max_col();
        let (mut row, mut col) = (self.row, self.col);
        // The start is limited to MaxRow(), MaxCol() on the high end only.
        if row > max_row || col > max_col {
            row = row.min(max_row);
            col = col.min(max_col);
            self.locate(row, col);
        }
        let mut pending: Vec<u8> = Vec::new();
        let mut i = 0;
        while i < text.len() {
            let ch = text[i];
            i += 1;
            let mut show = false;
            let mut bell = false;
            let mut new_line = false;
            match ch {
                7 => {
                    show = true;
                    bell = true;
                }
                8 => {
                    if col > 0 {
                        col -= 1;
                        show = true;
                    } else if row > 0 {
                        col = max_col;
                        row -= 1;
                        show = true;
                    }
                    if show {
                        if let Some(last) = pending.last_mut() {
                            *last = b' ';
                        } else {
                            self.row = row;
                            self.col = col;
                            pending.push(b' ');
                        }
                    }
                }
                10 => {
                    col = 0;
                    if row >= 0 || ctw {
                        row += 1;
                    }
                    show = true;
                    new_line = true;
                }
                13 => {
                    col = 0;
                    if text.get(i) == Some(&10) {
                        if row >= 0 || ctw {
                            row += 1;
                        }
                        new_line = true;
                        i += 1;
                    }
                    show = true;
                }
                _ if ctw => {
                    pending.push(ch);
                    col += 1;
                    if col > max_col {
                        col = 0;
                        row += 1;
                        show = true;
                    }
                }
                _ => {
                    col += 1;
                    if col > max_col || col <= 0 {
                        // Off the left edge the first character is not
                        // shown; at the right edge the line wraps.
                        if col > 0 {
                            pending.push(ch);
                        }
                        col = 0;
                        if row >= 0 {
                            row += 1;
                        }
                        show = true;
                        new_line = true;
                    } else {
                        pending.push(ch);
                    }
                }
            }
            if show || i == text.len() {
                if !pending.is_empty() {
                    let (r, c) = (self.row, self.col);
                    self.core_write_at(r, c, &pending);
                    pending.clear();
                }
                if row > max_row {
                    let color = self.color();
                    let fill = self.clear_char;
                    self.scroll_area(0, 0, max_row, max_col, color, fill, row - max_row, 0);
                    row = max_row;
                    col = 0;
                } else if row < 0 && new_line && !ctw {
                    let color = self.color();
                    let fill = self.clear_char;
                    self.scroll_area(0, 0, max_row, max_col, color, fill, 1, 0);
                }
                self.locate(row, col);
                self.flush(out);
                if bell {
                    self.bell(out)?;
                }
            }
        }
        Ok(())
    }

    /// GTCGI WriteCon(): the text goes to the stream as it is; the row and
    /// column follow the control characters.
    fn stream_write_con(&mut self, out: &mut dyn Write, text: &[u8]) -> io::Result<()> {
        let translated;
        let bytes = match &self.display {
            Some(display) => {
                translated = display.apply(text);
                &translated[..]
            }
            None => text,
        };
        out.write_all(bytes)?;
        if let Backend::Stream { row, col } = &mut self.backend {
            for &ch in text {
                match ch {
                    7 => {}
                    8 => *col = (*col - 1).max(0),
                    10 => *row += 1,
                    13 => *col = 0,
                    _ => *col += 1,
                }
            }
            self.row = *row;
            self.col = *col;
        }
        Ok(())
    }

    /// GTCGI WriteAt(): line feeds and spaces move the stream to the
    /// position first.
    fn stream_write_at(
        &mut self,
        out: &mut dyn Write,
        row: i32,
        col: i32,
        text: &[u8],
    ) -> io::Result<()> {
        if let Backend::Stream {
            row: s_row,
            col: s_col,
        } = &mut self.backend
        {
            let mut line_feeds = 0;
            let mut spaces = 0;
            if *s_row != row {
                line_feeds = if *s_row < row { row - *s_row } else { 1 };
            } else if *s_col > col {
                line_feeds = 1;
                spaces = col;
            } else if *s_col < col {
                spaces = col - *s_col;
            }
            if spaces > 0 {
                out.write_all(&vec![b' '; spaces as usize])?;
            }
            for _ in 0..line_feeds {
                out.write_all(crate::EOL.as_bytes())?;
            }
            *s_row = row;
            *s_col = col;
        }
        self.stream_write_con(out, text)
    }

    /// Writes to standard output (`OutStd()`), past the screen.
    pub fn out_std(&mut self, out: &mut dyn Write, text: &[u8]) -> io::Result<()> {
        if self.is_stream() {
            // GTCGI sends standard output to the console.
            return self.write_con(out, text);
        }
        self.flush(out);
        let bytes = self.external(text);
        out.write_all(&bytes)?;
        out.flush()
    }

    /// Text written past the screen (`OutStd()`, `OutErr()`): in the
    /// display code page, and with CR before LF on a device, whose
    /// terminal does not add it in raw mode (gttrm keeps ONLCR).
    fn external(&self, text: &[u8]) -> Vec<u8> {
        let bytes = match &self.display {
            Some(display) => display.apply(text),
            None => text.to_vec(),
        };
        if !matches!(self.backend, Backend::Device(_)) {
            return bytes;
        }
        let mut result = Vec::with_capacity(bytes.len());
        for (i, &c) in bytes.iter().enumerate() {
            if c == b'\n' && (i == 0 || bytes[i - 1] != b'\r') {
                result.push(b'\r');
            }
            result.push(c);
        }
        result
    }

    /// Writes to standard error (`OutErr()`).
    pub fn out_err(&mut self, out: &mut dyn Write, text: &[u8]) -> io::Result<()> {
        self.flush(out);
        let _ = out.flush();
        let bytes = self.external(text);
        let mut err = io::stderr();
        err.write_all(&bytes)?;
        err.flush()
    }

    pub fn bell(&mut self, out: &mut dyn Write) -> io::Result<()> {
        match &mut self.backend {
            Backend::Stream { .. } => out.write_all(&[7]),
            Backend::Dump => Ok(()),
            Backend::Device(device) => device.bell(out),
        }
    }

    // ----- areas --------------------------------------------------------

    /// `hb_gt_def_Scroll()`: moves the area by `rows` and `cols`, the
    /// freed cells get `fill` in `color`.
    #[allow(clippy::too_many_arguments)]
    fn scroll_area(
        &mut self,
        mut top: i32,
        left: i32,
        mut bottom: i32,
        right: i32,
        color: u8,
        fill: u8,
        rows: i32,
        cols: i32,
    ) {
        let mut col_size = right - left;
        let length = col_size + 1;
        let (mut col_old, mut col_new) = (left, left);
        let (col_clear, clears);
        if cols >= 0 {
            col_old += cols;
            col_size -= cols;
            col_clear = col_old + col_size + 1;
            clears = cols;
        } else {
            col_new -= cols;
            col_size += cols;
            col_clear = col_old;
            clears = -cols;
        }
        if length <= 0 || top > bottom {
            return;
        }
        let moves = (rows != 0 || cols != 0) && col_size >= 0 && bottom - top >= rows;
        while top <= bottom {
            let row = if rows >= 0 {
                top += 1;
                top - 1
            } else {
                bottom -= 1;
                bottom + 1
            };
            if moves && row + rows >= top && row + rows <= bottom {
                let saved = self.save(row + rows, col_old, row + rows, col_old + col_size);
                self.restore(row, col_new, row, col_new + col_size, &saved);
                if clears != 0 {
                    self.replicate(row, col_clear, color, 0, fill, clears);
                }
            } else {
                self.replicate(row, left, color, 0, fill, length);
            }
        }
    }

    /// `hb_gtScroll()` with the current color and a space; the area must
    /// be the right way round.
    #[allow(clippy::too_many_arguments)]
    pub fn scroll(
        &mut self,
        out: &mut dyn Write,
        top: i32,
        left: i32,
        bottom: i32,
        right: i32,
        rows: i32,
        cols: i32,
        color: Option<u8>,
        fill: Option<u8>,
    ) {
        if top > bottom || left > right {
            return;
        }
        self.start(out);
        let color = color.unwrap_or_else(|| self.color());
        let fill = fill.unwrap_or(b' ');
        // GTCGI: a whole screen scrolled up moves the stream to a new
        // line.
        let full = top == 0 && left == 0 && bottom >= self.height - 1 && right >= self.width - 1;
        if let Backend::Stream { row, col } = &mut self.backend {
            if cols == 0 && rows > 0 && full {
                *row = (*row - rows).max(0);
                *col = 0;
            }
        }
        self.scroll_area(top, left, bottom, right, color, fill, rows, cols);
        self.flush(out);
    }

    /// `hb_gt_def_Save()`: two bytes per cell, character and color.
    pub fn save(&self, top: i32, left: i32, bottom: i32, right: i32) -> Vec<u8> {
        let mut buffer = Vec::new();
        for row in top..=bottom {
            for col in left..=right {
                let cell = self.cell(row, col).unwrap_or(Cell {
                    ch: self.clear_char,
                    color: self.clear_color,
                    attr: 0,
                });
                buffer.push(cell.ch);
                buffer.push(cell.color);
            }
        }
        buffer
    }

    /// `hb_gt_def_Rest()`: a short buffer restores as much as it holds.
    fn restore(&mut self, top: i32, left: i32, bottom: i32, right: i32, buffer: &[u8]) {
        let mut pairs = buffer.chunks_exact(2);
        for row in top..=bottom {
            for col in left..=right {
                let Some(pair) = pairs.next() else { return };
                self.put_cell(
                    row,
                    col,
                    Cell {
                        ch: pair[0],
                        color: pair[1],
                        attr: 0,
                    },
                );
            }
        }
    }

    /// `hb_gtRest()`.
    pub fn rest(
        &mut self,
        out: &mut dyn Write,
        top: i32,
        left: i32,
        bottom: i32,
        right: i32,
        buffer: &[u8],
    ) {
        self.start(out);
        self.restore(top, left, bottom, right, buffer);
        self.flush(out);
    }

    /// `hb_gt_def_SetAttribute()`: a new color for an area.
    pub fn set_attribute(
        &mut self,
        out: &mut dyn Write,
        top: i32,
        left: i32,
        bottom: i32,
        right: i32,
        color: u8,
    ) {
        self.start(out);
        for row in top..=bottom {
            for col in left..=right {
                let Some(cell) = self.cell(row, col) else { break };
                if !self.put_cell(row, col, Cell { color, ..cell }) {
                    break;
                }
            }
        }
        self.flush(out);
    }

    /// `hb_gt_def_DrawShadow()`.
    pub fn draw_shadow(
        &mut self,
        out: &mut dyn Write,
        top: i32,
        left: i32,
        bottom: i32,
        right: i32,
        color: u8,
    ) {
        let (top, bottom) = (top.min(bottom), top.max(bottom));
        let (left, right) = (left.min(right), left.max(right));
        let (max_row, max_col) = (self.max_row(), self.max_col());
        let (left, bottom) = (left + 2, bottom + 1);
        if bottom <= max_row && left <= max_col {
            self.set_attribute(out, bottom, left, bottom, right.min(max_col), color);
        }
        let (top, right) = (top + 1, right + 1);
        if top <= max_row && right <= max_col {
            self.set_attribute(out, top, right, bottom, (right + 1).min(max_col), color);
        }
    }

    /// `hb_gt_def_Box()`: `frame` holds up to nine characters, corners and
    /// sides clockwise from the top left, then the fill.
    pub fn draw_box(
        &mut self,
        top: i32,
        left: i32,
        bottom: i32,
        right: i32,
        frame: &[u8],
        color: u8,
    ) {
        let (top, bottom) = (top.min(bottom), top.max(bottom));
        let (left, right) = (left.min(right), left.max(right));
        let (max_row, max_col) = (self.max_row(), self.max_col());
        if top > max_row || left > max_col || bottom < 0 || right < 0 {
            return;
        }
        let mut chars = [0u8; 9];
        let mut pad = self.clear_char;
        let mut n = 0;
        for &ch in frame.iter().take(9) {
            if ch == 0 {
                break;
            }
            chars[n] = ch;
            pad = ch;
            n += 1;
        }
        // Missing characters repeat the last one; the fill only when the
        // frame has nine of them.
        while n < 8 {
            chars[n] = pad;
            n += 1;
        }
        let attr = ATTR_BOX;
        if top == bottom {
            self.replicate(top, left, color, attr, chars[1], right - left + 1);
            return;
        }
        if left == right {
            let mut row = top.max(0);
            let mut length = bottom - row + 1;
            while length > 0
                && self.put_cell(
                    row,
                    left,
                    Cell {
                        ch: chars[3],
                        color,
                        attr,
                    },
                )
            {
                row += 1;
                length -= 1;
            }
            return;
        }
        let rows = (if bottom > max_row {
            max_row + 1
        } else {
            bottom
        }) - (if top < 0 { -1 } else { top })
            - 1;
        let cols = (if right > max_col { max_col + 1 } else { right })
            - (if left < 0 { -1 } else { left })
            - 1;
        let first = if left < 0 { 0 } else { left + 1 };
        let mut top = top;
        if top >= 0 {
            if left >= 0 {
                self.put_cell(
                    top,
                    left,
                    Cell {
                        ch: chars[0],
                        color,
                        attr,
                    },
                );
            }
            if cols > 0 {
                self.replicate(top, first, color, attr, chars[1], cols);
            }
            if right <= max_col {
                self.put_cell(
                    top,
                    first + cols,
                    Cell {
                        ch: chars[2],
                        color,
                        attr,
                    },
                );
            }
            top += 1;
        } else {
            top = 0;
        }
        for i in 0..rows {
            if left >= 0 {
                self.put_cell(
                    top + i,
                    left,
                    Cell {
                        ch: chars[7],
                        color,
                        attr,
                    },
                );
            }
            if cols > 0 && chars[8] != 0 {
                self.replicate(top + i, first, color, attr, chars[8], cols);
            }
            if right <= max_col {
                self.put_cell(
                    top + i,
                    first + cols,
                    Cell {
                        ch: chars[3],
                        color,
                        attr,
                    },
                );
            }
        }
        if bottom <= max_row {
            if left >= 0 {
                self.put_cell(
                    bottom,
                    left,
                    Cell {
                        ch: chars[6],
                        color,
                        attr,
                    },
                );
            }
            if cols > 0 {
                self.replicate(bottom, first, color, attr, chars[5], cols);
            }
            if right <= max_col {
                self.put_cell(
                    bottom,
                    first + cols,
                    Cell {
                        ch: chars[4],
                        color,
                        attr,
                    },
                );
            }
        }
    }

    /// `hb_gtBox()` and `hb_gtDrawBox()`: a box in `color` (the current
    /// one when `None`); `hb_gtBox()` moves the cursor inside it.
    pub fn frame(
        &mut self,
        out: &mut dyn Write,
        [top, left, bottom, right]: [i32; 4],
        frame: &[u8],
        color: Option<u8>,
        cursor_inside: bool,
    ) {
        self.start(out);
        let color = color.unwrap_or_else(|| self.color());
        self.draw_box(top, left, bottom, right, frame, color);
        if cursor_inside {
            self.locate(top + 1, left + 1);
        }
        self.flush(out);
    }

    /// `hb_gtSetMode()`: only the test driver can change its size.
    pub fn set_mode(&mut self, rows: i32, cols: i32) -> bool {
        if rows <= 0 || cols <= 0 {
            return false;
        }
        match self.backend {
            Backend::Dump | Backend::Stream { .. } => {
                if (rows, cols) != (self.height, self.width) {
                    self.resize(rows, cols);
                    if let Some(ctw) = &mut self.ctw {
                        ctw.resize(rows, cols);
                    }
                }
                true
            }
            Backend::Device(_) => (rows, cols) == (self.height, self.width),
        }
    }

    // ----- drawing ------------------------------------------------------

    /// `HB_GTSELF_FLUSH()`: draws the changes unless DispBegin() is
    /// active.
    pub fn flush(&mut self, out: &mut dyn Write) {
        if self.disp_count == 0 {
            let _ = self.refresh(out);
        }
    }

    /// Draws the cells that differ from what the device shows.
    fn refresh(&mut self, out: &mut dyn Write) -> io::Result<()> {
        if !self.started || !matches!(self.backend, Backend::Device(_)) {
            return Ok(());
        }
        // With CT windows the device shows what the windows make of the
        // screen.
        let composed: Option<Vec<Cell>> = self.ctw.as_ref().map(|_| {
            (0..self.height)
                .flat_map(|row| (0..self.width).map(move |col| (row, col)))
                .map(|(row, col)| self.screen_cell(row, col))
                .collect()
        });
        let (row, col, style) = self.screen_cursor();
        let Backend::Device(device) = &mut self.backend else {
            return Ok(());
        };
        let cells = composed.as_deref().unwrap_or(&self.cells);
        let width = self.width as usize;
        let mut wrote = false;
        for line_row in 0..self.height as usize {
            let line = line_row * width;
            let mut col = 0;
            while col < width {
                if self.shown[line + col] == Some(cells[line + col]) {
                    col += 1;
                    continue;
                }
                let start = col;
                while col < width && self.shown[line + col] != Some(cells[line + col]) {
                    self.shown[line + col] = Some(cells[line + col]);
                    col += 1;
                }
                device.put(
                    out,
                    line_row as i32,
                    start as i32,
                    &cells[line + start..line + col],
                    self.page,
                )?;
                wrote = true;
            }
        }
        let cursor = (row, col, style);
        // Writing cells moves the device cursor: put it back.
        if wrote || self.shown_cursor != Some(cursor) {
            self.shown_cursor = Some(cursor);
            device.cursor(out, row, col, style)?;
        }
        device.flush(out)
    }

    /// Ends the terminal when the program ends: the test driver prints
    /// the screen.
    pub fn exit(&mut self, out: &mut dyn Write) {
        self.disp_count = 0;
        match &mut self.backend {
            Backend::Stream { .. } => {}
            Backend::Dump => {
                let mut rows: Vec<Vec<u8>> = (0..self.height)
                    .map(|row| {
                        let mut line: Vec<u8> =
                            (0..self.width).map(|col| self.screen_cell(row, col).ch).collect();
                        while line.last() == Some(&b' ') {
                            line.pop();
                        }
                        line
                    })
                    .collect();
                while rows.last().is_some_and(|r| r.is_empty()) {
                    rows.pop();
                }
                for line in rows {
                    let line = match &self.display {
                        Some(display) => display.apply(&line),
                        None => line,
                    };
                    let _ = out.write_all(&line);
                    let _ = out.write_all(b"\n");
                }
            }
            Backend::Device(_) => {
                if self.started {
                    self.ctw_exit();
                    let _ = self.refresh(out);
                    if let Backend::Device(device) = &mut self.backend {
                        let _ = device.exit(out);
                    }
                }
            }
        }
        let _ = out.flush();
    }

    // ----- keyboard -----------------------------------------------------

    // ----- mouse (`hb_mouse*()`) ----------------------------------------

    fn mouse(&mut self) -> Option<&mut mouse::Mouse> {
        match &mut self.backend {
            Backend::Device(device) => device.mouse(),
            _ => None,
        }
    }

    pub fn mouse_present(&mut self) -> bool {
        self.mouse().is_some()
    }

    /// Row and column of the mouse; 0, 0 without one.
    pub fn mouse_pos(&mut self) -> (i32, i32) {
        let (row, col) = self.mouse().map_or((0, 0), |m| (m.row, m.col));
        // In a CT window relative to the window (`hb_ctw_MouseRow()`).
        match self.ctw_window() {
            Some(w) => (
                row - (w.first_row + w.top_margin),
                col - (w.first_col + w.left_margin),
            ),
            None => (row, col),
        }
    }

    /// MSetPos(): a terminal cannot move the pointer, the position is
    /// only remembered (as GTTRM does).
    pub fn mouse_set_pos(&mut self, row: i32, col: i32) {
        if let Some(m) = self.mouse() {
            m.row = row;
            m.col = col;
        }
    }

    pub fn mouse_button(&mut self, button: i32) -> bool {
        self.mouse().is_some_and(|m| m.button_down(button))
    }

    pub fn mouse_buttons(&mut self) -> i32 {
        if self.mouse_present() {
            3
        } else {
            0
        }
    }

    pub fn mouse_visible(&self) -> bool {
        self.mouse_visible
    }

    pub fn set_mouse_visible(&mut self, visible: bool) {
        self.mouse_visible = visible;
    }

    pub fn double_click_ms(&self) -> i32 {
        self.double_click_ms
    }

    /// MDblClk( nNew ): values below 1 are ignored.
    pub fn set_double_click_ms(&mut self, ms: i32) {
        if ms > 0 {
            self.double_click_ms = ms;
            if let Some(m) = self.mouse() {
                m.double_ms = ms;
            }
        }
    }

    /// The mouse bounds: the whole screen (the drivers of xHarbour do
    /// not keep MSetBounds()).
    pub fn mouse_bounds(&self) -> (i32, i32, i32, i32) {
        (0, 0, self.height - 1, self.width - 1)
    }

    /// Reads one key from the driver into the keyboard buffer
    /// (`hb_gt_def_InkeyPollDo()`); `wait_ms` as in [`Device::read_key`].
    fn poll(&mut self, out: &mut dyn Write, wait_ms: Option<u64>) -> bool {
        self.start(out);
        if matches!(self.backend, Backend::Device(_)) {
            self.flush(out);
        }
        let key = match &mut self.backend {
            // GTCGI ReadKey() always gives Enter.
            Backend::Stream { .. } => Some(key::ENTER),
            Backend::Dump => None,
            Backend::Device(device) => device.read_key(wait_ms, self.page),
        };
        match key {
            // Alt+C from the device is not a key when SET CANCEL is on.
            Some(key::ALT_C) if self.cancel => {
                self.cancel_request = true;
                false
            }
            // Alt+D stops in the debugger when one is connected and SET
            // DEBUG is on.
            Some(key::ALT_D) if self.debug => {
                self.debug_request = true;
                false
            }
            Some(key) if key != 0 => {
                if let Some(ctw) = &mut self.ctw {
                    ctw.last_key = key;
                }
                self.keys.put(key);
                true
            }
            _ => false,
        }
    }

    /// `hb_inkeyPoll()` while the program runs, so that Alt+C works:
    /// only a real device is asked (a stream would fill the buffer with
    /// Enter).
    pub fn poll_device(&mut self, out: &mut dyn Write) {
        if matches!(self.backend, Backend::Device(_)) && self.started {
            self.poll(out, None);
        }
    }

    /// `hb_inkeyNext()`: the next key without taking it.
    pub fn inkey_next(&mut self, out: &mut dyn Write, mask: i32, typeahead: i64) -> i32 {
        if typeahead != 0 {
            self.poll(out, None);
        }
        self.keys.peek(mask).unwrap_or(0)
    }

    /// Whether the debugger wants to end a wait for a key.
    pub fn interrupted(&self) -> bool {
        self.interrupt.as_ref().is_some_and(|flag| {
            self.debug_request || flag.load(std::sync::atomic::Ordering::Relaxed)
        })
    }

    /// The key that a translation of CT makes of `key`.
    fn translated(&self, key: i32) -> i32 {
        let found = self.translation.iter().find(|(from, _)| *from == key);
        found.map_or(key, |(_, to)| *to)
    }

    /// `hb_inkey()`: the next key, waiting when `wait` is set (`seconds`
    /// below 0.01 wait for ever).
    pub fn inkey(&mut self, out: &mut dyn Write, wait: bool, seconds: f64, mask: i32) -> i32 {
        let deadline = (wait && seconds * 100.0 >= 1.0)
            .then(|| std::time::Instant::now() + std::time::Duration::from_secs_f64(seconds));
        loop {
            if self.cancel_request || self.interrupted() {
                return 0;
            }
            if self.keys.is_empty() {
                let wait_ms = if !wait {
                    None
                } else {
                    match deadline {
                        Some(end) => {
                            let left = end
                                .saturating_duration_since(std::time::Instant::now())
                                .as_millis() as u64;
                            // The debugger may interrupt the wait.
                            Some(match self.interrupt {
                                Some(_) => left.min(100),
                                None => left,
                            })
                        }
                        None => Some(100),
                    }
                };
                if wait_ms.is_some() && crate::threads::threaded() {
                    // Other threads run while this one waits for a key.
                    if crate::threads::interrupted() {
                        return 0;
                    }
                    if !self.poll(out, None) && matches!(self.backend, Backend::Device(_)) {
                        let slice = KEY_SLICE.min(wait_ms.unwrap_or(KEY_SLICE));
                        crate::threads::allow_with(self, || {
                            std::thread::sleep(std::time::Duration::from_millis(slice));
                        });
                    }
                } else {
                    self.poll(out, wait_ms);
                }
            }
            match self.keys.check(mask) {
                keys::Check::Key(key) => {
                    self.keys.pop();
                    let key = self.translated(key);
                    self.keys.last = key;
                    // SetKXLat() turned a zero key off.
                    if key != 0 {
                        return key;
                    }
                }
                // A dropped zero key clears LastKey() (xHarbour checks
                // the head into `inkeyLast`).
                keys::Check::Dropped => {
                    self.keys.last = 0;
                    if !wait {
                        return 0;
                    }
                    continue;
                }
                keys::Check::Empty => {}
            }
            if !wait {
                return 0;
            }
            // Without a device no key will come: the test driver
            // answers Esc, so that programs end.
            if matches!(self.backend, Backend::Dump) {
                self.keys.last = key::ESC;
                return key::ESC;
            }
            if deadline.is_some_and(|end| std::time::Instant::now() >= end) {
                return 0;
            }
        }
    }
}
