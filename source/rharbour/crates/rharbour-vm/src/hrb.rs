//! Modules loaded while the program runs (`.hrb`): `hb_hrb*()` of Harbour
//! (`src/vm/runner.c`), `__hrb*()` of xHarbour (`source/vm/runner.c`) and
//! the compiler for them, `hb_compile*()` (`src/compiler/hbcmplib.c`).
//!
//! A loaded module is one more unit. Its public functions become targets of
//! the global symbols, unless its mode or a function of the same name makes
//! them private; a private function has a symbol of its own, as STATIC
//! functions do. Codeblocks and classes made by a module may outlive it, so
//! an unloaded unit stays in memory and is used again when the same module
//! is loaded once more, as a server does that runs a script again and again.

use crate::db::DbFn;
use crate::launch::Outcome;
use crate::{Fault, Target, Unit, Unwind, Vm};
use rharbour_bytecode::{
    decode_hrb, encode_hrb, is_hrb, CompileRequest, Compiled, FormatError, Module, ModuleCompiler,
    Op, Phase, HRB_SIGNATURE,
};
use rharbour_runtime::error::{flags, gen};
use rharbour_runtime::fs as rfs;
use rharbour_runtime::pointer::Pointer;
use rharbour_runtime::{RtError, Value};
use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;

pub(crate) const FUNCTIONS: &[(&str, DbFn)] = &[
    ("HB_HRBRUN", |vm, args, out| vm.hrb_run(args, false, out)),
    ("HB_HRBLOAD", |vm, args, out| vm.hrb_load(args, false, out)),
    ("HB_HRBDO", |vm, args, out| vm.hrb_do(args, 6104, out)),
    ("HB_HRBUNLOAD", |vm, args, out| vm.hrb_unload(args, 6105, out)),
    ("HB_HRBGETFUNSYM", |vm, args, _| vm.hrb_get_function(args, 6106)),
    ("HB_HRBGETFUNLIST", Vm::hrb_function_list),
    ("HB_HRBSIGNATURE", |_, _, _| Ok(Value::string(HRB_SIGNATURE))),
    ("__HRBRUN", |vm, args, out| vm.hrb_run(args, true, out)),
    ("__HRBLOAD", |vm, args, out| vm.hrb_load(args, true, out)),
    ("__HRBDO", |vm, args, out| vm.hrb_do(args, 9999, out)),
    ("__HRBUNLOAD", |vm, args, out| vm.hrb_unload(args, 9999, out)),
    ("__HRBGETFU", |vm, args, _| vm.hrb_get_function(args, 9999)),
    ("__HRBDOFU", Vm::hrb_do_function),
    ("HB_COMPILE", |vm, args, _| vm.compile_files(args)),
    ("HB_COMPILEBUF", |vm, args, _| vm.compile_to_text(None, args)),
    ("HB_COMPILEFROMBUF", Vm::compile_from_text),
];

/// Flags of `hbhrb.ch`.
mod bind {
    pub const LOCAL: i64 = 1;
    pub const OVERLOAD: i64 = 2;
    pub const FORCE_LOCAL: i64 = 3;
    pub const MODE: i64 = 3;
    pub const LAZY: i64 = 4;
    pub const ARG_PRGNAME: i64 = 0x10;
}

mod list {
    pub const PUBLIC: i64 = 1;
    pub const STATIC: i64 = 2;
    pub const EXTERN: i64 = 4;
}

/// Functions the compiler calls by itself, for FOR EACH.
const OF_THE_COMPILER: &[&str] = &["__ENUMSTART", "__ENUMNEXT", "__ENUMEND"];

/// What the pointer of `hb_hrbLoad()` owns: the number of the module, 0 when
/// it could not be read.
struct Handle {
    id: u32,
    lost: Rc<RefCell<Vec<u32>>>,
}

impl Drop for Handle {
    /// The program has no pointer to the module any more.
    fn drop(&mut self) {
        if self.id != 0 {
            self.lost.borrow_mut().push(self.id);
        }
    }
}

/// A function of a module.
#[derive(Clone, Debug, PartialEq)]
struct Name {
    name: String,
    symbol: u32,
    /// Defined and used in the module; otherwise it only calls the function,
    /// or one of the program stands for its own.
    own: bool,
    private: bool,
}

struct Loaded {
    id: u32,
    unit: u32,
    /// The symbol of the function that starts the module.
    entry: Option<u32>,
    /// The INIT procedures have run.
    started: bool,
    /// The functions in the order of the source.
    names: Vec<Name>,
    /// Symbols that lead to functions of the module and where they led
    /// before.
    public: Vec<(u32, Target)>,
    /// Public functions that another function of the name stands for.
    hidden: Vec<(u32, u32)>,
}

#[derive(Default)]
pub(crate) struct State {
    compiler: Option<ModuleCompiler>,
    loaded: Vec<Loaded>,
    last_id: u32,
    /// Units of modules that were unloaded.
    idle: Vec<u32>,
    /// Modules without a pointer, to unload before the next call.
    lost: Rc<RefCell<Vec<u32>>>,
}

/// The arguments of `hb_hrbLoad()` and `hb_hrbRun()`.
struct Source<'a> {
    mode: i64,
    text: &'a [u8],
    /// The index of the first argument for the module.
    rest: usize,
}

impl State {
    pub(crate) fn has_lost(&self) -> bool {
        !self.lost.borrow().is_empty()
    }
}

impl Vm {
    /// Lets the program compile sources (`hb_compileFromBuf()`).
    pub fn set_module_compiler(&mut self, compiler: ModuleCompiler) {
        self.hrb.compiler = Some(compiler);
    }

    // ----- functions -----------------------------------------------------

    fn native_name(&self) -> String {
        self.db_native.as_deref().unwrap_or_default().to_string()
    }

    fn hrb_argument_error(&self, sub_code: u16, args: &[Value]) -> Fault {
        RtError::base(gen::ARG, sub_code, self.native_name(), args).into()
    }

    fn hrb_source<'a>(&self, args: &'a [Value], xharbour: bool) -> Option<Source<'a>> {
        let mode = args.first().filter(|v| v.is_numeric() && !xharbour);
        let at = usize::from(mode.is_some());
        match args.get(at) {
            Some(Value::String(text, _)) if !text.is_empty() => Some(Source {
                mode: mode.and_then(Value::as_f64).unwrap_or(0.0) as i64,
                text,
                rest: at + 1,
            }),
            _ => None,
        }
    }

    /// hb_hrbRun( [nMode], cModule | cFile, [xParam, ...] ): the result of
    /// the module. __hrbRun() of xHarbour says whether it was loaded.
    fn hrb_run(&mut self, args: &[Value], xharbour: bool, out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(source) = self.hrb_source(args, xharbour) else {
            return Err(self.hrb_argument_error(if xharbour { 9999 } else { 6103 }, args));
        };
        let params = self.raw_args().split_off(source.rest);
        // The pointer holds the module, as the program has none.
        let Some((id, pointer)) = self.hrb_open(&source, None, out)? else {
            return Ok(if xharbour { Value::Logical(false) } else { Value::Nil });
        };
        let result = self.hrb_start(id, &params, true, out);
        // EXIT procedures run after BREAK, too; the end of the program
        // runs those of the modules left.
        let kept = match &result {
            Ok(value) | Err(Fault::Unwind(Unwind::Break(value))) => value.clone(),
            Err(_) => return result,
        };
        let height = self.stack.len();
        self.stack.push(kept);
        let unloaded = self.hrb_close(id, out);
        drop(pointer);
        self.stack.truncate(height);
        unloaded?;
        result.map(|value| if xharbour { Value::Logical(true) } else { value })
    }

    /// hb_hrbLoad( [nMode], cModule | cFile, [xParam, ...] ): the module;
    /// its INIT procedures get the parameters.
    fn hrb_load(&mut self, args: &[Value], xharbour: bool, out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(source) = self.hrb_source(args, xharbour) else {
            return Err(self.hrb_argument_error(9998, args));
        };
        let mut rest = source.rest;
        let mut name = None;
        if source.mode & bind::ARG_PRGNAME != 0 && is_hrb(source.text) {
            if let Some(Value::String(text, _)) = args.get(rest) {
                name = Some(String::from_utf8_lossy(text).into_owned());
                rest += 1;
            }
        }
        let params = self.raw_args().split_off(rest);
        let Some((id, pointer)) = self.hrb_open(&source, name, out)? else {
            return Ok(Value::Pointer(self.hrb_pointer(0)));
        };
        self.hrb_start(id, &params, false, out)?;
        Ok(Value::Pointer(pointer))
    }

    fn hrb_pointer(&self, id: u32) -> Rc<Pointer> {
        let lost = Rc::clone(&self.hrb.lost);
        Rc::new(Pointer::owning(id as usize, Handle { id, lost }))
    }

    /// The module of a pointer; `Some( 0 )` when it is not loaded.
    fn hrb_handle(&self, args: &[Value]) -> Option<u32> {
        let Some(Value::Pointer(pointer)) = args.first() else {
            return None;
        };
        let id = pointer.with::<Handle, _>(|handle| handle.id)?;
        Some(if self.hrb_module(id).is_some() { id } else { 0 })
    }

    fn hrb_module(&self, id: u32) -> Option<&Loaded> {
        self.hrb.loaded.iter().find(|m| m.id == id)
    }

    /// hb_hrbDo( pModule, [xParam, ...] ): calls the first function.
    fn hrb_do(&mut self, args: &[Value], error: u16, out: &mut dyn Write) -> Result<Value, Fault> {
        match self.hrb_handle(args) {
            None | Some(0) => Err(self.hrb_argument_error(error, args)),
            Some(id) => {
                let params = self.raw_args().split_off(1);
                self.hrb_start(id, &params, true, out)
            }
        }
    }

    /// hb_hrbUnload( pModule ): nothing for a module unloaded before.
    fn hrb_unload(&mut self, args: &[Value], error: u16, out: &mut dyn Write) -> Result<Value, Fault> {
        match self.hrb_handle(args) {
            None => return Err(self.hrb_argument_error(error, args)),
            Some(0) => {}
            Some(id) => self.hrb_close(id, out)?,
        }
        Ok(Value::Nil)
    }

    /// hb_hrbGetFunSym( pModule, cName ): the function, also one that the
    /// module only calls; NIL when it has none of the name.
    fn hrb_get_function(&mut self, args: &[Value], error: u16) -> Result<Value, Fault> {
        let module = self.hrb_handle(args).and_then(|id| self.hrb_module(id));
        let (Some(module), Some(Value::String(name, _))) = (module, args.get(1)) else {
            return Err(self.hrb_argument_error(error, args));
        };
        let name = String::from_utf8_lossy(name).to_ascii_uppercase();
        let found = module.names.iter().find(|n| n.name == name);
        Ok(match found {
            Some(found) if self.is_callable(found.symbol) => Value::Func(found.symbol),
            _ => Value::Nil,
        })
    }

    fn is_callable(&self, symbol: u32) -> bool {
        !matches!(self.symbols[symbol as usize].target, Target::Undefined)
    }

    /// hb_hrbGetFunList( pModule, [nType] ): the names of the functions.
    fn hrb_function_list(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let Some(module) = self.hrb_handle(args).and_then(|id| self.hrb_module(id)) else {
            return Err(self.hrb_argument_error(6107, args));
        };
        let wanted = args.get(1).and_then(Value::as_f64).map_or(0, |n| n as i64);
        let names = module.names.iter().filter(|name| {
            let kind = match name {
                Name { own: false, .. } => list::EXTERN,
                Name { private: true, .. } => list::STATIC,
                _ => list::PUBLIC,
            };
            (wanted == 0 || wanted & kind != 0) && self.is_callable(name.symbol)
        });
        let names: Vec<Value> = names.map(|name| Value::string(&name.name)).collect();
        Ok(self.heap.array(names))
    }

    /// __hrbDoFu( pFunction, [xParam, ...] ): calls a function given by
    /// __hrbGetFu().
    fn hrb_do_function(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(Value::Func(symbol)) = args.first() else {
            return Err(self.hrb_argument_error(9999, args));
        };
        let params = self.raw_args().split_off(1);
        self.call_symbol(*symbol, &params, None, out)
    }

    // ----- loading -------------------------------------------------------

    /// Reads and links a module; `None` when its file was not opened.
    fn hrb_open(
        &mut self,
        source: &Source,
        name: Option<String>,
        out: &mut dyn Write,
    ) -> Result<Option<(u32, Rc<Pointer>)>, Fault> {
        let module = if is_hrb(source.text) {
            // Harbour's name of a module without a file.
            self.hrb_decode(source.text, name.unwrap_or_else(|| "pcode.hrb".into()))?
        } else {
            let Some(data) = self.hrb_read(source.text, out)? else {
                return Ok(None);
            };
            self.hrb_decode(&data, String::from_utf8_lossy(source.text).into_owned())?
        };
        self.hrb_link(module, source.mode, out).map(Some)
    }

    /// The content of a module file; the error block may ask to try again.
    fn hrb_read(&mut self, name: &[u8], out: &mut dyn Write) -> Result<Option<Vec<u8>>, Fault> {
        let page = self.settings.codepage;
        let mut path = rfs::os_path(name, page);
        if self.settings.more.def_extensions && path.extension().is_none() {
            path.set_extension("hrb");
        }
        loop {
            let error = match std::fs::read(&path) {
                Ok(data) => return Ok(Some(data)),
                Err(e) => e,
            };
            let mut report = RtError::base(gen::OPEN, 6102, "", &[])
                .with_flags(flags::CAN_DEFAULT | flags::CAN_RETRY);
            report.os_code = rfs::dos_error(&error).into();
            report.file_name = String::from_utf8_lossy(name).into();
            let native = self.db_native.clone();
            if !matches!(self.launch_error(report, native, out)?, Outcome::Retry) {
                return Ok(None);
            }
        }
    }

    fn hrb_decode(&self, data: &[u8], name: String) -> Result<Module, Fault> {
        let error = |code: u16, text: Option<String>| -> Fault {
            let error = RtError::base(gen::CORRUPTION, code, self.native_name(), &[]);
            match text {
                Some(text) => error.with_description(text).into(),
                None => error.into(),
            }
        };
        let mut module = decode_hrb(data).map_err(|e| match e {
            FormatError::BadMagic => error(9995, None),
            // The file is good, only not for this version.
            FormatError::OtherCompiler | FormatError::UnsupportedVersion(_) => {
                let mut text = e.to_string();
                text[..1].make_ascii_uppercase();
                error(9995, Some(text))
            }
            _ => error(9997, None),
        })?;
        rharbour_bytecode::verify(&module).map_err(|_| error(9998, None))?;
        module.source_name = name;
        // The debugger knows the modules the program started with.
        module.debug = None;
        Ok(module)
    }

    /// Links a module and initializes its STATIC variables.
    fn hrb_link(&mut self, module: Module, mode: i64, out: &mut dyn Write) -> Result<(u32, Rc<Pointer>), Fault> {
        // One the program has just let go would keep its functions.
        self.unload_lost_modules(out)?;
        let binding = mode & bind::MODE;
        let names = names(&module);
        if mode & bind::LAZY == 0 {
            let missing = names.iter().find(|(name, own)| {
                own.is_none() && !self.callable(name) && crate::abbreviated(name).is_none()
            });
            if let Some((name, _)) = missing {
                return Err(RtError::base(gen::ARG, 6101, name.as_str(), &[])
                    .with_description("Unknown or unregistered function symbol")
                    .into());
            }
        }
        let unit = self.hrb_unit(module);
        let module = Rc::clone(&self.units[unit as usize].module);
        let (mut public, mut hidden) = (Vec::new(), Vec::new());
        let mut own = vec![None; module.functions.len()];
        for (index, function) in module.functions.iter().enumerate() {
            if function.phase != Phase::Call || function.name.starts_with('(') {
                continue;
            }
            let known = self.symbol_ids.contains_key(function.name.as_str());
            let global = self.symbol(&function.name);
            let old = self.symbols[global as usize].target;
            let private = function.is_static
                || match (binding, old) {
                    (bind::FORCE_LOCAL, _) => true,
                    (bind::LOCAL, _) => known,
                    (bind::OVERLOAD, _) | (_, Target::Undefined) => false,
                    // A function of the program keeps its place, also for
                    // the calls of the module.
                    (_, Target::Function { unit, .. }) if self.is_program_unit(unit) => {
                        hidden.push((global, index as u32));
                        own[index] = Some((global, false));
                        continue;
                    }
                    // Harbour has only the library functions the program
                    // uses; here all are always there, so the module
                    // calls its own one.
                    _ => true,
                };
            let target = Target::Function {
                unit,
                func: index as u32,
            };
            let symbol = if private {
                let id = self.symbol(&format!("{unit}\u{1}{}", function.name));
                self.symbols[id as usize].name = Rc::from(function.name.as_str());
                id
            } else {
                public.push((global, old));
                global
            };
            self.symbols[symbol as usize].target = target;
            own[index] = Some((symbol, private));
        }
        let symbols: Vec<u32> = module.symbols.iter().map(|name| self.symbol(name)).collect();
        let of_name = |name: &str| {
            let index = module.functions.iter().zip(&own);
            index.filter(|(f, _)| f.name == name).find_map(|(_, own)| *own)
        };
        let functions = module.symbols.iter().zip(&symbols);
        let functions: Vec<u32> = functions
            .map(|(name, global)| of_name(name).map_or(*global, |(symbol, _)| symbol))
            .collect();
        let names = names
            .into_iter()
            .map(|(name, defined)| {
                let (symbol, private) = match of_name(&name).filter(|_| defined.is_some()) {
                    Some(own) => own,
                    None => (self.symbol(&name), false),
                };
                Name {
                    own: defined.is_some() && !hidden.iter().any(|(hidden, _)| *hidden == symbol),
                    name,
                    symbol,
                    private,
                }
            })
            .collect();
        self.units[unit as usize].symbols = symbols;
        self.units[unit as usize].functions = functions;
        let id = self.hrb.last_id + 1;
        self.hrb.last_id = id;
        let pointer = self.hrb_pointer(id);
        self.hrb.loaded.push(Loaded {
            id,
            unit,
            entry: own.iter().flatten().next().map(|(symbol, _)| *symbol),
            started: false,
            names,
            public,
            hidden,
        });
        if let Some(init) = module.init {
            self.call_function(unit, init, 0, out)?;
        }
        self.add_thread_statics(unit);
        Ok((id, pointer))
    }

    /// Whether a unit belongs to the program or to a loaded module, not to
    /// the runtime library.
    fn is_program_unit(&self, unit: u32) -> bool {
        unit <= self.modules || self.hrb.loaded.iter().any(|m| m.unit == unit)
    }

    /// The unit for a module: that of the same module unloaded before, else
    /// a new one. Its STATIC variables are NIL.
    fn hrb_unit(&mut self, module: Module) -> u32 {
        let runs = |unit: u32| self.frames.iter().any(|f| f.unit == unit);
        let idle = self.hrb.idle.iter().position(|&unit| {
            // The frames of other threads are not at hand.
            !self.threads.others() && *self.units[unit as usize].module == module && !runs(unit)
        });
        let count = module.static_count as usize;
        let unit = match idle {
            Some(index) => {
                let number = self.hrb.idle.swap_remove(index);
                let unit = &mut self.units[number as usize];
                unit.prepared.fill(None);
                let first = unit.statics;
                self.statics[first..first + count].fill(Value::Nil);
                number
            }
            None => {
                let statics = self.statics.len();
                self.statics.resize(statics + count, Value::Nil);
                self.units.push(Unit {
                    prepared: vec![None; module.functions.len()],
                    module: Rc::new(module),
                    symbols: Vec::new(),
                    functions: Vec::new(),
                    statics,
                    is_macro: false,
                });
                self.units.len() as u32 - 1
            }
        };
        self.link_globals(unit);
        unit
    }

    /// Runs the INIT procedures once, the last one first as in Harbour, and
    /// the first function when `call` is set.
    fn hrb_start(
        &mut self,
        id: u32,
        params: &[Value],
        call: bool,
        out: &mut dyn Write,
    ) -> Result<Value, Fault> {
        let Some(module) = self.hrb.loaded.iter_mut().find(|m| m.id == id) else {
            return Ok(Value::Nil);
        };
        let (unit, entry) = (module.unit, module.entry);
        let native = self.db_native.clone();
        if !std::mem::replace(&mut module.started, true) {
            for func in self.unit_phase(unit, Phase::Init).into_iter().rev() {
                self.call_unit(unit, func, params, native.clone(), out)?;
            }
        }
        match entry {
            Some(symbol) if call => self.call_symbol(symbol, params, native, out),
            _ => Ok(Value::Nil),
        }
    }

    fn unit_phase(&self, unit: u32, phase: Phase) -> Vec<u32> {
        let functions = self.module(unit).functions.iter().zip(0..);
        functions.filter(|(f, _)| f.phase == phase).map(|(_, index)| index).collect()
    }

    /// Calls a function by its place, below the native function `via`.
    fn call_unit(
        &mut self,
        unit: u32,
        func: u32,
        params: &[Value],
        via: Option<Rc<str>>,
        out: &mut dyn Write,
    ) -> Result<Value, Unwind> {
        let stop = self.frames.len();
        self.stack.extend_from_slice(params);
        self.enter(unit, func, params.len())?;
        self.frames.last_mut().expect("frame").via = via;
        self.execute(out, stop)
    }

    // ----- unloading -----------------------------------------------------

    /// Runs the EXIT procedures of a module and removes its functions.
    fn hrb_close(&mut self, id: u32, out: &mut dyn Write) -> Result<(), Unwind> {
        let Some(at) = self.hrb.loaded.iter().position(|m| m.id == id) else {
            return Ok(());
        };
        let (unit, started) = (self.hrb.loaded[at].unit, self.hrb.loaded[at].started);
        if started {
            // Before they run: an EXIT procedure may unload the module.
            self.hrb.loaded[at].started = false;
            // The program does not notice them between two instructions.
            let height = self.stack.len();
            let ret = self.ret.clone();
            self.stack.push(ret.clone());
            for func in self.unit_phase(unit, Phase::Exit) {
                self.call_unit(unit, func, &[], None, out)?;
            }
            self.stack.truncate(height);
            self.ret = ret;
        }
        let Some(at) = self.hrb.loaded.iter().position(|m| m.id == id) else {
            return Ok(());
        };
        let module = self.hrb.loaded.remove(at);
        let of_module = |target: &Target| matches!(target, Target::Function { unit: u, .. } if *u == unit);
        for (symbol, old) in module.public {
            // A module loaded later may have taken the place.
            for (other, before) in self.hrb.loaded.iter_mut().flat_map(|m| &mut m.public) {
                if *other == symbol && of_module(before) {
                    *before = old;
                }
            }
            if !of_module(&self.symbols[symbol as usize].target) {
                continue;
            }
            self.symbols[symbol as usize].target = old;
            if !matches!(old, Target::Undefined) {
                continue;
            }
            // The function of another module comes into its place.
            for other in &mut self.hrb.loaded {
                if let Some(index) = other.hidden.iter().position(|(s, _)| *s == symbol) {
                    let (_, func) = other.hidden.remove(index);
                    other.public.push((symbol, Target::Undefined));
                    self.symbols[symbol as usize].target = Target::Function {
                        unit: other.unit,
                        func,
                    };
                    break;
                }
            }
        }
        self.hrb.idle.push(unit);
        Ok(())
    }

    /// Unloads the modules whose last pointer the program has let go.
    pub(crate) fn unload_lost_modules(&mut self, out: &mut dyn Write) -> Result<(), Unwind> {
        loop {
            let Some(id) = self.hrb.lost.borrow_mut().pop() else {
                return Ok(());
            };
            self.hrb_close(id, out)?;
        }
    }

    /// The EXIT procedures of the modules still loaded, which end with the
    /// program.
    pub(crate) fn take_loaded_exits(&mut self) -> Vec<(u32, u32)> {
        let loaded = self.hrb.loaded.iter_mut();
        let units: Vec<u32> = loaded
            .filter_map(|m| std::mem::replace(&mut m.started, false).then_some(m.unit))
            .collect();
        units
            .into_iter()
            .flat_map(|unit| {
                let exits = self.unit_phase(unit, Phase::Exit);
                exits.into_iter().map(move |func| (unit, func))
            })
            .collect()
    }

    // ----- compiling -----------------------------------------------------

    /// Compiles with arguments `[lErrors], [hHeaders], [cOption | aOptions,
    /// ...]`, the first of which names the compiler. With `lErrors` the
    /// errors of the compiler are runtime errors.
    fn compile(&mut self, source: Option<Vec<u8>>, args: &[Value]) -> Result<Compiled, Fault> {
        let mut args = args;
        let mut launch = false;
        if let Some((Value::Logical(on), rest)) = args.split_first() {
            (launch, args) = (*on, rest);
        }
        let mut headers = Vec::new();
        if let Some((Value::Hash(hash), rest)) = args.split_first() {
            args = rest;
            let hash = self.heap.hash(*hash);
            for (name, text) in hash.keys().iter().zip(hash.values()) {
                if let (Value::String(name, _), Value::String(text, _)) = (name, text) {
                    headers.push((String::from_utf8_lossy(name).into_owned(), text.to_vec()));
                }
            }
        }
        let mut arguments = Vec::new();
        for arg in args {
            let items = match arg {
                Value::Array(items) => self.heap.items(*items),
                other => std::slice::from_ref(other),
            };
            for item in items {
                if let Value::String(text, _) = item {
                    if !text.is_empty() {
                        let path = rfs::os_path(text, self.settings.codepage);
                        arguments.push(path.to_string_lossy().into_owned());
                    }
                }
            }
        }
        // The name of the program that compiles.
        if !arguments.is_empty() {
            arguments.remove(0);
        }
        let Some(compiler) = self.hrb.compiler else {
            return Ok(Compiled::default());
        };
        let result = compiler(&CompileRequest {
            source,
            headers,
            arguments,
        });
        let error = result.messages.iter().find(|m| m.is_error);
        if let (true, Some(message)) = (launch, error) {
            let place = match &message.place {
                Some((Some(file), line)) => format!("{file}:{line}"),
                Some((None, line)) => format!("line:{line}"),
                None => String::new(),
            };
            let mut error = RtError::base(1001, message.code, place, &[])
                .with_description(message.text.clone());
            error.subsystem = "COMPILER";
            return Err(error.into());
        }
        if !result.silent && !launch {
            // Harbour writes them there, not to the screen of the program.
            let mut stderr = std::io::stderr().lock();
            let _ = stderr.write_all(&result.output).and_then(|()| stderr.write_all(&result.report));
        }
        Ok(result)
    }

    /// hb_compileFromBuf( cSource, [lErrors], [hHeaders], [cOption, ...] ):
    /// the module for hb_hrbLoad(), NIL after an error.
    fn compile_from_text(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        match args.split_first() {
            Some((Value::String(source, _), rest)) => {
                self.compile_to_text(Some(source.to_vec()), rest)
            }
            _ => Ok(Value::Nil),
        }
    }

    /// hb_compileBuf( [lErrors], [hHeaders], cOption | cFile, ... ): the
    /// same for a source file.
    fn compile_to_text(&mut self, source: Option<Vec<u8>>, args: &[Value]) -> Result<Value, Fault> {
        let result = self.compile(source, args)?;
        let failed = result.syntax_only || result.sources.iter().any(|s| s.module.is_none());
        let module = result.sources.first().and_then(|s| s.module.as_ref());
        Ok(match module.filter(|_| !failed) {
            Some(module) => Value::string(encode_hrb(module)),
            None => Value::Nil,
        })
    }

    /// hb_compile( [lErrors], [hHeaders], cOption | cFile, ... ): compiles
    /// files and with `-gh` writes their modules; the exit code of the
    /// compiler.
    fn compile_files(&mut self, args: &[Value]) -> Result<Value, Fault> {
        let result = self.compile(None, args)?;
        let complain = |text: String| {
            if !result.silent {
                eprintln!("error: {text}");
            }
            Ok(Value::int_put(1))
        };
        if result.sources.is_empty() {
            return complain("no source file to compile".into());
        }
        if result.sources.iter().any(|s| s.module.is_none()) {
            return Ok(Value::int_put(1));
        }
        if result.syntax_only {
            return Ok(Value::int_put(0));
        }
        if !result.writes_modules {
            return complain("only modules can be written, compile with `-gh`".into());
        }
        for source in &result.sources {
            let (Some(path), Some(module)) = (&source.path, &source.module) else {
                continue;
            };
            let name = path.with_extension("hrb");
            let name = std::path::PathBuf::from(name.file_name().unwrap_or_default());
            let target = match &result.target {
                Some(folder) if folder.ends_with(['/', '\\']) => std::path::Path::new(folder).join(name),
                Some(file) if std::path::Path::new(file).extension().is_none() => {
                    std::path::PathBuf::from(format!("{file}.hrb"))
                }
                Some(file) => file.into(),
                None => name,
            };
            if let Err(e) = std::fs::write(&target, encode_hrb(module)) {
                return complain(format!("cannot write {}: {e}", target.display()));
            }
        }
        Ok(Value::int_put(0))
    }

    /// `:exec()`, `:eval()` and `:name` of a function (`@Name()`,
    /// `hb_hrbGetFunSym()`); `None` for another message.
    pub(crate) fn function_message(
        &mut self,
        symbol: u32,
        message: &str,
        start: usize,
        out: &mut dyn Write,
    ) -> Result<Option<Value>, Fault> {
        Ok(match message {
            "EXEC" | "EVAL" => {
                let params = self.stack[start..].to_vec();
                Some(self.call_symbol(symbol, &params, None, out)?)
            }
            "NAME" => Some(Value::string(self.symbols[symbol as usize].name.as_bytes())),
            _ => None,
        })
    }
}

/// The functions a module defines, with their index, and those it calls, in
/// the order of the source; INIT and EXIT procedures are left out.
fn names(module: &Module) -> Vec<(String, Option<usize>)> {
    fn calls(module: &Module, func: usize, add: &mut dyn FnMut(&str)) {
        for op in &module.functions[func].code {
            match op {
                Op::Call { symbol, .. } | Op::CallList(symbol) | Op::PushFunc(symbol) => {
                    add(&module.symbols[*symbol as usize]);
                }
                // A block belongs to the function that makes it; it always
                // comes after it.
                Op::MakeBlock { func: block, .. } if *block as usize != func => {
                    calls(module, *block as usize, add);
                }
                _ => {}
            }
        }
    }
    let defined: std::collections::HashMap<&str, usize> = module
        .functions
        .iter()
        .enumerate()
        .filter(|(_, f)| f.phase == Phase::Call && !f.name.starts_with('('))
        .map(|(index, f)| (f.name.as_str(), index))
        .collect();
    let mut seen = std::collections::HashSet::new();
    let mut names = Vec::new();
    let mut add = |name: &str| {
        if !OF_THE_COMPILER.contains(&name) && seen.insert(name.to_string()) {
            names.push((name.to_string(), defined.get(name).copied()));
        }
    };
    for (index, function) in module.functions.iter().enumerate() {
        let is_code = !function.name.starts_with('(');
        if is_code && function.phase == Phase::Call {
            add(&function.name);
        }
        if is_code || module.init == Some(index as u32) {
            calls(module, index, &mut add);
        }
    }
    names
}
