//! Hash tables (type `H`) of xHarbour (`source/vm/hash.c`).
//!
//! As in Harbour, positions (`HGetKeyAt()`, `HEval()`) follow the order of
//! insertion; keys are found by a sorted index. Numbers come before dates
//! and dates before strings; strings compare byte by byte, ASCII letters
//! without case when case matching is off.
//!
//! `hb_HKeepOrder( h, .F. )` keeps the pairs sorted by key ("ordered
//! insertion, dichotomic search"), as xHarbour does with every hash. A hash
//! in associative array compatibility mode is sorted and remembers the
//! insertion order besides.

use crate::value::Value;
use std::cmp::Ordering;

/// A hash: its keys (in insertion order, or sorted), their
/// values and the per-hash options.
#[derive(Clone, Debug, PartialEq)]
pub struct Hash {
    keys: Vec<Value>,
    values: Vec<Value>,
    /// `HSetCaseMatch()`, default on.
    pub case_match: bool,
    /// `HSetAutoAdd()`, default on: assignment to a missing key adds it.
    pub auto_add: bool,
    /// `hb_HAutoAdd()` with HB_HAUTOADD_ACCESS: reading a missing key adds
    /// it with the default value.
    pub add_on_access: bool,
    /// `hb_HDefault()`.
    pub default: Option<Value>,
    /// `HSetPartition()`: page size and level as xHarbour stores them.
    /// Partitioning changes only speed there, so rHarbour keeps the values
    /// without paging.
    pub page_size: u64,
    pub level: u16,
    /// Associative array compatibility (`HSetAACompatibility()`): for each
    /// key in insertion order its one-based position in key order.
    insertion: Option<Vec<usize>>,
    /// The indexes of `keys` and `values` in key order; `None` when they are
    /// sorted themselves (`hb_HKeepOrder( h, .F. )`).
    sorted: Option<Vec<usize>>,
}

impl Default for Hash {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a value can be a key (`HB_IS_ORDERABLE`).
pub fn is_key(value: &Value) -> bool {
    matches!(
        value,
        Value::Int { .. } | Value::Double { .. } | Value::Date(_) | Value::String(..)
    )
}

/// `s_hashOrderComplex()`; `None` for a value that is not a key.
pub fn key_order(a: &Value, b: &Value, case_match: bool) -> Option<Ordering> {
    fn rank(v: &Value) -> Option<u8> {
        match v {
            Value::Int { .. } | Value::Double { .. } => Some(0),
            Value::Date(_) => Some(1),
            Value::String(..) => Some(2),
            _ => None,
        }
    }
    let (ra, rb) = (rank(a)?, rank(b)?);
    if ra != rb {
        return Some(ra.cmp(&rb));
    }
    Some(match (a, b) {
        (Value::Int { value: x, .. }, Value::Int { value: y, .. }) => x.cmp(y),
        (Value::Date(x), Value::Date(y)) => x.cmp(y),
        (Value::String(x, _), Value::String(y, _)) => {
            if case_match {
                x.as_ref().cmp(y.as_ref())
            } else {
                let upper = |s: &[u8]| s.iter().map(u8::to_ascii_uppercase).collect::<Vec<_>>();
                upper(x).cmp(&upper(y))
            }
        }
        _ => {
            let (x, y) = (a.as_f64()?, b.as_f64()?);
            x.partial_cmp(&y).unwrap_or(Ordering::Equal)
        }
    })
}

impl Hash {
    pub fn new() -> Self {
        Self {
            keys: Vec::new(),
            values: Vec::new(),
            case_match: true,
            auto_add: true,
            add_on_access: false,
            default: None,
            page_size: 0,
            level: 0,
            insertion: None,
            sorted: Some(Vec::new()),
        }
    }

    pub fn len(&self) -> usize {
        self.keys.len()
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    pub fn keys(&self) -> &[Value] {
        &self.keys
    }

    pub fn values(&self) -> &[Value] {
        &self.values
    }

    /// `hb_hashScan()`: `Ok(index)` of the key, or `Err(index)` where it
    /// would be inserted in key order (both zero-based). The bisection follows
    /// `hb_hashSurfaceScan()` step by step, so that a hash whose order no
    /// longer matches its case setting finds the same keys as in xHarbour.
    pub fn scan(&self, key: &Value) -> Result<usize, usize> {
        let place = |index: usize| self.sorted.as_ref().map_or(index, |sorted| sorted[index]);
        let order = |index: usize| match key_order(key, &self.keys[place(index)], self.case_match) {
            Some(Ordering::Less) | None => -1,
            Some(Ordering::Equal) => 0,
            Some(Ordering::Greater) => 1,
        };
        if self.keys.is_empty() {
            return Err(0);
        }
        let mut lower = 0;
        let mut higher = self.keys.len() - 1;
        let mut point = (lower + higher) / 2;
        let mut result;
        loop {
            result = order(point);
            if result == 0 {
                return Ok(place(point));
            }
            if lower == higher {
                break;
            }
            if lower == higher - 1 {
                if result < 0 {
                    return Err(lower);
                }
                result = order(higher);
                if result == 0 {
                    return Ok(place(higher));
                }
                break;
            }
            if result > 0 {
                lower = point;
            } else {
                higher = point;
            }
            point = (lower + higher) / 2;
        }
        Err(if result > 0 { higher + 1 } else { higher })
    }

    /// One-based position of a key, 0 when it is missing.
    pub fn position(&self, key: &Value) -> usize {
        self.scan(key).map_or(0, |i| i + 1)
    }

    pub fn get(&self, key: &Value) -> Option<&Value> {
        self.scan(key).ok().map(|i| &self.values[i])
    }

    /// Sets the value of an existing key or inserts a new pair, ignoring
    /// `auto_add` (`hb_hashAdd()` once the caller has checked it).
    /// Returns the zero-based index.
    pub fn insert(&mut self, key: Value, value: Value) -> usize {
        match self.scan(&key) {
            Ok(index) => {
                self.values[index] = value;
                index
            }
            Err(index) => {
                if let Some(sorted) = &mut self.sorted {
                    sorted.insert(index, self.keys.len());
                    self.keys.push(key);
                    self.values.push(value);
                    return self.keys.len() - 1;
                }
                self.keys.insert(index, key);
                self.values.insert(index, value);
                if let Some(order) = &mut self.insertion {
                    for pos in order.iter_mut() {
                        if *pos > index {
                            *pos += 1;
                        }
                    }
                    order.push(index + 1);
                }
                index
            }
        }
    }

    /// `hb_hashRemove()` of the zero-based index.
    pub fn remove_at(&mut self, index: usize) {
        self.keys.remove(index);
        self.values.remove(index);
        if let Some(sorted) = &mut self.sorted {
            sorted.retain(|&i| i != index);
            for i in sorted.iter_mut().filter(|i| **i > index) {
                *i -= 1;
            }
        }
        if let Some(order) = &mut self.insertion {
            let position = index + 1;
            order.retain(|&p| p != position);
            for pos in order.iter_mut() {
                if *pos > position {
                    *pos -= 1;
                }
            }
        }
    }

    pub fn value_at(&self, index: usize) -> &Value {
        &self.values[index]
    }

    pub fn value_at_mut(&mut self, index: usize) -> &mut Value {
        &mut self.values[index]
    }

    pub fn set_value_at(&mut self, index: usize, value: Value) {
        self.values[index] = value;
    }

    pub fn fill(&mut self, value: &Value) {
        for item in &mut self.values {
            *item = value.clone();
        }
    }

    /// Removes all pairs, the options stay (`hb_hashClear()`).
    pub fn clear(&mut self) {
        self.keys.clear();
        self.values.clear();
        for order in [&mut self.insertion, &mut self.sorted].into_iter().flatten() {
            order.clear();
        }
    }

    pub fn keeps_order(&self) -> bool {
        self.sorted.is_some()
    }

    /// The indexes of the pairs in key order.
    fn key_sorted(&self) -> Vec<usize> {
        let mut sorted: Vec<usize> = (0..self.keys.len()).collect();
        sorted.sort_by(|&a, &b| {
            key_order(&self.keys[a], &self.keys[b], self.case_match).unwrap_or(Ordering::Equal)
        });
        sorted
    }

    /// `hb_HKeepOrder()`: from now on new keys go to the end, or all keys
    /// are sorted again. An associative array has its own order.
    pub fn set_keep_order(&mut self, on: bool) {
        if self.is_aa() || on == self.keeps_order() {
            return;
        }
        if !on {
            self.sort();
        }
        self.sorted = on.then(|| self.key_sorted());
    }

    /// `hb_HSort()`: puts the pairs in key order.
    pub fn sort(&mut self) {
        if self.is_aa() {
            return;
        }
        let order = self.key_sorted();
        self.keys = order.iter().map(|&i| self.keys[i].clone()).collect();
        self.values = order.iter().map(|&i| self.values[i].clone()).collect();
        if self.keeps_order() {
            self.sorted = Some((0..self.keys.len()).collect());
        }
    }

    /// `hb_HCaseMatch()`: how keys compare from now on. A hash that keeps
    /// its order is ready for it at once.
    pub fn set_case_match(&mut self, on: bool) {
        self.case_match = on;
        if self.keeps_order() {
            self.sorted = Some(self.key_sorted());
        }
    }

    pub fn is_aa(&self) -> bool {
        self.insertion.is_some()
    }

    /// `hb_hashSetAACompatibility()`: only an empty hash can change.
    pub fn set_aa(&mut self, on: bool) -> bool {
        if !self.is_empty() || self.level > 0 {
            return false;
        }
        if on == self.is_aa() {
            return true;
        }
        self.sorted = (!on).then(Vec::new);
        self.insertion = on.then(Vec::new);
        true
    }

    /// `hb_hashAAGetRealPos()`: one-based key position of the `n`-th key in
    /// insertion order, 0 when there is none.
    pub fn aa_real_pos(&self, n: usize) -> usize {
        match &self.insertion {
            Some(order) if n >= 1 && n <= order.len() => order[n - 1],
            _ => 0,
        }
    }

    /// Insertion order as one-based key positions (`HGetVAAPos()`).
    pub fn aa_positions(&self) -> &[usize] {
        self.insertion.as_deref().unwrap_or(&[])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(v: i64) -> Value {
        Value::int_const(v)
    }

    fn s(v: &str) -> Value {
        Value::string(v)
    }

    #[test]
    fn keys_are_sorted_by_type_then_value() {
        let mut hash = Hash::new();
        hash.set_keep_order(false);
        hash.insert(s("b"), n(1));
        hash.insert(Value::Date(5), n(2));
        hash.insert(n(10), n(3));
        hash.insert(Value::double(2.5, 1), n(4));
        hash.insert(s("A"), n(5));
        let keys: Vec<_> = hash.keys().to_vec();
        assert_eq!(
            keys,
            vec![Value::double(2.5, 1), n(10), Value::Date(5), s("A"), s("b")]
        );
        assert_eq!(hash.get(&n(10)), Some(&n(3)));
        assert_eq!(hash.get(&Value::double(10.0, 1)), Some(&n(3)));
        assert_eq!(hash.position(&s("a")), 0);
        hash.case_match = false;
        assert_eq!(hash.position(&s("a")), 4);
    }

    #[test]
    fn insertion_order_kept() {
        let mut hash = Hash::new();
        for (i, key) in ["c", "a", "b", "D"].into_iter().enumerate() {
            hash.insert(s(key), n(i as i64));
        }
        assert_eq!(hash.keys(), &[s("c"), s("a"), s("b"), s("D")]);
        assert_eq!(hash.scan(&s("b")), Ok(2));
        assert_eq!(hash.scan(&s("d")), Err(4));
        hash.remove_at(1);
        hash.insert(s("a"), n(9));
        assert_eq!(hash.keys(), &[s("c"), s("b"), s("D"), s("a")]);
        assert_eq!(hash.get(&s("a")), Some(&n(9)));
        hash.set_case_match(false);
        assert_eq!(hash.scan(&s("d")), Ok(2));
        hash.set_keep_order(false);
        assert_eq!(hash.keys(), &[s("a"), s("b"), s("c"), s("D")]);
        assert_eq!(hash.scan(&s("c")), Ok(2));
    }

    #[test]
    fn insertion_order_in_aa_mode() {
        let mut hash = Hash::new();
        assert!(hash.set_aa(true));
        hash.insert(s("c"), n(1));
        hash.insert(s("a"), n(2));
        hash.insert(s("b"), n(3));
        assert_eq!(hash.aa_positions(), &[3, 1, 2]);
        hash.remove_at(0);
        assert_eq!(hash.aa_positions(), &[2, 1]);
        assert_eq!(hash.aa_real_pos(1), 2);
        assert!(!hash.set_aa(false));
    }
}
