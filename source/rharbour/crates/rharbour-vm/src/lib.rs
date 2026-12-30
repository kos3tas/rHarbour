//! Virtual machine. Runs verified bytecode with explicit call frames;
//! calls are linked by upper-case name to user functions, built-ins or
//! natives (functions that need the VM, such as `Eval()`).
//!
//! Code lives in units: unit 0 is the program, the others are macros
//! compiled at run time. Symbols (functions and memvars) are global, so a
//! macro sees the same functions and PRIVATE/PUBLIC variables as the
//! program.
//!
//! Variables shared by reference (`@x`) or captured by a codeblock live in
//! heap cells: their slot holds [`Value::Ref`] and loads and stores go
//! through it. PRIVATE and PUBLIC variables (memvars) are stacks of cells
//! per name; PRIVATE layers are released when the function that created
//! them returns, as in xHarbour's `source/vm/memvars.c`.
//!
//! Runtime errors go to the error block (`ErrorBlock()`), as
//! `hb_errLaunch()` in `source/vm/errorapi.c` does; BREAK unwinds to the
//! innermost BEGIN SEQUENCE or TRY, running FINALLY sections on the way.

mod class;
mod db;
mod files;
mod hrb;
pub mod debug;
mod dll;
mod ole;
mod exec;
mod fast;
mod launch;
mod macros;
mod memvar;
mod natives;
mod send;
mod serial;
mod term;
mod threads;

use natives::Native;
use rharbour_bytecode::{MacroCompiler, MacroKind, Module, Op, Phase};
use rharbour_runtime::error::gen;
use rharbour_runtime::fs::{name_bytes, Files};
use rharbour_runtime::{
    codepage, ops, rtl, Block, BlockCode, BlockRef, Builtin, CellRef, Ctx, Display, DisplayTarget,
    Heap, RtError, Settings, Value, EOL,
};
use std::collections::HashMap;
use std::io::Write;
use std::rc::Rc;

/// Deepest call nesting before the VM stops.
pub const MAX_CALL_DEPTH: usize = 10_000;

/// Levels above [`MAX_CALL_DEPTH`] for the error block that reports the
/// overflow.
const REPORT_DEPTH: usize = 1_000;

/// Levels of the call stack a report of an error prints.
const SHOWN_LEVELS: usize = 50;

/// Where the native stack of the program ends. Blocks run by native
/// functions (`AEval()`, key expressions, …) nest on it.
#[derive(Clone, Copy, Default)]
struct StackEnd {
    /// Below this address a call is a runtime error.
    soft: usize,
    /// Below this one, reached only by the report, the program ends.
    hard: usize,
}

/// An address on the native stack, which grows down.
fn stack_address() -> usize {
    let here = 0u8;
    std::ptr::addr_of!(*std::hint::black_box(&here)) as usize
}

/// Native codeblocks.
const DEF_ERROR_BLOCK: u32 = 0;
const BREAK_BLOCK: u32 = 1;
// 2 is term::KEYBOARD_BLOCK, 3 is debug::ERROR_BLOCK.

/// Functions implemented by the VM with its own state.
fn vm_functions() -> impl Iterator<Item = &'static (&'static str, db::DbFn)> {
    db::DB_FUNCTIONS
        .iter()
        .chain(db::ORD_FUNCTIONS)
        .chain(db::DETAIL_FUNCTIONS)
        .chain(db::RELATION_FUNCTIONS)
        .chain(db::TRANSFER_FUNCTIONS)
        .chain(db::DETACH_FUNCTIONS)
        .chain(term::FUNCTIONS)
        .chain(class::FUNCTIONS)
        .chain(memvar::FUNCTIONS)
        .chain(files::FUNCTIONS)
        .chain(hrb::FUNCTIONS)
        .chain(serial::FUNCTIONS)
        .chain(dll::FUNCTIONS)
        .chain(ole::FUNCTIONS)
        .chain(exec::FUNCTIONS)
        .chain(threads::FUNCTIONS)
        .chain(debug::FUNCTIONS)
}

pub use macros::abbreviated;

/// Upper-case names of all functions that need no PRG source, for tools.
pub fn function_names() -> impl Iterator<Item = &'static str> {
    rtl::builtins()
        .map(|(name, _)| name)
        .chain(vm_functions().map(|(name, _)| *name))
        .chain(natives::NATIVES.iter().map(|(name, _)| *name))
        .chain(db::ALIASES.iter().map(|(name, _)| *name))
}

#[derive(Clone, Copy)]
enum Target {
    Function { unit: u32, func: u32 },
    Builtin(Builtin),
    Native(Native),
    Db(db::DbFn),
    Undefined,
}

/// A global symbol: a function name and the memvar of the same name.
struct Symbol {
    name: Rc<str>,
    target: Target,
    /// Visible cell of the memvar is the last one.
    memvar: Vec<CellRef>,
    /// The symbol is in the list of memvars of the running thread.
    named: bool,
}

struct Unit {
    module: Rc<Module>,
    /// Global symbol of each symbol of the module.
    symbols: Vec<u32>,
    /// The prepared code of each function (`fast.rs`), once it has run.
    prepared: Vec<Option<Rc<fast::Prepared>>>,
    /// The same for function calls: the module's STATIC functions have
    /// symbols of their own, which other modules and macros do not see.
    functions: Vec<u32>,
    /// Index of the module's first STATIC variable.
    statics: usize,
    /// A compiled macro: its code has no lines and its blocks belong to
    /// the function that ran the macro.
    is_macro: bool,
}

struct Frame {
    unit: u32,
    func: u32,
    pc: usize,
    /// Stack index of slot 0.
    base: usize,
    line: u32,
    /// Number of arguments passed (`PCount()`).
    argc: usize,
    /// Arguments beyond the declared parameters (for PARAMETERS).
    extra: Vec<Value>,
    /// Length of the PRIVATE stack when the frame started.
    privates_base: usize,
    /// The native function (such as `EVAL`) that called this codeblock;
    /// it is a level of the call stack of its own, as in xHarbour.
    via: Option<Rc<str>>,
    /// Name shown instead of the function's (codeblocks of macros).
    name: Option<Rc<str>>,
    /// The code of a macro expression, which is not a level of the call
    /// stack: it runs as part of the function that uses the macro.
    hidden: bool,
    /// `Self` of a method (`QSelf()`); NIL for other functions.
    this: Value,
    /// The message that called a method (`__GetMessage()`).
    message: Option<Rc<str>>,
    /// For a codeblock: the class of `Self` where it was made and the
    /// function that made it (scope checks).
    block: Option<(u16, Option<(u32, u32)>)>,
}

/// One level of the call stack.
#[derive(Clone, Debug, PartialEq)]
pub struct TraceEntry {
    pub procedure: String,
    pub line: u32,
    /// Source module; empty for native functions.
    pub module: String,
}

enum HandlerKind {
    /// BEGIN SEQUENCE or TRY; a TRY keeps the error block to restore.
    Seq {
        recover: usize,
        saved_block: Option<Value>,
    },
    /// Code protected by a FINALLY section. ALWAYS of Harbour runs after
    /// QUIT, too.
    Guard { finally: usize, always: bool },
    /// A lock held until the function ends: a CRITICAL function or a SYNC
    /// method, whose lock belongs to the class.
    Sync { lock: Rc<threads::Mutex>, class: bool },
}

struct Handler {
    /// Number of frames when it started; the owner is the last of them.
    depth: usize,
    stack: usize,
    kind: HandlerKind,
}

/// What happens when a FINALLY section ends.
enum Action {
    Continue,
    Break(Value),
    Return(Value),
    Quit(i32),
}

struct Pending {
    /// Number of frames, the one with the FINALLY section included.
    depth: usize,
    /// Number of handlers when the FINALLY section started.
    handlers: usize,
    action: Action,
}

/// Leaving the normal flow of execution.
pub(crate) enum Unwind {
    /// BREAK with its value.
    Break(Value),
    /// QUIT with the exit code.
    Quit(i32),
    /// An unrecoverable error: the text for the standard error output.
    Fatal(String),
    /// An error while `Type()` evaluates an expression: its generic code.
    Probe(u16),
}

pub(crate) enum Fault {
    /// A runtime error to launch, with the native function that raised
    /// it (a level of the call stack of its own).
    Error(Box<RtError>, Option<Rc<str>>),
    Unwind(Unwind),
}

impl From<Unwind> for Fault {
    fn from(unwind: Unwind) -> Self {
        Fault::Unwind(unwind)
    }
}

impl From<RtError> for Fault {
    fn from(error: RtError) -> Self {
        Fault::Error(Box::new(error), None)
    }
}

/// How a program ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exit {
    /// Process exit code (`ErrorLevel()`).
    pub code: i32,
    /// Text for the standard error output, after an unrecoverable error.
    pub message: Option<String>,
    /// Whether an error ended the program.
    pub failed: bool,
}

pub struct Vm {
    /// The return register (`hb_stackReturnItem()` of xHarbour): a call
    /// made as a statement leaves its result here, a call whose value is
    /// used leaves NIL. A bare RETURN returns it.
    ret: Value,
    units: Vec<Unit>,
    symbols: Vec<Symbol>,
    symbol_ids: HashMap<Rc<str>, u32>,
    /// Compiled macros by text and kind.
    macro_units: HashMap<(Vec<u8>, MacroKind), (u32, bool)>,
    /// The GLOBAL variables, shared by the modules that name them.
    globals: HashMap<String, CellRef>,
    macro_compiler: Option<MacroCompiler>,
    /// The threads and the state of those that are not running.
    threads: threads::Threads,
    stack: Vec<Value>,
    frames: Vec<Frame>,
    statics: Vec<Value>,
    /// Symbols of PRIVATE layers in creation order.
    privates: Vec<u32>,
    handlers: Vec<Handler>,
    pending: Vec<Pending>,
    error_block: Value,
    /// DefError() as a block, set again by the built-in `ErrorSys()`.
    default_error_block: Value,
    /// Size of the native stack, 0 when unknown ([`Vm::set_stack_size`]).
    stack_size: usize,
    stack_end: StackEnd,
    /// A call went too deep; the next instruction raises the error.
    overflow: bool,
    /// The calls are too deep; the error is raised once until they are not.
    overflowing: bool,
    /// Areas whose index keys are being evaluated.
    keying: Vec<u16>,
    /// The default handler is showing or logging an error.
    reporting: bool,
    break_block: Value,
    /// Error blocks running now.
    launches: usize,
    /// `Type()` evaluations running now.
    probes: usize,
    /// `ErrorLevel()`.
    error_level: i32,
    /// The default error handler ended the program.
    failed: bool,
    pub settings: Settings,
    pub heap: Heap,
    /// Open files of the file functions.
    pub files: Files,
    /// The terminal.
    pub gt: rharbour_runtime::gt::Gt,
    /// Running FOR EACH loops, innermost last.
    enums: Vec<natives::Enumeration>,
    ole: ole::State,
    /// Modules loaded at run time.
    hrb: hrb::State,
    /// Work areas and their tables.
    areas: rharbour_rdd::Workareas,
    /// The database function running now, the level of the errors it
    /// launches.
    db_native: Option<Rc<str>>,
    /// Where the arguments of that function start on the stack, with
    /// their references; past its end in a call without the stack.
    db_args: (usize, usize),
    /// The trigger of the table being opened.
    opening: Option<db::OpeningTrigger>,
    /// Keyboard wait states: SET KEY, Inkey() blocks, MENU TO.
    term: term::State,
    /// Instructions until the keyboard is polled for Alt+C.
    polls: u16,
    /// The class engine.
    classes: class::Classes,
    /// Units linked to the main module, in order.
    libraries: Vec<u32>,
    /// The last unit of the program itself; the units of the runtime
    /// library follow.
    modules: u32,
    /// Function set by [`Vm::set_entry`], in upper case.
    entry: Option<String>,
    /// Objects whose destructor runs before the next instruction.
    finalize: Vec<rharbour_runtime::ObjectRef>,
    /// The debugger and its state.
    debug: debug::State,
}

impl Vm {
    /// Links `module`, which must already have passed
    /// [`rharbour_bytecode::verify`].
    pub fn new(module: &Module) -> Self {
        let mut heap = Heap::new();
        let mut native_block = |n| {
            Value::Block(heap.new_block(Block {
                code: BlockCode::Native(n),
                captures: Vec::new(),
                owner: None,
                class: None,
                self_class: 0,
                maker: None,
            }))
        };
        let error_block = native_block(DEF_ERROR_BLOCK);
        let break_block = native_block(BREAK_BLOCK);
        let mut vm = Self {
            units: Vec::new(),
            symbols: Vec::new(),
            symbol_ids: HashMap::new(),
            macro_units: HashMap::new(),
            globals: HashMap::new(),
            macro_compiler: None,
            threads: threads::Threads::new(),
            stack: Vec::new(),
            frames: Vec::new(),
            statics: Vec::new(),
            privates: Vec::new(),
            handlers: Vec::new(),
            pending: Vec::new(),
            ret: Value::Nil,
            default_error_block: error_block.clone(),
            stack_size: 0,
            stack_end: StackEnd::default(),
            overflow: false,
            overflowing: false,
            keying: Vec::new(),
            reporting: false,
            error_block,
            break_block,
            launches: 0,
            probes: 0,
            error_level: 0,
            failed: false,
            settings: Self::initial_settings(module),
            heap,
            files: Files::default(),
            gt: rharbour_runtime::gt::Gt::default(),
            enums: Vec::new(),
            ole: ole::State::new(),
            hrb: hrb::State::default(),
            areas: rharbour_rdd::Workareas::new(),
            db_native: None,
            db_args: (0, 0),
            opening: None,
            term: term::State::new(),
            polls: 1,
            classes: class::Classes::default(),
            libraries: Vec::new(),
            modules: 0,
            entry: None,
            finalize: Vec::new(),
            debug: debug::State::default(),
        };
        for (name, f) in rtl::builtins() {
            let id = vm.symbol(name);
            vm.symbols[id as usize].target = Target::Builtin(f);
        }
        for (name, f) in vm_functions() {
            let id = vm.symbol(name);
            vm.symbols[id as usize].target = Target::Db(*f);
        }
        for (name, f) in natives::NATIVES {
            let id = vm.symbol(name);
            vm.symbols[id as usize].target = Target::Native(*f);
        }
        for (name, function) in db::ALIASES {
            let function = vm.symbol(function);
            let id = vm.symbol(name);
            vm.symbols[id as usize].target = vm.symbols[function as usize].target;
        }
        vm.add_builtin_classes();
        vm.link(module.clone(), true);
        vm
    }

    /// Lets the program compile macros (`&`, `Type()`). Without a
    /// compiler every macro is a syntax error.
    pub fn set_macro_compiler(&mut self, compiler: MacroCompiler) {
        self.macro_compiler = Some(compiler);
    }

    /// A module compiled with `--codepage` starts in that code page and,
    /// as an rHarbour rule, prints to a UTF-8 terminal.
    fn initial_settings(module: &Module) -> Settings {
        let mut settings = Settings::default();
        if let Some(page) = module.codepage.as_deref().and_then(codepage::find) {
            settings.codepage = page;
            settings.display = Some(Display {
                host: page,
                target: DisplayTarget::Utf8,
            });
        }
        settings
    }

    /// The global symbol of a name, created when it is new.
    fn symbol(&mut self, name: &str) -> u32 {
        if let Some(id) = self.symbol_ids.get(name) {
            return *id;
        }
        // A function of the program with the name replaces the target.
        let target = match macros::abbreviated(name).and_then(|full| self.symbol_ids.get(full)) {
            Some(full) => match self.symbols[*full as usize].target {
                Target::Function { .. } => Target::Undefined,
                target => target,
            },
            None => Target::Undefined,
        };
        let name: Rc<str> = Rc::from(name);
        let id = self.symbols.len() as u32;
        self.symbols.push(Symbol {
            name: name.clone(),
            target,
            memvar: Vec::new(),
            named: false,
        });
        self.symbol_ids.insert(name, id);
        id
    }

    /// Adds the unit of a compiled macro.
    fn add_unit(&mut self, module: Module) -> u32 {
        let symbols: Vec<u32> = module.symbols.iter().map(|s| self.symbol(s)).collect();
        self.units.push(Unit {
            prepared: vec![None; module.functions.len()],
            module: Rc::new(module),
            functions: symbols.clone(),
            symbols,
            statics: 0,
            is_macro: true,
        });
        self.units.len() as u32 - 1
    }

    /// Links a module of the program. Its public functions come before
    /// the built-in ones of the same name; of two modules the first one
    /// linked counts. Call before [`Vm::add_library`].
    pub fn add_module(&mut self, module: Module) {
        let unit = self.link(module, true);
        self.libraries.push(unit);
        self.modules = unit;
    }

    /// Links a module of the runtime library (classes written in PRG,
    /// such as `HBClass`). Its public functions are used where the program
    /// defines no function of the same name; its STATIC functions and
    /// variables are its own. Call before [`Vm::run`], which first runs
    /// the module's STATIC initialization.
    pub fn add_library(&mut self, module: Module) {
        let unit = self.link(module, false);
        self.libraries.push(unit);
    }

    /// Starts the program with function `name` of any module instead of
    /// MAIN (`-main=` of a project).
    pub fn set_entry(&mut self, name: &str) {
        self.entry = Some(name.to_ascii_uppercase());
    }

    /// Tells the size of the native stack [`Vm::run`] is called on, so that
    /// deeply nested blocks end in a runtime error, not in a crash.
    pub fn set_stack_size(&mut self, bytes: usize) {
        self.stack_size = bytes;
    }

    fn link(&mut self, module: Module, over_builtins: bool) -> u32 {
        let unit = self.units.len() as u32;
        let statics = if unit == 0 { 0 } else { self.statics.len() };
        self.statics
            .resize(statics + module.static_count as usize, Value::Nil);
        for (index, function) in module.functions.iter().enumerate() {
            if function.is_static || function.phase != Phase::Call {
                continue;
            }
            let id = self.symbol(&function.name) as usize;
            let free = match self.symbols[id].target {
                Target::Undefined => true,
                Target::Function { .. } => false,
                _ => over_builtins,
            };
            if free {
                self.symbols[id].target = Target::Function {
                    unit,
                    func: index as u32,
                };
            }
        }
        let mut symbols = Vec::with_capacity(module.symbols.len());
        let mut functions = Vec::with_capacity(module.symbols.len());
        for name in &module.symbols {
            let id = self.symbol(name);
            symbols.push(id);
            let private = module
                .functions
                .iter()
                .position(|f| f.is_static && f.name == *name);
            functions.push(match private {
                // A STATIC function gets a symbol no source name can match.
                Some(func) => {
                    let id = self.symbol(&format!("{unit}\u{1}{name}"));
                    self.symbols[id as usize].name = Rc::from(name.as_str());
                    self.symbols[id as usize].target = Target::Function {
                        unit,
                        func: func as u32,
                    };
                    id
                }
                None => id,
            });
        }
        self.units.push(Unit {
            prepared: vec![None; module.functions.len()],
            module: Rc::new(module),
            symbols,
            functions,
            statics,
            is_macro: false,
        });
        self.link_globals(unit);
        unit
    }

    /// Connects the GLOBAL variables of a unit with those of the others.
    fn link_globals(&mut self, unit: u32) {
        let module = Rc::clone(&self.units[unit as usize].module);
        let statics = self.units[unit as usize].statics;
        for (slot, name) in &module.globals {
            let cell = match self.globals.get(name) {
                Some(cell) => *cell,
                None => {
                    let cell = self.heap.new_cell(Value::Nil);
                    self.globals.insert(name.clone(), cell);
                    cell
                }
            };
            self.statics[statics + *slot as usize] = Value::Ref(cell);
        }
    }

    /// The function that starts the program: the one set by
    /// [`Vm::set_entry`], else a public MAIN() of the first module that has
    /// one, else the first function (as in xHarbour, where a class function
    /// may come first).
    fn entry(&self) -> Result<(u32, u32), String> {
        let find = |unit: u32, name: &str| {
            let functions = &self.module(unit).functions;
            let index = functions
                .iter()
                .position(|f| f.name == name && !f.is_static)?;
            Some((unit, index as u32))
        };
        match &self.entry {
            Some(name) => (0..=self.modules)
                .find_map(|unit| find(unit, name))
                .ok_or_else(|| format!("error: no function {name} to start the program with\n")),
            None => Ok((0..=self.modules)
                .find_map(|unit| find(unit, "MAIN"))
                .or_else(|| {
                    let functions = &self.module(0).functions;
                    let first = functions.iter().position(|f| f.phase == Phase::Call)?;
                    Some((0, first as u32))
                })
                .unwrap_or((0, 0))),
        }
    }

    fn module(&self, unit: u32) -> &Module {
        &self.units[unit as usize].module
    }

    /// The INIT or EXIT procedures of the program in source order, module
    /// by module (xHarbour).
    fn phase_functions(&self, phase: Phase) -> Vec<(u32, u32)> {
        (0..=self.modules)
            .flat_map(|unit| {
                let functions = self.module(unit).functions.iter().enumerate();
                functions
                    .filter(|(_, f)| f.phase == phase)
                    .map(move |(index, _)| (unit, index as u32))
            })
            .collect()
    }

    /// Runs the EXIT procedures after the program ended with `result`.
    /// QUIT in one of them leaves out the others.
    fn run_exit_procedures(
        &mut self,
        result: Result<Value, Unwind>,
        out: &mut dyn Write,
    ) -> Result<Value, Unwind> {
        let mut functions = self.phase_functions(Phase::Exit);
        functions.extend(self.take_loaded_exits());
        if functions.is_empty() || matches!(result, Err(Unwind::Fatal(_))) {
            return result;
        }
        // After QUIT its PRIVATE variables are still there, as in xHarbour.
        self.frames.clear();
        self.stack.clear();
        self.pending.clear();
        if !self.handlers.is_empty() {
            self.pop_handlers(0);
        }
        self.enums.clear();
        for (unit, func) in functions {
            self.call_function(unit, func, 0, out)?;
        }
        result
    }

    /// Initializes the statics, runs the INIT procedures, the entry function
    /// (MAIN, else the first one) and the EXIT procedures.
    pub fn run(&mut self, out: &mut dyn Write) -> Exit {
        self.stack.clear();
        self.frames.clear();
        if self.stack_size > 0 {
            self.set_stack_end(self.stack_size);
        }
        self.public_getlist();
        let result = (|| {
            for unit in self.libraries.clone() {
                if let Some(init) = self.module(unit).init {
                    self.call_function(unit, init, 0, out)?;
                }
            }
            if let Some(init) = self.module(0).init {
                self.call_function(0, init, 0, out)?;
            }
            self.keep_thread_statics();
            self.start_error_system(out)?;
            let (unit, entry) = self.entry().map_err(Unwind::Fatal)?;
            // The command line gives its parameters, without `//` switches.
            let parameters: Vec<Value> = self
                .settings
                .program
                .parameters()
                .map(|arg| Value::string(name_bytes(arg, self.settings.codepage)))
                .collect();
            let argc = parameters.len();
            for (unit, init) in self.phase_functions(Phase::Init) {
                self.stack.extend(parameters.iter().cloned());
                self.call_function(unit, init, argc, out)?;
            }
            self.stack.extend(parameters);
            self.call_function(unit, entry, argc, out)
        })();
        self.end_threads(out);
        let result = match self.threads.fatal.take() {
            Some(message) => Err(Unwind::Fatal(message)),
            None => self.run_exit_procedures(result, out),
        };
        // An EXIT procedure may have started some.
        self.end_threads(out);
        if matches!(result, Ok(_) | Err(Unwind::Quit(_) | Unwind::Break(_))) {
            self.destroy_all(out);
        }
        self.close_ole();
        self.close_databases();
        self.close_detached();
        self.gt.exit(out);
        match result {
            // BREAK outside of any SEQUENCE ends the program quietly.
            Ok(_) | Err(Unwind::Break(_)) | Err(Unwind::Probe(_)) => Exit {
                code: self.error_level,
                message: None,
                failed: self.failed,
            },
            Err(Unwind::Quit(code)) => Exit {
                code,
                message: None,
                failed: self.failed,
            },
            Err(Unwind::Fatal(message)) => Exit {
                code: 1,
                message: Some(message),
                failed: true,
            },
        }
    }

    /// Runs a function with `argc` arguments on the stack to completion.
    fn call_function(
        &mut self,
        unit: u32,
        func: u32,
        argc: usize,
        out: &mut dyn Write,
    ) -> Result<Value, Unwind> {
        let stop = self.frames.len();
        self.enter(unit, func, argc)?;
        self.execute(out, stop)
    }

    /// The levels of the call stack, innermost first, as `ProcName()`
    /// counts them.
    fn call_stack(&self) -> Vec<TraceEntry> {
        let mut levels = Vec::new();
        for frame in self.frames.iter().rev() {
            if !frame.hidden {
                let function = &self.module(frame.unit).functions[frame.func as usize];
                levels.push(TraceEntry {
                    procedure: frame.name.as_deref().unwrap_or(&function.name).to_string(),
                    line: frame.line,
                    module: self.module(frame.unit).source_name.clone(),
                });
            }
            if let Some(native) = &frame.via {
                levels.push(TraceEntry {
                    procedure: native.to_string(),
                    line: 0,
                    module: String::new(),
                });
            }
        }
        levels
    }

    /// One level of [`Vm::call_stack`]: its frame, or the name of a native
    /// function.
    fn level(&self, mut level: usize) -> Option<TraceEntry> {
        for frame in self.frames.iter().rev() {
            for (shown, native) in [(!frame.hidden, None), (frame.via.is_some(), frame.via.as_ref())] {
                if !shown {
                    continue;
                }
                if level > 0 {
                    level -= 1;
                    continue;
                }
                return Some(match native {
                    Some(native) => TraceEntry {
                        procedure: native.to_string(),
                        line: 0,
                        module: String::new(),
                    },
                    None => {
                        let module = self.module(frame.unit);
                        let name = &module.functions[frame.func as usize].name;
                        TraceEntry {
                            procedure: frame.name.as_deref().unwrap_or(name).to_string(),
                            line: frame.line,
                            module: module.source_name.clone(),
                        }
                    }
                });
            }
        }
        None
    }

    /// The text of an unrecoverable error with the call stack, as
    /// `hb_errInternal()` and `hb_stackDispCall()` print it.
    fn fatal(&self, text: &str) -> Unwind {
        let mut message = format!("{EOL}{text}{EOL}");
        let levels = self.call_stack();
        for level in levels.iter().take(SHOWN_LEVELS) {
            message.push_str(&format!(
                "Called from {}({}){EOL}",
                level.procedure, level.line
            ));
        }
        if levels.len() > SHOWN_LEVELS {
            message.push_str(&format!("... and {} more{EOL}", levels.len() - SHOWN_LEVELS));
        }
        Unwind::Fatal(message)
    }

    /// `hb_errInternal()` with one of the standard internal errors
    /// (`source/lang/msgen.c`).
    fn internal_error(&self, code: u32) -> Unwind {
        let text = match code {
            9001 => "Error recovery failure",
            9002 => "No ERRORBLOCK() for error",
            9100 => "Restore failed",
            _ => "Too many recursive error handler calls",
        };
        self.fatal(&format!("Unrecoverable error {code}: {text}"))
    }

    /// Opens a frame for function `func` whose `argc` arguments are on the
    /// stack. Runaway recursion raises an error at the first instruction of
    /// the function; when its report goes too deep as well, the program
    /// ends.
    fn enter(&mut self, unit: u32, func: u32, argc: usize) -> Result<(), Unwind> {
        let (depth, address) = (self.frames.len(), stack_address());
        if depth < MAX_CALL_DEPTH && address >= self.stack_end.soft {
            self.overflowing = false;
        } else if depth >= MAX_CALL_DEPTH + REPORT_DEPTH || address < self.stack_end.hard {
            return Err(self.fatal("Unrecoverable error: call stack overflow"));
        } else if !self.overflowing {
            self.overflowing = true;
            self.overflow = true;
        }
        let function = &self.units[unit as usize].module.functions[func as usize];
        let base = self.stack.len() - argc;
        let params = usize::from(function.param_count);
        let slots = usize::from(function.slot_count);
        let line = function.line;
        let extra = if argc > params {
            self.stack.split_off(base + params)
        } else {
            Vec::new()
        };
        self.stack.resize(base + slots, Value::Nil);
        self.frames.push(Frame {
            unit,
            func,
            pc: 0,
            base,
            line,
            argc,
            extra,
            privates_base: self.privates.len(),
            via: None,
            name: None,
            hidden: false,
            this: Value::Nil,
            message: None,
            block: None,
        });
        Ok(())
    }

    /// Opens a frame for a compiled codeblock: its capture slots refer to
    /// the cells the block shares.
    fn enter_block(
        &mut self,
        block: &Block,
        unit: u32,
        func: u32,
        argc: usize,
        via: Option<Rc<str>>,
    ) -> Result<(), Unwind> {
        self.enter(unit, func, argc)?;
        let module = Rc::clone(&self.units[unit as usize].module);
        let frame = self.frames.last_mut().expect("frame");
        frame.via = via;
        frame.block = Some((block.self_class, block.maker));
        if let Some((name, line)) = &block.owner {
            frame.name = Some(name.clone());
            frame.line = *line;
        } else if let Some(class) = &block.class {
            frame.name = Some(Rc::from(format!("(b){class}")));
        }
        let slots = &module.functions[func as usize].captures;
        for (slot, cell) in slots.iter().zip(&block.captures) {
            self.stack[frame.base + usize::from(*slot)] = Value::Ref(*cell);
        }
        Ok(())
    }

    /// Evaluates a codeblock and returns its value. The arguments stay
    /// rooted on the stack while it runs. `via` is the native function
    /// that evaluates it, shown as a level of the call stack.
    fn call_block(
        &mut self,
        via: Option<Rc<str>>,
        block: BlockRef,
        args: &[Value],
        out: &mut dyn Write,
    ) -> Result<Value, Unwind> {
        let block = self.heap.block(block).clone();
        match block.code {
            BlockCode::Compiled { unit, func } => {
                let stop = self.frames.len();
                self.stack.extend_from_slice(args);
                self.enter_block(&block, unit, func, args.len(), via)?;
                self.execute(out, stop)
            }
            BlockCode::Native(n) => self.native_block(n, &block.captures, via, args, out),
        }
    }

    /// Codeblocks implemented by the VM.
    fn native_block(
        &mut self,
        n: u32,
        captures: &[CellRef],
        via: Option<Rc<str>>,
        args: &[Value],
        out: &mut dyn Write,
    ) -> Result<Value, Unwind> {
        let arg = args.first().cloned().unwrap_or(Value::Nil);
        match n {
            DEF_ERROR_BLOCK => self.def_error(arg, via, out),
            term::KEYBOARD_BLOCK => match self.term_block(captures, out) {
                Ok(value) => Ok(value),
                Err(Fault::Unwind(unwind)) => Err(unwind),
                // __Keyboard() raises no errors.
                Err(Fault::Error(..)) => Ok(Value::Nil),
            },
            debug::ERROR_BLOCK => Err(self.debug_error(&arg)),
            _ => Err(Unwind::Break(arg)),
        }
    }

    /// Collects garbage when enough has been allocated. Only called
    /// between instructions, when the roots hold every live value.
    fn maybe_collect(&mut self) {
        if self.ole.due() {
            self.heap.force_collect();
        }
        if self.heap.should_collect() && self.ole.building == 0 {
            let start = std::time::Instant::now();
            let pending = self.pending.iter().filter_map(|p| match &p.action {
                Action::Break(v) | Action::Return(v) => Some(v),
                Action::Continue | Action::Quit(_) => None,
            });
            let threads = self.threads.values();
            let saved = self.handlers.iter().filter_map(|h| match &h.kind {
                HandlerKind::Seq {
                    saved_block: Some(v),
                    ..
                } => Some(v),
                _ => None,
            });
            let area_values = self.areas.values();
            let roots = self
                .stack
                .iter()
                .chain(self.statics.iter())
                .chain(self.frames.iter().flat_map(|f| f.extra.iter().chain([&f.this])))
                .chain([
                    &self.error_block,
                    &self.default_error_block,
                    &self.break_block,
                    &self.ret,
                ])
                .chain(self.debug.values())
                .chain(pending)
                .chain(saved)
                .chain(self.enums.iter().flat_map(|e| e.values()))
                .chain(area_values.iter())
                .chain(self.term.values())
                .chain(self.classes.values())
                .chain(threads.iter());
            let cells = self.symbols.iter().flat_map(|s| s.memvar.iter().copied());
            let finalize: Vec<Value> = self.finalize.iter().map(|o| Value::Object(*o)).collect();
            let destructors = self.classes.destructors();
            let doomed = self.heap.collect_finalizing(
                roots.chain(finalize.iter()),
                cells,
                |instance| match instance.class {
                    rharbour_runtime::error::Class::User(h) => {
                        destructors.get(usize::from(h)).copied().unwrap_or(false)
                    }
                    _ => false,
                },
            );
            self.finalize.extend(doomed);
            self.ole.collected(start.elapsed());
        }
    }

    fn pop(&mut self) -> Value {
        self.stack
            .pop()
            .expect("verified bytecode keeps the stack balanced")
    }

    fn pop2(&mut self) -> (Value, Value) {
        let right = self.pop();
        let left = self.pop();
        (left, right)
    }

    /// Stores into the variable passed by reference as argument `index` of
    /// the running function of the VM; nothing without `@`.
    fn set_ref_arg(&mut self, index: usize, value: Value) {
        let (start, count) = self.db_args;
        if index < count {
            if let Some(Value::Ref(cell)) = self.stack.get(start + index) {
                self.heap.set_cell(*cell, value);
            }
        }
    }

    /// The arguments of the running function of the VM with the references
    /// of variables.
    fn raw_args(&self) -> Vec<Value> {
        let (start, count) = self.db_args;
        self.stack.get(start..start + count).unwrap_or(&[]).to_vec()
    }

    fn read(&self, value: &Value) -> Value {
        self.heap.deref(value)
    }

    /// Stores into a variable that may be shared through a cell.
    fn write(heap: &mut Heap, slot: &mut Value, value: Value) {
        match slot {
            Value::Ref(cell) => heap.set_cell(*cell, value),
            other => *other = value,
        }
    }

    /// Turns a variable into a shared cell (once) and returns the reference.
    fn share(heap: &mut Heap, slot: &mut Value) -> Value {
        if let Value::Ref(cell) = slot {
            return Value::Ref(*cell);
        }
        let cell = heap.new_cell(std::mem::replace(slot, Value::Nil));
        *slot = Value::Ref(cell);
        Value::Ref(cell)
    }

    fn memvar_cell(&self, symbol: u32) -> Result<CellRef, RtError> {
        match self.symbols[symbol as usize].memvar.last() {
            Some(cell) => Ok(*cell),
            // hb_memvarGetValue(): the error can be retried.
            None => Err(RtError::base(
                gen::NOVAR,
                1003,
                self.symbols[symbol as usize].name.to_string(),
                &[],
            )
            .with_flags(rharbour_runtime::error::flags::CAN_RETRY)),
        }
    }

    fn push_private(&mut self, symbol: u32, cell: CellRef) {
        self.name_memvar(symbol).push(cell);
        self.privates.push(symbol);
    }

    fn release_privates(&mut self, base: usize) {
        while self.privates.len() > base {
            let symbol = self.privates.pop().expect("private");
            self.symbols[symbol as usize].memvar.pop();
        }
    }

    /// Stores into a memvar; an undeclared one becomes a PRIVATE variable
    /// (`hb_memvarSetValue()`).
    fn store_memvar(&mut self, symbol: u32, value: Value) {
        match self.symbols[symbol as usize].memvar.last() {
            Some(cell) => self.heap.set_cell(*cell, value),
            None => {
                let cell = self.heap.new_cell(value);
                self.push_private(symbol, cell);
                self.maybe_collect();
            }
        }
    }

    /// `PUBLIC GetList := {}` of every program (`source/vm/harbinit.prg`),
    /// so that `@ ... GET` works without a declaration.
    fn public_getlist(&mut self) {
        let symbol = self.symbol("GETLIST");
        if self.symbols[symbol as usize].memvar.is_empty() {
            let list = self.heap.array(Vec::new());
            let cell = self.heap.new_cell(list);
            self.name_memvar(symbol).push(cell);
        }
    }

    /// Calls the program's own `ErrorSys()`, which sets its error block,
    /// before the main function (`ClipInit()` of `source/vm/harbinit.prg`).
    /// The debugger does not see it: the program starts at its own first
    /// line.
    fn start_error_system(&mut self, out: &mut dyn Write) -> Result<(), Unwind> {
        let symbol = self.symbol("ERRORSYS") as usize;
        let Target::Function { unit, func } = self.symbols[symbol].target else {
            return Ok(());
        };
        // No other thread may run without the debugger.
        let hold = self.debug.is_active().then(rharbour_runtime::threads::Hold::new);
        let debugger = self.debug.debugger.take();
        let result = self.call_function(unit, func, 0, out);
        self.debug.debugger = debugger;
        drop(hold);
        result.map(|_| ())
    }

    /// PRIVATE or PUBLIC variable creation.
    fn declare_memvar(&mut self, symbol: u32, public: bool) {
        if public {
            if self.symbols[symbol as usize].memvar.is_empty() {
                // A new PUBLIC is .F.; HARBOUR and CLIPPER are .T.
                let name = &self.symbols[symbol as usize].name;
                let value = Value::Logical(matches!(&**name, "HARBOUR" | "CLIPPER"));
                let cell = self.heap.new_cell(value);
                self.name_memvar(symbol).push(cell);
                self.maybe_collect();
            }
        } else {
            let cell = self.heap.new_cell(Value::Nil);
            self.push_private(symbol, cell);
            self.maybe_collect();
        }
    }

    /// The innermost frame that is a level of the call stack.
    fn visible_frame(&self) -> Option<&Frame> {
        let index = self.frames.iter().rposition(|f| !f.hidden)?;
        // An expression of the debugger belongs to the function it is
        // evaluated in, which may be any level of the call stack.
        self.frames.get(self.debug.redirect(index))
    }

    /// Argument `index` of the current function, by reference if it was
    /// passed so.
    fn raw_param(&self, index: usize) -> Value {
        let Some(frame) = self.visible_frame() else {
            return Value::Nil;
        };
        let function = &self.module(frame.unit).functions[frame.func as usize];
        let params = usize::from(function.param_count);
        if index < params {
            self.stack[frame.base + index].clone()
        } else {
            frame
                .extra
                .get(index - params)
                .cloned()
                .unwrap_or(Value::Nil)
        }
    }

    /// Runs until the frame count drops to `stop`; returns the value of
    /// the function that returned last. Errors are launched here; a BREAK
    /// is handled here when its handler belongs to these frames.
    fn execute(&mut self, out: &mut dyn Write, stop: usize) -> Result<Value, Unwind> {
        loop {
            // Now and then the keyboard is read so that Alt+C can end the
            // program, and the other threads get their turn.
            self.polls = self.polls.wrapping_sub(1);
            if self.polls == 0 {
                if let Some(unwind) = self.poll(out) {
                    self.unwind(unwind, stop)?;
                    continue;
                }
            }
            if !self.finalize.is_empty() {
                if let Err(unwind) = self.run_destructors(out) {
                    self.unwind(unwind, stop)?;
                    continue;
                }
            }
            if self.overflow {
                self.overflow = false;
                let error = RtError::base(gen::LIMIT, 1900, "", &[]).with_description("Call stack overflow");
                let unwind = match self.launch_error(error, None, out) {
                    Ok(_) => self.internal_error(9001),
                    Err(unwind) => unwind,
                };
                self.unwind(unwind, stop)?;
                continue;
            }
            match self.run_fast(stop) {
                Ok(None) => {}
                Ok(Some(result)) => return Ok(result),
                Err(unwind) => {
                    self.unwind(unwind, stop)?;
                    continue;
                }
            }
            if self.overflow {
                continue;
            }
            if self.hrb.has_lost() {
                if let Err(unwind) = self.unload_lost_modules(out) {
                    self.unwind(unwind, stop)?;
                    continue;
                }
            }
            let frame = self.frames.last().expect("a frame is active");
            let (unit, func, pc) = (frame.unit, frame.func, frame.pc);
            let module = Rc::clone(&self.units[unit as usize].module);
            let op = &module.functions[func as usize].code[pc];
            let height = self.stack.len();
            self.frames.last_mut().expect("frame").pc = pc + 1;
            let fault = match self.step(op, unit, stop, out) {
                Ok(None) => continue,
                Ok(Some(result)) => return Ok(result),
                Err(fault) => fault,
            };
            let unwind = match fault {
                Fault::Unwind(unwind) => unwind,
                Fault::Error(mut error, level) => {
                    let (pops, pushes) = op.stack_effect();
                    let fixed = error.result.take();
                    match self.launch_error(*error, level, out) {
                        Ok(launch::Outcome::Retry) if self.stack.len() == height => {
                            self.frames.last_mut().expect("frame").pc = pc;
                            continue;
                        }
                        Ok(outcome) => {
                            let value = match (outcome, fixed) {
                                (_, Some(value)) => *value,
                                (launch::Outcome::Substitute(value), None) => value,
                                _ => Value::Nil,
                            };
                            self.stack.truncate(height - pops as usize);
                            for _ in 0..pushes {
                                self.stack.push(value.clone());
                            }
                            continue;
                        }
                        Err(unwind) => unwind,
                    }
                }
            };
            self.unwind(unwind, stop)?;
        }
    }

    /// Continues at the handler of a BREAK when it belongs to the frames
    /// of this `execute`; otherwise passes the unwinding on.
    fn unwind(&mut self, unwind: Unwind, stop: usize) -> Result<(), Unwind> {
        let value = match unwind {
            Unwind::Break(value) => value,
            Unwind::Quit(code) => return self.unwind_quit(code, stop),
            other => return Err(other),
        };
        let catches = |h: &Handler| !matches!(h.kind, HandlerKind::Sync { .. });
        let Some(index) = self.handlers.iter().rposition(catches) else {
            return Err(Unwind::Break(value));
        };
        let handler = &self.handlers[index];
        if handler.depth <= stop {
            return Err(Unwind::Break(value));
        }
        // BREAK does not leave an ALWAYS section that runs after QUIT.
        let quit = self.pending.iter().find_map(|p| match p.action {
            Action::Quit(code) if p.handlers > index => Some(code),
            _ => None,
        });
        if let Some(code) = quit {
            return self.unwind_quit(code, stop);
        }
        let (depth, height) = (handler.depth, handler.stack);
        self.drop_frames(depth);
        self.stack.truncate(height);
        let kind = self.pop_handlers(index);
        let frame = self.frames.last_mut().expect("frame");
        match kind {
            HandlerKind::Seq { recover, .. } => {
                frame.pc = recover;
                self.stack.push(value);
            }
            HandlerKind::Guard { finally, .. } => {
                frame.pc = finally;
                self.pending.push(Pending {
                    depth: self.frames.len(),
                    handlers: index,
                    action: Action::Break(value),
                });
            }
            HandlerKind::Sync { .. } => unreachable!("not a handler of BREAK"),
        }
        Ok(())
    }

    /// QUIT runs the ALWAYS sections of the frames of this `execute`
    /// before it goes on (Harbour).
    fn unwind_quit(&mut self, code: i32, stop: usize) -> Result<(), Unwind> {
        let index = self
            .handlers
            .iter()
            .rposition(|h| h.depth > stop && matches!(h.kind, HandlerKind::Guard { always: true, .. }));
        let Some(index) = index else {
            return Err(Unwind::Quit(code));
        };
        let (depth, height) = (self.handlers[index].depth, self.handlers[index].stack);
        self.drop_frames(depth);
        self.stack.truncate(height);
        if let HandlerKind::Guard { finally, .. } = self.pop_handlers(index) {
            self.frames.last_mut().expect("frame").pc = finally;
        }
        self.pending.push(Pending {
            depth: self.frames.len(),
            handlers: index,
            action: Action::Quit(code),
        });
        Ok(())
    }

    /// Removes the frames above `depth`, releasing their PRIVATE variables.
    fn drop_frames(&mut self, depth: usize) {
        if self.frames.len() > depth {
            let base = self.frames[depth].privates_base;
            self.frames.truncate(depth);
            self.release_privates(base);
        }
    }

    /// Removes the handlers from `index` up, restoring the error blocks
    /// of TRY sections, and the FINALLY actions started after them;
    /// returns the kind of the handler at `index`.
    fn pop_handlers(&mut self, index: usize) -> HandlerKind {
        self.pending.retain(|p| p.handlers <= index);
        let mut last = None;
        while self.handlers.len() > index {
            let handler = self.handlers.pop().expect("handler");
            if let HandlerKind::Seq {
                saved_block: Some(block),
                ..
            } = &handler.kind
            {
                self.error_block = block.clone();
            }
            if let HandlerKind::Sync { lock, .. } = &handler.kind {
                self.release_mutex(lock);
            }
            last = Some(handler.kind);
        }
        last.expect("a handler at the index")
    }

    /// RETURN: runs the FINALLY sections of the frame first.
    fn do_return(&mut self, value: Value, stop: usize) -> Option<Value> {
        let depth = self.frames.len();
        let guard = self
            .handlers
            .iter()
            .rposition(|h| h.depth == depth && matches!(h.kind, HandlerKind::Guard { .. }));
        if let Some(index) = guard {
            let height = self.handlers[index].stack;
            self.stack.truncate(height);
            if let HandlerKind::Guard { finally, .. } = self.pop_handlers(index) {
                self.frames.last_mut().expect("frame").pc = finally;
            }
            self.pending.push(Pending {
                depth: self.frames.len(),
                handlers: index,
                action: Action::Return(value),
            });
            return None;
        }
        // FINALLY actions of the frame (a RETURN inside FINALLY); those of
        // the callers wait for the end of their sections.
        self.pending.retain(|p| p.depth < depth);
        if let Some(index) = self.handlers.iter().position(|h| h.depth >= depth) {
            self.pop_handlers(index);
        }
        let frame = self.frames.pop().expect("frame");
        self.stack.truncate(frame.base);
        self.release_privates(frame.privates_base);
        self.set_ret(&value);
        if self.frames.len() == stop {
            return Some(value);
        }
        self.stack.push(value);
        None
    }

    /// Whether the active frame throws away the value of the call it is
    /// making or has just made: a call made as a statement (HB_P_DO).
    fn call_is_statement(&self) -> bool {
        self.frames.last().is_some_and(|frame| {
            let code = &self.units[frame.unit as usize].module.functions[frame.func as usize].code;
            matches!(code.get(frame.pc), Some(Op::Pop))
        })
    }

    /// Before a call whose value is used, the register is cleared
    /// (HB_P_FUNCTION).
    fn clear_ret(&mut self) {
        if !self.call_is_statement() {
            self.ret = Value::Nil;
        }
    }

    /// Keeps a returned value in the register when the caller makes the
    /// call as a statement; otherwise the value moves to the stack and the
    /// register is left NIL.
    fn set_ret(&mut self, value: &Value) {
        self.ret = if self.call_is_statement() {
            value.clone()
        } else {
            Value::Nil
        };
    }

    /// After a call op: when no frame was entered (a function of the
    /// runtime), its result is on the stack already.
    fn builtin_ret(&mut self, depth: usize) {
        if self.frames.len() == depth && self.call_is_statement() {
            if let Some(value) = self.stack.last() {
                self.ret = value.clone();
            }
        }
    }

    /// Executes one instruction. `Some` is the result of the function
    /// that returned to `stop`.
    fn step(
        &mut self,
        op: &Op,
        unit: u32,
        stop: usize,
        out: &mut dyn Write,
    ) -> Result<Option<Value>, Fault> {
        let base = self.frames.last().expect("frame").base;
        let global = |vm: &Self, symbol: &u32| vm.units[unit as usize].symbols[*symbol as usize];
        let callee = |vm: &Self, symbol: &u32| vm.units[unit as usize].functions[*symbol as usize];
        match op {
            Op::PushNil => self.stack.push(Value::Nil),
            Op::PushReturn => self.stack.push(self.ret.clone()),
            Op::PushLogical(v) => self.stack.push(Value::Logical(*v)),
            Op::PushInt(v) => self.stack.push(Value::int_const(*v)),
            Op::PushDate(v) => self.stack.push(Value::Date(*v)),
            Op::PushDouble {
                value,
                width,
                decimals,
            } => self.stack.push(Value::Double {
                value: *value,
                width: *width,
                decimals: *decimals,
            }),
            Op::PushString(i) => {
                let text = Value::string(&self.module(unit).strings[*i as usize]);
                self.stack.push(text);
            }
            Op::LoadLocal(slot) => {
                let value = self.read(&self.stack[base + usize::from(*slot)]);
                self.stack.push(value);
            }
            Op::StoreLocal(slot) => {
                let value = self.pop();
                Self::write(
                    &mut self.heap,
                    &mut self.stack[base + usize::from(*slot)],
                    value,
                );
            }
            Op::RefLocal(slot) => {
                let r = Self::share(&mut self.heap, &mut self.stack[base + usize::from(*slot)]);
                self.stack.push(r);
                self.maybe_collect();
            }
            Op::LoadStatic(i) => {
                let i = self.units[unit as usize].statics + *i as usize;
                let value = self.read(&self.statics[i]);
                self.stack.push(value);
            }
            Op::StoreStatic(i) => {
                let i = self.units[unit as usize].statics + *i as usize;
                let value = self.pop();
                Self::write(&mut self.heap, &mut self.statics[i], value);
            }
            Op::RefStatic(i) => {
                let i = self.units[unit as usize].statics + *i as usize;
                let r = Self::share(&mut self.heap, &mut self.statics[i]);
                self.stack.push(r);
                self.maybe_collect();
            }
            Op::LoadMemvar(symbol) => {
                let cell = self.memvar_cell(global(self, symbol))?;
                self.stack.push(self.heap.cell(cell).clone());
            }
            Op::StoreMemvar(symbol) => {
                let value = self.pop();
                self.store_memvar(global(self, symbol), value);
            }
            Op::RefMemvar(symbol) => {
                let cell = self.memvar_cell(global(self, symbol))?;
                self.stack.push(Value::Ref(cell));
            }
            Op::MemvarPrivate(symbol) => self.declare_memvar(global(self, symbol), false),
            Op::MemvarPublic(symbol) => self.declare_memvar(global(self, symbol), true),
            Op::MemvarParam { symbol, index } => {
                let cell = match self.raw_param(usize::from(*index)) {
                    Value::Ref(cell) => cell,
                    value => self.heap.new_cell(value),
                };
                self.push_private(global(self, symbol), cell);
                self.maybe_collect();
            }
            Op::MakeBlock { func, captures } => {
                let cells = captures
                    .iter()
                    .map(|slot| {
                        let slot = &mut self.stack[base + usize::from(*slot)];
                        match Self::share(&mut self.heap, slot) {
                            Value::Ref(cell) => cell,
                            _ => unreachable!("share returns a reference"),
                        }
                    })
                    .collect();
                // A block made by a macro shows as a block of the
                // function that ran the macro.
                let owner = self.units[unit as usize].is_macro.then(|| {
                    let level = self.level(0);
                    let (name, line) = level.map_or((String::new(), 0), |l| {
                        let name = l.procedure.trim_start_matches("(b)").to_string();
                        (name, l.line)
                    });
                    (Rc::from(format!("(b){name}")), line)
                });
                // A block made by a method shows as a block of the method.
                let class = self
                    .frames
                    .last()
                    .filter(|f| f.message.is_some())
                    .and_then(|f| f.name.clone());
                let maker = self.frames.last().map(|f| (f.unit, f.func));
                let self_class = self.frames.last().map_or(0, |f| self.class_handle(&f.this));
                let block = self.heap.new_block(Block {
                    code: BlockCode::Compiled { unit, func: *func },
                    captures: cells,
                    owner,
                    class,
                    self_class,
                    maker,
                });
                self.stack.push(Value::Block(block));
                self.maybe_collect();
            }
            Op::Dup => {
                let value = self.stack.last().expect("verified").clone();
                self.stack.push(value);
            }
            Op::Dup2 => {
                let len = self.stack.len();
                self.stack.extend_from_within(len - 2..);
            }
            Op::ArrayNew(n) => {
                let start = self.stack.len() - *n as usize;
                let items = self.stack.split_off(start);
                let array = self.heap.array(items);
                self.stack.push(array);
                self.maybe_collect();
            }
            Op::PushParams { by_ref } => {
                let extra = &self.frames.last().expect("frame").extra;
                let items = if *by_ref {
                    extra.clone()
                } else {
                    extra.iter().map(|v| self.read(v)).collect()
                };
                let array = self.heap.array(items);
                self.stack.push(array);
                self.maybe_collect();
            }
            Op::ListAdd => {
                let value = self.pop();
                if let Some(Value::Array(list)) = self.stack.last() {
                    self.heap.items_mut(*list).push(value);
                }
            }
            Op::ListJoin => {
                let value = self.pop();
                let items = self.list_items(value);
                if let Some(Value::Array(list)) = self.stack.last() {
                    self.heap.items_mut(*list).extend(items);
                }
            }
            Op::MacroList => self.macro_push(MacroKind::List)?,
            Op::CallList(symbol) => {
                let symbol = callee(self, symbol);
                self.with_list(out, |vm, argc, out| vm.call(symbol, argc, out))?;
            }
            Op::SendList(symbol) => {
                let symbol = global(self, symbol);
                self.with_list(out, |vm, argc, out| vm.send(symbol, argc, out))?;
            }
            Op::MacroCallList => {
                self.with_list(out, |vm, argc, out| vm.macro_call(argc, out))?;
            }
            Op::IndexList => {
                let list = self.pop();
                let mut items = self.list_items(list);
                let last = items.pop().unwrap_or(Value::Nil);
                let mut base = self.pop();
                for index in items {
                    base = if self.overloads(&base, "__OPARRAYINDEX") {
                        self.send_message(base, "__OPARRAYINDEX", &[index], out)?
                    } else {
                        ops::hash_default(&mut self.heap, &base, &index);
                        ops::index(&self.heap, &base, &index)?
                    };
                }
                self.stack.push(base);
                self.stack.push(last);
            }
            Op::Index => {
                if self.operator_call(2, "__OPARRAYINDEX", out)? {
                    return Ok(None);
                }
                let (base, index) = self.pop2();
                ops::hash_default(&mut self.heap, &base, &index);
                let value = ops::index(&self.heap, &base, &index)?;
                self.stack.push(value);
            }
            Op::IndexStore => {
                let (base, index) = self.pop2();
                let value = self.pop();
                if self.overloads(&base, "__OPARRAYINDEX") {
                    self.send_message(base, "__OPARRAYINDEX", &[index, value], out)?;
                    return Ok(None);
                }
                ops::index_store(&mut self.heap, &base, &index, value)?;
            }
            Op::IndexStoreKeep => {
                let value = self.pop();
                let (base, index) = self.pop2();
                if self.overloads(&base, "__OPARRAYINDEX") {
                    self.send_message(base, "__OPARRAYINDEX", &[index, value.clone()], out)?;
                    self.stack.push(value);
                    return Ok(None);
                }
                ops::index_store(&mut self.heap, &base, &index, value.clone())?;
                self.stack.push(value);
            }
            Op::Pop => {
                self.pop();
            }
            Op::Negate => {
                let value = self.pop();
                self.stack.push(ops::negate(&value)?);
            }
            Op::IncDec(increment) => {
                if self.operator_call(1, if *increment { "__OPINC" } else { "__OPDEC" }, out)? {
                    return Ok(None);
                }
                let value = self.pop();
                self.stack.push(ops::inc_dec(&value, *increment)?);
            }
            Op::Not => {
                if self.operator_call(1, "__OPNOT", out)? {
                    return Ok(None);
                }
                let value = self.pop();
                self.stack.push(ops::not(&value)?);
            }
            Op::Add => {
                if self.operator_call(2, "__OPPLUS", out)? {
                    return Ok(None);
                }
                let (a, b) = self.pop2();
                let result = match ops::hash_binary(&mut self.heap, "+", &a, &b) {
                    Some(result) => result?,
                    None => ops::add(&a, &b)?,
                };
                self.stack.push(result);
                self.maybe_collect();
            }
            Op::Sub => {
                if self.operator_call(2, "__OPMINUS", out)? {
                    return Ok(None);
                }
                let (a, b) = self.pop2();
                let result = match ops::hash_binary(&mut self.heap, "-", &a, &b) {
                    Some(result) => result?,
                    None => ops::sub(&a, &b, &self.settings)?,
                };
                self.stack.push(result);
                self.maybe_collect();
            }
            Op::Mul => {
                if self.operator_call(2, "__OPMULT", out)? {
                    return Ok(None);
                }
                let (a, b) = self.pop2();
                self.stack.push(ops::mul(&a, &b, &self.settings)?);
            }
            Op::Div => {
                if self.operator_call(2, "__OPDIVIDE", out)? {
                    return Ok(None);
                }
                let (a, b) = self.pop2();
                self.stack.push(ops::div(&a, &b, &self.settings)?);
            }
            Op::Mod => {
                if self.operator_call(2, "__OPMOD", out)? {
                    return Ok(None);
                }
                let (a, b) = self.pop2();
                self.stack.push(ops::modulo(&a, &b, &self.settings)?);
            }
            Op::Pow => {
                if self.operator_call(2, "__OPPOWER", out)? {
                    return Ok(None);
                }
                let (a, b) = self.pop2();
                self.stack.push(ops::power(&a, &b, &self.settings)?);
            }
            Op::Equal | Op::ExactEqual => {
                let message = if matches!(op, Op::ExactEqual) { "__OPEXACTEQUAL" } else { "__OPEQUAL" };
                if self.operator_call(2, message, out)? {
                    return Ok(None);
                }
                let (a, b) = self.pop2();
                let result = ops::equal(&a, &b, matches!(op, Op::ExactEqual), &self.settings)?;
                self.stack.push(Value::Logical(result));
            }
            Op::NotEqual => {
                if self.operator_call(2, "__OPNOTEQUAL", out)? {
                    return Ok(None);
                }
                let (a, b) = self.pop2();
                let result = ops::not_equal(&a, &b, &self.settings)?;
                self.stack.push(Value::Logical(result));
            }
            Op::Less | Op::LessEqual | Op::Greater | Op::GreaterEqual => {
                let (symbol, message) = match op {
                    Op::Less => ("<", "__OPLESS"),
                    Op::LessEqual => ("<=", "__OPLESSEQUAL"),
                    Op::Greater => (">", "__OPGREATER"),
                    _ => (">=", "__OPGREATEREQUAL"),
                };
                if self.operator_call(2, message, out)? {
                    return Ok(None);
                }
                let (a, b) = self.pop2();
                let result = ops::compare(&a, &b, symbol, &self.settings)?;
                self.stack.push(Value::Logical(result));
            }
            Op::InString => {
                if self.operator_call(2, "__OPINSTRING", out)? {
                    return Ok(None);
                }
                // `x $ o`: the right operand may contain the left one.
                let right = self.read(self.stack.last().expect("verified"));
                if self.overloads(&right, "__OPCONTAINS") {
                    let (a, b) = self.pop2();
                    let result = self.send_message(b, "__OPCONTAINS", &[a], out)?;
                    self.stack.push(result);
                    return Ok(None);
                }
                let (a, b) = self.pop2();
                let result = match ops::hash_binary(&mut self.heap, "$", &a, &b) {
                    Some(result) => result?,
                    None => match b {
                        // `x $ aArray`: AScan() with exact comparison.
                        Value::Array(array) => {
                            Value::Logical(self.array_contains(array, &a, out)?)
                        }
                        _ => Value::Logical(ops::instring(&a, &b)?),
                    },
                };
                self.stack.push(result);
            }
            Op::BitAnd | Op::BitOr | Op::BitXor => {
                let (symbol, message) = match op {
                    Op::BitAnd => ("&", "__OPBITAND"),
                    Op::BitOr => ("|", "__OPBITOR"),
                    _ => ("^^", "__OPBITXOR"),
                };
                if self.operator_call(2, message, out)? {
                    return Ok(None);
                }
                let (a, b) = self.pop2();
                self.stack.push(ops::bit_operation(&a, &b, symbol)?);
            }
            Op::ShiftLeft | Op::ShiftRight => {
                let (symbol, message) = match op {
                    Op::ShiftLeft => ("<<", "__OPBITSHIFTL"),
                    _ => (">>", "__OPBITSHIFTR"),
                };
                if self.operator_call(2, message, out)? {
                    return Ok(None);
                }
                let (a, b) = self.pop2();
                self.stack.push(ops::bit_shift(&a, &b, symbol)?);
            }
            Op::ForTest => {
                let step = self.pop();
                let (counter, end) = self.pop2();
                self.stack
                    .push(Value::Logical(ops::for_test(&counter, &end, &step)?));
            }
            Op::SwitchCase(constant) => {
                let value = self.pop();
                self.stack.push(ops::switch_case(&value, *constant)?);
            }
            Op::Line(line) => {
                // Macro code has no lines of its own.
                if !self.units[unit as usize].is_macro {
                    self.frames.last_mut().expect("frame").line = *line;
                    if self.debug.is_active() {
                        self.debug_line(out)?;
                    }
                }
            }
            Op::Jump(target) => self.frames.last_mut().expect("frame").pc = *target as usize,
            Op::JumpFalse(target) => {
                let value = self.pop();
                if !ops::condition(&value)? {
                    self.frames.last_mut().expect("frame").pc = *target as usize;
                }
            }
            Op::PushFunc(symbol) => self.stack.push(Value::Func(callee(self, symbol))),
            Op::Call { symbol, argc } => {
                let symbol = callee(self, symbol);
                let depth = self.frames.len();
                self.clear_ret();
                self.call(symbol, usize::from(*argc), out)?;
                self.builtin_ret(depth);
            }
            Op::Send { symbol, argc } => {
                let symbol = global(self, symbol);
                let depth = self.frames.len();
                self.clear_ret();
                self.send(symbol, usize::from(*argc), out)?;
                self.builtin_ret(depth);
            }
            Op::SeqBegin { recover, is_try } => {
                // TRY sends errors straight to its CATCH.
                let saved_block = is_try.then(|| {
                    let block = self.break_block.clone();
                    std::mem::replace(&mut self.error_block, block)
                });
                self.handlers.push(Handler {
                    depth: self.frames.len(),
                    stack: self.stack.len(),
                    kind: HandlerKind::Seq {
                        recover: *recover as usize,
                        saved_block,
                    },
                });
            }
            Op::SeqEnd | Op::GuardEnd => {
                let index = self.handlers.len() - 1;
                self.pop_handlers(index);
                if matches!(op, Op::GuardEnd) {
                    self.pending.push(Pending {
                        depth: self.frames.len(),
                        handlers: index,
                        action: Action::Continue,
                    });
                }
            }
            Op::GuardBegin { finally, always } => self.handlers.push(Handler {
                depth: self.frames.len(),
                stack: self.stack.len(),
                kind: HandlerKind::Guard {
                    finally: *finally as usize,
                    always: *always,
                },
            }),
            Op::EndFinally => {
                let pending = self.pending.pop().expect("FINALLY has a pending action");
                match pending.action {
                    Action::Continue => {}
                    Action::Break(value) => return Err(Unwind::Break(value).into()),
                    Action::Return(value) => return Ok(self.do_return(value, stop)),
                    Action::Quit(code) => return Err(Unwind::Quit(code).into()),
                }
            }
            Op::MacroPush => self.macro_push(MacroKind::Value)?,
            Op::MacroPop => self.macro_pop(out)?,
            Op::MacroCall(argc) => {
                let depth = self.frames.len();
                self.clear_ret();
                self.macro_call(usize::from(*argc), out)?;
                self.builtin_ret(depth);
            }
            Op::MacroText => {
                let value = self.pop();
                let text = macros::macro_param(&value)?;
                let text = self.text_subst(&text);
                self.stack.push(Value::string(text));
            }
            Op::MacroDeclare { public } => {
                let value = self.pop();
                let text = macros::macro_param(&value)?;
                let text = self.text_subst(&text);
                let name = String::from_utf8_lossy(&text).trim().to_ascii_uppercase();
                let symbol = self.symbol(&name);
                self.declare_memvar(symbol, *public);
            }
            Op::LoadVar(symbol) => self.op_load_var(global(self, symbol), out)?,
            Op::LoadField(symbol) => self.op_load_field(global(self, symbol), out)?,
            Op::StoreField(symbol) => self.op_store_field(global(self, symbol), out)?,
            Op::LoadAliasedField { alias, field } => {
                self.op_load_aliased_field(global(self, alias), global(self, field), out)?
            }
            Op::StoreAliasedField { alias, field } => {
                self.op_store_aliased_field(global(self, alias), global(self, field), out)?
            }
            Op::LoadAliasedVar(symbol) => self.op_load_aliased_var(global(self, symbol), out)?,
            Op::StoreAliasedVar(symbol) => self.op_store_aliased_var(global(self, symbol), out)?,
            Op::PushArea => self.op_push_area(),
            Op::SelectAlias(symbol) => self.op_select_alias(global(self, symbol))?,
            Op::SelectArea => self.op_select_area(out)?,
            Op::SwapArea => self.op_swap_area(out)?,
            Op::Return => {
                let result = self.pop();
                return Ok(self.do_return(result, stop));
            }
        }
        Ok(None)
    }

    /// The items of an argument list; another value, which an error block
    /// may have put in its place, is a list of one.
    fn list_items(&self, list: Value) -> Vec<Value> {
        match list {
            Value::Array(list) => self.heap.items(list).to_vec(),
            other => vec![other],
        }
    }

    /// Makes a call with the items of the array on the top of the stack as
    /// its arguments. After an error the array is there again, so that the
    /// call can be retried.
    fn with_list(
        &mut self,
        out: &mut dyn Write,
        call: impl FnOnce(&mut Self, usize, &mut dyn Write) -> Result<(), Fault>,
    ) -> Result<(), Fault> {
        let height = self.stack.len();
        let below = height.checked_sub(2).map(|i| self.stack[i].clone());
        let list = self.pop();
        let items = self.list_items(list.clone());
        let argc = items.len();
        self.stack.extend(items);
        let depth = self.frames.len();
        self.clear_ret();
        let result = call(self, argc, out);
        if matches!(result, Err(Fault::Error(..))) {
            self.stack.truncate(height - 1);
            if self.stack.len() < height - 1 {
                self.stack.extend(below);
            }
            self.stack.push(list);
        }
        result?;
        self.builtin_ret(depth);
        Ok(())
    }

    /// Calls the function of a global symbol with `argc` arguments on the
    /// stack; its result replaces them.
    fn call(&mut self, symbol: u32, argc: usize, out: &mut dyn Write) -> Result<(), Fault> {
        let start = self.stack.len() - argc;
        match self.symbols[symbol as usize].target {
            Target::Function { unit, func } => self.enter(unit, func, argc)?,
            Target::Builtin(builtin) => {
                // Only references need a copy with their values.
                let refs = &self.stack[start..];
                let by_ref = refs.iter().any(|v| matches!(v, Value::Ref(_)));
                let read = by_ref.then(|| self.args(start));
                let args = read.as_deref().unwrap_or(refs);
                let mut ctx = Ctx {
                    settings: &mut self.settings,
                    heap: &mut self.heap,
                    out: &mut *out,
                    refs,
                    files: &mut self.files,
                    gt: &mut self.gt,
                };
                let result = builtin(&mut ctx, args).map_err(|e| {
                    Fault::Error(
                        Box::new(e),
                        Some(self.symbols[symbol as usize].name.clone()),
                    )
                })?;
                self.push_result(start, result);
            }
            Target::Native(Native::Eval) => {
                let eval: Rc<str> = Rc::from("EVAL");
                match self.stack.get(start).map(|v| self.read(v)) {
                    Some(Value::Block(block)) => {
                        // A compiled block runs in a frame of its own;
                        // references among the arguments pass through.
                        let block = self.heap.block(block).clone();
                        match block.code {
                            BlockCode::Compiled { unit, func } => {
                                // As in xHarbour, Eval() is no level of the
                                // call stack: the block runs right above
                                // its caller.
                                self.stack.remove(start);
                                self.enter_block(&block, unit, func, argc - 1, None)?;
                            }
                            BlockCode::Native(n) => {
                                let args = self.args(start + 1);
                                let result =
                                    self.native_block(n, &block.captures, None, &args, out)?;
                                self.stack.truncate(start);
                                self.stack.push(result);
                            }
                        }
                    }
                    // A function runs in the place of Eval(), too.
                    Some(Value::Func(symbol)) => {
                        self.stack.remove(start);
                        return self.call(symbol, argc - 1, out);
                    }
                    _ => {
                        let error = RtError::subst(gen::NOMETHOD, 1004, "EVAL", &self.args(start));
                        return Err(Fault::Error(Box::new(error), Some(eval)));
                    }
                }
            }
            Target::Native(native) => {
                // Arguments stay on the stack, rooted, while the native
                // may run codeblocks.
                // __EnumStart needs its first argument as the reference.
                let args = if matches!(native, Native::EnumStart | Native::EnumMsg) {
                    self.stack[start..].to_vec()
                } else {
                    self.args(start)
                };
                let name = self.symbols[symbol as usize].name.clone();
                let result = self.native(native, &args, out).map_err(|f| match f {
                    // Only the native's own errors get the native's level;
                    // FOR EACH errors belong to the loop's function.
                    Fault::Error(e, None) if native != Native::EnumStart => {
                        Fault::Error(e, Some(name.clone()))
                    }
                    other => other,
                })?;
                self.push_result(start, result);
            }
            Target::Db(function) => {
                let args = self.args(start);
                let name = self.symbols[symbol as usize].name.clone();
                let saved = self.db_native.replace(name.clone());
                let saved_args = std::mem::replace(&mut self.db_args, (start, argc));
                let result = function(self, &args, out);
                self.db_args = saved_args;
                self.db_native = saved;
                let result = result.map_err(|f| match f {
                    Fault::Error(e, None) => Fault::Error(e, Some(name.clone())),
                    other => other,
                })?;
                self.push_result(start, result);
            }
            Target::Undefined => {
                let name = self.symbols[symbol as usize].name.to_string();
                return Err(RtError::subst(gen::NOFUNC, 1001, name, &self.args(start)).into());
            }
        }
        if self.gt.cancel_request {
            let name = self.symbols[symbol as usize].name.clone();
            return Err(self.cancel(Some(&name), out).into());
        }
        Ok(())
    }

    /// Replaces the arguments of a call by its result: the value, also when
    /// the function took a reference (`@name`) out of an array.
    fn push_result(&mut self, start: usize, result: Value) {
        self.stack.truncate(start);
        let result = match result {
            Value::Ref(_) => self.read(&result),
            result => result,
        };
        self.stack.push(result);
        self.maybe_collect();
    }

    /// The call arguments from stack index `start`, dereferenced.
    fn args(&self, start: usize) -> Vec<Value> {
        self.stack[start..].iter().map(|v| self.read(v)).collect()
    }
}

#[cfg(test)]
mod tests;
