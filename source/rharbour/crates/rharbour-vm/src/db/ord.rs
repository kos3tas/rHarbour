//! Orders in the VM: INDEX ON, SET INDEX, SET ORDER, SEEK, scopes and the
//! Ord* functions (`source/rdd/dbcmd.c`, `dbcmd53.c`, `dbcmdx.c`,
//! `rddord.prg`), and the parts of `source/rdd/dbfntx/dbfntx1.c` that
//! evaluate expressions: key and FOR values for the driver, building an
//! order (`hb_ntxTagCreate()`), opening one (`hb_ntxTagLoad()`), block
//! scopes and the walks that apply the record filter between their steps.
//! `hb_ntxOrderInfo()` is [`Vm::order_info`].

use super::*;
use rharbour_rdd::tagtree::TagTree;
use rharbour_rdd::bag::Bag;
use rharbour_rdd::{ntx, KeyVals, NewOrder, OrdCond, RelMove, Tag};

pub(crate) const ORD_FUNCTIONS: &[(&str, DbFn)] = &[
    ("ORDCONDSET", Vm::ord_cond_set),
    ("ORDCREATE", Vm::ord_create),
    ("DBCREATEINDEX", Vm::db_create_index),
    ("ORDLISTADD", Vm::ord_list_add),
    ("DBSETINDEX", Vm::db_set_index),
    ("ORDLISTCLEAR", Vm::ord_list_clear),
    ("DBCLEARINDEX", Vm::ord_list_clear),
    ("ORDLISTREBUILD", Vm::ord_list_rebuild),
    ("DBREINDEX", Vm::ord_list_rebuild),
    ("ORDSETFOCUS", Vm::ord_set_focus),
    ("DBSETORDER", Vm::db_set_order),
    ("INDEXORD", Vm::index_ord),
    ("ORDKEY", Vm::ord_key),
    ("INDEXKEY", Vm::index_key),
    ("ORDFOR", Vm::ord_for),
    ("ORDNAME", Vm::ord_name),
    ("ORDNUMBER", Vm::ord_number),
    ("ORDBAGNAME", Vm::ord_bag_name),
    ("ORDBAGEXT", Vm::ord_bag_ext),
    ("INDEXEXT", Vm::ord_bag_ext),
    ("ORDCOUNT", Vm::ord_count),
    ("ORDKEYCOUNT", Vm::ord_key_count),
    ("ORDKEYNO", Vm::ord_key_no),
    ("ORDKEYVAL", Vm::ord_key_val),
    ("ORDDESCEND", Vm::ord_descend),
    ("ORDISUNIQUE", Vm::ord_is_unique),
    ("ORDCUSTOM", Vm::ord_custom),
    ("ORDKEYADD", Vm::ord_key_add),
    ("ORDKEYDEL", Vm::ord_key_del),
    ("ORDKEYGOTO", Vm::ord_key_goto),
    ("ORDKEYRELPOS", Vm::ord_key_rel_pos),
    ("ORDFINDREC", Vm::ord_find_rec),
    ("ORDSKIPRAW", Vm::ord_skip_raw),
    ("ORDSKIPUNIQUE", Vm::ord_skip_unique),
    ("ORDSCOPE", Vm::ord_scope),
    ("ORDDESTROY", Vm::ord_destroy),
    ("ORDBAGCLEAR", Vm::ord_bag_clear),
    ("ORDWILDSEEK", Vm::ord_wild_seek),
    ("DBORDERINFO", Vm::db_order_info),
    ("DBSEEK", Vm::db_seek),
];

/// Keys of an order with their records, as collected for building it.
type Keys = Vec<(Vec<u8>, u32)>;

/// `DBOI_*` request codes (`include/dbinfo.ch`).
mod dboi {
    pub const CONDITION: i64 = 1;
    pub const EXPRESSION: i64 = 2;
    pub const POSITION: i64 = 3;
    pub const RECNO: i64 = 4;
    pub const NAME: i64 = 5;
    pub const NUMBER: i64 = 6;
    pub const BAGNAME: i64 = 7;
    pub const BAGEXT: i64 = 8;
    pub const ORDERCOUNT: i64 = 9;
    pub const FILEHANDLE: i64 = 10;
    pub const ISCOND: i64 = 11;
    pub const ISDESC: i64 = 12;
    pub const UNIQUE: i64 = 13;
    pub const FULLPATH: i64 = 20;
    pub const KEYTYPE: i64 = 24;
    pub const KEYSIZE: i64 = 25;
    pub const KEYCOUNT: i64 = 26;
    pub const KEYDEC: i64 = 28;
    pub const HPLOCKING: i64 = 29;
    pub const LOCKOFFSET: i64 = 35;
    pub const KEYADD: i64 = 36;
    pub const KEYDELETE: i64 = 37;
    pub const KEYVAL: i64 = 38;
    pub const SCOPETOP: i64 = 39;
    pub const SCOPEBOTTOM: i64 = 40;
    pub const SCOPETOPCLEAR: i64 = 41;
    pub const SCOPEBOTTOMCLEAR: i64 = 42;
    pub const CUSTOM: i64 = 45;
    pub const SKIPUNIQUE: i64 = 46;
    pub const KEYSINCLUDED: i64 = 50;
    pub const KEYNORAW: i64 = 51;
    pub const KEYCOUNTRAW: i64 = 52;
    pub const SKIPEVAL: i64 = 100;
    pub const SKIPEVALBACK: i64 = 101;
    pub const SKIPREGEX: i64 = 102;
    pub const SKIPREGEXBACK: i64 = 103;
    pub const SKIPWILD: i64 = 104;
    pub const SKIPWILDBACK: i64 = 105;
    pub const SCOPEEVAL: i64 = 106;
    pub const FINDREC: i64 = 107;
    pub const FINDRECCONT: i64 = 108;
    pub const SCOPESET: i64 = 109;
    pub const SCOPECLEAR: i64 = 110;
    pub const BAGCOUNT: i64 = 111;
    pub const BAGNUMBER: i64 = 112;
    pub const BAGORDER: i64 = 113;
    pub const ISMULTITAG: i64 = 114;
    pub const ISSORTRECNO: i64 = 115;
    pub const LARGEFILE: i64 = 116;
    pub const TEMPLATE: i64 = 117;
    pub const MULTIKEY: i64 = 118;
    pub const CHGONLY: i64 = 119;
    pub const PARTIAL: i64 = 120;
    pub const SHARED: i64 = 121;
    pub const ISREADONLY: i64 = 122;
    pub const READLOCK: i64 = 123;
    pub const WRITELOCK: i64 = 124;
    pub const UPDATECOUNTER: i64 = 125;
    pub const EVALSTEP: i64 = 126;
    pub const ISREINDEX: i64 = 127;
    pub const I_BAGNAME: i64 = 128;
    pub const I_TAGNAME: i64 = 129;
    pub const RELKEYPOS: i64 = 130;
    pub const INDEXTYPE: i64 = 132;
    /// `DBOI_TYPE_*`.
    pub const TYPE_UNDEF: i64 = -1;
    pub const TYPE_NONCOMPACT: i64 = 1;
    pub const TYPE_COMPOUND: i64 = 3;
}

/// The default extension of order files (`RDDI_ORDBAGEXT`).
fn bag_ext(driver: &str) -> Option<&'static str> {
    match driver {
        "DBFNTX" => Some(".ntx"),
        "DBFCDX" => Some(".cdx"),
        _ => None,
    }
}

/// `hb_parnl()` of a record number argument.
fn record_of(value: &Option<Value>) -> u32 {
    value.as_ref().and_then(Value::as_f64).map_or(0, |n| {
        if n >= 1.0 {
            n.min(f64::from(u32::MAX)) as u32
        } else {
            0
        }
    })
}

/// `hb_itemGetNL()`: a number truncated, 0 for other values.
fn item_long(value: Option<&Value>) -> i64 {
    value.and_then(Value::as_f64).map_or(0, |n| n as i64)
}

/// `hb_ntxItemTypeCmp( hb_ntxItemType() )`: the key type a scope value
/// must have; timestamps compare as dates.
fn scope_type(value: &Value) -> u8 {
    match value {
        Value::Timestamp { .. } => b'D',
        other => Tag::value_type(other),
    }
}

/// `hb_strMatchWild()`: whether `pattern` with `*` and `?` matches the
/// start of `text` (the text may go on after the pattern ends). The text
/// ends at a NUL byte.
pub(crate) fn match_wild(text: &[u8], pattern: &[u8]) -> bool {
    let text = &text[..text.iter().position(|c| *c == 0).unwrap_or(text.len())];
    let pattern = &pattern[..pattern
        .iter()
        .position(|c| *c == 0)
        .unwrap_or(pattern.len())];
    // Positions where the last star may take one more character.
    let (mut p, mut t) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while p < pattern.len() {
        if pattern[p] == b'*' {
            star = Some((p + 1, t));
            p += 1;
        } else if t < text.len() && (pattern[p] == b'?' || pattern[p] == text[t]) {
            p += 1;
            t += 1;
        } else if let Some((sp, st)) = star.filter(|&(_, st)| st < text.len()) {
            star = Some((sp, st + 1));
            p = sp;
            t = st + 1;
        } else {
            return false;
        }
    }
    true
}

/// The OS handle of an index file (`DBOI_FILEHANDLE`).
fn file_handle(file: &std::fs::File) -> i64 {
    #[cfg(unix)]
    {
        use std::os::unix::io::AsRawFd;
        i64::from(file.as_raw_fd())
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        file.as_raw_handle() as isize as i64
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = file;
        -1
    }
}

/// The file name without directory and extension (`DBOI_BAGNAME`).
fn base_name(name: &[u8]) -> Vec<u8> {
    let start = name
        .iter()
        .rposition(|c| *c == b'/' || *c == b'\\' || *c == b':')
        .map_or(0, |p| p + 1);
    let file = &name[start..];
    let end = file
        .iter()
        .rposition(|c| *c == b'.')
        .filter(|p| *p > 0)
        .unwrap_or(file.len());
    file[..end].to_vec()
}

impl Vm {
    // ----- keys for the driver -------------------------------------------------------

    /// Evaluates `block` in area `number`, with the table's code page
    /// selected when `table_cp` (`hb_ntxEvalKey()`).
    fn eval_key_block(
        &mut self,
        number: u16,
        block: &Value,
        table_cp: bool,
        out: &mut dyn Write,
    ) -> Result<Option<Value>, Fault> {
        let Some(area) = self.areas.get(number) else {
            return Ok(None);
        };
        if !table_cp {
            return self.eval_in_area(number, block, out);
        }
        let saved = std::mem::replace(&mut self.settings.codepage, area.codepage);
        let result = self.eval_in_area(number, block, out);
        self.settings.codepage = saved;
        result
    }

    /// The key and FOR result of order `n` for the current record.
    fn order_key(
        &mut self,
        number: u16,
        n: usize,
        with_for: bool,
        out: &mut dyn Write,
    ) -> Result<Option<(Vec<u8>, bool)>, Fault> {
        let Some((key_block, for_block)) = self
            .areas
            .get(number)
            .filter(|a| n < a.order_count())
            .map(|a| {
                (
                    a.order_tag(n).key_block.clone(),
                    a.order_tag(n).for_block.clone(),
                )
            })
        else {
            return Ok(None);
        };
        let Some(value) = self.eval_key_block(number, &key_block, true, out)? else {
            return Ok(None);
        };
        let mut for_ok = true;
        if let (true, Some(block)) = (with_for, for_block) {
            match self.eval_key_block(number, &block, false, out)? {
                Some(result) => for_ok = truth(&result),
                None => return Ok(None),
            }
        }
        let Some(area) = self.areas.get(number).filter(|a| n < a.order_count()) else {
            return Ok(None);
        };
        let (key, _) = area.order_tag(n).tag.key_of(&value, None);
        Ok(Some((key, for_ok)))
    }

    /// Keys of the current record for every maintained order. A key
    /// expression may call functions that work with the same record
    /// (`Deleted()`, `RecNo()`); they must not ask for the keys again.
    fn order_keys(&mut self, number: u16, out: &mut dyn Write) -> Result<Option<KeyVals>, Fault> {
        self.keying.push(number);
        let keys = self.eval_order_keys(number, out);
        self.keying.pop();
        keys
    }

    fn eval_order_keys(&mut self, number: u16, out: &mut dyn Write) -> Result<Option<KeyVals>, Fault> {
        let maintained: Vec<bool> = match self.areas.get(number) {
            Some(area) => (0..area.order_count())
                .map(|n| area.maintained(n))
                .collect(),
            None => return Ok(None),
        };
        let mut keys = Vec::with_capacity(maintained.len());
        for (n, wanted) in maintained.into_iter().enumerate() {
            if !wanted {
                keys.push(None);
                continue;
            }
            match self.order_key(number, n, true, out)? {
                Some(key) => keys.push(Some(key)),
                None => return Ok(None),
            }
        }
        Ok(Some(keys))
    }

    /// Hands over the keys of a changed record before an operation that
    /// may write it; `false` when the area went away.
    pub(super) fn prepare_cold(&mut self, number: u16, out: &mut dyn Write) -> Result<bool, Fault> {
        if self.keying.contains(&number) || !self.areas.get(number).is_some_and(|a| a.wants_cold_keys()) {
            return Ok(true);
        }
        let Some(keys) = self.order_keys(number, out)? else {
            return Ok(false);
        };
        match self.areas.get(number) {
            Some(area) => {
                area.set_cold_keys(keys);
                Ok(true)
            }
            None => Ok(false),
        }
    }

    /// Hands over the keys of a record before its first change.
    pub(super) fn prepare_hot(&mut self, number: u16, out: &mut dyn Write) -> Result<bool, Fault> {
        if !self.force_relation(number, out)? {
            return Ok(false);
        }
        if self.keying.contains(&number) || !self.areas.get(number).is_some_and(|a| a.wants_hot_keys()) {
            return Ok(true);
        }
        let Some(keys) = self.order_keys(number, out)? else {
            return Ok(false);
        };
        match self.areas.get(number) {
            Some(area) => {
                area.set_hot_keys(keys);
                Ok(true)
            }
            None => Ok(false),
        }
    }

    /// Hands over the key of the current record in order `n` when the
    /// driver has to look for it.
    pub(super) fn prepare_cur(
        &mut self,
        number: u16,
        n: usize,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        if !self.areas.get(number).is_some_and(|a| a.wants_cur_key(n)) {
            return Ok(true);
        }
        let Some((key, _)) = self.order_key(number, n, false, out)? else {
            return Ok(false);
        };
        match self.areas.get(number) {
            Some(area) => {
                area.set_cur_key(n, key);
                Ok(true)
            }
            None => Ok(false),
        }
    }

    /// `hb_ntxTagRefreshScope()`: scopes set with a block take the block's
    /// value again. `false` when the area went away.
    pub(super) fn refresh_scope(
        &mut self,
        number: u16,
        n: usize,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        for top in [true, false] {
            let block = match self.areas.get(number) {
                Some(area) if n < area.order_count() => {
                    let state = area.order_tag(n);
                    let scope = if top {
                        &state.scope_top
                    } else {
                        &state.scope_bottom
                    };
                    match &scope.item {
                        Some(block @ Value::Block(_)) => block.clone(),
                        _ => continue,
                    }
                }
                Some(_) => return Ok(true),
                None => return Ok(false),
            };
            let Some(value) = self.eval_in_area(number, &block, out)? else {
                return Ok(false);
            };
            let runtime = self.settings.codepage;
            let Some(area) = self.areas.get(number).filter(|a| n < a.order_count()) else {
                return Ok(false);
            };
            let table = area.codepage;
            let state = area.order_tag_mut(n);
            let (key, len) = state.tag.key_of(&value, Some((runtime, table)));
            let scope = if top {
                &mut state.scope_top
            } else {
                &mut state.scope_bottom
            };
            scope.key = key;
            scope.len = len;
        }
        Ok(true)
    }

    /// [`Vm::refresh_scope`] of the controlling order.
    pub(super) fn refresh_cur_scope(
        &mut self,
        number: u16,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        match self.areas.get(number).and_then(|a| a.cur_order()) {
            Some(n) => self.refresh_scope(number, n, out),
            None => Ok(true),
        }
    }

    /// `SELF_SKIPRAW()`: in the controlling order the driver may need the
    /// key of the current record.
    pub(super) fn skip_raw(
        &mut self,
        number: u16,
        count: i64,
        out: &mut dyn Write,
    ) -> Result<Option<()>, Fault> {
        if !self.force_relation(number, out)? {
            return Ok(None);
        }
        if count != 0 {
            if let Some(n) = self.areas.get(number).and_then(|a| a.cur_order()) {
                if !self.refresh_scope(number, n, out)? || !self.prepare_cur(number, n, out)? {
                    return Ok(None);
                }
            }
        }
        self.trigger_update(number, out)?;
        self.rdd(number, |a| a.skip_raw(count), out)
    }

    // ----- helpers -----------------------------------------------------------------------

    /// `SELF_COMPILE()` of an expression into a block; `None` when it does
    /// not compile.
    fn compile_block(&mut self, text: &[u8], out: &mut dyn Write) -> Result<Option<Value>, Fault> {
        let source = [b"{||".as_slice(), text, b"}"].concat();
        let Some((unit, _)) = self.compile_macro(&source, rharbour_bytecode::MacroKind::Value) else {
            return Ok(None);
        };
        let frames = self.frames.len();
        self.enter_macro(unit, 0)?;
        let value = self.execute(out, frames)?;
        Ok(Some(value))
    }

    /// Launches a driver error; true when it asks for a retry.
    pub(crate) fn area_error(&mut self, error: RtError, out: &mut dyn Write) -> Result<bool, Fault> {
        let level = self.db_native.clone();
        Ok(matches!(
            self.launch_rdd(error, level, out)?,
            Outcome::Retry
        ))
    }

    /// The current area if its driver keeps orders, else the
    /// "unsupported" error of `hb_waUnsupported()`; `None` when there is
    /// no area or the error was raised.
    fn order_area(&mut self, name: &str, out: &mut dyn Write) -> Result<Option<u16>, Fault> {
        let Some(number) = self.current_area() else {
            return Err(not_table(name));
        };
        let supported = self
            .areas
            .get(number)
            .is_some_and(|a| a.has_order_support());
        if !supported {
            let error = match self.areas.get(number) {
                Some(area) => area.error(gen::UNSUPPORTED, 0, None, 0, 0),
                None => return Ok(None),
            };
            self.area_error(error, out)?;
            return Ok(None);
        }
        Ok(Some(number))
    }

    /// `hb_ntxFindTag()`: the order an order argument and a bag argument
    /// name; the controlling order when the order is neither a string
    /// nor a number.
    fn find_order(
        &mut self,
        number: u16,
        order: Option<&Value>,
        bag: Option<&Value>,
    ) -> Option<usize> {
        let area = self.areas.get(number)?;
        let order = match order {
            Some(v @ Value::String(..)) => v,
            Some(v) if v.is_numeric() => v,
            _ => return area.cur_order(),
        };
        let bags = area.bags().len();
        let mut fixed = false;
        let first = match bag {
            Some(Value::String(name, _)) if !name.is_empty() => {
                fixed = true;
                if matches!(order, Value::String(..)) {
                    area.find_bag(name)
                } else {
                    (bags > 0).then_some(0)
                }
            }
            _ => {
                let n = item_long(bag);
                if n > 0 {
                    fixed = true;
                    Some(n as usize - 1).filter(|b| *b < bags)
                } else if n < 0 {
                    None
                } else {
                    (bags > 0).then_some(0)
                }
            }
        }?;
        match order {
            Value::String(name, _) => {
                let last = if fixed { first + 1 } else { bags };
                (first..last).find_map(|b| {
                    area.bags()[b]
                        .find_tag_by_name(name)
                        .map(|t| area.order_of(b, t))
                })
            }
            _ => {
                let i = item_long(Some(order)) - 1;
                if i < 0 {
                    return None;
                }
                let i = i as usize;
                if fixed {
                    (i < area.bags()[first].tag_count()).then(|| area.order_of(first, i))
                } else {
                    let n = area.order_of(first, 0) + i;
                    (n < area.order_count()).then_some(n)
                }
            }
        }
    }

    /// Runs `op` with order `n` as the controlling order, as the walks of
    /// `hb_ntxOrdSkipWild()` and friends do.
    fn with_cur_order<T>(
        &mut self,
        number: u16,
        n: usize,
        op: impl FnOnce(&mut Vm) -> Result<T, Fault>,
    ) -> Result<T, Fault> {
        let saved = self.areas.get(number).map_or(0, |a| a.order());
        if let Some(area) = self.areas.get(number) {
            area.set_order(n + 1);
        }
        let result = op(self);
        if let Some(area) = self.areas.get(number) {
            area.set_order(saved);
        }
        result
    }
    // ----- building orders ---------------------------------------------------------

    /// Collects the keys of a new or rebuilt order (`hb_ntxTagCreate()`)
    /// with the table's code page selected; `None` when it failed (the
    /// error was raised).
    #[allow(clippy::too_many_arguments)]
    fn collect_keys(
        &mut self,
        number: u16,
        tag: &Tag,
        file_name: &[u8],
        key_block: &Value,
        for_block: Option<&Value>,
        cond: Option<&OrdCond>,
        partial: &mut bool,
        out: &mut dyn Write,
    ) -> Result<Option<Keys>, Fault> {
        let Some(area) = self.areas.get(number) else {
            return Ok(None);
        };
        let cp = area.codepage;
        let saved_cp = std::mem::replace(&mut self.settings.codepage, cp);
        let result = self.collect_keys_cp(
            number, tag, file_name, key_block, for_block, cond, partial, out,
        );
        self.settings.codepage = saved_cp;
        result
    }

    #[allow(clippy::too_many_arguments)]
    fn collect_keys_cp(
        &mut self,
        number: u16,
        tag: &Tag,
        file_name: &[u8],
        key_block: &Value,
        for_block: Option<&Value>,
        cond: Option<&OrdCond>,
        partial: &mut bool,
        out: &mut dyn Write,
    ) -> Result<Option<Keys>, Fault> {
        let mut keys = Vec::new();
        if tag.custom {
            return Ok(Some(keys));
        }
        let Some(rec_count) = self.rdd(number, |a| Ok(a.rec_count()), out)? else {
            return Ok(None);
        };
        if rec_count == 0 {
            return Ok(Some(keys));
        }
        let Some(area) = self.areas.get(number) else {
            return Ok(None);
        };
        let saved_order = area.order();
        let rec_no = area.rec_no();
        let while_block = cond.and_then(|c| c.while_block.clone());
        let eval_block = cond.and_then(|c| c.eval_block.clone());
        let step = cond.map_or(0, |c| c.step);
        let mut start = 0;
        let mut next_count: i64 = 0;
        let mut use_filter = false;
        let mut natural = true;
        if let Some(c) = cond.filter(|c| !c.all) {
            natural = false;
            start = record_of(&c.record);
            if start != 0 {
                next_count = 1;
            } else if c.rest || c.next > 0 {
                start = record_of(&c.start_rec);
                if start == 0 {
                    start = rec_no;
                }
                if c.next > 0 {
                    next_count = c.next;
                }
            } else if c.use_filter {
                use_filter = true;
            } else if !c.use_current {
                natural = true;
            }
        }
        // Without a scope the records are read in their physical order.
        let direct = natural && cond.map_or(true, |c| c.all);
        if natural {
            if let Some(area) = self.areas.get(number) {
                area.set_order(0);
            }
        }
        if start == 0 && natural {
            start = 1;
        }
        let restore = |vm: &mut Vm| {
            if let Some(area) = vm.areas.get(number) {
                area.set_order(saved_order);
            }
        };
        let moved = if start == 0 {
            self.go_top(number, out)?
        } else {
            self.goto_rec(number, start, out)?.is_some()
                && (!use_filter || self.skip_filter(number, 1, out)?)
        };
        if !moved {
            restore(self);
            return Ok(None);
        }
        let mut rec = self.areas.get(number).map_or(0, |a| a.rec_no());
        let mut counter = 0;
        loop {
            let (_, eof) = self.area_flags(number);
            if eof || (direct && rec > rec_count) {
                break;
            }
            if let Some(block) = &while_block {
                match self.eval_in_area(number, block, out)? {
                    Some(v) if truth(&v) => {}
                    Some(_) => break,
                    None => return Ok(None),
                }
            }
            let take = rec <= rec_count
                && match for_block {
                    Some(block) => match self.eval_in_area(number, block, out)? {
                        Some(v) => truth(&v),
                        None => return Ok(None),
                    },
                    None => true,
                };
            if take {
                let Some(value) = self.eval_in_area(number, key_block, out)? else {
                    return Ok(None);
                };
                if Tag::value_type(&value) == b'U' {
                    restore(self);
                    *partial = true;
                    let error = match self.areas.get(number) {
                        Some(area) => {
                            area.error(gen::DATATYPE, edbf::INVALIDKEY, Some(file_name), 0, 0)
                        }
                        None => return Ok(None),
                    };
                    self.area_error(error, out)?;
                    return Ok(None);
                }
                keys.push((tag.key_of(&value, None).0, rec));
            }
            if next_count > 0 {
                next_count -= 1;
                if next_count == 0 {
                    break;
                }
            }
            if let Some(block) = &eval_block {
                if counter >= step {
                    counter = 0;
                    match self.eval_in_area(number, block, out)? {
                        Some(v) if truth(&v) => {}
                        Some(_) => {
                            *partial = true;
                            break;
                        }
                        None => return Ok(None),
                    }
                }
                counter += 1;
            }
            if direct {
                rec += 1;
                if rec <= rec_count && self.goto_rec(number, rec, out)?.is_none() {
                    restore(self);
                    return Ok(None);
                }
            } else {
                if self.skip_raw(number, 1, out)?.is_none() {
                    restore(self);
                    return Ok(None);
                }
                if use_filter && !self.skip_filter(number, 1, out)? {
                    restore(self);
                    return Ok(None);
                }
                rec = self.areas.get(number).map_or(0, |a| a.rec_no());
            }
        }
        if direct && self.goto_rec(number, rec, out)?.is_none() {
            restore(self);
            return Ok(None);
        }
        restore(self);
        Ok(Some(keys))
    }

    /// `hb_ntxOrderCreate()`; `false` when no order was made.
    #[allow(clippy::too_many_arguments)]
    fn order_create(
        &mut self,
        number: u16,
        bag: &[u8],
        tag_name: &[u8],
        key_text: &[u8],
        key_block: Option<Value>,
        unique: bool,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        self.trigger_update(number, out)?;
        if self.rdd(number, Area::go_cold, out)?.is_none() {
            return Ok(false);
        }
        let key_block = match key_block {
            Some(block) => block,
            None => match self.compile_block(key_text, out)? {
                Some(block) => block,
                None => return Ok(false),
            },
        };
        // Test the expressions on a blank record.
        let Some(saved) = self.areas.get(number).map(|a| a.rec_no()) else {
            return Ok(false);
        };
        if self.goto_rec(number, 0, out)?.is_none() {
            return Ok(false);
        }
        let Some(value) = self.eval_in_area(number, &key_block, out)? else {
            return Ok(false);
        };
        let cdx = self.areas.get(number).is_some_and(|a| a.is_cdx());
        let key_size = if cdx { Tag::key_size_cdx(&value) } else { Tag::key_size(&value) };
        let Some(key) = key_size else {
            self.goto_rec(number, saved, out)?;
            let gen_code = if Tag::value_type(&value) == b'U' {
                gen::DATATYPE
            } else {
                gen::DATAWIDTH
            };
            if let Some(area) = self.areas.get(number) {
                let error = area.error(gen_code, edbf::INVALIDKEY, None, 0, 0);
                self.area_error(error, out)?;
            }
            return Ok(false);
        };
        let mut key = key;
        if cdx && key.0 == b'C' && usize::from(key.1) > rharbour_rdd::cdx::MAX_KEY {
            // `hb_cdxOrderCreate()`: a longer key is cut when the error
            // handler defaults.
            let Some(area) = self.areas.get(number) else {
                return Ok(false);
            };
            let error = area
                .error(gen::DATAWIDTH, edbf::INVALIDKEY, None, 0, 0)
                .with_flags(flags::CAN_DEFAULT);
            let level = self.db_native.clone();
            if matches!(self.launch_rdd(error, level, out)?, Outcome::Default) {
                key.1 = rharbour_rdd::cdx::MAX_KEY as u16;
            } else {
                self.goto_rec(number, saved, out)?;
                return Ok(false);
            }
        }
        let cond = self.areas.get(number).and_then(|a| a.ord_cond.clone());
        let mut for_text = None;
        let mut for_block = None;
        if let Some(c) = &cond {
            for_text = c.for_text.clone();
            for_block = match (&c.for_block, &c.for_text) {
                (Some(block), _) => Some(block.clone()),
                (None, Some(text)) => match self.compile_block(text, out)? {
                    Some(block) => Some(block),
                    None => {
                        self.goto_rec(number, saved, out)?;
                        return Ok(false);
                    }
                },
                (None, None) => None,
            };
        }
        if let Some(block) = &for_block {
            let Some(result) = self.eval_in_area(number, block, out)? else {
                return Ok(false);
            };
            if !matches!(result, Value::Logical(_)) {
                self.goto_rec(number, saved, out)?;
                if let Some(area) = self.areas.get(number) {
                    let error = area.error(gen::DATATYPE, edbf::INVALIDFOR, None, 0, 0);
                    self.area_error(error, out)?;
                }
                return Ok(false);
            }
        }
        if self.goto_rec(number, saved, out)?.is_none() {
            return Ok(false);
        }
        let runtime = self.settings.codepage;
        let config = self.areas.ntx;
        let autopen = self.settings.autopen;
        let flag = |f: fn(&OrdCond) -> bool| cond.as_ref().is_some_and(f);
        let (ascend, custom, temporary, exclusive) = (
            !flag(|c| c.descending),
            flag(|c| c.custom),
            flag(|c| c.temporary),
            flag(|c| c.exclusive),
        );
        let Some((b, t)) = self.rdd(
            number,
            |a| {
                let new = NewOrder {
                    bag,
                    tag: tag_name,
                    key_expr: key_text,
                    for_expr: for_text.as_deref(),
                    key_block: key_block.clone(),
                    for_block: for_block.clone(),
                    key,
                    ascend,
                    unique,
                    custom,
                    temporary,
                    exclusive,
                    multi_tag: config.multi_tag,
                    sort_rec: config.sort_rec,
                    multi_key: config.multi_key,
                    autopen,
                };
                a.create_order(new, runtime)
            },
            out,
        )?
        else {
            return Ok(false);
        };
        let Some((tag, file_name)) = self.areas.get(number).map(|a| {
            (
                a.bags()[b].tag_at(t).tag.clone(),
                a.bags()[b].file_name().to_vec(),
            )
        }) else {
            return Ok(false);
        };
        let mut partial = cond.as_ref().is_some_and(|c| !c.all);
        let keys = self.collect_keys(
            number,
            &tag,
            &file_name,
            &key_block,
            for_block.as_ref(),
            cond.as_ref(),
            &mut partial,
            out,
        )?;
        let Some(area) = self.areas.get(number) else {
            return Ok(false);
        };
        let Some(keys) = keys else {
            area.drop_failed_order(b);
            return Ok(false);
        };
        if let Err(error) = area.finish_order(b, t, keys, partial) {
            self.area_error(error, out)?;
            return Ok(false);
        }
        let additive = cond.as_ref().is_some_and(|c| c.additive);
        let mut bag_at = b;
        if !additive && self.areas.get(number).is_some_and(|a| a.is_cdx()) {
            // `hb_cdxOrdListClear()`: the structural index stays open
            // with `SET AUTOPEN` (or its header flag in strict mode).
            let keep = self.keep_structural(number);
            match self.rdd(number, |a| a.clear_cdx_orders(Some(b), keep), out)? {
                Some(kept) => bag_at = kept,
                None => return Ok(false),
            }
        } else if !additive {
            match self.rdd(number, |a| a.clear_other_orders(b), out)? {
                Some(()) => bag_at = 0,
                None => {
                    if self.areas.get(number).is_none() {
                        return Ok(false);
                    }
                    bag_at = self
                        .areas
                        .get(number)
                        .map_or(0, |a| a.bags().len().saturating_sub(1));
                }
            }
        }
        let Some(area) = self.areas.get(number) else {
            return Ok(false);
        };
        let n = area.order_of(bag_at, t);
        area.set_order(n + 1);
        area.ord_cond = None;
        self.go_top(number, out)?;
        Ok(true)
    }

    /// `hb_ntxOrderListRebuild()`: every bag is emptied and its orders are
    /// built again.
    fn rebuild_orders(&mut self, number: u16, out: &mut dyn Write) -> Result<bool, Fault> {
        if self
            .rdd(
                number,
                |a| a.go_cold().and_then(|()| a.check_rebuild()),
                out,
            )?
            .is_none()
        {
            return Ok(false);
        }
        let Some(area) = self.areas.get(number) else {
            return Ok(false);
        };
        let saved = area.order();
        let cond = area.ord_cond.clone();
        let bags = area.bags().len();
        area.set_order(0);
        let mut done = true;
        'bags: for b in 0..bags {
            if self.rdd(number, |a| a.reindex_bag(b), out)?.is_none() {
                done = false;
                break;
            }
            let tags = self
                .areas
                .get(number)
                .map_or(0, |a| a.bags()[b].tag_count());
            for t in 0..tags {
                let Some((tag, file_name, key_block, for_block)) =
                    self.areas.get(number).map(|a| {
                        let state = a.bags()[b].tag_at(t);
                        (
                            state.tag.clone(),
                            a.bags()[b].file_name().to_vec(),
                            state.key_block.clone(),
                            state.for_block.clone(),
                        )
                    })
                else {
                    return Ok(false);
                };
                let mut partial = tag.partial;
                let keys = self.collect_keys(
                    number,
                    &tag,
                    &file_name,
                    &key_block,
                    for_block.as_ref(),
                    cond.as_ref(),
                    &mut partial,
                    out,
                )?;
                let Some(area) = self.areas.get(number) else {
                    return Ok(false);
                };
                let built = match keys {
                    Some(keys) => area.rebuild_tag(b, t, keys, partial),
                    None => {
                        let _ = area.reindex_end(b);
                        done = false;
                        break 'bags;
                    }
                };
                if let Err(error) = built {
                    let _ = area.reindex_end(b);
                    self.area_error(error, out)?;
                    done = false;
                    break 'bags;
                }
            }
            if self.rdd(number, |a| a.reindex_end(b), out)?.is_none() {
                done = false;
                break;
            }
        }
        if let Some(area) = self.areas.get(number) {
            if area.driver == "DBFCDX" {
                // `hb_cdxIndexReindex()` creates the tags again: scopes
                // and the changed direction are gone.
                for n in 0..area.order_count() {
                    area.order_index(n).clear_scope(0);
                    area.order_index(n).clear_scope(1);
                    let tag = &mut area.order_tag_mut(n).tag;
                    tag.usr_descend = tag.cdx_descend;
                    tag.usr_unique = false;
                }
            }
            area.set_order(saved);
        }
        if done {
            self.go_top(number, out)?;
        }
        Ok(done)
    }

    /// PACK and ZAP rebuild the orders (`hb_ntxPack()`, `hb_ntxZap()`).
    pub(super) fn rebuild_after(&mut self, number: u16, out: &mut dyn Write) -> Result<(), Fault> {
        if self.areas.get(number).is_some_and(|a| !a.bags().is_empty()) {
            self.rebuild_orders(number, out)?;
        }
        Ok(())
    }
    // ----- the functions ----------------------------------------------------------------

    /// `OrdCondSet( cFor, bFor, lAll, bWhile, bEval, nEvery, xStartRec,
    /// nNext, xRecord, lRest, lDescend, lCompound, lAdditive, lCurrent,
    /// lCustom, lNoOptimize, cWhile, lTemporary, lUseFilter, lExclusive )`.
    fn ord_cond_set(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.current_area() else {
            return Ok(Value::Logical(false));
        };
        let any = |i: usize| match args.get(i) {
            None | Some(Value::Nil) => None,
            Some(v) => Some(v.clone()),
        };
        let flag = |i: usize| logical_arg(args, i) == Some(true);
        let mut cond = OrdCond {
            for_text: string_arg(args, 0)
                .filter(|s| !s.is_empty())
                .map(<[u8]>::to_vec),
            for_block: block_arg(args, 1),
            all: logical_arg(args, 2).unwrap_or(true),
            while_block: block_arg(args, 3),
            eval_block: block_arg(args, 4),
            step: long_arg(args, 5),
            start_rec: any(6),
            next: long_arg(args, 7),
            record: any(8),
            rest: flag(9),
            descending: flag(10),
            additive: flag(12),
            use_current: flag(13),
            custom: flag(14),
            temporary: flag(17),
            use_filter: flag(18),
            exclusive: flag(19),
        };
        if cond.while_block.is_some() {
            cond.rest = true;
        }
        if cond.next != 0
            || cond.record.is_some()
            || cond.rest
            || cond.use_current
            || cond.use_filter
        {
            cond.all = false;
        }
        if let Some(area) = self.areas.get(number) {
            area.ord_cond = Some(cond);
        }
        Ok(Value::Logical(true))
    }

    /// `OrdCreate( cBag, cTag, cKeyExpr, bKey, lUnique )`.
    fn ord_create(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.current_area() else {
            return Err(not_table("ORDCREATE"));
        };
        let bag = string_arg(args, 0).unwrap_or(b"").to_vec();
        let tag = string_arg(args, 1).unwrap_or(b"").to_vec();
        let Some(key_text) = string_arg(args, 2).map(<[u8]>::to_vec) else {
            return Err(dbcmd_error(gen::ARG, dbcmd::REL_BADPARAMETER, "ORDCREATE").into());
        };
        if bag.is_empty() && tag.is_empty() {
            return Err(dbcmd_error(gen::ARG, dbcmd::REL_BADPARAMETER, "ORDCREATE").into());
        }
        let unique = logical_arg(args, 4).unwrap_or(self.settings.unique);
        let key_block = block_arg(args, 3);
        if self.order_area("ORDCREATE", out)?.is_none() {
            return Ok(Value::Nil);
        }
        self.order_create(number, &bag, &tag, &key_text, key_block, unique, out)?;
        Ok(Value::Nil)
    }

    /// `dbCreateIndex( cBag, cKeyExpr, bKey, lUnique, cOrder )`
    /// (`rddord.prg`).
    fn db_create_index(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let get = |i: usize| args.get(i).cloned().unwrap_or(Value::Nil);
        let moved = [get(0), get(4), get(1), get(2), get(3)];
        self.ord_create(&moved, out)
    }

    /// `OrdListAdd( cBag, [cOrder] )`.
    pub(super) fn ord_list_add(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.current_area() else {
            return Err(not_table("ORDLISTADD"));
        };
        self.areas.net_err = false;
        let Some(bag) = string_arg(args, 0).map(<[u8]>::to_vec) else {
            if !is_nil(args, 0) {
                return Err(
                    dbcmd_error(gen::ARG, dbcmd::ORDLSTADD_BADPARAMETER, "ORDLISTADD").into(),
                );
            }
            return Ok(Value::Nil);
        };
        if self.order_area("ORDLISTADD", out)?.is_none() {
            return Ok(Value::Logical(false));
        }
        self.trigger_update(number, out)?;
        if self.rdd_raw(number, Area::go_cold, out)?.is_none() || bag.is_empty() {
            return Ok(Value::Logical(false));
        }
        let Some((file_name, _, _)) = self.areas.get(number).map(|a| a.index_name(&bag)) else {
            return Ok(Value::Logical(false));
        };
        let found = self.areas.get(number).and_then(|a| a.find_bag(&file_name));
        let b = match found {
            Some(b) => b,
            None => {
                let runtime = self.settings.codepage;
                let Some(index) = self.rdd(number, |a| a.open_index(&bag, runtime), out)? else {
                    return Ok(Value::Logical(false));
                };
                let Some(index) = self.load_bag(number, index, out)? else {
                    return Ok(Value::Logical(false));
                };
                let Some(area) = self.areas.get(number) else {
                    return Ok(Value::Logical(false));
                };
                area.add_bag(index)
            }
        };
        let first = self
            .areas
            .get(number)
            .filter(|a| a.order() == 0 && a.bags()[b].tag_count() > 0)
            .map(|a| a.order_of(b, 0));
        if let Some(n) = first {
            if let Some(area) = self.areas.get(number) {
                area.set_order(n + 1);
            }
            self.go_top(number, out)?;
        }
        Ok(Value::Logical(true))
    }

    /// `hb_ntxTagLoad()` on the VM side: compiles the expressions of every
    /// order of an opened bag and takes the key types from the current
    /// record.
    fn load_bag(
        &mut self,
        number: u16,
        mut index: Bag,
        out: &mut dyn Write,
    ) -> Result<Option<Bag>, Fault> {
        for t in 0..index.tag_count() {
            let key_text = index.tag_at(t).tag.key_expr.clone();
            let for_text = index.tag_at(t).tag.for_expr.clone();
            let mut blocks = Vec::new();
            for text in std::iter::once(Some(key_text))
                .chain(std::iter::once(for_text))
                .flatten()
            {
                match self.compile_block(&text, out)? {
                    Some(block) => blocks.push(block),
                    None => {
                        if let Some(area) = self.areas.get(number) {
                            let error = area.error(
                                gen::CORRUPTION,
                                edbf::CORRUPT,
                                Some(index.file_name()),
                                0,
                                0,
                            );
                            self.area_error(error, out)?;
                        }
                        return Ok(None);
                    }
                }
            }
            let mut blocks = blocks.into_iter();
            let key_block = blocks.next().unwrap_or(Value::Nil);
            let Some(value) = self.eval_in_area(number, &key_block, out)? else {
                return Ok(None);
            };
            let state = index.tag_at_mut(t);
            state.tag.key_type = Tag::value_type(&value);
            state.key_block = key_block;
            state.for_block = blocks.next();
        }
        Ok(Some(index))
    }

    /// `dbSetIndex( cIndex )` (`rddord.prg`).
    fn db_set_index(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.ord_list_add(&args[..args.len().min(1)], out)
    }

    /// `OrdListClear()`.
    fn ord_list_clear(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.order_area("ORDLISTCLEAR", out)? else {
            return Ok(Value::Nil);
        };
        if self.areas.get(number).is_some_and(|a| a.is_cdx()) {
            let keep = self.keep_structural(number);
            self.rdd(
                number,
                |a| {
                    a.go_cold()?;
                    let cleared = a.clear_cdx_orders(None, keep).map(|_| ());
                    a.set_order(0);
                    cleared
                },
                out,
            )?;
        } else {
            self.rdd_raw(number, |a| a.go_cold().and_then(|()| a.clear_orders()), out)?;
        }
        Ok(Value::Nil)
    }

    /// DBFCDX keeps the structural index open when an order list is
    /// cleared: with `SET AUTOPEN`, or with `RDDI_STRICTSTRUCT` when the
    /// table has one (`fHasTags`).
    pub(super) fn keep_structural(&mut self, number: u16) -> bool {
        let strict = self.areas.cdx_strict_struct;
        let autopen = self.settings.autopen;
        self.areas
            .get(number)
            .is_some_and(|a| if strict { a.has_tags() } else { autopen })
    }

    /// `OrdListRebuild()`.
    fn ord_list_rebuild(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.order_area("ORDLISTREBUILD", out)? else {
            return Ok(Value::Nil);
        };
        self.rebuild_orders(number, out)?;
        Ok(Value::Nil)
    }

    /// `OrdSetFocus( [xOrder], [cBag] )`: the name of the previous order.
    fn ord_set_focus(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.order_area("ORDSETFOCUS", out)? else {
            return Ok(Value::Nil);
        };
        let Some(area) = self.areas.get(number) else {
            return Ok(Value::Nil);
        };
        let previous = match area.cur_order() {
            Some(n) => Value::string(area.order_tag(n).tag.name.as_bytes()),
            None => Value::string(""),
        };
        if let Some(order) = Vm::order_param(args) {
            let bag = Vm::bag_param(args, 1);
            let found = self.find_order(number, Some(&order), bag.as_ref());
            if let Some(area) = self.areas.get(number) {
                area.set_order(found.map_or(0, |n| n + 1));
            }
        }
        Ok(previous)
    }

    /// `dbSetOrder( nOrder )` (`rddord.prg`): a numeric string counts as
    /// its number.
    fn db_set_order(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let mut args = args.to_vec();
        if let Some(Value::String(s, _)) = args.first() {
            let parsed = rharbour_runtime::rtl::parse_number(s);
            let n = parsed.int.map_or(parsed.double, |i| i as f64);
            if n != 0.0 {
                args[0] = Value::double_len(n, 0, -1, 0);
                if let Some(i) = parsed.int {
                    args[0] = Value::int_put(i);
                }
            }
        }
        self.ord_set_focus(&args, out)?;
        Ok(Value::Nil)
    }

    /// `IndexOrd()`: the number of the controlling order.
    fn index_ord(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let order = self.areas.current_ref().map_or(0, |a| a.order());
        Ok(long(order as i64))
    }

    /// The order argument of `OrdKey()`, `OrdFor()` and `OrdBagName()`:
    /// NIL and 0 mean the controlling order, other non-strings are an
    /// argument error.
    fn order_arg(args: &[Value], name: &str, strings: bool) -> Result<Option<Value>, Fault> {
        match args.first() {
            None | Some(Value::Nil) => Ok(None),
            Some(v @ Value::String(..)) if strings => Ok(Some(v.clone())),
            Some(v) if v.is_numeric() => {
                Ok(v.as_f64().filter(|n| *n as i64 != 0).map(|_| v.clone()))
            }
            _ => Err(dbcmd_error(gen::ARG, dbcmd::REL_BADPARAMETER, name).into()),
        }
    }

    /// `hb_param( n, HB_IT_STRING | HB_IT_NUMERIC )` of an order argument.
    fn order_param(args: &[Value]) -> Option<Value> {
        match args.first() {
            Some(v @ Value::String(..)) => Some(v.clone()),
            Some(v) if v.is_numeric() => Some(v.clone()),
            _ => None,
        }
    }

    /// `hb_param( n, HB_IT_STRING )`.
    fn bag_param(args: &[Value], index: usize) -> Option<Value> {
        match args.get(index) {
            Some(v @ Value::String(..)) => Some(v.clone()),
            _ => None,
        }
    }

    // ----- order information (`hb_ntxOrderInfo()`) ----------------------------------------

    /// `SELF_ORDINFO()` of area `number`: `result` is the value the
    /// caller prepared, kept when the request leaves it. `None` when the
    /// driver keeps no orders.
    #[allow(clippy::too_many_arguments)]
    fn order_info(
        &mut self,
        number: u16,
        code: i64,
        bag: Option<Value>,
        order: Option<Value>,
        new: Option<Value>,
        result: Value,
        out: &mut dyn Write,
    ) -> Result<Option<Value>, Fault> {
        let Some(area) = self.areas.get(number) else {
            return Ok(None);
        };
        if !area.has_order_support() {
            return Ok(None);
        }
        let bag_name = match &bag {
            Some(Value::String(s, _)) if !s.is_empty() => Some(s.to_vec()),
            _ => None,
        };
        // Requests answered without an order and without GOCOLD.
        let early = match code {
            dboi::BAGEXT => Some(Value::string(area.bag_ext())),
            dboi::EVALSTEP => Some(long(area.ord_cond.as_ref().map_or(0, |c| c.step))),
            dboi::KEYSINCLUDED => Some(long(0)),
            dboi::I_TAGNAME | dboi::I_BAGNAME => Some(Value::string("")),
            dboi::ISREINDEX => Some(Value::Logical(false)),
            dboi::LOCKOFFSET | dboi::HPLOCKING => {
                let (pos, pool) = ntx::idx_lock_data(area.lock_scheme());
                Some(if code == dboi::LOCKOFFSET {
                    long(pos as i64)
                } else {
                    Value::Logical(pool > 0)
                })
            }
            dboi::ORDERCOUNT => Some(long(match &bag_name {
                Some(name) => area
                    .find_bag(name)
                    .map_or(0, |b| area.bags()[b].tag_count()),
                None => area.order_count(),
            } as i64)),
            dboi::BAGCOUNT => Some(long(area.bags().len() as i64)),
            dboi::BAGNUMBER | dboi::BAGORDER => {
                let b = match &bag_name {
                    Some(name) => area.find_bag(name),
                    None => area
                        .cur_order()
                        .and_then(|n| area.order_at(n))
                        .map(|(b, _)| b),
                };
                Some(long(match b {
                    Some(b) if code == dboi::BAGNUMBER => b as i64 + 1,
                    Some(b) => area.order_of(b, 0) as i64 + 1,
                    None => 0,
                }))
            }
            _ => None,
        };
        if let Some(value) = early {
            return Ok(Some(value));
        }
        self.trigger_update(number, out)?;
        if self.rdd_raw(number, Area::go_cold, out)?.is_none() {
            return Ok(Some(result));
        }
        // Requests about the current record move to it first; a pending
        // relation with a scope runs before any scope is used.
        let ready = match code {
            dboi::POSITION
            | dboi::RECNO
            | dboi::KEYNORAW
            | dboi::RELKEYPOS
            | dboi::KEYCOUNT
            | dboi::KEYVAL
            | dboi::KEYADD
            | dboi::KEYDELETE
            | dboi::SKIPUNIQUE
            | dboi::SKIPEVAL
            | dboi::SKIPEVALBACK
            | dboi::SKIPREGEX
            | dboi::SKIPREGEXBACK
            | dboi::SKIPWILD
            | dboi::SKIPWILDBACK
            | dboi::FINDRECCONT => self.force_relation(number, out)?,
            _ => self.force_scoped(number, out)?,
        };
        if !ready {
            return Ok(Some(result));
        }
        match self.find_order(number, order.as_ref(), bag.as_ref()) {
            Some(n) => self.tag_info(number, n, code, new, result, out).map(Some),
            None => self.no_tag_info(number, code, new, result, out).map(Some),
        }
    }

    /// `hb_ntxOrderInfo()` for order `n`.
    fn tag_info(
        &mut self,
        number: u16,
        n: usize,
        code: i64,
        new: Option<Value>,
        result: Value,
        out: &mut dyn Write,
    ) -> Result<Value, Fault> {
        let Some(area) = self.areas.get(number) else {
            return Ok(result);
        };
        let runtime = self.settings.codepage;
        let decimals = self.settings.decimals;
        let new_logical = match &new {
            Some(Value::Logical(b)) => Some(*b),
            _ => None,
        };
        let new_numeric = new
            .as_ref()
            .filter(|v| v.is_numeric())
            .and_then(Value::as_f64);
        let bag = area.order_bag(n);
        let state = area.order_tag(n);
        let tag = &state.tag;
        let value = match code {
            dboi::CONDITION => {
                let old = Value::string(tag.for_expr.clone().unwrap_or_default());
                if let Some(Value::String(text, _)) = &new {
                    self.change_condition(number, n, text, out)?;
                }
                old
            }
            dboi::EXPRESSION => Value::string(tag.key_expr.clone()),
            dboi::BAGNAME => Value::string(base_name(bag.file_name())),
            dboi::NAME => Value::string(tag.name.as_bytes()),
            dboi::NUMBER => long(n as i64 + 1),
            dboi::FILEHANDLE => long(file_handle(bag.file())),
            dboi::FULLPATH => Value::string(bag.file_name()),
            dboi::KEYCOUNT | dboi::KEYCOUNTRAW => {
                if !self.refresh_scope(number, n, out)? {
                    return Ok(result);
                }
                if let (dboi::KEYCOUNT, Some(block)) = (code, self.cdx_filter(number)) {
                    return Ok(match self.cdx_key_count(number, n, &block, out)? {
                        Some(count) => long(i64::from(count)),
                        None => result,
                    });
                }
                long(i64::from(
                    self.rdd(number, |a| a.order_key_count(n), out)?
                        .unwrap_or(0),
                ))
            }
            dboi::POSITION | dboi::RECNO | dboi::KEYNORAW => match new_numeric {
                Some(key_no) if bag.is_cdx() => {
                    let key_no = (key_no as i64).clamp(0, i64::from(u32::MAX)) as u32;
                    let filter = if code == dboi::POSITION { self.cdx_filter(number) } else { None };
                    Value::Logical(self.cdx_key_goto(number, n, key_no, filter.as_ref(), out)?)
                }
                Some(key_no) => {
                    Value::Logical(self.order_key_goto(number, n, key_no as i64, out)?)
                }
                None => {
                    if !self.refresh_scope(number, n, out)? || !self.prepare_cur(number, n, out)? {
                        return Ok(result);
                    }
                    if let (dboi::POSITION, Some(block)) = (code, self.cdx_filter(number)) {
                        return Ok(match self.cdx_key_no(number, n, &block, out)? {
                            Some(key_no) => long(i64::from(key_no)),
                            None => result,
                        });
                    }
                    long(i64::from(
                        self.rdd(number, |a| a.order_key_no(n), out)?.unwrap_or(0),
                    ))
                }
            },
            dboi::RELKEYPOS => match new_numeric {
                Some(pos) => {
                    self.order_set_rel_key_pos(number, n, pos, out)?;
                    result
                }
                None => {
                    if !self.refresh_scope(number, n, out)? || !self.prepare_cur(number, n, out)? {
                        return Ok(result);
                    }
                    match self.rdd(number, |a| a.order_get_rel_key_pos(n), out)? {
                        Some(pos) => Value::double(pos, decimals),
                        None => Value::double(0.0, decimals),
                    }
                }
            },
            dboi::ISCOND => Value::Logical(tag.for_expr.is_some()),
            dboi::ISDESC => {
                let old = tag.usr_descend;
                if let (Some(flag), Some(area)) = (new_logical, self.areas.get(number)) {
                    area.order_tag_mut(n).tag.usr_descend = flag;
                }
                Value::Logical(old)
            }
            dboi::UNIQUE if bag.is_cdx() => {
                // `hb_cdxOrderInfo()`: a tag built without UNIQUE takes
                // `UsrUnique`.
                let old = tag.unique || tag.usr_unique;
                if let (Some(flag), false) = (new_logical, tag.unique) {
                    let state = area.order_tag_mut(n);
                    state.tag.usr_unique = flag;
                    state.key_count = 0;
                }
                Value::Logical(old)
            }
            dboi::UNIQUE => Value::Logical(tag.unique),
            dboi::CUSTOM => {
                if let Some(flag) = new_logical {
                    area.order_header_change(n, |tag| {
                        (!tag.template && tag.custom != flag).then(|| {
                            tag.custom = flag;
                            tag.partial = true;
                            tag.chg_only = false;
                            // `hb_cdxOrderInfo()` emulates SIX3 and COMIX.
                            if tag.cdx && flag {
                                tag.template = true;
                                tag.multi_key = true;
                            }
                            false
                        })
                    });
                }
                Value::Logical(area.order_tag(n).tag.custom)
            }
            dboi::CHGONLY => {
                // DBFCDX only reads it (`hb_cdxOrderInfo()`).
                if let (Some(flag), false) = (new_logical, bag.is_cdx()) {
                    area.order_header_change(n, |tag| {
                        (!tag.custom && tag.chg_only != flag).then(|| {
                            tag.chg_only = flag;
                            tag.partial = true;
                            false
                        })
                    });
                }
                Value::Logical(area.order_tag(n).tag.chg_only)
            }
            dboi::TEMPLATE => {
                if new_logical == Some(true) {
                    area.order_header_change(n, |tag| {
                        (tag.custom && !tag.template).then(|| {
                            tag.template = true;
                            false
                        })
                    });
                }
                Value::Logical(area.order_tag(n).tag.template)
            }
            dboi::MULTIKEY => {
                if new_logical == Some(true) {
                    area.order_header_change(n, |tag| {
                        (tag.custom && !tag.multi_key).then(|| {
                            tag.multi_key = true;
                            false
                        })
                    });
                }
                Value::Logical(area.order_tag(n).tag.multi_key)
            }
            dboi::PARTIAL => Value::Logical(tag.partial),
            dboi::SCOPETOP | dboi::SCOPEBOTTOM => {
                let slot = usize::from(code == dboi::SCOPEBOTTOM);
                let old = self.scope_item(number, n, slot);
                if let Some(value) = new {
                    self.set_scope(number, n, slot, value, out)?;
                }
                old
            }
            dboi::SCOPESET => {
                if let Some(value) = new {
                    self.set_scope(number, n, 0, value.clone(), out)?;
                    self.set_scope(number, n, 1, value, out)?;
                }
                Value::Nil
            }
            dboi::SCOPETOPCLEAR | dboi::SCOPEBOTTOMCLEAR => {
                let slot = usize::from(code == dboi::SCOPEBOTTOMCLEAR);
                let old = self.scope_item(number, n, slot);
                if let Some(area) = self.areas.get(number) {
                    area.order_index(n).clear_scope(slot);
                }
                old
            }
            dboi::SCOPECLEAR => {
                let index = area.order_index(n);
                index.clear_scope(0);
                index.clear_scope(1);
                Value::Nil
            }
            dboi::KEYADD | dboi::KEYDELETE => {
                if bag.readonly() {
                    let error =
                        area.error(gen::READONLY, edbf::READONLY, Some(bag.file_name()), 0, 0);
                    self.area_error(error, out)?;
                    return Ok(result);
                }
                if !tag.custom {
                    let error = area.error(0, edbf::NOTCUSTOM, None, 0, 0);
                    self.area_error(error, out)?;
                    return Ok(result);
                }
                Value::Logical(self.order_custom_key(number, n, code == dboi::KEYADD, new, out)?)
            }
            dboi::KEYTYPE => Value::string([tag.key_type]),
            dboi::KEYSIZE => long(i64::from(tag.key_len)),
            dboi::KEYDEC => long(i64::from(tag.key_dec)),
            dboi::KEYVAL => {
                if !self.prepare_cur(number, n, out)? {
                    return Ok(result);
                }
                let decimals = self.settings.decimals;
                match self.rdd(number, |a| a.order_key_val(n), out)? {
                    Some(Some(key)) => match self.areas.get(number) {
                        Some(area) => area
                            .order_tag(n)
                            .tag
                            .key_value(&key, area.codepage, runtime, decimals),
                        None => Value::Nil,
                    },
                    Some(None) => Value::Nil,
                    None => result,
                }
            }
            dboi::SKIPUNIQUE => Value::Logical(self.order_skip_unique(
                number,
                n,
                item_long(new.as_ref()) >= 0,
                out,
            )?),
            dboi::SKIPEVAL | dboi::SKIPEVALBACK => Value::Logical(self.order_skip_eval(
                number,
                n,
                code == dboi::SKIPEVAL,
                new.unwrap_or(Value::Nil),
                out,
            )?),
            dboi::SKIPWILD | dboi::SKIPWILDBACK => Value::Logical(self.order_skip_wild(
                number,
                n,
                code == dboi::SKIPWILD,
                new.unwrap_or(Value::Nil),
                out,
            )?),
            // Without a regular expression engine the pattern never
            // compiles: `hb_ntxOrdSkipRegEx()` then skips one record.
            dboi::SKIPREGEX | dboi::SKIPREGEXBACK => {
                Value::Logical(self.plain_skip(number, code == dboi::SKIPREGEX, out)?)
            }
            dboi::FINDREC | dboi::FINDRECCONT => {
                let rec = item_long(new.as_ref()).clamp(0, i64::from(u32::MAX)) as u32;
                if !self.refresh_scope(number, n, out)?
                    || (code == dboi::FINDRECCONT && !self.prepare_cur(number, n, out)?)
                {
                    return Ok(result);
                }
                Value::Logical(
                    self.rdd(
                        number,
                        |a| a.order_find_rec(n, rec, code == dboi::FINDRECCONT),
                        out,
                    )?
                    .unwrap_or(false),
                )
            }
            dboi::SCOPEEVAL => long(0),
            dboi::UPDATECOUNTER => long(i64::from(area.order_update_counter(n))),
            dboi::READLOCK | dboi::WRITELOCK => {
                let write = code == dboi::WRITELOCK;
                match new_logical {
                    Some(lock) => Value::Logical(area.order_lock(n, write, lock)),
                    None => Value::Logical(if write {
                        bag.write_locked()
                    } else {
                        bag.read_locked()
                    }),
                }
            }
            dboi::ISSORTRECNO => Value::Logical(tag.sort_rec || bag.is_cdx()),
            dboi::ISMULTITAG => Value::Logical(bag.is_compound()),
            dboi::LARGEFILE => Value::Logical(bag.is_large()),
            dboi::SHARED => {
                let old = bag.shared();
                if let Some(flag) = new_logical {
                    area.order_index(n).set_shared(flag);
                }
                Value::Logical(old)
            }
            dboi::ISREADONLY => Value::Logical(bag.readonly()),
            dboi::INDEXTYPE => long(if bag.is_compound() {
                dboi::TYPE_COMPOUND
            } else {
                dboi::TYPE_NONCOMPACT
            }),
            _ => result,
        };
        Ok(value)
    }

    /// `hb_ntxOrderInfo()` when no order was found.
    fn no_tag_info(
        &mut self,
        number: u16,
        code: i64,
        new: Option<Value>,
        result: Value,
        out: &mut dyn Write,
    ) -> Result<Value, Fault> {
        let decimals = self.settings.decimals;
        let new_numeric = new
            .as_ref()
            .filter(|v| v.is_numeric())
            .and_then(Value::as_f64);
        Ok(match code {
            dboi::KEYCOUNT if self.cdx_filter(number).is_some() => {
                match self.cdx_natural_count(number, out)? {
                    Some(count) => long(i64::from(count)),
                    None => result,
                }
            }
            dboi::POSITION if new_numeric.is_some() && self.cdx_filter(number).is_some() => {
                // `hb_cdxDBOIKeyGoto()` without an order: the n-th record
                // that passes the filter.
                let key_no = new_numeric.map_or(0, |k| (k as i64).max(0));
                let done = if key_no == 0 {
                    self.goto_rec(number, 0, out)?.is_some()
                } else {
                    self.go_top(number, out)? && (key_no == 1 || self.skip(number, key_no - 1, out)?)
                };
                Value::Logical(done)
            }
            dboi::POSITION if new_numeric.is_none() && self.cdx_filter(number).is_some() => {
                match self.cdx_natural_no(number, out)? {
                    Some(no) => long(i64::from(no)),
                    None => result,
                }
            }
            dboi::KEYCOUNT | dboi::KEYCOUNTRAW => {
                match self.rdd(number, |a| Ok(a.rec_count()), out)? {
                    Some(count) => long(i64::from(count)),
                    None => result,
                }
            }
            dboi::POSITION | dboi::RECNO | dboi::KEYNORAW => match new_numeric {
                Some(rec) => {
                    let rec = (rec as i64).clamp(0, i64::from(u32::MAX)) as u32;
                    Value::Logical(self.goto_rec(number, rec, out)?.is_some())
                }
                None => self
                    .areas
                    .get(number)
                    .map_or(result, |a| long(i64::from(a.rec_no()))),
            },
            dboi::RELKEYPOS => match new_numeric {
                Some(pos) => {
                    let saved = self.areas.get(number).map_or(0, |a| a.order());
                    if let Some(area) = self.areas.get(number) {
                        area.set_order(0);
                    }
                    if pos >= 1.0 {
                        self.go_bottom(number, out)?;
                    } else if pos <= 0.0 {
                        self.go_top(number, out)?;
                    } else if let Some(count) = self.rdd(number, |a| Ok(a.rec_count()), out)? {
                        // `( ULONG ) dPos * ulRecCount + 1`: the cast comes first.
                        let rec = ((pos as u32).saturating_mul(count) + 1).min(count);
                        if self.goto_rec(number, rec, out)?.is_some()
                            && self.skip_filter(number, 1, out)?
                            && self.areas.get(number).is_some_and(|a| a.eof)
                        {
                            self.go_top(number, out)?;
                        }
                    }
                    if let Some(area) = self.areas.get(number) {
                        area.set_order(saved);
                    }
                    result
                }
                None => {
                    let mut pos = 0.0;
                    if let Some(count) = self.rdd(number, |a| Ok(a.rec_count()), out)? {
                        if let Some(area) = self.areas.get(number) {
                            let rec = area.rec_no();
                            if !area.positioned() {
                                if rec > 1 {
                                    pos = 1.0;
                                }
                            } else if count != 0 {
                                pos = (0.5 + f64::from(rec)) / f64::from(count);
                            }
                        }
                    }
                    Value::double(pos, decimals)
                }
            },
            dboi::SKIPUNIQUE => {
                let forward = item_long(new.as_ref()) >= 0;
                Value::Logical(self.skip(number, if forward { 1 } else { -1 }, out)?)
            }
            dboi::SKIPEVAL
            | dboi::SKIPEVALBACK
            | dboi::SKIPWILD
            | dboi::SKIPWILDBACK
            | dboi::SKIPREGEX
            | dboi::SKIPREGEXBACK
            | dboi::FINDREC
            | dboi::FINDRECCONT => {
                self.goto_rec(number, 0, out)?;
                Value::Logical(false)
            }
            dboi::ISCOND
            | dboi::ISDESC
            | dboi::UNIQUE
            | dboi::CUSTOM
            | dboi::KEYADD
            | dboi::KEYDELETE
            | dboi::ISSORTRECNO
            | dboi::ISMULTITAG
            | dboi::LARGEFILE
            | dboi::TEMPLATE
            | dboi::MULTIKEY
            | dboi::PARTIAL
            | dboi::CHGONLY
            | dboi::SHARED
            | dboi::ISREADONLY
            | dboi::WRITELOCK
            | dboi::READLOCK => Value::Logical(false),
            dboi::KEYVAL
            | dboi::SCOPETOP
            | dboi::SCOPEBOTTOM
            | dboi::SCOPESET
            | dboi::SCOPETOPCLEAR
            | dboi::SCOPEBOTTOMCLEAR
            | dboi::SCOPECLEAR => Value::Nil,
            dboi::KEYSIZE
            | dboi::KEYDEC
            | dboi::NUMBER
            | dboi::ORDERCOUNT
            | dboi::SCOPEEVAL
            | dboi::UPDATECOUNTER => long(0),
            dboi::FILEHANDLE => long(-1),
            dboi::INDEXTYPE => long(dboi::TYPE_UNDEF),
            dboi::BAGNAME
            | dboi::CONDITION
            | dboi::EXPRESSION
            | dboi::FULLPATH
            | dboi::NAME
            | dboi::KEYTYPE => Value::string(""),
            _ => Value::Nil,
        })
    }

    /// `SELF_SKIP()` by one record; whether it stayed in the table.
    fn plain_skip(
        &mut self,
        number: u16,
        forward: bool,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        if !self.skip(number, if forward { 1 } else { -1 }, out)? {
            return Ok(false);
        }
        let (bof, eof) = self.area_flags(number);
        Ok(if forward { !eof } else { !bof })
    }

    /// `DBOI_CONDITION` with a new FOR expression: it must give a logical
    /// value; the order becomes partial.
    fn change_condition(
        &mut self,
        number: u16,
        n: usize,
        text: &[u8],
        out: &mut dyn Write,
    ) -> Result<(), Fault> {
        let text = &text[..text.len().min(ntx::MAX_EXP)];
        let same = self.areas.get(number).map_or(true, |a| {
            a.order_tag(n).tag.for_expr.as_deref().unwrap_or(b"") == text
        });
        if same {
            return Ok(());
        }
        let mut block = None;
        if !text.is_empty() {
            let Some(compiled) = self.compile_block(text, out)? else {
                return Ok(());
            };
            match self.eval_in_area(number, &compiled, out)? {
                Some(Value::Logical(_)) => block = Some(compiled),
                _ => return Ok(()),
            }
        }
        let Some(area) = self.areas.get(number) else {
            return Ok(());
        };
        let for_expr = block.as_ref().map(|_| text.to_vec());
        let locked = area.order_header_change(n, |tag| {
            tag.for_expr = for_expr;
            tag.partial = true;
            Some(true)
        });
        if locked {
            area.order_tag_mut(n).for_block = block;
        }
        Ok(())
    }

    /// `hb_ntxTagGetScope()`: the value scope `slot` (0 top, 1 bottom) was
    /// set with, as the user sees the order.
    fn scope_item(&mut self, number: u16, n: usize, slot: usize) -> Value {
        let Some(area) = self.areas.get(number) else {
            return Value::Nil;
        };
        area.order_index(n)
            .scope_mut(slot)
            .item
            .clone()
            .unwrap_or(Value::Nil)
    }

    /// `hb_ntxTagSetScope()`: a block gives the value; a value of another
    /// type than the key clears the scope.
    pub(super) fn set_scope(
        &mut self,
        number: u16,
        n: usize,
        slot: usize,
        item: Value,
        out: &mut dyn Write,
    ) -> Result<(), Fault> {
        let value = if matches!(item, Value::Block(_)) {
            match self.eval_in_area(number, &item, out)? {
                Some(value) => value,
                None => return Ok(()),
            }
        } else {
            item.clone()
        };
        let runtime = self.settings.codepage;
        let Some(area) = self.areas.get(number) else {
            return Ok(());
        };
        let table = area.codepage;
        let index = area.order_index(n);
        let key_type = if index.t().tag.key_type == b'T' {
            b'D'
        } else {
            index.t().tag.key_type
        };
        if key_type == scope_type(&value) {
            let (key, len) = index.t().tag.key_of(&value, Some((runtime, table)));
            index.set_scope(slot, key, len, item);
        } else {
            index.clear_scope(slot);
        }
        Ok(())
    }

    /// `hb_ntxOrdKeyAdd()` and `hb_ntxOrdKeyDel()`: `item` is the key of
    /// a template order; else the key expression gives it.
    fn order_custom_key(
        &mut self,
        number: u16,
        n: usize,
        add: bool,
        item: Option<Value>,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        let Some(area) = self.areas.get(number) else {
            return Ok(false);
        };
        if !area.positioned() {
            return Ok(false);
        }
        let state = area.order_tag(n);
        let template = state.tag.template;
        if let Some(block) = state.for_block.clone() {
            match self.eval_key_block(number, &block, false, out)? {
                Some(v) if truth(&v) => {}
                _ => return Ok(false),
            }
        }
        let runtime = self.settings.codepage;
        let given = item.filter(|v| template && !matches!(v, Value::Nil));
        let (key, stored) = match given {
            Some(value) => {
                let Some(area) = self.areas.get(number) else {
                    return Ok(false);
                };
                let table = area.codepage;
                (
                    area.order_tag(n)
                        .tag
                        .key_of(&value, Some((runtime, table)))
                        .0,
                    false,
                )
            }
            None => {
                let Some((key, _)) = self.order_key(number, n, false, out)? else {
                    return Ok(false);
                };
                if !add {
                    if let Some(area) = self.areas.get(number) {
                        if area.wants_cur_key(n) {
                            area.set_cur_key(n, key.clone());
                        }
                    }
                }
                (key, !add)
            }
        };
        Ok(self
            .rdd(number, |a| a.order_custom_key(n, &key, add, stored), out)?
            .unwrap_or(false))
    }

    /// `hb_ntxOrdKeyGoto()`: goes to key number `key_no` of order `n` and
    /// on through the filter.
    fn order_key_goto(
        &mut self,
        number: u16,
        n: usize,
        key_no: i64,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        let key_no = key_no.clamp(0, i64::from(u32::MAX)) as u32;
        if key_no == 0 || !self.refresh_scope(number, n, out)? {
            return Ok(false);
        }
        let Some(rec) = self.rdd(number, |a| a.order_key_goto(n, key_no), out)? else {
            return Ok(false);
        };
        if rec == 0 {
            self.goto_rec(number, 0, out)?;
        } else {
            self.with_cur_order(number, n, |vm| {
                if vm.goto_rec(number, rec, out)?.is_some() {
                    vm.skip_filter(number, 1, out)?;
                }
                Ok(())
            })?;
        }
        Ok(true)
    }

    /// `hb_ntxOrdSetRelKeyPos()`.
    fn order_set_rel_key_pos(
        &mut self,
        number: u16,
        n: usize,
        pos: f64,
        out: &mut dyn Write,
    ) -> Result<(), Fault> {
        if !self.refresh_scope(number, n, out)? {
            return Ok(());
        }
        let Some(step) = self.rdd(number, |a| a.order_set_rel_key_pos(n, pos), out)? else {
            return Ok(());
        };
        if step == RelMove::Eof {
            self.goto_rec(number, 0, out)?;
            return Ok(());
        }
        self.with_cur_order(number, n, |vm| {
            if let Some(area) = vm.areas.get(number) {
                area.top = false;
                area.bottom = false;
            }
            let mut forward = true;
            if let RelMove::Forward { rec, top } = step {
                if rec != 0 {
                    if vm.goto_rec(number, rec, out)?.is_some() {
                        vm.skip_filter(number, 1, out)?;
                        if vm.areas.get(number).is_some_and(|a| a.eof) && !top {
                            forward = false;
                        }
                    }
                } else if top {
                    vm.goto_rec(number, 0, out)?;
                } else {
                    forward = false;
                }
            } else {
                forward = false;
            }
            if !forward {
                let Some(rec) = vm.rdd(number, |a| a.order_bottom_rec(n), out)? else {
                    return Ok(());
                };
                if vm.goto_rec(number, rec, out)?.is_some() && rec != 0 {
                    if let Some(area) = vm.areas.get(number) {
                        area.bottom = true;
                    }
                    vm.skip_filter(number, -1, out)?;
                }
            }
            Ok(())
        })
    }

    /// `hb_ntxOrdSkipUnique()`.
    fn order_skip_unique(
        &mut self,
        number: u16,
        n: usize,
        forward: bool,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        if !self.refresh_scope(number, n, out)? || !self.prepare_cur(number, n, out)? {
            return Ok(false);
        }
        let Some(step) = self.rdd(number, |a| a.order_skip_unique(n, forward), out)? else {
            return Ok(false);
        };
        self.with_cur_order(number, n, |vm| {
            let rec = if step.eof { 0 } else { step.rec };
            if vm.goto_rec(number, rec, out)?.is_some() && !step.eof {
                vm.skip_filter(number, if forward || step.out { 1 } else { -1 }, out)?;
                if !forward && step.out {
                    if let Some(area) = vm.areas.get(number) {
                        area.bof = true;
                    }
                }
            }
            Ok(())
        })?;
        if let Some(area) = self.areas.get(number) {
            if forward {
                area.bof = false;
            } else {
                area.eof = false;
            }
        }
        Ok(true)
    }

    /// The end of a walk that found nothing: EOF forwards, the top with
    /// BOF backwards (`hb_ntxOrdSkipEval()` and `hb_ntxOrdSkipWild()`).
    fn walk_not_found(
        &mut self,
        number: u16,
        forward: bool,
        out: &mut dyn Write,
    ) -> Result<(), Fault> {
        if forward {
            self.goto_rec(number, 0, out)?;
        } else {
            self.go_top(number, out)?;
            if let Some(area) = self.areas.get(number) {
                area.bof = true;
            }
        }
        Ok(())
    }

    /// Sets BOF or EOF after a walk.
    fn walk_flags(&mut self, number: u16, forward: bool) {
        if let Some(area) = self.areas.get(number) {
            if forward {
                area.bof = false;
            } else {
                area.eof = false;
            }
        }
    }

    /// Evaluates the block of `hb_ntxEvalSeekCond()` with the key value and
    /// the record of the current key of order `n`.
    fn eval_seek_cond(
        &mut self,
        number: u16,
        n: usize,
        block: &Value,
        out: &mut dyn Write,
    ) -> Result<Option<bool>, Fault> {
        let runtime = self.settings.codepage;
        let decimals = self.settings.decimals;
        let Some(area) = self.areas.get(number) else {
            return Ok(None);
        };
        let (rec, key) = area.order_cur(n);
        let value = area
            .order_tag(n)
            .tag
            .key_value(&key, area.codepage, runtime, decimals);
        let result = self.eval_in_area_with(number, block, &[value, long(i64::from(rec))], out)?;
        Ok(result.map(|v| v == Value::Logical(true)))
    }

    /// `hb_ntxOrdSkipEval()`: skips to the next key for which the block
    /// returns .T.
    fn order_skip_eval(
        &mut self,
        number: u16,
        n: usize,
        forward: bool,
        block: Value,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        if !matches!(block, Value::Block(_)) {
            return self.plain_skip(number, forward, out);
        }
        if !self.refresh_scope(number, n, out)? || !self.prepare_cur(number, n, out)? {
            return Ok(false);
        }
        let mut found = false;
        let started = self.with_cur_order(number, n, |vm| {
            let Some(start) = vm.rdd(number, |a| a.order_walk_start(n), out)? else {
                return Ok(false);
            };
            if start.is_none() {
                return Ok(true);
            }
            while let Some(Some((rec, _))) =
                vm.rdd(number, |a| a.order_walk_step(n, forward, None), out)?
            {
                if vm.goto_rec(number, rec, out)?.is_none() {
                    break;
                }
                match vm.eval_seek_cond(number, n, &block, out)? {
                    Some(true) => {
                        let before = vm.areas.get(number).map_or(0, |a| a.rec_no());
                        if !vm.skip_filter(number, if forward { 1 } else { -1 }, out)?
                            || vm.areas.get(number).is_some_and(|a| a.rec_no() == before)
                            || vm.eval_seek_cond(number, n, &block, out)? == Some(true)
                        {
                            found = true;
                            break;
                        }
                    }
                    Some(false) => {}
                    None => return Ok(false),
                }
            }
            if !found {
                vm.walk_not_found(number, forward, out)?;
            }
            Ok(true)
        })?;
        if started {
            self.walk_flags(number, forward);
        }
        Ok(found)
    }

    /// `hb_ntxOrdSkipWild()`: skips to the next key that matches a
    /// pattern with `*` and `?`; a fixed start of the pattern is sought.
    fn order_skip_wild(
        &mut self,
        number: u16,
        n: usize,
        forward: bool,
        pattern: Value,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        let runtime = self.settings.codepage;
        let Some(area) = self.areas.get(number) else {
            return Ok(false);
        };
        let tag = &area.order_tag(n).tag;
        let (key_len, reversed, descend) =
            (usize::from(tag.key_len), tag.reversed(), tag.usr_descend);
        let text = match &pattern {
            Value::String(s, _) if tag.key_type == b'C' && !s.is_empty() => s.to_vec(),
            _ => return self.plain_skip(number, forward, out),
        };
        let pattern = if std::ptr::eq(runtime, area.codepage) {
            text
        } else {
            codepage::translate(&text, runtime, area.codepage)
        };
        let fixed = pattern
            .iter()
            .take(key_len)
            .take_while(|c| !matches!(c, 0 | b'*' | b'?'))
            .count();
        if !self.refresh_scope(number, n, out)? || !self.prepare_cur(number, n, out)? {
            return Ok(false);
        }
        let stop = if forward != descend { -1 } else { 1 };
        let mut found = false;
        let started = self.with_cur_order(number, n, |vm| {
            let Some(start) = vm.rdd(number, |a| a.order_walk_start(n), out)? else {
                return Ok(false);
            };
            let Some(cur) = start else {
                return Ok(true);
            };
            let prefix = &pattern[..fixed];
            let mut seek = None;
            if fixed > 0 {
                if let Some(area) = vm.areas.get(number) {
                    if area.order_compare(n, prefix, &cur[..fixed.min(cur.len())]) == -stop {
                        seek = Some((prefix, reversed));
                    }
                }
            }
            while let Some(Some((rec, key))) =
                vm.rdd(number, |a| a.order_walk_step(n, forward, seek.take()), out)?
            {
                if match_wild(&key, &pattern) {
                    if vm.goto_rec(number, rec, out)?.is_none() {
                        break;
                    }
                    if !vm.skip_filter(number, if forward { 1 } else { -1 }, out)?
                        || vm.areas.get(number).is_some_and(|a| a.rec_no() == rec)
                        || vm
                            .areas
                            .get(number)
                            .is_some_and(|a| match_wild(&a.order_cur(n).1, &pattern))
                    {
                        found = true;
                        break;
                    }
                }
                if fixed > 0 {
                    let Some(area) = vm.areas.get(number) else {
                        return Ok(false);
                    };
                    let now = area.order_cur(n).1;
                    if area.order_compare(n, prefix, &now[..fixed.min(now.len())]) == stop {
                        break;
                    }
                }
            }
            if !found {
                vm.walk_not_found(number, forward, out)?;
            }
            Ok(true)
        })?;
        if started {
            self.walk_flags(number, forward);
        }
        Ok(found)
    }

    // ----- the Ord* functions over `SELF_ORDINFO()` ------------------------------------

    /// GOCOLD and the order request `code` of the current area for an
    /// Ord* function; `None` when the area keeps no orders.
    #[allow(clippy::too_many_arguments)]
    fn ord_request(
        &mut self,
        name: &str,
        code: i64,
        order: Option<Value>,
        bag: Option<Value>,
        new: Option<Value>,
        result: Value,
        out: &mut dyn Write,
    ) -> Result<Option<Value>, Fault> {
        let Some(number) = self.current_area() else {
            return Err(not_table(name));
        };
        self.order_info(number, code, bag, order, new, result, out)
    }

    /// A text DBOI_* request (`OrdKey()`, `OrdFor()`, `OrdName()`,
    /// `OrdBagName()`).
    fn order_text(
        &mut self,
        args: &[Value],
        name: &str,
        strings: bool,
        code: i64,
        out: &mut dyn Write,
    ) -> Result<Value, Fault> {
        if self.current_area().is_none() {
            return Err(not_table(name));
        }
        let order = Vm::order_arg(args, name, strings)?;
        let bag = Vm::bag_param(args, 1);
        Ok(self
            .ord_request(name, code, order, bag, None, Value::Nil, out)?
            .unwrap_or(Value::Nil))
    }

    /// `OrdKey( [xOrder], [cBag] )`.
    fn ord_key(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.order_text(args, "ORDKEY", true, dboi::EXPRESSION, out)
    }

    /// `IndexKey( nOrder )` (`rddord.prg`).
    fn index_key(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        if args.first().is_some_and(Value::is_numeric) && self.current_area().is_none() {
            return Ok(Value::string(""));
        }
        self.ord_key(args, out)
    }

    /// `OrdFor( [xOrder], [cBag] )`.
    fn ord_for(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.order_text(args, "ORDFOR", true, dboi::CONDITION, out)
    }

    /// `OrdName( [nOrder], [cBag] )`: names are not accepted as the order.
    fn ord_name(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.order_text(args, "ORDNAME", false, dboi::NAME, out)
    }

    /// `OrdBagName( [xOrder] )`: the file name without path and extension.
    fn ord_bag_name(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.order_text(
            &args[..args.len().min(1)],
            "ORDBAGNAME",
            true,
            dboi::BAGNAME,
            out,
        )
    }

    /// `OrdNumber( [cOrder], [cBag] )`.
    fn ord_number(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        if self.current_area().is_none() {
            return Err(not_table("ORDNUMBER"));
        }
        let order_ok = matches!(args.first(), None | Some(Value::Nil | Value::String(..)));
        let bag_ok = matches!(args.get(1), None | Some(Value::Nil | Value::String(..)));
        if !order_ok || !bag_ok {
            return Err(dbcmd_error(gen::ARG, dbcmd::REL_BADPARAMETER, "ORDNUMBER").into());
        }
        let order = Vm::order_param(args);
        let bag = Vm::bag_param(args, 1);
        Ok(self
            .ord_request("ORDNUMBER", dboi::NUMBER, order, bag, None, long(0), out)?
            .unwrap_or(long(0)))
    }

    /// `OrdBagExt()`.
    fn ord_bag_ext(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let driver = match self.areas.current_ref() {
            Some(area) => area.driver,
            None => self.areas.default_driver,
        };
        Ok(bag_ext(driver).map_or(Value::Nil, Value::string))
    }

    /// `OrdCount( [cBag] )`.
    fn ord_count(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let bag = Vm::bag_param(args, 0);
        Ok(self
            .ord_request("ORDCOUNT", dboi::ORDERCOUNT, None, bag, None, long(0), out)?
            .unwrap_or(Value::Nil))
    }

    /// An Ord* function of `dbcmd53.c` with the order and bag in its first
    /// two arguments.
    fn ord_function(
        &mut self,
        args: &[Value],
        name: &str,
        code: i64,
        new: Option<Value>,
        result: Value,
        out: &mut dyn Write,
    ) -> Result<Value, Fault> {
        let order = Vm::order_param(args);
        let bag = Vm::bag_param(args, 1);
        Ok(self
            .ord_request(name, code, order, bag, new, result, out)?
            .unwrap_or(Value::Nil))
    }

    /// `OrdKeyCount( [xOrder], [cBag] )`; RecCount() without an order.
    fn ord_key_count(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.ord_function(args, "ORDKEYCOUNT", dboi::KEYCOUNT, None, long(0), out)
    }

    /// `OrdKeyNo( [xOrder], [cBag] )`; RecNo() without an order.
    fn ord_key_no(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.ord_function(args, "ORDKEYNO", dboi::POSITION, None, long(0), out)
    }

    /// `OrdKeyVal()`: the key of the current record in the controlling
    /// order.
    fn ord_key_val(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        Ok(self
            .ord_request("ORDKEYVAL", dboi::KEYVAL, None, None, None, Value::Nil, out)?
            .unwrap_or(Value::Nil))
    }

    /// `hb_param( n, HB_IT_LOGICAL )`.
    fn logical_param(args: &[Value], index: usize) -> Option<Value> {
        args.get(index)
            .filter(|v| matches!(v, Value::Logical(_)))
            .cloned()
    }

    /// `hb_param( n, HB_IT_NUMERIC )`.
    fn numeric_param(args: &[Value], index: usize) -> Option<Value> {
        args.get(index).filter(|v| v.is_numeric()).cloned()
    }

    /// A logical Ord* answer: NIL in drivers without orders.
    fn ord_logical(
        &mut self,
        args: &[Value],
        name: &str,
        code: i64,
        new: Option<Value>,
        out: &mut dyn Write,
    ) -> Result<Value, Fault> {
        self.ord_function(args, name, code, new, Value::Logical(false), out)
    }

    /// `OrdDescend( [xOrder], [cBag], [lNewDescend] )`.
    fn ord_descend(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let new = Vm::logical_param(args, 2);
        self.ord_logical(args, "ORDDESCEND", dboi::ISDESC, new, out)
    }

    /// `OrdIsUnique( [xOrder], [cBag] )`.
    fn ord_is_unique(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let new = Vm::logical_param(args, 2);
        self.ord_logical(args, "ORDISUNIQUE", dboi::UNIQUE, new, out)
    }

    /// `OrdCustom( [xOrder], [cBag], [lNewCustom] )`.
    fn ord_custom(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let new = Vm::logical_param(args, 2);
        self.ord_logical(args, "ORDCUSTOM", dboi::CUSTOM, new, out)
    }

    /// `OrdKeyAdd( [xOrder], [cBag], [xKey] )`.
    fn ord_key_add(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let new = args.get(2).cloned();
        self.ord_function(args, "ORDKEYADD", dboi::KEYADD, new, long(0), out)
    }

    /// `OrdKeyDel( [xOrder], [cBag], [xKey] )`.
    fn ord_key_del(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let new = args.get(2).cloned();
        self.ord_function(args, "ORDKEYDEL", dboi::KEYDELETE, new, long(0), out)
    }

    /// `OrdKeyGoto( nKeyNo )`: without a number it answers the key number.
    fn ord_key_goto(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let new = Vm::numeric_param(args, 0);
        let result = Value::Logical(false);
        Ok(self
            .ord_request("ORDKEYGOTO", dboi::POSITION, None, None, new, result, out)?
            .unwrap_or(Value::Nil))
    }

    /// `OrdKeyRelPos( [nNewPos] )`.
    fn ord_key_rel_pos(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let new = Vm::numeric_param(args, 0);
        Ok(self
            .ord_request(
                "ORDKEYRELPOS",
                dboi::RELKEYPOS,
                None,
                None,
                new,
                long(0),
                out,
            )?
            .unwrap_or(Value::Nil))
    }

    /// `OrdFindRec( nRecNo, [lCurrentRec] )`.
    fn ord_find_rec(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let new = Vm::numeric_param(args, 0);
        let code = if logical_arg(args, 1) == Some(true) {
            dboi::FINDRECCONT
        } else {
            dboi::FINDREC
        };
        Ok(self
            .ord_request(
                "ORDFINDREC",
                code,
                None,
                None,
                new,
                Value::Logical(false),
                out,
            )?
            .unwrap_or(Value::Nil))
    }

    /// `OrdSkipRaw( [nToSkip] )`: skips in the controlling order without
    /// the filter.
    fn ord_skip_raw(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.current_area() else {
            return Err(not_table("ORDSKIPRAW"));
        };
        let count = if args.first().is_some_and(Value::is_numeric) {
            long_arg(args, 0)
        } else {
            1
        };
        self.skip_raw(number, count, out)?;
        Ok(Value::Nil)
    }

    /// `OrdSkipUnique( [nDirection] )`.
    fn ord_skip_unique(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let new = args.first().cloned();
        Ok(self
            .ord_request(
                "ORDSKIPUNIQUE",
                dboi::SKIPUNIQUE,
                None,
                None,
                new,
                Value::Logical(false),
                out,
            )?
            .unwrap_or(Value::Nil))
    }

    /// `OrdScope( nScope, [xValue] )`: 0 top, 1 bottom, 2 both; NIL
    /// clears.
    fn ord_scope(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let scope = long_arg(args, 0);
        let given = args.len() > 1;
        let nil = is_nil(args, 1);
        let (code, new) = if scope == 2 {
            if given && !nil {
                (dboi::SCOPESET, args.get(1).cloned())
            } else {
                (dboi::SCOPECLEAR, None)
            }
        } else {
            let top = scope == 0;
            match (given, nil) {
                (true, true) => (
                    if top {
                        dboi::SCOPETOPCLEAR
                    } else {
                        dboi::SCOPEBOTTOMCLEAR
                    },
                    None,
                ),
                (true, false) => (
                    if top {
                        dboi::SCOPETOP
                    } else {
                        dboi::SCOPEBOTTOM
                    },
                    args.get(1).cloned(),
                ),
                _ => (
                    if top {
                        dboi::SCOPETOP
                    } else {
                        dboi::SCOPEBOTTOM
                    },
                    None,
                ),
            }
        };
        Ok(self
            .ord_request("ORDSCOPE", code, None, None, new, Value::Nil, out)?
            .unwrap_or(Value::Nil))
    }

    /// `OrdDestroy( xOrder, [cBag] )` (`hb_ntxOrderDestroy()`).
    fn ord_destroy(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        if self.current_area().is_none() {
            return Ok(Value::Logical(false));
        }
        let Some(number) = self.order_area("ORDDESTROY", out)? else {
            return Ok(Value::Logical(false));
        };
        self.trigger_update(number, out)?;
        if self.rdd_raw(number, Area::go_cold, out)?.is_none() {
            return Ok(Value::Logical(false));
        }
        let Some(order) = Vm::order_param(args) else {
            return Ok(Value::Logical(true));
        };
        let bag = Vm::bag_param(args, 1);
        let Some(n) = self.find_order(number, Some(&order), bag.as_ref()) else {
            return Ok(Value::Logical(true));
        };
        Ok(Value::Logical(
            {
                let header = self.settings.autopen || self.areas.cdx_strict_struct;
                self.rdd(number, |a| a.destroy_order(n, header), out)?.is_some()
            },
        ))
    }

    /// `OrdBagClear( cBag )` (`hb_ntxOrderListDelete()`): a number stands
    /// for the table's own bag.
    fn ord_bag_clear(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        if self.current_area().is_none() {
            return Ok(Value::Logical(false));
        }
        let Some(number) = self.order_area("ORDBAGCLEAR", out)? else {
            return Ok(Value::Logical(false));
        };
        let name = string_arg(args, 0).unwrap_or(b"").to_vec();
        let keep = self.keep_structural(number);
        Ok(Value::Logical(
            self.rdd(number, |a| a.close_bag(&name, keep), out)?.is_some(),
        ))
    }

    /// `OrdWildSeek( cPattern, [lContinue], [lBackward] )` (`dbcmdx.c`).
    fn ord_wild_seek(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.current_area() else {
            return Err(not_table("ORDWILDSEEK"));
        };
        let Some(pattern) = string_arg(args, 0).map(<[u8]>::to_vec) else {
            return Err(dbcmd_error(gen::ARG, dbcmd::DBFILEPUTBADPARAMETER, "ORDWILDSEEK").into());
        };
        let cont = logical_arg(args, 1) == Some(true);
        let back = logical_arg(args, 2) == Some(true);
        let mut found = false;
        let mut ok = true;
        if !cont {
            ok = if back {
                self.go_bottom(number, out)?
            } else {
                self.go_top(number, out)?
            };
            if ok {
                match self.order_info(number, dboi::KEYVAL, None, None, None, Value::Nil, out)? {
                    Some(Value::String(key, _)) => found = match_wild(&key, &pattern),
                    Some(_) => found = match_wild(b"", &pattern),
                    None => ok = false,
                }
            }
        }
        if !found && ok {
            let code = if back {
                dboi::SKIPWILDBACK
            } else {
                dboi::SKIPWILD
            };
            let new = Some(Value::string(pattern));
            found = self.order_info(number, code, None, None, new, Value::Nil, out)?
                == Some(Value::Logical(true));
        }
        Ok(Value::Logical(found))
    }

    /// `dbOrderInfo( nInfo, [cBag | nBag], [xOrder], [xNewValue] )`.
    fn db_order_info(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.current_area() else {
            return Err(not_table("DBORDERINFO"));
        };
        let Some(code) = args
            .first()
            .filter(|v| v.is_numeric())
            .and_then(Value::as_f64)
        else {
            return Err(dbcmd_error(gen::ARG, dbcmd::DBCMDBADPARAMETER, "DBORDERINFO").into());
        };
        let bag = match args.get(1) {
            Some(v @ Value::String(..)) => Some(v.clone()),
            Some(v) if v.is_numeric() => Some(v.clone()),
            _ => None,
        };
        let order = match args.get(2) {
            Some(v @ Value::String(..)) => Some(v.clone()),
            Some(v) if v.is_numeric() => Some(v.clone()),
            _ => None,
        };
        let new = args.get(3).cloned();
        Ok(self
            .order_info(number, code as i64, bag, order, new, Value::Nil, out)?
            .unwrap_or(Value::Nil))
    }

    /// `dbSeek( xKey, [lSoftSeek], [lLast] )` (`hb_ntxSeek()`).
    fn db_seek(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.current_area() else {
            return Err(not_table("DBSEEK"));
        };
        if is_nil(args, 0) {
            return Err(dbcmd_error(gen::ARG, dbcmd::SEEK_BADPARAMETER, "DBSEEK").into());
        }
        let value = args[0].clone();
        let soft = logical_arg(args, 1).unwrap_or(self.settings.softseek);
        let last = logical_arg(args, 2) == Some(true);
        if self.order_area("DBSEEK", out)?.is_none() {
            return Ok(Value::Logical(false));
        }
        let done = self.seek(number, &value, soft, last, out)?.is_some();
        Ok(Value::Logical(
            done && self.areas.get(number).is_some_and(|a| a.found),
        ))
    }

    /// `SELF_SEEK()` in the controlling order; `None` when it failed.
    pub(super) fn seek(
        &mut self,
        number: u16,
        value: &Value,
        soft: bool,
        last: bool,
        out: &mut dyn Write,
    ) -> Result<Option<()>, Fault> {
        if !self.settle_relation(number, out)? || !self.refresh_cur_scope(number, out)? {
            return Ok(None);
        }
        let runtime = self.settings.codepage;
        let (key, used) = match self.areas.get(number) {
            Some(area) => match area.cur_order() {
                Some(n) => area
                    .order_tag(n)
                    .tag
                    .key_of(value, Some((runtime, area.codepage))),
                None => (Vec::new(), 0),
            },
            None => (Vec::new(), 0),
        };
        self.trigger_update(number, out)?;
        let Some(state) = self.rdd(number, |a| a.seek_start(&key, used, soft, last), out)? else {
            return Ok(None);
        };
        let positioned = !state.eof && self.areas.get(number).is_some_and(|a| a.positioned());
        if positioned && !self.skip_filter(number, if last { -1 } else { 1 }, out)? {
            return Ok(None);
        }
        self.rdd(number, |a| a.seek_finish(state, &key, used, soft), out)
    }
}
