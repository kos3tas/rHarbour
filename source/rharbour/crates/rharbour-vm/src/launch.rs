//! The error launcher and the default error handler.
//!
//! `hb_errLaunch()` and `hb_errLaunchSubst()` of xHarbour's
//! `source/vm/errorapi.c` evaluate the error block with the error object.
//! A launch that can substitute takes the block's value as the result of
//! the failed operation; otherwise the block answers `.T.` (retry) or `.F.`
//! (default), each allowed only by the error's flags. Any other answer is
//! the unrecoverable error 9001.

use crate::{Fault, TraceEntry, Unwind, Vm, SHOWN_LEVELS};
use rharbour_runtime::error::{
    default_message, error_fields, field, flags, gen, number_field, string_field, Class, ErrorPlace,
};
use rharbour_runtime::{RtError, Value, EOL};
use std::io::Write;
use std::rc::Rc;

/// SET ERRORLOOP default: error blocks running at once.
pub(crate) const ERROR_LOOP: usize = 8;

pub(crate) enum Outcome {
    Substitute(Value),
    Retry,
    Default,
}

/// Name given as the native function of an unknown message error.
pub(crate) const SENDER: &str = "\u{1}SEND";

impl Vm {
    /// The call stack with a native function on top, if any.
    pub(crate) fn levels(&self, native: Option<&Rc<str>>) -> Vec<TraceEntry> {
        let mut levels = self.call_stack();
        if native.is_some_and(|name| &**name == SENDER) {
            // An unknown message: xHarbour raises it one level above the
            // sender, a level that shows as the sender again.
            if let Some(first) = levels.first().cloned() {
                levels.insert(0, first);
            }
        } else if let Some(name) = native {
            levels.insert(
                0,
                TraceEntry {
                    procedure: name.to_string(),
                    line: 0,
                    module: String::new(),
                },
            );
        }
        levels
    }

    /// A new `Error` object (`hb_errNew()` and `hb_errRT_New()`): the
    /// place is level 0 of the call stack, which is the native function
    /// when one raised the error.
    pub(crate) fn error_object(&mut self, error: &RtError, native: Option<&Rc<str>>) -> Value {
        let levels = self.levels(native);
        let args = if error.args.is_empty() {
            Value::Nil
        } else {
            self.heap.array(error.args.clone())
        };
        let place = levels
            .first()
            .map_or_else(ErrorPlace::default, |l| ErrorPlace {
                procedure: l.procedure.clone(),
                line: l.line,
                module: l.module.clone(),
            });
        let mut fields = error_fields(error, args, &place, &self.settings.language);
        fields[field::CALLSTACK] = self.call_stack_array(&levels);
        Value::Object(self.heap.new_object(Class::Error, fields))
    }

    /// `{ { cModule, cProcName, nLine }, … }` for `AASTACK`.
    pub(crate) fn call_stack_array(&mut self, levels: &[TraceEntry]) -> Value {
        let items = levels
            .iter()
            .map(|l| {
                self.heap.array(vec![
                    Value::string(l.module.as_bytes()),
                    Value::string(l.procedure.as_bytes()),
                    Value::int_put(i64::from(l.line)),
                ])
            })
            .collect();
        self.heap.array(items)
    }

    /// Launches a runtime error raised by an instruction or a native
    /// function.
    pub(crate) fn launch_error(
        &mut self,
        error: RtError,
        native: Option<Rc<str>>,
        out: &mut dyn Write,
    ) -> Result<Outcome, Unwind> {
        if self.probes > 0 {
            // Type() only needs to know that the evaluation failed.
            return Err(Unwind::Probe(error.gen_code));
        }
        let substitute = error.can_substitute();
        // DosError() is the OS code of the last error launched.
        self.settings.dos_error = error.os_code as u16;
        let object = self.error_object(&error, native.as_ref());
        self.launch(object, substitute, native, out)
    }

    /// Evaluates the error block with an error object.
    pub(crate) fn launch(
        &mut self,
        object: Value,
        substitute: bool,
        native: Option<Rc<str>>,
        out: &mut dyn Write,
    ) -> Result<Outcome, Unwind> {
        let Value::Block(block) = self.error_block.clone() else {
            return Err(self.internal_error(9002));
        };
        if self.launches >= ERROR_LOOP {
            return Err(self.internal_error(9003));
        }
        self.launches += 1;
        // The object stays rooted on the stack while the block runs.
        let height = self.stack.len();
        self.stack.push(object.clone());
        if self.debug.is_active() {
            if let Err(unwind) = self.debug_launch(&object, false, out) {
                self.launches -= 1;
                return Err(unwind);
            }
        }
        let result = self.call_block(native, block, std::slice::from_ref(&object), out);
        self.launches -= 1;
        let result = result?;
        self.stack.truncate(height);
        let Value::Object(error) = object else {
            return Ok(Outcome::Substitute(result));
        };
        let fields = &self.heap.object(error).fields;
        let flags = number_field(fields, field::FLAGS) as u8;
        if substitute {
            if flags & flags::CAN_SUBSTITUTE == 0 {
                return Err(self.internal_error(9001));
            }
            return Ok(Outcome::Substitute(result));
        }
        if flags & flags::CAN_SUBSTITUTE == 0 {
            match result {
                Value::Logical(true) if flags & flags::CAN_RETRY != 0 => {
                    let tries = number_field(fields, field::TRIES);
                    self.heap.object_mut(error).fields[field::TRIES] = Value::int_put(tries + 1);
                    // Another thread may have to release what is locked.
                    self.pass();
                    return Ok(Outcome::Retry);
                }
                Value::Logical(false) if flags & flags::CAN_DEFAULT != 0 => {
                    return Ok(Outcome::Default);
                }
                _ => {}
            }
        }
        Err(self.internal_error(9001))
    }

    /// DefError() of xHarbour's `source/rtl/errorsys.prg`, the default
    /// error block: zero division gives 0, lock errors are retried, a
    /// shared open or append failure sets NetErr(); any other error
    /// asks in an alert box when there is a screen, prints the report,
    /// writes the error log and quits with ErrorLevel() 1.
    pub(crate) fn def_error(
        &mut self,
        error: Value,
        native: Option<Rc<str>>,
        out: &mut dyn Write,
    ) -> Result<Value, Unwind> {
        let Value::Object(object) = error else {
            return Err(self.internal_error(9001));
        };
        let fields = self.heap.object(object).fields.clone();
        let gen_code = number_field(&fields, field::GENCODE);
        if gen_code == i64::from(gen::ZERODIV) {
            return Ok(Value::int_put(0));
        }
        let error_flags = number_field(&fields, field::FLAGS) as u8;
        // Lock errors of the drivers are retried.
        if gen_code == i64::from(gen::LOCK) && error_flags & flags::CAN_RETRY != 0 {
            return Ok(Value::Logical(true));
        }
        // A table in use elsewhere (DOS error 32) and a failed append
        // lock set NetErr().
        let shared_open = gen_code == i64::from(gen::OPEN) && number_field(&fields, field::OSCODE) == 32;
        if (shared_open || gen_code == i64::from(gen::APPENDLOCK)) && error_flags & flags::CAN_DEFAULT != 0 {
            self.areas.net_err = true;
            return Ok(Value::Logical(false));
        }
        if self.debug.is_active() {
            self.debug_launch(&Value::Object(object), true, out)?;
        }
        // An error of the box or of the log itself is only printed.
        let nested = std::mem::replace(&mut self.reporting, true);
        let message = default_message(&fields, &self.heap);
        let levels = self.levels(native.as_ref());
        // A stream (GT CGI) cannot answer, so it gets no box.
        if !nested && self.gt.has_device() {
            let args = [Value::Object(object), Value::string(message.clone())];
            let answer = self.call_named("__ERRORASK", &args, out);
            if let Ok(answer @ Value::Logical(_)) = answer {
                self.reporting = false;
                return Ok(answer);
            }
            if let Err(Fault::Unwind(unwind)) = answer {
                self.reporting = false;
                return Err(unwind);
            }
        }
        let mut text = Vec::new();
        text.extend_from_slice(EOL.as_bytes());
        text.extend_from_slice(&message);
        text.extend_from_slice(EOL.as_bytes());
        text.extend_from_slice(EOL.as_bytes());
        text.extend_from_slice(b"Error at ...: ");
        text.extend_from_slice(&string_field(&fields, field::PROCNAME));
        text.extend_from_slice(
            format!("({}) in Module: ", number_field(&fields, field::PROCLINE)).as_bytes(),
        );
        text.extend_from_slice(&string_field(&fields, field::MODULENAME));
        // ProcName( 3 ) and up: DefError and the error block are levels
        // 0 and 1, so the first entry here is the level of the error.
        for level in levels.iter().take(SHOWN_LEVELS).skip(1) {
            text.extend_from_slice(
                format!(
                    "{EOL}Called from : {}({}) in Module: {}",
                    level.procedure, level.line, level.module
                )
                .as_bytes(),
            );
        }
        if levels.len() > SHOWN_LEVELS {
            let more = levels.len() - SHOWN_LEVELS;
            text.extend_from_slice(format!("{EOL}... and {more} more").as_bytes());
        }
        text.extend_from_slice(EOL.as_bytes());
        // The report goes to the console as `?` would print it.
        self.gt.page = self.settings.codepage;
        self.gt.display = self.settings.display;
        let _ = self.gt.write_con(out, &text);
        if !nested {
            let stack = self.call_stack_array(&levels);
            // The program ends anyway, with or without the log.
            let args = [Value::Object(object), stack, Value::Logical(self.gt.has_device())];
            let _ = self.call_named("__ERRORLOG", &args, out);
        }
        self.reporting = false;
        self.error_level = 1;
        self.failed = true;
        Err(Unwind::Quit(1))
    }
}
