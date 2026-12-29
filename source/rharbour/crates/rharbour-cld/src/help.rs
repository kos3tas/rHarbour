//! The help window.

use crate::screen::{move_in_list, Rect};
use crate::ui::Ui;
use rharbour_runtime::gt::{key, mouse, SC_NONE};

/// Topics with their texts.
const TOPICS: &[(&str, &str)] = &[
    (
        "About Help",
        "Up, Down        Select a topic.\n\
         PgUp, PgDn      Turn the pages of the text.\n\
         Esc             Return to the debugger.\n\
         \n\
         This debugger follows CLD, the debugger of\n\
         Clipper, as xHarbour has it.\n\
         \n\
         Typed characters always go to the command line;\n\
         Enter runs the command.",
    ),
    (
        "Keys",
        "F1         Help\n\
         F2         Zoom the active window\n\
         F3         Repeat the last command\n\
         F4         Screen of the program\n\
         F5         Go: run to the next stop\n\
         Ctrl-F5    Run to the next routine\n\
         F6         Work areas\n\
         F7         Run to the cursor line\n\
         F8         Step: also into functions\n\
         F9         Breakpoint on the cursor line\n\
         F10        Trace: functions as one step\n\
         Alt-X      End the program\n\
         \n\
         Tab        Next window\n\
         Shift-Tab  Previous window\n\
         Alt-letter Menu\n\
         Alt-U      Command window larger\n\
         Alt-D      Command window smaller\n\
         \n\
         In the program Alt-D stops it.",
    ),
    (
        "Window keys",
        "Up, Down, PgUp, PgDn, Ctrl-PgUp, Ctrl-PgDn\n\
         \x20          Move the cursor line. In the Command\n\
         \x20          window recall the last commands.\n\
         Left, Right, Home, End\n\
         \x20          Scroll the source sideways, move in the\n\
         \x20          command line.\n\
         Enter      Inspect or change a variable in the\n\
         \x20          Monitor window, change an expression\n\
         \x20          in the Watch window.\n\
         Ctrl-Enter Inspect a value in the Watch window\n\
         Del        Remove it from the Watch window\n\
         Esc        Clear the command line\n\
         \n\
         Mouse: click selects, double click sets a\n\
         breakpoint or inspects, the bars at the top\n\
         and at the bottom work as buttons.",
    ),
    (
        "Windows",
        "Code       The source; the line that runs next has\n\
         \x20          another color, breakpoints too.\n\
         Monitor    Variables of the function by class,\n\
         \x20          see the menu Monitor.\n\
         Watch      Watchpoints (wp) and tracepoints (tp).\n\
         Calls      The call stack. The other windows\n\
         \x20          follow the selected call.\n\
         Command    Commands and their answers.\n\
         \n\
         Window:Move and Window:Size work with the arrows\n\
         and Enter, Window:Tile puts all windows back.",
    ),
    (
        "Menus",
        "File       Another source, back to the line that\n\
         \x20          runs, the shell of the system, end\n\
         Locate     Search in the source\n\
         View       SET values, work areas, the screen of\n\
         \x20          the program, the call stack\n\
         Run        Steps; Animate steps by itself with the\n\
         \x20          pause of Speed until a key is pressed\n\
         Point      Watchpoints, tracepoints, breakpoints\n\
         Monitor    Classes of variables to show\n\
         Options    Look, search path of sources, settings\n\
         Window     Windows",
    ),
    (
        "Commands",
        "? exp            Show a value\n\
         ?? exp           Inspect a value\n\
         ANIMATE          Step by itself\n\
         BP [line [file]] Breakpoint on or off\n\
         BP function      Breakpoint in a function\n\
         CALLSTACK [ON|OFF]\n\
         DELETE ALL [BP|WP|TP]\n\
         DELETE BP|WP|TP number\n\
         DOS [command]    Shell of the system\n\
         FIND [text]      Search from the start\n\
         GO               Run\n\
         GOTO line        Move the cursor line\n\
         INPUT file       Commands from a file\n\
         LIST BP|WP|TP\n\
         MONITOR ALL|LOCAL|PRIVATE|PUBLIC|STATIC|SORT\n\
         NEXT, PREV       Search again\n\
         NUM [ON|OFF]     Line numbers\n\
         OPTIONS COLORS {...}\n\
         OPTIONS MONO [OFF]\n\
         OPTIONS NORUNATSTARTUP\n\
         OPTIONS PATH folders\n\
         OPTIONS TAB width\n\
         OUTPUT           Screen of the program\n\
         QUIT             End the program\n\
         RESUME           Back to the line that runs\n\
         SPEED tenths     Pause of ANIMATE\n\
         STEP             One line\n\
         TP exp           Stop when a value changes\n\
         VIEW CALLSTACK|SETS|WORKAREAS|file\n\
         WINDOW NEXT|PREV|ZOOM|TILE\n\
         WINDOW MOVE row col\n\
         WINDOW SIZE rows cols\n\
         WP exp           Show a value all the time\n\
         \n\
         Commands can be shortened: G is GO.",
    ),
    (
        "Script files",
        "A script is a text file with commands of the\n\
         debugger, one on each line. Lines that start\n\
         with * or // are remarks.\n\
         \n\
         INIT.CLD in the current folder runs when the\n\
         program starts. Options:Save Settings writes it.\n\
         INPUT runs any other script.",
    ),
];

const TOPIC_WIDTH: i32 = 13;

impl Ui<'_> {
    pub fn help(&mut self, topic: usize) {
        let mut topic = topic;
        let mut page = 0;
        self.draw();
        let below = self.scr.save();
        let area = Rect::new(2, 2, self.scr.max_row() - 2, self.scr.max_col() - 2);
        let modal = self.modal();
        loop {
            self.scr.restore(&below);
            self.scr.window(area, "Help", true, modal.text);
            let line = area.left + TOPIC_WIDTH + 1;
            for row in area.top + 1..area.bottom {
                self.scr.text(row, line, "│", modal.text);
            }
            for (row, (i, (title, _))) in (area.top + 1..).zip(TOPICS.iter().enumerate()) {
                let color = if i == topic { modal.selected } else { modal.text };
                self.scr.field(row, area.left + 1, title, TOPIC_WIDTH as usize, color);
            }
            let lines: Vec<&str> = TOPICS[topic].1.lines().collect();
            let pages = lines.len().div_ceil(area.rows()).max(1);
            page = page.min(pages - 1);
            let shown = lines.iter().skip(page * area.rows()).take(area.rows());
            for (row, text) in (area.top + 1..).zip(shown) {
                let width = (area.right - line - 2).max(1) as usize;
                self.scr.field(row, line + 2, text, width, modal.text);
            }
            let number = format!(" Page {} of {pages} ", page + 1);
            self.scr.text(area.bottom, area.right - 16, &number, modal.text);
            self.scr.shadow(area);
            self.scr.cursor(0, 0, SC_NONE);
            match self.key() {
                key::ESC => return,
                key::PGUP => page = page.saturating_sub(1),
                key::PGDN | 32 => page += 1,
                mouse::K_LBUTTONDOWN => {
                    let (row, col) = self.scr.mouse();
                    let at = (row - area.top - 1) as usize;
                    if !area.contains(row, col) || (row == area.top && col <= area.left + 3) {
                        return;
                    }
                    if row > area.top && at < TOPICS.len() && col < line {
                        (topic, page) = (at, 0);
                    }
                }
                key => {
                    if move_in_list(key, &mut topic, TOPICS.len(), 1) {
                        page = 0;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_fit() {
        for (title, text) in TOPICS {
            assert!(title.len() <= TOPIC_WIDTH as usize);
            for line in text.lines() {
                assert!(line.len() <= 58, "{line}");
            }
        }
    }
}
