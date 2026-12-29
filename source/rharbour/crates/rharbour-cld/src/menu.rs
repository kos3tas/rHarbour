//! The menu bar.

use crate::screen::{Rect, Screen};
use crate::ui::{Action, Ui};
use crate::{color, Cld};
use rharbour_runtime::gt::{key, mouse, SC_NONE};

/// The letter after `~` chooses an item.
pub(crate) enum Item {
    Action(&'static str, Action),
    /// An item with a mark when it is on.
    Switch(&'static str, Action, fn(&Cld) -> bool),
    Line,
}

pub(crate) struct Menu {
    pub title: &'static str,
    pub items: &'static [Item],
}

use Item::{Action as A, Line as L, Switch as S};

pub(crate) const MENUS: &[Menu] = &[
    Menu {
        title: " ~File ",
        items: &[
            A(" ~Open...", Action::Open),
            A(" ~Resume", Action::Resume),
            A(" O~S Shell", Action::Shell),
            L,
            A(" e~Xit    Alt-X ", Action::Quit),
        ],
    },
    Menu {
        title: " ~Locate ",
        items: &[
            A(" ~Find", Action::Find),
            A(" ~Next", Action::FindNext),
            A(" ~Previous", Action::FindPrevious),
            A(" ~Goto line...", Action::GotoLine),
            L,
            S(" ~Case sensitive ", Action::MatchCase, |d| d.set.match_case),
        ],
    },
    Menu {
        title: " ~View ",
        items: &[
            A(" ~Sets", Action::Sets),
            A(" ~WorkAreas   F6", Action::WorkAreas),
            A(" ~App Screen  F4 ", Action::AppScreen),
            L,
            S(" ~CallStack", Action::CallStack, |d| d.set.call_stack),
        ],
    },
    Menu {
        title: " ~Run ",
        items: &[
            S(" ~Animate", Action::Animate, |d| d.animate),
            A(" ~Step              F8 ", Action::Step),
            A(" ~Trace            F10", Action::Trace),
            A(" ~Go                F5", Action::Go),
            A(" to ~Cursor         F7", Action::ToCursor),
            A(" ~Next routine Ctrl-F5", Action::NextRoutine),
            L,
            A(" s~Peed...", Action::Speed),
        ],
    },
    Menu {
        title: " ~Point ",
        items: &[
            A(" ~Watchpoint...", Action::AddWatch),
            A(" ~Tracepoint...", Action::AddTrace),
            A(" ~Breakpoint   F9 ", Action::Breakpoint),
            A(" ~List breakpoints", Action::ListBreakpoints),
            A(" ~Delete...", Action::DeleteWatch),
        ],
    },
    Menu {
        title: " ~Monitor ",
        items: &[
            S(" ~Public", Action::MonitorPublic, |d| d.set.monitor.public),
            S(" pri~Vate ", Action::MonitorPrivate, |d| d.set.monitor.private),
            S(" ~Static", Action::MonitorStatic, |d| d.set.monitor.statics),
            S(" ~Local", Action::MonitorLocal, |d| d.set.monitor.local),
            L,
            S(" ~All", Action::MonitorAll, |d| d.set.monitor.all()),
            S(" s~Ort", Action::MonitorSort, |d| d.set.monitor.sort),
        ],
    },
    Menu {
        title: " ~Options ",
        items: &[
            S(" ~Preprocessed Code", Action::Ppo, |d| d.set.ppo),
            S(" ~Line Numbers", Action::LineNumbers, |d| d.set.line_numbers),
            A(" ~Exchange Screens", Action::NotSupported),
            A(" swap on ~Input", Action::NotSupported),
            S(" code~Block Trace", Action::BlockTrace, |d| d.set.block_trace),
            A(" ~Menu Bar", Action::NotSupported),
            S(" mono ~Display", Action::Mono, |d| d.set.mono),
            A(" ~Colors...", Action::Colors),
            A(" ~Tab Width...", Action::TabWidth),
            A(" path for ~Files...", Action::Path),
            S(" R~un at startup", Action::RunAtStartup, |d| d.set.run_at_startup),
            L,
            A(" ~Save Settings...", Action::SaveSettings),
            A(" ~Restore Settings... ", Action::RestoreSettings),
        ],
    },
    Menu {
        title: " ~Window ",
        items: &[
            A(" ~Next      Tab ", Action::NextWindow),
            A(" ~Prev   Sh-Tab", Action::PreviousWindow),
            A(" ~Move", Action::MoveWindow),
            A(" ~Size", Action::SizeWindow),
            A(" ~Zoom       F2", Action::Zoom),
            A(" ~Iconize", Action::NotSupported),
            L,
            A(" ~Tile", Action::Tile),
        ],
    },
    Menu {
        title: " ~Help ",
        items: &[
            A(" ~About Help ", Action::Help(0)),
            L,
            A(" ~Keys", Action::Help(1)),
            A(" ~Windows", Action::Help(3)),
            A(" ~Menus", Action::Help(4)),
            A(" ~Commands", Action::Help(5)),
        ],
    },
];

fn length(title: &str) -> i32 {
    title.chars().filter(|c| *c != '~').count() as i32
}

/// The letter that chooses a title.
fn hot(title: &str) -> char {
    let after = title.split_once('~').map_or("", |(_, after)| after);
    after.chars().next().unwrap_or(' ').to_ascii_uppercase()
}

/// Draws a title with its letter in another color.
fn draw_title(screen: &mut Screen, row: i32, col: i32, title: &str, color: u8, high: u8) {
    let mut col = col;
    let mut letter = false;
    for ch in title.chars() {
        if ch == '~' {
            letter = true;
            continue;
        }
        let color = if std::mem::take(&mut letter) { high } else { color };
        screen.text(row, col, ch.encode_utf8(&mut [0; 4]), color);
        col += 1;
    }
}

/// First column of a menu title.
fn column(menu: usize) -> i32 {
    MENUS[..menu].iter().map(|menu| length(menu.title)).sum()
}

/// The menu under Alt and a letter.
pub(crate) fn by_key(key: i32) -> Option<usize> {
    let letter = key::ALT_LETTERS.iter().position(|k| *k == key)?;
    MENUS.iter().position(|menu| hot(menu.title) as usize == letter + 'A' as usize)
}

/// The menu whose title is at a column of the bar.
pub(crate) fn by_column(col: i32) -> Option<usize> {
    (0..MENUS.len()).find(|i| (column(*i)..column(i + 1)).contains(&col))
}

pub(crate) fn draw_bar(ui: &mut Ui, open: Option<usize>) {
    let right = ui.scr.max_col();
    let (normal, high) = (ui.color(color::MENU), ui.color(color::MENU_HIGH));
    ui.scr.fill(Rect::new(0, 0, 0, right), normal);
    for (i, menu) in MENUS.iter().enumerate() {
        let (normal, high) = if open == Some(i) {
            (ui.color(color::MENU_SELECTED), ui.color(color::MENU_SELECTED_HIGH))
        } else {
            (normal, high)
        };
        draw_title(&mut ui.scr, 0, column(i), menu.title, normal, high);
    }
}

fn draw_popup(ui: &mut Ui, area: Rect, items: &[Item], current: usize) {
    let normal = (ui.color(color::MENU), ui.color(color::MENU_HIGH));
    let selected = (ui.color(color::MENU_SELECTED), ui.color(color::MENU_SELECTED_HIGH));
    ui.scr.fill(area, normal.0);
    ui.scr.frame(area, false, normal.0);
    for (row, item) in (area.top + 1..).zip(items) {
        let (color, high) = if row - area.top - 1 == current as i32 { selected } else { normal };
        let (title, on) = match item {
            Item::Action(title, _) => (*title, false),
            Item::Switch(title, _, on) => (*title, on(ui.d)),
            Item::Line => {
                let line = "─".repeat(area.cols());
                ui.scr.text(row, area.left, &format!("├{line}┤"), normal.0);
                continue;
            }
        };
        ui.scr.field(row, area.left + 1, if on { "√" } else { "" }, area.cols(), color);
        draw_title(&mut ui.scr, row, area.left + 2, title, color, high);
    }
    ui.scr.shadow(area);
}

/// Opens a menu; gives the chosen action.
pub(crate) fn choose(ui: &mut Ui, menu: usize) -> Option<Action> {
    let mut open = menu;
    let mut current = 0;
    ui.draw();
    let below = ui.scr.save();
    loop {
        let items = MENUS[open].items;
        let width = |item: &Item| match item {
            Item::Action(title, _) | Item::Switch(title, ..) => length(title),
            Item::Line => 0,
        };
        let width = items.iter().map(width).max().unwrap_or(0) + 1;
        let left = column(open).min(ui.scr.max_col() - width - 1).max(0);
        let area = Rect::new(1, left, items.len() as i32 + 2, left + width + 1);
        ui.scr.restore(&below);
        draw_bar(ui, Some(open));
        draw_popup(ui, area, items, current);
        ui.scr.cursor(0, 0, SC_NONE);
        let key = ui.key();
        let mut chosen = None;
        let is_line = |i: usize| matches!(items[i], Item::Line);
        match key {
            key::ESC => return None,
            key::LEFT => open = (open + MENUS.len() - 1) % MENUS.len(),
            key::RIGHT => open = (open + 1) % MENUS.len(),
            key::UP | key::DOWN => {
                let step = if key == key::UP { items.len() - 1 } else { 1 };
                current = (current + step) % items.len();
                if is_line(current) {
                    current = (current + step) % items.len();
                }
            }
            key::HOME => current = 0,
            key::END => current = items.len() - 1,
            key::ENTER => chosen = Some(current),
            mouse::K_LBUTTONDOWN => {
                let (row, col) = ui.scr.mouse();
                if row == 0 {
                    open = by_column(col)?;
                } else if !area.contains(row, col) {
                    return None;
                } else if row > area.top && row < area.bottom {
                    chosen = Some((row - area.top - 1) as usize);
                }
            }
            _ => {
                if let Some(menu) = by_key(key) {
                    open = menu;
                } else if let Some(ch) = ui.scr.char_of(key) {
                    let title = |item: &Item| match item {
                        Item::Action(title, _) | Item::Switch(title, ..) => hot(title),
                        Item::Line => ' ',
                    };
                    chosen = items.iter().position(|item| title(item) == ch.to_ascii_uppercase());
                }
            }
        }
        if !std::ptr::eq(MENUS[open].items, items) {
            current = 0;
        } else if let Some(chosen) = chosen {
            match items[chosen] {
                Item::Action(_, action) | Item::Switch(_, action, _) => return Some(action),
                Item::Line => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_are_unique() {
        for menu in MENUS {
            let mut letters: Vec<char> = menu
                .items
                .iter()
                .filter_map(|item| match item {
                    Item::Action(title, _) | Item::Switch(title, ..) => Some(hot(title)),
                    Item::Line => None,
                })
                .collect();
            let count = letters.len();
            letters.sort_unstable();
            letters.dedup();
            assert_eq!(letters.len(), count, "{}", menu.title);
        }
        assert_eq!(by_key(key::ALT_LETTERS[5]), Some(0));
        assert_eq!(by_key(key::ALT_LETTERS[25]), None);
        assert_eq!(by_column(15), Some(2));
    }
}
