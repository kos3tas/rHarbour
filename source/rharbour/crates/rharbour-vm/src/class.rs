//! The class engine, after xHarbour's `source/vm/classes.c`.
//!
//! A class is a table of messages. An instance holds the class handle and
//! its instance variables; the methods of a class are ordinary functions
//! that run with the object as `Self` (`QSelf()`). A class made with
//! superclasses starts with copies of their messages, the instance
//! variables of each superclass following those of the previous one, as
//! `hb_clsNew()` does. The library classes (`HBClass`, `HBObject`) and
//! `hbclass.ch` build on the functions here.

use crate::db::DbFn;
use crate::{Fault, Target, Vm};
use rharbour_runtime::error::{gen, Class};
use rharbour_runtime::{ObjectRef, RtError, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::io::Write;
use std::rc::Rc;

/// Message kinds of `__ClsAddMsg()` (`hboo.ch`).
pub(crate) mod msg {
    pub const METHOD: i64 = 0;
    pub const DATA: i64 = 1;
    pub const CLASSDATA: i64 = 2;
    pub const INLINE: i64 = 3;
    pub const VIRTUAL: i64 = 4;
    pub const SUPER: i64 = 5;
    pub const ONERROR: i64 = 6;
    pub const DESTRUCTOR: i64 = 7;
    /// `HB_OO_PROPERTY` added to DATA or CLASSDATA: the message and its
    /// `_` assignment.
    pub const PROPERTY: i64 = 9;
    pub const CLASSPROPERTY: i64 = 10;
    pub const DELEGATE: i64 = 11;
}

/// Message scopes (`HB_OO_CLSTP_*`).
pub(crate) mod scope {
    pub const EXPORTED: u16 = 1;
    pub const PUBLISHED: u16 = 2;
    pub const CTOR: u16 = 16;
    pub const PROTECTED: u16 = 4;
    pub const HIDDEN: u16 = 8;
    pub const READONLY: u16 = 32;
    pub const SHARED: u16 = 64;
    pub const SUPER: u16 = 256;
    pub const SYNC: u16 = 1024;
}

/// A function of a code unit: (unit, function index).
pub(crate) type FuncId = (u32, u32);

/// What a message does (the `pFunction` of xHarbour's `METHOD`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Handler {
    /// A function called with the object as `Self`: its global symbol.
    Method(u32),
    GetData,
    SetData,
    GetClsData,
    SetClsData,
    GetShrData,
    SetShrData,
    Inline,
    Virtual,
    /// A super object of class `Method::class`.
    Super,
    OnError(u32),
    Destructor(u32),
    /// Sends message `is` (the same message when `None`) to the object
    /// that message `to` returns, to the stored object or to `Self`.
    Delegate {
        is: Option<Rc<str>>,
        to: Option<Rc<str>>,
    },
}

impl Handler {
    /// Whether the message only reads a variable.
    pub(crate) fn is_data(&self) -> bool {
        matches!(
            self,
            Handler::GetData | Handler::GetClsData | Handler::GetShrData | Handler::Super
        )
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Method {
    pub message: Rc<str>,
    pub handler: Handler,
    /// Kind given to `__ClsAddMsg()` (for `__ClsModMsg()`).
    pub kind: i64,
    /// Instance variable, class variable or inline block, from 1.
    pub data: usize,
    /// Class variable of a SHARED one, in the class `class`.
    pub shared: usize,
    /// The class that defined the message (`uiSprClass`); for a super
    /// cast the class cast to.
    pub class: u16,
    pub scope: u16,
    pub init: Option<Value>,
    /// Declared PERSISTENT (or PROPERTY).
    persistent: bool,
}

impl Method {
    /// Whether the variable is saved with the object (`hb_Serialize()`).
    pub(crate) fn is_property(&self) -> bool {
        self.persistent || self.scope & scope::PUBLISHED != 0
    }
}

/// Hashes message names (FNV-1a): they are short, and a message is looked
/// up each time it is sent.
pub(crate) struct NameHasher(u64);

type ShortHash = BuildHasherDefault<NameHasher>;

impl Default for NameHasher {
    fn default() -> Self {
        NameHasher(0xcbf2_9ce4_8422_2325)
    }
}

impl Hasher for NameHasher {
    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

/// The place of a superclass in a class that inherits it.
#[derive(Clone, Copy, Default)]
struct Base {
    class: u16,
    datas: usize,
    class_datas: usize,
    inlines: usize,
}

impl Base {
    fn of(class: u16) -> Self {
        Base { class, ..Base::default() }
    }
}

pub(crate) struct ClassDef {
    pub name: Rc<str>,
    /// Instance variables.
    pub datas: usize,
    /// Where the instance variables of the next superclass start.
    data_first: usize,
    /// Where the variables and the inline code of each superclass begin,
    /// for messages sent through a cast (`o:Super2:cName`).
    bases: Vec<Base>,
    pub methods: Vec<Method>,
    index: HashMap<Rc<str>, usize, ShortHash>,
    /// `CLASS:MESSAGE` of the methods called so far (`ProcName()`).
    names: RefCell<HashMap<Rc<str>, Rc<str>, ShortHash>>,
    pub class_datas: Vec<Value>,
    pub inlines: Vec<Value>,
    pub on_error: Option<u32>,
    /// An instance was made: class variables are initialized.
    instanced: bool,
    datas_shared: usize,
    /// The class function (`pClassFuncSym`).
    func: Option<FuncId>,
    /// Functions of this unit may use every scope (`pFriendModule`).
    friend_unit: Option<u32>,
    /// Friend functions (`pFriendSyms`).
    friends: Vec<FuncId>,
    /// Overloaded operators: messages added under an operator's text
    /// (`fOpOver`), also those of the superclasses.
    operators: Vec<&'static str>,
}

impl ClassDef {
    pub fn find(&self, message: &str) -> Option<&Method> {
        self.index.get(message).map(|&i| &self.methods[i])
    }

    /// `CLASS:MESSAGE`, the name of a method in the call stack.
    fn full_name(&self, message: &Rc<str>) -> Rc<str> {
        if let Some(name) = self.names.borrow().get(message) {
            return name.clone();
        }
        let name: Rc<str> = Rc::from(format!("{}:{message}", self.name));
        self.names.borrow_mut().insert(message.clone(), name.clone());
        name
    }

    fn values(&self) -> impl Iterator<Item = &Value> {
        self.class_datas
            .iter()
            .chain(self.inlines.iter())
            .chain(self.methods.iter().filter_map(|m| m.init.as_ref()))
    }
}

/// The class table.
#[derive(Default)]
pub(crate) struct Classes {
    pub list: Vec<ClassDef>,
    /// Scope checks switched off by `__SetClassScope( .F. )`.
    pub no_scope: bool,
}

impl Classes {
    pub fn get(&self, handle: u16) -> Option<&ClassDef> {
        usize::from(handle)
            .checked_sub(1)
            .and_then(|i| self.list.get(i))
    }

    fn get_mut(&mut self, handle: u16) -> Option<&mut ClassDef> {
        usize::from(handle)
            .checked_sub(1)
            .and_then(|i| self.list.get_mut(i))
    }

    pub fn values(&self) -> impl Iterator<Item = &Value> {
        self.list.iter().flat_map(ClassDef::values)
    }

    /// Which classes have a destructor, by handle.
    pub fn destructors(&self) -> Vec<bool> {
        std::iter::once(false)
            .chain(self.list.iter().map(|c| {
                c.find("__DESTRUCTOR")
                    .is_some_and(|m| matches!(m.handler, Handler::Destructor(_)))
            }))
            .collect()
    }

    /// `hb_clsGetHandleFromName()`.
    pub fn handle(&self, name: &str) -> u16 {
        self.list
            .iter()
            .position(|c| c.name.eq_ignore_ascii_case(name))
            .map_or(0, |i| i as u16 + 1)
    }

    /// `hb_clsIsParent()`: the class is `name` or has a super cast
    /// message of that name.
    pub fn is_parent(&self, handle: u16, name: &str) -> bool {
        let Some(class) = self.get(handle) else {
            return false;
        };
        &*class.name == name
            || class
                .find(name)
                .is_some_and(|m| m.handler == Handler::Super)
    }
}

/// Upper-case message name (`hb_dynsymGet()`).
fn message_key(text: &[u8]) -> Rc<str> {
    Rc::from(String::from_utf8_lossy(text).to_ascii_uppercase())
}

/// Operator messages of `hb_clsAddMsg()`.
fn operator_message(text: &str) -> Option<&'static str> {
    Some(match text {
        "+" => "__OPPLUS",
        "-" => "__OPMINUS",
        "*" => "__OPMULT",
        "/" => "__OPDIVIDE",
        "%" => "__OPMOD",
        "^" | "**" => "__OPPOWER",
        "=" => "__OPEQUAL",
        "#" | "!=" | "<>" => "__OPNOTEQUAL",
        "<" => "__OPLESS",
        ">" => "__OPGREATER",
        "$" => "__OPINSTRING",
        "!" | ".NOT." => "__OPNOT",
        "&" => "__OPBITAND",
        "|" => "__OPBITOR",
        "++" => "__OPINC",
        "--" => "__OPDEC",
        "==" => "__OPEXACTEQUAL",
        "<=" => "__OPLESSEQUAL",
        ">=" => "__OPGREATEREQUAL",
        ":=" => "__OPASSIGN",
        "[]" => "__OPARRAYINDEX",
        "^^" => "__OPBITXOR",
        ">>" => "__OPBITSHIFTR",
        "<<" => "__OPBITSHIFTL",
        "$$" => "__OPCONTAINS",
        ".OR." => "__OPOR",
        ".AND." => "__OPAND",
        "FOR EACH" => "__OPFOREACH",
        _ => return None,
    })
}

pub(crate) const FUNCTIONS: &[(&str, DbFn)] = &[
    ("__CLSNEW", Vm::fn_cls_new),
    ("__CLSADDMSG", Vm::fn_cls_add_msg),
    ("__CLSMODMSG", Vm::fn_cls_mod_msg),
    ("__CLSADDFRIEND", Vm::fn_cls_add_friend),
    ("__CLSDELMSG", Vm::fn_cls_del_msg),
    ("__CLSINST", Vm::fn_cls_inst),
    ("__CLSINSTSUPER", Vm::fn_cls_inst_super),
    ("__CLSGETHANDLEFROMNAME", Vm::fn_cls_handle_from_name),
    ("__CLSHASMSG", Vm::fn_cls_has_msg),
    ("__CLS_CNTDATA", Vm::fn_cls_cnt_data),
    ("__CLS_CNTCLSDATA", Vm::fn_cls_cnt_cls_data),
    ("__CLS_INCDATA", Vm::fn_cls_inc_data),
    ("__CLS_DECDATA", Vm::fn_cls_dec_data),
    ("__CLSPARENT", Vm::fn_cls_parent),
    ("__CLASSNAME", Vm::fn_class_name),
    ("__CLASSH", Vm::fn_class_h),
    ("__CLASSSEL", Vm::fn_class_sel),
    ("__OBJGETCLSNAME", Vm::fn_obj_get_cls_name),
    ("__OBJHASMSG", Vm::fn_obj_has_msg),
    ("__OBJSENDMSG", Vm::fn_obj_send_msg),
    ("__OBJCLONE", Vm::fn_obj_clone),
    ("__OBJCOPY", Vm::fn_obj_copy),
    ("__ERRRT_BASE", Vm::fn_errrt_base),
    ("__GETMESSAGE", Vm::fn_get_message),
    ("QSELF", Vm::fn_qself),
    ("HB_QSELF", Vm::fn_hb_qself),
    ("HB_GCALL", Vm::fn_gc_all),
    ("__CLSCONSTRUCT", Vm::fn_cls_construct),
    ("__SETCLASSSCOPE", Vm::fn_set_class_scope),
    ("HB_APARAMS", Vm::fn_aparams),
    ("PVALUE", Vm::fn_pvalue),
    ("HB_PVALUE", Vm::fn_pvalue),
    ("HB_PISBYREF", Vm::fn_pisbyref),
];

/// Handle of the class of Error objects; HASHENTRY follows, as in
/// xHarbour, so user classes start at handle 3.
pub(crate) const ERROR_CLASS: u16 = 1;

fn handle_arg(vm: &Vm, value: Option<&Value>) -> u16 {
    match value {
        Some(Value::Object(o)) => match vm.heap.class(*o) {
            Class::User(h) | Class::Super(h) => h,
            Class::Error => ERROR_CLASS,
        },
        Some(v) => v.as_f64().map_or(0, |n| n as u16),
        None => 0,
    }
}

fn int_arg(value: Option<&Value>) -> Option<i64> {
    value.and_then(Value::as_f64).map(|n| n as i64)
}

impl Vm {
    /// The class handle of a value: 0 for values that are not objects of
    /// the class engine (`hb_objClassH()`).
    pub(crate) fn class_handle(&self, value: &Value) -> u16 {
        match value {
            Value::Object(o) => match self.heap.class(*o) {
                Class::User(h) => h,
                // A super object answers for the object it holds.
                Class::Super(_) => match self.heap.object(*o).fields.first() {
                    Some(inner) => self.class_handle(inner),
                    None => 0,
                },
                Class::Error => ERROR_CLASS,
            },
            _ => 0,
        }
    }

    /// Does the value overload operator message `op` (`hb_objGetOpOver()`)?
    pub(crate) fn overloads(&self, value: &Value, op: &str) -> bool {
        let handle = self.class_handle(value);
        handle != 0
            && self
                .classes
                .get(handle)
                .is_some_and(|c| c.operators.contains(&op))
    }

    /// Does the class of an object have a method or variable of this name
    /// (`hb_objHasMessage()`)?
    pub(crate) fn has_message(&self, value: &Value, message: &str) -> bool {
        self.classes
            .get(self.class_handle(value))
            .is_some_and(|c| c.find(message).is_some())
    }

    /// `hb_vmOperatorCall()`: when the value `depth` places from the top
    /// of the stack overloads `op`, sends it with the values above it as
    /// arguments; they are replaced by the result.
    pub(crate) fn operator_call(
        &mut self,
        depth: usize,
        op: &str,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        let at = self.stack.len() - depth;
        let object = self.read(&self.stack[at]);
        if !self.overloads(&object, op) {
            return Ok(false);
        }
        let args: Vec<Value> = self.stack.split_off(at).into_iter().skip(1).collect();
        let result = self.send_message(object, op, &args, out)?;
        self.stack.push(result);
        Ok(true)
    }

    /// Runs the destructors of the objects the collector found
    /// unreachable (`hb_clsFinalize()`).
    pub(crate) fn run_destructors(&mut self, out: &mut dyn Write) -> Result<(), crate::Unwind> {
        // The objects stay rooted on the stack while their destructors
        // run one after another, in the order they were found.
        let objects = std::mem::take(&mut self.finalize);
        let height = self.stack.len();
        self.stack.extend(objects.iter().map(|o| Value::Object(*o)));
        let mut result = Ok(());
        for object in objects {
            match self.send_message(Value::Object(object), "__DESTRUCTOR", &[], out) {
                Ok(_) => {}
                Err(Fault::Unwind(unwind)) => {
                    result = Err(unwind);
                    break;
                }
                Err(Fault::Error(error, native)) => {
                    if let Err(unwind) = self.launch_error(*error, native, out) {
                        result = Err(unwind);
                        break;
                    }
                }
            }
        }
        self.stack.truncate(height);
        result
    }

    /// At the end of the program the objects left lose their destructors:
    /// statics, memvars and class variables are cleared and everything
    /// is collected (`hb_vmQuit()`).
    pub(crate) fn destroy_all(&mut self, out: &mut dyn Write) {
        if !self.classes.destructors().contains(&true) {
            return;
        }
        self.stack.clear();
        self.statics.fill(Value::Nil);
        for symbol in &mut self.symbols {
            symbol.memvar.clear();
        }
        self.privates.clear();
        for class in &mut self.classes.list {
            class.class_datas.fill(Value::Nil);
        }
        self.heap.force_collect();
        self.maybe_collect();
        let _ = self.run_destructors(out);
    }

    /// The PRG function a global symbol names, if any.
    fn function_id(&self, name: &str) -> Option<FuncId> {
        let symbol = self.symbols.iter().find(|s| &*s.name == name)?;
        match symbol.target {
            Target::Function { unit, func } => Some((unit, func)),
            _ => None,
        }
    }

    /// `hb_clsValidScope()`: may the running code send `method` to the
    /// object of class `class`?
    fn valid_scope(&self, object: &Value, class: u16, method: &Method) -> bool {
        let limits = method.scope & (scope::PROTECTED | scope::HIDDEN | scope::READONLY);
        if limits == 0 || self.classes.no_scope {
            return true;
        }
        // Reading a READONLY variable is always allowed.
        if limits == scope::READONLY && !method.message.starts_with('_') {
            return true;
        }
        let _ = object;
        let mut frames = self.frames.iter().rev().filter(|f| !f.hidden);
        let Some(mut frame) = frames.next() else {
            return false;
        };
        let Some(object_class) = self.classes.get(class) else {
            return true;
        };
        // Friends: the functions of the unit of the class function and
        // the declared friends of the class that defined the message.
        let real = if method.scope & scope::SUPER != 0 {
            self.classes.get(method.class).unwrap_or(object_class)
        } else {
            object_class
        };
        let caller_class = self.class_handle(&frame.this);
        let caller_func = if caller_class != 0 {
            self.classes.get(caller_class).and_then(|c| c.func)
        } else if let Some((_, maker)) = frame.block {
            maker
        } else {
            Some((frame.unit, frame.func))
        };
        if let Some(func) = caller_func {
            if real.friend_unit == Some(func.0) || real.friends.contains(&func) {
                return true;
            }
        }
        let mut caller = frame.this.clone();
        let mut caller_message = frame.message.clone();
        if let Some((self_class, maker)) = frame.block {
            if self_class != 0 {
                if self_class == class {
                    return true;
                }
            } else if maker.is_some() && maker == object_class.func {
                // An INLINE block made in the class function.
                return true;
            }
            // Back to the code that runs the block: an INLINE method has
            // a level of its own with the object as `Self` (its `via` is
            // `CLASS:MESSAGE`), a native such as AEval() has none.
            loop {
                match &frame.via {
                    Some(via) if via.contains(':') => {
                        caller = self.stack[frame.base].clone();
                        caller_message = via.split_once(':').map(|(_, m)| Rc::from(m));
                        break;
                    }
                    Some(_) => {
                        caller = Value::Nil;
                        break;
                    }
                    None => match frames.next() {
                        Some(outer) if outer.block.is_some() => frame = outer,
                        Some(outer) => {
                            caller = outer.this.clone();
                            caller_message = outer.message.clone();
                            break;
                        }
                        None => {
                            caller = Value::Nil;
                            break;
                        }
                    },
                }
            }
        }
        let caller = self.class_handle(&caller);
        if caller == 0 {
            return false;
        }
        let protected = method.scope & scope::PROTECTED != 0;
        let read_only = method.scope & scope::READONLY != 0;
        if method.scope & scope::SUPER != 0 {
            // The class that defined the caller's own message.
            let caller_real = caller_message
                .as_ref()
                .and_then(|m| self.classes.get(caller).and_then(|c| c.find(m)))
                .map_or(0, |m| m.class);
            if method.class == caller_real {
                return true;
            }
            if self.class_has_message(caller_real, &method.message) {
                return true;
            }
            if method.scope & scope::HIDDEN != 0 || (protected && read_only) {
                return false;
            }
            if read_only {
                return true;
            }
            let defined_in = self.classes.get(method.class).map(|c| c.name.clone());
            defined_in.is_some_and(|name| self.classes.is_parent(caller, &name))
        } else {
            if caller == class {
                return true;
            }
            if self.classes.is_parent(caller, &object_class.name) {
                return !(protected && read_only);
            }
            false
        }
    }

    /// `hb_clsHasMsg()`: the class has the message and may use it.
    fn class_has_message(&self, class: u16, message: &str) -> bool {
        let Some(method) = self.classes.get(class).and_then(|c| c.find(message)) else {
            return false;
        };
        if method.scope & scope::SUPER != 0 {
            if method.scope & scope::HIDDEN != 0 {
                return false;
            }
            if method.scope & scope::READONLY != 0 && method.scope & scope::PROTECTED != 0 {
                return false;
            }
        }
        true
    }

    /// The error of a scope violation (EG_NOMETHOD 1004).
    fn scope_error(&self, object: &Value, method: &Method) -> Fault {
        let mut names = Vec::new();
        if method.scope & scope::HIDDEN != 0 {
            names.push("HIDDEN");
        }
        if method.scope & scope::PROTECTED != 0 {
            names.push("PROTECTED");
        }
        if method.scope & scope::READONLY != 0 {
            names.push("READONLY");
        }
        let error = RtError::base(gen::NOMETHOD, 1004, &*method.message, std::slice::from_ref(object))
            .with_description(format!("Scope Violation <{}>", names.join("+")));
        Fault::Error(Box::new(error), None)
    }

    /// Registers the classes the VM makes itself (ERROR, HASHENTRY), so
    /// that handles match xHarbour's.
    pub(crate) fn add_builtin_classes(&mut self) {
        self.new_class("ERROR", 0, &[]);
        self.new_class("HASHENTRY", 0, &[]);
    }

    /// `hb_clsNew()`.
    fn new_class(&mut self, name: &str, datas: usize, supers: &[u16]) -> u16 {
        let handle = self.classes.list.len() as u16 + 1;
        let mut class = ClassDef {
            name: Rc::from(name),
            datas,
            data_first: 0,
            bases: Vec::new(),
            methods: Vec::new(),
            index: HashMap::default(),
            names: RefCell::default(),
            class_datas: Vec::new(),
            inlines: Vec::new(),
            on_error: None,
            instanced: false,
            datas_shared: 0,
            func: None,
            friend_unit: None,
            friends: Vec::new(),
            operators: Vec::new(),
        };
        let mut first = true;
        for &sup in supers {
            let Some(parent) = self.classes.get(sup) else {
                continue;
            };
            if sup >= handle {
                continue;
            }
            // A superclass that came with an earlier one: its messages are
            // there, those that the earlier one overrides stay so, and the
            // variables are not doubled. xHarbour copies the messages with
            // wrong indexes of inline code; Harbour behaves like this.
            if !first && class.find(&parent.name).is_some_and(|m| m.handler == Handler::Super) {
                continue;
            }
            class.datas += parent.datas;
            let (cls_offset, inline_offset) = if first {
                class.on_error = parent.on_error;
                class.class_datas = parent.class_datas.clone();
                class.inlines = parent.inlines.clone();
                class.datas_shared = parent.datas_shared;
                (0, 0)
            } else {
                let offsets = (class.class_datas.len(), class.inlines.len());
                class.class_datas.extend(parent.class_datas.iter().cloned());
                class.datas_shared += parent.datas_shared;
                class.inlines.extend(parent.inlines.iter().cloned());
                offsets
            };
            first = false;
            let base = Base {
                class: sup,
                datas: class.data_first,
                class_datas: cls_offset,
                inlines: inline_offset,
            };
            for inner in std::iter::once(&Base::of(sup)).chain(&parent.bases) {
                // A superclass inherited twice: the messages of the class
                // work with the last copy, so the cast does too.
                class.bases.retain(|b| b.class != inner.class);
                class.bases.push(Base {
                    class: inner.class,
                    datas: base.datas + inner.datas,
                    class_datas: base.class_datas + inner.class_datas,
                    inlines: base.inlines + inner.inlines,
                });
            }
            for method in &parent.methods {
                let mut method = method.clone();
                match method.handler {
                    Handler::GetClsData | Handler::SetClsData => method.data += cls_offset,
                    Handler::GetData | Handler::SetData => method.data += class.data_first,
                    Handler::Inline => method.data += inline_offset,
                    _ => {}
                }
                method.scope |= scope::SUPER;
                Self::save_method(&mut class, method);
            }
            class.data_first += parent.datas;
            for op in &parent.operators {
                if !class.operators.contains(op) {
                    class.operators.push(op);
                }
            }
        }
        // Arrays and hashes of initial values belong to each class.
        for method in &mut class.methods {
            if let Some(init) = &method.init {
                method.init = Some(self.clone_value(init));
            }
        }
        // Self class casting: a message named after the class.
        let key: Rc<str> = Rc::from(name.to_ascii_uppercase());
        if class.find(&key).is_none() {
            Self::save_method(
                &mut class,
                Method {
                    message: key,
                    handler: Handler::Super,
                    kind: msg::SUPER,
                    data: 0,
                    shared: 0,
                    class: handle,
                    scope: scope::EXPORTED,
                    init: None,
                    persistent: false,
                },
            );
        }
        self.heap.class_names.push(class.name.clone());
        self.classes.list.push(class);
        handle
    }

    fn save_method(class: &mut ClassDef, method: Method) {
        match class.index.get(&method.message) {
            Some(&at) => class.methods[at] = method,
            None => {
                class.index.insert(method.message.clone(), class.methods.len());
                class.methods.push(method);
            }
        }
    }

    /// Arrays and hashes copied for a new owner (`hb_arrayClone()`,
    /// `hb_hashClone()`); other values as they are.
    pub(crate) fn clone_value(&mut self, value: &Value) -> Value {
        match value {
            Value::Array(a) => Value::Array(self.heap.clone_array(*a)),
            Value::Hash(h) => {
                let copy = self.heap.hash(*h).clone();
                Value::Hash(self.heap.new_hash(copy))
            }
            other => other.clone(),
        }
    }

    /// `hb_clsAddMsg()`.
    #[allow(clippy::too_many_arguments)]
    fn add_message(
        &mut self,
        handle: u16,
        text: &[u8],
        target: &Value,
        id: usize,
        kind: i64,
        super_class: u16,
        scope_bits: u16,
        init: Option<Value>,
        check_prefix: bool,
    ) -> Result<(), Fault> {
        if self.classes.get(handle).is_none() {
            return Ok(());
        }
        let name = String::from_utf8_lossy(text).to_ascii_uppercase();
        let operator = operator_message(&name);
        if let (Some(op), Some(class)) = (operator, self.classes.get_mut(handle)) {
            if !class.operators.contains(&op) {
                class.operators.push(op);
            }
        }
        let message: Rc<str> = Rc::from(operator.unwrap_or(&name));
        if kind == msg::INLINE && !matches!(target, Value::Block(_)) {
            return Err(RtError::base(gen::ARG, 3000, "__CLSADDMSG", &[]).into());
        }
        let setter = check_prefix && message.starts_with('_');
        let init = match init {
            Some(Value::Nil) | None => None,
            Some(value) => Some(self.clone_value(&value)),
        };
        let mut method = Method {
            message,
            handler: Handler::Virtual,
            kind,
            data: 0,
            shared: 0,
            class: handle,
            scope: scope_bits,
            init: None,
            persistent: false,
        };
        let func = match target {
            Value::Func(symbol) => Some(*symbol),
            _ => None,
        };
        match kind {
            msg::METHOD => {
                method.handler = match func {
                    Some(symbol) => Handler::Method(symbol),
                    None => Handler::Virtual,
                };
            }
            msg::DATA => {
                method.data = id;
                if setter {
                    method.handler = Handler::SetData;
                } else {
                    method.handler = Handler::GetData;
                    method.init = init;
                }
            }
            msg::CLASSDATA => {
                method.data = id;
                method.shared = id;
                let class = self.classes.get_mut(handle).expect("class");
                if class.class_datas.len() < id {
                    class.class_datas.resize(id, Value::Nil);
                }
                if !setter {
                    method.init = init;
                    if class.instanced {
                        if let Some(value) = method.init.clone() {
                            let value = self.clone_value(&value);
                            let class = self.classes.get_mut(handle).expect("class");
                            class.class_datas[id - 1] = value;
                        }
                    }
                }
                let class = self.classes.get_mut(handle).expect("class");
                let shared = scope_bits & scope::SHARED != 0;
                method.handler = match (setter, shared) {
                    (true, false) => Handler::SetClsData,
                    (false, false) => Handler::GetClsData,
                    (true, true) => Handler::SetShrData,
                    (false, true) => Handler::GetShrData,
                };
                if setter {
                    class.datas_shared += 1;
                }
            }
            msg::INLINE => {
                let class = self.classes.get_mut(handle).expect("class");
                class.inlines.push(target.clone());
                method.data = class.inlines.len();
                method.handler = Handler::Inline;
                // The block shows as a block of the class.
                if let Value::Block(block) = target {
                    let name = class.name.clone();
                    let block = *block;
                    if let Some(func) = self.block_function_name(block) {
                        self.heap.block_mut(block).class = Some(Rc::from(format!("{name}:{func}")));
                    }
                }
            }
            msg::VIRTUAL => method.handler = Handler::Virtual,
            msg::SUPER => {
                method.data = id;
                method.class = super_class;
                method.handler = Handler::Super;
            }
            msg::ONERROR => {
                if let Some(symbol) = func {
                    method.handler = Handler::OnError(symbol);
                    self.classes.get_mut(handle).expect("class").on_error = Some(symbol);
                }
            }
            msg::DESTRUCTOR => {
                if let Some(symbol) = func {
                    method.handler = Handler::Destructor(symbol);
                }
            }
            msg::DELEGATE => {
                let is = match target {
                    Value::String(s, _) => Some(message_key(s)),
                    _ => None,
                };
                let (to, object) = match init {
                    Some(Value::String(s, _)) => (Some(message_key(&s)), None),
                    Some(o @ Value::Object(_)) => (None, Some(o)),
                    _ => (None, None),
                };
                method.handler = Handler::Delegate { is, to };
                method.init = object;
            }
            _ => {
                let text = "Unrecoverable error 9005: Invalid method type from __clsAddMsg";
                return Err(self.fatal(text).into());
            }
        }
        let class = self.classes.get_mut(handle).expect("class");
        Self::save_method(class, method);
        Ok(())
    }

    /// The function name of a compiled block, without `(b)`.
    fn block_function_name(&self, block: rharbour_runtime::BlockRef) -> Option<String> {
        match self.heap.block(block).code {
            rharbour_runtime::BlockCode::Compiled { unit, func } => {
                let name = &self.module(unit).functions[func as usize].name;
                Some(name.trim_start_matches("(b)").to_string())
            }
            rharbour_runtime::BlockCode::Native(_) => None,
        }
    }

    /// `hb_clsInst()`: a new object with its initial values.
    pub(crate) fn instance(&mut self, handle: u16) -> Result<Value, Fault> {
        let Some(class) = self.classes.get(handle) else {
            let error = RtError::base(gen::ARG, 3006, "hb_clsInst()", &[Value::int_put(handle.into())])
                .with_description("Invalid class handle");
            return Err(error.into());
        };
        let mut fields = vec![Value::Nil; class.datas];
        let inits: Vec<(usize, Value)> = class
            .methods
            .iter()
            .filter(|m| m.handler == Handler::GetData)
            .filter_map(|m| m.init.clone().map(|v| (m.data, v)))
            .collect();
        let class_inits: Vec<(usize, Value)> = if class.instanced || class.datas_shared == 0 {
            Vec::new()
        } else {
            class
                .methods
                .iter()
                .filter(|m| matches!(m.handler, Handler::GetClsData | Handler::GetShrData))
                .filter_map(|m| m.init.clone().map(|v| (m.data, v)))
                .collect()
        };
        for (data, value) in inits {
            let value = self.clone_value(&value);
            if data == 0 {
                continue;
            }
            if fields.len() < data {
                fields.resize(data, Value::Nil);
            }
            fields[data - 1] = value;
        }
        for (data, value) in class_inits {
            let empty = self
                .classes
                .get(handle)
                .and_then(|c| c.class_datas.get(data.wrapping_sub(1)))
                .is_some_and(|v| *v == Value::Nil);
            if empty {
                let value = self.clone_value(&value);
                self.classes.get_mut(handle).expect("class").class_datas[data - 1] = value;
            }
        }
        self.classes.get_mut(handle).expect("class").instanced = true;
        Ok(Value::Object(self.heap.new_object(Class::User(handle), fields)))
    }

    /// Sends a message to an object of the class engine: the object is
    /// below the `argc` arguments on the stack. `Ok(false)` when the class
    /// has no such message and no error handler.
    pub(crate) fn send_object(
        &mut self,
        object: ObjectRef,
        message: &Rc<str>,
        argc: usize,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        let start = self.stack.len() - argc;
        // A super object sends to the object it holds, looking the message
        // up in the class it is cast to.
        let (lookup, this) = match self.heap.class(object) {
            Class::Super(h) => (h, self.heap.object(object).fields[0].clone()),
            Class::User(h) => (h, Value::Object(object)),
            Class::Error => return Ok(false),
        };
        let real = self.class_handle(&this);
        let Some(class) = self.classes.get(lookup) else {
            return Ok(false);
        };
        let Some(method) = class.find(message) else {
            // The messages every object knows come before ON ERROR.
            let on_error = class.on_error;
            if self.default_message(real, &this, message, start, out)? {
                return Ok(true);
            }
            let Some(handler) = on_error else {
                return Ok(false);
            };
            if self.debug.data_only {
                return Err(crate::debug::refused());
            }
            let name = self.classes.get(lookup).expect("class").full_name(message);
            self.call_method(handler, argc, this, name, message.clone(), out)?;
            return Ok(true);
        };
        if !self.valid_scope(&this, lookup, method) {
            return Err(self.scope_error(&this, method));
        }
        if self.debug.data_only && !method.handler.is_data() {
            return Err(crate::debug::refused());
        }
        // The two most frequent messages copy neither the method nor the
        // arguments: a method written in PRG and reading a variable.
        match method.handler {
            Handler::Method(symbol) | Handler::OnError(symbol) | Handler::Destructor(symbol) => {
                let name = class.full_name(message);
                let sync = (method.scope & scope::SYNC != 0).then_some(method.class);
                let depth = self.frames.len();
                self.call_method(symbol, argc, this, name, message.clone(), out)?;
                if let Some(class) = sync.filter(|_| self.frames.len() > depth) {
                    self.enter_sync(class, out);
                }
                return Ok(true);
            }
            Handler::GetData if argc == 0 && lookup == real => {
                if let Value::Object(target) = this {
                    let value = method
                        .data
                        .checked_sub(1)
                        .and_then(|slot| self.heap.object(target).fields.get(slot))
                        .cloned()
                        .unwrap_or(Value::Nil);
                    self.stack.truncate(start - 1);
                    self.stack.push(value);
                    self.maybe_collect();
                    return Ok(true);
                }
            }
            _ => {}
        }
        let mut method = method.clone();
        // Through a cast: the class it is cast to counts its variables and
        // inline code from its own start.
        if lookup != real {
            let bases = self.classes.get(real).map_or(&[][..], |c| &c.bases);
            if let Some(base) = bases.iter().find(|b| b.class == lookup) {
                method.data += match method.handler {
                    Handler::GetData | Handler::SetData => base.datas,
                    Handler::GetClsData | Handler::SetClsData => base.class_datas,
                    Handler::Inline => base.inlines,
                    _ => 0,
                };
            }
        }
        let args = self.args(start);
        let result = match method.handler.clone() {
            Handler::Method(_) | Handler::OnError(_) | Handler::Destructor(_) => {
                unreachable!("called above")
            }
            Handler::GetData | Handler::SetData => {
                let Value::Object(target) = this else {
                    return Ok(false);
                };
                let fields = &mut self.heap.object_mut(target).fields;
                if fields.len() < method.data {
                    fields.resize(method.data, Value::Nil);
                }
                let slot = method.data.wrapping_sub(1);
                if method.handler == Handler::SetData || argc == 1 {
                    let value = args.first().cloned().unwrap_or(Value::Nil);
                    if let Some(field) = fields.get_mut(slot) {
                        *field = value.clone();
                    }
                    value
                } else {
                    fields.get(slot).cloned().unwrap_or(Value::Nil)
                }
            }
            Handler::GetClsData | Handler::SetClsData => {
                let Some(class) = self.classes.get_mut(real) else {
                    return Ok(false);
                };
                let slot = method.data.wrapping_sub(1);
                if method.handler == Handler::SetClsData {
                    let value = args.first().cloned().unwrap_or(Value::Nil);
                    if let Some(field) = class.class_datas.get_mut(slot) {
                        *field = value.clone();
                    }
                    value
                } else {
                    class.class_datas.get(slot).cloned().unwrap_or(Value::Nil)
                }
            }
            Handler::GetShrData | Handler::SetShrData => {
                let Some(class) = self.classes.get_mut(method.class) else {
                    return Ok(false);
                };
                let slot = method.shared.wrapping_sub(1);
                if method.handler == Handler::SetShrData {
                    let value = args.first().cloned().unwrap_or(Value::Nil);
                    if let Some(field) = class.class_datas.get_mut(slot) {
                        *field = value.clone();
                    }
                    value
                } else {
                    class.class_datas.get(slot).cloned().unwrap_or(Value::Nil)
                }
            }
            Handler::Inline => {
                let block = self
                    .classes
                    .get(real)
                    .and_then(|c| c.inlines.get(method.data.wrapping_sub(1)))
                    .cloned();
                match block {
                    Some(Value::Block(block)) => {
                        let mut all = vec![this];
                        all.extend(args);
                        let name = self.classes.get(lookup).map(|c| c.full_name(message));
                        if method.scope & scope::SYNC != 0 {
                            self.sync_block(method.class, name, block, &all, out)?
                        } else {
                            self.call_block(name, block, &all, out)?
                        }
                    }
                    _ => Value::Nil,
                }
            }
            Handler::Virtual => Value::Nil,
            Handler::Delegate { is, to } => {
                let target = match (to, &method.init) {
                    (Some(to), _) => self.send_message(this, &to, &[], out)?,
                    (None, Some(object)) => object.clone(),
                    (None, None) => this,
                };
                let is = is.unwrap_or_else(|| message.clone());
                self.send_message(target, &is, &args, out)?
            }
            Handler::Super => {
                let cast = self.heap.new_object(Class::Super(method.class), vec![this]);
                Value::Object(cast)
            }
        };
        self.stack.truncate(start - 1);
        self.stack.push(result);
        self.maybe_collect();
        Ok(true)
    }

    /// Messages every object answers (`hb_objGetMthd()`).
    fn default_message(
        &mut self,
        handle: u16,
        this: &Value,
        message: &str,
        start: usize,
        _out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        let args = self.args(start);
        let result = match message {
            "CLASSNAME" => Value::string(
                self.classes
                    .get(handle)
                    .map_or(String::new(), |c| c.name.to_string()),
            ),
            "CLASSH" => Value::int_put(handle.into()),
            "CLASSSEL" | "CLASSFULLSEL" => {
                let full = message == "CLASSFULLSEL";
                let range = int_arg(args.first()).unwrap_or(0);
                let scope = int_arg(args.get(1)).unwrap_or(0) as u16;
                self.class_sel_filtered(handle, range, scope, full)
            }
            "ISDERIVEDFROM" => {
                let name = match args.first() {
                    Some(o @ Value::Object(_)) => {
                        let h = self.class_handle(o);
                        self.classes.get(h).map(|c| c.name.to_string())
                    }
                    Some(Value::String(s, _)) => {
                        Some(String::from_utf8_lossy(s).to_ascii_uppercase())
                    }
                    _ => None,
                };
                match name {
                    Some(name) => Value::Logical(self.classes.is_parent(handle, &name)),
                    None => Value::Nil,
                }
            }
            _ => {
                let _ = this;
                return Ok(false);
            }
        };
        self.stack.truncate(start - 1);
        self.stack.push(result);
        self.maybe_collect();
        Ok(true)
    }

    /// `hb___msgClsSel()`: the messages of range `range` (0 all, 1 class
    /// variables, 2 the others) with one of the `scope` bits (0 any).
    fn class_sel_filtered(&mut self, handle: u16, range: i64, scope: u16, full: bool) -> Value {
        let Some(class) = self.classes.get(handle) else {
            return Value::Nil;
        };
        let methods = class.methods.iter().filter(|m| {
            let class_data = matches!(
                m.handler,
                Handler::GetClsData | Handler::SetClsData | Handler::GetShrData | Handler::SetShrData
            );
            let in_range = match range {
                1 => class_data,
                2 => !class_data,
                _ => true,
            };
            in_range && (scope == 0 || m.scope & scope != 0)
        });
        if full {
            // Rows of HB_OO_DATA_*: the message, nothing, its kind and scope.
            let row = |m: &Method| {
                // The casts to classes by name have no kind.
                let cast = m.handler == Handler::Super && &*m.message != "SUPER";
                let kind = Value::int_put(if cast { 0 } else { m.kind });
                vec![Value::string(&*m.message), Value::Nil, kind, Value::int_put(m.scope.into())]
            };
            let rows: Vec<Vec<Value>> = methods.map(row).collect();
            let rows = rows.into_iter().map(|row| self.heap.array(row)).collect();
            return self.heap.array(rows);
        }
        let names: Vec<Value> = methods.map(|m| Value::string(&*m.message)).collect();
        self.heap.array(names)
    }

    fn class_sel(&mut self, handle: u16) -> Value {
        let names: Vec<Value> = self
            .classes
            .get(handle)
            .map(|c| c.methods.iter().map(|m| Value::string(&*m.message)).collect())
            .unwrap_or_default();
        if self.classes.get(handle).is_none() {
            return Value::Nil;
        }
        self.heap.array(names)
    }

    /// Calls function `symbol` as a method: the object below the `argc`
    /// arguments becomes `Self` of the new frame, which shows as `name`.
    pub(crate) fn call_method(
        &mut self,
        symbol: u32,
        argc: usize,
        this: Value,
        name: Rc<str>,
        message: Rc<str>,
        out: &mut dyn Write,
    ) -> Result<(), Fault> {
        let start = self.stack.len() - argc;
        self.stack.remove(start - 1);
        let depth = self.frames.len();
        let entered = matches!(self.symbols[symbol as usize].target, Target::Function { .. });
        if entered {
            // The frame is set up before anything can fail in it.
            let Target::Function { unit, func } = self.symbols[symbol as usize].target else {
                unreachable!()
            };
            self.enter(unit, func, argc)?;
            let frame = self.frames.last_mut().expect("frame");
            frame.this = this;
            frame.name = Some(name);
            frame.message = Some(message);
            debug_assert!(self.frames.len() == depth + 1);
            Ok(())
        } else {
            self.call(symbol, argc, out)
        }
    }

    /// Sends a message with arguments from Rust code (`hb_objSendMsg()`).
    pub(crate) fn send_message(
        &mut self,
        object: Value,
        message: &str,
        args: &[Value],
        out: &mut dyn Write,
    ) -> Result<Value, Fault> {
        let symbol = self.symbol(&message.to_ascii_uppercase());
        let stop = self.frames.len();
        let height = self.stack.len();
        self.stack.push(object);
        self.stack.extend_from_slice(args);
        self.send(symbol, args.len(), out)?;
        if self.frames.len() > stop {
            Ok(self.execute(out, stop)?)
        } else {
            let result = self.pop();
            self.stack.truncate(height);
            Ok(result)
        }
    }

    // ----- functions ------------------------------------------------------

    /// __ClsNew( cName, nDatas, [nMethods], [ahSuper], [nBaseLevel] )
    fn fn_cls_new(&mut self, args: &[Value], _out: &mut dyn Write) -> Result<Value, Fault> {
        let name = match args.first() {
            Some(Value::String(s, _)) => String::from_utf8_lossy(s).into_owned(),
            _ => return Err(RtError::base(gen::ARG, 3000, "__CLSNEW", args).into()),
        };
        let numeric = |v: Option<&Value>| v.map_or(true, |v| matches!(v, Value::Nil) || v.is_numeric());
        if !numeric(args.get(1)) || !numeric(args.get(2)) || !numeric(args.get(4)) {
            return Err(RtError::base(gen::ARG, 3000, "__CLSNEW", args).into());
        }
        let supers: Vec<u16> = match args.get(3) {
            Some(Value::Array(a)) => self
                .heap
                .items(*a)
                .iter()
                .map(|v| v.as_f64().map_or(0, |n| n as u16))
                .collect(),
            None | Some(Value::Nil) => Vec::new(),
            Some(_) => return Err(RtError::base(gen::ARG, 3000, "__CLSNEW", args).into()),
        };
        let datas = int_arg(args.get(1)).unwrap_or(0).max(0) as usize;
        let handle = self.new_class(&name, datas, &supers);
        // The class function: the function `nLevel` levels above the
        // caller, else the public function named after the class. Its
        // whole unit is friendly (`hb_clsNew( …, fModuleFriendly )`).
        let func = match int_arg(args.get(4)) {
            Some(level) => {
                let frames: Vec<FuncId> = self
                    .frames
                    .iter()
                    .filter(|f| !f.hidden && f.block.is_none())
                    .map(|f| (f.unit, f.func))
                    .collect();
                usize::try_from(level)
                    .ok()
                    .and_then(|level| frames.len().checked_sub(level + 1))
                    .map(|i| frames[i])
            }
            None => self.function_id(&name.to_ascii_uppercase()),
        };
        if let Some(class) = self.classes.get_mut(handle) {
            class.func = func;
            class.friend_unit = func.map(|(unit, _)| unit);
        }
        Ok(Value::int_put(handle.into()))
    }

    /// __ClsAddFriend( hClass, @Function() ): Harbour's name.
    fn fn_cls_add_friend(
        &mut self,
        args: &[Value],
        _out: &mut dyn Write,
    ) -> Result<Value, Fault> {
        let handle = handle_arg(self, args.first());
        if let Some(Value::Func(symbol)) = args.get(1) {
            if let Target::Function { unit, func } = self.symbols[*symbol as usize].target {
                if let Some(class) = self.classes.get_mut(handle) {
                    class.friends.push((unit, func));
                }
            }
        }
        Ok(Value::Nil)
    }

    /// __ClsAddMsg( hClass, cMessage, pFunc|nID|bBlock, nType, [xInit],
    /// [nScope], [lPersistent], [lCase] )
    fn fn_cls_add_msg(&mut self, args: &[Value], _out: &mut dyn Write) -> Result<Value, Fault> {
        let handle = handle_arg(self, args.first());
        let text = match args.get(1) {
            Some(Value::String(s, _)) => s.to_vec(),
            _ => Vec::new(),
        };
        let target = args.get(2).cloned().unwrap_or(Value::Nil);
        let id = match &target {
            Value::Block(_) | Value::Func(_) => 0,
            other => other.as_f64().map_or(0, |n| n.max(0.0) as usize),
        };
        let mut kind = int_arg(args.get(3)).unwrap_or(0);
        let scope_bits = int_arg(args.get(5)).map_or(scope::EXPORTED, |n| n as u16);
        let mut init = None;
        let mut super_class = 0;
        match kind {
            msg::DATA | msg::CLASSDATA | msg::DELEGATE => init = args.get(4).cloned(),
            msg::PROPERTY | msg::CLASSPROPERTY => {
                kind -= 8;
                self.add_message(
                    handle,
                    &text,
                    &target,
                    id,
                    kind,
                    0,
                    scope_bits,
                    args.get(4).cloned(),
                    false,
                )?;
                let mut setter = b"_".to_vec();
                setter.extend_from_slice(&text);
                self.add_message(
                    handle,
                    &setter,
                    &target,
                    id,
                    kind,
                    0,
                    scope_bits,
                    None,
                    true,
                )?;
                self.mark_persistent(handle, &text, args);
                return Ok(Value::Nil);
            }
            _ => super_class = int_arg(args.get(4)).map_or(0, |n| n as u16),
        }
        self.add_message(
            handle,
            &text,
            &target,
            id,
            kind,
            super_class,
            scope_bits,
            init,
            true,
        )?;
        self.mark_persistent(handle, &text, args);
        Ok(Value::Nil)
    }

    /// The lPersistent argument of `__ClsAddMsg()`.
    fn mark_persistent(&mut self, handle: u16, message: &[u8], args: &[Value]) {
        if !matches!(args.get(6), Some(Value::Logical(true))) {
            return;
        }
        let key = message_key(message);
        if let Some(class) = self.classes.get_mut(handle) {
            if let Some(&at) = class.index.get(&key) {
                class.methods[at].persistent = true;
            }
        }
    }

    /// __ClsModMsg( hClass, cMessage, pFunc|bBlock, [nScope] )
    fn fn_cls_mod_msg(&mut self, args: &[Value], _out: &mut dyn Write) -> Result<Value, Fault> {
        let handle = handle_arg(self, args.first());
        let Some(Value::String(text, _)) = args.get(1) else {
            return Ok(Value::Nil);
        };
        let key = message_key(text);
        let scope_bits = int_arg(args.get(3)).map_or(scope::EXPORTED, |n| n as u16);
        let target = args.get(2).cloned().unwrap_or(Value::Nil);
        let Some(class) = self.classes.get_mut(handle) else {
            return Ok(Value::Nil);
        };
        let Some(&at) = class.index.get(&key) else {
            return Ok(Value::Nil);
        };
        let method = &mut class.methods[at];
        let what = match method.kind {
            msg::DATA => Some("Cannot modify a DATA item"),
            msg::CLASSDATA => Some("Cannot modify a CLASSDATA item"),
            msg::SUPER => Some("Cannot modify a SUPER item"),
            msg::ONERROR => Some("Cannot modify a ONERROR method"),
            msg::DESTRUCTOR => Some("Cannot modify a DESTRUCTOR method"),
            _ => None,
        };
        if let Some(what) = what {
            let error = RtError::base(gen::ARG, 3004, "__CLSMODMSG", &[]).with_description(what);
            return Err(error.into());
        }
        match target {
            Value::Func(symbol) => {
                method.handler = Handler::Method(symbol);
                method.kind = msg::METHOD;
                method.scope = scope_bits;
            }
            Value::Block(_) if method.kind == msg::INLINE => {
                let data = method.data;
                class.inlines[data - 1] = target;
            }
            Value::Block(_) => {
                method.handler = Handler::Inline;
                method.kind = msg::INLINE;
                method.scope = scope_bits;
                class.inlines.push(target);
                let len = class.inlines.len();
                class.methods[at].data = len;
            }
            _ => return Err(RtError::base(gen::ARG, 3000, "__CLSMODMSG", &[]).into()),
        }
        Ok(Value::Nil)
    }

    /// __ClsDelMsg( hClass, cMessage )
    fn fn_cls_del_msg(&mut self, args: &[Value], _out: &mut dyn Write) -> Result<Value, Fault> {
        let handle = handle_arg(self, args.first());
        let Some(Value::String(text, _)) = args.get(1) else {
            return Ok(Value::Nil);
        };
        let key = message_key(text);
        if let Some(class) = self.classes.get_mut(handle) {
            if let Some(&at) = class.index.get(&key) {
                if matches!(class.methods[at].handler, Handler::GetData | Handler::SetData) {
                    let error = RtError::base(gen::ARG, 3004, "__CLSDELMSG", &[])
                        .with_description("Cannot delete a DATA item");
                    return Err(error.into());
                }
                class.index.remove(&key);
                class.methods.remove(at);
                for index in class.index.values_mut() {
                    if *index > at {
                        *index -= 1;
                    }
                }
            }
        }
        Ok(Value::Nil)
    }

    /// __ClsInst( hClass )
    fn fn_cls_inst(&mut self, args: &[Value], _out: &mut dyn Write) -> Result<Value, Fault> {
        let handle = int_arg(args.first()).unwrap_or(0) as u16;
        self.instance(handle)
    }

    /// __ClsInstSuper( cName ): runs the class function, then returns the
    /// handle of the class of that name.
    fn fn_cls_inst_super(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(Value::String(name, _)) = args.first() else {
            return Ok(Value::int_put(0));
        };
        let name = String::from_utf8_lossy(name).to_ascii_uppercase();
        let defined = self
            .symbol_ids
            .get(name.as_str())
            .is_some_and(|&id| !matches!(self.symbols[id as usize].target, Target::Undefined));
        if !defined {
            let error = RtError::base(gen::ARG, 3003, "__CLSINSTSUPER", &args[..1])
                .with_description("Cannot find super class");
            return Err(error.into());
        }
        let object = self.call_named(&name, &[], out)?;
        if !matches!(object, Value::Object(_)) {
            let error = RtError::base(gen::ARG, 3002, "__CLSINSTSUPER", &args[..1])
                .with_description("Super class does not return an object");
            return Err(error.into());
        }
        Ok(Value::int_put(self.classes.handle(&name).into()))
    }

    fn fn_cls_handle_from_name(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let handle = match args.first() {
            Some(Value::String(s, _)) => self.classes.handle(&String::from_utf8_lossy(s)),
            _ => 0,
        };
        Ok(Value::int_put(handle.into()))
    }

    fn fn_cls_has_msg(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let handle = handle_arg(self, args.first());
        let found = match args.get(1) {
            Some(Value::String(s, _)) => self
                .classes
                .get(handle)
                .is_some_and(|c| c.find(&message_key(s)).is_some()),
            _ => false,
        };
        Ok(Value::Logical(found))
    }

    fn fn_cls_cnt_data(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let handle = handle_arg(self, args.first());
        let n = self.classes.get(handle).map_or(0, |c| c.datas);
        Ok(Value::int_put(n as i64))
    }

    fn fn_cls_cnt_cls_data(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let handle = handle_arg(self, args.first());
        let n = self.classes.get(handle).map_or(0, |c| c.class_datas.len());
        Ok(Value::int_put(n as i64))
    }

    fn fn_cls_inc_data(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let handle = handle_arg(self, args.first());
        let n = match self.classes.get_mut(handle) {
            Some(c) => {
                c.datas += 1;
                c.datas
            }
            None => 0,
        };
        Ok(Value::int_put(n as i64))
    }

    fn fn_cls_dec_data(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let handle = handle_arg(self, args.first());
        let n = match self.classes.get_mut(handle) {
            Some(c) if c.datas > 0 => {
                c.datas -= 1;
                c.datas
            }
            _ => 0,
        };
        Ok(Value::int_put(n as i64))
    }

    fn fn_cls_parent(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let handle = int_arg(args.first()).unwrap_or(0) as u16;
        let name = match args.get(1) {
            Some(Value::String(s, _)) => String::from_utf8_lossy(s).into_owned(),
            _ => String::new(),
        };
        Ok(Value::Logical(self.classes.is_parent(handle, &name)))
    }

    fn fn_class_name(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let handle = int_arg(args.first()).unwrap_or(0) as u16;
        Ok(match self.classes.get(handle) {
            Some(c) => Value::string(&*c.name),
            None => Value::Nil,
        })
    }

    fn fn_class_h(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let handle = args.first().map_or(0, |v| self.class_handle(v));
        Ok(Value::int_put(handle.into()))
    }

    fn fn_class_sel(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let handle = int_arg(args.first()).unwrap_or(0) as u16;
        Ok(self.class_sel(handle))
    }

    fn fn_obj_get_cls_name(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let name = match args.first() {
            Some(v @ Value::Object(_)) => {
                let h = self.class_handle(v);
                match self.classes.get(h) {
                    Some(c) => c.name.to_string(),
                    None => crate::send::class_name(self, v),
                }
            }
            Some(v) if v.is_numeric() => {
                let h = int_arg(Some(v)).unwrap_or(0) as u16;
                self.classes.get(h).map_or(String::new(), |c| c.name.to_string())
            }
            Some(v) => crate::send::class_name(self, v),
            None => String::new(),
        };
        Ok(Value::string(name))
    }

    /// __ObjHasMsg( oObject, cMessage )
    fn fn_obj_has_msg(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let (Some(object @ Value::Object(_)), Some(Value::String(text, _))) =
            (args.first(), args.get(1))
        else {
            let error = RtError::subst(gen::ARG, 1099, "__ObjHasMsg", &args[..args.len().min(2)]);
            return Err(error.into());
        };
        let key = message_key(text);
        let handle = self.class_handle(object);
        let found = self.classes.get(handle).is_some_and(|c| c.find(&key).is_some())
            || matches!(
                &*key,
                "CLASSNAME" | "CLASSH" | "CLASSSEL" | "CLASSFULLSEL" | "ISDERIVEDFROM"
            );
        Ok(Value::Logical(found))
    }

    /// __ObjSendMsg( oObject, cMessage, [xArgs...] )
    fn fn_obj_send_msg(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let (Some(object), Some(message)) = (args.first(), args.get(1)) else {
            return Err(RtError::base(gen::ARG, 3000, "__OBJSENDMSG", args).into());
        };
        let text = match message {
            Value::String(s, _) => String::from_utf8_lossy(s).into_owned(),
            _ => String::new(),
        };
        // Variables passed by reference stay so.
        let raw = self.raw_args();
        let args = if raw.len() == args.len() { &raw } else { args };
        self.send_message(object.clone(), &text, &args[2..], out)
    }

    /// __ObjClone( oObject )
    fn fn_obj_clone(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let Some(Value::Object(object)) = args.first() else {
            return Err(RtError::base(gen::ARG, 3001, "__OBJCLONE", &[]).into());
        };
        let instance = self.heap.object(*object).clone();
        // hb_arrayClone2(): nested arrays are copied.
        let mut fields = Vec::with_capacity(instance.fields.len());
        for field in &instance.fields {
            fields.push(match field {
                Value::Array(a) => Value::Array(self.heap.clone_array(*a)),
                other => other.clone(),
            });
        }
        Ok(Value::Object(self.heap.new_object(instance.class, fields)))
    }

    /// __ObjCopy( oObject ): a new object sharing the instance variables
    /// (HBObject:Copy()). rHarbour's own helper.
    fn fn_obj_copy(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let Some(Value::Object(object)) = args.first() else {
            return Err(RtError::base(gen::ARG, 3001, "__OBJCOPY", &[]).into());
        };
        let instance = self.heap.object(*object).clone();
        Ok(Value::Object(self.heap.new_object(instance.class, instance.fields)))
    }

    /// __errRT_BASE( nGenCode, nSubCode, cDescription, cOperation,
    /// [nArgs], [xArg] ): raises a BASE error.
    fn fn_errrt_base(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let num = |i: usize| args.get(i).and_then(Value::param_num).unwrap_or(0.0) as u16;
        let text = |i: usize| match args.get(i) {
            Some(Value::String(s, _)) => String::from_utf8_lossy(s).into_owned(),
            _ => String::new(),
        };
        let mut error = RtError::base(num(0), num(1), text(3), &[]);
        error.description = text(2).into_boxed_str();
        if num(4) > 0 {
            error.args = args.get(5).cloned().into_iter().collect();
        }
        Err(error.into())
    }

    /// __GetMessage(): the message that called the running method.
    fn fn_get_message(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        Ok(match self.visible_frame().and_then(|f| f.message.clone()) {
            Some(message) => Value::string(&*message),
            None => Value::string(""),
        })
    }

    /// __ClsConstruct( oInstance ): the class function called with
    /// arguments passes them to the constructor of the class, the first
    /// CONSTRUCTOR it declares itself, else the last one it inherits, and
    /// returns its result (DivertConstructorCall() of xHarbour's HBClass).
    /// rHarbour's own helper for `hbclass.ch`.
    fn fn_cls_construct(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let object = args.first().cloned().unwrap_or(Value::Nil);
        let params: Vec<Value> = match self.visible_frame() {
            Some(frame) => (0..frame.argc).map(|i| self.raw_param(i)).collect(),
            None => Vec::new(),
        };
        let handle = self.class_handle(&object);
        let Some(class) = self.classes.get(handle) else {
            return Ok(object);
        };
        let ctors: Vec<&Method> = class.methods.iter().filter(|m| m.scope & scope::CTOR != 0).collect();
        let ctor = ctors
            .iter()
            .find(|m| m.scope & scope::SUPER == 0)
            .or(ctors.last())
            .map(|m| m.message.clone());
        match ctor {
            Some(message) => {
                let params: Vec<Value> = params.iter().map(|v| self.read(v)).collect();
                self.send_message(object, &message, &params, out)
            }
            None => {
                let text = format!(
                    "Warning! Class function '{}' called with arguments, but no constructor found.",
                    class.name
                );
                self.call_named("ALERT", &[Value::string(text)], out)?;
                Ok(object)
            }
        }
    }

    /// The arguments of the visible frame `level` levels up (0 = the
    /// running function), by reference where they were passed so.
    fn frame_params(&self, level: usize) -> Option<Vec<Value>> {
        let frame = self.frames.iter().rev().filter(|f| !f.hidden).nth(level)?;
        let function = &self.module(frame.unit).functions[frame.func as usize];
        let params = usize::from(function.param_count);
        Some(
            (0..frame.argc)
                .map(|i| {
                    if i < params {
                        self.stack[frame.base + i].clone()
                    } else {
                        frame.extra.get(i - params).cloned().unwrap_or(Value::Nil)
                    }
                })
                .collect(),
        )
    }

    /// HB_AParams( [nLevel] ): the arguments of the function as an array.
    fn fn_aparams(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let level = int_arg(args.first()).unwrap_or(0).max(0) as usize;
        let Some(params) = self.frame_params(level) else {
            return Err(RtError::base(gen::ARG, 2017, "HB_APARAMS", args).into());
        };
        let values: Vec<Value> = params.iter().map(|v| self.read(v)).collect();
        Ok(self.heap.array(values))
    }

    /// PValue( nParam, [xNew] ): argument `nParam` of the function; with
    /// `xNew` an argument passed by reference gets the new value.
    fn fn_pvalue(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let index = int_arg(args.first()).unwrap_or(0);
        let params = self.frame_params(0).unwrap_or_default();
        let Some(param) = usize::try_from(index - 1).ok().and_then(|i| params.get(i)).cloned() else {
            return Ok(Value::Nil);
        };
        let value = self.read(&param);
        if let (Some(new), Value::Ref(cell)) = (args.get(1), &param) {
            if args.len() > 1 {
                self.heap.set_cell(*cell, new.clone());
            }
        }
        Ok(value)
    }

    /// hb_PIsByRef( nParam ): whether the argument was passed with `@`.
    fn fn_pisbyref(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let index = int_arg(args.first()).unwrap_or(0);
        let params = self.frame_params(0).unwrap_or_default();
        let param = usize::try_from(index - 1).ok().and_then(|i| params.get(i));
        Ok(Value::Logical(matches!(param, Some(Value::Ref(_)))))
    }

    /// HB_GCAll( [lForce] ): collects garbage now; destructors of the
    /// objects found run right after.
    fn fn_gc_all(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        self.heap.force_collect();
        self.maybe_collect();
        Ok(Value::Nil)
    }

    /// __SetClassScope( [lCheck] ) -> lOld: switches scope checks on or off.
    fn fn_set_class_scope(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let old = !self.classes.no_scope;
        if let Some(Value::Logical(on)) = args.first() {
            self.classes.no_scope = !*on;
        }
        Ok(Value::Logical(old))
    }

    /// QSelf(): the object of the running method.
    /// hb_QSelf( [nLevel] ): `Self` of the function itself, also within its
    /// codeblocks, or of the function `nLevel` calls above.
    fn fn_hb_qself(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let level = args.first().and_then(Value::as_f64).unwrap_or(0.0).max(0.0) as usize;
        let mut functions = self.frames.iter().rev().filter(|f| !f.hidden && f.block.is_none());
        Ok(functions.nth(level).map_or(Value::Nil, |f| f.this.clone()))
    }

    fn fn_qself(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        Ok(self.visible_frame().map_or(Value::Nil, |f| f.this.clone()))
    }
}
