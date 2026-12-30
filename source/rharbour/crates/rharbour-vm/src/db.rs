//! Work areas in the VM: field and alias instructions and the database
//! functions.
//!
//! Follows xHarbour's `source/vm/hvm.c` (aliased variables and fields),
//! `source/rdd/dbcmd.c` (the functions), `wafunc.c` (opening and
//! creating tables, selecting areas) and `workarea.c` (skipping with SET
//! FILTER and SET DELETED, `DbEval()`, LOCATE). The table code itself is
//! in the `rharbour-rdd` crate; everything that evaluates codeblocks is
//! here.

use crate::launch::Outcome;
use crate::{Fault, Vm};
use rharbour_rdd::{
    dbcmd, dbcmd_error, dbcmd_error_ext, default_alias, driver_error, edbf, full_path, is_text_driver, lock_scheme,
    table_file_name, valid_alias, Area, FieldCtx, FieldSpec, LockMethod, OpenParams, Scope,
    Workareas, DRIVERS, MAX_AREA,
};
use rharbour_runtime::codepage;
use rharbour_runtime::error::{flags, gen};
use rharbour_runtime::{RtError, Value};
use std::io::Write;
use std::rc::Rc;

mod aliases;
mod detach;
mod details;
mod ord;
mod ordcdx;
mod relation;
mod transfer;
pub(crate) use aliases::ALIASES;
pub(crate) use detach::{Detached, DETACH_FUNCTIONS};
pub(crate) use transfer::TRANSFER_FUNCTIONS;
pub(crate) use details::{OpeningTrigger, DETAIL_FUNCTIONS};
use details::event;
pub(crate) use ord::ORD_FUNCTIONS;
pub(crate) use relation::RELATION_FUNCTIONS;

// Indexes of `RddInfo()` and `DbInfo()` (`include/dbinfo.ch`).
const RDDI_MEMOEXT: i64 = 6;
const RDDI_ORDBAGEXT: i64 = 7;
const RDDI_ORDEREXT: i64 = 8;
const RDDI_ORDSTRUCTEXT: i64 = 9;
const RDDI_STRUCTORD: i64 = 21;
const RDDI_STRICTSTRUCT: i64 = 23;
const RDDI_MULTITAG: i64 = 29;
const RDDI_TABLEEXT: i64 = 5;
const RDDI_SETHEADER: i64 = 47;
const RDDI_SORTRECNO: i64 = 30;
const RDDI_MULTIKEY: i64 = 31;
const RDDI_LOCKSCHEME: i64 = 16;
const RDDI_MEMOTYPE: i64 = 14;
const RDDI_MEMOBLOCKSIZE: i64 = 32;
const RDDI_MEMOVERSION: i64 = 33;
const RDDI_MEMOGCTYPE: i64 = 34;
const RDDI_MEMOREADLOCK: i64 = 35;
const RDDI_MEMOREUSE: i64 = 36;
const DBI_GETLOCKARRAY: i64 = 8;
const DBI_FULLPATH: i64 = 10;
const DBI_ISFLOCK: i64 = 20;
const DBI_CHILDCOUNT: i64 = 22;
const DBI_SCOPEDRELATION: i64 = 137;
const DBI_LOCKCOUNT: i64 = 31;
const DBI_LOCKOFFSET: i64 = 35;
const DBI_SHARED: i64 = 36;
const DBI_MEMOEXT: i64 = 37;
const DBI_LOCKSCHEME: i64 = 128;
const DBI_ISREADONLY: i64 = 129;
const DBI_MEMOBLOCKSIZE: i64 = 39;
const DBI_MEMOTYPE: i64 = 133;
const DBI_MEMOVERSION: i64 = 135;
const DBI_ROLLBACK: i64 = 130;
const DBI_PASSWORD: i64 = 131;
const DBI_ISENCRYPTED: i64 = 132;
const DBI_ENCRYPT: i64 = 140;
const DBI_DECRYPT: i64 = 141;
const DBI_TRIGGER: i64 = 138;
const DBI_MEMOPACK: i64 = 142;
const DBI_DIRTYREAD: i64 = 143;
const DBI_ISDBF: i64 = 1;
const DBI_CANPUTREC: i64 = 2;
const DBI_GETHEADERSIZE: i64 = 3;
const DBI_LASTUPDATE: i64 = 4;
const DBI_GETDELIMITER: i64 = 5;
const DBI_SETDELIMITER: i64 = 6;
const DBI_GETRECSIZE: i64 = 7;
const DBI_TABLEEXT: i64 = 9;
const DBI_FILEHANDLE: i64 = 23;
const DBI_BOF: i64 = 26;
const DBI_EOF: i64 = 27;
const DBI_DBFILTER: i64 = 28;
const DBI_FOUND: i64 = 29;
const DBI_FCOUNT: i64 = 30;
const DBI_VALIDBUFFER: i64 = 32;
const DBI_ALIAS: i64 = 33;
const DBI_MEMOHANDLE: i64 = 38;
const DBI_DB_VERSION: i64 = 101;
const DBI_RDD_VERSION: i64 = 102;
const DBI_SEPARATOR: i64 = 134;
const DBI_TABLETYPE: i64 = 136;
const DBI_POSITIONED: i64 = 144;
const DBI_CPID: i64 = 145;
const DBI_ISTEMPORARY: i64 = 146;
const DBI_TTS_INCOMPLETE: i64 = 147;
const DBI_RM_SUPPORTED: i64 = 150;
const RDDI_DELIMITER: i64 = 3;
const RDDI_SEPARATOR: i64 = 4;
const RDDI_REMOTE: i64 = 11;
const RDDI_CONNECTION: i64 = 12;
const RDDI_LARGEFILE: i64 = 15;
const RDDI_RECORDMAP: i64 = 17;
const RDDI_ENCRYPTION: i64 = 18;
const RDDI_AUTOLOCK: i64 = 20;
const RDDI_STRICTREAD: i64 = 22;
const RDDI_OPTIMIZE: i64 = 24;
const RDDI_FORCEOPT: i64 = 25;
const RDDI_BLOB_SUPPORT: i64 = 37;
const RDDI_ISDBF: i64 = 1;
const RDDI_CANPUTREC: i64 = 2;
const RDDI_LOCAL: i64 = 10;
const RDDI_TABLETYPE: i64 = 13;
const RDDI_TRIGGER: i64 = 19;
const RDDI_AUTOOPEN: i64 = 26;
const RDDI_AUTOORDER: i64 = 27;
const RDDI_AUTOSHARE: i64 = 28;
const RDDI_PENDINGTRIGGER: i64 = 40;
const RDDI_DIRTYREAD: i64 = 44;
const RDDI_PENDINGPASSWORD: i64 = 41;
const RDDI_PASSWORD: i64 = 42;

/// A database function: it may evaluate codeblocks and launch errors of
/// the drivers itself.
/// What [`Vm::scan_scope`] does with a record.
type ScopeStep<'a> = dyn FnMut(&mut Vm, &mut dyn Write) -> Result<bool, Fault> + 'a;

pub(crate) type DbFn = fn(&mut Vm, &[Value], &mut dyn Write) -> Result<Value, Fault>;

fn string_arg(args: &[Value], index: usize) -> Option<&[u8]> {
    match args.get(index) {
        Some(Value::String(s, _)) => Some(s),
        _ => None,
    }
}

fn number_arg(args: &[Value], index: usize) -> Option<f64> {
    args.get(index).and_then(Value::as_f64)
}

/// `hb_parnl()`: 0 for anything but a number.
fn long_arg(args: &[Value], index: usize) -> i64 {
    number_arg(args, index).map_or(0, |n| n as i64)
}

fn logical_arg(args: &[Value], index: usize) -> Option<bool> {
    match args.get(index) {
        Some(Value::Logical(v)) => Some(*v),
        _ => None,
    }
}

fn block_arg(args: &[Value], index: usize) -> Option<Value> {
    match args.get(index) {
        Some(v @ Value::Block(_)) => Some(v.clone()),
        _ => None,
    }
}

fn is_nil(args: &[Value], index: usize) -> bool {
    matches!(args.get(index), None | Some(Value::Nil))
}

/// `hb_itemGetL()`: only `.T.` is true.
fn truth(value: &Value) -> bool {
    matches!(value, Value::Logical(true))
}

fn long(value: i64) -> Value {
    Value::int_put(value)
}

fn not_table(name: &str) -> Fault {
    dbcmd_error(gen::NOTABLE, dbcmd::NOTABLE, name).into()
}

/// `hb_errRT_New()` errors of the VM for fields and aliases: BASE
/// subsystem, the name as the operation, retry allowed.
fn retry_error(gen_code: u16, sub_code: u16, name: &str) -> RtError {
    RtError::base(gen_code, sub_code, name, &[]).with_flags(flags::CAN_RETRY)
}

pub(crate) const DB_FUNCTIONS: &[(&str, DbFn)] = &[
    ("USED", Vm::db_used),
    ("SELECT", Vm::db_select),
    ("ALIAS", Vm::db_alias),
    ("DBF", Vm::db_dbf),
    ("DBSELECTAREA", Vm::db_select_area),
    // Clipper keeps only 10 characters of a name, so programs written for it
    // may call the function by its shortened name.
    ("DBSELECTAR", Vm::db_select_area),
    ("DBUSEAREA", Vm::db_use_area),
    ("DBCREATE", Vm::db_create),
    ("DBCLOSEAREA", Vm::db_close_area),
    ("DBCLOSEALL", Vm::db_close_all),
    ("DBAPPEND", Vm::db_append),
    ("DBDELETE", Vm::db_delete),
    ("DBRECALL", Vm::db_recall),
    ("DELETED", Vm::db_deleted),
    ("DBGOTO", Vm::db_goto),
    ("DBGOTOP", Vm::db_go_top),
    ("DBGOBOTTOM", Vm::db_go_bottom),
    ("DBSKIP", Vm::db_skip_fn),
    ("BOF", Vm::db_bof),
    ("EOF", Vm::db_eof),
    ("FOUND", Vm::db_found),
    ("__DBSETFOUND", Vm::db_set_found),
    ("RECNO", Vm::db_recno),
    ("RECCOUNT", Vm::db_reccount),
    ("LASTREC", Vm::db_reccount),
    ("FCOUNT", Vm::db_fcount),
    ("FIELDNAME", Vm::db_field_name),
    ("FIELD", Vm::db_field_name),
    ("FIELDPOS", Vm::db_field_pos),
    ("FIELDGET", Vm::db_field_get),
    ("FIELDPUT", Vm::db_field_put),
    ("HB_FIELDLEN", Vm::db_field_len),
    ("FIELDLEN", Vm::db_field_len),
    ("HB_FIELDDEC", Vm::db_field_dec),
    ("FIELDDEC", Vm::db_field_dec),
    ("HB_FIELDTYPE", Vm::db_field_type),
    ("FIELDTYPE", Vm::db_field_type),
    ("DBSTRUCT", Vm::db_struct),
    ("AFIELDS", Vm::db_afields),
    ("HEADER", Vm::db_header),
    ("RECSIZE", Vm::db_recsize),
    ("LUPDATE", Vm::db_lupdate),
    ("DBTABLEEXT", Vm::db_table_ext),
    ("NETERR", Vm::db_net_err),
    ("DBCOMMIT", Vm::db_commit),
    ("DBCOMMITALL", Vm::db_commit_all),
    ("__DBPACK", Vm::db_pack),
    ("__DBZAP", Vm::db_zap),
    ("DBEVAL", Vm::db_eval),
    ("__DBLOCATE", Vm::db_locate),
    ("__DBSETLOCATE", Vm::db_set_locate),
    ("__DBCONTINUE", Vm::db_continue),
    ("DBSETFILTER", Vm::db_set_filter),
    ("DBCLEARFILTER", Vm::db_clear_filter),
    ("DBCLEARFIL", Vm::db_clear_filter),
    ("DBFILTER", Vm::db_filter),
    ("RDDSETDEFAULT", Vm::db_set_default),
    ("DBSETDRIVER", Vm::db_set_default),
    ("RDDNAME", Vm::db_rdd_name),
    ("RDDLIST", Vm::db_rdd_list),
    ("RDDINFO", Vm::db_rdd_info),
    ("HB_RDDINFO", Vm::db_rdd_info),
    ("DBINFO", Vm::db_info),
    ("RLOCK", Vm::db_rlock),
    ("LOCK", Vm::db_rlock),
    ("DBRLOCK", Vm::db_dbrlock),
    ("FLOCK", Vm::db_flock),
    ("DBUNLOCK", Vm::db_unlock),
    ("DBRUNLOCK", Vm::db_runlock),
    ("DBUNLOCKALL", Vm::db_unlock_all),
    ("DBRLOCKLIST", Vm::db_rlock_list),
];

impl Vm {
    // ----- helpers ------------------------------------------------------

    /// Launches an error raised inside a database function or an
    /// instruction (`SELF_ERROR()`), at the level of `level`.
    fn launch_rdd(
        &mut self,
        error: RtError,
        level: Option<Rc<str>>,
        out: &mut dyn Write,
    ) -> Result<Outcome, Fault> {
        self.launch_error(error, level, out).map_err(Fault::Unwind)
    }

    /// Runs a driver operation on the current record of area `number`; a
    /// failure is launched at once and retried when the error block asks
    /// so. `None` when the area is not open or the operation failed.
    fn rdd<T>(
        &mut self,
        number: u16,
        op: impl FnMut(&mut Area) -> Result<T, RtError>,
        out: &mut dyn Write,
    ) -> Result<Option<T>, Fault> {
        if !self.force_relation(number, out)? {
            return Ok(None);
        }
        self.rdd_raw(number, op, out)
    }

    /// [`Vm::rdd`] for operations that choose the record themselves.
    fn rdd_settled<T>(
        &mut self,
        number: u16,
        op: impl FnMut(&mut Area) -> Result<T, RtError>,
        out: &mut dyn Write,
    ) -> Result<Option<T>, Fault> {
        if !self.settle_relation(number, out)? {
            return Ok(None);
        }
        self.rdd_raw(number, op, out)
    }

    /// `SELF_APPEND()`: does not move the children.
    fn append_rec(
        &mut self,
        number: u16,
        unlock_all: bool,
        out: &mut dyn Write,
    ) -> Result<Option<()>, Fault> {
        self.trigger_update(number, out)?;
        if !self.trigger(number, event::APPEND, 0, None, out)? {
            return Ok(None);
        }
        self.rdd_settled(number, |a| a.append(unlock_all), out)
    }

    /// `SELF_GOTO()`.
    fn goto_rec(
        &mut self,
        number: u16,
        record: u32,
        out: &mut dyn Write,
    ) -> Result<Option<()>, Fault> {
        self.trigger_update(number, out)?;
        self.rdd_settled(number, |a| a.goto(record), out)
    }

    /// [`Vm::rdd`] for operations that do not need the record a pending
    /// relation leads to.
    fn rdd_raw<T>(
        &mut self,
        number: u16,
        mut op: impl FnMut(&mut Area) -> Result<T, RtError>,
        out: &mut dyn Write,
    ) -> Result<Option<T>, Fault> {
        loop {
            if !self.prepare_cold(number, out)? {
                return Ok(None);
            }
            let Some(area) = self.areas.get(number) else {
                return Ok(None);
            };
            match op(area) {
                Ok(value) => {
                    let moved = std::mem::take(&mut area.moved);
                    if moved
                        && !area.relations.is_empty()
                        && !self.sync_children(number, out)?
                    {
                        return Ok(None);
                    }
                    return Ok(Some(value));
                }
                Err(error) => {
                    let level = self.db_native.clone();
                    match self.launch_rdd(error, level, out)? {
                        Outcome::Retry => continue,
                        _ => return Ok(None),
                    }
                }
            }
        }
    }

    /// The locking scheme a new area of `driver` starts with: the
    /// driver's `RDDI_LOCKSCHEME` or `_SET_DBFLOCKSCHEME`.
    fn open_lock_scheme(&self, driver: &str) -> u8 {
        let scheme = self
            .areas
            .lock_scheme(driver, self.settings.dbf_lock_scheme);
        if lock_scheme::is_valid(scheme) {
            scheme as u8
        } else {
            lock_scheme::DEFAULT
        }
    }

    fn current_area(&self) -> Option<u16> {
        let number = self.areas.current_number();
        self.areas.current_ref().map(|_| number)
    }

    fn area_flags(&mut self, number: u16) -> (bool, bool) {
        self.areas
            .get(number)
            .map_or((true, true), |a| (a.bof, a.eof))
    }

    /// `hb_waEvalBlock()`: evaluates a block with area `number` selected;
    /// `None` when the block closed the area.
    fn eval_in_area(
        &mut self,
        number: u16,
        block: &Value,
        out: &mut dyn Write,
    ) -> Result<Option<Value>, Fault> {
        self.eval_in_area_with(number, block, &[], out)
    }

    /// [`Vm::eval_in_area`] with arguments for the block.
    fn eval_in_area_with(
        &mut self,
        number: u16,
        block: &Value,
        args: &[Value],
        out: &mut dyn Write,
    ) -> Result<Option<Value>, Fault> {
        let Value::Block(block) = block else {
            return Ok(Some(Value::Nil));
        };
        let previous = self.areas.current_number();
        self.areas.set_current(number);
        let via = self.db_native.clone();
        let result = self.call_block(via, *block, args, out);
        let result = match result {
            Ok(value) => value,
            Err(unwind) => {
                self.areas.set_current(previous);
                return Err(Fault::Unwind(unwind));
            }
        };
        if self.areas.get(number).is_none() {
            return Ok(None);
        }
        self.areas.set_current(previous);
        Ok(Some(result))
    }

    /// Closes an area taken out of the table; errors of the final writes
    /// are launched.
    fn close_area(&mut self, area: Area, out: &mut dyn Write) -> Result<(), Fault> {
        if let Err(error) = area.close() {
            let level = self.db_native.clone();
            self.launch_rdd(error, level, out)?;
        }
        Ok(())
    }

    /// `hb_rddReleaseCurrentArea()`; `false` when a trigger keeps the
    /// table open.
    fn release_current(&mut self, out: &mut dyn Write) -> Result<bool, Fault> {
        if let Some(number) = self.current_area() {
            // Drivers with indexes write the record before the event.
            let first = self.writes_first(number);
            if first {
                self.trigger_update(number, out)?;
            }
            if !self.trigger(number, event::PRECLOSE, 0, None, out)? {
                return Ok(false);
            }
            if !first {
                self.trigger_update(number, out)?;
            }
            self.detach_area(number, out)?;
            self.areas.set_current(number);
        }
        let Some(area) = self.areas.take_current() else {
            return Ok(true);
        };
        let number = area.number;
        let trigger = area.trigger.clone().filter(|_| area.trigger_on);
        self.close_area(area, out)?;
        if let Some(trigger) = trigger {
            self.trigger_call(&trigger, number, event::POSTCLOSE, 0, None, out)?;
        }
        Ok(true)
    }

    /// Closes every area when the program ends; errors cannot be shown
    /// any more.
    pub(crate) fn close_databases(&mut self) {
        let mut sink = std::io::sink();
        while let Some(number) = self.areas.next_to_close() {
            // An error stops the relations, the table is closed anyway.
            let _ = self.detach_area(number, &mut sink);
            self.areas.set_current(number);
            if let Some(area) = self.areas.take_current() {
                let _ = area.close();
            }
        }
    }

    // ----- moving in a table (workarea.c and dbf1.c) ---------------------

    /// `hb_waSkipFilter()`: leaves records hidden by SET DELETED or SET
    /// FILTER in direction `direction`.
    fn skip_filter(
        &mut self,
        number: u16,
        direction: i64,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        let Some(area) = self.areas.get(number) else {
            return Ok(false);
        };
        let filter = area.filter.as_ref().map(|(block, _)| block.clone());
        if filter.is_none() && !self.settings.deleted {
            return Ok(true);
        }
        let direction = if direction < 0 { -1 } else { 1 };
        let bottom = area.bottom;
        loop {
            let (bof, eof) = self.area_flags(number);
            if bof || eof {
                break;
            }
            if self.settings.deleted {
                let Some(deleted) = self.rdd(number, Area::deleted, out)? else {
                    return Ok(false);
                };
                if deleted {
                    if self.skip_raw(number, direction, out)?.is_none() {
                        return Ok(false);
                    }
                    continue;
                }
            }
            if let Some(block) = &filter {
                let Some(result) = self.eval_in_area(number, block, out)? else {
                    return Ok(false);
                };
                if result == Value::Logical(false) {
                    if self.skip_raw(number, direction, out)?.is_none() {
                        return Ok(false);
                    }
                    continue;
                }
            }
            break;
        }
        let (bof, _) = self.area_flags(number);
        if bof && direction < 0 {
            if bottom {
                return Ok(self.goto_rec(number, 0, out)?.is_some());
            }
            let done = self.go_top(number, out)?;
            if let Some(area) = self.areas.get(number) {
                area.bof = true;
            }
            return Ok(done);
        }
        Ok(true)
    }

    /// `hb_dbfGoTop()`.
    fn go_top(&mut self, number: u16, out: &mut dyn Write) -> Result<bool, Fault> {
        self.trigger_update(number, out)?;
        if !self.settle_relation(number, out)?
            || !self.refresh_cur_scope(number, out)?
            || self.rdd(number, Area::go_top_raw, out)?.is_none()
        {
            return Ok(false);
        }
        self.skip_filter(number, 1, out)
    }

    /// `hb_dbfGoBottom()`.
    fn go_bottom(&mut self, number: u16, out: &mut dyn Write) -> Result<bool, Fault> {
        self.trigger_update(number, out)?;
        if !self.settle_relation(number, out)?
            || !self.refresh_cur_scope(number, out)?
            || self.rdd(number, Area::go_bottom_raw, out)?.is_none()
        {
            return Ok(false);
        }
        self.skip_filter(number, -1, out)
    }

    /// `hb_dbfSkip()`, with `hb_waSkip()` when a filter or SET DELETED
    /// applies.
    fn skip(&mut self, number: u16, count: i64, out: &mut dyn Write) -> Result<bool, Fault> {
        if !self.force_relation(number, out)? {
            return Ok(false);
        }
        let Some(area) = self.areas.get(number) else {
            return Ok(false);
        };
        area.top = false;
        area.bottom = false;
        if count == 0 || area.filter.is_some() || self.settings.deleted {
            return self.wa_skip(number, count, out);
        }
        if self.skip_raw(number, count, out)?.is_none() {
            return Ok(false);
        }
        let (bof, _) = self.area_flags(number);
        let mut done = true;
        if bof && count < 0 {
            done = self.go_top(number, out)?;
            if let Some(area) = self.areas.get(number) {
                area.bof = true;
            }
        }
        if let Some(area) = self.areas.get(number) {
            if count < 0 {
                area.eof = false;
            } else {
                area.bof = false;
            }
        }
        Ok(done)
    }

    /// `hb_waSkip()`.
    fn wa_skip(&mut self, number: u16, count: i64, out: &mut dyn Write) -> Result<bool, Fault> {
        if count == 0 {
            return Ok(self.skip_raw(number, 0, out)?.is_some());
        }
        if let Some(area) = self.areas.get(number) {
            area.top = false;
            area.bottom = false;
        }
        let direction = count.signum();
        for _ in 0..count.unsigned_abs() {
            if self.skip_raw(number, direction, out)?.is_none() {
                return Ok(false);
            }
            if !self.skip_filter(number, direction, out)? {
                return Ok(false);
            }
            let (bof, eof) = self.area_flags(number);
            if bof || eof {
                break;
            }
        }
        if let Some(area) = self.areas.get(number) {
            if direction < 0 {
                area.eof = false;
            } else {
                area.bof = false;
            }
        }
        Ok(true)
    }

    /// `hb_dbfGoToId()`: a record number, otherwise a data type error.
    fn goto_id(&mut self, number: u16, record: &Value, out: &mut dyn Write) -> Result<bool, Fault> {
        match record.as_f64() {
            Some(rec) => {
                let rec = if rec >= 1.0 {
                    rec.min(f64::from(u32::MAX)) as u32
                } else {
                    0
                };
                Ok(self.goto_rec(number, rec, out)?.is_some())
            }
            None => {
                let error = match self.areas.get(number) {
                    Some(area) => area.error(gen::DATATYPE, edbf::DATATYPE, None, 0, 0),
                    None => return Ok(false),
                };
                let level = self.db_native.clone();
                self.launch_rdd(error, level, out)?;
                Ok(false)
            }
        }
    }

    // ----- fields and aliases (hvm.c, wafunc.c) --------------------------

    /// `hb_rddFieldGet()`: the field a symbol names in the current area,
    /// `None` when it has no such field or reading failed.
    fn field_get(&mut self, symbol: u32, out: &mut dyn Write) -> Result<Option<Value>, Fault> {
        let index = self.field_of(symbol);
        if index == 0 {
            return Ok(None);
        }
        self.get_value(self.areas.current_number(), index - 1, out)
    }

    /// `SELF_GETVALUE()`: a broken memo block number the error block
    /// defaults reads as an empty memo.
    fn get_value(
        &mut self,
        number: u16,
        index: usize,
        out: &mut dyn Write,
    ) -> Result<Option<Value>, Fault> {
        if !self.force_relation(number, out)? {
            return Ok(None);
        }
        loop {
            let Some(area) = self.areas.get(number) else {
                return Ok(None);
            };
            let mut ctx = FieldCtx {
                runtime: self.settings.codepage,
                decimals: self.settings.decimals,
                heap: &mut self.heap,
            };
            match area.get_value(index, &mut ctx) {
                Ok(mut value) => {
                    if area.trigger_on
                        && !self.trigger(number, event::GET, index + 1, Some(&mut value), out)?
                    {
                        return Ok(None);
                    }
                    return Ok(Some(value));
                }
                Err(error) => {
                    let can_default = error.flags & flags::CAN_DEFAULT != 0;
                    let level = self.db_native.clone();
                    match self.launch_rdd(error, level, out)? {
                        Outcome::Retry => continue,
                        Outcome::Default if can_default => return Ok(Some(Value::string(""))),
                        _ => return Ok(None),
                    }
                }
            }
        }
    }

    /// `hb_dbfPutValue()` through `SELF_PUTVALUE`: an error the error
    /// block defaults counts as success.
    fn put_value(
        &mut self,
        number: u16,
        index: usize,
        value: &Value,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        let mut changed;
        let value = if self.areas.get(number).is_some_and(|a| a.trigger_on) {
            changed = value.clone();
            if !self.trigger(number, event::PUT, index + 1, Some(&mut changed), out)? {
                return Ok(false);
            }
            &changed
        } else {
            value
        };
        if !self.prepare_hot(number, out)? {
            return Ok(false);
        }
        loop {
            let Some(area) = self.areas.get(number) else {
                return Ok(false);
            };
            let mut ctx = FieldCtx {
                runtime: self.settings.codepage,
                decimals: self.settings.decimals,
                heap: &mut self.heap,
            };
            match area.put_value(index, value, &mut ctx) {
                Ok(()) => return Ok(true),
                Err(error) => {
                    let level = self.db_native.clone();
                    match self.launch_rdd(error, level, out)? {
                        Outcome::Retry => continue,
                        Outcome::Default => return Ok(true),
                        Outcome::Substitute(_) => return Ok(false),
                    }
                }
            }
        }
    }

    /// `hb_rddFieldPut()`.
    fn field_put(&mut self, name: &str, value: &Value, out: &mut dyn Write) -> Result<bool, Fault> {
        let Some(number) = self.current_area() else {
            return Ok(false);
        };
        let index = self
            .areas
            .get(number)
            .map_or(0, |a| a.field_index(name.as_bytes()));
        if index == 0 {
            return Ok(false);
        }
        self.put_value(number, index - 1, value, out)
    }

    /// `hb_rddSelectWorkAreaSymbol()` without its retry loop: the alias
    /// of an open area, a letter A–K or M.
    fn select_symbol(&mut self, name: &str) -> bool {
        let number = self.areas.find_alias(name.as_bytes());
        if number != 0 {
            self.areas.select_number(i64::from(number));
            return true;
        }
        let bytes = name.as_bytes();
        if bytes.len() == 1 {
            let letter = bytes[0].to_ascii_uppercase();
            if (b'A'..=b'K').contains(&letter) {
                self.areas.select_number(i64::from(letter - b'A' + 1));
                return true;
            }
            if letter == b'M' {
                self.areas.select_number(i64::from(MAX_AREA));
                return true;
            }
        }
        false
    }

    /// `hb_rddSelectWorkAreaAlias()`: an unknown alias is an error the
    /// error block can retry.
    fn select_alias_text(
        &mut self,
        alias: &[u8],
        level: Option<Rc<str>>,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        let mut number = self.areas.alias_number(alias);
        if number.is_none() {
            let name = String::from_utf8_lossy(alias).into_owned();
            let error = retry_error(gen::NOALIAS, dbcmd::NOALIAS, &name);
            while let Outcome::Retry = self.launch_rdd(error.clone(), level.clone(), out)? {
                number = self.areas.alias_number(alias);
                if number.is_some() {
                    break;
                }
            }
        }
        match number {
            Some(number) if number >= 1 => {
                self.areas.select_number(i64::from(number));
                Ok(true)
            }
            Some(_) => Ok(self.areas.select_first_free()),
            None => Ok(false),
        }
    }

    /// `hb_vmSelectWorkarea()`: selects the area an alias value names;
    /// `field` is the field being accessed, if any.
    fn select_value(
        &mut self,
        alias: Value,
        field: Option<&str>,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        let mut alias = alias;
        loop {
            match &alias {
                Value::Int { value, .. } => {
                    self.areas.select_number(*value);
                    return Ok(true);
                }
                Value::Double { value, .. } => {
                    self.areas.select_number(*value as i64);
                    return Ok(true);
                }
                Value::String(text, _) => {
                    let text = text.clone();
                    if field.is_some() {
                        return self.select_alias_text(&text, None, out);
                    }
                    let number = self.areas.alias_number(&text).unwrap_or(0);
                    return Ok(self.areas.select_number(i64::from(number)));
                }
                _ => match field {
                    Some(name) => {
                        let error = RtError::subst(
                            gen::ARG,
                            1065,
                            "&",
                            &[alias.clone(), Value::string(name.as_bytes())],
                        );
                        match self.launch_rdd(error, None, out)? {
                            Outcome::Substitute(value) => alias = value,
                            _ => return Ok(false),
                        }
                    }
                    None => {
                        self.areas.select_number(-1);
                        return Ok(true);
                    }
                },
            }
        }
    }

    /// Reserved aliases of `(expr)->name`: `M`/`MEMVAR` and `FIELD`.
    fn reserved_alias(alias: &Value) -> Option<bool> {
        let Value::String(text, _) = alias else {
            return None;
        };
        let len = text.len();
        let prefix_of =
            |word: &[u8]| len >= 4 && len <= word.len() && text.eq_ignore_ascii_case(&word[..len]);
        match text.first().map(u8::to_ascii_uppercase) {
            Some(b'M') if len == 1 || prefix_of(b"MEMVAR") => Some(true),
            Some(b'M') => None,
            _ if prefix_of(b"FIELD") || prefix_of(b"_FIELD") => Some(false),
            _ => None,
        }
    }

    pub(crate) fn op_load_var(&mut self, symbol: u32, out: &mut dyn Write) -> Result<(), Fault> {
        if let Some(value) = self.field_get(symbol, out)? {
            self.stack.push(value);
            return Ok(());
        }
        let cell = self.memvar_cell(symbol)?;
        self.stack.push(self.heap.cell(cell).clone());
        Ok(())
    }

    pub(crate) fn op_load_field(&mut self, symbol: u32, out: &mut dyn Write) -> Result<(), Fault> {
        match self.field_get(symbol, out)? {
            Some(value) => {
                self.stack.push(value);
                Ok(())
            }
            None => Err(retry_error(gen::NOVAR, dbcmd::NOVAR, &self.symbols[symbol as usize].name).into()),
        }
    }

    pub(crate) fn op_store_field(&mut self, symbol: u32, out: &mut dyn Write) -> Result<(), Fault> {
        let name = self.symbols[symbol as usize].name.clone();
        let value = self.stack.last().expect("verified").clone();
        if self.field_put(&name, &value, out)? {
            self.stack.pop();
            Ok(())
        } else {
            Err(retry_error(gen::NOVAR, dbcmd::NOVAR, &name).into())
        }
    }

    /// `alias->field` read (`hb_vmPushAliasedField()` with a symbol).
    pub(crate) fn op_load_aliased_field(
        &mut self,
        alias: u32,
        field: u32,
        out: &mut dyn Write,
    ) -> Result<(), Fault> {
        let alias = self.symbols[alias as usize].name.clone();
        let name = self.symbols[field as usize].name.clone();
        let previous = self.areas.current_number();
        if !self.select_symbol(&alias) {
            return Err(retry_error(gen::NOALIAS, dbcmd::NOALIAS, &alias).into());
        }
        let value = self.field_get(field, out);
        self.areas.set_current(previous);
        match value? {
            Some(value) => {
                self.stack.push(value);
                Ok(())
            }
            None => Err(retry_error(gen::NOVAR, dbcmd::NOVAR, &name).into()),
        }
    }

    /// `alias->field := value`.
    pub(crate) fn op_store_aliased_field(
        &mut self,
        alias: u32,
        field: u32,
        out: &mut dyn Write,
    ) -> Result<(), Fault> {
        let alias = self.symbols[alias as usize].name.clone();
        let name = self.symbols[field as usize].name.clone();
        let previous = self.areas.current_number();
        if !self.select_symbol(&alias) {
            return Err(retry_error(gen::NOALIAS, dbcmd::NOALIAS, &alias).into());
        }
        let value = self.stack.last().expect("verified").clone();
        let stored = self.field_put(&name, &value, out);
        self.areas.set_current(previous);
        if stored? {
            self.stack.pop();
            Ok(())
        } else {
            Err(retry_error(gen::NOVAR, dbcmd::NOVAR, &name).into())
        }
    }

    /// `(expr)->name` read (`hb_vmPushAliasedVar()`); the alias value is
    /// on the stack.
    pub(crate) fn op_load_aliased_var(
        &mut self,
        symbol: u32,
        out: &mut dyn Write,
    ) -> Result<(), Fault> {
        let name = self.symbols[symbol as usize].name.clone();
        let alias = self.stack.last().expect("verified").clone();
        let value = match Self::reserved_alias(&alias) {
            Some(true) => {
                let cell = self.memvar_cell(symbol)?;
                self.heap.cell(cell).clone()
            }
            Some(false) => match self.field_get(symbol, out)? {
                Some(value) => value,
                None => return Err(retry_error(gen::NOVAR, dbcmd::NOVAR, &name).into()),
            },
            None => {
                let previous = self.areas.current_number();
                let selected = self.select_value(alias, Some(&name), out);
                let value = match selected {
                    Ok(true) => self.field_get(symbol, out),
                    Ok(false) => Ok(Some(Value::Nil)),
                    Err(fault) => Err(fault),
                };
                self.areas.set_current(previous);
                match value? {
                    Some(value) => value,
                    None => return Err(retry_error(gen::NOVAR, dbcmd::NOVAR, &name).into()),
                }
            }
        };
        self.stack.pop();
        self.stack.push(value);
        Ok(())
    }

    /// `(expr)->name := value`: `[alias, value]` becomes `value`.
    pub(crate) fn op_store_aliased_var(
        &mut self,
        symbol: u32,
        out: &mut dyn Write,
    ) -> Result<(), Fault> {
        let name = self.symbols[symbol as usize].name.clone();
        let len = self.stack.len();
        let alias = self.stack[len - 2].clone();
        let value = self.stack[len - 1].clone();
        let stored = match Self::reserved_alias(&alias) {
            Some(true) => {
                self.store_memvar(symbol, value.clone());
                true
            }
            Some(false) => self.field_put(&name, &value, out)?,
            None => {
                let previous = self.areas.current_number();
                let result = match self.select_value(alias, Some(&name), out) {
                    Ok(true) => self.field_put(&name, &value, out),
                    Ok(false) => Ok(true),
                    Err(fault) => Err(fault),
                };
                self.areas.set_current(previous);
                result?
            }
        };
        if !stored {
            return Err(retry_error(gen::NOVAR, dbcmd::NOVAR, &name).into());
        }
        self.stack.truncate(len - 2);
        self.stack.push(value);
        Ok(())
    }

    pub(crate) fn op_push_area(&mut self) {
        let number = self.areas.current_number();
        self.stack.push(Value::Int {
            value: i64::from(number),
            width: 10,
        });
    }

    /// `alias->( … )` selecting by an alias identifier.
    pub(crate) fn op_select_alias(&mut self, symbol: u32) -> Result<(), Fault> {
        let alias = self.symbols[symbol as usize].name.clone();
        if self.select_symbol(&alias) {
            Ok(())
        } else {
            Err(retry_error(gen::NOALIAS, dbcmd::NOALIAS, &alias).into())
        }
    }

    /// `(expr)->( … )` selecting by a value (`hb_vmPopAlias()`).
    pub(crate) fn op_select_area(&mut self, out: &mut dyn Write) -> Result<(), Fault> {
        let alias = self.stack.pop().expect("verified");
        self.select_value(alias, None, out)?;
        Ok(())
    }

    /// `hb_vmSwapAlias()`: restores the saved area under the value.
    pub(crate) fn op_swap_area(&mut self, out: &mut dyn Write) -> Result<(), Fault> {
        let value = self.stack.pop().expect("verified");
        let area = self.stack.pop().expect("verified");
        let selected = self.select_value(area, None, out);
        self.stack.push(value);
        selected.map(|_| ())
    }

    // ----- work area functions -------------------------------------------

    fn db_used(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        Ok(Value::Logical(self.current_area().is_some()))
    }

    fn db_select(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        if args.is_empty() {
            return Ok(long(i64::from(self.areas.current_number())));
        }
        let number = match string_arg(args, 0) {
            Some(alias) if valid_alias(alias) => self.areas.alias_number(alias).unwrap_or(0),
            _ => 0,
        };
        Ok(long(i64::from(number)))
    }

    fn alias_of(&mut self, number: u16) -> Value {
        match self.areas.get(number) {
            Some(area) => Value::string(area.alias.as_bytes()),
            None => Value::string(""),
        }
    }

    fn db_alias(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let number = match long_arg(args, 0) {
            0 => self.areas.current_number(),
            n if (1..=i64::from(MAX_AREA)).contains(&n) => n as u16,
            _ => return Ok(Value::string("")),
        };
        Ok(self.alias_of(number))
    }

    fn db_dbf(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let number = self.areas.current_number();
        Ok(self.alias_of(number))
    }

    fn db_select_area(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        if let Some(alias) = string_arg(args, 0) {
            let level = self.db_native.clone();
            self.select_alias_text(alias, level, out)?;
            if self.areas.current_number() == MAX_AREA {
                self.areas.select_first_free();
            }
        } else {
            let number = long_arg(args, 0);
            if number < 1 || number >= i64::from(MAX_AREA) {
                self.areas.select_first_free();
            } else {
                self.areas.select_number(number);
            }
        }
        Ok(Value::Nil)
    }

    /// The driver of a USE or `DbCreate()`: the given name in upper case
    /// or the default one.
    fn driver(&self, name: Option<&[u8]>) -> Option<&'static str> {
        match name {
            Some(name) if !name.is_empty() => Workareas::find_driver(name),
            _ => Some(self.areas.default_driver),
        }
    }

    /// `hb_rddAllocWorkAreaAlias()` for an opened table: checks and sets
    /// its alias.
    fn set_alias(
        &mut self,
        area: &mut Area,
        alias: &[u8],
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        let Some(text) = self.checked_alias(alias, out)? else {
            return Ok(false);
        };
        area.alias = text;
        Ok(true)
    }

    /// An alias in upper case for a new area of the thread; `None` after
    /// the error of a wrong one or of one in use.
    fn checked_alias(&mut self, alias: &[u8], out: &mut dyn Write) -> Result<Option<String>, Fault> {
        let text = String::from_utf8_lossy(alias.trim_ascii_end()).to_ascii_uppercase();
        let error = if !valid_alias(alias) {
            Some(dbcmd_error_ext(
                gen::BADALIAS,
                dbcmd::BADALIAS,
                &String::from_utf8_lossy(alias),
                flags::CAN_DEFAULT,
            ))
        } else if self.areas.alias_number(alias).is_some() {
            Some(dbcmd_error_ext(
                gen::DUPALIAS,
                dbcmd::DUPALIAS,
                &String::from_utf8_lossy(alias),
                flags::CAN_DEFAULT,
            ))
        } else {
            None
        };
        if let Some(error) = error {
            let level = self.db_native.clone();
            self.launch_rdd(error, level, out)?;
            return Ok(None);
        }
        Ok(Some(text))
    }

    /// `hb_rddOpenTable()` through `DbUseArea( [lNew], [cDriver], cName,
    /// [cAlias], [lShared], [lReadonly], [cCodePage] )`.
    fn db_use_area(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let name = string_arg(args, 2).map(<[u8]>::to_vec);
        let alias = string_arg(args, 3).map(<[u8]>::to_vec);
        let shared = logical_arg(args, 4).unwrap_or(!self.settings.exclusive);
        let readonly = logical_arg(args, 5).unwrap_or(false);
        let page = string_arg(args, 6).and_then(|id| codepage::find(&String::from_utf8_lossy(id)));
        if logical_arg(args, 0) == Some(true) {
            self.areas.set_current(0);
        } else {
            let current = self.areas.current_number();
            self.areas.select_number(i64::from(current));
            if !self.release_current(out)? {
                return Ok(Value::Logical(false));
            }
        }
        self.areas.net_err = false;
        let Some(driver) = self.driver(string_arg(args, 1)) else {
            return Err(dbcmd_error(gen::ARG, dbcmd::BADPARAMETER, "DBUSEAREA").into());
        };
        if self.areas.current_number() == 0 && !self.areas.select_first_free() {
            return Err(dbcmd_error(gen::ARG, dbcmd::BADPARAMETER, "DBUSEAREA").into());
        }
        let Some(name) = name else {
            return Err(dbcmd_error(gen::ARG, dbcmd::USE_BADPARAMETER, "DBUSEAREA").into());
        };
        let number = self.areas.current_number();
        let password = self.areas.take_password(driver);
        let Some((trigger, file)) = self.open_trigger(driver, number, &name, out)? else {
            return Ok(Value::Logical(false));
        };
        let params = OpenParams {
            name: &file,
            shared,
            readonly,
            codepage: page,
            runtime: self.settings.codepage,
            memo: self.areas.memo_config(
                driver,
                self.settings.memo_block_size,
                &self.settings.memo_ext,
            ),
            lock_scheme: self.open_lock_scheme(driver),
            password: password.as_deref(),
        };
        let path = full_path(&rharbour_runtime::fs::os_path(
            &rharbour_runtime::fs::with_defaults(&table_file_name(&file), self.settings.codepage),
            self.settings.codepage,
        ));
        let mut area = loop {
            let opened = if self.table_in_use(&path, !shared) {
                Err(driver_error(
                    driver,
                    gen::OPEN,
                    edbf::OPEN_DBF,
                    Some(&table_file_name(&file)),
                    32,
                    flags::CAN_RETRY | flags::CAN_DEFAULT,
                ))
            } else {
                Area::open(driver, number, String::new(), &params)
            };
            match opened {
                Ok(area) => break area,
                Err(error) => {
                    let level = self.db_native.clone();
                    match self.launch_rdd(error, level, out)? {
                        Outcome::Retry => continue,
                        _ => return Ok(Value::Logical(false)),
                    }
                }
            }
        };
        let alias = alias.unwrap_or_else(|| default_alias(&name).into_bytes());
        if !alias.is_empty() && !self.set_alias(&mut area, &alias, out)? {
            self.close_area(area, out)?;
            return Ok(Value::Logical(false));
        }
        area.trigger = trigger.name;
        area.trigger_on = trigger.on;
        self.areas.insert(area);
        self.trigger(number, event::POSTUSE, 0, None, out)?;
        if driver == "DBFCDX" && !self.open_structural(number, out)? {
            self.areas.set_current(number);
            if let Some(area) = self.areas.take_current() {
                self.close_area(area, out)?;
            }
            return Ok(Value::Logical(false));
        }
        Ok(Value::Logical(self.go_top(number, out)?))
    }

    /// The trigger of a table about to be opened, after its `PREUSE`
    /// event, and the file name, which the trigger may change; `None` when
    /// it refused the table.
    fn open_trigger(
        &mut self,
        driver: &str,
        number: u16,
        name: &[u8],
        out: &mut dyn Write,
    ) -> Result<Option<(OpeningTrigger, Vec<u8>)>, Fault> {
        let Some(slot) = DRIVERS.iter().position(|d| *d == driver) else {
            return Ok(Some((OpeningTrigger::default(), name.to_vec())));
        };
        let mut found = None;
        if let Some(pending) = self.areas.pending_trigger[slot].take() {
            found = self.trigger_name(pending.as_bytes(), out)?;
        }
        if let (None, Some(standing)) = (&found, self.areas.trigger[slot].clone()) {
            found = self.trigger_name(standing.as_bytes(), out)?;
        }
        let Some(trigger) = found else {
            return Ok(Some((OpeningTrigger::default(), name.to_vec())));
        };
        let before = self.opening.replace(OpeningTrigger { name: Some(trigger.clone()), on: true });
        let mut value = Value::string(name);
        let result = self.trigger_call(&trigger, number, event::PREUSE, 0, Some(&mut value), out);
        let opening = std::mem::replace(&mut self.opening, before).unwrap_or_default();
        let file = match &value {
            Value::String(file, _) => file.to_vec(),
            _ => name.to_vec(),
        };
        Ok(result?.then_some((opening, file)))
    }

    /// `hb_cdxOpen()`: opens the structural index of a table just opened
    /// (`SET AUTOPEN`, or the header flag with `RDDI_STRICTSTRUCT`) and
    /// selects the order of `SET AUTORDER`. `false` when it fails.
    fn open_structural(&mut self, number: u16, out: &mut dyn Write) -> Result<bool, Fault> {
        let strict = self.areas.cdx_strict_struct;
        let autopen = self.settings.autopen;
        let runtime = self.settings.codepage;
        let Some(area) = self.areas.get(number) else {
            return Ok(false);
        };
        let open = if strict { area.has_tags() } else { autopen };
        area.set_has_tags(false);
        if !open {
            return Ok(true);
        }
        let (file_name, _, _) = area.index_name(b"");
        let exists = rharbour_runtime::fs::os_path(&file_name, runtime).exists();
        if !exists && !strict {
            return Ok(true);
        }
        if self.ord_list_add(&[Value::string(file_name)], out)? != Value::Logical(true) {
            return Ok(false);
        }
        let order = self.settings.autorder;
        let count = self.areas.get(number).map_or(0, |a| a.order_count());
        if let Some(area) = self.areas.get(number) {
            area.set_order(if order > 0 && (order as usize) <= count { order as usize } else { 0 });
        }
        self.go_top(number, out)
    }

    /// `DbCreate( cFile, aStruct, [cDriver], [lKeepOpen], [cAlias], ,
    /// [cCodePage] )` (`hb_rddCreateTable()`). The previous area is
    /// selected again unless the new table stays open, also when an error
    /// block breaks out.
    fn db_create(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let previous = self.areas.current_number();
        let result = self.create_table(args, out);
        if result.is_err() {
            self.areas.select_number(i64::from(previous));
        }
        result
    }

    /// The fields of a `DbStruct()` array; `None` when an item is wrong.
    fn structure(&self, structure: rharbour_runtime::heap::ArrayRef) -> Option<Vec<FieldSpec>> {
        let mut specs = Vec::new();
        for item in self.heap.items(structure) {
            let Value::Array(desc) = item else {
                return None;
            };
            match self.heap.items(*desc) {
                [Value::String(field, _), Value::String(kind, _), len, dec, ..]
                    if len.is_numeric() && dec.is_numeric() =>
                {
                    specs.push(FieldSpec {
                        name: field.to_vec(),
                        kind: kind.to_vec(),
                        len: len.as_f64().unwrap_or(0.0) as i64,
                        dec: dec.as_f64().unwrap_or(0.0) as i64,
                    })
                }
                _ => return None,
            }
        }
        Some(specs)
    }

    fn create_table(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let bad =
            || -> Fault { dbcmd_error(gen::ARG, dbcmd::DBCMDBADPARAMETER, "DBCREATE").into() };
        let (Some(name), Some(Value::Array(structure))) = (string_arg(args, 0), args.get(1)) else {
            return Err(bad());
        };
        let name = name.to_vec();
        let specs = self.structure(*structure).ok_or_else(bad)?;
        let keep_open = logical_arg(args, 3);
        let in_current = keep_open == Some(false);
        let alias = string_arg(args, 4).map(<[u8]>::to_vec);
        let page = string_arg(args, 6).and_then(|id| codepage::find(&String::from_utf8_lossy(id)));
        let previous = self.areas.current_number();
        if in_current {
            self.areas.select_number(i64::from(previous));
            self.release_current(out)?;
        } else {
            self.areas.set_current(0);
        }
        let driver = self.driver(string_arg(args, 2));
        let selected = self.areas.current_number() != 0 || self.areas.select_first_free();
        let Some(driver) = driver.filter(|_| selected) else {
            self.areas.select_number(i64::from(previous));
            return Err(dbcmd_error(gen::ARG, dbcmd::BADPARAMETER, "DBCREATE").into());
        };
        let number = self.areas.current_number();
        let password = self.areas.take_password(driver);
        let params = OpenParams {
            name: &name,
            shared: false,
            readonly: false,
            codepage: page,
            runtime: self.settings.codepage,
            memo: self.areas.memo_config(
                driver,
                self.settings.memo_block_size,
                &self.settings.memo_ext,
            ),
            lock_scheme: self.open_lock_scheme(driver),
            password: password.as_deref(),
        };
        let path = full_path(&rharbour_runtime::fs::os_path(
            &rharbour_runtime::fs::with_defaults(
                &Vm::data_file_name(driver, &name),
                self.settings.codepage,
            ),
            self.settings.codepage,
        ));
        let text = self.text_params(args.get(5));
        let created = loop {
            let result = if self.table_in_use(&path, true) {
                Err(driver_error(
                    driver,
                    gen::CREATE,
                    edbf::CREATE_DBF,
                    Some(&Vm::data_file_name(driver, &name)),
                    32,
                    flags::CAN_RETRY | flags::CAN_DEFAULT,
                ))
            } else if is_text_driver(driver) {
                Area::text(driver, number, String::new(), &params, &specs, &text, true)
            } else {
                Area::create(driver, number, String::new(), &params, &specs, "DBCREATE")
            };
            match result {
                Ok(area) => break Some(area),
                Err(error) => {
                    let level = self.db_native.clone();
                    match self.launch_rdd(error, level, out)? {
                        Outcome::Retry => continue,
                        _ => break None,
                    }
                }
            }
        };
        let mut success = false;
        if let Some(mut area) = created {
            let named = match alias.as_deref() {
                Some(alias) if !alias.is_empty() => self.set_alias(&mut area, alias, out)?,
                _ => true,
            };
            if named {
                self.areas.insert(area);
                success = self.go_top(number, out)?;
            } else {
                self.close_area(area, out)?;
            }
        }
        if keep_open.is_none() || !success {
            self.areas.set_current(number);
            self.release_current(out)?;
            self.areas.select_number(i64::from(previous));
        }
        Ok(Value::Logical(success))
    }

    fn db_close_area(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.release_current(out)?;
        Ok(Value::Nil)
    }

    fn db_close_all(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        while let Some(number) = self.areas.next_to_close() {
            self.areas.set_current(number);
            if !self.release_current(out)? {
                // A trigger keeps this one open; the others still close.
                for other in self.areas.numbers() {
                    if other != number && self.areas.get(other).is_some() {
                        self.areas.set_current(other);
                        self.release_current(out)?;
                    }
                }
                break;
            }
        }
        self.areas.set_current(1);
        Ok(Value::Nil)
    }

    fn db_append(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.current_area() else {
            return Err(not_table("DBAPPEND"));
        };
        let unlock_all = logical_arg(args, 0).unwrap_or(true);
        self.areas.net_err = false;
        Ok(Value::Logical(
            self.append_rec(number, unlock_all, out)?.is_some(),
        ))
    }

    fn db_delete(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.current_area() else {
            return Err(not_table("DBDELETE"));
        };
        if self.trigger(number, event::DELETE, 0, None, out)? && self.prepare_hot(number, out)? {
            self.rdd(number, |a| a.set_deleted(true), out)?;
        }
        Ok(Value::Nil)
    }

    fn db_recall(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.current_area() else {
            return Err(not_table("DBRECALL"));
        };
        if self.trigger(number, event::RECALL, 0, None, out)? && self.prepare_hot(number, out)? {
            self.rdd(number, |a| a.set_deleted(false), out)?;
        }
        Ok(Value::Nil)
    }

    fn db_deleted(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let deleted = match self.current_area() {
            Some(number) => self.rdd(number, Area::deleted, out)?.unwrap_or(false),
            None => false,
        };
        Ok(Value::Logical(deleted))
    }

    fn db_goto(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.current_area() else {
            return Err(not_table("DBGOTO"));
        };
        let Some(record) = args.first() else {
            return Err(dbcmd_error(gen::ARG, dbcmd::NOVAR, "DBGOTO").into());
        };
        self.goto_id(number, record, out)?;
        Ok(Value::Nil)
    }

    fn db_go_top(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.current_area() else {
            return Err(not_table("DBGOTOP"));
        };
        self.go_top(number, out)?;
        Ok(Value::Nil)
    }

    fn db_go_bottom(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.current_area() else {
            return Err(not_table("DBGOBOTTOM"));
        };
        self.go_bottom(number, out)?;
        Ok(Value::Nil)
    }

    fn db_skip_fn(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.current_area() else {
            return Err(not_table("DBSKIP"));
        };
        let count = number_arg(args, 0).map_or(1, |n| n as i64);
        self.skip(number, count, out)?;
        Ok(Value::Nil)
    }

    fn flag(
        &mut self,
        read: fn(&Area) -> bool,
        missing: bool,
        out: &mut dyn Write,
    ) -> Result<Value, Fault> {
        self.force_current(out)?;
        Ok(Value::Logical(
            self.areas.current_ref().map_or(missing, read),
        ))
    }

    /// Moves the current area to the record a pending relation leads to.
    fn force_current(&mut self, out: &mut dyn Write) -> Result<(), Fault> {
        if let Some(number) = self.current_area() {
            self.force_relation(number, out)?;
        }
        Ok(())
    }

    fn db_bof(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.flag(|a| a.bof, true, out)
    }

    fn db_eof(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.flag(|a| a.eof, true, out)
    }

    fn db_found(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.flag(|a| a.found, false, out)
    }

    fn db_set_found(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        if let (Some(area), Some(found)) = (self.areas.current(), logical_arg(args, 0)) {
            area.found = found;
        }
        Ok(Value::Nil)
    }

    fn db_recno(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.force_current(out)?;
        Ok(long(
            self.areas
                .current_ref()
                .map_or(0, |a| i64::from(a.rec_no())),
        ))
    }

    fn db_reccount(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        Ok(long(
            self.areas.current().map_or(0, |a| i64::from(a.rec_count())),
        ))
    }

    fn db_fcount(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        Ok(long(
            self.areas
                .current_ref()
                .map_or(0, |a| a.fields().len() as i64),
        ))
    }

    /// The 0-based index of field argument `n` of the current area.
    fn field_arg(&self, args: &[Value]) -> Option<usize> {
        let index = long_arg(args, 0);
        let area = self.areas.current_ref()?;
        (index >= 1 && index as usize <= area.fields().len()).then(|| index as usize - 1)
    }

    fn db_field_name(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        Ok(match self.field_arg(args) {
            Some(index) => {
                let area = self.areas.current_ref().expect("area");
                Value::string(area.fields()[index].name.as_bytes())
            }
            None => Value::string(""),
        })
    }

    fn db_field_pos(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let index = match (self.areas.current_ref(), string_arg(args, 0)) {
            (Some(area), Some(name)) if !name.is_empty() => area.field_index(name),
            _ => 0,
        };
        Ok(long(index as i64))
    }

    fn db_field_get(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let (Some(index), Some(number)) = (self.field_arg(args), self.current_area()) else {
            return Ok(Value::Nil);
        };
        Ok(self.get_value(number, index, out)?.unwrap_or(Value::Nil))
    }

    fn db_field_put(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let (Some(index), Some(number)) = (self.field_arg(args), self.current_area()) else {
            return Ok(Value::Nil);
        };
        if is_nil(args, 1) {
            return Ok(Value::Nil);
        }
        let value = args[1].clone();
        Ok(if self.put_value(number, index, &value, out)? {
            value
        } else {
            Value::Nil
        })
    }

    fn db_field_len(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        Ok(long(match self.field_arg(args) {
            Some(index) => i64::from(self.areas.current_ref().expect("area").fields()[index].len),
            None => 0,
        }))
    }

    fn db_field_dec(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        Ok(long(match self.field_arg(args) {
            Some(index) => i64::from(self.areas.current_ref().expect("area").fields()[index].dec),
            None => 0,
        }))
    }

    fn db_field_type(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        Ok(match self.field_arg(args) {
            Some(index) => Value::string(
                self.areas.current_ref().expect("area").fields()[index]
                    .kind
                    .letter(),
            ),
            None => Value::string(""),
        })
    }

    fn db_struct(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let fields = self
            .areas
            .current_ref()
            .map(|a| a.fields().to_vec())
            .unwrap_or_default();
        let items = fields
            .iter()
            .map(|f| {
                self.heap.array(vec![
                    Value::string(f.name.as_bytes()),
                    Value::string(f.kind.letter()),
                    long(i64::from(f.len)),
                    long(i64::from(f.dec)),
                ])
            })
            .collect();
        Ok(self.heap.array(items))
    }

    /// `AFields( [aNames], [aTypes], [aLens], [aDecs] )`.
    fn db_afields(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let arrays: Vec<Option<rharbour_runtime::ArrayRef>> = (0..4)
            .map(|i| match args.get(i) {
                Some(Value::Array(a)) => Some(*a),
                _ => None,
            })
            .collect();
        let Some(area) = self.areas.current_ref() else {
            return Ok(long(0));
        };
        if arrays.iter().all(Option::is_none) {
            return Ok(long(0));
        }
        let fields = area.fields().to_vec();
        let mut count = fields.len();
        for array in arrays.iter().flatten() {
            count = count.min(self.heap.len(*array));
        }
        for (kind, array) in arrays.iter().enumerate() {
            let Some(array) = array else { continue };
            for (i, field) in fields.iter().take(count).enumerate() {
                let value = match kind {
                    0 => Value::string(field.name.as_bytes()),
                    1 => Value::string(field.kind.letter()),
                    2 => long(i64::from(field.len)),
                    _ => long(i64::from(field.dec)),
                };
                self.heap.items_mut(*array)[i] = value;
            }
        }
        Ok(long(count as i64))
    }

    fn db_header(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        Ok(long(
            self.areas
                .current_ref()
                .map_or(0, |a| i64::from(a.header_len())),
        ))
    }

    fn db_recsize(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        Ok(long(
            self.areas
                .current_ref()
                .map_or(0, |a| i64::from(a.record_len())),
        ))
    }

    fn db_lupdate(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        Ok(Value::Date(
            self.areas.current_ref().map_or(0, Area::last_update),
        ))
    }

    fn db_table_ext(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let driver = match self.areas.current_ref() {
            Some(area) => area.driver,
            None => self.areas.default_driver,
        };
        Ok(Value::string(if is_text_driver(driver) { ".txt" } else { ".dbf" }))
    }

    fn db_net_err(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let previous = self.areas.net_err;
        if let Some(value) = logical_arg(args, 0) {
            self.areas.net_err = value;
        }
        Ok(Value::Logical(previous))
    }

    fn db_commit(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.current_area() else {
            return Err(not_table("DBCOMMIT"));
        };
        self.trigger_update(number, out)?;
        self.rdd_raw(number, Area::flush, out)?;
        Ok(Value::Nil)
    }

    fn db_commit_all(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        for number in self.areas.numbers() {
            self.trigger_update(number, out)?;
            self.rdd_raw(number, Area::flush, out)?;
        }
        Ok(Value::Nil)
    }

    /// `__dbPack( [bBlock], [nEvery] )` (`hb_dbfPack()`).
    fn db_pack(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.current_area() else {
            return Err(not_table("__DBPACK"));
        };
        let block = block_arg(args, 0);
        let every = match number_arg(args, 1) {
            Some(n) if n >= 1.0 => n as u64,
            _ => 1,
        };
        let first = self.writes_first(number);
        if first {
            self.trigger_update(number, out)?;
        }
        if self.areas.get(number).is_some_and(|a| a.trigger_on && !a.readonly && !a.shared)
            && !self.trigger(number, event::PACK, 0, None, out)?
        {
            return Ok(Value::Nil);
        }
        if !first {
            self.trigger_update(number, out)?;
        }
        let Some(count) = self.rdd_settled(number, Area::pack_start, out)? else {
            return Ok(Value::Nil);
        };
        let mut written = 0;
        let mut since = 0;
        for record in 1..=count {
            if self.rdd(number, |a| a.pack_read(record), out)?.is_none() {
                return Ok(Value::Nil);
            }
            if let Some(block) = &block {
                since += 1;
                if since >= every {
                    since = 0;
                    if self.eval_in_area(number, block, out)?.is_none() {
                        return Ok(Value::Nil);
                    }
                }
            }
            match self.rdd(number, |a| a.pack_write(written), out)? {
                Some(count) => written = count,
                None => return Ok(Value::Nil),
            }
        }
        if let Some(block) = &block {
            if since > 0 && self.eval_in_area(number, block, out)?.is_none() {
                return Ok(Value::Nil);
            }
        }
        if self.rdd(number, |a| a.pack_finish(written), out)?.is_some() {
            self.rebuild_after(number, out)?;
        }
        Ok(Value::Nil)
    }

    fn db_zap(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.current_area() else {
            return Err(not_table("__DBZAP"));
        };
        if self.areas.get(number).is_some_and(|a| a.trigger_on && !a.readonly && !a.shared)
            && !self.trigger(number, event::ZAP, 0, None, out)?
        {
            return Ok(Value::Nil);
        }
        self.trigger_update(number, out)?;
        if self.rdd_settled(number, Area::zap, out)?.is_some() {
            self.rebuild_after(number, out)?;
        }
        Ok(Value::Nil)
    }

    /// `DbEval( bBlock, [bFor], [bWhile], [nNext], [nRecord], [lRest] )`
    /// (`hb_waEval()`).
    fn db_eval(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.current_area() else {
            return Err(not_table("DBEVAL"));
        };
        let bad = || -> Fault { dbcmd_error(gen::ARG, dbcmd::EVAL_BADPARAMETER, "DBEVAL").into() };
        let Some(block) = block_arg(args, 0) else {
            return Err(bad());
        };
        let for_block = block_arg(args, 1);
        let while_block = block_arg(args, 2);
        let next = number_arg(args, 3);
        let record = args.get(4).filter(|v| v.is_numeric()).cloned();
        let rest = logical_arg(args, 5);
        if (for_block.is_none() && !is_nil(args, 1))
            || (while_block.is_none() && !is_nil(args, 2))
            || (next.is_none() && !is_nil(args, 3))
            || (record.is_none() && !is_nil(args, 4))
            || (rest.is_none() && !is_nil(args, 5))
        {
            return Err(bad());
        }
        let scope = Scope {
            for_block,
            while_block,
            next: next.map(|n| n as i64),
            record,
            rest: rest == Some(true),
        };
        self.eval_scope(number, &block, &scope, out)?;
        Ok(Value::Nil)
    }

    fn eval_scope(
        &mut self,
        number: u16,
        block: &Value,
        scope: &Scope,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        let mut eval = |vm: &mut Vm, out: &mut dyn Write| -> Result<bool, Fault> {
            Ok(vm.eval_in_area(number, block, out)?.is_some())
        };
        self.scan_scope(number, scope, &mut eval, out)
    }

    /// Walks the records of a scope (`hb_waEval()`, `hb_waTrans()`) and
    /// runs `step` on each; `false` from it ends the walk as a failure.
    fn scan_scope(
        &mut self,
        number: u16,
        scope: &Scope,
        step: &mut ScopeStep,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        let mut next = 1;
        if let Some(record) = &scope.record {
            if !self.goto_id(number, record, out)? {
                return Ok(false);
            }
        } else if let Some(n) = scope.next {
            next = n;
        } else if scope.while_block.is_none() && !scope.rest && !self.go_top(number, out)? {
            return Ok(false);
        }
        if scope.next.is_some() && next <= 0 {
            return Ok(true);
        }
        loop {
            if !self.force_relation(number, out)? {
                return Ok(false);
            }
            let (_, eof) = self.area_flags(number);
            if eof {
                break;
            }
            if let Some(while_block) = &scope.while_block {
                match self.eval_in_area(number, while_block, out)? {
                    Some(result) if truth(&result) => {}
                    Some(_) => break,
                    None => return Ok(false),
                }
            }
            let take = match &scope.for_block {
                Some(for_block) => match self.eval_in_area(number, for_block, out)? {
                    Some(result) => truth(&result),
                    None => return Ok(false),
                },
                None => true,
            };
            if take && !step(self, out)? {
                return Ok(false);
            }
            if scope.record.is_some() {
                break;
            }
            if scope.next.is_some() {
                next -= 1;
                if next < 1 {
                    break;
                }
            }
            if !self.skip(number, 1, out)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// `hb_waLocate()`.
    fn locate(&mut self, number: u16, resume: bool, out: &mut dyn Write) -> Result<(), Fault> {
        let Some(area) = self.areas.get(number) else {
            return Ok(());
        };
        let scope = area.locate.clone();
        let mut next = 1;
        if resume {
            if scope.for_block.is_none() {
                return Ok(());
            }
            if !self.skip(number, 1, out)? {
                return Ok(());
            }
        } else if let Some(record) = &scope.record {
            if !self.goto_id(number, record, out)? {
                return Ok(());
            }
        } else if let Some(n) = scope.next {
            next = n;
        } else if scope.while_block.is_none() && !scope.rest && !self.go_top(number, out)? {
            return Ok(());
        }
        if let Some(area) = self.areas.get(number) {
            area.found = false;
        }
        if scope.next.is_some() && next <= 0 {
            return Ok(());
        }
        loop {
            if !self.force_relation(number, out)? {
                return Ok(());
            }
            let (_, eof) = self.area_flags(number);
            if eof {
                break;
            }
            if !resume {
                if let Some(while_block) = &scope.while_block {
                    match self.eval_in_area(number, while_block, out)? {
                        Some(result) if truth(&result) => {}
                        Some(_) => break,
                        None => return Ok(()),
                    }
                }
            }
            let found = match &scope.for_block {
                None => true,
                Some(for_block) => match self.eval_in_area(number, for_block, out)? {
                    Some(result) => truth(&result),
                    None => return Ok(()),
                },
            };
            if found {
                if let Some(area) = self.areas.get(number) {
                    area.found = true;
                }
                break;
            }
            if !resume {
                if scope.record.is_some() {
                    break;
                }
                if scope.next.is_some() {
                    next -= 1;
                    if next < 1 {
                        break;
                    }
                }
            }
            if !self.skip(number, 1, out)? {
                return Ok(());
            }
        }
        Ok(())
    }

    /// `__dbLocate( [bFor], [bWhile], [nNext], [nRecord], [lRest] )`.
    fn db_locate(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.current_area() else {
            // As in xHarbour, the subcode is the generic code here.
            return Err(dbcmd_error(gen::NOTABLE, gen::NOTABLE, "__DBLOCATE").into());
        };
        let scope = Scope {
            for_block: block_arg(args, 0),
            while_block: block_arg(args, 1),
            next: number_arg(args, 2).map(|n| n as i64),
            record: args.get(3).filter(|v| v.is_numeric()).cloned(),
            rest: logical_arg(args, 4) == Some(true),
        };
        if let Some(area) = self.areas.get(number) {
            area.locate = scope;
        }
        self.locate(number, false, out)?;
        Ok(Value::Nil)
    }

    fn db_set_locate(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        if let (Some(area), Some(block)) = (self.areas.current(), block_arg(args, 0)) {
            area.locate = Scope {
                for_block: Some(block),
                ..Scope::default()
            };
        }
        Ok(Value::Nil)
    }

    fn db_continue(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.current_area() else {
            return Err(not_table("__DBCONTINUE"));
        };
        self.locate(number, true, out)?;
        Ok(Value::Nil)
    }

    fn db_set_filter(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.force_current(out)?;
        let block = block_arg(args, 0);
        let text = string_arg(args, 1).map(<[u8]>::to_vec).unwrap_or_default();
        let Some(area) = self.areas.current() else {
            return Err(not_table("DBSETFILTER"));
        };
        area.filter = block.map(|block| (block, text));
        Ok(Value::Nil)
    }

    fn db_clear_filter(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.force_current(out)?;
        let Some(area) = self.areas.current() else {
            return Err(not_table("DBCLEARFILTER"));
        };
        area.filter = None;
        Ok(Value::Nil)
    }

    fn db_filter(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        Ok(
            match self.areas.current_ref().and_then(|a| a.filter.as_ref()) {
                Some((_, text)) => Value::string(text),
                None => Value::string(""),
            },
        )
    }

    fn db_set_default(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let previous = Value::string(self.areas.default_driver);
        if let Some(name) = string_arg(args, 0).filter(|n| !n.is_empty()) {
            match Workareas::find_driver(name) {
                Some(driver) => self.areas.default_driver = driver,
                None => {
                    let operation = self
                        .db_native
                        .as_deref()
                        .unwrap_or("RDDSETDEFAULT")
                        .to_string();
                    return Err(dbcmd_error(gen::ARG, dbcmd::BADPARAMETER, &operation).into());
                }
            }
        }
        Ok(previous)
    }

    fn db_rdd_name(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        match self.areas.current_ref() {
            Some(area) => Ok(Value::string(area.driver)),
            None => Err(not_table("RDDNAME")),
        }
    }

    fn db_rdd_list(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let names = rharbour_rdd::DRIVERS
            .iter()
            .map(|d| Value::string(*d))
            .collect();
        Ok(self.heap.array(names))
    }

    /// `RddInfo( nIndex, [xNewValue], [cDriver] )` (`HB_RDDINFO` of
    /// `source/rdd/dbcmd.c`, `hb_ntxRddInfo()`, `hb_fptRddInfo()`): the
    /// order and memo settings; other indexes return `xNewValue`.
    fn db_rdd_info(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let name = self.db_native.as_deref().unwrap_or("RDDINFO").to_string();
        let driver = match args.get(2) {
            Some(Value::String(s, _)) => Workareas::find_driver(s),
            _ => Some(self.areas.default_driver),
        };
        let index = args
            .first()
            .filter(|v| v.is_numeric())
            .and_then(Value::as_f64);
        let (Some(driver), Some(index)) = (driver, index) else {
            return Err(dbcmd_error(gen::ARG, dbcmd::EVAL_BADPARAMETER, &name).into());
        };
        let new = args.get(1).cloned().unwrap_or(Value::Nil);
        if let (RDDI_PASSWORD | RDDI_PENDINGPASSWORD, Some(slot)) = (
            index as i64,
            DRIVERS.iter().position(|d| *d == driver),
        ) {
            // `hb_dbfRddInfo()`: an empty string clears the password; the
            // pending one is taken by reading it.
            let pending = index as i64 == RDDI_PENDINGPASSWORD;
            let place = if pending {
                &mut self.areas.pending_password[slot]
            } else {
                &mut self.areas.password[slot]
            };
            let old = match &new {
                // Setting the pending one returns the value given.
                Value::String(s, _) if pending => {
                    *place = Some(s.to_vec()).filter(|s| !s.is_empty());
                    return Ok(new);
                }
                Value::String(s, _) => {
                    std::mem::replace(place, Some(s.to_vec()).filter(|s| !s.is_empty()))
                }
                _ if pending => place.take(),
                _ => place.clone(),
            };
            return Ok(match old {
                Some(s) => Value::string(&s),
                None if pending => Value::Nil,
                None => Value::string(b""),
            });
        }
        if let (RDDI_TRIGGER | RDDI_PENDINGTRIGGER, Some(slot)) = (
            index as i64,
            DRIVERS.iter().position(|d| *d == driver),
        ) {
            // Setting the pending one returns the name given, reading it
            // uses it up.
            let text = match &new {
                Value::String(s, _) => {
                    Some(Some(String::from_utf8_lossy(s).into_owned()).filter(|s| !s.is_empty()))
                }
                _ => None,
            };
            let pending = index as i64 == RDDI_PENDINGTRIGGER;
            let old = match text {
                Some(name) if pending => {
                    self.areas.pending_trigger[slot] = name;
                    return Ok(new);
                }
                Some(name) => std::mem::replace(&mut self.areas.trigger[slot], name),
                None if pending => match self.areas.pending_trigger[slot].take() {
                    Some(name) => Some(name),
                    None => return Ok(new),
                },
                None => self.areas.trigger[slot].clone(),
            };
            return Ok(Value::string(old.unwrap_or_default()));
        }
        if !is_text_driver(driver) {
            // `hb_dbfRddInfo()` and `hb_waRddInfo()`.
            let logical = match new {
                Value::Logical(b) => Some(b),
                _ => None,
            };
            match index as i64 {
                RDDI_ISDBF | RDDI_CANPUTREC | RDDI_LOCAL => return Ok(Value::Logical(true)),
                RDDI_TABLEEXT => return Ok(Value::string(".dbf")),
                RDDI_TABLETYPE => return Ok(long(1)),
                RDDI_DIRTYREAD => {
                    let slot = DRIVERS.iter().position(|d| *d == driver).unwrap_or(0);
                    let old = self.areas.dirty_read[slot];
                    self.areas.dirty_read[slot] = logical.unwrap_or(old);
                    return Ok(Value::Logical(old));
                }
                RDDI_AUTOOPEN => {
                    let old = self.settings.autopen;
                    self.settings.autopen = logical.unwrap_or(old);
                    return Ok(Value::Logical(old));
                }
                RDDI_AUTOORDER => {
                    let old = self.settings.autorder != 0;
                    if let Some(on) = logical {
                        self.settings.autorder = on.into();
                    }
                    return Ok(Value::Logical(old));
                }
                RDDI_AUTOSHARE => {
                    let old = self.settings.more.autoshare != 0;
                    if let Some(on) = logical {
                        self.settings.more.autoshare = on.into();
                    }
                    return Ok(Value::Logical(old));
                }
                RDDI_STRICTREAD | RDDI_OPTIMIZE | RDDI_FORCEOPT => {
                    let more = &mut self.settings.more;
                    let slot = match index as i64 {
                        RDDI_STRICTREAD => &mut more.strict_read,
                        RDDI_OPTIMIZE => &mut more.optimize,
                        _ => &mut more.force_opt,
                    };
                    let old = *slot;
                    *slot = logical.unwrap_or(old);
                    return Ok(Value::Logical(old));
                }
                RDDI_DELIMITER | RDDI_SEPARATOR => return Ok(Value::string("")),
                RDDI_CONNECTION => return Ok(long(0)),
                RDDI_REMOTE | RDDI_LARGEFILE | RDDI_RECORDMAP | RDDI_ENCRYPTION
                | RDDI_AUTOLOCK | RDDI_BLOB_SUPPORT => return Ok(Value::Logical(false)),
                _ => {}
            }
        }
        if index as i64 == RDDI_LOCKSCHEME {
            let old = self
                .areas
                .lock_scheme(driver, self.settings.dbf_lock_scheme);
            if let Some(scheme) = new
                .as_f64()
                .map(|n| n as i64)
                .filter(|n| lock_scheme::is_valid(*n))
            {
                let slot = DRIVERS.iter().position(|d| *d == driver).unwrap_or(0);
                self.areas.lock_scheme[slot] = scheme as u8;
            }
            return Ok(long(old));
        }
        if driver == "DBFNTX" {
            // `hb_ntxRddInfo()`.
            let flag = |slot: &mut bool| {
                let old = *slot;
                if let Value::Logical(b) = new {
                    *slot = b;
                }
                Value::Logical(old)
            };
            let ntx = &mut self.areas.ntx;
            match index as i64 {
                RDDI_ORDBAGEXT | RDDI_ORDEREXT | RDDI_ORDSTRUCTEXT => {
                    return Ok(Value::string(".ntx"))
                }
                RDDI_MULTITAG => return Ok(flag(&mut ntx.multi_tag)),
                RDDI_SORTRECNO => return Ok(flag(&mut ntx.sort_rec)),
                RDDI_STRUCTORD => return Ok(flag(&mut ntx.struct_ord)),
                RDDI_STRICTSTRUCT => return Ok(flag(&mut ntx.strict_struct)),
                RDDI_MULTIKEY => return Ok(flag(&mut ntx.multi_key)),
                _ => {}
            }
        }
        if driver == "DBFCDX" {
            // `hb_cdxRddInfo()`: the CDX orders always share a file and
            // take custom keys more than once.
            match index as i64 {
                RDDI_ORDBAGEXT | RDDI_ORDEREXT | RDDI_ORDSTRUCTEXT => {
                    return Ok(Value::string(".cdx"))
                }
                RDDI_MULTIKEY | RDDI_MULTITAG | RDDI_SORTRECNO | RDDI_STRUCTORD => {
                    return Ok(Value::Logical(true))
                }
                RDDI_STRICTSTRUCT => {
                    let old = self.areas.cdx_strict_struct;
                    if let Value::Logical(b) = new {
                        self.areas.cdx_strict_struct = b;
                    }
                    return Ok(Value::Logical(old));
                }
                _ => {}
            }
        }
        if is_text_driver(driver) {
            // `hb_delimRddInfo()`, `hb_sdfRddInfo()`.
            return Ok(match index as i64 {
                RDDI_TABLEEXT => Value::string(".txt"),
                RDDI_SETHEADER if driver == "DELIM" => {
                    let old = self.areas.delim_header;
                    match new.as_f64().map(|n| n as i64) {
                        Some(0) => self.areas.delim_header = false,
                        Some(1) => self.areas.delim_header = true,
                        _ => {}
                    }
                    long(i64::from(old))
                }
                _ => new,
            });
        }
        if driver == "DBF" {
            return Ok(new);
        }
        let config = self.areas.memo_config(
            driver,
            self.settings.memo_block_size,
            &self.settings.memo_ext,
        );
        let new_int = new.as_f64().map_or(0, |n| n as i64);
        let memo = self.areas.driver_memo(driver).expect("known driver");
        Ok(match index as i64 {
            RDDI_MEMOEXT => {
                if let Value::String(ext, _) = &new {
                    if ext.len() > 1 && ext[0] == b'.' {
                        memo.ext = ext.to_vec();
                    }
                }
                Value::string(config.rddi_ext())
            }
            RDDI_MEMOTYPE => {
                if (1..=3).contains(&new_int) {
                    memo.kind = new_int as u8;
                }
                long(i64::from(config.rddi_type()))
            }
            RDDI_MEMOBLOCKSIZE => {
                if new_int > 0
                    && (new_int <= 0x10000 || new_int & 0xFFFF == 0)
                    && new_int <= i64::from(u32::MAX)
                {
                    memo.block_size = new_int as u32;
                }
                long(i64::from(config.rddi_block_size()))
            }
            RDDI_MEMOVERSION => {
                if (1..=4).contains(&new_int) {
                    memo.version = new_int as u8;
                }
                long(i64::from(config.rddi_version()))
            }
            RDDI_MEMOGCTYPE => long(0),
            RDDI_MEMOREADLOCK => Value::Logical(false),
            RDDI_MEMOREUSE => Value::Logical(true),
            _ => new,
        })
    }

    /// `DbInfo( nIndex, [xNewValue] )` (`hb_dbfInfo()` and `hb_fptInfo()`):
    /// the memo and lock settings; other indexes return `xNewValue`.
    fn db_info(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        if self.areas.current_ref().is_none() {
            return Err(not_table("DBINFO"));
        }
        let Some(index) = args
            .first()
            .filter(|v| v.is_numeric())
            .and_then(Value::as_f64)
        else {
            return Err(dbcmd_error(gen::ARG, dbcmd::DBINFOBADPARAMETER, "DBINFO").into());
        };
        let new = args.get(1).cloned().unwrap_or(Value::Nil);
        let index = index as i64;
        if index == DBI_TRIGGER {
            return self.info_trigger(&new, out);
        }
        if index == DBI_MEMOPACK {
            let items = match &new {
                Value::Array(array) => self.heap.items(*array).to_vec(),
                _ => Vec::new(),
            };
            self.memo_pack(&items, out)?;
            return Ok(new);
        }
        let driver = self.areas.current_ref().map_or("", |a| a.driver);
        let driver_dirty =
            DRIVERS.iter().position(|d| *d == driver).is_some_and(|slot| self.areas.dirty_read[slot]);
        let rdd_id = DRIVERS.iter().position(|d| *d == driver).unwrap_or(0);
        let logical = match new {
            Value::Logical(on) => Some(on),
            _ => None,
        };
        let area = self.areas.current().expect("current area");
        match index {
            DBI_GETLOCKARRAY => {
                let items = area
                    .lock_list()
                    .iter()
                    .map(|r| long(i64::from(*r)))
                    .collect();
                return Ok(self.heap.array(items));
            }
            DBI_DIRTYREAD => {
                let old = area.dirty_read.unwrap_or(driver_dirty);
                match &new {
                    Value::Logical(on) => area.dirty_read = Some(*on),
                    Value::Nil => {}
                    _ => area.dirty_read = None,
                }
                return Ok(Value::Logical(old));
            }
            DBI_FULLPATH => return Ok(Value::string(&area.file_name)),
            DBI_ISFLOCK => return Ok(Value::Logical(area.file_locked())),
            DBI_ROLLBACK => {
                area.rollback();
                return Ok(Value::Nil);
            }
            DBI_LOCKCOUNT => return Ok(long(area.lock_list().len() as i64)),
            DBI_LOCKOFFSET => return Ok(Value::int_push(area.lock_offset() as i64)),
            DBI_CHILDCOUNT => return Ok(long(area.relations.len() as i64)),
            DBI_SCOPEDRELATION => {
                let n = new.as_f64().map_or(0, |n| n as i64);
                return Ok(Value::Logical(
                    n >= 1 && area.relations.get(n as usize - 1).is_some_and(|r| r.scoped),
                ));
            }
            DBI_SHARED => return Ok(Value::Logical(area.shared)),
            DBI_ISDBF | DBI_CANPUTREC => return Ok(Value::Logical(true)),
            DBI_GETHEADERSIZE => return Ok(long(i64::from(area.header_len()))),
            DBI_LASTUPDATE => return Ok(Value::Date(area.last_update())),
            DBI_GETRECSIZE => return Ok(long(i64::from(area.record_len()))),
            // Text files have these, tables do not.
            DBI_GETDELIMITER | DBI_SETDELIMITER | DBI_SEPARATOR => return Ok(Value::string("")),
            DBI_TABLEEXT => return Ok(Value::string(".dbf")),
            DBI_TABLETYPE => return Ok(long(area.table_type())),
            DBI_FILEHANDLE => return Ok(Value::int_put(area.file_handle())),
            DBI_MEMOHANDLE => return Ok(Value::int_put(area.memo_handle())),
            DBI_BOF => return Ok(Value::Logical(area.bof)),
            DBI_EOF => return Ok(Value::Logical(area.eof)),
            DBI_FOUND => return Ok(Value::Logical(area.found)),
            DBI_DBFILTER => {
                return Ok(Value::string(area.filter.as_ref().map_or(&b""[..], |f| &f.1)));
            }
            DBI_FCOUNT => return Ok(long(area.fields().len() as i64)),
            DBI_VALIDBUFFER => return Ok(Value::Logical(area.buffer_valid())),
            DBI_POSITIONED => return Ok(Value::Logical(area.is_positioned())),
            DBI_ALIAS => return Ok(Value::string(&area.alias)),
            // The versions of `hb_dbfInfo()`.
            DBI_DB_VERSION | DBI_RDD_VERSION => {
                return Ok(Value::string(match new.as_f64().map(|n| n as i64) {
                    Some(1) => "0.1 (DBF)".to_string(),
                    Some(2) => format!("0.1 (DBF:{})", rdd_id + 1),
                    _ => "0.1".to_string(),
                }));
            }
            DBI_CPID => {
                if let Value::String(id, _) = &new {
                    if let Some(page) = codepage::find(&String::from_utf8_lossy(id)) {
                        area.codepage = page;
                    }
                }
                return Ok(Value::string(area.codepage.id));
            }
            DBI_ISTEMPORARY => return Ok(Value::Logical(area.delete_on_close)),
            DBI_TTS_INCOMPLETE => {
                let old = area.in_transaction();
                if let Some(on) = logical {
                    area.set_transaction(on)?;
                }
                return Ok(Value::Logical(old));
            }
            DBI_RM_SUPPORTED => return Ok(Value::Logical(false)),
            DBI_ISENCRYPTED => return Ok(Value::Logical(area.is_encrypted())),
            DBI_PASSWORD => {
                // The old key as 8 raw bytes.
                let old = area.crypt_key();
                if let Value::String(s, _) = &new {
                    area.set_password(s);
                }
                return Ok(old.map_or(Value::Nil, Value::string));
            }
            DBI_ENCRYPT | DBI_DECRYPT => {
                let encrypt = index == DBI_ENCRYPT;
                let password = match &new {
                    Value::String(s, _) => Some(s.to_vec()),
                    _ => None,
                };
                area.table_crypt(password.as_deref(), encrypt)?;
                return Ok(Value::Logical(area.is_encrypted() == encrypt));
            }
            DBI_ISREADONLY => return Ok(Value::Logical(area.readonly)),
            DBI_LOCKSCHEME => {
                let old = area.lock_scheme();
                if let Some(scheme) = new
                    .as_f64()
                    .map(|n| n as i64)
                    .filter(|n| lock_scheme::is_valid(*n))
                {
                    area.set_lock_scheme(scheme as u8);
                }
                return Ok(long(i64::from(old)));
            }
            _ => {}
        }
        if !area.memo_supported() {
            return Ok(if index == DBI_MEMOTYPE { long(0) } else { new });
        }
        Ok(match index {
            DBI_MEMOEXT => Value::string(area.memo_ext()),
            DBI_MEMOBLOCKSIZE => long(i64::from(area.memo_block_size())),
            DBI_MEMOTYPE => long(i64::from(area.memo_type())),
            // A DBT file has no version.
            DBI_MEMOVERSION if area.memo_type() == 1 => long(0),
            DBI_MEMOVERSION => long(i64::from(area.memo_version())),
            _ => new,
        })
    }

    fn lock(
        &mut self,
        method: LockMethod,
        name: &str,
        out: &mut dyn Write,
    ) -> Result<Value, Fault> {
        let Some(number) = self.current_area() else {
            return Err(not_table(name));
        };
        Ok(Value::Logical(
            self.rdd(number, |a| a.lock(method), out)?.unwrap_or(false),
        ))
    }

    fn db_rlock(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let name = self.db_native.as_deref().unwrap_or("RLOCK").to_string();
        self.lock(LockMethod::Exclusive, &name, out)
    }

    fn db_dbrlock(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let method = if is_nil(args, 0) {
            LockMethod::Exclusive
        } else {
            LockMethod::Multiple(long_arg(args, 0).clamp(0, i64::from(u32::MAX)) as u32)
        };
        self.lock(method, "DBRLOCK", out)
    }

    fn db_flock(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.lock(LockMethod::File, "FLOCK", out)
    }

    fn db_unlock(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.current_area() else {
            return Err(not_table("DBUNLOCK"));
        };
        self.trigger_update(number, out)?;
        self.rdd_raw(number, |a| a.unlock(0), out)?;
        Ok(Value::Nil)
    }

    fn db_runlock(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let record = long_arg(args, 0).clamp(0, i64::from(u32::MAX)) as u32;
        let Some(number) = self.current_area() else {
            return Err(not_table("DBRUNLOCK"));
        };
        self.trigger_update(number, out)?;
        self.rdd_raw(number, |a| a.unlock(record), out)?;
        Ok(Value::Nil)
    }

    fn db_unlock_all(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        for number in self.areas.numbers() {
            self.trigger_update(number, out)?;
            self.rdd_raw(number, |a| a.unlock(0), out)?;
        }
        Ok(Value::Nil)
    }

    fn db_rlock_list(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let Some(area) = self.areas.current_ref() else {
            return Err(not_table("DBRLOCKLIST"));
        };
        let items = area
            .lock_list()
            .iter()
            .map(|r| long(i64::from(*r)))
            .collect();
        Ok(self.heap.array(items))
    }
}
