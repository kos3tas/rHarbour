//! CT windows (`source/ct/ctwin.c` of xHarbour): virtual windows over the
//! screen with their own buffer, cursor, colors and margins.
//!
//! The screen shows the windows by a map of the top window of each cell
//! and a map of the window whose shadow falls on it. Window 0 is the
//! screen itself. The cursor, the colors and the cursor style of the
//! current window live in [`Gt`](super::Gt); the others keep theirs in a
//! [`State`] until they are selected again.

use super::{Cell, Gt, B_DOUBLE, B_SINGLE, SC_NONE};
use std::io::Write;

/// Attribute of a cell in a shadow (`HB_GT_ATTR_SHADOW`).
const ATTR_SHADOW: u8 = 0x02;

/// Values of a shadow that are not a color: none, darker cells, and
/// light gray on black (`HB_CTW_SHADOW_*` of Harbour).
pub const SHADOW_OFF: i32 = -1;
pub const SHADOW_EXT: i32 = -3;
pub const SHADOW_EXT2: i32 = -4;

fn is_shadow(attr: i32) -> bool {
    attr >= 0 || matches!(attr, SHADOW_OFF | SHADOW_EXT | SHADOW_EXT2)
}

/// Levels of windows (`HB_CTW_BOTTOM` to `HB_CTW_TOP`): a window never
/// goes over one of a higher level.
const LEVEL_DEFAULT: i32 = 1;
const LEVEL_TOP: i32 = 2;

/// The largest window (`HB_CTWIN_MAXROWS`, `HB_CTWIN_MAXCOLS`).
const MAX_SIZE: i32 = 255;

/// The part of the terminal state that each window has its own.
#[derive(Clone, Debug, Default)]
pub(super) struct State {
    pub row: i32,
    pub col: i32,
    pub colors: Vec<i32>,
    pub color_index: usize,
    pub cursor_style: i32,
}

pub(super) struct Window {
    /// The state while the window is not the current one.
    state: State,
    shadow_attr: i32,
    /// `WHide()`.
    hidden: bool,
    level: i32,
    pub top_margin: i32,
    pub left_margin: i32,
    pub bottom_margin: i32,
    pub right_margin: i32,
    pub height: i32,
    pub width: i32,
    pub first_row: i32,
    pub first_col: i32,
    cells: Vec<Cell>,
}

impl Window {
    fn cell(&self, row: i32, col: i32) -> Option<Cell> {
        (row >= 0 && col >= 0 && row < self.height && col < self.width)
            .then(|| self.cells[(row * self.width + col) as usize])
    }
}

/// Where a window may be: the board and whether a window may leave it on
/// each side (`WBoard()`, `WMode()`).
#[derive(Clone, Copy, Default)]
pub(super) struct Board {
    pub top: i32,
    pub left: i32,
    pub bottom: i32,
    pub right: i32,
}

impl Board {
    fn contains(&self, row: i32, col: i32) -> bool {
        row >= self.top && row <= self.bottom && col >= self.left && col <= self.right
    }
}

pub(super) struct Ctw {
    /// Windows by handle; handle 0 is the screen and has no entry.
    windows: Vec<Option<Window>>,
    /// Open windows from the bottom to the top.
    stack: Vec<usize>,
    pub current: usize,
    /// The state of window 0 while another window is current.
    base: State,
    /// The window buffers exist (`s_iMaxWindow > 0`).
    allocated: bool,
    shadow_width: i32,
    pub shadow_attr: i32,
    pub board: Board,
    board_set: bool,
    /// May a window leave the board at the top, left, bottom, right.
    pub border: [bool; 4],
    pub move_mode: bool,
    pub step: (i32, i32),
    window_map: Vec<usize>,
    shadow_map: Vec<usize>,
    map_height: i32,
    map_width: i32,
    /// The last key read from the device (`CtwLastKey()`).
    pub last_key: i32,
    /// `hb_ctw_Init()` ran: the cursor and console output follow the
    /// rules of the windows, also on the screen.
    pub started: bool,
}

impl Ctw {
    /// `hb_ctw_Init()`: the screen size is taken when the windows start.
    pub fn new(height: i32, width: i32) -> Self {
        Ctw {
            windows: vec![None],
            stack: Vec::new(),
            current: 0,
            base: State::default(),
            allocated: false,
            shadow_width: 2,
            shadow_attr: -1,
            board: Board::default(),
            board_set: false,
            border: [false; 4],
            move_mode: true,
            step: (2, 5),
            window_map: Vec::new(),
            shadow_map: Vec::new(),
            map_height: height,
            map_width: width,
            last_key: 0,
            started: false,
        }
    }

    pub fn open_count(&self) -> usize {
        self.stack.len()
    }

    pub fn stack(&self) -> &[usize] {
        &self.stack
    }

    pub fn window(&self, handle: usize) -> Option<&Window> {
        self.windows.get(handle).and_then(Option::as_ref)
    }

    fn window_mut(&mut self, handle: usize) -> Option<&mut Window> {
        self.windows.get_mut(handle).and_then(Option::as_mut)
    }

    /// The current window, `None` for the screen.
    pub fn current_window(&self) -> Option<&Window> {
        self.window(self.current)
    }

    /// The window functions of ctwin.c check a handle against the number
    /// of open windows, not against the highest handle; a window with a
    /// higher handle is refused as in xHarbour.
    pub fn counted(&self, handle: usize) -> Option<&Window> {
        (handle > 0 && handle <= self.stack.len())
            .then(|| self.window(handle))
            .flatten()
    }

    fn counted_mut(&mut self, handle: usize) -> Option<&mut Window> {
        if handle > 0 && handle <= self.stack.len() {
            self.window_mut(handle)
        } else {
            None
        }
    }

    /// The state slot of a window that is not current.
    pub fn state_mut(&mut self, handle: usize) -> &mut State {
        match self.windows.get_mut(handle).and_then(Option::as_mut) {
            Some(window) => &mut window.state,
            None => &mut self.base,
        }
    }

    fn level(&self, handle: usize) -> i32 {
        self.window(handle).map_or(LEVEL_DEFAULT, |w| w.level)
    }

    /// Moves a window in the stack up, but not over the windows of a
    /// higher level. Returns whether it moved.
    fn raise(&mut self, handle: usize) -> bool {
        let level = self.level(handle);
        let Some(from) = self.stack.iter().position(|&h| h == handle) else {
            return false;
        };
        let above = self.stack[from + 1..].iter();
        let to = from + above.take_while(|&&h| self.level(h) <= level).count();
        self.stack[from..=to].rotate_left(1);
        to != from
    }

    /// Moves a window in the stack below the windows of its own and
    /// higher levels.
    fn lower(&mut self, handle: usize) {
        let level = self.level(handle);
        let Some(from) = self.stack.iter().position(|&h| h == handle) else {
            return;
        };
        let below = self.stack[..from].iter().rev();
        let to = from - below.take_while(|&&h| level <= self.level(h)).count();
        self.stack[to..=from].rotate_right(1);
    }

    /// `hb_ctw_Visible()`: hides or shows a window.
    pub fn set_hidden(&mut self, handle: usize, hidden: bool) {
        if let Some(window) = self.window_mut(handle) {
            if window.hidden != hidden {
                window.hidden = hidden;
                self.remap();
            }
        }
    }

    /// `hb_ctw_SetWindowShadow()`: the old shadow, -1 for no window.
    pub fn set_window_shadow(&mut self, handle: usize, attr: Option<i32>) -> i32 {
        let Some(window) = self.window_mut(handle) else {
            return -1;
        };
        let old = window.shadow_attr;
        if let Some(attr) = attr.filter(|&a| is_shadow(a) && a != old) {
            window.shadow_attr = attr;
            self.remap();
        }
        old
    }

    /// `hb_ctw_SetWindowLevel()`: the old level, -1 for no window.
    pub fn set_window_level(&mut self, handle: usize, level: Option<i32>) -> i32 {
        let Some(window) = self.window_mut(handle) else {
            return -1;
        };
        let old = window.level;
        if let Some(level) = level.filter(|l| (0..=LEVEL_TOP).contains(l) && *l != old) {
            window.level = level;
            if level > old {
                self.raise(handle);
            } else {
                self.lower(handle);
            }
            self.remap();
        }
        old
    }

    /// `hb_ctw_MaxWindow()`: the highest open handle.
    pub fn max_window(&self) -> usize {
        self.stack.iter().copied().max().unwrap_or(0)
    }

    // ----- maps ---------------------------------------------------------

    fn set_map(map: &mut [usize], size: (i32, i32), value: usize, area: [i32; 4]) {
        let (height, width) = size;
        let [top, left, bottom, right] = area;
        let (top, left) = (top.max(0), left.max(0));
        let (bottom, right) = (bottom.min(height - 1), right.min(width - 1));
        for row in top..=bottom {
            for col in left..=right {
                map[(row * width + col) as usize] = value;
            }
        }
    }

    /// `hb_ctw_WindowMap()`: puts a window on top of the maps.
    fn map_window(&mut self, handle: usize) {
        let size = (self.map_height, self.map_width);
        let Some(window) = self.window(handle).filter(|w| !w.hidden) else {
            return;
        };
        let (first_row, first_col) = (window.first_row, window.first_col);
        let (height, width, shadow) = (window.height, window.width, window.shadow_attr);
        let last_row = first_row + height - 1;
        let last_col = first_col + width - 1;
        let area = [first_row, first_col, last_row, last_col];
        Self::set_map(&mut self.window_map, size, handle, area);
        Self::set_map(&mut self.shadow_map, size, 0, area);
        let board = self.board;
        if shadow != SHADOW_OFF
            && last_row >= board.top
            && last_col >= board.left
            && first_row <= board.bottom
            && first_col <= board.right
        {
            let (row, col) = (last_row + 1, last_col + self.shadow_width);
            let below = [row, first_col + self.shadow_width, row, col];
            Self::set_map(&mut self.shadow_map, size, handle, below);
            let right = [first_row + 1, first_col + width, row - 1, col];
            Self::set_map(&mut self.shadow_map, size, handle, right);
        }
    }

    /// `hb_ctw_RemapAllWindows()`.
    fn remap(&mut self) {
        if !self.allocated {
            return;
        }
        self.window_map.fill(0);
        self.shadow_map.fill(0);
        for i in 0..self.stack.len() {
            self.map_window(self.stack[i]);
        }
    }

    /// A new screen size (`hb_ctw_gt_Resize()`).
    pub fn resize(&mut self, height: i32, width: i32) {
        self.map_height = height;
        self.map_width = width;
        if self.allocated {
            self.shadow_width = shadow_width(height, width);
            let size = (height * width) as usize;
            self.window_map = vec![0; size];
            self.shadow_map = vec![0; size];
        }
        if self.board_set {
            self.set_board(0, 0, height - 1, width - 1);
        }
    }

    // ----- settings -----------------------------------------------------

    /// `hb_ctw_SetWindowBoard()`.
    pub fn set_board(&mut self, top: i32, left: i32, bottom: i32, right: i32) -> i32 {
        let bottom = bottom.min(self.map_height - 1);
        let right = right.min(self.map_width - 1);
        if top >= 0 && left >= 0 && top < bottom && left < right {
            self.board = Board {
                top,
                left,
                bottom,
                right,
            };
            self.board_set = true;
            self.remap();
            0
        } else {
            -1
        }
    }

    /// `hb_ctw_SetMoveStep()`.
    pub fn set_step(&mut self, vertical: i32, horizontal: i32) -> i32 {
        if vertical < self.map_height && horizontal < self.map_width {
            self.step = (vertical, horizontal);
            0
        } else {
            -1
        }
    }

    // ----- windows ------------------------------------------------------

    /// The first part of `hb_ctw_CreateWindow()`: the maps and the board
    /// at the first window, the size and the position of the new one.
    /// `None` when the size is not possible.
    pub fn place(&mut self, top: i32, left: i32, bottom: i32, right: i32) -> Option<[i32; 4]> {
        if !self.allocated {
            self.allocated = true;
            self.shadow_width = shadow_width(self.map_height, self.map_width);
            if !self.board_set {
                self.set_board(0, 0, self.map_height - 1, self.map_width - 1);
            }
            let size = (self.map_height * self.map_width) as usize;
            self.window_map = vec![0; size];
            self.shadow_map = vec![0; size];
        }
        let board = self.board;
        let height = (bottom - top + 1).min(board.bottom - board.top + 1);
        let width = (right - left + 1).min(board.right - board.left + 1);
        if !(1..=MAX_SIZE).contains(&height) || !(1..=MAX_SIZE).contains(&width) {
            return None;
        }
        let [may_top, may_left, may_bottom, may_right] = self.border;
        let min_row = board.top - if may_top { height } else { 0 };
        let max_row = board.bottom + 1 - if may_bottom { 0 } else { height };
        let min_col = board.left - if may_left { width } else { 0 };
        let max_col = board.right + 1 - if may_right { 0 } else { width };
        let row = if top < min_row { min_row } else { top.min(max_row) };
        let col = if left < min_col { min_col } else { left.min(max_col) };
        Some([row, col, height, width])
    }

    /// The second part of `hb_ctw_CreateWindow()`: the window with its
    /// cells goes on top and becomes current. The caller keeps the state
    /// of the previous current window.
    pub fn add(&mut self, [row, col, height, width]: [i32; 4], cells: Vec<Cell>, state: State) -> usize {
        let window = Window {
            state,
            shadow_attr: self.shadow_attr,
            hidden: false,
            level: LEVEL_DEFAULT,
            top_margin: 0,
            left_margin: 0,
            bottom_margin: 0,
            right_margin: 0,
            height,
            width,
            first_row: row,
            first_col: col,
            cells,
        };
        let handle = match self.windows.iter().skip(1).position(Option::is_none) {
            Some(i) => i + 1,
            None => {
                self.windows.push(None);
                self.windows.len() - 1
            }
        };
        self.windows[handle] = Some(window);
        self.stack.push(handle);
        self.current = handle;
        self.lower_new(handle);
        handle
    }

    /// Puts a new window, which is the last in the stack, below the
    /// windows of higher levels.
    fn lower_new(&mut self, handle: usize) {
        let level = self.level(handle);
        let higher = self.stack.iter().rev().skip(1);
        let count = higher.take_while(|&&h| self.level(h) > level).count();
        if count == 0 {
            self.map_window(handle);
        } else {
            let last = self.stack.len() - 1;
            self.stack[last - count..].rotate_right(1);
            self.remap();
        }
    }

    /// Whether a new window gets the cells of the screen under it: not
    /// with a shadow.
    pub fn clears(&self) -> bool {
        self.shadow_attr >= 0
    }

    /// `hb_ctw_SelectWindow()` without the state: the window goes on top.
    /// Returns whether the current window changed.
    pub fn select(&mut self, handle: usize) -> bool {
        if handle == 0 {
            let changed = self.current != 0;
            self.current = 0;
            return changed;
        }
        if handle == self.current || self.window(handle).is_none() {
            return false;
        }
        self.current = handle;
        if self.raise(handle) {
            if self.stack.last() == Some(&handle) {
                self.map_window(handle);
            } else {
                self.remap();
            }
        }
        true
    }

    /// `hb_ctw_CloseWindow()` without the state. Returns whether the
    /// window existed.
    pub fn close(&mut self, handle: usize) -> bool {
        if self.window(handle).is_none() || handle == 0 {
            return false;
        }
        self.windows[handle] = None;
        self.stack.retain(|&h| h != handle);
        if handle == self.current {
            self.current = self.stack.last().copied().unwrap_or(0);
        }
        self.remap();
        true
    }

    /// `hb_ctw_CloseAllWindows()` without the state.
    pub fn close_all(&mut self) -> bool {
        if self.stack.is_empty() {
            return false;
        }
        for handle in std::mem::take(&mut self.stack) {
            self.windows[handle] = None;
        }
        self.current = 0;
        self.remap();
        true
    }

    /// `hb_ctw_CenterWindow()`. xHarbour does not redraw here; the screen
    /// shows the new place at the next change of the windows. rHarbour
    /// puts the window there at once.
    pub fn center(&mut self, handle: usize, center: bool) -> i32 {
        let board = self.board;
        let Some(window) = self.counted_mut(handle) else {
            return -1;
        };
        if center {
            let (height, width) = (board.bottom - board.top + 1, board.right - board.left + 1);
            window.first_row = board.top;
            window.first_col = board.left;
            if height > window.height {
                window.first_row += (height - window.height) >> 1;
            }
            if width > window.width {
                window.first_col += (width - window.width) >> 1;
            }
        } else {
            if window.first_row > board.bottom - window.height + 1 {
                window.first_row = board.bottom - window.height + 1;
            }
            if window.first_row < board.top {
                window.first_row = board.top;
            }
            if window.first_col > board.right - window.width + 1 {
                window.first_col = board.right - window.width + 1;
            }
            if window.first_col < board.left {
                window.first_col = board.left;
            }
        }
        self.remap();
        handle as i32
    }

    /// `hb_ctw_MoveWindow()`.
    pub fn move_to(&mut self, handle: usize, row: i32, col: i32) -> i32 {
        let board = self.board;
        let [may_top, may_left, may_bottom, may_right] = self.border;
        let Some(window) = self.counted_mut(handle) else {
            return -1;
        };
        let (height, width) = (window.height, window.width);
        if row + if may_top { height } else { 0 } >= board.top
            && row + if may_bottom { 0 } else { height } <= board.bottom + 1
            && col + if may_left { width } else { 0 } >= board.left
            && col + if may_right { 0 } else { width } <= board.right + 1
        {
            window.first_row = row;
            window.first_col = col;
            self.remap();
            handle as i32
        } else {
            -1
        }
    }

    /// `hb_ctw_ChangeMargins()`: the margins grow by the arguments.
    pub fn change_margins(&mut self, handle: usize, top: i32, left: i32, bottom: i32, right: i32) -> i32 {
        let Some(window) = self.counted_mut(handle) else {
            return -1;
        };
        let top = (top + window.top_margin).max(0);
        let left = (left + window.left_margin).max(0);
        let bottom = (bottom + window.bottom_margin).max(0);
        let right = (right + window.right_margin).max(0);
        if top + bottom < window.height && left + right < window.width {
            window.top_margin = top;
            window.left_margin = left;
            window.bottom_margin = bottom;
            window.right_margin = right;
            handle as i32
        } else {
            -1
        }
    }

    /// `hb_ctw_GetWindowCords()`: `None` for no window.
    pub fn window_coords(&self, handle: usize, center: bool) -> Option<[i32; 4]> {
        let window = self.counted(handle)?;
        let (top, left) = if center {
            let board = self.board;
            let (height, width) = (board.bottom - board.top + 1, board.right - board.left + 1);
            (
                board.top + if height > window.height { (height - window.height) >> 1 } else { 0 },
                board.left + if width > window.width { (width - window.width) >> 1 } else { 0 },
            )
        } else {
            (window.first_row, window.first_col)
        };
        Some([top, left, top + window.height - 1, left + window.width - 1])
    }

    /// `hb_ctw_GetFormatCords()`: the margins, or the area inside them.
    pub fn format_coords(&self, handle: usize, relative: bool) -> Option<[i32; 4]> {
        let w = self.counted(handle)?;
        Some(if relative {
            [w.top_margin, w.left_margin, w.bottom_margin, w.right_margin]
        } else {
            [
                w.first_row + w.top_margin,
                w.first_col + w.left_margin,
                w.first_row + w.height - w.bottom_margin - 1,
                w.first_col + w.width - w.right_margin - 1,
            ]
        })
    }

    /// `hb_ctw_ChangeWindowHandle()` (`WAlias()`). xHarbour leaves the
    /// current handle on the old number; rHarbour moves it along.
    pub fn change_handle(&mut self, new: usize) -> i32 {
        let old = self.current;
        if old == new {
            return new as i32;
        }
        let free = self.window(new).is_none();
        if old == 0 || new == 0 || new > 255 || !free {
            return -1;
        }
        if self.windows.len() <= new {
            self.windows.resize_with(new + 1, || None);
        }
        self.windows[new] = self.windows[old].take();
        for h in &mut self.stack {
            if *h == old {
                *h = new;
            }
        }
        self.current = new;
        self.remap();
        new as i32
    }

    // ----- cells --------------------------------------------------------

    /// `hb_ctw_gt_GetScrChar()`: what the screen shows at a position.
    /// `base` is the cell of the screen under the windows.
    pub fn screen_cell(&self, row: i32, col: i32, base: Option<Cell>) -> Option<Cell> {
        if self.stack.is_empty() {
            return base;
        }
        let (handle, shadow) = if self.board.contains(row, col) {
            let i = (row * self.map_width + col) as usize;
            (self.window_map[i], self.shadow_map[i])
        } else {
            (0, 0)
        };
        let mut cell = match self.window(handle) {
            Some(w) => w.cell(row - w.first_row, col - w.first_col)?,
            None => base?,
        };
        if let Some(w) = self.window(shadow) {
            cell.color = match w.shadow_attr {
                SHADOW_EXT => darker(cell.color),
                SHADOW_EXT2 => 0x07,
                attr => attr as u8,
            };
            cell.attr |= ATTR_SHADOW;
        }
        Some(cell)
    }

    /// `hb_ctw_gt_GetChar()` in a window: the position is inside the
    /// margins, the cells of the margins can be read below them.
    pub fn window_cell(&self, row: i32, col: i32) -> Option<Cell> {
        let w = self.current_window()?;
        w.cell(row + w.top_margin, col + w.left_margin)
    }

    /// `hb_ctw_gt_PutChar()`: `Some(written)` when a window takes the
    /// cell, `None` when it goes to the screen.
    pub fn put(&mut self, row: i32, col: i32, cell: Cell) -> Option<bool> {
        let mut handle = self.current;
        if !self.stack.is_empty() && handle == 0 && self.board.contains(row, col) {
            let i = (row * self.map_width + col) as usize;
            handle = self.window_map[i];
            self.shadow_map[i] = 0;
        }
        if handle == 0 {
            return None;
        }
        let current = self.current;
        let w = self.window_mut(handle)?;
        let (r, c, height, width) = if current == 0 {
            // ctwin.c takes the width for the height here.
            (row - w.first_row, col - w.first_col, w.width, w.width)
        } else {
            (
                row + w.top_margin,
                col + w.left_margin,
                w.height - w.bottom_margin,
                w.width - w.right_margin,
            )
        };
        if r >= 0 && c >= 0 && r < height && c < width && r < w.height {
            let i = (r * w.width + c) as usize;
            w.cells[i] = cell;
            Some(true)
        } else {
            Some(false)
        }
    }
}

/// A color in the shadow -3: an intense foreground or background loses
/// the intensity, another one turns black; light gray on black when
/// nothing is left.
fn darker(color: u8) -> u8 {
    let mut color = color;
    if color & 0x80 == 0 {
        color &= 0x0F;
    }
    if color & 0x08 == 0 {
        color &= 0xF0;
    }
    match color & 0x77 {
        0 => 0x07,
        color => color,
    }
}

/// `hb_ctw_CalcShadowWidth()`.
fn shadow_width(rows: i32, cols: i32) -> i32 {
    if rows + rows >= cols {
        1
    } else {
        2
    }
}

/// Frames of `WBox()` by number: double, single, double top and single
/// sides, single top and double sides, then half and full blocks.
pub const WBOX_FRAMES: [&[u8; 8]; 4] = [
    b"\xDB\xDF\xDB\xDB\xDB\xDC\xDB\xDB",
    b"\xDE\xDF\xDD\xDD\xDD\xDC\xDE\xDE",
    b"\xDE\xDB\xDD\xDD\xDD\xDB\xDE\xDE",
    b"\xDB\xDB\xDB\xDB\xDB\xDB\xDB\xDB",
];

/// `_B_DOUBLE_SINGLE` and `_B_SINGLE_DOUBLE` (`hbapigt.h`).
const B_DOUBLE_SINGLE: &[u8] = b"\xD5\xCD\xB8\xB3\xBE\xCD\xD4\xB3";
const B_SINGLE_DOUBLE: &[u8] = b"\xD6\xC4\xB7\xBA\xBD\xC4\xD3\xBA";

/// The frame of `WBox( nFrame )` (`ctwfunc.c`): frames 0-3 and 8-11 are
/// filled with the clear character, 4-7 and 12-15 are not.
pub fn wbox_frame(frame: i32, clear_char: u8) -> Vec<u8> {
    let frame = if (0..=15).contains(&frame) { frame } else { 0 };
    let mut chars = match frame & 11 {
        0 => B_DOUBLE.to_vec(),
        1 => B_SINGLE.to_vec(),
        2 => B_DOUBLE_SINGLE.to_vec(),
        3 => B_SINGLE_DOUBLE.to_vec(),
        n => WBOX_FRAMES[(n & 3) as usize].to_vec(),
    };
    if frame & 4 == 0 {
        chars.push(clear_char);
    }
    chars
}

impl Gt {
    /// The CT windows, made when a window function first needs them.
    fn ctw(&mut self) -> &mut Ctw {
        let (height, width) = (self.height, self.width);
        self.ctw.get_or_insert_with(|| Box::new(Ctw::new(height, width)))
    }

    /// Whether the rules of the CT windows apply.
    pub(super) fn ctw_active(&self) -> bool {
        self.ctw.as_ref().is_some_and(|c| c.started)
    }

    /// The current CT window, `None` for the screen.
    pub(super) fn ctw_window(&self) -> Option<&Window> {
        self.ctw.as_ref().and_then(|c| c.current_window())
    }

    /// `hb_ctw_gt_SetPos()`: a column past the edge stops one past it, a
    /// negative column counts back from the previous row; a row can be
    /// at most one past the bottom and not above the top margin.
    pub(super) fn ctw_locate(&mut self, mut row: i32, mut col: i32) {
        let height = self.max_row() + 1;
        let width = self.max_col() + 1;
        if col > width {
            col = width;
        } else if col < 0 {
            row += col / width - 1;
            col = width + col % width;
        }
        if row > height {
            row = height;
        }
        match self.ctw_window() {
            Some(w) => row = row.max(-w.top_margin),
            None => row = row.max(0),
        }
        self.row = row;
        self.col = col;
    }

    /// `hb_ctw_gt_GetScrCursor()`: the cursor on the screen.
    pub(super) fn screen_cursor(&self) -> (i32, i32, i32) {
        let (mut row, mut col) = (self.row, self.col);
        let mut style = if row < 0 || col < 0 || row > self.max_row() || col > self.max_col() {
            SC_NONE
        } else {
            self.cursor_style
        };
        if let Some(ctw) = &self.ctw {
            if let Some(w) = ctw.current_window() {
                row += w.first_row + w.top_margin;
                col += w.first_col + w.left_margin;
                if !ctw.board.contains(row, col) {
                    style = SC_NONE;
                }
            }
        }
        if row < 0 || col < 0 || row >= self.height || col >= self.width {
            style = SC_NONE;
        }
        (row, col, style)
    }

    fn take_state(&mut self) -> State {
        State {
            row: self.row,
            col: self.col,
            colors: std::mem::take(&mut self.colors),
            color_index: self.color_index,
            cursor_style: self.cursor_style,
        }
    }

    fn load_state(&mut self, state: State) {
        self.row = state.row;
        self.col = state.col;
        self.colors = state.colors;
        self.color_index = state.color_index;
        self.cursor_style = state.cursor_style;
    }

    /// The current window changed from `from` (still open) to the
    /// current one: the terminal takes its state.
    fn ctw_switch(&mut self, from: usize) {
        let live = self.take_state();
        let ctw = self.ctw();
        *ctw.state_mut(from) = live;
        let to = ctw.current;
        let next = std::mem::take(ctw.state_mut(to));
        self.load_state(next);
    }

    /// The current window was closed: the terminal takes the state of
    /// the new current one.
    fn ctw_closed(&mut self) {
        let ctw = self.ctw();
        let to = ctw.current;
        let next = std::mem::take(ctw.state_mut(to));
        self.load_state(next);
    }

    // ----- the functions of ctwfunc.c ------------------------------------

    /// `hb_ctw_Init()` (`CtwInit()`).
    pub fn ctw_start(&mut self) -> bool {
        if !self.ctw().started {
            self.ctw().started = true;
            let (row, col) = (self.row, self.col);
            self.ctw_locate(row, col);
        }
        true
    }

    pub fn clear_color(&self) -> u8 {
        self.clear_color
    }

    pub fn set_clear_color(&mut self, color: u8) {
        self.clear_color = color;
    }

    pub fn clear_char(&self) -> u8 {
        self.clear_char
    }

    pub fn set_clear_char(&mut self, ch: u8) {
        self.clear_char = ch;
    }

    /// `WSetShadow()`: a color, -1 for no shadow, or -3 and -4 of Harbour;
    /// anything else changes nothing.
    pub fn ctw_set_shadow(&mut self, attr: i32) -> i32 {
        let ctw = self.ctw();
        let old = ctw.shadow_attr;
        if is_shadow(attr) {
            ctw.shadow_attr = attr;
        }
        old
    }

    /// `WHide()` and `WShow()`: the current window by default.
    pub fn ctw_set_hidden(&mut self, out: &mut dyn Write, handle: Option<i32>, hidden: bool) {
        let ctw = self.ctw();
        let handle = handle.map_or(ctw.current, |h| h.max(0) as usize);
        ctw.set_hidden(handle, hidden);
        self.flush(out);
    }

    /// `WShadow()` of the current window.
    pub fn ctw_window_shadow(&mut self, out: &mut dyn Write, attr: Option<i32>) -> i32 {
        let ctw = self.ctw();
        let old = ctw.set_window_shadow(ctw.current, attr);
        self.flush(out);
        old
    }

    /// `WLevel()` of the current window.
    pub fn ctw_window_level(&mut self, out: &mut dyn Write, level: Option<i32>) -> i32 {
        let ctw = self.ctw();
        let old = ctw.set_window_level(ctw.current, level);
        self.flush(out);
        old
    }

    /// `WSetMove()`.
    pub fn ctw_set_move(&mut self, mode: Option<bool>) -> bool {
        let ctw = self.ctw();
        let old = ctw.move_mode;
        if let Some(mode) = mode {
            ctw.move_mode = mode;
        }
        old
    }

    /// `WStep()`.
    pub fn ctw_set_step(&mut self, vertical: i32, horizontal: i32) -> i32 {
        self.ctw_start();
        self.ctw().set_step(vertical, horizontal)
    }

    /// `WMode()`: whether windows may leave the board on each side.
    pub fn ctw_set_border(&mut self, sides: [Option<bool>; 4]) -> i32 {
        self.ctw_start();
        let ctw = self.ctw();
        for (side, value) in ctw.border.iter_mut().zip(sides) {
            if let Some(value) = value {
                *side = value;
            }
        }
        0
    }

    /// `WBoard()`.
    pub fn ctw_set_board(&mut self, out: &mut dyn Write, area: [i32; 4]) -> i32 {
        self.ctw_start();
        let [top, left, bottom, right] = area;
        let result = self.ctw().set_board(top, left, bottom, right);
        self.flush(out);
        result
    }

    /// `WOpen()`: the new window is current; it gets the screen under
    /// it unless it is cleared.
    pub fn ctw_open(
        &mut self,
        out: &mut dyn Write,
        [top, left, bottom, right]: [i32; 4],
        clear: bool,
        color: i32,
    ) -> i32 {
        self.ctw_start();
        let Some(place) = self.ctw().place(top, left, bottom, right) else {
            return -1;
        };
        let clear = clear || self.ctw().clears();
        let [first_row, first_col, height, width] = place;
        let color = if color != 0 { color as u8 } else { self.color() };
        let blank = Cell {
            ch: self.clear_char,
            color,
            attr: 0,
        };
        let mut cells = Vec::with_capacity((height * width) as usize);
        for row in first_row..first_row + height {
            for col in first_col..first_col + width {
                let cell = if clear {
                    blank
                } else {
                    let base = self.base_cell(row, col);
                    let shown = self.ctw.as_ref().and_then(|c| c.screen_cell(row, col, base));
                    shown.map_or(
                        Cell {
                            ch: self.clear_char,
                            color: self.color(),
                            attr: 0,
                        },
                        |c| Cell { attr: 0, ..c },
                    )
                };
                cells.push(cell);
            }
        }
        let state = State {
            row: 0,
            col: 0,
            colors: self.colors.clone(),
            color_index: self.color_index,
            cursor_style: self.cursor_style,
        };
        let ctw = self.ctw();
        let from = ctw.current;
        let handle = ctw.add(place, cells, State::default());
        *ctw.state_mut(handle) = state;
        self.ctw_switch(from);
        self.flush(out);
        handle as i32
    }

    /// `WClose()`: closes the current window.
    pub fn ctw_close(&mut self, out: &mut dyn Write) -> i32 {
        let ctw = self.ctw();
        let handle = ctw.current;
        if !ctw.close(handle) {
            return -1;
        }
        self.ctw_closed();
        self.flush(out);
        self.ctw().current as i32
    }

    /// `WAClose()`.
    pub fn ctw_close_all(&mut self, out: &mut dyn Write) -> i32 {
        let ctw = self.ctw();
        let current = ctw.current;
        if !ctw.close_all() {
            return -1;
        }
        if current != 0 {
            self.ctw_closed();
        }
        self.flush(out);
        0
    }

    /// `WSelect()`: the window goes on top and becomes current.
    pub fn ctw_select(&mut self, out: &mut dyn Write, handle: Option<i32>) -> i32 {
        let ctw = self.ctw();
        let from = ctw.current;
        if let Some(handle) = handle {
            if handle >= 0 && ctw.select(handle as usize) {
                self.ctw_switch(from);
            }
            self.flush(out);
        }
        self.ctw().current as i32
    }

    /// `WNum()`.
    pub fn ctw_max_window(&mut self) -> i32 {
        self.ctw().max_window() as i32
    }

    /// `WBox()`: a frame around the current window; the margins grow by
    /// one inside it.
    pub fn ctw_box(&mut self, out: &mut dyn Write, frame: &[u8], color: i32) -> i32 {
        let (max_row, max_col) = (self.max_row(), self.max_col());
        if max_row <= 1 || max_col <= 1 {
            return -1;
        }
        let color = if color == 0 { self.color() } else { color as u8 };
        self.draw_box(0, 0, max_row, max_col, frame, color);
        let current = self.ctw().current;
        if self.ctw().counted(current).is_some() {
            self.locate(0, 0);
            self.ctw().change_margins(current, 1, 1, 1, 1);
        } else {
            self.locate(1, 1);
        }
        self.flush(out);
        0
    }

    /// `WFormat()`: the margins grow by the arguments; without them they
    /// go back to none.
    pub fn ctw_format(&mut self, margins: Option<[i32; 4]>) -> i32 {
        let ctw = self.ctw();
        let current = ctw.current;
        let [top, left, bottom, right] = match margins {
            Some(m) => m,
            None => ctw.format_coords(current, true).map_or([0; 4], |m| m.map(|n| -n)),
        };
        ctw.change_margins(current, top, left, bottom, right)
    }

    /// `WRow()`, `WCol()`, `WLastRow()`, `WLastCol()`.
    pub fn ctw_coords(&mut self, center: bool) -> [i32; 4] {
        let (max_row, max_col) = (self.max_row(), self.max_col());
        let ctw = self.ctw();
        ctw.window_coords(ctw.current, center)
            .unwrap_or([0, 0, max_row, max_col])
    }

    /// `WFRow()`, `WFCol()`, `WFLastRow()`, `WFLastCol()`.
    pub fn ctw_format_coords(&mut self, relative: bool) -> [i32; 4] {
        let (max_row, max_col) = (self.max_row(), self.max_col());
        let ctw = self.ctw();
        ctw.format_coords(ctw.current, relative).unwrap_or(if relative {
            [0; 4]
        } else {
            [0, 0, max_row, max_col]
        })
    }

    /// `WCenter()`.
    pub fn ctw_center(&mut self, out: &mut dyn Write, center: bool) -> i32 {
        let ctw = self.ctw();
        let result = ctw.center(ctw.current, center);
        self.flush(out);
        result
    }

    /// `WMove()`.
    pub fn ctw_move(&mut self, out: &mut dyn Write, row: i32, col: i32) -> i32 {
        let ctw = self.ctw();
        let result = ctw.move_to(ctw.current, row, col);
        self.flush(out);
        result
    }

    /// `CtwLastKey()`.
    pub fn ctw_last_key(&mut self) -> i32 {
        self.ctw_start();
        self.ctw().last_key
    }

    /// `WAlias()`.
    pub fn ctw_alias(&mut self, handle: i32) -> i32 {
        if (0..=255).contains(&handle) {
            self.ctw().change_handle(handle as usize)
        } else {
            -1
        }
    }

    /// `WList()`: the handles from the bottom window to the top one, with
    /// Chr( 0 ) for the screen below them, or on top when it is current.
    pub fn ctw_list(&mut self) -> Vec<u8> {
        let ctw = self.ctw();
        if ctw.open_count() == 0 {
            return vec![0];
        }
        let handles = ctw.stack().iter().map(|&h| h as u8);
        if ctw.current == 0 {
            handles.chain(std::iter::once(0)).collect()
        } else {
            std::iter::once(0).chain(handles).collect()
        }
    }

    /// `hb_ctw_gt_Alert()`: once CT windows started, Alert() opens a
    /// window in the middle of the screen. The message breaks only at
    /// line feeds; the buttons have no spaces around them.
    pub(super) fn ctw_alert(
        &mut self,
        out: &mut dyn Write,
        message: &[u8],
        options: &[Vec<u8>],
        color_norm: u8,
        color_high: u8,
        mut delay: f64,
    ) -> i32 {
        let max_width = (self.width - 4) as usize;
        let mut lines: Vec<&[u8]> = message.split(|&c| c == b'\n').collect();
        if lines.last().is_some_and(|l| l.is_empty()) {
            lines.pop();
        }
        let buttons_width =
            options.iter().map(Vec::len).sum::<usize>() + 3 * (options.len() - 1);
        let width = lines
            .iter()
            .map(|l| l.len())
            .chain(std::iter::once(buttons_width))
            .max()
            .unwrap_or(0)
            .min(max_width);
        lines.truncate((self.height - 4).max(0) as usize);
        let count = lines.len() as i32;
        let w = width as i32;
        let top = (self.height - count - 4) >> 1;
        let left = (self.width - w - 4) >> 1;
        let norm = if color_norm == 0 { 0x4F } else { color_norm };
        let high = if color_high == 0 { 0x1F } else { color_high };

        let disp_count = self.disp_count;
        if disp_count == 0 {
            self.disp_count += 1;
        }
        let area = [top, left, top + count + 3, left + w + 3];
        self.ctw_open(out, area, true, i32::from(norm));
        self.ctw_box(out, B_SINGLE, i32::from(norm));
        self.cursor_style = SC_NONE;
        for (i, line) in lines.iter().enumerate() {
            let len = line.len().min(width) as i32;
            if len > 0 {
                let col = ((w - len + 1) >> 1) + 1;
                self.put_text(i as i32, col, norm, &line[..len as usize]);
            }
        }
        let button_col = ((w - buttons_width as i32) >> 1) + 1;
        let mut pos = 1usize;
        let mut chosen = 0;
        while chosen == 0 {
            let mut col = button_col;
            for (i, option) in options.iter().enumerate() {
                let color = if i + 1 == pos { high } else { norm };
                self.put_text(count + 1, col, color, option);
                col += option.len() as i32 + 3;
            }
            self.disp_count = 0;
            self.flush(out);
            let key = self.inkey(out, true, delay, super::key::INKEY_ALL);
            if key == super::key::ESC {
                break;
            } else if key == super::key::ENTER || key == 32 || key == 0 {
                chosen = pos;
            } else if key == super::key::LEFT || key == super::key::SH_TAB {
                pos = if pos == 1 { options.len() } else { pos - 1 };
                delay = 0.0;
            } else if key == super::key::RIGHT || key == super::key::TAB {
                pos = if pos == options.len() { 1 } else { pos + 1 };
                delay = 0.0;
            } else if key == super::mouse::K_LBUTTONDOWN {
                let (row, mcol) = self.mouse_pos();
                if row == count + 1 {
                    let mut col = button_col;
                    for (i, option) in options.iter().enumerate() {
                        let len = option.len() as i32;
                        if mcol >= col && mcol < col + len {
                            chosen = i + 1;
                            break;
                        }
                        col += len + 3;
                    }
                }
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
        self.ctw_close(out);
        self.disp_count = disp_count;
        self.flush(out);
        chosen as i32
    }

    /// `hb_ctw_gt_Exit()`: the windows close when the program ends.
    pub(super) fn ctw_exit(&mut self) {
        if let Some(ctw) = &mut self.ctw {
            let current = ctw.current;
            if ctw.close_all() && current != 0 {
                self.ctw_closed();
            }
        }
    }
}
