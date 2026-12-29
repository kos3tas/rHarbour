//! OLE automation (`runtime::ole`) for programs: the functions behind the
//! classes `win_oleAuto` of Harbour and `TOleAuto` of xHarbour, which are
//! written in PRG (`lib/ole.prg`).
//!
//! An object of COM is a pointer that owns a reference to it. The classes
//! keep it in the variable `__hObj`. A message an object does not know
//! arrives in the method for errors of the class, which hands it over to
//! `__OleMessage()` or `__TOleMessage()`; these read `Self`, the message
//! and the arguments from the frame of that method.

// Other systems have no objects of COM: what follows one never runs.
#![cfg_attr(not(windows), allow(unreachable_code, unused_variables))]

use crate::db::DbFn;
use crate::{Fault, Unwind, Vm};
use rharbour_runtime::error::{flags, gen, Native, RtError};
use rharbour_runtime::ole::{self, vt, Argument, Enumerator, Failure, Hresult, Item, Object, Order, Variant};
use rharbour_runtime::pointer::Pointer;
use rharbour_runtime::{codepage, Value};
use std::io::Write;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

pub(crate) const FUNCTIONS: &[(&str, DbFn)] = &[
    // Harbour, hbwin.
    ("WIN_OLECLASSEXISTS", |vm, args, _| {
        let found = matches!(args.first(), Some(Value::String(name, _)) if vm.class_id(name).is_ok());
        Ok(Value::Logical(found))
    }),
    ("WIN_OLEERROR", |vm, _, _| Ok(Value::int_put(vm.ole.error.into()))),
    ("WIN_OLEERRORTEXT", |vm, args, _| {
        let code = args.first().and_then(whole).map_or(vm.ole.error, |n| n as Hresult);
        Ok(Value::string(match ole::error_name(code) {
            Some(name) => name.to_string(),
            None if code == ole::S_OK => String::new(),
            None => format!("0x{:08x}", code as u32),
        }))
    }),
    ("__OLEISDISP", |_, args, _| {
        Ok(Value::Logical(args.first().and_then(object_of).is_some()))
    }),
    ("__OLECREATEOBJECT", |vm, args, _| vm.ole_create(args, false)),
    ("__OLEGETACTIVEOBJECT", |vm, args, _| vm.ole_create(args, true)),
    ("__OLEENUMCREATE", Vm::ole_enum_create),
    ("__OLEENUMNEXT", Vm::ole_enum_next),
    ("__OLEGETNAMEID", Vm::ole_name_id),
    ("__OLEINVOKEMETHOD", |vm, args, out| vm.ole_invoke("__OLEINVOKEMETHOD", ole::METHOD, args, out)),
    ("__OLEINVOKEGET", |vm, args, out| vm.ole_invoke("__OLEINVOKEGET", ole::PROPERTY_GET, args, out)),
    ("__OLEINVOKEPUT", |vm, args, out| vm.ole_invoke("__OLEINVOKEPUT", ole::PROPERTY_PUT, args, out)),
    ("__OLEVARIANTNEW", Vm::ole_variant_new),
    ("__OLEVARIANTGETVALUE", |vm, args, out| match args.first().and_then(variant_of) {
        Some(variant) => vm.value_of(&variant.item(Order::FirstOutside), Style::Harbour(0), out),
        None => Err(ole_error(gen::ARG, 1017, 0, "__OLEVARIANTGETVALUE", args)),
    }),
    ("__OLEVARIANTGETTYPE", |_, args, _| match args.first().and_then(variant_of) {
        Some(variant) => Ok(Value::int_put(variant.vt().into())),
        None => Err(ole_error(gen::ARG, 1017, 0, "__OLEVARIANTGETTYPE", args)),
    }),
    ("__OLEVARIANTNULLDATE", |vm, args, _| Ok(flag(&mut vm.ole.null_date, args))),
    ("__OLEVARIANTNIL2NULL", |vm, args, _| Ok(flag(&mut vm.ole.nil_to_null, args))),
    ("__OLEMESSAGE", Vm::ole_message),
    ("__OLEINDEX", Vm::ole_index),
    // xHarbour, class TOleAuto.
    ("__TOLECREATE", Vm::tole_create),
    ("__TOLEHANDLE", |_, args, _| Ok(args.first().map_or(Value::Nil, share_address))),
    ("__TOLEADDRESS", |_, args, _| {
        let address = args.first().and_then(object_of).map(|o| o.address());
        Ok(address.map_or(Value::Nil, |a| Value::int_put(a as i64)))
    }),
    ("__TOLEMESSAGE", Vm::tole_message),
    ("__TOLEUSE", Vm::tole_use),
    ("__TOLEVALUE", Vm::tole_value),
    ("__TOLEENUMERATOR", Vm::tole_enumerator),
    ("CREATEOLEOBJECT", Vm::tole_create_raw),
    ("GETOLEOBJECT", Vm::tole_active_raw),
    ("OLEADDREF", |vm, args, _| {
        vm.ole.error = ole::S_OK;
        if let Some(object) = args.first().map(share_address).as_ref().and_then(object_of) {
            object.into_address();
        }
        Ok(Value::int_put(0))
    }),
    ("OLERELEASEOBJECT", |vm, args, _| {
        vm.ole.error = ole::S_OK;
        let address = args.first().map_or(0, address);
        // The caller gives up a reference it owns, as in xHarbour.
        unsafe { ole::release_address(address) };
        Ok(Value::int_put(0))
    }),
    ("OLEENUMERATE_ENUMERATE", |vm, args, out| {
        let next = args.first().and_then(|v| match v {
            Value::Pointer(p) => p.with(|e: &Enumerator| e.next(Order::LastOutside)).flatten(),
            _ => None,
        });
        match next {
            Some(item) => vm.value_of(&item, Style::XHarbour, out),
            // BREAK ends the loop.
            None => Err(Unwind::Break(Value::Nil).into()),
        }
    }),
    ("OLEENUMERATE_END", |_, args, _| {
        if let Some(Value::Pointer(p)) = args.first() {
            p.release();
        }
        Ok(Value::Nil)
    }),
    ("OLEERROR", |vm, _, _| Ok(Value::int_put(vm.ole.error.into()))),
    ("OLE2TXTERROR", |vm, _, _| Ok(Value::string(vm.ole_text()))),
    ("OLEEXCEPTIONSOURCE", |vm, _, _| Ok(vm.exception_part(|f| &f.source))),
    ("OLEEXCEPTIONDESCRIPTION", |vm, _, _| Ok(vm.exception_part(|f| &f.description))),
    ("OLESHOWEXCEPTION", |vm, _, _| {
        if vm.ole.error == ole::DISP_E_EXCEPTION {
            let part = |text: &Option<Vec<u16>>| text.clone().unwrap_or_default();
            let failure = &vm.ole.failure;
            ole::message_box(0, &part(&failure.description), &part(&failure.source), 0x10);
        }
        Ok(Value::Nil)
    }),
    ("OLEMESSAGEBOX", |_, args, _| {
        let text = |i: usize| match args.get(i) {
            Some(Value::String(s, _)) => ole::ansi_to_wide(s),
            _ => Vec::new(),
        };
        let window = args.first().map_or(0, address);
        let style = args.get(3).and_then(whole).unwrap_or(0) as u32;
        Ok(Value::int_put(ole::message_box(window, &text(1), &text(2), style).into()))
    }),
    ("OLEPTR2INT", |_, args, _| Ok(Value::int_put(args.first().map_or(0, address) as i64))),
    ("OLEANSITOWIDE", |_, args, _| match args.first() {
        Some(Value::String(text, _)) => {
            let wide = ole::ansi_to_wide(text);
            Ok(Value::string(wide.iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<u8>>()))
        }
        _ => Ok(Value::Nil),
    }),
    ("OLEWIDETOANSI", |_, args, _| match args.first() {
        Some(Value::String(text, _)) => {
            let wide: Vec<u16> = text.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            Ok(Value::string(ole::wide_to_ansi(&wide)))
        }
        _ => Ok(Value::Nil),
    }),
    ("ISOLEOBJECTREGISTERED", |vm, args, _| Ok(vm.is_ole_class(args, false))),
    ("ISOLEOBJECTACTIVE", |vm, args, _| Ok(vm.is_ole_class(args, true))),
    ("HB_OLEINIT", |_, _, _| Ok(Value::Nil)),
];

/// How values and errors look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Style {
    /// Text in the code page of the program, new objects of the class with
    /// this handle (0: `win_oleAuto`).
    Harbour(u16),
    /// Text in the code page of Windows, objects of `TOleAuto`.
    XHarbour,
}

impl Style {
    fn order(self) -> Order {
        match self {
            Style::Harbour(_) => Order::FirstOutside,
            Style::XHarbour => Order::LastOutside,
        }
    }
}

/// State of OLE in a program.
pub(crate) struct State {
    /// Result of the last operation.
    error: Hresult,
    failure: Failure,
    /// `__oleVariantNil2Null()`, `__oleVariantNullDate()`.
    nil_to_null: bool,
    null_date: bool,
    /// Arrays of bytes that `TOleAuto` returned as strings; given back
    /// unchanged they are arrays of bytes again.
    bytes: Vec<Weak<[u8]>>,
    /// The program has had objects.
    used: bool,
    /// Something was done with objects since the last collection.
    active: bool,
    /// Values are being built that nothing refers to yet.
    pub(crate) building: u32,
    calls: u32,
    collected: Instant,
    gap: Duration,
}

/// Released objects are looked for at most this often.
const GAP: Duration = Duration::from_millis(100);

impl State {
    pub(crate) fn new() -> Self {
        State {
            error: ole::S_OK,
            failure: Failure::default(),
            nil_to_null: false,
            null_date: false,
            bytes: Vec::new(),
            used: false,
            active: false,
            building: 0,
            calls: 0,
            collected: Instant::now(),
            gap: GAP,
        }
    }

    /// Is it time to collect garbage for the sake of the objects? Values
    /// have no counts of references here, so an object the program does
    /// not use any more, such as Excel, ends with the next collection.
    pub(crate) fn due(&mut self) -> bool {
        if !self.used || !self.active {
            return false;
        }
        self.calls = self.calls.wrapping_add(1);
        self.calls % 256 == 0 && self.collected.elapsed() >= self.gap && ole::live() > 0
    }

    /// The same before the program waits for a key.
    pub(crate) fn waiting(&self) -> bool {
        self.active && ole::live() > 0
    }

    pub(crate) fn collected(&mut self, took: Duration) {
        self.active = false;
        self.collected = Instant::now();
        self.gap = GAP.max(took * 20);
    }
}

fn whole(value: &Value) -> Option<i64> {
    match value {
        Value::Int { value, .. } => Some(*value),
        Value::Double { value, .. } => Some(*value as i64),
        _ => None,
    }
}

/// Address in a pointer or a number.
fn address(value: &Value) -> usize {
    match value {
        Value::Pointer(p) => p.address(),
        other => whole(other).unwrap_or(0) as usize,
    }
}

fn object_of(value: &Value) -> Option<Object> {
    match value {
        Value::Pointer(p) => p.with(Object::clone),
        _ => None,
    }
}

fn variant_of(value: &Value) -> Option<Variant> {
    match value {
        Value::Pointer(p) => p.with(Variant::clone),
        _ => None,
    }
}

fn handle(object: Object) -> Value {
    Value::Pointer(Rc::new(Pointer::owning(object.address(), object)))
}

/// A handle with a reference of its own from a handle or an address.
fn share_address(value: &Value) -> Value {
    if let Some(object) = object_of(value) {
        return handle(object);
    }
    // The program vouches for the address, as in xHarbour.
    unsafe { ole::from_address(address(value)) }.map_or(Value::Nil, handle)
}

fn flag(flag: &mut bool, args: &[Value]) -> Value {
    let old = *flag;
    if let Some(Value::Logical(new)) = args.first() {
        *flag = *new;
    }
    Value::Logical(old)
}

/// `hb_errRT_OLE()`.
fn ole_error(gen_code: u16, sub_code: u16, result: Hresult, operation: &str, args: &[Value]) -> Fault {
    let mut error = RtError::base(gen_code, sub_code, operation, args);
    error.subsystem = "WINOLE";
    error.os_code = result as u32;
    error.into()
}

/// The same for an exception of the object.
fn failure_error(gen_code: u16, sub_code: u16, failure: &Failure, operation: &str, args: &[Value]) -> Fault {
    let mut error = RtError::base(gen_code, sub_code, operation, args);
    error.subsystem = "WINOLE";
    error.os_code = failure.result as u32;
    if let Some(text) = ole::exception_text(failure, ole::wide_to_ansi) {
        error.native = Some(Box::new(Native {
            subsystem: None,
            description: Some(text),
            file_name: failure.source.as_deref().map(ole::wide_to_ansi),
        }));
    }
    error.into()
}

impl Vm {
    fn wide(&self, text: &[u8], style: Style) -> Vec<u16> {
        match style {
            Style::Harbour(_) => {
                let utf8 = codepage::to_utf8(self.settings.codepage, text);
                String::from_utf8_lossy(&utf8).encode_utf16().collect()
            }
            Style::XHarbour => ole::ansi_to_wide(text),
        }
    }

    /// Notes the outcome of an operation.
    fn ole_done<T>(&mut self, result: Result<T, Failure>) -> Result<T, Failure> {
        self.ole.active = true;
        match &result {
            Ok(_) => self.ole.error = ole::S_OK,
            Err(failure) => {
                self.ole.error = failure.result;
                self.ole.failure = failure.clone();
            }
        }
        result
    }

    /// `Ole2TxtError()`.
    fn ole_text(&self) -> &'static str {
        match self.ole.error {
            ole::S_OK => "S_OK",
            code => ole::error_name(code).unwrap_or("Unknown error"),
        }
    }

    fn exception_part(&self, part: impl Fn(&Failure) -> &Option<Vec<u16>>) -> Value {
        match part(&self.ole.failure) {
            Some(text) if self.ole.error == ole::DISP_E_EXCEPTION => Value::string(ole::wide_to_ansi(text)),
            _ => Value::Nil,
        }
    }

    // ----- values ----------------------------------------------------------

    fn item_of(&mut self, value: &Value, style: Style, out: &mut dyn Write) -> Result<Item, Fault> {
        let harbour = style != Style::XHarbour;
        let null_date = !harbour || self.ole.null_date;
        Ok(match self.read(value) {
            Value::Nil if harbour && self.ole.nil_to_null => Item::Null,
            Value::Logical(v) => Item::Bool(v),
            Value::Int { value, .. } => Item::Int(value),
            Value::Double { value, .. } => Item::Double(value),
            Value::String(text, _) => {
                let known = |b: &Weak<[u8]>| std::ptr::addr_eq(b.as_ptr(), Rc::as_ptr(&text));
                if !harbour && self.ole.bytes.iter().any(known) {
                    Item::Bytes(text.to_vec())
                } else {
                    Item::Text(self.wide(&text, style))
                }
            }
            Value::Date(0) | Value::Timestamp { julian: 0, millis: 0 } if null_date => Item::Null,
            Value::Date(julian) => Item::Date(ole::date_from(julian, 0)),
            Value::Timestamp { julian, millis } => Item::Date(ole::date_from(julian, millis)),
            Value::Array(array) => {
                let mut items = Vec::new();
                for value in self.heap.items(array).to_vec() {
                    items.push(self.item_of(&value, style, out)?);
                }
                Item::Array { vt: vt::VARIANT, items }
            }
            pointer @ Value::Pointer(_) => match object_of(&pointer) {
                Some(object) => Item::Object(object),
                None => match variant_of(&pointer) {
                    Some(variant) => Item::Variant(variant),
                    None if harbour => Item::Empty,
                    None => Item::Pointer(address(&pointer)),
                },
            },
            object @ Value::Object(_) => {
                if let Some(object) = self.dispatch(&object, out)? {
                    Item::Object(object)
                } else if self.has_message(&object, "VT") && self.has_message(&object, "VALUE") {
                    self.wrapped(object, style, out)?
                } else {
                    Item::Empty
                }
            }
            _ => Item::Empty,
        })
    }

    /// The value of a `VTWrapper` or `VTArrayWrapper`.
    fn wrapped(&mut self, object: Value, style: Style, out: &mut dyn Write) -> Result<Item, Fault> {
        let wanted = self.send_message(object.clone(), "VT", &[], out)?;
        let value = self.send_message(object, "VALUE", &[], out)?;
        let item = self.item_of(&value, style, out)?;
        let wanted = whole(&wanted).unwrap_or(0) as u16 & !vt::BYREF;
        if let (vt::UNKNOWN, Value::Pointer(pointer)) = (wanted, &value) {
            if let Some(Item::Unknown(object)) = pointer.with(Item::clone) {
                return Ok(Item::Unknown(object));
            }
        }
        Ok(Variant::new(wanted, Some(&item), &[]).map_or(item, Item::Variant))
    }

    /// The object of COM in an instance of one of the classes.
    fn dispatch(&mut self, value: &Value, out: &mut dyn Write) -> Result<Option<Object>, Fault> {
        if matches!(value, Value::Object(_)) && self.has_message(value, "__HOBJ") {
            let handle = self.send_message(value.clone(), "__HOBJ", &[], out)?;
            return Ok(object_of(&handle));
        }
        Ok(object_of(value))
    }

    fn value_of(&mut self, item: &Item, style: Style, out: &mut dyn Write) -> Result<Value, Fault> {
        self.ole.building += 1;
        let value = self.build(item, style, out);
        self.ole.building -= 1;
        value
    }

    fn build(&mut self, item: &Item, style: Style, out: &mut dyn Write) -> Result<Value, Fault> {
        Ok(match item {
            Item::Empty | Item::Null => Value::Nil,
            Item::Bool(v) => Value::Logical(*v),
            Item::Int(v) => Value::int_put(*v),
            Item::Double(v) => Value::double(*v, self.settings.decimals),
            Item::Text(text) => match style {
                Style::Harbour(_) => {
                    let utf8 = String::from_utf16_lossy(text);
                    Value::string(codepage::from_utf8(self.settings.codepage, utf8.as_bytes()))
                }
                Style::XHarbour => Value::string(ole::wide_to_ansi(text)),
            },
            Item::Bytes(bytes) => {
                let value = Value::string(bytes.clone());
                if let (Style::XHarbour, Value::String(text, _)) = (style, &value) {
                    self.ole.bytes.retain(|b| b.strong_count() > 0);
                    self.ole.bytes.push(Rc::downgrade(text));
                }
                value
            }
            Item::Date(date) => match ole::date_to(*date) {
                (julian, 0) => Value::Date(julian),
                (julian, millis) => Value::Timestamp { julian, millis },
            },
            Item::Object(object) => self.ole_instance(object, style, out)?,
            Item::Unknown(object) if style == Style::XHarbour => {
                let pointer = Pointer::owning(object.address(), item.clone());
                let args = [Value::int_put(vt::UNKNOWN.into()), Value::Pointer(Rc::new(pointer))];
                self.call_named("VTWRAPPER", &args, out)?
            }
            Item::Error(code) if style != Style::XHarbour => Value::int_put((*code).into()),
            Item::Unknown(_) | Item::Error(_) => Value::Nil,
            Item::Pointer(address) if style == Style::XHarbour => {
                Value::Pointer(Rc::new(Pointer::new(*address)))
            }
            Item::Pointer(_) => Value::Nil,
            Item::Variant(variant) => self.build(&variant.item(style.order()), style, out)?,
            Item::Array { vt: element, items } => {
                let mut values = Vec::with_capacity(items.len());
                for item in items {
                    values.push(self.build(item, style, out)?);
                }
                let array = self.heap.array(values);
                if style == Style::XHarbour && *element != vt::VARIANT {
                    let args = [Value::int_put((*element).into()), array];
                    self.call_named("VTARRAYWRAPPER", &args, out)?
                } else {
                    array
                }
            }
        })
    }

    /// An instance of the class of the style for an object of COM.
    fn ole_instance(&mut self, object: &Object, style: Style, out: &mut dyn Write) -> Result<Value, Fault> {
        self.ole.used = true;
        let address = object.address();
        let class = match style {
            Style::Harbour(0) => "WIN_OLEAUTO",
            Style::XHarbour => "TOLEAUTO",
            Style::Harbour(class) => {
                let instance = self.instance(class)?;
                self.send_message(instance.clone(), "___HOBJ", &[handle(object.clone())], out)?;
                return Ok(instance);
            }
        };
        let instance = self.call_named(class, &[], out)?;
        self.send_message(instance.clone(), "___HOBJ", &[handle(object.clone())], out)?;
        if style == Style::XHarbour {
            let name = Value::string(address.to_string());
            self.send_message(instance.clone(), "_CCLASSNAME", &[name], out)?;
        }
        Ok(instance)
    }

    // ----- calls -----------------------------------------------------------

    /// `Self`, the message and the arguments of the running method.
    fn method_call(&self) -> (Value, String, Vec<Value>) {
        let Some(frame) = self.visible_frame() else {
            return (Value::Nil, String::new(), Vec::new());
        };
        let message = frame.message.as_deref().unwrap_or("").to_string();
        let args = (0..frame.argc).map(|i| self.raw_param(i)).collect();
        (frame.this.clone(), message, args)
    }

    fn arguments(
        &mut self,
        raw: &[Value],
        by_ref: bool,
        style: Style,
        out: &mut dyn Write,
    ) -> Result<Vec<Argument>, Fault> {
        raw.iter()
            .map(|value| {
                Ok(Argument {
                    item: self.item_of(value, style, out)?,
                    by_ref: by_ref && matches!(value, Value::Ref(_)),
                })
            })
            .collect()
    }

    /// Variables passed by reference get what the object left in them.
    fn store(&mut self, raw: &[Value], args: &[Argument], style: Style, out: &mut dyn Write) -> Result<(), Fault> {
        for (value, arg) in raw.iter().zip(args) {
            if let (true, Value::Ref(cell)) = (arg.by_ref, value) {
                let new = self.value_of(&arg.item, style, out)?;
                self.heap.set_cell(*cell, new);
            }
        }
        Ok(())
    }

    /// The object of `Self`, or the error of a bad handle.
    fn own_object(&mut self, this: &Value, message: &str, args: &[Value], out: &mut dyn Write) -> Result<Object, Fault> {
        match self.dispatch(this, out)? {
            Some(object) => Ok(object),
            None => {
                let args: Vec<Value> = args.iter().map(|v| self.read(v)).collect();
                Err(ole_error(gen::ARG, 1001, 0, message, &args))
            }
        }
    }

    fn id_of(&mut self, object: &Object, names: &[Vec<u16>]) -> Result<Vec<i32>, Hresult> {
        let ids = object.ids(names).map_err(Failure::from);
        self.ole_done(ids).map_err(|failure| failure.result)
    }

    /// A message of `win_oleAuto`: `_NAME` with arguments sets a property,
    /// anything else calls a method or reads a property. A hash as the
    /// first argument holds arguments by name.
    fn ole_message(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let (this, message, raw) = self.method_call();
        let object = self.own_object(&this, &message, &raw, out)?;
        let style = Style::Harbour(self.class_handle(&this));
        let values: Vec<Value> = raw.iter().map(|v| self.read(v)).collect();
        let name = ole::ansi_to_wide(message.as_bytes());
        if let (Some(property), Some(last)) = (message.strip_prefix('_'), values.last()) {
            if let Ok(ids) = self.id_of(&object, &[ole::ansi_to_wide(property.as_bytes())]) {
                let mut args = self.arguments(&raw, false, style, out)?;
                let done = self.put(&object, ids[0], &mut args, style);
                return match done {
                    Ok(()) => Ok(last.clone()),
                    Err(failure) => Err(failure_error(gen::ARG, 1006, &failure, &message, &values)),
                };
            }
        }
        let (names, positional) = match values.first() {
            Some(Value::Hash(hash)) => {
                let hash = self.heap.hash(*hash);
                let pairs: Vec<(Value, Value)> = (0..hash.len())
                    .map(|i| (hash.keys()[i].clone(), hash.value_at(i).clone()))
                    .collect();
                (pairs, 1)
            }
            _ => (Vec::new(), 0),
        };
        let mut all = vec![name];
        let mut named = Vec::new();
        for (key, value) in &names {
            let Value::String(key, _) = key else { continue };
            all.push(self.wide(key, style));
            named.push(self.item_of(value, style, out)?);
        }
        let ids = match self.id_of(&object, &all) {
            Ok(ids) => ids,
            Err(result) => {
                let (gen_code, sub_code, name) = match message.strip_prefix('_') {
                    Some(name) => (gen::NOVARMETHOD, 1008, name),
                    None => (gen::NOMETHOD, 1009, &*message),
                };
                return Err(ole_error(gen_code, sub_code, result, name, &values));
            }
        };
        let named: Vec<(i32, Item)> = ids[1..].iter().copied().zip(named).collect();
        let raw = &raw[positional..];
        let mut args = self.arguments(raw, true, style, out)?;
        let get = ole::METHOD | ole::PROPERTY_GET;
        let result = object.invoke(ids[0], get, &mut args, &named, style.order());
        let result = self.ole_done(result);
        self.store(raw, &args, style, out)?;
        match result {
            Ok(item) => self.value_of(&item, style, out),
            Err(failure) => Err(failure_error(gen::ARG, 1007, &failure, &message, &values)),
        }
    }

    /// Sets a property; an object is given by reference if the property
    /// takes it.
    fn put(&mut self, object: &Object, id: i32, args: &mut [Argument], style: Style) -> Result<(), Failure> {
        let by_ref = matches!(args.last(), Some(Argument { item: Item::Object(_), .. }));
        let mut result = Err(Failure::from(ole::DISP_E_MEMBERNOTFOUND));
        if by_ref {
            result = object.invoke(id, ole::PROPERTY_PUT_REF, args, &[], style.order());
        }
        if matches!(&result, Err(f) if f.result == ole::DISP_E_MEMBERNOTFOUND) {
            result = object.invoke(id, ole::PROPERTY_PUT, args, &[], style.order());
        }
        self.ole_done(result).map(|_| ())
    }

    /// `[]` of `win_oleAuto`: the default property.
    fn ole_index(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let (this, _, raw) = self.method_call();
        let values: Vec<Value> = raw.iter().map(|v| self.read(v)).collect();
        let object = self.own_object(&this, "__OPINDEX", &raw, out)?;
        let style = Style::Harbour(self.class_handle(&this));
        let assign = raw.len() > 1;
        let mut args = self.arguments(&raw, !assign, style, out)?;
        let flags = if assign {
            ole::PROPERTY_PUT
        } else {
            ole::METHOD | ole::PROPERTY_GET
        };
        let result = object.invoke(ole::DISPID_VALUE, flags, &mut args, &[], style.order());
        let result = self.ole_done(result);
        self.store(&raw, &args, style, out)?;
        let failure = match result {
            Ok(_) if assign => return Ok(values.last().cloned().unwrap_or(Value::Nil)),
            Ok(item) => return self.value_of(&item, style, out),
            Err(failure) => failure,
        };
        if object.enumerator().is_err() {
            return Err(failure_error(gen::ARG, 1016, &failure, "", &values));
        }
        let access = if assign { "array assign" } else { "array access" };
        let mut error = RtError::base(gen::BOUND, 1016, "", &values).with_description(access);
        error.subsystem = "WINOLE";
        error.os_code = failure.result as u32;
        if let Some(source) = &failure.source {
            error.file_name = String::from_utf16_lossy(source).into();
        }
        Err(error.into())
    }

    /// `__oleInvokeMethod()`, `__oleInvokeGet()` and `__oleInvokePut()`:
    /// `( oObject | hObject, cName | nId, … )`.
    fn ole_invoke(&mut self, name: &str, flags: u16, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let raw = self.raw_args();
        let target = args.first().cloned().unwrap_or(Value::Nil);
        let Some(object) = self.dispatch(&target, out)? else {
            return Err(ole_error(gen::ARG, 1001, 0, name, args));
        };
        let style = Style::Harbour(self.class_handle(&target));
        let id = match args.get(1) {
            Some(Value::String(member, _)) => {
                let wide = self.wide(member, style);
                match self.id_of(&object, &[wide]) {
                    Ok(ids) => ids[0],
                    Err(result) => {
                        let member = String::from_utf8_lossy(member);
                        return Err(ole_error(gen::NOMETHOD, 1009, result, &member, args));
                    }
                }
            }
            other => other.and_then(whole).unwrap_or(0) as i32,
        };
        let raw = raw.get(2..).unwrap_or(&[]);
        let put = flags == ole::PROPERTY_PUT;
        let mut arguments = self.arguments(raw, !put, style, out)?;
        let result = object.invoke(id, flags, &mut arguments, &[], style.order());
        let result = self.ole_done(result);
        self.store(raw, &arguments, style, out)?;
        match result {
            Ok(item) => self.value_of(&item, style, out),
            Err(failure) => Err(failure_error(gen::ARG, 1007, &failure, name, args)),
        }
    }

    /// `__oleGetNameId( hObject, cName )`: the number of a member.
    fn ole_name_id(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let target = args.first().cloned().unwrap_or(Value::Nil);
        let Some(object) = self.dispatch(&target, out)? else {
            return Err(ole_error(gen::ARG, 1001, 0, "__OLEGETNAMEID", args));
        };
        let Some(Value::String(name, _)) = args.get(1) else {
            return Ok(Value::Nil);
        };
        let name = self.wide(name, Style::Harbour(0));
        Ok(self.id_of(&object, &[name]).map_or(Value::Nil, |ids| Value::int_put(ids[0].into())))
    }

    // ----- creation ----------------------------------------------------------

    fn class_id(&self, name: &[u8]) -> Result<[u8; 16], Hresult> {
        ole::class_id(&ole::ansi_to_wide(name))
    }

    /// The object of `( cName | cClsId, [cInterface], [cLicense] )`.
    fn open_object(&mut self, args: &[Value], active: bool) -> Result<Object, Hresult> {
        ole::initialize();
        let text = |i: usize| match args.get(i) {
            Some(Value::String(s, _)) => Some(s.to_vec()),
            _ => None,
        };
        let opened = (|| {
            let name = text(0).ok_or(ole::CO_E_CLASSSTRING)?;
            let class = self.class_id(&name)?;
            let interface = match text(1) {
                Some(id) if id.first() == Some(&b'{') => Some(self.class_id(&id)?),
                Some(id) => id.try_into().ok(),
                None => None,
            };
            if active {
                ole::active(&class, interface.as_ref())
            } else {
                let license = text(2).map(|key| ole::ansi_to_wide(&key));
                ole::create(&class, interface.as_ref(), license.as_deref())
            }
        })();
        self.ole.used |= opened.is_ok();
        self.ole_done(opened.map_err(Failure::from)).map_err(|f| f.result)
    }

    fn ole_create(&mut self, args: &[Value], active: bool) -> Result<Value, Fault> {
        let args = &args[..args.len().min(2)];
        Ok(self.open_object(args, active).map_or(Value::Nil, handle))
    }

    fn ole_enum_create(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let name = "__OLEENUMCREATE";
        let Some(object) = args.first().and_then(object_of) else {
            return Err(ole_error(gen::ARG, 1001, 0, name, args));
        };
        if matches!(args.get(1), Some(Value::Logical(true))) {
            self.ole.error = ole::S_OK;
            return Err(ole_error(gen::UNSUPPORTED, 1003, 0, name, args));
        }
        let list = object.enumerator().map_err(Failure::from);
        match self.ole_done(list) {
            Ok(list) => Ok(Value::Pointer(Rc::new(Pointer::owning(1, list)))),
            Err(failure) => Err(ole_error(gen::ARG, 1005, failure.result, name, args)),
        }
    }

    /// `__oleEnumNext( hEnum, @lContinue, nClass )`.
    fn ole_enum_next(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let next = match args.first() {
            Some(Value::Pointer(p)) => p.with(|e: &Enumerator| e.next(Order::FirstOutside)),
            _ => None,
        };
        let Some(next) = next else {
            return Err(ole_error(gen::ARG, 1002, 0, "__OLEENUMNEXT", args));
        };
        self.ole.active = true;
        self.set_ref_arg(1, Value::Logical(next.is_some()));
        let class = args.get(2).and_then(whole).unwrap_or(0) as u16;
        match next {
            Some(item) => self.value_of(&item, Style::Harbour(class), out),
            None => Ok(Value::Nil),
        }
    }

    /// `__oleVariantNew( nType, [xInit], [nDim, …] )`.
    fn ole_variant_new(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let wanted = args.first().and_then(whole).unwrap_or(0) as u16;
        let item = match args.get(1) {
            None | Some(Value::Nil) => None,
            // Elements of an array from the bytes of a string.
            Some(Value::String(text, _)) if wanted & vt::ARRAY != 0 => Some(Item::Bytes(text.to_vec())),
            Some(value) => Some(self.item_of(value, Style::Harbour(0), out)?),
        };
        let dims: Vec<u32> = args.iter().skip(2).map(|v| whole(v).unwrap_or(0) as u32).collect();
        match Variant::new(wanted, item.as_ref(), &dims) {
            Some(variant) => Ok(Value::Pointer(Rc::new(Pointer::owning(1, variant)))),
            None => Err(ole_error(gen::ARG, 1018, 0, "__OLEVARIANTNEW", args)),
        }
    }

    // ----- TOleAuto ----------------------------------------------------------

    /// `__TOleCreate( cClass, [cInterface], [cLicense], lActive )`.
    fn tole_create(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let active = matches!(args.get(3), Some(Value::Logical(true)));
        Ok(self.open_object(args, active).map_or(Value::Nil, handle))
    }

    fn raw_object(&mut self, args: &[Value], active: bool) -> Result<Value, Fault> {
        let address = match self.open_object(args, active) {
            Ok(object) => object.into_address(),
            _ if active => return Ok(Value::Nil),
            _ => 0,
        };
        Ok(Value::int_put(address as i64))
    }

    fn tole_create_raw(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        self.raw_object(args, false)
    }

    fn tole_active_raw(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        self.raw_object(args, true)
    }

    /// `IsOleObjectRegistered()` and `IsOleObjectActive()`: `( cName |
    /// cClsId, [@cOther] )`.
    fn is_ole_class(&mut self, args: &[Value], active: bool) -> Value {
        let Some(Value::String(name, _)) = args.first() else {
            return Value::Logical(false);
        };
        let Ok(class) = self.class_id(name) else {
            return Value::Logical(false);
        };
        let other = if name.first() == Some(&b'{') {
            ole::class_name(&class)
        } else {
            ole::id_text(&class)
        };
        let Some(other) = other else {
            return Value::Logical(false);
        };
        self.set_ref_arg(1, Value::string(ole::wide_to_ansi(&other)));
        ole::initialize();
        Value::Logical(!active || ole::active(&class, None).is_ok())
    }

    /// The error of a failed message. The value of the error block stands
    /// for the result.
    fn tole_error(&mut self, this: &Value, message: &str, raw: &[Value], out: &mut dyn Write) -> Fault {
        let subsystem = match self.send_message(this.clone(), "CCLASSNAME", &[], out) {
            Ok(Value::String(name, _)) => Some(name.to_vec()),
            Ok(_) => Some(Vec::new()),
            Err(fault) => return fault,
        };
        let values: Vec<Value> = raw.iter().map(|v| self.read(v)).collect();
        // EG_OLEEXECPTION
        let mut error = RtError::base(1001, self.ole.error as u16, message, &values)
            .with_flags(flags::CAN_SUBSTITUTE)
            .with_description(self.ole_text());
        let description = match &self.ole.failure.description {
            Some(text) if self.ole.error == ole::DISP_E_EXCEPTION => Some(ole::wide_to_ansi(text)),
            _ => None,
        };
        error.native = Some(Box::new(Native {
            subsystem,
            description,
            file_name: None,
        }));
        error.into()
    }

    /// Number of a member by the message, and whether it was `_NAME`.
    fn tole_id(&mut self, object: &Object, message: &str, argc: usize) -> Result<(i32, bool), Hresult> {
        if let (Some(name), true) = (message.strip_prefix('_'), argc > 0) {
            if let Ok(ids) = self.id_of(object, &[ole::ansi_to_wide(name.as_bytes())]) {
                return Ok((ids[0], true));
            }
        }
        let ids = self.id_of(object, &[ole::ansi_to_wide(message.as_bytes())])?;
        Ok((ids[0], false))
    }

    /// Uses a member in one way. Setting tries by reference first when the
    /// first argument is a variable by reference or an array.
    fn tole_invoke(
        &mut self,
        object: &Object,
        id: i32,
        flags: u16,
        raw: &[Value],
        out: &mut dyn Write,
    ) -> Result<Option<Item>, Fault> {
        let style = Style::XHarbour;
        let mut args = self.arguments(raw, true, style, out)?;
        let mut result = Err(Failure::from(ole::E_FAIL));
        if flags == ole::PROPERTY_PUT {
            let first = raw.first().map(|v| self.read(v));
            if matches!(raw.first(), Some(Value::Ref(_))) || matches!(first, Some(Value::Array(_))) {
                result = object.invoke(id, ole::PROPERTY_PUT_REF, &mut args, &[], style.order());
            }
        }
        if result.is_err() {
            result = object.invoke(id, flags, &mut args, &[], style.order());
        }
        let result = self.ole_done(result);
        self.store(raw, &args, style, out)?;
        Ok(result.ok())
    }

    /// A message of `TOleAuto`: tried as setting a property (`_NAME`), a
    /// method, reading a property and setting a property, then the same on
    /// the object of the default property. The error tells about the
    /// member, not that it cannot be used in the other ways.
    fn tole_message(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let (this, message, raw) = self.method_call();
        let Some(mut object) = self.dispatch(&this, out)? else {
            self.ole.error = ole::E_FAIL;
            return Err(self.tole_error(&this, &message, &raw, out));
        };
        let mut first_error = None;
        loop {
            let mut told: Option<(Hresult, Failure)> = None;
            if let Ok((id, assign)) = self.tole_id(&object, &message, raw.len()) {
                let ways: &[u16] = match (assign, raw.is_empty()) {
                    (true, _) => &[ole::PROPERTY_PUT, ole::METHOD, ole::PROPERTY_GET],
                    (false, true) => &[ole::METHOD, ole::PROPERTY_GET],
                    (false, false) => &[ole::METHOD, ole::PROPERTY_GET, ole::PROPERTY_PUT],
                };
                for &way in ways {
                    let Some(item) = self.tole_invoke(&object, id, way, &raw, out)? else {
                        if self.ole.error != ole::DISP_E_MEMBERNOTFOUND {
                            told.get_or_insert((self.ole.error, self.ole.failure.clone()));
                        }
                        continue;
                    };
                    if way == ole::PROPERTY_PUT {
                        return Ok(self.read(&raw[0]));
                    }
                    let value = self.value_of(&item, Style::XHarbour, out)?;
                    if matches!(item, Item::Object(_)) {
                        self.name_result(&this, &message, &value, out)?;
                    }
                    return Ok(value);
                }
            }
            if first_error.is_some() {
                break;
            }
            first_error = told.or(Some((self.ole.error, self.ole.failure.clone())));
            let get = ole::PROPERTY_GET;
            match object.invoke(ole::DISPID_VALUE, get, &mut [], &[], Order::LastOutside) {
                Ok(Item::Object(default)) => object = default,
                _ => break,
            }
        }
        if let Some((error, failure)) = first_error {
            self.ole.error = error;
            self.ole.failure = failure;
        }
        Err(self.tole_error(&this, &message, &raw, out))
    }

    /// An object got from `A.B` by `C` is of class `A.B:C`.
    fn name_result(&mut self, this: &Value, message: &str, value: &Value, out: &mut dyn Write) -> Result<(), Fault> {
        let mut name = match self.send_message(this.clone(), "CCLASSNAME", &[], out)? {
            Value::String(name, _) => name.to_vec(),
            _ => Vec::new(),
        };
        name.push(b':');
        name.extend_from_slice(message.as_bytes());
        self.send_message(value.clone(), "_CCLASSNAME", &[Value::string(name)], out)?;
        Ok(())
    }

    /// `__TOleUse( nHow )`: the methods `Invoke()`, `Get()` and `Set()` of
    /// `( cName, … )`; NIL when it fails, `OleError()` tells why.
    fn tole_use(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let (this, _, raw) = self.method_call();
        let way = args.first().and_then(whole).unwrap_or(1) as u16;
        let name = match raw.first().map(|v| self.read(v)) {
            Some(Value::String(name, _)) => String::from_utf8_lossy(&name).into_owned(),
            _ => return Ok(Value::Nil),
        };
        let Some(object) = self.dispatch(&this, out)? else {
            return Ok(Value::Nil);
        };
        let Ok((id, _)) = self.tole_id(&object, &name, raw.len()) else {
            return Ok(Value::Nil);
        };
        match self.tole_invoke(&object, id, way, &raw[1..], out)? {
            Some(item) => self.value_of(&item, Style::XHarbour, out),
            None => Ok(Value::Nil),
        }
    }

    /// `OleValue` and its assignment.
    fn tole_value(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let (this, message, raw) = self.method_call();
        let assign = message.starts_with('_');
        let way = if assign { ole::PROPERTY_PUT } else { ole::PROPERTY_GET };
        let args = if assign { &raw[..] } else { &[] };
        let result = match self.dispatch(&this, out)? {
            Some(object) => self.tole_invoke(&object, ole::DISPID_VALUE, way, args, out)?,
            None => None,
        };
        match result {
            Some(_) if assign => Ok(raw.first().map_or(Value::Nil, |v| self.read(v))),
            Some(item) => self.value_of(&item, Style::XHarbour, out),
            None => Err(self.tole_error(&this, &message, &raw, out)),
        }
    }

    fn tole_enumerator(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let (this, message, raw) = self.method_call();
        let list = match self.dispatch(&this, out)? {
            Some(object) => object.enumerator(),
            None => Err(ole::E_FAIL),
        };
        match self.ole_done(list.map_err(Failure::from)) {
            Ok(list) => Ok(Value::Pointer(Rc::new(Pointer::owning(1, list)))),
            Err(_) => Err(self.tole_error(&this, &message, &raw, out)),
        }
    }

    // ----- the end -----------------------------------------------------------

    /// Releases the objects the program still has and ends OLE.
    pub(crate) fn close_ole(&mut self) {
        if !self.ole.used {
            ole::uninitialize();
            return;
        }
        let release = |value: &mut Value| {
            if let Value::Pointer(pointer) = value {
                if pointer.with(|_: &Object| ()).is_some()
                    || pointer.with(|_: &Enumerator| ()).is_some()
                    || pointer.with(|_: &Variant| ()).is_some()
                    || pointer.with(|_: &Item| ()).is_some()
                {
                    pointer.release();
                }
            }
        };
        self.stack.iter_mut().for_each(release);
        self.statics.iter_mut().for_each(release);
        release(&mut self.ret);
        self.heap.for_each_value(release);
        ole::uninitialize();
    }
}
