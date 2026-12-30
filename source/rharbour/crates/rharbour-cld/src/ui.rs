//! One stop of the program: the windows and what the keys do.

use crate::edit::Line;
use crate::screen::{attribute, choose_page, move_in_list, scroll_to, Rect, Screen, BLOCK_CURSOR};
use crate::source::{self, Source};
use crate::{color, menu, Breakpoint, Cld, Watch, Why};
use rharbour_runtime::gt::{key, mouse, SC_NONE};
use rharbour_vm::debug::{Container, FrameInfo, Step, Variable};
use rharbour_vm::Vm;
use std::io::Write;

/// Rows of variables the Monitor window shows at most, and the Watch
/// window.
const MONITOR_ROWS: usize = 7;
const WATCH_ROWS: usize = 4;

/// Width of the Calls window.
const CALLS_WIDTH: i32 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Win {
    Code,
    Monitor,
    Watch,
    Calls,
    Command,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Open,
    Resume,
    Shell,
    Quit,
    Find,
    FindNext,
    FindPrevious,
    GotoLine,
    MatchCase,
    Sets,
    WorkAreas,
    AppScreen,
    CallStack,
    Animate,
    Step,
    Trace,
    Go,
    ToCursor,
    NextRoutine,
    Speed,
    AddWatch,
    AddTrace,
    Breakpoint,
    ListBreakpoints,
    DeleteWatch,
    MonitorPublic,
    MonitorPrivate,
    MonitorStatic,
    MonitorLocal,
    MonitorAll,
    MonitorSort,
    Ppo,
    LineNumbers,
    BlockTrace,
    Mono,
    Colors,
    TabWidth,
    Path,
    RunAtStartup,
    SaveSettings,
    RestoreSettings,
    NextWindow,
    PreviousWindow,
    MoveWindow,
    SizeWindow,
    Zoom,
    Tile,
    Help(usize),
    NotSupported,
}

/// A variable in the Monitor window.
pub(crate) struct Shown {
    class: &'static str,
    /// Where it can be changed.
    pub owner: Container,
    pub variable: Variable,
}

/// The selected and the first shown item of a window with a list.
#[derive(Clone, Copy, Default)]
struct Place {
    current: usize,
    first: usize,
}

pub(crate) struct Ui<'a> {
    pub d: &'a mut Cld,
    pub vm: &'a mut Vm,
    pub out: &'a mut dyn Write,
    pub scr: Screen,
    /// The debugger has the screen; commands of `init.cld` run without.
    pub active: bool,
    /// How the program goes on; `Some(None)` ends it.
    done: Option<Option<Step>>,
    mark: usize,
    frames: Vec<FrameInfo>,
    /// The call whose source and variables are shown.
    selected: usize,
    monitor: Vec<Shown>,
    /// Text and type of the watched expressions.
    watched: Vec<(String, String)>,
    source: Option<Source>,
    /// Index of the source among the files of the program.
    file: Option<usize>,
    code: Place,
    /// First shown column of the source.
    left: usize,
    monitor_at: Place,
    watch_at: Place,
    calls_at: Place,
    line: Line,
    /// Place in the history of commands.
    recall: usize,
    /// Scripts under way.
    pub nested: usize,
}

impl<'a> Ui<'a> {
    pub fn new(d: &'a mut Cld, vm: &'a mut Vm, out: &'a mut dyn Write) -> Self {
        let scr = Screen::new(vm.gt.sibling());
        let recall = d.history.len();
        Self {
            mark: vm.debug_mark(),
            frames: vm.debug_frames(),
            d,
            vm,
            out,
            scr,
            active: false,
            done: None,
            selected: 0,
            monitor: Vec::new(),
            watched: Vec::new(),
            source: None,
            file: None,
            code: Place::default(),
            left: 0,
            monitor_at: Place::default(),
            watch_at: Place::default(),
            calls_at: Place::default(),
            line: Line::default(),
            recall,
            nested: 0,
        }
    }

    // ----- the stop ------------------------------------------------------

    /// Holds the program until the user lets it go on; `None` ends it.
    pub fn stop(&mut self, why: Why) -> Option<Step> {
        let page = match self.d.screen_page {
            Some(page) => page,
            None => self.choose_page(),
        };
        self.d.screen_page = Some(page);
        self.scr.gt.page = page;
        // The program stands in the function of the innermost call with a
        // source; a wait for a key may be deep in the PRG library.
        self.selected = self.frames.iter().position(|f| f.path.is_some()).unwrap_or(0);
        self.calls_at.current = self.selected;
        self.scr.gt.take_device(self.out, &mut self.vm.gt);
        self.active = true;
        self.show_frame();
        let mut animate = self.d.animate && why == Why::Step;
        self.d.animate = animate;
        match why {
            Why::Error(text) => {
                self.gather();
                self.draw();
                self.alert(text);
            }
            Why::Traced(text) => self.log(format!("Tracepoint: {text}")),
            Why::Step | Why::Asked => {}
        }
        let answer = loop {
            self.gather();
            self.draw();
            if std::mem::take(&mut animate) {
                let seconds = f64::from(self.d.set.speed) / 10.0;
                if self.scr.key(self.out, Some(seconds)) == 0 {
                    break Some(Step::In);
                }
                // Any key ends it.
                self.d.animate = false;
                continue;
            }
            let key = self.key();
            self.press(key);
            if let Some(done) = self.done.take() {
                break done;
            }
        };
        self.active = false;
        self.vm.gt.take_device(self.out, &mut self.scr.gt);
        answer
    }

    fn choose_page(&self) -> &'static rharbour_runtime::codepage::Codepage {
        let paths = self.vm.debug_files().to_vec();
        let texts: Vec<String> = paths
            .iter()
            .filter_map(|path| source::locate(path, &self.d.set.path))
            .filter_map(|path| Source::read(&path, self.source_page()).ok())
            .map(|source| source.lines.join("\n"))
            .collect();
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        let program = self.vm.gt.page;
        choose_page(&[program, self.source_page()], &texts)
    }

    fn source_page(&self) -> &'static rharbour_runtime::codepage::Codepage {
        self.d.source_page.unwrap_or(self.vm.gt.page)
    }

    /// Lets the program have its screen while `run` uses the VM.
    pub fn program<R>(&mut self, run: impl FnOnce(&mut Cld, &mut Vm, &mut dyn Write) -> R) -> R {
        if !self.active {
            return run(self.d, self.vm, self.out);
        }
        self.vm.gt.take_device(self.out, &mut self.scr.gt);
        let result = run(self.d, self.vm, self.out);
        self.scr.gt.take_device(self.out, &mut self.vm.gt);
        result
    }

    /// Evaluates an expression in the shown call.
    pub fn evaluate(&mut self, text: &str, full: bool) -> Result<Variable, String> {
        let frame = self.frame();
        self.program(|_, vm, out| vm.debug_evaluate(frame, text, false, full, out))
    }

    /// Number of the shown call for the VM.
    pub fn frame(&self) -> Option<usize> {
        self.frames.get(self.selected).map(|frame| frame.index)
    }

    pub fn inside(&mut self, container: &Container, start: usize, count: Option<usize>) -> Vec<Variable> {
        self.vm.debug_inside(container, start, count, self.out)
    }

    /// Reads the values the windows show.
    fn gather(&mut self) {
        self.vm.debug_release(self.mark);
        self.monitor.clear();
        let monitor = self.d.set.monitor;
        if let Some(frame) = self.frame() {
            for (on, class, owner) in [
                (monitor.public, "Public", Container::Publics),
                (monitor.private, "Private", Container::Privates),
                (monitor.statics, "Static", Container::Statics(frame)),
                (monitor.local, "Local", Container::Locals(frame)),
            ] {
                if on {
                    let shown = self.inside(&owner, 0, None).into_iter().map(|variable| Shown {
                        class,
                        owner: owner.clone(),
                        variable,
                    });
                    self.monitor.extend(shown);
                }
            }
        }
        if monitor.sort {
            self.monitor.sort_by(|a, b| a.variable.name.cmp(&b.variable.name));
        }
        let frame = self.frame();
        self.watched = self.program(|d, vm, out| {
            let values = d.watches.iter().map(|watch| {
                match vm.debug_evaluate(frame, &watch.text, false, false, out) {
                    Ok(value) => (short_value(&value), type_letter(&value).to_string()),
                    Err(error) => (format!("<{error}>"), "U".to_string()),
                }
            });
            values.collect()
        });
    }

    // ----- source --------------------------------------------------------

    /// Shows the source of the selected call.
    fn show_frame(&mut self) {
        let Some(frame) = self.frames.get(self.selected).cloned() else {
            return;
        };
        self.left = 0;
        let Some(path) = &frame.path else {
            (self.source, self.file) = (None, None);
            return;
        };
        let file = self.vm.debug_files().iter().position(|p| p == path);
        if self.file != file || self.source.is_none() || self.d.set.ppo {
            self.source = source::locate(path, &self.d.set.path).and_then(|path| {
                let ppo = path.with_extension("ppo");
                let path = if self.d.set.ppo && ppo.is_file() { ppo } else { path };
                Source::read(&path, self.source_page()).ok()
            });
            self.file = file;
            self.code = Place::default();
        }
        self.code.current = (frame.line as usize).saturating_sub(1);
    }

    /// Opens another file in the Code window.
    pub fn open(&mut self, name: &str) {
        let known = self.find_file(name);
        let wanted = match known {
            Some(file) => self.vm.debug_files()[file].clone(),
            None => name.to_string(),
        };
        let source = source::locate(&wanted, &self.d.set.path)
            .and_then(|path| Source::read(&path, self.source_page()).ok());
        match source {
            Some(source) => {
                self.source = Some(source);
                self.file = known;
                self.code = Place::default();
                self.left = 0;
            }
            None => self.error(&format!("File '{name}' not found!")),
        }
    }

    /// The file of the program with a path or a name.
    pub fn find_file(&self, name: &str) -> Option<usize> {
        let files = self.vm.debug_files();
        let same = |path: &&String| source::file_name(path).eq_ignore_ascii_case(source::file_name(name));
        files
            .iter()
            .position(|path| path == name)
            .or_else(|| files.iter().position(|path| same(&path)))
    }

    /// The file in the Code window; before the program starts its first one.
    pub fn shown_file(&self) -> Option<usize> {
        if self.active {
            self.file
        } else {
            (!self.vm.debug_files().is_empty()).then_some(0)
        }
    }

    /// The line where the shown call stands, when its file is shown.
    fn stands_at(&self) -> Option<usize> {
        let frame = self.frames.get(self.selected)?;
        let path = frame.path.as_ref()?;
        let file = &self.vm.debug_files()[self.file?];
        (file == path).then_some((frame.line as usize).checked_sub(1)?)
    }

    pub fn goto_line(&mut self, line: usize) {
        let count = self.source.as_ref().map_or(0, |s| s.lines.len());
        if line == 0 || line > count {
            self.error("There is no such line");
        } else {
            self.code.current = line - 1;
            self.d.focus = Win::Code;
        }
    }

    pub fn find(&mut self, text: Option<&str>, back: bool) {
        if let Some(text) = text {
            self.d.search = text.to_string();
        }
        let current = self.code.current;
        let from = match (text, back) {
            // A new text is searched from the first line.
            (Some(_), _) => 0,
            (None, false) => current + 1,
            (None, true) if current == 0 => return,
            (None, true) => current - 1,
        };
        let source = self.source.as_ref().filter(|_| !self.d.search.is_empty());
        match source.and_then(|s| s.find(&self.d.search, from, back, self.d.set.match_case)) {
            Some(line) => self.code.current = line,
            None => self.error(&format!("'{}' not found", self.d.search)),
        }
    }

    // ----- breakpoints and watches ---------------------------------------

    pub fn toggle_breakpoint(&mut self, breakpoint: Breakpoint) {
        if let Breakpoint::Line(file, line) = breakpoint {
            let stops = self.d.lines.get(file).is_some_and(|lines| lines.contains(&line));
            if !stops {
                self.error("There is no statement on this line");
                return;
            }
        }
        let points = &mut self.d.breakpoints;
        match points.iter().position(|b| *b == breakpoint) {
            Some(at) => {
                points.remove(at);
            }
            None => points.push(breakpoint),
        }
    }

    /// The line under the cursor of the Code window.
    fn cursor_line(&self) -> Option<Breakpoint> {
        self.source.as_ref()?;
        Some(Breakpoint::Line(self.file?, self.code.current as u32 + 1))
    }

    pub fn add_watch(&mut self, text: &str, trace: bool) {
        let text = text.trim().to_string();
        if text.is_empty() {
            return;
        }
        let last = match trace && self.active {
            true => self.evaluate(&text, true).ok().map(|value| value.text),
            false => None,
        };
        self.d.watches.push(Watch { text, trace, last });
    }

    pub fn describe_breakpoint(&self, breakpoint: &Breakpoint) -> String {
        match breakpoint {
            Breakpoint::Line(file, line) => {
                let path = self.vm.debug_files().get(*file).map_or("", |path| path);
                format!("{line} {}", source::file_name(path))
            }
            Breakpoint::Function(name) => name.clone(),
        }
    }

    // ----- the windows ---------------------------------------------------

    pub fn color(&self, index: usize) -> u8 {
        match self.d.set.mono {
            true => attribute(color::MONO[index]),
            false => attribute(&self.d.set.colors[index]),
        }
    }

    /// The open windows in the order of Tab with their places.
    pub fn windows(&self) -> Vec<(Win, Rect)> {
        let (bottom, right) = (self.scr.max_row(), self.scr.max_col());
        let log = self.d.set.log_rows.clamp(0, (bottom - 10).max(0));
        let command = Rect::new(bottom - 3 - log, 0, bottom - 1, right);
        let mut code = Rect::new(1, 0, command.top - 1, right);
        let mut windows = Vec::new();
        if self.d.set.call_stack {
            let calls = Rect::new(1, right - CALLS_WIDTH + 1, code.bottom, right);
            code.right = calls.left - 1;
            windows.push((Win::Calls, calls));
        }
        let lists = [
            (self.d.set.monitor.any(), Win::Monitor, self.monitor.len(), MONITOR_ROWS),
            (!self.d.watches.is_empty(), Win::Watch, self.d.watches.len(), WATCH_ROWS),
        ];
        for (_, win, len, most) in lists.into_iter().filter(|(open, ..)| *open).rev() {
            // At least two lines of the source stay.
            let room = (code.bottom - code.top - 5).max(1) as usize;
            let rows = len.clamp(1, most).min(room) as i32;
            windows.push((win, Rect::new(code.top, 0, code.top + rows + 1, code.right)));
            code.top += rows + 2;
        }
        windows.push((Win::Code, code));
        windows.push((Win::Command, command));
        windows.sort_by_key(|(win, _)| match win {
            Win::Code => 0,
            Win::Monitor => 1,
            Win::Watch => 2,
            Win::Calls => 3,
            Win::Command => 4,
        });
        for (win, rect) in &mut windows {
            if let Some(own) = self.d.set.rects.get(win) {
                if own.bottom < bottom && own.right <= right {
                    *rect = *own;
                }
            }
            if self.d.zoom && *win == self.d.focus {
                *rect = Rect::new(1, 0, bottom - 1, right);
            }
        }
        windows
    }

    pub fn rect(&self, win: Win) -> Rect {
        let windows = self.windows();
        let found = windows.iter().find(|(w, _)| *w == win);
        found.map_or(Rect::new(1, 0, 3, 10), |(_, rect)| *rect)
    }

    /// Draws everything from the state.
    pub fn draw(&mut self) {
        if !self.windows().iter().any(|(win, _)| *win == self.d.focus) {
            self.d.focus = Win::Code;
            self.d.zoom = false;
        }
        let (bottom, right) = (self.scr.max_row(), self.scr.max_col());
        let text = self.color(color::TEXT);
        self.scr.fill(Rect::new(1, 0, bottom - 1, right), text);
        menu::draw_bar(self, None);
        self.draw_keys(bottom, right);
        // The window in use is on top of the others.
        let mut windows = self.windows();
        windows.sort_by_key(|(win, _)| *win == self.d.focus);
        self.scr.cursor(0, 0, SC_NONE);
        for (win, rect) in windows {
            if self.d.zoom && win != self.d.focus {
                continue;
            }
            match win {
                Win::Code => self.draw_code(rect),
                Win::Monitor => self.draw_monitor(rect),
                Win::Watch => self.draw_watch(rect),
                Win::Calls => self.draw_calls(rect),
                Win::Command => self.draw_command(rect),
            }
        }
        // Typed characters go to the command line from every window.
        if !self.line.is_empty() || self.d.focus == Win::Command {
            let rect = self.rect(Win::Command);
            if !self.d.zoom || self.d.focus == Win::Command {
                self.draw_prompt(rect);
            }
        }
    }

    fn draw_keys(&mut self, row: i32, right: i32) {
        let (normal, high) = (self.color(color::MENU), self.color(color::MENU_HIGH));
        self.scr.fill(Rect::new(row, 0, row, right), normal);
        for (i, (name, _)) in KEYS.iter().enumerate() {
            let (key, what) = name.split_once('-').unwrap_or((name, ""));
            let col = keys_column(i);
            self.scr.text(row, col, key, high);
            self.scr.text(row, col + key.len() as i32, &format!("-{what}"), normal);
        }
    }

    fn frame_window(&mut self, win: Win, rect: Rect, title: &str) {
        let border = self.color(color::BORDER);
        self.scr.window(rect, title, self.d.focus == win, border);
        let inner = Rect::new(rect.top + 1, rect.left + 1, rect.bottom - 1, rect.right - 1);
        let text = self.color(color::TEXT);
        self.scr.fill(inner, text);
    }

    fn draw_code(&mut self, rect: Rect) {
        let title = match (&self.source, self.frames.get(self.selected)) {
            (Some(source), _) => source::file_name(&source.path.to_string_lossy()).to_string(),
            (None, Some(frame)) => {
                let path = frame.path.as_deref().unwrap_or(&frame.module);
                source::file_name(path).to_string()
            }
            (None, None) => String::new(),
        };
        self.frame_window(Win::Code, rect, &title);
        let Some(source) = &self.source else {
            let text = self.color(color::TEXT);
            let line = self.frames.get(self.selected).map_or(0, |frame| frame.line);
            let message = format!("The source is not available, line {line}");
            self.scr.field(rect.top + 1, rect.left + 1, &message, rect.cols(), text);
            return;
        };
        let count = source.lines.len();
        self.code.current = self.code.current.min(count.saturating_sub(1));
        scroll_to(&mut self.code.first, self.code.current, count, rect.rows());
        let is_ppo = source.path.extension().is_some_and(|e| e.eq_ignore_ascii_case("ppo"));
        let stands = self.stands_at();
        let numbers = self.d.set.line_numbers;
        let rows: Vec<(usize, String)> = source
            .lines
            .iter()
            .enumerate()
            .skip(self.code.first)
            .take(rect.rows())
            .map(|(i, line)| {
                let line = source::expand_tabs(line, self.d.set.tab);
                let line: String = line.chars().skip(self.left).collect();
                (i, if numbers { format!("{}: {line}", i + 1) } else { line })
            })
            .collect();
        for (row, (i, line)) in (rect.top + 1..).zip(rows) {
            let is_break = self.file.is_some_and(|file| {
                self.d.breakpoints.contains(&Breakpoint::Line(file, i as u32 + 1))
            });
            let color = match (stands == Some(i), is_break) {
                (true, true) => color::SELECTED_HIGH,
                (true, false) if is_ppo => color::PPO_SELECTED,
                (true, false) => color::SELECTED,
                (false, true) => color::TEXT_HIGH,
                (false, false) if is_ppo => color::PPO,
                (false, false) => color::TEXT,
            };
            let color = self.color(color);
            self.scr.field(row, rect.left + 1, &line, rect.cols(), color);
        }
        if self.d.focus == Win::Code {
            let row = rect.top + 1 + (self.code.current - self.code.first) as i32;
            self.scr.cursor(row, rect.left + 1, BLOCK_CURSOR);
        }
    }

    /// Draws a window with a list; gives the place back.
    fn draw_list(&mut self, win: Win, rect: Rect, title: &str, items: &[String], mut place: Place) -> Place {
        self.frame_window(win, rect, title);
        place.current = place.current.min(items.len().saturating_sub(1));
        scroll_to(&mut place.first, place.current, items.len(), rect.rows());
        let shown = items.iter().enumerate().skip(place.first).take(rect.rows());
        for (row, (i, item)) in (rect.top + 1..).zip(shown) {
            let color = match i == place.current {
                true => self.color(color::SELECTED),
                false => self.color(color::TEXT),
            };
            self.scr.field(row, rect.left + 1, item, rect.cols(), color);
        }
        place
    }

    fn draw_monitor(&mut self, rect: Rect) {
        let monitor = self.d.set.monitor;
        let mut title = "Monitor:".to_string();
        for (on, name) in [
            (monitor.local, " Local"),
            (monitor.statics, " Static"),
            (monitor.private, " Private"),
            (monitor.public, " Public"),
        ] {
            title.push_str(if on { name } else { "" });
        }
        let items: Vec<String> = self
            .monitor
            .iter()
            .enumerate()
            .map(|(i, shown)| {
                let variable = &shown.variable;
                let (letter, value) = (type_letter(variable), short_value(variable));
                format!("{i}) {} <{}, {letter}>: {value}", variable.name, shown.class)
            })
            .collect();
        self.monitor_at = self.draw_list(Win::Monitor, rect, &title, &items, self.monitor_at);
    }

    fn draw_watch(&mut self, rect: Rect) {
        let values = self.d.watches.iter().zip(&self.watched).enumerate();
        let items: Vec<String> = values
            .map(|(i, (watch, (value, letter)))| {
                let kind = if watch.trace { "tp" } else { "wp" };
                format!("{i}) {} <{kind}, {letter}>: {value}", watch.text)
            })
            .collect();
        self.watch_at = self.draw_list(Win::Watch, rect, "Watch", &items, self.watch_at);
    }

    fn draw_calls(&mut self, rect: Rect) {
        let items: Vec<String> = self.frames.iter().map(|frame| frame.name.clone()).collect();
        let title = match self.vm.debug_thread() {
            1 => "Calls".to_string(),
            thread => format!("Calls {thread}"),
        };
        self.calls_at = self.draw_list(Win::Calls, rect, &title, &items, self.calls_at);
    }

    fn draw_command(&mut self, rect: Rect) {
        self.frame_window(Win::Command, rect, "Command");
        let rows = rect.rows().saturating_sub(1);
        let text = self.color(color::TEXT);
        let first = self.d.log.len().saturating_sub(rows);
        let shown = self.d.log.len() - first;
        let top = rect.bottom - 1 - shown as i32;
        for (row, line) in (top..).zip(&self.d.log[first..]) {
            self.scr.field(row, rect.left + 1, line, rect.cols(), text);
        }
        let border = self.color(color::BORDER);
        self.scr.text(rect.bottom - 1, rect.left + 1, ">", border);
    }

    fn draw_prompt(&mut self, rect: Rect) {
        let (row, width) = (rect.bottom - 1, rect.cols().saturating_sub(2));
        let text = self.color(color::TEXT);
        let (col, style) = self.line.draw(&mut self.scr, row, rect.left + 3, width, text);
        self.scr.cursor(row, col, style);
    }

    /// A line of the Command window.
    pub fn log(&mut self, text: String) {
        self.d.log.push(text);
        let extra = self.d.log.len().saturating_sub(500);
        self.d.log.drain(..extra);
    }

    /// Something could not be done; `init.cld` goes on without a word.
    pub fn error(&mut self, text: &str) {
        if self.active {
            self.alert(text);
        }
    }

    // ----- keys ----------------------------------------------------------

    pub fn key(&mut self) -> i32 {
        self.scr.key(self.out, None)
    }

    /// Ends the stop.
    fn go_on(&mut self, step: Step) {
        self.done = Some(Some(step));
    }

    fn press(&mut self, key: i32) {
        if let Some(menu) = menu::by_key(key) {
            if let Some(action) = menu::choose(self, menu) {
                self.act(action);
            }
            return;
        }
        if let Some(at) = key::F.iter().position(|f| *f == key) {
            if let Some((_, action)) = KEYS.get(at) {
                self.press_function(at, *action);
            }
            return;
        }
        const CTRL_F5: i32 = key::CTRL_F[4];
        const ALT_X: i32 = key::ALT_LETTERS[23];
        const ALT_U: i32 = key::ALT_LETTERS[20];
        match key {
            CTRL_F5 => self.act(Action::NextRoutine),
            ALT_X => self.act(Action::Quit),
            key::TAB => self.act(Action::NextWindow),
            key::SH_TAB => self.act(Action::PreviousWindow),
            // The border of the Command window up and down.
            ALT_U => self.d.set.log_rows = (self.d.set.log_rows + 1).min(self.scr.max_row() - 10),
            key::ALT_D => self.d.set.log_rows = (self.d.set.log_rows - 1).max(0),
            key::ENTER if !self.line.is_empty() => {
                let command = self.line.text();
                self.line.set("");
                self.command(&command);
            }
            key::ESC => {
                self.line.set("");
                self.recall = self.d.history.len();
            }
            mouse::K_LBUTTONDOWN | mouse::K_LDBLCLK => self.click(key == mouse::K_LDBLCLK),
            _ if self.scr.char_of(key).is_some() || (key == key::BS && !self.line.is_empty()) => {
                self.line.key(key, &self.scr);
            }
            _ => match self.d.focus {
                Win::Code => self.code_key(key),
                Win::Monitor => self.monitor_key(key),
                Win::Watch => self.watch_key(key),
                Win::Calls => self.calls_key(key),
                Win::Command => self.command_key(key),
            },
        }
    }

    fn press_function(&mut self, at: usize, action: Action) {
        if at == 2 {
            // F3 runs the last command again.
            if let Some(command) = self.d.history.last().cloned() {
                self.line.set("");
                self.command(&command);
            }
        } else {
            self.act(action);
        }
    }

    fn command_key(&mut self, key: i32) {
        match key {
            key::UP | key::DOWN => {
                let last = self.d.history.len();
                self.recall = match key {
                    key::UP => self.recall.saturating_sub(1),
                    _ => (self.recall + 1).min(last),
                };
                let text = self.d.history.get(self.recall).cloned().unwrap_or_default();
                self.line.set(&text);
            }
            _ => {
                self.line.key(key, &self.scr);
            }
        }
    }

    /// Starts a command with an empty line of history behind it.
    pub fn remember(&mut self, command: &str) {
        if self.d.history.last().map(String::as_str) != Some(command) {
            self.d.history.push(command.to_string());
        }
        self.recall = self.d.history.len();
    }

    fn code_key(&mut self, key: i32) {
        let rect = self.rect(Win::Code);
        let Some(source) = &self.source else { return };
        let count = source.lines.len();
        match key {
            key::LEFT => self.left = self.left.saturating_sub(1),
            key::RIGHT => self.left += 1,
            key::HOME => self.left = 0,
            key::END => {
                let line = source.lines.get(self.code.current).map_or("", String::as_str);
                let length = source::expand_tabs(line, self.d.set.tab).chars().count();
                let number = match self.d.set.line_numbers {
                    true => (self.code.current + 1).to_string().len() + 2,
                    false => 0,
                };
                self.left = (length + number).saturating_sub(rect.cols());
            }
            _ => {
                move_in_list(key, &mut self.code.current, count, rect.rows());
            }
        }
    }

    fn monitor_key(&mut self, key: i32) {
        if key == key::ENTER {
            if let Some(shown) = self.monitor.get(self.monitor_at.current) {
                let (owner, variable) = (shown.owner.clone(), shown.variable.clone());
                self.inspect_part(&owner, &variable);
            }
            return;
        }
        let rows = self.rect(Win::Monitor).rows();
        move_in_list(key, &mut self.monitor_at.current, self.monitor.len(), rows);
    }

    fn watch_key(&mut self, key: i32) {
        let current = self.watch_at.current;
        match key {
            key::ENTER => {
                let Some(old) = self.d.watches.get(current).cloned() else { return };
                let title = if old.trace { "Enter Tracepoint" } else { "Enter Watchpoint" };
                if let Some(text) = self.input(title, &old.text).filter(|t| !t.trim().is_empty()) {
                    self.add_watch(&text, old.trace);
                    if let Some(new) = self.d.watches.pop() {
                        self.d.watches[current] = new;
                    }
                }
            }
            key::CTRL_ENTER => {
                if let Some(watch) = self.d.watches.get(current) {
                    let text = watch.text.clone();
                    self.inspect_expression(&text);
                }
            }
            key::DEL if current < self.d.watches.len() => {
                self.d.watches.remove(current);
            }
            _ => {
                let rows = self.rect(Win::Watch).rows();
                move_in_list(key, &mut self.watch_at.current, self.d.watches.len(), rows);
            }
        }
    }

    fn calls_key(&mut self, key: i32) {
        let rows = self.rect(Win::Calls).rows();
        if move_in_list(key, &mut self.calls_at.current, self.frames.len(), rows) {
            self.selected = self.calls_at.current;
            self.show_frame();
        }
    }

    fn click(&mut self, double: bool) {
        let (row, col) = self.scr.mouse();
        if row == 0 {
            if let Some(menu) = menu::by_column(col) {
                if let Some(action) = menu::choose(self, menu) {
                    self.act(action);
                }
            }
            return;
        }
        if row == self.scr.max_row() {
            let at = (0..KEYS.len()).rev().find(|i| keys_column(*i) <= col);
            if let Some(at) = at {
                self.press_function(at, KEYS[at].1);
            }
            return;
        }
        let mut windows = self.windows();
        windows.sort_by_key(|(win, _)| *win != self.d.focus);
        let Some((win, rect)) = windows.into_iter().find(|(_, r)| r.contains(row, col)) else {
            return;
        };
        self.d.focus = win;
        if row == rect.top || row == rect.bottom {
            return;
        }
        let line = (row - rect.top - 1) as usize;
        match win {
            Win::Code => {
                let count = self.source.as_ref().map_or(0, |s| s.lines.len());
                if self.code.first + line < count {
                    self.code.current = self.code.first + line;
                    if double {
                        self.act(Action::Breakpoint);
                    }
                }
            }
            Win::Monitor if self.monitor_at.first + line < self.monitor.len() => {
                self.monitor_at.current = self.monitor_at.first + line;
                if double {
                    self.monitor_key(key::ENTER);
                }
            }
            Win::Watch if self.watch_at.first + line < self.d.watches.len() => {
                self.watch_at.current = self.watch_at.first + line;
                if double {
                    self.watch_key(key::ENTER);
                }
            }
            Win::Calls if self.calls_at.first + line < self.frames.len() => {
                self.calls_at.current = self.calls_at.first + line;
                self.selected = self.calls_at.current;
                self.show_frame();
            }
            _ => {}
        }
    }

    // ----- actions -------------------------------------------------------

    fn ask_number(&mut self, title: &str, value: usize) -> Option<usize> {
        let text = self.input(title, &value.to_string())?;
        let number = text.trim().parse().ok();
        if number.is_none() {
            self.error("A number is expected");
        }
        number
    }

    pub fn act(&mut self, action: Action) {
        // Stepping counts from the call where the program stands.
        let depth = self.frames.iter().find(|f| f.path.is_some()).map_or(1, |f| f.index + 1);
        match action {
            Action::Open => self.choose_file(),
            Action::Resume => {
                self.selected = self.frames.iter().position(|f| f.path.is_some()).unwrap_or(0);
                self.calls_at.current = self.selected;
                self.show_frame();
            }
            Action::Shell => self.shell(""),
            Action::Quit => self.done = Some(None),
            Action::Find => {
                let old = self.d.search.clone();
                if let Some(text) = self.input("Search string", &old).filter(|t| !t.is_empty()) {
                    self.find(Some(&text), false);
                }
            }
            Action::FindNext => self.find(None, false),
            Action::FindPrevious => self.find(None, true),
            Action::GotoLine => {
                if let Some(line) = self.ask_number("Line number", self.code.current + 1) {
                    self.goto_line(line);
                }
            }
            Action::MatchCase => self.d.set.match_case ^= true,
            Action::Sets => self.view_sets(),
            Action::WorkAreas => self.work_areas(),
            Action::AppScreen => self.app_screen(),
            Action::CallStack => self.d.set.call_stack ^= true,
            Action::Animate => {
                self.d.animate = true;
                self.go_on(Step::In);
            }
            Action::Step => self.go_on(Step::In),
            Action::Trace => self.go_on(Step::Over(depth)),
            Action::Go => self.go_on(Step::None),
            Action::NextRoutine => self.go_on(Step::Routine),
            Action::ToCursor => match self.cursor_line() {
                Some(Breakpoint::Line(file, line))
                    if self.d.lines.get(file).is_some_and(|lines| lines.contains(&line)) =>
                {
                    self.d.cursor = Some((file, line));
                    self.go_on(Step::None);
                }
                _ => self.error("There is no statement on this line"),
            },
            Action::Speed => {
                if let Some(speed) = self.ask_number("Step delay (in tenths of a second)", self.d.set.speed as usize) {
                    self.d.set.speed = speed.min(600) as u32;
                }
            }
            Action::AddWatch | Action::AddTrace => {
                let trace = action == Action::AddTrace;
                let title = if trace { "Enter Tracepoint" } else { "Enter Watchpoint" };
                if let Some(text) = self.input(title, "") {
                    self.add_watch(&text, trace);
                }
            }
            Action::Breakpoint => match self.cursor_line() {
                Some(breakpoint) => self.toggle_breakpoint(breakpoint),
                None => self.error("This file does not belong to the program"),
            },
            Action::ListBreakpoints => self.list_breakpoints(),
            Action::DeleteWatch => {
                if !self.d.watches.is_empty() {
                    let current = self.watch_at.current;
                    if let Some(at) = self.ask_number("Enter item number to delete", current) {
                        if at < self.d.watches.len() {
                            self.d.watches.remove(at);
                        }
                    }
                }
            }
            Action::MonitorPublic => self.d.set.monitor.public ^= true,
            Action::MonitorPrivate => self.d.set.monitor.private ^= true,
            Action::MonitorStatic => self.d.set.monitor.statics ^= true,
            Action::MonitorLocal => self.d.set.monitor.local ^= true,
            Action::MonitorAll => {
                let monitor = &mut self.d.set.monitor;
                let on = !monitor.all();
                (monitor.public, monitor.private) = (on, on);
                (monitor.statics, monitor.local) = (on, on);
            }
            Action::MonitorSort => self.d.set.monitor.sort ^= true,
            Action::Ppo => self.toggle_ppo(),
            Action::LineNumbers => self.d.set.line_numbers ^= true,
            Action::BlockTrace => self.d.set.block_trace ^= true,
            Action::Mono => self.d.set.mono ^= true,
            Action::Colors => self.view_colors(),
            Action::TabWidth => {
                if let Some(width) = self.ask_number("Tab width", self.d.set.tab) {
                    self.d.set.tab = width.clamp(1, 32);
                }
            }
            Action::Path => {
                let old = self.d.set.path.clone();
                if let Some(path) = self.input("Search path for source files:", &old) {
                    self.set_path(path.trim());
                }
            }
            Action::RunAtStartup => self.d.set.run_at_startup ^= true,
            Action::SaveSettings => {
                let old = self.d.settings_file.clone();
                if let Some(name) = self.input("File name", &old).filter(|n| !n.trim().is_empty()) {
                    self.d.settings_file = name.trim().to_string();
                    self.save_settings();
                }
            }
            Action::RestoreSettings => {
                let old = self.d.settings_file.clone();
                if let Some(name) = self.input("File name", &old).filter(|n| !n.trim().is_empty()) {
                    self.d.settings_file = name.trim().to_string();
                    self.restore_settings();
                }
            }
            Action::NextWindow | Action::PreviousWindow => {
                let windows = self.windows();
                let at = windows.iter().position(|(win, _)| *win == self.d.focus).unwrap_or(0);
                let step = if action == Action::NextWindow { 1 } else { windows.len() - 1 };
                self.d.focus = windows[(at + step) % windows.len()].0;
            }
            Action::MoveWindow => self.move_window(false),
            Action::SizeWindow => self.move_window(true),
            Action::Zoom => self.d.zoom ^= true,
            Action::Tile => {
                self.d.set.rects.clear();
                self.d.set.log_rows = 2;
                self.d.zoom = false;
            }
            Action::Help(topic) => self.help(topic),
            Action::NotSupported => self.error("Not implemented yet!"),
        }
    }

    /// Another search path; the source may be found now.
    pub fn set_path(&mut self, path: &str) {
        self.d.set.path = path.to_string();
        if self.active && self.source.is_none() {
            self.show_frame();
        }
    }

    fn toggle_ppo(&mut self) {
        let Some(source) = &self.source else { return };
        let extension = if self.d.set.ppo { "prg" } else { "ppo" };
        let path = source.path.with_extension(extension);
        match Source::read(&path, self.source_page()) {
            Ok(source) => {
                self.source = Some(source);
                self.d.set.ppo ^= true;
            }
            Err(_) => {
                let name = source::file_name(&path.to_string_lossy()).to_string();
                self.d.set.ppo = false;
                self.error(&format!("File '{name}' not found!"));
            }
        }
    }

    /// The screen of the program until a key is pressed.
    pub fn app_screen(&mut self) {
        let mut app = self.vm.gt.sibling();
        app.copy_screen(&self.vm.gt);
        app.take_device(self.out, &mut self.scr.gt);
        app.show(self.out);
        // Not a movement of the mouse.
        while app.inkey(self.out, true, 0.0, key::INKEY_ALL & !key::INKEY_MOVE) == 0 {}
        self.scr.gt.take_device(self.out, &mut app);
    }

    /// Runs a command of the system, or its shell.
    pub fn shell(&mut self, command: &str) {
        let (shell, option) = match cfg!(windows) {
            true => (std::env::var_os("COMSPEC").unwrap_or_else(|| "cmd.exe".into()), "/C"),
            false => (std::env::var_os("SHELL").unwrap_or_else(|| "/bin/sh".into()), "-c"),
        };
        let result = self.scr.gt.outside(self.out, || {
            let mut process = std::process::Command::new(shell);
            if command.is_empty() {
                println!("Type EXIT to return to the debugger.");
            } else {
                process.arg(option).arg(command);
            }
            process.status()
        });
        if let Err(error) = result {
            self.error(&format!("The shell cannot be started: {error}"));
        } else if !command.is_empty() {
            self.log("Done.".to_string());
        }
    }

    /// Moves or resizes the window in use by the arrows.
    fn move_window(&mut self, size: bool) {
        let win = self.d.focus;
        self.d.zoom = false;
        let old = self.d.set.rects.get(&win).copied();
        let mut rect = self.rect(win);
        let (bottom, right) = (self.scr.max_row() - 1, self.scr.max_col());
        loop {
            self.d.set.rects.insert(win, rect);
            self.draw();
            let selected = self.color(color::SELECTED);
            self.scr.frame(rect, true, selected);
            self.scr.cursor(0, 0, SC_NONE);
            let (rows, cols) = match self.key() {
                key::UP => (-1, 0),
                key::DOWN => (1, 0),
                key::LEFT => (0, -1),
                key::RIGHT => (0, 1),
                key::ENTER => return,
                key::ESC => {
                    match old {
                        Some(old) => self.d.set.rects.insert(win, old),
                        None => self.d.set.rects.remove(&win),
                    };
                    return;
                }
                _ => continue,
            };
            let mut new = rect;
            new.bottom += rows;
            new.right += cols;
            if !size {
                new.top += rows;
                new.left += cols;
            }
            rect = place(new, bottom, right).unwrap_or(rect);
        }
    }

    /// `Window Move` and `Window Size` with numbers.
    pub fn set_window(&mut self, size: bool, a: i32, b: i32) {
        let mut rect = self.rect(self.d.focus);
        if size {
            rect.bottom = rect.top + a - 1;
            rect.right = rect.left + b - 1;
        } else {
            rect = Rect::new(a, b, a + rect.bottom - rect.top, b + rect.right - rect.left);
        }
        // Settings that change the size first may not fit before the
        // window is moved.
        if let Some(rect) = place(rect, i32::MAX, i32::MAX) {
            self.d.set.rects.insert(self.d.focus, rect);
        }
    }
}

/// A window that is large enough and on the screen.
fn place(rect: Rect, bottom: i32, right: i32) -> Option<Rect> {
    let fits = rect.top >= 1
        && rect.left >= 0
        && rect.bottom <= bottom
        && rect.right <= right
        && rect.bottom - rect.top >= 2
        && rect.right - rect.left >= 12;
    fits.then_some(rect)
}

/// The bar at the bottom: F1 to F10.
const KEYS: [(&str, Action); 10] = [
    ("F1-Help", Action::Help(0)),
    ("F2-Zoom", Action::Zoom),
    ("F3-Repeat", Action::NotSupported),
    ("F4-User", Action::AppScreen),
    ("F5-Go", Action::Go),
    ("F6-WA", Action::WorkAreas),
    ("F7-Here", Action::ToCursor),
    ("F8-Step", Action::Step),
    ("F9-BkPt", Action::Breakpoint),
    ("F10-Trace", Action::Trace),
];

fn keys_column(at: usize) -> i32 {
    KEYS[..at].iter().map(|(name, _)| name.len() as i32 + 1).sum()
}

/// `ValType()` of a value.
pub(crate) fn type_letter(variable: &Variable) -> &'static str {
    match variable.kind.as_str() {
        "Logical" => "L",
        "Numeric" => "N",
        "Character" => "C",
        "Memo" => "M",
        "Date" => "D",
        "Timestamp" => "T",
        "Array" => "A",
        "Block" => "B",
        "Hash" => "H",
        "Function" => "P",
        "Object" => "O",
        _ => "U",
    }
}

/// A value on one line of a window.
pub(crate) fn short_value(variable: &Variable) -> String {
    match variable.kind.as_str() {
        "Array" if variable.items.is_none() => "{}".to_string(),
        "Array" => "{ ... }".to_string(),
        "Hash" => "{ => }".to_string(),
        "Block" => "{ || ... }".to_string(),
        "Object" => format!("Class {} object", variable.text),
        _ => variable.text.clone(),
    }
}
