//! The debugger in the terminal: `rharbour cld` and programs built with
//! `-b`.
//!
//! Screen, keys, commands and `init.cld` follow `source/debug` of
//! xHarbour, which follows CLD of Clipper 5. It draws on a screen of its
//! own ([`Gt::take_device`](rharbour_runtime::gt::Gt::take_device)), so
//! the screen, the settings and the keyboard of the program stay as they
//! are.

mod command;
mod dialogs;
mod edit;
mod help;
mod menu;
mod screen;
mod source;
mod ui;

use rharbour_runtime::codepage::{self, Codepage};
use rharbour_vm::debug::{Debugger, Flow, Position, Step, Steps};
use rharbour_vm::Vm;
use screen::Rect;
use std::collections::{BTreeSet, HashMap};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use ui::{Ui, Win};

/// Settings are read from here at the start, as in Clipper.
pub const INIT_FILE: &str = "init.cld";

/// A step that takes longer shows the screen of the program.
const LONG_STEP: Duration = Duration::from_millis(150);

/// Connects the debugger to a program whose modules are all linked. With
/// `stop_at_start` it stops at the first line, not only at `AltD()`,
/// breakpoints and errors. The program needs a real screen.
pub fn attach(vm: &mut Vm, stop_at_start: bool) {
    let attention = Arc::new(AtomicBool::new(false));
    let mut debugger = Cld::new(stop_at_start, attention.clone());
    debugger.source_page = vm.debug_source_codepage().and_then(codepage::find);
    vm.set_debugger(Box::new(debugger), attention);
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Breakpoint {
    /// Index into the files of the program and the line.
    Line(usize, u32),
    Function(String),
}

/// An expression of the Watch window.
#[derive(Clone, Debug)]
pub(crate) struct Watch {
    pub text: String,
    /// A tracepoint stops the program when the value changes.
    pub trace: bool,
    pub last: Option<String>,
}

/// What the Monitor window shows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Monitor {
    pub public: bool,
    pub private: bool,
    pub statics: bool,
    pub local: bool,
    pub sort: bool,
}

impl Monitor {
    pub fn any(&self) -> bool {
        self.public || self.private || self.statics || self.local
    }

    pub fn all(&self) -> bool {
        self.public && self.private && self.statics && self.local
    }
}

/// Numbers of the colors, in the order of `Options Colors`.
pub(crate) mod color {
    pub const BORDER: usize = 0;
    pub const TEXT: usize = 1;
    pub const TEXT_HIGH: usize = 2;
    pub const PPO: usize = 3;
    pub const SELECTED: usize = 4;
    pub const SELECTED_HIGH: usize = 5;
    pub const PPO_SELECTED: usize = 6;
    pub const MENU: usize = 7;
    pub const MENU_HIGH: usize = 8;
    pub const MENU_SELECTED: usize = 9;
    pub const MENU_SELECTED_HIGH: usize = 10;
    pub const COUNT: usize = 11;

    pub const NAMES: [&str; COUNT] = [
        "Border",
        "Text",
        "Text High",
        "Text PPO",
        "Text Selected",
        "Text High Sel.",
        "Text PPO Sel.",
        "Menu",
        "Menu High",
        "Menu Selected",
        "Menu High Sel.",
    ];
    pub const DEFAULT: [&str; COUNT] = [
        "W+/BG", "N/BG", "R/BG", "N+/BG", "W+/B", "GR+/B", "W/B", "N/W", "R/W", "N/BG", "R/BG",
    ];
    pub const MONO: [&str; COUNT] = [
        "W+/N", "W/N", "W+/N", "W/N", "N/W", "N/W", "N/W", "N/W", "W+/W", "W/N", "W+/N",
    ];
}

/// What the user can set and `init.cld` keeps.
pub(crate) struct Settings {
    pub colors: Vec<String>,
    pub mono: bool,
    /// The program runs until something stops it.
    pub run_at_startup: bool,
    pub path: String,
    /// Pause between the steps of Animate in tenths of a second.
    pub speed: u32,
    pub tab: usize,
    pub line_numbers: bool,
    pub block_trace: bool,
    pub monitor: Monitor,
    pub call_stack: bool,
    pub ppo: bool,
    pub match_case: bool,
    /// Log lines of the Command window.
    pub log_rows: i32,
    /// Windows the user moved or resized.
    pub rects: HashMap<Win, Rect>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            colors: color::DEFAULT.map(str::to_string).to_vec(),
            mono: false,
            run_at_startup: true,
            path: String::new(),
            speed: 0,
            tab: 4,
            line_numbers: true,
            block_trace: true,
            monitor: Monitor::default(),
            call_stack: false,
            ppo: false,
            match_case: false,
            log_rows: 2,
            rects: HashMap::new(),
        }
    }
}

/// The debugger between two stops.
pub(crate) struct Cld {
    pub steps: Steps,
    pub set: Settings,
    pub breakpoints: Vec<Breakpoint>,
    pub watches: Vec<Watch>,
    pub animate: bool,
    pub focus: Win,
    pub zoom: bool,
    /// Commands typed so far and what they answered.
    pub history: Vec<String>,
    pub log: Vec<String>,
    pub search: String,
    pub settings_file: String,
    pub source_page: Option<&'static Codepage>,
    /// Chosen at the first stop.
    pub screen_page: Option<&'static Codepage>,
    /// Go to Cursor: the program stops here once.
    pub cursor: Option<(usize, u32)>,
    /// The lines of each file with statements.
    pub lines: Vec<BTreeSet<u32>>,
    attention: Arc<AtomicBool>,
    stop_at_start: bool,
    started: bool,
    /// A step under way that has not shown the program's screen yet.
    step_since: Option<Instant>,
    /// The thread whose current error has stopped the program already.
    error_shown: Option<u32>,
}

/// Why the program stops.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Why<'a> {
    Step,
    /// A breakpoint, `AltD()` or Alt+D.
    Asked,
    Traced(&'a str),
    Error(&'a str),
}

impl Cld {
    fn new(stop_at_start: bool, attention: Arc<AtomicBool>) -> Self {
        Self {
            steps: Steps::new(Step::None),
            set: Settings::default(),
            breakpoints: Vec::new(),
            watches: Vec::new(),
            animate: false,
            focus: Win::Code,
            zoom: false,
            history: Vec::new(),
            log: Vec::new(),
            search: String::new(),
            settings_file: INIT_FILE.to_string(),
            source_page: None,
            screen_page: None,
            cursor: None,
            lines: Vec::new(),
            attention,
            stop_at_start,
            started: false,
            step_since: None,
            error_shown: None,
        }
    }

    /// Reads `init.cld` before the first line runs.
    fn start(&mut self, vm: &mut Vm, out: &mut dyn Write) {
        self.started = true;
        self.lines = vm.debug_lines();
        if std::path::Path::new(INIT_FILE).is_file() {
            Ui::new(self, vm, out).script(INIT_FILE);
        }
        if self.stop_at_start || !self.set.run_at_startup {
            self.steps.step = Step::Entry;
        }
    }

    fn breakpoint_at(&self, vm: &Vm, at: Position) -> bool {
        if self.cursor == Some((at.file as usize, at.line)) {
            return true;
        }
        let mut functions = false;
        for breakpoint in &self.breakpoints {
            match breakpoint {
                Breakpoint::Line(file, line) => {
                    if (*file, *line) == (at.file as usize, at.line) {
                        return true;
                    }
                }
                Breakpoint::Function(_) => functions = true,
            }
        }
        functions
            && vm.debug_entered(at).is_some_and(|names| {
                self.breakpoints
                    .iter()
                    .any(|b| matches!(b, Breakpoint::Function(name) if names.contains(name)))
            })
    }

    /// The first tracepoint whose value has changed. An expression that
    /// cannot be evaluated here keeps its value.
    fn traced(&mut self, vm: &mut Vm, out: &mut dyn Write) -> Option<String> {
        let mut changed = None;
        for watch in self.watches.iter_mut().filter(|watch| watch.trace) {
            let mark = vm.debug_mark();
            if let Ok(value) = vm.debug_evaluate(None, &watch.text, false, true, out) {
                let old = watch.last.replace(value.text.clone());
                if old.is_some_and(|old| old != value.text) && changed.is_none() {
                    changed = Some(watch.text.clone());
                }
            }
            vm.debug_release(mark);
        }
        changed
    }

    fn stop(&mut self, vm: &mut Vm, why: Why, out: &mut dyn Write) -> Flow {
        self.step_since = None;
        self.cursor = None;
        self.attention.store(false, Ordering::Relaxed);
        let step = Ui::new(self, vm, out).stop(why);
        let Some(step) = step else {
            return Flow::Quit;
        };
        self.steps.go(step, vm.debug_thread());
        if matches!(step, Step::In | Step::Over(_)) {
            // A short step does not change the screens; a wait for a key
            // or a long step shows the program's.
            self.step_since = Some(Instant::now());
            self.attention.store(true, Ordering::Relaxed);
        } else {
            vm.gt.show(out);
        }
        Flow::Continue
    }

    /// Shows the screen of the program when a step is not over yet.
    fn show_program(&mut self, vm: &mut Vm, out: &mut dyn Write) {
        if self.step_since.take().is_some() {
            self.attention.store(false, Ordering::Relaxed);
            vm.gt.show(out);
        }
    }
}

impl Debugger for Cld {
    fn line(&mut self, vm: &mut Vm, at: Position, requested: bool, out: &mut dyn Write) -> Flow {
        if !self.started {
            self.start(vm, out);
        }
        if self.error_shown == Some(at.thread) {
            self.error_shown = None;
        }
        let arrival = self.steps.arrive(vm, at);
        let traced = match self.watches.is_empty() {
            true => None,
            false => self.traced(vm, out),
        };
        let asked = requested || (!arrival.same && self.breakpoint_at(vm, at));
        let mut stepped = arrival.stepped;
        if stepped && !self.set.block_trace && matches!(self.steps.step, Step::In | Step::Routine) {
            // Codeblock Trace is off: a block runs as one statement.
            let frames = vm.debug_frames();
            stepped = !frames.first().is_some_and(|frame| frame.name.starts_with("(b)"));
        }
        if asked {
            self.stop(vm, Why::Asked, out)
        } else if let Some(text) = traced {
            self.stop(vm, Why::Traced(&text), out)
        } else if stepped {
            self.stop(vm, Why::Step, out)
        } else {
            if self.step_since.is_some_and(|since| since.elapsed() > LONG_STEP) {
                self.show_program(vm, out);
            }
            Flow::Continue
        }
    }

    fn error(&mut self, vm: &mut Vm, message: &str, unhandled: bool, out: &mut dyn Write) -> Flow {
        // The program handles the other ones itself.
        if !unhandled || self.error_shown.replace(vm.debug_thread()) == Some(vm.debug_thread()) {
            return Flow::Continue;
        }
        self.stop(vm, Why::Error(message), out)
    }

    fn waiting(&mut self, vm: &mut Vm, requested: bool, out: &mut dyn Write) -> Flow {
        if requested {
            return self.stop(vm, Why::Asked, out);
        }
        self.attention.store(false, Ordering::Relaxed);
        self.show_program(vm, out);
        Flow::Continue
    }
}
