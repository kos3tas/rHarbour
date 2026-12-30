//! Garbage-collected heap for arrays, codeblocks, objects and shared
//! variable cells.
//!
//! Values refer to heap objects through [`ArrayRef`] handles. Collection is
//! a mark and sweep over roots the caller supplies, so reference cycles are
//! reclaimed. The VM collects only between instructions, when every live
//! handle is reachable from its stack.

use crate::error::Class;
use crate::hash::Hash;
use crate::value::Value;
use std::collections::HashMap;

/// Handle of an array on the [`Heap`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ArrayRef(u32);

/// Handle of a variable cell: a local, static or memvar that is shared by
/// reference (`@x`) or captured by a codeblock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CellRef(u32);

/// Handle of a codeblock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BlockRef(u32);

/// Handle of a hash table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HashRef(u32);

impl ArrayRef {
    /// A number that no other array has at the same time.
    pub fn number(self) -> u32 {
        self.0
    }
}

impl HashRef {
    /// A number that no other hash has at the same time.
    pub fn number(self) -> u32 {
        self.0
    }
}

/// Handle of an object (an instance of a class).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ObjectRef(u32);

/// Where the code of a codeblock is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockCode {
    /// Function `func` of code unit `unit` (0 is the program, others are
    /// compiled macros).
    Compiled { unit: u32, func: u32 },
    /// A block implemented by the runtime, such as the default error
    /// handler; the number is the VM's.
    Native(u32),
}

/// A codeblock: its code and the cells of the variables it captured, in
/// the order of the function's capture slots.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub code: BlockCode,
    pub captures: Vec<CellRef>,
    /// Procedure name and line shown for a block made by a compiled macro:
    /// the function that ran the macro, as in xHarbour.
    pub owner: Option<(std::rc::Rc<str>, u32)>,
    /// `CLASS:` shown after `(b)` in the procedure name of a block made by
    /// a method or registered as an INLINE method.
    pub class: Option<std::rc::Rc<str>>,
    /// Class of `Self` of the method that made the block, 0 elsewhere
    /// (the block's `uiClass` in xHarbour); for scope checks.
    pub self_class: u16,
    /// The function (unit, function) that made the block.
    pub maker: Option<(u32, u32)>,
}

/// An instance: its class and instance variables.
#[derive(Clone, Debug, PartialEq)]
pub struct Instance {
    pub class: Class,
    pub fields: Vec<Value>,
}

enum Object {
    Array(Vec<Value>),
    Cell(Value),
    Block(Block),
    Instance(Instance),
    Hash(Hash),
}

struct Slot {
    object: Object,
    marked: bool,
    /// An object whose destructor was queued; it runs once.
    finalized: bool,
}

pub struct Heap {
    /// Names of the classes of the class engine, by handle - 1.
    pub class_names: Vec<std::rc::Rc<str>>,
    slots: Vec<Option<Slot>>,
    free: Vec<u32>,
    live: usize,
    /// Live objects after the last collection; the next one starts when
    /// the count doubles.
    threshold: usize,
}

impl Default for Heap {
    fn default() -> Self {
        Self::new()
    }
}

const MIN_THRESHOLD: usize = 1024;

impl Heap {
    pub fn new() -> Self {
        Self {
            class_names: Vec::new(),
            slots: Vec::new(),
            free: Vec::new(),
            live: 0,
            threshold: MIN_THRESHOLD,
        }
    }

    fn insert(&mut self, object: Object) -> u32 {
        self.live += 1;
        let slot = Slot {
            object,
            marked: false,
            finalized: false,
        };
        if let Some(index) = self.free.pop() {
            self.slots[index as usize] = Some(slot);
            index
        } else {
            self.slots.push(Some(slot));
            self.slots.len() as u32 - 1
        }
    }

    fn object_at(&self, index: u32) -> &Object {
        &self.slots[index as usize]
            .as_ref()
            .expect("live object")
            .object
    }

    fn object_at_mut(&mut self, index: u32) -> &mut Object {
        &mut self.slots[index as usize]
            .as_mut()
            .expect("live object")
            .object
    }

    pub fn alloc(&mut self, items: Vec<Value>) -> ArrayRef {
        ArrayRef(self.insert(Object::Array(items)))
    }

    /// Allocates an array value.
    pub fn array(&mut self, items: Vec<Value>) -> Value {
        Value::Array(self.alloc(items))
    }

    pub fn items(&self, array: ArrayRef) -> &[Value] {
        match self.object_at(array.0) {
            Object::Array(items) => items,
            _ => unreachable!("not an array"),
        }
    }

    pub fn items_mut(&mut self, array: ArrayRef) -> &mut Vec<Value> {
        match self.object_at_mut(array.0) {
            Object::Array(items) => items,
            _ => unreachable!("not an array"),
        }
    }

    pub fn len(&self, array: ArrayRef) -> usize {
        self.items(array).len()
    }

    pub fn new_cell(&mut self, value: Value) -> CellRef {
        debug_assert!(
            !matches!(value, Value::Ref(_)),
            "cells never hold references"
        );
        CellRef(self.insert(Object::Cell(value)))
    }

    pub fn cell(&self, cell: CellRef) -> &Value {
        match self.object_at(cell.0) {
            Object::Cell(value) => value,
            _ => unreachable!("not a cell"),
        }
    }

    pub fn set_cell(&mut self, cell: CellRef, value: Value) {
        // An array item `@name` may be a reference; cells never hold one.
        let value = match value {
            Value::Ref(other) => self.cell(other).clone(),
            value => value,
        };
        match self.object_at_mut(cell.0) {
            Object::Cell(slot) => *slot = value,
            _ => unreachable!("not a cell"),
        }
    }

    pub fn new_block(&mut self, block: Block) -> BlockRef {
        BlockRef(self.insert(Object::Block(block)))
    }

    pub fn block(&self, block: BlockRef) -> &Block {
        match self.object_at(block.0) {
            Object::Block(b) => b,
            _ => unreachable!("not a block"),
        }
    }

    pub fn new_object(&mut self, class: Class, fields: Vec<Value>) -> ObjectRef {
        ObjectRef(self.insert(Object::Instance(Instance { class, fields })))
    }

    pub fn object(&self, object: ObjectRef) -> &Instance {
        match self.object_at(object.0) {
            Object::Instance(i) => i,
            _ => unreachable!("not an object"),
        }
    }

    pub fn object_mut(&mut self, object: ObjectRef) -> &mut Instance {
        match self.object_at_mut(object.0) {
            Object::Instance(i) => i,
            _ => unreachable!("not an object"),
        }
    }

    pub fn new_hash(&mut self, hash: Hash) -> HashRef {
        HashRef(self.insert(Object::Hash(hash)))
    }

    pub fn hash(&self, hash: HashRef) -> &Hash {
        match self.object_at(hash.0) {
            Object::Hash(h) => h,
            _ => unreachable!("not a hash"),
        }
    }

    pub fn hash_mut(&mut self, hash: HashRef) -> &mut Hash {
        match self.object_at_mut(hash.0) {
            Object::Hash(h) => h,
            _ => unreachable!("not a hash"),
        }
    }

    pub fn class(&self, object: ObjectRef) -> Class {
        self.object(object).class
    }

    /// The class name of an object (`hb_objGetClsName()`).
    pub fn class_name(&self, object: ObjectRef) -> &str {
        match self.class(object) {
            Class::Error => "ERROR",
            Class::User(h) | Class::Super(h) => self
                .class_names
                .get(usize::from(h) - 1)
                .map_or("", |name| name),
        }
    }

    pub fn block_mut(&mut self, block: BlockRef) -> &mut Block {
        match self.object_at_mut(block.0) {
            Object::Block(b) => b,
            _ => unreachable!("not a block"),
        }
    }

    /// The value behind a reference; other values as they are.
    pub fn deref(&self, value: &Value) -> Value {
        match value {
            Value::Ref(cell) => self.cell(*cell).clone(),
            other => other.clone(),
        }
    }

    /// Number of live objects.
    pub fn live(&self) -> usize {
        self.live
    }

    pub fn is_empty(&self) -> bool {
        self.live == 0
    }

    /// Makes the next [`Heap::should_collect`] true.
    pub fn force_collect(&mut self) {
        self.threshold = 0;
    }

    pub fn should_collect(&self) -> bool {
        self.live >= self.threshold
    }

    /// Deep copy that keeps shared and cyclic structure, like xHarbour's
    /// `hb_arrayCloneEx` with its list of already cloned arrays.
    pub fn clone_array(&mut self, source: ArrayRef) -> ArrayRef {
        let mut cloned = HashMap::new();
        self.clone_inner(source, &mut cloned)
    }

    fn clone_inner(
        &mut self,
        source: ArrayRef,
        cloned: &mut HashMap<ArrayRef, ArrayRef>,
    ) -> ArrayRef {
        if let Some(&copy) = cloned.get(&source) {
            return copy;
        }
        let copy = self.alloc(Vec::new());
        cloned.insert(source, copy);
        let items = self.items(source).to_vec();
        let items = items
            .into_iter()
            .map(|item| match item {
                Value::Array(inner) => Value::Array(self.clone_inner(inner, cloned)),
                other => other,
            })
            .collect();
        *self.items_mut(copy) = items;
        copy
    }

    /// Runs `f` on every value held by a variable cell, an array, an
    /// object or a hash.
    pub fn for_each_value(&mut self, mut f: impl FnMut(&mut Value)) {
        for slot in self.slots.iter_mut().flatten() {
            match &mut slot.object {
                Object::Array(items) => items.iter_mut().for_each(&mut f),
                Object::Instance(instance) => instance.fields.iter_mut().for_each(&mut f),
                Object::Hash(hash) => (0..hash.len()).for_each(|i| f(hash.value_at_mut(i))),
                Object::Cell(value) => f(value),
                Object::Block(_) => {}
            }
        }
    }

    /// Frees every object not reachable from `roots`.
    pub fn collect<'a>(
        &mut self,
        roots: impl IntoIterator<Item = &'a Value>,
        cells: impl IntoIterator<Item = CellRef>,
    ) {
        self.collect_finalizing(roots, cells, |_| false);
    }

    /// Collects like [`Heap::collect`], but an unreachable object for
    /// which `has_destructor` holds survives this collection once: it is
    /// returned so that its destructor can run, and freed by a later
    /// collection once it is unreachable again.
    pub fn collect_finalizing<'a>(
        &mut self,
        roots: impl IntoIterator<Item = &'a Value>,
        cells: impl IntoIterator<Item = CellRef>,
        has_destructor: impl Fn(&Instance) -> bool,
    ) -> Vec<ObjectRef> {
        let mut pending: Vec<u32> = roots.into_iter().filter_map(Self::handle).collect();
        pending.extend(cells.into_iter().map(|c| c.0));
        self.mark(pending);
        let mut doomed = Vec::new();
        for (index, entry) in self.slots.iter_mut().enumerate() {
            if let Some(slot) = entry {
                if let Object::Instance(instance) = &slot.object {
                    if !slot.marked && !slot.finalized && has_destructor(instance) {
                        slot.finalized = true;
                        doomed.push(index as u32);
                    }
                }
            }
        }
        self.mark(doomed.clone());
        self.sweep();
        doomed.into_iter().map(ObjectRef).collect()
    }

    fn handle(value: &Value) -> Option<u32> {
        match value {
            Value::Array(a) => Some(a.0),
            Value::Block(b) => Some(b.0),
            Value::Ref(c) => Some(c.0),
            Value::Object(o) => Some(o.0),
            Value::Hash(h) => Some(h.0),
            _ => None,
        }
    }

    /// A number that identifies an array, hash, block or object while it
    /// lives; `None` for other values.
    pub fn identity(&self, value: &Value) -> Option<u32> {
        match value {
            Value::Ref(_) => None,
            other => Self::handle(other),
        }
    }

    fn mark(&mut self, mut pending: Vec<u32>) {
        let handle = Self::handle;
        while let Some(index) = pending.pop() {
            let slot = self.slots[index as usize].as_mut().expect("live object");
            if slot.marked {
                continue;
            }
            slot.marked = true;
            match &slot.object {
                Object::Array(items) => pending.extend(items.iter().filter_map(handle)),
                Object::Cell(value) => pending.extend(handle(value)),
                Object::Block(block) => pending.extend(block.captures.iter().map(|c| c.0)),
                Object::Instance(instance) => {
                    pending.extend(instance.fields.iter().filter_map(handle))
                }
                Object::Hash(hash) => {
                    pending.extend(hash.keys().iter().chain(hash.values()).chain(&hash.default).filter_map(handle))
                }
            }
        }
    }

    fn sweep(&mut self) {
        for (index, entry) in self.slots.iter_mut().enumerate() {
            match entry {
                Some(slot) if slot.marked => slot.marked = false,
                Some(_) => {
                    *entry = None;
                    self.free.push(index as u32);
                    self.live -= 1;
                }
                None => {}
            }
        }
        self.threshold = (self.live * 2).max(MIN_THRESHOLD);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collects_unreachable_arrays_and_cycles() {
        let mut heap = Heap::new();
        let kept = heap.alloc(vec![Value::Nil]);
        let a = heap.alloc(Vec::new());
        let b = heap.alloc(vec![Value::Array(a)]);
        heap.items_mut(a).push(Value::Array(b));
        let child = heap.alloc(Vec::new());
        heap.items_mut(kept)[0] = Value::Array(child);
        assert_eq!(heap.live(), 4);
        heap.collect([&Value::Array(kept)], []);
        assert_eq!(heap.live(), 2);
        assert!(heap.items(kept)[0] == Value::Array(child));
        // Freed slots are reused.
        let again = heap.alloc(Vec::new());
        assert!(again == a || again == b);
    }

    #[test]
    fn clone_keeps_shared_structure() {
        let mut heap = Heap::new();
        let inner = heap.alloc(vec![Value::int_const(1)]);
        let outer = heap.alloc(vec![Value::Array(inner), Value::Array(inner)]);
        heap.items_mut(inner).push(Value::Array(outer));
        let copy = heap.clone_array(outer);
        let items = heap.items(copy).to_vec();
        assert_eq!(items[0], items[1]);
        let Value::Array(inner_copy) = items[0] else {
            panic!()
        };
        assert_ne!(inner_copy, inner);
        assert_eq!(heap.items(inner_copy)[1], Value::Array(copy));
    }
}
