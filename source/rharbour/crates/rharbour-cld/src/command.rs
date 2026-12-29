//! Commands of the Command window and of `init.cld`.

use crate::ui::{Action, Ui};
use crate::{color, Breakpoint, Monitor, Settings};
use std::path::PathBuf;

/// `[row] [col]` of the WINDOW commands.
fn two_numbers(text: &str) -> Option<(i32, i32)> {
    let mut words = text.split_whitespace();
    let first = words.next()?.parse().ok()?;
    let second = words.next()?.parse().ok()?;
    ((0..1000).contains(&first) && (0..1000).contains(&second)).then_some((first, second))
}

/// A word with the rest of the line; the word in upper case.
fn split(text: &str) -> (String, &str) {
    let text = text.trim();
    let (word, rest) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    (word.to_uppercase(), rest.trim())
}

/// The first name that starts with a word; an empty word has none.
fn by_prefix(names: &[&'static str], word: &str) -> Option<&'static str> {
    let mut names = names.iter().copied();
    names.find(|name| !word.is_empty() && name.starts_with(word))
}

/// The commands. A shorter word stands for the first one that starts with
/// it, in this order.
const COMMANDS: &[&str] = &[
    "ANIMATE",
    "BP",
    "CALLSTACK",
    "DOS",
    "FIND",
    "GO",
    "GOTO",
    "HELP",
    "INPUT",
    "MONITOR",
    "NEXT",
    "NUM",
    "OPTIONS",
    "OUTPUT",
    "PREV",
    "QUIT",
    "RESUME",
    "SPEED",
    "STEP",
    "TP",
    "VIEW",
    "WINDOW",
    "WP",
    // Commands of CLD that xHarbour does not have.
    "DELETE",
    "FILE",
    "LIST",
    "LOCATE",
    "POINT",
    "RUN",
];

impl Ui<'_> {
    /// Runs a typed command.
    pub fn command(&mut self, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        self.remember(text);
        self.log(format!("> {text}"));
        if self.execute(text).is_none() {
            self.log("Command error".to_string());
        }
    }

    /// `None`: there is no such command.
    fn execute(&mut self, text: &str) -> Option<()> {
        if let Some(expression) = text.strip_prefix("??") {
            if self.active {
                self.inspect_expression(expression.trim());
            }
            return Some(());
        }
        if let Some(expression) = text.strip_prefix('?') {
            if self.active {
                let answer = match self.evaluate(expression.trim(), true) {
                    Ok(value) => crate::ui::short_value(&value),
                    Err(error) => format!("Error: {error}"),
                };
                self.log(answer);
            }
            return Some(());
        }
        let (word, rest) = split(text);
        let (param, param_rest) = split(rest);
        let on_off = |old: bool| match param.as_str() {
            "" => Some(!old),
            "ON" => Some(true),
            "OFF" => Some(false),
            _ => None,
        };
        let command = by_prefix(COMMANDS, &word)?;
        // Before the program starts there is nothing to show or to step.
        let needs_screen = matches!(
            command,
            "ANIMATE" | "DOS" | "FIND" | "GO" | "GOTO" | "HELP" | "NEXT" | "OUTPUT" | "PREV"
                | "QUIT" | "RESUME" | "STEP" | "LIST" | "FILE" | "LOCATE"
        );
        if needs_screen && !self.active {
            return Some(());
        }
        match command {
            "ANIMATE" => self.act(Action::Animate),
            "BP" if rest.is_empty() => self.act(Action::Breakpoint),
            "BP" => self.breakpoint(rest)?,
            "CALLSTACK" => self.d.set.call_stack = on_off(self.d.set.call_stack)?,
            "DOS" => self.shell(rest),
            "FIND" if rest.is_empty() => self.act(Action::Find),
            "FIND" => self.find(Some(rest), false),
            "GO" => self.act(Action::Go),
            "GOTO" => self.goto_line(rest.parse().ok()?),
            "HELP" => self.act(Action::Help(0)),
            "INPUT" if !rest.is_empty() => self.script(rest),
            "MONITOR" => self.monitor(&param)?,
            "NEXT" => self.act(Action::FindNext),
            "NUM" => self.d.set.line_numbers = on_off(self.d.set.line_numbers)?,
            "OPTIONS" => self.options(&param, param_rest)?,
            "OUTPUT" => self.act(Action::AppScreen),
            "PREV" => self.act(Action::FindPrevious),
            "QUIT" => self.act(Action::Quit),
            "RESUME" => self.act(Action::Resume),
            "SPEED" if rest.is_empty() && self.active => self.act(Action::Speed),
            "SPEED" => self.d.set.speed = rest.parse::<u32>().ok()?.min(600),
            "STEP" => self.act(Action::Step),
            "TP" | "WP" if rest.is_empty() => return None,
            "TP" => self.add_watch(rest, true),
            "WP" => self.add_watch(rest, false),
            "VIEW" => self.view(&param, rest)?,
            "WINDOW" => self.window(&param, param_rest)?,
            "DELETE" => self.delete(&param, param_rest)?,
            "LIST" => self.list(&param)?,
            "FILE" => match by_prefix(&["OPEN", "RESUME", "SHELL", "DOS", "EXIT"], &param)? {
                "OPEN" if param_rest.is_empty() => self.act(Action::Open),
                "OPEN" => self.open(param_rest),
                "RESUME" => self.act(Action::Resume),
                "EXIT" => self.act(Action::Quit),
                _ => self.shell(param_rest),
            },
            "LOCATE" => {
                let names = ["FIND", "NEXT", "PREVIOUS", "GOTO", "CASE"];
                match by_prefix(&names, &param)? {
                    "FIND" if param_rest.is_empty() => self.act(Action::Find),
                    "FIND" => self.find(Some(param_rest), false),
                    "NEXT" => self.act(Action::FindNext),
                    "PREVIOUS" => self.act(Action::FindPrevious),
                    "GOTO" => self.goto_line(param_rest.parse().ok()?),
                    _ => self.act(Action::MatchCase),
                }
            }
            "POINT" => {
                let names = ["WATCHPOINT", "TRACEPOINT", "BREAKPOINT", "DELETE"];
                match by_prefix(&names, &param)? {
                    "WATCHPOINT" if !param_rest.is_empty() => self.add_watch(param_rest, false),
                    "TRACEPOINT" if !param_rest.is_empty() => self.add_watch(param_rest, true),
                    "BREAKPOINT" if !param_rest.is_empty() => self.breakpoint(param_rest)?,
                    "BREAKPOINT" if self.active => self.act(Action::Breakpoint),
                    "DELETE" => {
                        let (what, number) = split(param_rest);
                        self.delete(&what, number)?;
                    }
                    _ => return None,
                }
            }
            "RUN" => {
                let names = [
                    "ANIMATE", "STEP", "TRACE", "GO", "TO", "CURSOR", "NEXT", "SPEED",
                ];
                let what = by_prefix(&names, &param)?;
                if what == "SPEED" {
                    self.d.set.speed = param_rest.parse::<u32>().ok()?.min(600);
                } else if self.active {
                    self.act(match what {
                        "ANIMATE" => Action::Animate,
                        "STEP" => Action::Step,
                        "TRACE" => Action::Trace,
                        "GO" => Action::Go,
                        "NEXT" => Action::NextRoutine,
                        _ => Action::ToCursor,
                    });
                }
            }
            _ => return None,
        }
        Some(())
    }

    /// `BP line [file]` or `BP function`.
    fn breakpoint(&mut self, text: &str) -> Option<()> {
        let (first, file) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
        let point = match first.parse::<u32>() {
            Ok(line) => {
                let file = match file.trim() {
                    "" => self.shown_file(),
                    name => self.find_file(name),
                };
                match file {
                    Some(file) => Breakpoint::Line(file, line),
                    None => {
                        self.error("This file does not belong to the program");
                        return Some(());
                    }
                }
            }
            Err(_) if file.is_empty() => {
                Breakpoint::Function(first.trim_end_matches("()").to_uppercase())
            }
            Err(_) => return None,
        };
        self.toggle_breakpoint(point);
        Some(())
    }

    fn monitor(&mut self, what: &str) -> Option<()> {
        let names = ["LOCAL", "PRIVATE", "PUBLIC", "SORT", "STATIC", "ALL"];
        self.act(match by_prefix(&names, what)? {
            "LOCAL" => Action::MonitorLocal,
            "PRIVATE" => Action::MonitorPrivate,
            "PUBLIC" => Action::MonitorPublic,
            "SORT" => Action::MonitorSort,
            "STATIC" => Action::MonitorStatic,
            _ => Action::MonitorAll,
        });
        Some(())
    }

    fn options(&mut self, what: &str, rest: &str) -> Option<()> {
        let names = ["COLORS", "NORUNATSTARTUP", "PATH", "TAB", "MONO", "CODEBLOCK"];
        match by_prefix(&names, what)? {
            // `Options Colors {"W+/BG","N/BG",...}`
            "COLORS" if rest.is_empty() && self.active => self.act(Action::Colors),
            "COLORS" => {
                let colors = rest.split('"').skip(1).step_by(2);
                for (at, text) in colors.take(color::COUNT).enumerate() {
                    self.d.set.colors[at] = text.trim().to_string();
                }
            }
            "NORUNATSTARTUP" => self.d.set.run_at_startup = false,
            "PATH" => self.set_path(rest),
            "TAB" => self.d.set.tab = rest.parse::<usize>().ok()?.clamp(1, 32),
            "CODEBLOCK" => self.act(Action::BlockTrace),
            _ => self.d.set.mono = !rest.eq_ignore_ascii_case("off"),
        }
        Some(())
    }

    fn view(&mut self, what: &str, rest: &str) -> Option<()> {
        let names = ["CALLSTACK", "SETS", "WORKAREAS", "APP"];
        match by_prefix(&names, what) {
            Some("CALLSTACK") => self.act(Action::CallStack),
            _ if !self.active => {}
            Some("SETS") => self.act(Action::Sets),
            Some("WORKAREAS") => self.act(Action::WorkAreas),
            Some(_) => self.act(Action::AppScreen),
            None if rest.is_empty() => return None,
            // `VIEW file.prg` of CLD.
            None => self.open(rest),
        }
        Some(())
    }

    fn window(&mut self, what: &str, rest: &str) -> Option<()> {
        match by_prefix(&["MOVE", "NEXT", "SIZE", "PREV", "ZOOM", "TILE"], what)? {
            "MOVE" if rest.is_empty() && self.active => self.act(Action::MoveWindow),
            "SIZE" if rest.is_empty() && self.active => self.act(Action::SizeWindow),
            "MOVE" => {
                let (row, col) = two_numbers(rest)?;
                self.set_window(false, row, col);
            }
            "SIZE" => {
                let (rows, cols) = two_numbers(rest)?;
                self.set_window(true, rows, cols);
            }
            "NEXT" => self.act(Action::NextWindow),
            "PREV" => self.act(Action::PreviousWindow),
            "ZOOM" => self.act(Action::Zoom),
            _ => self.act(Action::Tile),
        }
        Some(())
    }

    /// `DELETE ALL [BP|WP|TP]`, `DELETE BP|WP|TP number`.
    fn delete(&mut self, what: &str, rest: &str) -> Option<()> {
        let rest = rest.to_uppercase();
        let (all, kind) = match what {
            "ALL" => (true, rest.as_str()),
            kind => (rest == "ALL", kind),
        };
        if !matches!(kind, "BP" | "WP" | "TP") && !(all && kind.is_empty()) {
            return None;
        }
        if all {
            if matches!(kind, "BP" | "") {
                self.d.breakpoints.clear();
            }
            let keep = |trace: bool| match kind {
                "WP" => trace,
                "TP" => !trace,
                "BP" => true,
                _ => false,
            };
            self.d.watches.retain(|watch| keep(watch.trace));
            return Some(());
        }
        let number: usize = rest.parse().ok()?;
        if kind == "BP" {
            if number < self.d.breakpoints.len() {
                self.d.breakpoints.remove(number);
            }
        } else if number < self.d.watches.len() {
            self.d.watches.remove(number);
        }
        Some(())
    }

    fn list(&mut self, what: &str) -> Option<()> {
        if what == "BP" {
            self.act(Action::ListBreakpoints);
            return Some(());
        }
        let trace = match what {
            "WP" => false,
            "TP" => true,
            _ => return None,
        };
        let watches = self.d.watches.iter().enumerate();
        let lines: Vec<String> = watches
            .filter(|(_, watch)| watch.trace == trace)
            .map(|(i, watch)| format!("{i}) {}", watch.text))
            .collect();
        for line in lines {
            self.log(line);
        }
        Some(())
    }

    // ----- settings ------------------------------------------------------

    /// Runs the commands of a file. In the text of `init.cld` a line that
    /// starts with `*` or `//` is a remark.
    pub fn script(&mut self, name: &str) {
        let Ok(bytes) = std::fs::read(name) else {
            self.error(&format!("File '{name}' not found!"));
            return;
        };
        // A script may name itself.
        self.nested += 1;
        if self.nested <= 8 {
            for line in String::from_utf8_lossy(&bytes).lines() {
                let line = line.trim();
                if !line.is_empty() && !line.starts_with('*') && !line.starts_with("//") {
                    self.execute(line);
                }
            }
        }
        self.nested -= 1;
    }

    pub fn restore_settings(&mut self) {
        let name = self.d.settings_file.clone();
        if !PathBuf::from(&name).is_file() {
            self.error(&format!("File '{name}' not found!"));
            return;
        }
        self.d.set = Settings::default();
        self.d.breakpoints.clear();
        self.d.watches.clear();
        self.script(&name);
    }

    pub fn save_settings(&mut self) {
        let set = &self.d.set;
        let mut lines = Vec::new();
        if !set.path.is_empty() {
            lines.push(format!("Options Path {}", set.path));
        }
        let colors: Vec<String> = set.colors.iter().map(|c| format!("\"{c}\"")).collect();
        lines.push(format!("Options Colors {{{}}}", colors.join(",")));
        let Monitor {
            public,
            private,
            statics,
            local,
            sort,
        } = set.monitor;
        for (on, line) in [
            (set.mono, "Options mono"),
            (!set.run_at_startup, "Options NoRunAtStartup"),
            (!set.block_trace, "Options CodeBlock"),
            (statics, "Monitor Static"),
            (public, "Monitor Public"),
            (local, "Monitor Local"),
            (private, "Monitor Private"),
            (sort, "Monitor Sort"),
            (set.call_stack, "View CallStack"),
            (!set.line_numbers, "Num Off"),
        ] {
            if on {
                lines.push(line.to_string());
            }
        }
        if set.speed != 0 {
            lines.push(format!("Run Speed {}", set.speed));
        }
        if set.tab != 4 {
            lines.push(format!("Options Tab {}", set.tab));
        }
        for point in &self.d.breakpoints {
            lines.push(format!("BP {}", self.describe_breakpoint(point)));
        }
        for watch in &self.d.watches {
            let command = if watch.trace { "TP" } else { "WP" };
            lines.push(format!("{command} {}", watch.text));
        }
        // The windows in turn; at the end the same one is in use.
        if !set.rects.is_empty() {
            let windows = self.windows();
            let focus = windows.iter().position(|(win, _)| *win == self.d.focus).unwrap_or(0);
            // The script starts in the Code window, the first one.
            lines.extend(std::iter::repeat("Window Next".to_string()).take(focus));
            for i in 0..windows.len() {
                let (win, _) = windows[(focus + i) % windows.len()];
                if let Some(rect) = set.rects.get(&win) {
                    lines.push(format!("Window Move {} {}", rect.top, rect.left));
                    let (rows, cols) = (rect.bottom - rect.top + 1, rect.right - rect.left + 1);
                    lines.push(format!("Window Size {rows} {cols}"));
                }
                lines.push("Window Next".to_string());
            }
        }
        let end = if cfg!(windows) { "\r\n" } else { "\n" };
        let text: String = lines.iter().flat_map(|line| [line.as_str(), end]).collect();
        let name = self.d.settings_file.clone();
        if let Err(error) = std::fs::write(&name, text) {
            self.error(&format!("File '{name}' cannot be written: {error}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shorter_words_stand_for_commands() {
        let command = |word| by_prefix(COMMANDS, word);
        assert_eq!(command("G"), Some("GO"));
        assert_eq!(command("GOT"), Some("GOTO"));
        assert_eq!(command("S"), Some("SPEED"));
        assert_eq!(command("ST"), Some("STEP"));
        assert_eq!(command("D"), Some("DOS"));
        assert_eq!(command("GONE"), None);
        assert_eq!(command(""), None);
        assert_eq!(split("  wp  a + b "), ("WP".to_string(), "a + b"));
        assert_eq!(two_numbers("3 10"), Some((3, 10)));
        assert_eq!(two_numbers("3"), None);
    }
}
