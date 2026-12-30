//! Messages sent with `:`: to objects of the class engine (`class.rs`),
//! to the built-in `Error` class, to hashes, `ClassName()` of any value
//! and a codeblock's `Eval()`.

use crate::launch::Outcome;
use crate::{Fault, Vm};
use rharbour_runtime::error::{field, flags, gen, set_flags};
use rharbour_runtime::{ops, BlockCode, ObjectRef, RtError, Value};
use std::io::Write;
use std::rc::Rc;

/// The class name of a value (`hb_objGetClsName()` in `source/vm/classes.c`).
pub(crate) fn class_name(vm: &Vm, value: &Value) -> String {
    match value {
        Value::Nil => "NIL",
        Value::Array(_) => "ARRAY",
        Value::String(..) => "CHARACTER",
        Value::Block(_) => "BLOCK",
        Value::Logical(_) => "LOGICAL",
        Value::Date(_) => "DATE",
        Value::Timestamp { .. } => "TIMEFLAG",
        Value::Int { .. } | Value::Double { .. } => "NUMERIC",
        Value::Object(o) => vm.heap.class_name(*o),
        Value::Hash(_) => "HASH",
        Value::Func(_) | Value::Pointer(_) => "POINTER",
        Value::Ref(_) => "NIL",
    }
    .to_string()
}

/// Instance variables of the `Error` class by message name
/// (`hb_errClassCreate()` in `source/vm/errorapi.c`).
pub(crate) const ERROR_FIELDS: &[(&str, usize)] = &[
    ("ARGS", field::ARGS),
    ("CANDEFAULT", field::CANDEFAULT),
    ("CANRETRY", field::CANRETRY),
    ("CANSUBSTITUTE", field::CANSUBST),
    ("CARGO", field::CARGO),
    ("DESCRIPTION", field::DESCRIPTION),
    ("FILENAME", field::FILENAME),
    ("GENCODE", field::GENCODE),
    ("OPERATION", field::OPERATION),
    ("OSCODE", field::OSCODE),
    ("SEVERITY", field::SEVERITY),
    ("SUBCODE", field::SUBCODE),
    ("SUBSYSTEM", field::SUBSYSTEM),
    ("TRIES", field::TRIES),
    ("PROCNAME", field::PROCNAME),
    ("PROCLINE", field::PROCLINE),
    ("MODULENAME", field::MODULENAME),
    ("AASTACK", field::CALLSTACK),
];

fn error_field(name: &str) -> Option<usize> {
    ERROR_FIELDS
        .iter()
        .find_map(|(n, index)| (*n == name).then_some(*index))
}

impl Vm {
    /// Sends message `symbol` to the object below `argc` arguments; the
    /// result replaces them.
    pub(crate) fn send(
        &mut self,
        symbol: u32,
        argc: usize,
        out: &mut dyn Write,
    ) -> Result<(), Fault> {
        let start = self.stack.len() - argc;
        let object = self.read(&self.stack[start - 1]);
        let message = self.symbols[symbol as usize].name.clone();
        if let Value::Object(o) = object {
            if self.send_object(o, &message, argc, out)? {
                return Ok(());
            }
        }
        let args = self.args(start);
        let result = match (&object, &*message) {
            (_, "CLASSNAME") => Value::string(class_name(self, &object)),
            (Value::Object(_), "CLASSH") => Value::int_put(self.class_handle(&object).into()),
            (Value::Block(block), "EVAL") => {
                let block = *block;
                if let BlockCode::Compiled { unit, func } = self.heap.block(block).code {
                    // The block runs in a frame of its own, like Eval().
                    let block = self.heap.block(block).clone();
                    self.stack.remove(start - 1);
                    self.enter_block(&block, unit, func, argc, None)?;
                    return Ok(());
                }
                self.call_block(None, block, &args, out)?
            }
            (Value::Func(id), name) => match self.function_message(*id, name, start, out)? {
                Some(value) => value,
                None => return Err(self.no_method(&object, &message, &args)),
            },
            (Value::Hash(h), name) => {
                let h = *h;
                match (name.strip_prefix('_'), args.len()) {
                    // `hHash:key := value` sets the upper-case string key.
                    (Some(key), 1) => {
                        ops::hash_add(&mut self.heap, h, Value::string(key), args[0].clone())?;
                        args[0].clone()
                    }
                    (_, 0) => match name {
                        "CLASSH" => Value::int_put(0),
                        "KEYS" => {
                            let keys = self.heap.hash(h).keys().to_vec();
                            self.heap.array(keys)
                        }
                        "VALUES" => {
                            let values = self.heap.hash(h).values().to_vec();
                            self.heap.array(values)
                        }
                        _ => match self.heap.hash(h).get(&Value::string(name)) {
                            Some(value) => value.clone(),
                            None => return Err(self.no_method(&object, &message, &args)),
                        },
                    },
                    _ => return Err(self.no_method(&object, &message, &args)),
                }
            }
            (Value::Object(o), name) => match self.error_message(*o, name, &args, out)? {
                Some(value) => value,
                None => return Err(self.no_method(&object, &message, &args)),
            },
            _ => return Err(self.no_method(&object, &message, &args)),
        };
        self.stack.truncate(start - 1);
        self.stack.push(result);
        self.maybe_collect();
        Ok(())
    }

    /// `hb_vmClassError()` in `source/vm/hvm.c`: an unknown message, or
    /// an unknown property for an assignment (`_NAME`).
    fn no_method(&self, object: &Value, message: &str, args: &[Value]) -> Fault {
        let class = class_name(self, object);
        let mut all = vec![object.clone()];
        all.extend_from_slice(args);
        let error = match message.strip_prefix('_') {
            Some(property) => RtError::subst(gen::NOVARMETHOD, 1005, property, &all)
                .with_description(format!("Class: '{class}' has no property")),
            None => RtError::subst(gen::NOMETHOD, 1004, message, &all)
                .with_description(format!("Class: '{class}' has no exported method")),
        };
        Fault::Error(Box::new(error), Some(Rc::from(crate::launch::SENDER)))
    }

    /// Messages of the `Error` class; `None` for an unknown message.
    fn error_message(
        &mut self,
        object: ObjectRef,
        message: &str,
        args: &[Value],
        out: &mut dyn Write,
    ) -> Result<Option<Value>, Fault> {
        let arg = args.first().cloned().unwrap_or(Value::Nil);
        if let Some(index) = error_field(message) {
            let fields = &self.heap.object(object).fields;
            let value = fields[index].clone();
            return Ok(Some(match index {
                field::CANDEFAULT | field::CANRETRY | field::CANSUBST => {
                    let flag = match index {
                        field::CANDEFAULT => flags::CAN_DEFAULT,
                        field::CANRETRY => flags::CAN_RETRY,
                        _ => flags::CAN_SUBSTITUTE,
                    };
                    let current = fields[field::FLAGS].as_f64().unwrap_or(0.0) as u8;
                    Value::Logical(current & flag != 0)
                }
                field::DESCRIPTION | field::FILENAME | field::OPERATION | field::SUBSYSTEM => {
                    match value {
                        Value::String(..) => value,
                        _ => Value::string(""),
                    }
                }
                field::GENCODE
                | field::OSCODE
                | field::SEVERITY
                | field::SUBCODE
                | field::TRIES => Value::int_put(value.as_f64().map_or(0, |n| n as i64)),
                _ => value,
            }));
        }
        let Some(index) = message.strip_prefix('_').and_then(error_field) else {
            return Ok(None);
        };
        let result = match index {
            field::ARGS => match arg {
                Value::Array(_) => {
                    self.set_error_field(object, index, arg.clone());
                    arg
                }
                _ => Value::Nil,
            },
            field::CALLSTACK => match arg {
                Value::Array(_) => {
                    self.set_error_field(object, index, arg.clone());
                    arg
                }
                _ => Value::Nil,
            },
            field::CANDEFAULT | field::CANRETRY | field::CANSUBST => match arg {
                Value::Logical(on) => {
                    let flag = match index {
                        field::CANDEFAULT => flags::CAN_DEFAULT,
                        field::CANRETRY => flags::CAN_RETRY,
                        _ => flags::CAN_SUBSTITUTE,
                    };
                    let fields = &mut self.heap.object_mut(object).fields;
                    let current = fields[field::FLAGS].as_f64().unwrap_or(0.0) as u8;
                    let new = if on { current | flag } else { current & !flag };
                    set_flags(fields, new);
                    arg
                }
                _ => Value::Nil,
            },
            field::CARGO => {
                self.set_error_field(object, index, arg.clone());
                arg
            }
            field::DESCRIPTION
            | field::FILENAME
            | field::OPERATION
            | field::SUBSYSTEM
            | field::PROCNAME
            | field::MODULENAME => {
                if let Value::String(..) = arg {
                    self.set_error_field(object, index, arg.clone());
                }
                arg
            }
            _ => {
                // hb_errGetNumCode(): a non-numeric value is an argument
                // error whose substitute must be numeric.
                let name = &message[1..];
                let number = match arg.as_f64() {
                    Some(n) => n as i64,
                    None => {
                        let error = RtError::subst(gen::ARG, 0, name, args);
                        match self.launch_error(error, None, out)? {
                            Outcome::Substitute(value) => match value.as_f64() {
                                Some(n) => n as i64,
                                None => return Err(self.internal_error(9001).into()),
                            },
                            _ => 0,
                        }
                    }
                };
                self.set_error_field(object, index, Value::int_put(number));
                if index == field::GENCODE {
                    // _GENCODE also sets the standard description.
                    let text = self.settings.language.error(u16::try_from(number).unwrap_or(0));
                    self.set_error_field(object, field::DESCRIPTION, Value::string(text));
                }
                Value::int_put(number)
            }
        };
        Ok(Some(result))
    }

    fn set_error_field(&mut self, object: ObjectRef, index: usize, value: Value) {
        self.heap.object_mut(object).fields[index] = value;
    }
}
