//! The debugger interface of the VM.
//!
//! A [`Debugger`] is told about every source line of the modules compiled
//! with debug information, about runtime errors and about waits for a key.
//! While it holds the program it reads the call stack, the variables and
//! the work areas and evaluates expressions in any function of the stack.
//!
//! `AltD()` and Alt+D follow `source/debug/dbgaltd.prg` and
//! `hb_gt_def_InkeyFilter` of xHarbour. The debuggers themselves live in
//! the crates `rharbour-dap` (for editors) and `rharbour-cld` (in the
//! terminal); [`Steps`] is the stepping they share.

use crate::class::Handler;
use crate::db::DbFn;
use crate::send::{class_name, ERROR_FIELDS};
use crate::{Fault, Unwind, Vm};
use rharbour_bytecode::Op;
use rharbour_rdd::FieldCtx;
use rharbour_runtime::error::{default_message, gen, Class};
use rharbour_runtime::{codepage, BlockCode, RtError, Value};
use std::collections::{BTreeSet, HashMap};
use std::io::Write;
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

pub(crate) const FUNCTIONS: &[(&str, DbFn)] = &[("ALTD", Vm::alt_d)];

/// Native codeblock that ends the evaluation of a debugger expression.
pub(crate) const ERROR_BLOCK: u32 = 3;

/// Longest text of a value in a list of variables, in characters.
const SHORT_TEXT: usize = 400;

/// What the program does after a stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    Continue,
    /// Ends the program as QUIT does.
    Quit,
}

/// Where the program is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    /// Index into [`Vm::debug_files`].
    pub file: u32,
    pub line: u32,
    pub unit: u32,
    pub func: u32,
    pub pc: usize,
    /// Number of calls below, the running function included.
    pub depth: usize,
    /// Number of the running thread, 1 for the main one.
    pub thread: u32,
}

/// How far the program runs before it stops again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    None,
    /// The first line of the program.
    Entry,
    In,
    /// The next line at this depth or above.
    Over(usize),
    /// The next line above this depth.
    Out(usize),
    /// The first line of the next function that is called.
    Routine,
}

/// Follows the lines of the program to tell when a step is done.
pub struct Steps {
    pub step: Step,
    /// The thread that makes the step.
    thread: u32,
    /// The last line of each level of the call stack of each thread.
    visited: HashMap<u32, Vec<Option<Position>>>,
}

/// What [`Steps::arrive`] found out about a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arrival {
    /// Another statement on the line where the function already was.
    pub same: bool,
    /// The wanted step is done.
    pub stepped: bool,
}

impl Steps {
    pub fn new(step: Step) -> Self {
        Self {
            step,
            thread: 1,
            visited: HashMap::new(),
        }
    }

    /// The next step, made by a thread; the others only stop at
    /// breakpoints meanwhile.
    pub fn go(&mut self, step: Step, thread: u32) {
        self.step = step;
        self.thread = thread;
    }

    /// The program reached a line.
    pub fn arrive(&mut self, vm: &Vm, at: Position) -> Arrival {
        let visited = self.visited.entry(at.thread).or_default();
        visited.resize(at.depth, None);
        let last = visited[at.depth - 1].replace(at);
        // A loop that comes back to the line goes back in the code.
        let same = last.is_some_and(|last| {
            (last.unit, last.func, last.line) == (at.unit, at.func, at.line) && at.pc > last.pc
        });
        let stepped = match self.step {
            Step::None => false,
            Step::Entry => true,
            _ if at.thread != self.thread => false,
            Step::In => !same,
            Step::Over(depth) => at.depth < depth || (at.depth == depth && !same),
            Step::Out(depth) => at.depth < depth,
            Step::Routine => vm
                .debug_entered(at)
                .is_some_and(|names| !names[0].starts_with("(b)")),
        };
        Arrival { same, stepped }
    }
}

/// A debugger. While one of its methods runs, the program stands still and
/// the debugger is not called for the expressions it evaluates.
pub trait Debugger {
    /// A line of the program is about to run. `requested`: `AltD()` or
    /// Alt+D asked for a stop.
    fn line(&mut self, vm: &mut Vm, at: Position, requested: bool, out: &mut dyn Write) -> Flow;
    /// A runtime error happened; `unhandled` when it is about to end the
    /// program. An error the program handles itself is reported once, an
    /// unhandled one twice.
    fn error(&mut self, vm: &mut Vm, message: &str, unhandled: bool, out: &mut dyn Write) -> Flow;
    /// A wait for a key was interrupted by the attention flag or by Alt+D
    /// (`requested`).
    fn waiting(&mut self, vm: &mut Vm, requested: bool, out: &mut dyn Write) -> Flow;
}

/// State of the VM for a debugger.
#[derive(Default)]
pub(crate) struct State {
    /// Taken out while it runs, so that it is not called again.
    pub(crate) debugger: Option<Box<dyn Debugger>>,
    /// Raised by the debugger to interrupt a wait for a key.
    attention: Arc<AtomicBool>,
    files: Vec<String>,
    /// For each unit the numbers of its files in `files`.
    unit_files: Vec<Vec<u32>>,
    /// Values a debugger looks at and what an evaluation saved.
    roots: Vec<Value>,
    /// `AltD()` was called: stop at the next line.
    requested: bool,
    /// The function an expression is evaluated in and the number of
    /// frames when the evaluation started.
    context: Option<(usize, usize)>,
    /// Refuse to run methods (an expression under the mouse).
    pub(crate) data_only: bool,
    /// Why the last evaluation failed.
    failure: Option<String>,
    expressions: HashMap<(String, u32, u32), Rc<Expression>>,
}

impl State {
    pub(crate) fn is_active(&self) -> bool {
        self.debugger.is_some()
    }

    pub(crate) fn values(&self) -> impl Iterator<Item = &Value> {
        self.roots.iter()
    }

    pub(crate) fn redirect(&self, index: usize) -> usize {
        match self.context {
            Some((frame, base)) if index < base => frame,
            _ => index,
        }
    }
}

/// A compiled expression of the debugger.
struct Expression {
    unit: u32,
    /// Global symbols that stand for the variables of the function.
    bindings: Vec<(u32, Binding)>,
    /// It only reads variables.
    pure: bool,
}

#[derive(Clone, Copy)]
enum Binding {
    Slot(u16),
    /// Index into the statics of the program.
    Static(usize),
}

/// One level of the call stack.
#[derive(Clone, Debug)]
pub struct FrameInfo {
    /// Number of the frame for the other functions.
    pub index: usize,
    pub name: String,
    pub line: u32,
    /// Path of the source; `None` without debug information.
    pub path: Option<String>,
    pub module: String,
}

/// Something that has variables inside.
#[derive(Clone, Debug, PartialEq)]
pub enum Container {
    /// Parameters, LOCAL variables and `Self` of a frame.
    Locals(usize),
    /// STATIC variables visible in a frame.
    Statics(usize),
    Privates,
    Publics,
    /// All open work areas.
    Areas,
    /// Fields of the current record of a work area.
    Area(u16),
    /// An array, a hash or an object: its number among the kept values
    /// and the expression that gives it.
    Value(usize, String),
}

/// A variable or value as the debugger shows it.
#[derive(Clone, Debug)]
pub struct Variable {
    pub name: String,
    pub text: String,
    pub kind: String,
    pub inside: Option<Container>,
    /// Number of the items of an array.
    pub items: Option<usize>,
    /// Expression that gives the value; empty when there is none.
    pub expression: String,
}

pub(crate) fn refused() -> Fault {
    RtError::base(gen::NOMETHOD, 1004, "the expression would run code", &[]).into()
}

fn slot_name_is_visible(name: &str) -> bool {
    name.starts_with(|c: char| c == '_' || c.is_ascii_alphabetic())
}

/// Control characters as visible symbols; at most `limit` characters.
fn shorten(text: &str, limit: Option<usize>) -> String {
    let mut result = String::new();
    for (i, ch) in text.chars().enumerate() {
        if limit.is_some_and(|limit| i >= limit) {
            result.push('…');
            break;
        }
        match (ch as u32, limit) {
            (code @ 0..=0x1F, Some(_)) => {
                result.push(char::from_u32(0x2400 + code).unwrap_or('?'));
            }
            _ => result.push(ch),
        }
    }
    result
}

impl Vm {
    // ----- connecting a debugger -----------------------------------------

    /// Connects a debugger; call after all modules are linked. The flag
    /// makes a program that waits for a key call [`Debugger::waiting`].
    pub fn set_debugger(&mut self, debugger: Box<dyn Debugger>, attention: Arc<AtomicBool>) {
        self.debug_link();
        self.debug.debugger = Some(debugger);
        self.debug.attention = attention;
        // `_SET_DEBUG` is on when the debugger is linked in.
        self.settings.term.debug = true;
    }

    fn debug_link(&mut self) {
        let mut files: Vec<String> = Vec::new();
        let mut unit_files = Vec::new();
        for unit in &self.units {
            let of_unit = unit.module.debug.iter().flat_map(|debug| &debug.files);
            unit_files.push(
                of_unit
                    .map(|path| {
                        let found = files.iter().position(|f| f == path);
                        found.unwrap_or_else(|| {
                            files.push(path.clone());
                            files.len() - 1
                        }) as u32
                    })
                    .collect(),
            );
        }
        self.debug.files = files;
        self.debug.unit_files = unit_files;
    }

    /// Paths of the source files with debug information.
    pub fn debug_files(&self) -> &[String] {
        &self.debug.files
    }

    /// Code page of the sources that are not in UTF-8.
    pub fn debug_source_codepage(&self) -> Option<&str> {
        let mut infos = self.units.iter().filter_map(|unit| unit.module.debug.as_ref());
        infos.find_map(|debug| debug.source_codepage.as_deref())
    }

    /// The lines of each file where the program can stop.
    pub fn debug_lines(&self) -> Vec<BTreeSet<u32>> {
        let mut lines = vec![BTreeSet::new(); self.debug.files.len()];
        for (unit, files) in self.units.iter().zip(&self.debug.unit_files) {
            let Some(debug) = &unit.module.debug else {
                continue;
            };
            for (function, info) in unit.module.functions.iter().zip(&debug.functions) {
                if info.hidden {
                    continue;
                }
                let of_file = &mut lines[files[info.file as usize] as usize];
                of_file.extend(function.code.iter().filter_map(|op| match op {
                    Op::Line(line) => Some(*line),
                    _ => None,
                }));
            }
        }
        lines
    }

    /// Whether `at` is the first line of its function, and the names of
    /// that function (a method also has the name `CLASS:METHOD`).
    pub fn debug_entered(&self, at: Position) -> Option<Vec<String>> {
        let function = &self.module(at.unit).functions[at.func as usize];
        let first = function.code.iter().position(|op| matches!(op, Op::Line(_)))?;
        if at.pc != first + 1 {
            return None;
        }
        let frame = self.frames.last()?;
        Some(
            std::iter::once(function.name.clone())
                .chain(frame.name.as_deref().map(str::to_string))
                .collect(),
        )
    }

    /// Runs a debugger method with the debugger taken out.
    fn with_debugger(
        &mut self,
        out: &mut dyn Write,
        call: impl FnOnce(&mut dyn Debugger, &mut Vm, &mut dyn Write) -> Flow,
    ) -> Result<(), Unwind> {
        let Some(mut debugger) = self.debug.debugger.take() else {
            return Ok(());
        };
        // The other threads stand still, too.
        let hold = rharbour_runtime::threads::Hold::new();
        let flow = call(&mut *debugger, self, out);
        drop(hold);
        self.debug.debugger = Some(debugger);
        self.debug.roots.clear();
        match flow {
            Flow::Continue => Ok(()),
            Flow::Quit => Err(Unwind::Quit(self.error_level)),
        }
    }

    /// The program reached a line.
    pub(crate) fn debug_line(&mut self, out: &mut dyn Write) -> Result<(), Unwind> {
        let frame = self.frames.last().expect("frame");
        let module = &self.units[frame.unit as usize].module;
        let Some(debug) = &module.debug else {
            return Ok(());
        };
        let info = &debug.functions[frame.func as usize];
        if info.hidden {
            return Ok(());
        }
        let at = Position {
            file: self.debug.unit_files[frame.unit as usize][info.file as usize],
            line: frame.line,
            unit: frame.unit,
            func: frame.func,
            pc: frame.pc,
            depth: self.frames.len(),
            thread: self.debug_thread(),
        };
        let requested = std::mem::take(&mut self.debug.requested)
            | std::mem::take(&mut self.gt.debug_request);
        self.with_debugger(out, |debugger, vm, out| {
            debugger.line(vm, at, requested, out)
        })
    }

    /// An error is launched, or is about to end the program.
    pub(crate) fn debug_launch(
        &mut self,
        object: &Value,
        unhandled: bool,
        out: &mut dyn Write,
    ) -> Result<(), Unwind> {
        let text = self.error_text(object);
        self.with_debugger(out, |debugger, vm, out| {
            debugger.error(vm, &text, unhandled, out)
        })
    }

    /// `Inkey()` that the debugger can interrupt.
    pub(crate) fn debug_inkey(
        &mut self,
        wait: bool,
        seconds: f64,
        mask: i32,
        out: &mut dyn Write,
    ) -> Result<i32, Fault> {
        let start = std::time::Instant::now();
        let mut left = seconds;
        loop {
            self.gt.interrupt = Some(self.debug.attention.clone());
            let key = self.gt.inkey(out, wait, left, mask);
            let interrupted = self.gt.interrupted();
            self.gt.interrupt = None;
            if key != 0 || !interrupted {
                return Ok(key);
            }
            let requested = std::mem::take(&mut self.gt.debug_request);
            self.with_debugger(out, |debugger, vm, out| {
                debugger.waiting(vm, requested, out)
            })?;
            if !wait {
                return Ok(0);
            }
            if seconds >= 0.01 {
                left = seconds - start.elapsed().as_secs_f64();
                if left < 0.01 {
                    return Ok(0);
                }
            }
        }
    }

    /// AltD( [nAction] ): without an argument stops at the next line with
    /// debug information; 0 and 1 switch SET DEBUG off and on.
    fn alt_d(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        match args.first() {
            None => self.debug.requested = self.settings.term.debug && self.debug.is_active(),
            Some(value) if value.is_numeric() => match value.as_f64() {
                Some(0.0) => self.settings.term.debug = false,
                Some(1.0) => self.settings.term.debug = true,
                _ => {}
            },
            _ => {}
        }
        Ok(Value::Nil)
    }

    // ----- looking at the program ----------------------------------------

    /// Shows what the program has drawn so far.
    pub fn debug_show_screen(&mut self, out: &mut dyn Write) {
        self.gt.flush(out);
        let _ = out.flush();
    }

    /// Number of the values kept for the debugger. With
    /// [`Vm::debug_release`] a debugger that asks again and again does not
    /// keep everything until the program goes on.
    pub fn debug_mark(&self) -> usize {
        self.debug.roots.len()
    }

    /// Forgets the values kept since [`Vm::debug_mark`]; their containers
    /// are not valid any more.
    pub fn debug_release(&mut self, mark: usize) {
        self.debug.roots.truncate(mark);
    }

    /// Names of the methods of an object.
    pub fn debug_methods(&self, container: &Container) -> Vec<String> {
        let Container::Value(root, _) = container else {
            return Vec::new();
        };
        let Some(Value::Object(object)) = self.debug.roots.get(*root) else {
            return Vec::new();
        };
        let class = match self.heap.class(*object) {
            Class::User(handle) | Class::Super(handle) => self.classes.get(handle),
            Class::Error => None,
        };
        let methods = class.into_iter().flat_map(|class| &class.methods);
        let mut names: Vec<String> = methods
            .filter(|method| !method.handler.is_data())
            .map(|method| method.message.to_string())
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// Number of calls, the running function included.
    pub fn debug_depth(&self) -> usize {
        self.frames.len()
    }

    /// Number of the items of an array.
    pub fn debug_len(&self, container: &Container) -> usize {
        match container {
            Container::Value(root, _) => match self.debug.roots.get(*root) {
                Some(Value::Array(array)) => self.heap.len(*array),
                _ => 0,
            },
            _ => 0,
        }
    }

    pub fn debug_is_array(&self, container: &Container) -> bool {
        match container {
            Container::Value(root, _) => {
                matches!(self.debug.roots.get(*root), Some(Value::Array(_)))
            }
            _ => false,
        }
    }

    /// The call stack, innermost first.
    pub fn debug_frames(&self) -> Vec<FrameInfo> {
        let frames = self.frames.iter().enumerate().rev();
        frames
            .filter(|(_, frame)| !frame.hidden)
            .map(|(index, frame)| {
                let module = self.module(frame.unit);
                let function = &module.functions[frame.func as usize];
                let path = module.debug.as_ref().map(|debug| {
                    debug.files[debug.functions[frame.func as usize].file as usize].clone()
                });
                FrameInfo {
                    index,
                    name: frame.name.as_deref().unwrap_or(&function.name).to_string(),
                    line: frame.line,
                    path,
                    module: module.source_name.clone(),
                }
            })
            .collect()
    }

    /// The current work area with its alias.
    pub fn debug_current_area(&self) -> Option<(u16, String)> {
        self.areas.current_ref().map(|a| (a.number, a.alias.clone()))
    }

    fn slot_names(&self, frame: usize) -> Vec<(u16, String)> {
        let Some(frame) = self.frames.get(frame) else {
            return Vec::new();
        };
        let Some(debug) = &self.module(frame.unit).debug else {
            return Vec::new();
        };
        let slots = debug.functions[frame.func as usize].slots.iter();
        (0..)
            .zip(slots)
            .filter(|(_, name)| slot_name_is_visible(name))
            .map(|(slot, name)| (slot, name.clone()))
            .collect()
    }

    /// STATIC variables a frame sees, with their place in the statics of
    /// the program; those of the function hide file-wide ones.
    fn static_names(&self, frame: usize) -> Vec<(usize, String)> {
        let Some(frame) = self.frames.get(frame) else {
            return Vec::new();
        };
        let unit = &self.units[frame.unit as usize];
        let Some(debug) = &unit.module.debug else {
            return Vec::new();
        };
        let function = &unit.module.functions[frame.func as usize].name;
        let function = function.strip_prefix("(b)").unwrap_or(function);
        let own = |name: &str| {
            let mut statics = debug.statics.iter();
            statics.any(|s| s.name == name && s.function.as_deref() == Some(function))
        };
        debug
            .statics
            .iter()
            .enumerate()
            .filter(|(_, s)| match &s.function {
                Some(name) => name == function,
                None => !own(&s.name),
            })
            .map(|(i, s)| (unit.statics + i, s.name.clone()))
            .collect()
    }

    /// Names and symbols of the visible PRIVATE or PUBLIC variables.
    pub(crate) fn memvar_names(&self, public: bool) -> Vec<(u32, String)> {
        let mut found: Vec<(u32, String)> = self
            .symbols
            .iter()
            .enumerate()
            .filter(|(_, symbol)| !symbol.memvar.is_empty())
            .map(|(id, symbol)| (id as u32, symbol.name.to_string()))
            .filter(|(id, _)| self.privates.contains(id) != public)
            .collect();
        found.sort_by(|a, b| a.1.cmp(&b.1));
        found
    }

    /// The text of a value in the code page of the program.
    fn decode(&self, bytes: &[u8]) -> String {
        String::from_utf8_lossy(&codepage::to_utf8(self.settings.codepage, bytes)).into_owned()
    }

    /// The message of an error object as the default error handler
    /// prints it.
    fn error_text(&self, object: &Value) -> String {
        match object {
            Value::Object(o) if self.heap.class(*o) == Class::Error => {
                let text = default_message(&self.heap.object(*o).fields, &self.heap);
                self.decode(&text)
            }
            other => format!("Error object of class {}", class_name(self, other)),
        }
    }

    fn describe(&self, value: &Value, limit: Option<usize>) -> (String, String) {
        let value = self.read(value);
        let kind = match &value {
            Value::Nil => "NIL",
            Value::Logical(_) => "Logical",
            Value::Int { .. } | Value::Double { .. } => "Numeric",
            Value::String(_, false) => "Character",
            Value::String(_, true) => "Memo",
            Value::Date(_) => "Date",
            Value::Timestamp { .. } => "Timestamp",
            Value::Array(_) => "Array",
            Value::Block(_) => "Block",
            Value::Hash(_) => "Hash",
            Value::Func(_) => "Function",
            Value::Pointer(_) => "Pointer",
            Value::Object(_) => "Object",
            Value::Ref(_) => "Reference",
        };
        let text = match &value {
            Value::Logical(true) => ".T.".to_string(),
            Value::Logical(false) => ".F.".to_string(),
            Value::String(bytes, _) => format!("\"{}\"", shorten(&self.decode(bytes), limit)),
            Value::Array(a) => format!("Array({})", self.heap.len(*a)),
            Value::Hash(h) => format!("Hash({})", self.heap.hash(*h).len()),
            Value::Object(_) => class_name(self, &value),
            Value::Func(symbol) => match self.symbols.get(*symbol as usize) {
                Some(symbol) => format!("@{}()", symbol.name),
                None => "@()".to_string(),
            },
            Value::Block(b) => match self.heap.block(*b).code {
                BlockCode::Compiled { unit, func } => {
                    let function = &self.module(unit).functions[func as usize];
                    let name = function.name.trim_start_matches("(b)");
                    format!("{{|| … }} {name}({})", function.line)
                }
                BlockCode::Native(_) => "{|| … }".to_string(),
            },
            other => self
                .decode(&other.to_display_bytes(&self.settings))
                .trim()
                .to_string(),
        };
        (text, kind.to_string())
    }

    /// Makes the description of a value; arrays, hashes and objects are
    /// kept so that their inside can be read.
    fn variable(&mut self, name: String, value: &Value, expression: String) -> Variable {
        self.variable_with(name, value, expression, Some(SHORT_TEXT))
    }

    fn variable_with(
        &mut self,
        name: String,
        value: &Value,
        expression: String,
        limit: Option<usize>,
    ) -> Variable {
        let value = self.read(value);
        let (text, kind) = self.describe(&value, limit);
        let (items, has_inside) = match &value {
            Value::Array(a) => {
                let len = self.heap.len(*a);
                (Some(len), len > 0)
            }
            Value::Hash(h) => (None, !self.heap.hash(*h).is_empty()),
            Value::Object(_) => (None, true),
            _ => (None, false),
        };
        let inside = has_inside.then(|| {
            self.debug.roots.push(value);
            Container::Value(self.debug.roots.len() - 1, expression.clone())
        });
        Variable {
            name,
            text,
            kind,
            items: items.filter(|_| inside.is_some()),
            inside,
            expression,
        }
    }

    /// The parts of a container with their values. `start` and `count`
    /// choose items of an array.
    pub fn debug_inside(
        &mut self,
        container: &Container,
        start: usize,
        count: Option<usize>,
        out: &mut dyn Write,
    ) -> Vec<Variable> {
        let mut result = Vec::new();
        match container {
            Container::Locals(index) => {
                let Some(frame) = self.frames.get(*index) else {
                    return result;
                };
                let (base, this) = (frame.base, frame.this.clone());
                let slots = self.slot_names(*index);
                if this != Value::Nil && !slots.iter().any(|(_, name)| name == "SELF") {
                    result.push(self.variable("Self".into(), &this, "QSelf()".into()));
                }
                for (slot, name) in slots {
                    let value = self.stack[base + usize::from(slot)].clone();
                    result.push(self.variable(name.clone(), &value, name));
                }
            }
            Container::Statics(index) => {
                for (at, name) in self.static_names(*index) {
                    let value = self.statics[at].clone();
                    result.push(self.variable(name.clone(), &value, name));
                }
            }
            Container::Privates | Container::Publics => {
                for (symbol, name) in self.memvar_names(*container == Container::Publics) {
                    if let Some(cell) = self.symbols[symbol as usize].memvar.last() {
                        let value = self.heap.cell(*cell).clone();
                        result.push(self.variable(name.clone(), &value, format!("M->{name}")));
                    }
                }
            }
            Container::Areas => {
                for number in self.areas.numbers() {
                    let Some(area) = self.areas.get(number) else {
                        continue;
                    };
                    let place = if area.eof { ", EOF" } else { "" };
                    result.push(Variable {
                        name: format!("{number}: {}", area.alias),
                        text: format!("record {} of {}{place}", area.rec_no(), area.rec_count()),
                        kind: area.driver.to_string(),
                        inside: Some(Container::Area(number)),
                        items: None,
                        expression: String::new(),
                    });
                }
            }
            Container::Area(number) => {
                let Some(area) = self.areas.get(*number) else {
                    return result;
                };
                let alias = area.alias.clone();
                let names: Vec<String> = area.fields().iter().map(|f| f.name.clone()).collect();
                for (index, name) in names.into_iter().enumerate() {
                    let expression = format!("{alias}->{name}");
                    let read = self.debug_field(*number, index);
                    result.push(match read {
                        Ok(value) => self.variable(name, &value, expression),
                        Err(text) => Variable {
                            name,
                            text,
                            kind: "Error".into(),
                            inside: None,
                            items: None,
                            expression,
                        },
                    });
                }
            }
            Container::Value(root, path) => {
                let Some(value) = self.debug.roots.get(*root).cloned() else {
                    return result;
                };
                let parts = self.parts(&value, start, count);
                for (name, value) in parts {
                    // An array item is `[n]`, a hash item `[key]`, a
                    // variable of an object `NAME`.
                    let expression = match (path.as_str(), name.starts_with('[')) {
                        ("", _) => String::new(),
                        (path, true) => format!("{path}{name}"),
                        (path, false) => format!("{path}:{name}"),
                    };
                    result.push(self.variable(name, &value, expression));
                }
            }
        }
        let _ = out;
        result
    }

    /// A field of the current record, as the driver has it now. A pending
    /// relation is left alone: looking must not move a table.
    fn debug_field(&mut self, number: u16, index: usize) -> Result<Value, String> {
        let area = self.areas.get(number).ok_or("no such work area")?;
        if area.pending.is_some() {
            return Err("<not read yet: the relation moves the table on use>".into());
        }
        let mut ctx = FieldCtx {
            runtime: self.settings.codepage,
            decimals: self.settings.decimals,
            heap: &mut self.heap,
        };
        area.get_value(index, &mut ctx)
            .map_err(|e| format!("<{} {}/{}>", e.description, e.subsystem, e.sub_code))
    }

    /// Names and values inside an array, a hash or an object.
    fn parts(&self, value: &Value, start: usize, count: Option<usize>) -> Vec<(String, Value)> {
        match value {
            Value::Array(a) => {
                let items = self.heap.items(*a).iter().enumerate().skip(start);
                items
                    .take(count.unwrap_or(usize::MAX))
                    .map(|(i, v)| (format!("[{}]", i + 1), v.clone()))
                    .collect()
            }
            Value::Hash(h) => {
                let hash = self.heap.hash(*h);
                let items = hash.keys().iter().zip(hash.values());
                items
                    .map(|(k, v)| (format!("[{}]", self.describe(k, None).0), v.clone()))
                    .collect()
            }
            Value::Object(o) => {
                let fields = &self.heap.object(*o).fields;
                let field = |i: usize| fields.get(i).cloned().unwrap_or(Value::Nil);
                let handle = match self.heap.class(*o) {
                    Class::User(handle) => handle,
                    Class::Super(_) => return self.parts(&field(0), start, count),
                    Class::Error => {
                        return ERROR_FIELDS
                            .iter()
                            .map(|(name, i)| (name.to_string(), field(*i)))
                            .collect()
                    }
                };
                let Some(class) = self.classes.get(handle) else {
                    return Vec::new();
                };
                let of_class = |handle: u16, slot: usize| {
                    let class = self.classes.get(handle)?;
                    class.class_datas.get(slot.checked_sub(1)?).cloned()
                };
                let mut own = Vec::new();
                let mut shared = Vec::new();
                for method in &class.methods {
                    let name = method.message.to_string();
                    match method.handler {
                        Handler::GetData => {
                            own.push((method.data, name, field(method.data.wrapping_sub(1))));
                        }
                        Handler::GetClsData => {
                            shared.extend(of_class(handle, method.data).map(|v| (name, v)));
                        }
                        Handler::GetShrData => {
                            let value = of_class(method.class, method.shared);
                            shared.extend(value.map(|v| (name, v)));
                        }
                        _ => {}
                    }
                }
                own.sort_by_key(|(slot, ..)| *slot);
                own.into_iter()
                    .map(|(_, name, value)| (name, value))
                    .chain(shared)
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    // ----- expressions and changes ---------------------------------------

    /// Evaluates an expression in a function of the call stack: it sees
    /// its LOCAL and STATIC variables, then fields and memvars like any
    /// macro. `data_only` refuses to call functions and methods. The
    /// whole text of a string is given with `full`.
    pub fn debug_evaluate(
        &mut self,
        frame: Option<usize>,
        text: &str,
        data_only: bool,
        full: bool,
        out: &mut dyn Write,
    ) -> Result<Variable, String> {
        let value = self.debug_value(frame, text, data_only, out)?;
        let limit = if full { None } else { Some(SHORT_TEXT) };
        Ok(self.variable_with(text.to_string(), &value, format!("({text})"), limit))
    }

    /// Whether an expression gives `.T.`; anything but a logical value is
    /// an error.
    pub fn debug_condition(&mut self, text: &str, out: &mut dyn Write) -> Result<bool, String> {
        match self.debug_value(None, text, false, out)? {
            Value::Logical(value) => Ok(value),
            other => Err(format!(
                "the condition is not a logical value but {}",
                self.describe(&other, Some(40)).1
            )),
        }
    }

    /// Changes a variable to the value of an expression.
    pub fn debug_assign(
        &mut self,
        container: &Container,
        name: &str,
        frame: Option<usize>,
        text: &str,
        out: &mut dyn Write,
    ) -> Result<Variable, String> {
        if let Container::Area(number) = container {
            // The driver checks locks and converts the value.
            let alias = self.areas.get(*number).map(|a| a.alias.clone());
            let alias = alias.ok_or("the work area is closed")?;
            let target = format!("{alias}->{name}");
            self.debug_value(frame, &format!("{target} := ({text})"), false, out)?;
            let value = self.debug_value(frame, &target, false, out)?;
            return Ok(self.variable(name.to_string(), &value, target));
        }
        let value = self.debug_value(frame, text, false, out)?;
        let missing = || format!("there is no variable {name}");
        let mut expression = name.to_string();
        match container {
            Container::Locals(index) => {
                let slots = self.slot_names(*index);
                let (slot, _) = slots.iter().find(|(_, n)| n == name).ok_or_else(missing)?;
                let at = self.frames[*index].base + usize::from(*slot);
                Self::write(&mut self.heap, &mut self.stack[at], value.clone());
            }
            Container::Statics(index) => {
                let statics = self.static_names(*index);
                let (at, _) = statics.iter().find(|(_, n)| n == name).ok_or_else(missing)?;
                Self::write(&mut self.heap, &mut self.statics[*at], value.clone());
            }
            Container::Privates | Container::Publics => {
                let names = self.memvar_names(*container == Container::Publics);
                let (symbol, _) = names.iter().find(|(_, n)| n == name).ok_or_else(missing)?;
                let cell = *self.symbols[*symbol as usize].memvar.last().ok_or_else(missing)?;
                self.heap.set_cell(cell, value.clone());
                expression = format!("M->{name}");
            }
            Container::Value(root, path) => {
                let target = self.debug.roots.get(*root).cloned().ok_or_else(missing)?;
                self.assign_part(&target, name, value.clone())
                    .ok_or_else(missing)?;
                let separator = if name.starts_with('[') { "" } else { ":" };
                expression = if path.is_empty() {
                    String::new()
                } else {
                    format!("{path}{separator}{name}")
                };
            }
            Container::Areas | Container::Area(_) => {
                return Err("this value cannot be changed".into())
            }
        }
        Ok(self.variable(name.to_string(), &value, expression))
    }

    fn assign_part(&mut self, target: &Value, name: &str, value: Value) -> Option<()> {
        match target {
            Value::Array(a) => {
                let index: usize = name.trim_matches(['[', ']']).parse().ok()?;
                *self.heap.items_mut(*a).get_mut(index.checked_sub(1)?)? = value;
            }
            Value::Hash(h) => {
                let parts = self.parts(target, 0, None);
                let index = parts.iter().position(|(n, _)| n == name)?;
                self.heap.hash_mut(*h).set_value_at(index, value);
            }
            Value::Object(o) => match self.heap.class(*o) {
                Class::Super(_) => {
                    let inner = self.heap.object(*o).fields.first().cloned()?;
                    self.assign_part(&inner, name, value)?;
                }
                // The error handlers rely on the types of the fields.
                Class::Error => return None,
                Class::User(handle) => {
                    let method = self.classes.get(handle)?.find(name)?;
                    if method.handler != Handler::GetData {
                        return None;
                    }
                    let slot = method.data.checked_sub(1)?;
                    *self.heap.object_mut(*o).fields.get_mut(slot)? = value;
                }
            },
            _ => return None,
        }
        Some(())
    }

    /// Compiles an expression for a function. Its variables of the
    /// function become memvars with names no program can use.
    fn debug_compile(&mut self, frame: usize, text: &str) -> Result<Rc<Expression>, String> {
        let (unit, func) = self.frames.get(frame).map_or((0, 0), |f| (f.unit, f.func));
        let key = (text.to_string(), unit, func);
        if let Some(found) = self.debug.expressions.get(&key) {
            return Ok(found.clone());
        }
        let compiler = self.macro_compiler.ok_or("no compiler for expressions")?;
        let mut module = compiler(text, rharbour_bytecode::MacroKind::Value)
            .map_err(|e| {
                let line = e.lines().next().unwrap_or("syntax error");
                line.split_once("]: ").map_or(line, |(_, text)| text).to_string()
            })?
            .module;
        for string in &mut module.strings {
            *string = codepage::from_utf8(self.settings.codepage, string);
        }
        let mut known: HashMap<String, Binding> = HashMap::new();
        for (at, name) in self.static_names(frame) {
            known.insert(name, Binding::Static(at));
        }
        for (slot, name) in self.slot_names(frame) {
            known.insert(name, Binding::Slot(slot));
        }
        let mut names: Vec<(String, u32, Binding)> = Vec::new();
        let mut pure = true;
        for op in module.functions.iter_mut().flat_map(|f| f.code.iter_mut()) {
            let bound = match op {
                Op::LoadVar(symbol)
                | Op::LoadMemvar(symbol)
                | Op::StoreMemvar(symbol)
                | Op::RefMemvar(symbol) => {
                    let name = &module.symbols[*symbol as usize];
                    known.get(name).map(|binding| {
                        if let Some((_, index, _)) = names.iter().find(|(n, ..)| n == name) {
                            return *index;
                        }
                        let index = (module.symbols.len() + names.len()) as u32;
                        names.push((name.clone(), index, *binding));
                        index
                    })
                }
                _ => None,
            };
            if let Some(index) = bound {
                *op = match op {
                    Op::StoreMemvar(_) => Op::StoreMemvar(index),
                    Op::RefMemvar(_) => Op::RefMemvar(index),
                    _ => Op::LoadMemvar(index),
                };
            }
            pure &= !matches!(
                op,
                Op::Call { .. }
                    | Op::CallList(_)
                    | Op::MacroCallList
                    | Op::MacroList
                    | Op::MacroCall(_)
                    | Op::MacroPush
                    | Op::MacroPop
                    | Op::StoreMemvar(_)
                    | Op::StoreField(_)
                    | Op::StoreAliasedField { .. }
                    | Op::StoreAliasedVar(_)
                    | Op::IndexStore
                    | Op::IndexStoreKeep
            );
        }
        let bindings = names
            .into_iter()
            .map(|(name, _, binding)| {
                let hidden = format!("\u{1}DEBUG\u{1}{name}");
                module.symbols.push(hidden.clone());
                (self.symbol(&hidden), binding)
            })
            .collect();
        rharbour_bytecode::verify(&module).map_err(|e| e.to_string())?;
        let expression = Rc::new(Expression {
            unit: self.add_unit(module),
            bindings,
            pure,
        });
        self.debug.expressions.insert(key, expression.clone());
        Ok(expression)
    }

    fn debug_value(
        &mut self,
        frame: Option<usize>,
        text: &str,
        data_only: bool,
        out: &mut dyn Write,
    ) -> Result<Value, String> {
        let top = self.frames.iter().rposition(|f| !f.hidden).unwrap_or(0);
        let frame = frame.unwrap_or(top);
        let expression = self.debug_compile(frame, text)?;
        if data_only && !expression.pure {
            return Err("the expression would run code".into());
        }
        // The variables of the function are shared with the expression
        // through cells for the time of the evaluation.
        let mut shared = Vec::new();
        for (symbol, binding) in &expression.bindings {
            let slot = match binding {
                Binding::Slot(slot) => &mut self.stack[self.frames[frame].base + usize::from(*slot)],
                Binding::Static(at) => &mut self.statics[*at],
            };
            let was_shared = matches!(slot, Value::Ref(_));
            if let Value::Ref(cell) = Self::share(&mut self.heap, slot) {
                self.symbols[*symbol as usize].memvar.push(cell);
            }
            shared.push((*symbol, *binding, was_shared));
        }
        let block = self.heap.new_block(rharbour_runtime::Block {
            code: BlockCode::Native(ERROR_BLOCK),
            captures: Vec::new(),
            owner: None,
            class: None,
            self_class: 0,
            maker: None,
        });
        let handler = Value::Block(block);
        let saved_block = std::mem::replace(&mut self.error_block, handler);
        let saved_ret = std::mem::replace(&mut self.ret, Value::Nil);
        let roots = self.debug.roots.len();
        self.debug.roots.extend([saved_block.clone(), saved_ret.clone()]);
        let saved_scope = std::mem::replace(&mut self.classes.no_scope, true);
        let saved_launches = std::mem::take(&mut self.launches);
        let saved_native = self.db_native.take();
        let area = self.areas.current_number();
        let (frames, height) = (self.frames.len(), self.stack.len());
        let (handlers, pending) = (self.handlers.len(), self.pending.len());
        let enums = self.enums.len();
        let privates = self.privates.len();
        self.debug.context = Some((frame, frames));
        self.debug.data_only = data_only;
        self.debug.failure = None;

        let result = match self.enter_macro(expression.unit, 0) {
            Ok(()) => self.execute(out, frames),
            Err(Fault::Unwind(unwind)) => Err(unwind),
            Err(Fault::Error(..)) => Err(Unwind::Probe(gen::ARG)),
        };

        let result = result.map(|value| self.read(&value)).map_err(|unwind| {
            self.drop_frames(frames);
            self.release_privates(privates);
            self.stack.truncate(height);
            if self.handlers.len() > handlers {
                self.pop_handlers(handlers);
            }
            self.pending.truncate(pending);
            self.enums.truncate(enums);
            self.areas.set_current(area);
            match unwind {
                Unwind::Break(_) => "BREAK outside of a SEQUENCE".to_string(),
                Unwind::Quit(_) => "the expression ended the program (QUIT)".to_string(),
                Unwind::Fatal(text) => text.trim().lines().next().unwrap_or("").to_string(),
                Unwind::Probe(_) => self
                    .debug
                    .failure
                    .take()
                    .unwrap_or_else(|| "the expression failed".into()),
            }
        });
        self.debug.data_only = false;
        self.debug.context = None;
        self.db_native = saved_native;
        self.launches = saved_launches;
        self.classes.no_scope = saved_scope;
        self.error_block = saved_block;
        self.ret = saved_ret;
        self.debug.roots.truncate(roots);
        for (symbol, binding, was_shared) in shared {
            self.symbols[symbol as usize].memvar.pop();
            let slot = match binding {
                Binding::Slot(slot) => &mut self.stack[self.frames[frame].base + usize::from(slot)],
                Binding::Static(at) => &mut self.statics[at],
            };
            if let (Value::Ref(cell), false) = (&*slot, was_shared) {
                *slot = self.heap.cell(*cell).clone();
            }
        }
        result
    }

    /// The error block of an evaluation: remembers the message and ends it.
    pub(crate) fn debug_error(&mut self, error: &Value) -> Unwind {
        self.debug.failure = Some(self.error_text(error));
        Unwind::Probe(gen::ARG)
    }

}
