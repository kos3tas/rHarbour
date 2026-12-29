//! Whole values as text: `hb_Serialize()` and `hb_Deserialize()` in the
//! format of xHarbour (`source/rtl/hbserial.prg`) and `hb_ValToExp()` of
//! Harbour (`src/rtl/valtoexp.prg`). They walk arrays, hashes and objects,
//! so they need the classes of the VM.

use crate::class::Handler;
use crate::db::DbFn;
use crate::{Fault, Vm};
use rharbour_runtime::error::{gen, Class};
use rharbour_runtime::rtl::valexp;
use rharbour_runtime::{Hash, HashRef, ObjectRef, RtError, Value};
use std::collections::HashMap;
use std::io::Write;

pub(crate) const FUNCTIONS: &[(&str, DbFn)] = &[
    ("HB_SERIALIZE", Vm::hb_serialize),
    ("HB_DESERIALIZE", Vm::hb_deserialize),
    ("HB_VALTOEXP", Vm::hb_valtoexp),
    ("__CLSGETPROPERTIESANDVALUES", Vm::cls_properties),
    ("__OBJGETIVARS", Vm::obj_ivars),
];

/// Values nested deeper than this are refused; the walk is recursive.
const MAX_DEPTH: usize = 1000;

fn too_deep() -> Fault {
    let mut error =
        RtError::base(gen::ARG, 4, "", &[]).with_description("Value is nested too deeply");
    error.subsystem = "Serialization";
    error.into()
}

/// The containers met so far, numbered by kind from 1: a later occurrence
/// is written as a reference.
#[derive(Default)]
struct Seen {
    numbers: HashMap<u32, usize>,
    arrays: usize,
    hashes: usize,
    objects: usize,
}

/// The containers read so far, by kind.
#[derive(Default)]
struct Read {
    arrays: Vec<Value>,
    hashes: Vec<Value>,
    objects: Vec<Value>,
}

/// The data being read; `None` from its functions means damaged data.
struct Input<'a> {
    data: &'a [u8],
    max_len: Option<i64>,
    decimals: u16,
}

impl Input<'_> {
    /// The next simple value.
    fn simple(&mut self, max_len: Option<i64>) -> Option<Value> {
        let len = valexp::serial_len(self.data)?;
        let value = valexp::get_simple(self.data, max_len, self.decimals);
        self.data = &self.data[len..];
        // A string that is too long reads as NIL.
        value.or(Some(Value::Nil))
    }

    /// The number after the letters of a container or a reference. Every
    /// member takes at least one byte, so a greater count is damage.
    fn count(&mut self, letters: usize) -> Option<usize> {
        let n = valexp::get_len8(self.data.get(letters..)?)?;
        self.data = &self.data[letters + 8..];
        usize::try_from(n).ok()
    }
}

/// The state of one `hb_ValToExp()`.
#[derive(Default)]
struct Exp {
    raw: bool,
    /// The place of every container met: `NIL` text for the first one.
    places: HashMap<u32, String>,
    refs: Vec<Vec<u8>>,
    objects: Vec<Vec<u8>>,
}

impl Vm {
    /// The object a super object (`::Super`) stands for.
    fn whole_object(&self, mut object: ObjectRef) -> ObjectRef {
        while let Class::Super(_) = self.heap.class(object) {
            match self.heap.object(object).fields.first() {
                Some(Value::Object(inner)) => object = *inner,
                _ => break,
            }
        }
        object
    }

    /// Name and value of the PUBLISHED and PERSISTENT variables.
    fn properties(&self, object: ObjectRef) -> Vec<(String, Value)> {
        let object = self.whole_object(object);
        let Some(class) = self.classes.get(self.class_handle(&Value::Object(object))) else {
            return Vec::new();
        };
        let fields = &self.heap.object(object).fields;
        class
            .methods
            .iter()
            .filter(|m| m.is_property() && m.handler == Handler::GetData)
            .map(|m| {
                let value = fields.get(m.data.wrapping_sub(1)).cloned();
                (m.message.to_string(), value.unwrap_or(Value::Nil))
            })
            .collect()
    }

    /// Name and value of the variables that differ from a new object
    /// (`hb_objGetIVars()`), in the order of the object.
    fn changed_variables(&self, object: ObjectRef) -> Vec<(String, Value)> {
        let object = self.whole_object(object);
        let Some(class) = self.classes.get(self.class_handle(&Value::Object(object))) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (i, value) in self.heap.object(object).fields.iter().enumerate() {
            let method = class
                .methods
                .iter()
                .find(|m| m.data == i + 1 && m.handler == Handler::GetData);
            let Some(method) = method else {
                continue;
            };
            let same = match (method.init.as_ref().unwrap_or(&Value::Nil), value) {
                (a, b) if a.is_numeric() && b.is_numeric() => a.as_f64() == b.as_f64(),
                (Value::String(a, _), Value::String(b, _)) => a == b,
                (a, b) => a == b,
            };
            if !same {
                out.push((method.message.to_string(), value.clone()));
            }
        }
        out
    }

    fn pairs(&mut self, pairs: Vec<(String, Value)>) -> Value {
        let rows = pairs
            .into_iter()
            .map(|(name, value)| self.heap.array(vec![Value::string(name), value]))
            .collect();
        self.heap.array(rows)
    }

    /// __ClsGetPropertiesAndValues( oObject ): `{ { cName, xValue }, … }`
    /// of the PUBLISHED and PERSISTENT variables.
    fn cls_properties(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let Some(Value::Object(object)) = args.first() else {
            return Ok(Value::Nil);
        };
        let pairs = self.properties(*object);
        Ok(self.pairs(pairs))
    }

    /// __objGetIVars( oObject ): `{ { cName, xValue }, … }` of the
    /// variables with another value than in a new object.
    fn obj_ivars(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let Some(Value::Object(object)) = args.first() else {
            return Ok(Value::Nil);
        };
        let pairs = self.changed_variables(*object);
        Ok(self.pairs(pairs))
    }

    // ----- hb_Serialize ----------------------------------------------------

    /// hb_Serialize( xValue ): the value in the binary form of xHarbour.
    /// A container used more than once is written once. Codeblocks cannot
    /// be written (xHarbour saves its compiled code).
    fn hb_serialize(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let mut out = Vec::new();
        let value = args.first().unwrap_or(&Value::Nil);
        self.write_value(value, &mut Seen::default(), &mut out, 0)?;
        Ok(Value::string(out))
    }

    fn write_value(
        &self,
        value: &Value,
        seen: &mut Seen,
        out: &mut Vec<u8>,
        depth: usize,
    ) -> Result<(), Fault> {
        if let Some(simple) = valexp::put_simple(value) {
            out.extend(simple);
            return Ok(());
        }
        if depth > MAX_DEPTH {
            return Err(too_deep());
        }
        let value = &match value {
            Value::Object(o) => Value::Object(self.whole_object(*o)),
            other => other.clone(),
        };
        let (letter, id) = match value {
            Value::Array(_) => (b'A', self.heap.identity(value)),
            Value::Hash(_) => (b'H', self.heap.identity(value)),
            Value::Object(_) => (b'O', self.heap.identity(value)),
            _ => (0, None),
        };
        let Some(id) = id else {
            let mut error = RtError::base(gen::ARG, 5, "HB_SERIALIZE", std::slice::from_ref(value))
                .with_description("Value cannot be serialized");
            error.subsystem = "Serialization";
            return Err(error.into());
        };
        if let Some(&number) = seen.numbers.get(&id) {
            out.extend([b'R', letter]);
            out.extend(valexp::len8(number as i64));
            return Ok(());
        }
        let count = match letter {
            b'A' => &mut seen.arrays,
            b'H' => &mut seen.hashes,
            _ => &mut seen.objects,
        };
        *count += 1;
        seen.numbers.insert(id, *count);
        out.push(letter);
        match value {
            Value::Array(a) => {
                let items = self.heap.items(*a);
                out.extend(valexp::len8(items.len() as i64));
                for item in items {
                    self.write_value(item, seen, out, depth + 1)?;
                }
            }
            Value::Hash(h) => {
                let hash = self.heap.hash(*h);
                out.extend(valexp::len8(hash.len() as i64));
                for (key, item) in hash.keys().iter().zip(hash.values()) {
                    self.write_value(key, seen, out, depth + 1)?;
                    self.write_value(item, seen, out, depth + 1)?;
                }
            }
            Value::Object(o) => {
                let properties = self.properties(*o);
                out.extend(valexp::len8(properties.len() as i64));
                let name = Value::string(crate::send::class_name(self, value));
                self.write_value(&name, seen, out, depth + 1)?;
                for (name, item) in &properties {
                    self.write_value(&Value::string(name), seen, out, depth + 1)?;
                    self.write_value(item, seen, out, depth + 1)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// hb_Deserialize( cData, [nMaxLen] ): the value back, NIL for damaged
    /// data; strings longer than nMaxLen read as NIL. The class of an
    /// object must exist (error Serialization/3).
    fn hb_deserialize(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let Some(Value::String(data, _)) = args.first() else {
            return Ok(Value::Nil);
        };
        let mut input = Input {
            data,
            max_len: args.get(1).and_then(Value::param_num).map(|n| n as i64),
            decimals: self.settings.decimals,
        };
        let value = self.read_value(&mut input, &mut Read::default(), 0, args)?;
        Ok(value.unwrap_or(Value::Nil))
    }

    /// The next value; `None` for damaged data.
    fn read_value(
        &mut self,
        input: &mut Input<'_>,
        read: &mut Read,
        depth: usize,
        args: &[Value],
    ) -> Result<Option<Value>, Fault> {
        if depth > MAX_DEPTH {
            return Err(too_deep());
        }
        match input.data.first() {
            Some(b'A') => self.read_array(input, read, depth, args),
            Some(b'H') => self.read_hash(input, read, depth, args),
            Some(b'O') => self.read_object(input, read, depth, args),
            Some(b'R') => {
                let list = match input.data.get(1) {
                    Some(b'A') => &read.arrays,
                    Some(b'H') => &read.hashes,
                    Some(b'O') => &read.objects,
                    _ => return Ok(None),
                };
                let number = input.count(2);
                Ok(number.and_then(|n| list.get(n.checked_sub(1)?).cloned()))
            }
            Some(b'B' | b'Q') | None => Ok(None),
            Some(_) => {
                let max_len = input.max_len;
                Ok(input.simple(max_len))
            }
        }
    }

    fn read_array(
        &mut self,
        input: &mut Input<'_>,
        read: &mut Read,
        depth: usize,
        args: &[Value],
    ) -> Result<Option<Value>, Fault> {
        let Some(count) = input.count(1).filter(|&n| n <= input.data.len()) else {
            return Ok(None);
        };
        let value = self.heap.array(vec![Value::Nil; count]);
        read.arrays.push(value.clone());
        let Value::Array(array) = value else {
            return Ok(None);
        };
        for i in 0..count {
            let Some(item) = self.read_value(input, read, depth + 1, args)? else {
                return Ok(None);
            };
            self.heap.items_mut(array)[i] = item;
        }
        Ok(Some(Value::Array(array)))
    }

    fn read_hash(
        &mut self,
        input: &mut Input<'_>,
        read: &mut Read,
        depth: usize,
        args: &[Value],
    ) -> Result<Option<Value>, Fault> {
        let Some(count) = input.count(1) else {
            return Ok(None);
        };
        let hash: HashRef = self.heap.new_hash(Hash::new());
        read.hashes.push(Value::Hash(hash));
        for _ in 0..count {
            let key = self.read_value(input, read, depth + 1, args)?;
            let item = self.read_value(input, read, depth + 1, args)?;
            let (Some(key), Some(item)) = (key, item) else {
                return Ok(None);
            };
            if !rharbour_runtime::hash::is_key(&key) {
                return Ok(None);
            }
            self.heap.hash_mut(hash).insert(key, item);
        }
        Ok(Some(Value::Hash(hash)))
    }

    fn read_object(
        &mut self,
        input: &mut Input<'_>,
        read: &mut Read,
        depth: usize,
        args: &[Value],
    ) -> Result<Option<Value>, Fault> {
        let count = input.count(1);
        let (Some(count), Some(Value::String(name, _))) = (count, input.simple(Some(128))) else {
            return Ok(None);
        };
        let name = String::from_utf8_lossy(&name).into_owned();
        let handle = self.classes.handle(&name);
        if handle == 0 {
            let mut error = RtError::base(gen::ARG, 3, "HB_Deserialize()", args)
                .with_description(format!("Cannot find class implementation: '{name}'"));
            error.subsystem = "Serialization";
            return Err(error.into());
        }
        let value = self.instance(handle)?;
        read.objects.push(value.clone());
        let Value::Object(object) = value else {
            return Ok(None);
        };
        for _ in 0..count {
            let Some(Value::String(name, _)) = input.simple(Some(128)) else {
                return Ok(None);
            };
            let Some(item) = self.read_value(input, read, depth + 1, args)? else {
                return Ok(None);
            };
            let name = String::from_utf8_lossy(&name).to_ascii_uppercase();
            let field = self
                .classes
                .get(handle)
                .and_then(|c| c.find(&name))
                .filter(|m| m.handler == Handler::GetData)
                .map(|m| m.data.wrapping_sub(1));
            let fields = &mut self.heap.object_mut(object).fields;
            if let Some(slot) = field.and_then(|i| fields.get_mut(i)) {
                *slot = item;
            }
        }
        Ok(Some(value))
    }

    // ----- hb_ValToExp -----------------------------------------------------

    /// hb_ValToExp( xValue, [lRaw] ): the value as an expression that gives
    /// it back. References among the containers are restored by
    /// `__itemSetRef()`, objects by `__itemSetObj()`; lRaw writes an object
    /// as an array of all its variables.
    fn hb_valtoexp(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let mut state = Exp {
            raw: matches!(args.get(1), Some(Value::Logical(true))),
            ..Exp::default()
        };
        let value = args.first().unwrap_or(&Value::Nil);
        let mut text = self.value_exp(value, b"", &mut state, 0)?;
        let wrap = |name: &str, text: Vec<u8>, list: &[Vec<u8>]| {
            [name.as_bytes(), b"( ", &text, b", {", &list.join(&b","[..]), b"} )"].concat()
        };
        if !state.refs.is_empty() {
            text = wrap("__itemSetRef", text, &state.refs);
        }
        if !state.objects.is_empty() {
            let name = if state.raw {
                "__itemSetObjRaw"
            } else {
                "__itemSetObj"
            };
            text = wrap(name, text, &state.objects);
        }
        Ok(Value::string(text))
    }

    /// `path` holds the indexes that lead to the value from the outermost
    /// container, "" for that one.
    fn value_exp(
        &self,
        value: &Value,
        path: &[u8],
        state: &mut Exp,
        depth: usize,
    ) -> Result<Vec<u8>, Fault> {
        if let Some(text) = valexp::simple_to_exp(value, &self.settings) {
            return Ok(text);
        }
        if depth > MAX_DEPTH {
            return Err(too_deep());
        }
        let value = &match value {
            Value::Object(o) => Value::Object(self.whole_object(*o)),
            other => other.clone(),
        };
        let Some(id) = self.heap.identity(value) else {
            return Ok(b"NIL".to_vec());
        };
        if let Some(place) = state.places.get(&id) {
            let entry = [b"{{", path, b"},", place.as_bytes(), b"}"].concat();
            state.refs.push(entry);
            return Ok(b"NIL".to_vec());
        }
        let place = if path.is_empty() && state.places.is_empty() {
            String::new()
        } else {
            format!("{{{}}}", String::from_utf8_lossy(path))
        };
        state.places.insert(id, place);
        let inner = |step: &[u8]| {
            if path.is_empty() {
                step.to_vec()
            } else {
                [path, b",", step].concat()
            }
        };
        let mut parts: Vec<Vec<u8>> = Vec::new();
        match value {
            Value::Array(a) => {
                for (i, item) in self.heap.items(*a).iter().enumerate() {
                    let step = (i + 1).to_string();
                    parts.push(self.value_exp(item, &inner(step.as_bytes()), state, depth + 1)?);
                }
            }
            Value::Hash(h) => {
                let hash = self.heap.hash(*h);
                if hash.is_empty() {
                    return Ok(b"{=>}".to_vec());
                }
                for (key, item) in hash.keys().iter().zip(hash.values()) {
                    let key = valexp::simple_to_exp(key, &self.settings).unwrap_or_default();
                    let item = self.value_exp(item, &inner(&key), state, depth + 1)?;
                    parts.push([key.as_slice(), b"=>", &item].concat());
                }
            }
            Value::Object(o) if state.raw => {
                for (i, item) in self.heap.object(*o).fields.iter().enumerate() {
                    let step = (i + 1).to_string();
                    parts.push(self.value_exp(item, &inner(step.as_bytes()), state, depth + 1)?);
                }
            }
            Value::Object(o) => {
                for (i, (name, item)) in self.changed_variables(*o).iter().enumerate() {
                    let step = format!("{},2", i + 1);
                    let item = self.value_exp(item, &inner(step.as_bytes()), state, depth + 1)?;
                    parts.push([b"{\"", name.as_bytes(), b"\", ", &item, b"}"].concat());
                }
            }
            _ => {}
        }
        if let Value::Object(_) = value {
            let class = crate::send::class_name(self, value);
            let place = if path.is_empty() {
                Vec::new()
            } else {
                [b"{", path, b"}"].concat()
            };
            state
                .objects
                .push([b"{\"", class.as_bytes(), b"\",", &place, b"}"].concat());
        }
        Ok([b"{".as_slice(), &parts.join(&b", "[..]), b"}"].concat())
    }
}
