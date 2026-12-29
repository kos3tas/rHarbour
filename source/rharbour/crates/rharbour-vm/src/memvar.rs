//! Memory variables by name: __mvGet(), __mvPut(), __mvExist(),
//! __mvScope(), the commands PUBLIC/PRIVATE by name, RELEASE, CLEAR
//! MEMORY and the .mem files of SAVE TO and RESTORE FROM
//! (`source/vm/memvars.c`).

use crate::db::DbFn;
use crate::launch::Outcome;
use crate::{Fault, Vm};
use rharbour_runtime::error::{flags, gen};
use rharbour_runtime::{RtError, Value};
use std::io::Write;

pub(crate) const FUNCTIONS: &[(&str, DbFn)] = &[
    ("__MVGET", Vm::mv_get),
    ("__MVGETDEF", Vm::mv_get_def),
    ("__MVDBGINFO", Vm::mv_dbg_info),
    ("__MVSETBASE", Vm::mv_set_base),
    ("__MVPUT", Vm::mv_put),
    ("__MVEXIST", Vm::mv_exist),
    ("__MVSCOPE", Vm::mv_scope),
    ("__MVPUBLIC", Vm::mv_public),
    ("__MVPRIVATE", Vm::mv_private),
    ("__MVXRELEASE", Vm::mv_xrelease),
    ("__MVRELEASE", Vm::mv_release),
    ("__MVCLEAR", Vm::mv_clear),
    ("__MVSAVE", Vm::mv_save),
    ("__MVRESTORE", Vm::mv_restore),
    // The names of Clipper 5.
    ("__MXRELEASE", Vm::mv_xrelease),
    ("__MRELEASE", Vm::mv_release),
    ("__MCLEAR", Vm::mv_clear),
    ("__MSAVE", Vm::mv_save),
    ("__MRESTORE", Vm::mv_restore),
];

/// Length of a variable name in a .mem file: 10 characters of Clipper,
/// 64 of the xHarbour extension.
const SHORT_NAME: usize = 10;
const LONG_NAME: usize = 64;
/// Record of a variable: the name with its zero byte, the type, the width
/// and the decimals; the rest is not used (`HB_MEM_REC_LEN`).
const fn record_len(name_len: usize) -> usize {
    name_len + 22
}

/// A mask of `SAVE ALL LIKE` and `RELEASE ALL LIKE`: `*` and `?`, no case.
fn mask_match(mask: &[u8], name: &[u8]) -> bool {
    match mask.split_first() {
        None => name.is_empty(),
        Some((b'*', rest)) => (0..=name.len()).any(|i| mask_match(rest, &name[i..])),
        Some((b'?', rest)) => !name.is_empty() && mask_match(rest, &name[1..]),
        Some((c, rest)) => {
            name.first().is_some_and(|n| n.eq_ignore_ascii_case(c)) && mask_match(rest, &name[1..])
        }
    }
}

/// Names of PUBLIC and PRIVATE: strings and arrays of strings.
fn names(vm: &Vm, args: &[Value]) -> Vec<Value> {
    let mut list = Vec::new();
    for arg in args {
        match arg {
            Value::Array(array) => list.extend(vm.heap.items(*array).iter().cloned()),
            other => list.push(other.clone()),
        }
    }
    list
}

fn var_name(value: &Value) -> Option<String> {
    match value {
        Value::String(s, _) => {
            let name = String::from_utf8_lossy(s).trim().to_uppercase();
            (!name.is_empty()).then_some(name)
        }
        _ => None,
    }
}

/// A file name of SAVE and RESTORE: `.mem` when it has no extension and
/// the SET DEFAULT directory when it has no path.
fn mem_file_name(vm: &Vm, name: &[u8]) -> Vec<u8> {
    let (dir, base) = rharbour_runtime::fs::split_mask(name);
    let mut name = name.to_vec();
    if !base.contains(&b'.') && vm.settings.more.def_extensions {
        name.extend_from_slice(b".mem");
    }
    if dir.is_empty() {
        name = rharbour_runtime::fs::with_default_dir(&name);
    }
    name
}

/// The bytes of a saved value, after its record; `None` for the types a
/// .mem file cannot hold.
fn encode(value: &Value, record: &mut [u8], name_len: usize) -> Option<Vec<u8>> {
    let kind = name_len + 1;
    let width = name_len + 6;
    let decimals = name_len + 7;
    let double = |record: &mut [u8], kind_letter: u8, number: f64| {
        record[kind] = kind_letter + 128;
        record[width] = 1;
        record[decimals] = 0;
        Some(number.to_le_bytes().to_vec())
    };
    match value {
        Value::String(text, _) if text.len() < i16::MAX as usize => {
            // The zero byte is stored too.
            let len = text.len() + 1;
            record[kind] = b'C' + 128;
            record[width] = (len & 0xFF) as u8;
            record[decimals] = (len >> 8) as u8;
            let mut data = text.to_vec();
            data.push(0);
            Some(data)
        }
        Value::Timestamp { julian, millis } => {
            double(record, b'T', f64::from(*julian) + f64::from(*millis) / 86_400_000.0)
        }
        Value::Date(julian) => double(record, b'D', f64::from(*julian)),
        Value::Int { value, width: w } => {
            record[kind] = b'N' + 128;
            record[width] = *w as u8;
            record[decimals] = 0;
            Some((*value as f64).to_le_bytes().to_vec())
        }
        Value::Double { value, width: w, decimals: d } => {
            record[kind] = b'N' + 128;
            record[width] = (*w + if *d == 0 { 0 } else { *d + 1 }) as u8;
            record[decimals] = *d as u8;
            Some(value.to_le_bytes().to_vec())
        }
        Value::Logical(flag) => {
            record[kind] = b'L' + 128;
            record[width] = 1;
            record[decimals] = 0;
            Some(vec![u8::from(*flag)])
        }
        _ => None,
    }
}

/// Reads the value of a record; `None` when the file ends early or the
/// type is unknown.
fn decode(record: &[u8], name_len: usize, data: &mut &[u8]) -> Option<Value> {
    let kind = record[name_len + 1].wrapping_sub(128);
    let width = u16::from(record[name_len + 6]);
    let decimals = u16::from(record[name_len + 7]);
    let mut take = |n: usize| {
        if data.len() < n {
            return None;
        }
        let (head, tail) = data.split_at(n);
        *data = tail;
        Some(head)
    };
    let number = |bytes: &[u8]| f64::from_le_bytes(bytes.try_into().expect("8 bytes"));
    match kind {
        b'C' => {
            let len = usize::from(width + decimals * 256);
            let bytes = take(len)?;
            Some(Value::string(&bytes[..len.saturating_sub(1)]))
        }
        b'N' => {
            let value = number(take(8)?);
            let width = width.saturating_sub(if decimals == 0 { 0 } else { decimals + 1 });
            if decimals == 0 && value.fract() == 0.0 && value.abs() < 1e15 {
                Some(Value::Int { value: value as i64, width })
            } else {
                Some(Value::Double { value, width, decimals })
            }
        }
        b'D' => Some(Value::Date(number(take(8)?) as i32)),
        b'T' => {
            let value = number(take(8)?);
            let julian = value.floor();
            let millis = ((value - julian) * 86_400_000.0).round() as i32;
            Some(Value::Timestamp { julian: julian as i32, millis })
        }
        b'L' => Some(Value::Logical(take(1)?[0] != 0)),
        _ => None,
    }
}

/// HB_MV_* of hbmemvar.ch.
const NOT_FOUND: i64 = -2;
const UNKNOWN: i64 = -1;
const ERROR: i64 = 0;
const PUBLIC: i64 = 1;
const PRIVATE_GLOBAL: i64 = 2;
const PRIVATE_LOCAL: i64 = 4;

fn name_arg(args: &[Value]) -> Option<String> {
    match args.first() {
        Some(Value::String(s, _)) => Some(String::from_utf8_lossy(s).trim().to_uppercase()),
        _ => None,
    }
}

impl Vm {
    fn known_symbol(&self, name: &str) -> Option<u32> {
        self.symbol_ids.get(name).copied()
    }

    /// __mvGet( cName ): the value; an unknown variable is error 1003.
    fn mv_get(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let Some(name) = name_arg(args) else {
            return Err(RtError::base(gen::ARG, 3009, "__MVGET", args).into());
        };
        match self.known_symbol(&name).and_then(|s| self.symbols[s as usize].memvar.last()) {
            Some(cell) => Ok(self.heap.cell(*cell).clone()),
            None => Err(RtError::base(gen::NOVAR, 1003, name, &[]).with_flags(flags::CAN_RETRY).into()),
        }
    }

    /// __mvGetDef( cName, [xDefault] ): the value, or `xDefault` when there
    /// is no such variable.
    fn mv_get_def(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let Some(name) = name_arg(args) else {
            return Err(RtError::arg(3009, "__MVGETDEF", args).into());
        };
        Ok(match self.known_symbol(&name).and_then(|s| self.symbols[s as usize].memvar.last()) {
            Some(cell) => self.heap.cell(*cell).clone(),
            None => args.get(1).cloned().unwrap_or(Value::Nil),
        })
    }

    /// __mvDbgInfo( nScope ): how many variables there are, 1 PUBLIC, 2
    /// PRIVATE of the callers, 4 PRIVATE of this function, others all
    /// PRIVATE. With `nPos` and `@cName` the value of one and its name,
    /// "?" when there is none.
    fn mv_dbg_info(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let number = |i: usize| args.get(i).and_then(Value::param_num).unwrap_or(0.0) as i64;
        let base = self.visible_frame().map_or(0, |f| f.privates_base).min(self.privates.len());
        let list: Vec<u32> = match number(0) {
            1 => self.memvar_names(true).into_iter().map(|(symbol, _)| symbol).collect(),
            2 => self.privates[..base].iter().rev().copied().collect(),
            4 => self.privates[base..].iter().rev().copied().collect(),
            _ => self.privates.iter().rev().copied().collect(),
        };
        if args.is_empty() {
            return Ok(Value::Nil);
        }
        if args.len() < 3 {
            return Ok(Value::int_push(list.len() as i64));
        }
        let symbol = usize::try_from(number(1) - 1).ok().and_then(|i| list.get(i)).copied();
        let (name, value) = match symbol.map(|s| &self.symbols[s as usize]) {
            Some(symbol) => (
                Value::string(symbol.name.as_bytes()),
                symbol.memvar.last().map_or(Value::Nil, |cell| self.heap.cell(*cell).clone()),
            ),
            None => (Value::string("?"), Value::Nil),
        };
        self.set_ref_arg(2, name);
        Ok(value)
    }

    /// __mvSetBase(): the PRIVATE variables made so far stay when this
    /// function returns; the caller takes them over.
    fn mv_set_base(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let count = self.privates.len();
        if let Some(frame) = self.frames.iter_mut().rev().find(|f| !f.hidden) {
            frame.privates_base = count;
        }
        Ok(Value::Nil)
    }

    /// __mvPut( cName, xValue ): assigns, creating a PRIVATE variable when
    /// the name is not a variable yet.
    fn mv_put(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let Some(name) = name_arg(args) else {
            return Err(RtError::base(gen::ARG, 3010, "__MVPUT", args).into());
        };
        let value = args.get(1).cloned().unwrap_or(Value::Nil);
        let symbol = self.symbol(&name);
        self.store_memvar(symbol, value.clone());
        Ok(value)
    }

    fn mv_exist(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let found = name_arg(args)
            .and_then(|n| self.known_symbol(&n))
            .is_some_and(|s| !self.symbols[s as usize].memvar.is_empty());
        Ok(Value::Logical(found))
    }

    /// __mvScope( cName ) -> HB_MV_*.
    fn mv_scope(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let scope = match name_arg(args) {
            None => ERROR,
            Some(name) => match self.known_symbol(&name) {
                None => NOT_FOUND,
                Some(s) if self.symbols[s as usize].memvar.is_empty() => UNKNOWN,
                Some(s) => {
                    // __mvScope() is a level of its own in xHarbour and
                    // Harbour: no PRIVATE variable is local to it, so the
                    // ones of its caller are PRIVATE_GLOBAL as well.
                    let base = self.privates.len();
                    match self.privates.iter().rposition(|p| *p == s) {
                        Some(at) if at >= base => PRIVATE_LOCAL,
                        Some(_) => PRIVATE_GLOBAL,
                        None => PUBLIC,
                    }
                }
            },
        };
        Ok(Value::Int { value: scope, width: 10 })
    }

    /// Whether the bottom cell of a symbol is a PUBLIC variable.
    fn has_public(&self, symbol: u32) -> bool {
        let privates = self.privates.iter().filter(|p| **p == symbol).count();
        self.symbols[symbol as usize].memvar.len() > privates
    }

    /// __mvPublic( cName | aNames, ... ).
    fn mv_public(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        for item in names(self, args) {
            if let Some(name) = var_name(&item) {
                let symbol = self.symbol(&name);
                self.declare_memvar(symbol, true);
            }
        }
        Ok(Value::Nil)
    }

    /// __mvPrivate( cName | aNames, ... ): the variables belong to the
    /// function that calls it.
    fn mv_private(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        for item in names(self, args) {
            if let Some(name) = var_name(&item) {
                let symbol = self.symbol(&name);
                self.declare_memvar(symbol, false);
            }
        }
        Ok(Value::Nil)
    }

    /// __mvXRelease( cName | aNames, ... ) of `RELEASE <vars>`: the
    /// visible PRIVATE variable of a name becomes NIL, otherwise the PUBLIC
    /// one is released.
    fn mv_xrelease(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        for item in names(self, args) {
            let Some(name) = var_name(&item) else {
                if !matches!(item, Value::String(..)) {
                    return Err(RtError::base(gen::ARG, 3008, "RELEASE", &[item]).into());
                }
                continue;
            };
            let Some(symbol) = self.known_symbol(&name) else {
                continue;
            };
            if self.privates.contains(&symbol) {
                let cell = *self.symbols[symbol as usize].memvar.last().expect("private");
                self.heap.set_cell(cell, Value::Nil);
            } else if self.has_public(symbol) {
                self.symbols[symbol as usize].memvar.clear();
            }
        }
        Ok(Value::Nil)
    }

    /// __mvRelease( cMask, lInclude ) of `RELEASE ALL [LIKE|EXCEPT]`: the
    /// PRIVATE variables of the current function that match become NIL.
    fn mv_release(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let Some(Value::String(mask, _)) = args.first() else {
            return Ok(Value::Nil);
        };
        let mut include = !matches!(args.get(1), Some(Value::Logical(false)));
        if mask.first() == Some(&b'*') {
            include = true;
        }
        let base = self.visible_frame().map_or(0, |f| f.privates_base);
        for at in (base..self.privates.len()).rev() {
            let symbol = self.privates[at];
            let matched = mask_match(mask, self.symbols[symbol as usize].name.as_bytes());
            if matched == include {
                let cell = *self.symbols[symbol as usize].memvar.last().expect("private");
                self.heap.set_cell(cell, Value::Nil);
            }
        }
        Ok(Value::Nil)
    }

    /// `hb_memvarClearAll()`: releases every PUBLIC and PRIVATE variable
    /// but GETLIST.
    fn clear_memvars(&mut self) {
        let getlist = self.known_symbol("GETLIST");
        for (id, symbol) in self.symbols.iter_mut().enumerate() {
            if Some(id as u32) != getlist {
                symbol.memvar.clear();
            }
        }
        self.privates.retain(|p| Some(*p) == getlist);
        for frame in &mut self.frames {
            frame.privates_base = 0;
        }
    }

    /// __mvClear() of `CLEAR MEMORY`.
    fn mv_clear(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        self.clear_memvars();
        Ok(Value::Nil)
    }

    /// __mvSave( cFile, cMask, lInclude [, lLongNames] ) of `SAVE TO`.
    /// The records go in descending order of the names, as xHarbour
    /// writes them.
    fn mv_save(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let (Some(Value::String(file, _)), Some(Value::String(mask, _)), Some(Value::Logical(include))) =
            (args.first(), args.get(1), args.get(2))
        else {
            return Err(RtError::base(gen::ARG, 2008, "__MSAVE", args).into());
        };
        let name_len = if matches!(args.get(3), Some(Value::Logical(true))) {
            LONG_NAME
        } else {
            SHORT_NAME
        };
        let all = mask.first() == Some(&b'*');
        let mut data = Vec::new();
        let mut symbols: Vec<usize> = (0..self.symbols.len())
            .filter(|s| !self.symbols[*s].memvar.is_empty())
            .collect();
        symbols.sort_by(|a, b| self.symbols[*b].name.cmp(&self.symbols[*a].name));
        for s in symbols {
            let symbol = &self.symbols[s];
            let matched = all || mask_match(mask, symbol.name.as_bytes());
            if matched != *include {
                continue;
            }
            let value = self.heap.cell(*symbol.memvar.last().expect("memvar")).clone();
            let mut record = vec![0u8; record_len(name_len)];
            let name = symbol.name.as_bytes();
            let n = name.len().min(name_len);
            record[..n].copy_from_slice(&name[..n]);
            if let Some(bytes) = encode(&value, &mut record, name_len) {
                data.extend_from_slice(&record);
                data.extend_from_slice(&bytes);
            }
        }
        data.push(0x1A);
        let name = mem_file_name(self, file);
        let path = rharbour_runtime::fs::os_path(&name, self.settings.codepage);
        loop {
            match std::fs::write(&path, &data) {
                Ok(()) => break,
                Err(e) => {
                    let mut error = RtError::base(gen::CREATE, 2006, "", &args[..3])
                        .with_flags(flags::CAN_DEFAULT | flags::CAN_RETRY);
                    error.os_code = rharbour_runtime::fs::dos_error(&e).into();
                    error.file_name = String::from_utf8_lossy(&name).into();
                    match self.launch_error(error, None, out).map_err(Fault::Unwind)? {
                        Outcome::Retry => continue,
                        _ => break,
                    }
                }
            }
        }
        Ok(Value::Nil)
    }

    /// __mvRestore( cFile, lAdditive [, lLongNames [, cMask [, lInclude ]]] )
    /// of `RESTORE FROM`: without ADDITIVE all variables are released
    /// first; new variables are PRIVATE of the caller. Returns the last
    /// value read, .F. when the file does not open.
    fn mv_restore(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let (Some(Value::String(file, _)), Some(Value::Logical(additive))) =
            (args.first(), args.get(1))
        else {
            return Err(RtError::base(gen::ARG, 2007, "__MRESTORE", args).into());
        };
        let name_len = if matches!(args.get(2), Some(Value::Logical(true))) {
            LONG_NAME
        } else {
            SHORT_NAME
        };
        let mask: Vec<u8> = match args.get(3) {
            Some(Value::String(m, _)) => m.to_vec(),
            _ => b"*".to_vec(),
        };
        let include = !matches!(args.get(4), Some(Value::Logical(false)));
        if !additive {
            self.clear_memvars();
        }
        let name = mem_file_name(self, file);
        let page = self.settings.codepage;
        let name = rharbour_runtime::fs::with_defaults(&name, page);
        let path = rharbour_runtime::fs::os_path(&name, page);
        let bytes = loop {
            match std::fs::read(&path) {
                Ok(bytes) => break bytes,
                Err(e) => {
                    let mut error = RtError::base(gen::OPEN, 2005, "", &args[..2])
                        .with_flags(flags::CAN_DEFAULT | flags::CAN_RETRY);
                    error.os_code = rharbour_runtime::fs::dos_error(&e).into();
                    error.file_name = String::from_utf8_lossy(&name).into();
                    match self.launch_error(error, None, out).map_err(Fault::Unwind)? {
                        Outcome::Retry => continue,
                        _ => return Ok(Value::Logical(false)),
                    }
                }
            }
        };
        let mut data = &bytes[..];
        let mut last = Value::Nil;
        let size = record_len(name_len);
        while data.len() >= size {
            let (record, rest) = data.split_at(size);
            data = rest;
            let end = record[..=name_len].iter().position(|b| *b == 0).unwrap_or(name_len);
            let var = String::from_utf8_lossy(&record[..end]).to_uppercase();
            let Some(value) = decode(record, name_len, &mut data) else {
                return Err(self.internal_error(9100).into());
            };
            let matched = mask.first() == Some(&b'*') || mask_match(&mask, var.as_bytes());
            if matched == include && !var.is_empty() {
                let symbol = self.symbol(&var);
                self.store_memvar(symbol, value.clone());
            }
            last = value;
        }
        Ok(last)
    }
}
