//! DllCall() and its relatives (`rtl::dll`): a function of a library may
//! write into strings passed by value, and functions declared with the
//! commands of `hbdll.ch`.

use crate::db::DbFn;
use crate::{Fault, Vm};
use rharbour_runtime::rtl::dll;
use rharbour_runtime::{Builtin, Ctx, Value};
use std::io::Write;
use std::rc::Rc;

pub(crate) const FUNCTIONS: &[(&str, DbFn)] = &[
    ("DLLCALL", |vm, _, out| vm.dll_function("DLLCALL", None, out)),
    ("CALLDLL", |vm, _, out| vm.dll_function("CALLDLL", None, out)),
    ("DLLEXECUTECALL", |vm, _, out| vm.dll_function("DLLEXECUTECALL", None, out)),
    ("__DLLDECLARED", Vm::dll_declared),
];

impl Vm {
    /// Calls a built-in function with the state of the VM.
    pub(crate) fn run_builtin(
        &mut self,
        builtin: Builtin,
        raw: &[Value],
        out: &mut dyn Write,
    ) -> Result<Value, Fault> {
        let values: Vec<Value> = raw.iter().map(|v| self.read(v)).collect();
        let mut ctx = Ctx {
            settings: &mut self.settings,
            heap: &mut self.heap,
            out,
            refs: raw,
            files: &mut self.files,
            gt: &mut self.gt,
        };
        Ok(builtin(&mut ctx, &values)?)
    }

    /// One of [`dll::CALLS`] with the arguments given or those of the
    /// running function.
    fn dll_function(
        &mut self,
        name: &str,
        raw: Option<Vec<Value>>,
        out: &mut dyn Write,
    ) -> Result<Value, Fault> {
        let raw = raw.unwrap_or_else(|| self.raw_args());
        let Some((_, builtin)) = dll::CALLS.iter().find(|(n, _)| *n == name) else {
            return Ok(Value::Nil);
        };
        let result = self.run_builtin(*builtin, &raw, out)?;
        for (old, new) in dll::take_changed() {
            let replace = |value: &mut Value| {
                if matches!(value, Value::String(text, _) if Rc::ptr_eq(text, &old)) {
                    *value = new.clone();
                }
            };
            self.stack.iter_mut().for_each(replace);
            self.statics.iter_mut().for_each(replace);
            self.frames.iter_mut().flat_map(|f| f.extra.iter_mut()).for_each(replace);
            self.heap.for_each_value(replace);
        }
        Ok(result)
    }

    /// `__DllDeclared( @pCall, cLibrary, nFlags, cFunction )`: the body of
    /// a function declared by `IMPORT`, `DECLARE … IN` or `DLL FUNCTION`.
    /// Prepares the call at first and passes on the arguments of the
    /// function, variables by reference as such.
    fn dll_declared(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let call = match args.first() {
            Some(call @ Value::Pointer(_)) => call.clone(),
            _ => {
                let rest = args.get(1..).unwrap_or(&[]);
                let call = self.call_named("DLLPREPARECALL", rest, out)?;
                self.set_ref_arg(0, call.clone());
                call
            }
        };
        let count = match self.visible_frame() {
            Some(frame) => {
                let function = &self.module(frame.unit).functions[frame.func as usize];
                frame.argc.max(usize::from(function.param_count))
            }
            None => 0,
        };
        let mut raw = vec![call];
        // Parameters left out are passed as zeros.
        raw.extend((0..count).map(|i| self.raw_param(i)));
        self.dll_function("DLLEXECUTECALL", Some(raw), out)
    }
}
