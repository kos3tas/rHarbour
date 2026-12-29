//! Functions of Clipper 5.3 for fields and records, functions over tables
//! that need not be open, and the triggers of SIx Driver.
//!
//! Follows `source/rdd/dbcmd53.c`, `HB_DBDROP()` and friends of `dbcmd.c`
//! and `hb_dbfDrop()`, `hb_dbfTriggerDo()` of `dbf1.c`; `hb_dbPack()` and
//! `hb_dbZap()` follow Harbour.

use super::*;
use rharbour_runtime::fs as rfs;
use std::path::Path;

pub(crate) const DETAIL_FUNCTIONS: &[(&str, DbFn)] = &[
    ("DBFIELDINFO", Vm::db_field_info),
    ("DBFIELDINF", Vm::db_field_info),
    ("DBRECORDINFO", Vm::db_record_info),
    ("DBRECORDIN", Vm::db_record_info),
    ("DBFILEGET", Vm::db_file_get),
    ("DBFILEPUT", Vm::db_file_put),
    ("RDDREGISTER", Vm::rdd_register),
    ("RDDREGISTE", Vm::rdd_register),
    ("HB_DBEXISTS", Vm::table_exists),
    ("DBEXISTS", Vm::table_exists),
    ("HB_DBDROP", Vm::table_drop),
    ("DBDROP", Vm::table_drop),
    ("HB_DBRENAME", Vm::table_rename),
    ("DBRENAME", Vm::table_rename),
    ("HB_DBCREATETEMP", Vm::table_create_temp),
    ("HB_RDDGETTEMPALIAS", Vm::temp_alias),
    ("HB_DBGETFILTER", Vm::filter_block),
    ("SX_SETTRIGGER", Vm::six_set_trigger),
    ("SX_SETTRIG", Vm::six_set_trigger),
    ("SX_MEMOPACK", Vm::six_memo_pack),
];

const DBS_NAME: i64 = 1;
const DBS_TYPE: i64 = 2;
const DBS_LEN: i64 = 3;
const DBS_DEC: i64 = 4;
const DBS_FLAG: i64 = 5;
const DBS_STEP: i64 = 6;
const DBS_BLOB_GET: i64 = 201;
const DBS_BLOB_LEN: i64 = 202;
const DBS_BLOB_OFFSET: i64 = 203;
const DBS_BLOB_POINTER: i64 = 204;
const DBS_BLOB_TYPE: i64 = 205;

const DBRI_DELETED: i64 = 1;
const DBRI_LOCKED: i64 = 2;
const DBRI_RECSIZE: i64 = 3;
const DBRI_RECNO: i64 = 4;
const DBRI_UPDATED: i64 = 5;
const DBRI_ENCRYPTED: i64 = 6;
const DBRI_RAWRECORD: i64 = 7;
const DBRI_RAWMEMOS: i64 = 8;
const DBRI_RAWDATA: i64 = 9;
const DBRI_DBASELOCK: i64 = 10;

const FILEGET_APPEND: i64 = 1;

/// Events of the triggers (`EVENT_*` of `hbsxdef.ch`).
pub(crate) mod event {
    pub const PREUSE: i64 = 1;
    pub const POSTUSE: i64 = 2;
    pub const UPDATE: i64 = 3;
    pub const APPEND: i64 = 4;
    pub const DELETE: i64 = 5;
    pub const RECALL: i64 = 6;
    pub const PACK: i64 = 7;
    pub const ZAP: i64 = 8;
    pub const PUT: i64 = 9;
    pub const GET: i64 = 10;
    pub const PRECLOSE: i64 = 11;
    pub const POSTCLOSE: i64 = 12;
}

const TRIGGER_ENABLE: i64 = 1;
const TRIGGER_DISABLE: i64 = 2;
const TRIGGER_REMOVE: i64 = 3;
const TRIGGER_INSTALL: i64 = 4;
const TRIGGER_PENDING: i64 = 5;

/// The trigger of a table that is just being opened: its area does not
/// exist yet while `PREUSE` runs.
#[derive(Clone, Debug, Default)]
pub(crate) struct OpeningTrigger {
    pub name: Option<String>,
    pub on: bool,
}

/// A file name in pieces: directory, name and extension.
fn pieces(name: &[u8]) -> (&[u8], &[u8], Option<&[u8]>) {
    let is_sep = |c: &u8| *c == b'/' || (cfg!(windows) && (*c == b'\\' || *c == b':'));
    let start = name.iter().rposition(is_sep).map_or(0, |p| p + 1);
    let (dir, file) = name.split_at(start);
    match file.iter().rposition(|c| *c == b'.') {
        Some(dot) if dot > 0 => (dir, &file[..dot], Some(&file[dot..])),
        _ => (dir, file, None),
    }
}

impl Vm {
    // ----- fields and records ---------------------------------------------

    /// `DbFieldInfo( nInfo, nField, [xNew] )`.
    fn db_field_info(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let name = self.db_native.as_deref().unwrap_or("DBFIELDINFO").to_string();
        let Some(number) = self.current_area() else {
            return Err(not_table(&name));
        };
        let kind = args.first().filter(|v| v.is_numeric()).and_then(Value::as_f64);
        let (Some(kind), Some(index)) = (kind, self.field_number(args.get(1))) else {
            return Err(dbcmd_error(gen::ARG, dbcmd::DBCMDBADPARAMETER, &name).into());
        };
        let new = args.get(2).cloned().unwrap_or(Value::Nil);
        let area = self.areas.current().expect("current area");
        let field = &area.fields()[index];
        let blob = area.in_memo_file(index);
        Ok(match kind as i64 {
            DBS_NAME => Value::string(field.name.as_bytes()),
            DBS_TYPE => Value::string(field.kind.letter()),
            DBS_LEN => long(i64::from(field.len)),
            DBS_DEC => long(i64::from(field.dec)),
            // Flags and the step of a counter are not kept for a field.
            DBS_FLAG | DBS_STEP => long(0),
            DBS_BLOB_GET if blob => {
                let range = match &new {
                    Value::Array(array) => {
                        let items = self.heap.items(*array);
                        let at = |i: usize| items.get(i).and_then(Value::as_f64).map_or(0, |n| n.max(0.0) as usize);
                        (at(0).max(1) - 1, at(1))
                    }
                    _ => (0, 0),
                };
                match self.get_value(number, index, out)? {
                    Some(Value::String(text, _)) => {
                        let start = range.0.min(text.len());
                        let end = if range.1 == 0 { text.len() } else { (start + range.1).min(text.len()) };
                        Value::memo(&text[start..end])
                    }
                    Some(value) => value,
                    None => new,
                }
            }
            DBS_BLOB_LEN if blob => self
                .rdd(number, |a| a.memo_bytes(index), out)?
                .map_or(new, |n| long(i64::from(n))),
            DBS_BLOB_OFFSET if blob => self
                .rdd(number, |a| a.memo_offset(index), out)?
                .map_or(new, |n| Value::int_put(n as i64)),
            DBS_BLOB_POINTER if blob => self
                .rdd(number, |a| a.memo_pointer(index), out)?
                .map_or(new, |n| long(i64::from(n))),
            DBS_BLOB_TYPE if blob => self
                .rdd(number, |a| a.memo_letter(index), out)?
                .map_or(new, Value::string),
            _ => new,
        })
    }

    /// The 0-based field a number names.
    fn field_number(&self, arg: Option<&Value>) -> Option<usize> {
        let count = self.areas.current_ref()?.fields().len();
        let number = arg.filter(|v| v.is_numeric())?.as_f64()?;
        (number >= 1.0 && number < count as f64 + 1.0).then(|| number as usize - 1)
    }

    /// The 0-based field a name or a number names.
    fn field_any(&self, arg: Option<&Value>) -> Option<usize> {
        match arg {
            Some(Value::String(name, _)) => {
                self.areas.current_ref()?.field_index(name).checked_sub(1)
            }
            arg => self.field_number(arg),
        }
    }

    /// `DbRecordInfo( nInfo, [nRecord], [xNew] )`: what needs the bytes of
    /// another record goes there and back.
    fn db_record_info(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let name = self.db_native.as_deref().unwrap_or("DBRECORDINFO").to_string();
        let Some(number) = self.current_area() else {
            return Err(not_table(&name));
        };
        let Some(kind) = args.first().filter(|v| v.is_numeric()).and_then(Value::as_f64) else {
            return Err(dbcmd_error(gen::ARG, dbcmd::INFOBADPARAMETER, &name).into());
        };
        let kind = kind as i64;
        let new = args.get(2).cloned().unwrap_or(Value::Nil);
        if !self.force_relation(number, out)? {
            return Ok(new);
        }
        let current = self.areas.current_ref().map_or(0, Area::rec_no);
        let record = match number_arg(args, 1) {
            Some(n) if n >= 1.0 => n.min(f64::from(u32::MAX)) as u32,
            _ => current,
        };
        let moves = matches!(
            kind,
            DBRI_DELETED | DBRI_ENCRYPTED | DBRI_RAWRECORD | DBRI_RAWMEMOS | DBRI_RAWDATA
        ) && record != current;
        if moves && self.goto_rec(number, record, out)?.is_none() {
            return Ok(new);
        }
        let result = self.record_info(number, kind, record, out)?.unwrap_or(new);
        if moves {
            self.goto_rec(number, current, out)?;
        }
        Ok(result)
    }

    fn record_info(
        &mut self,
        number: u16,
        kind: i64,
        record: u32,
        out: &mut dyn Write,
    ) -> Result<Option<Value>, Fault> {
        let Some(area) = self.areas.get(number) else {
            return Ok(None);
        };
        Ok(match kind {
            DBRI_DELETED => self.rdd(number, Area::deleted, out)?.map(Value::Logical),
            DBRI_LOCKED => Some(Value::Logical(area.record_locked(record))),
            DBRI_RECSIZE => Some(long(i64::from(area.record_len()))),
            DBRI_RECNO => Some(Value::int_put(i64::from(record))),
            DBRI_UPDATED => Some(Value::Logical(area.record_changed(record))),
            DBRI_ENCRYPTED => self.rdd(number, Area::record_encrypted, out)?.map(Value::Logical),
            DBRI_RAWRECORD => self.rdd(number, Area::record_bytes, out)?.map(Value::string),
            DBRI_RAWMEMOS | DBRI_RAWDATA => {
                let memos: Vec<usize> =
                    (0..area.fields().len()).filter(|i| area.fields()[*i].kind.is_memo()).collect();
                let Some(mut bytes) = self.rdd(number, Area::record_bytes, out)? else {
                    return Ok(None);
                };
                if kind == DBRI_RAWMEMOS {
                    bytes.clear();
                }
                for index in memos {
                    if let Some(Value::String(text, _)) = self.get_value(number, index, out)? {
                        bytes.extend_from_slice(&text);
                    }
                }
                Some(Value::string(bytes))
            }
            // The dBase IV lock data, not kept.
            DBRI_DBASELOCK => None,
            _ => {
                let error = area.error(gen::UNSUPPORTED, 0, None, 0, 0);
                self.area_error(error, out)?;
                None
            }
        })
    }

    /// Runs an operation whose failure the error block may default; `true`
    /// when it was done.
    fn file_transfer(
        &mut self,
        number: u16,
        mut op: impl FnMut(&mut Area) -> Result<bool, RtError>,
        out: &mut dyn Write,
    ) -> Result<Value, Fault> {
        if !self.prepare_hot(number, out)? {
            return Ok(Value::Logical(false));
        }
        let Some(area) = self.areas.get(number) else {
            return Ok(Value::Logical(false));
        };
        match op(area) {
            Ok(done) => Ok(Value::Logical(done)),
            Err(error) => {
                let level = self.db_native.clone();
                self.launch_rdd(error, level, out)?;
                Ok(Value::Logical(false))
            }
        }
    }

    /// `DbFileGet( cField|nField, cFile, nMode )`.
    fn db_file_get(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.current_area() else {
            return Err(not_table("DBFILEGET"));
        };
        let mode = args.get(2).filter(|v| v.is_numeric()).and_then(Value::as_f64);
        let file = string_arg(args, 1).filter(|s| !s.is_empty()).map(<[u8]>::to_vec);
        let (Some(index), Some(mode), Some(file)) = (self.field_any(args.first()), mode, file) else {
            return Err(dbcmd_error(gen::ARG, dbcmd::DBFILEGETBADPARAMETER, "DBFILEGET").into());
        };
        let runtime = self.settings.codepage;
        let append = mode as i64 == FILEGET_APPEND;
        if !self.force_relation(number, out)? {
            return Ok(Value::Logical(false));
        }
        let Some(area) = self.areas.get(number) else {
            return Ok(Value::Logical(false));
        };
        match area.field_to_file(index, &file, append, runtime) {
            Ok(()) => Ok(Value::Logical(true)),
            Err(error) => {
                let level = self.db_native.clone();
                self.launch_rdd(error, level, out)?;
                Ok(Value::Logical(false))
            }
        }
    }

    /// `DbFilePut( cField|nField, cFile, [nMode] )`; no driver of xHarbour
    /// uses the mode.
    fn db_file_put(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.current_area() else {
            return Err(not_table("DBFILEPUT"));
        };
        let file = string_arg(args, 1).filter(|s| !s.is_empty()).map(<[u8]>::to_vec);
        let (Some(index), Some(file)) = (self.field_any(args.first()), file) else {
            return Err(dbcmd_error(gen::ARG, dbcmd::DBFILEPUTBADPARAMETER, "DBFILEPUT").into());
        };
        let runtime = self.settings.codepage;
        self.file_transfer(number, |a| a.field_from_file(index, &file, runtime), out)
    }

    /// `RddRegister( cDriver, [nType] )`: every driver of rHarbour is
    /// always there; another name is an error, xHarbour ends the program.
    fn rdd_register(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        match string_arg(args, 0) {
            Some(name) if !name.is_empty() && Workareas::find_driver(name).is_none() => {
                Err(dbcmd_error(gen::ARG, dbcmd::BADPARAMETER, "RDDREGISTER").into())
            }
            _ => Ok(Value::Nil),
        }
    }

    // ----- tables that are not open ---------------------------------------

    /// `RddInfo()` of an extension of a driver, empty when it has none.
    fn driver_ext(&mut self, driver: &str, info: i64, out: &mut dyn Write) -> Result<Vec<u8>, Fault> {
        let args = [long(info), Value::Nil, Value::string(driver)];
        Ok(match self.db_rdd_info(&args, out)? {
            Value::String(ext, _) => ext.to_vec(),
            _ => Vec::new(),
        })
    }

    /// The driver and the file name of `( cTable, [cIndex], .., cDriver )`:
    /// the default extension is added; `true` for a table.
    fn named_table(
        &mut self,
        args: &[Value],
        index: Option<&[u8]>,
        driver_at: usize,
        out: &mut dyn Write,
    ) -> Result<(&'static str, Vec<u8>, bool), Fault> {
        let name = self.db_native.as_deref().unwrap_or("HB_DBEXISTS").to_string();
        let driver = match args.get(driver_at) {
            Some(Value::String(s, _)) => Workareas::find_driver(s),
            _ => Some(self.areas.default_driver),
        };
        let (Some(driver), Some(table)) = (driver, string_arg(args, 0)) else {
            return Err(dbcmd_error(gen::ARG, dbcmd::EVAL_BADPARAMETER, &name).into());
        };
        let (file, is_table) = match index {
            Some(index) if !index.is_empty() => (index.to_vec(), false),
            _ => (table.to_vec(), true),
        };
        let file = self.with_ext(driver, file, is_table, out)?;
        Ok((driver, file, is_table))
    }

    fn with_ext(
        &mut self,
        driver: &'static str,
        mut file: Vec<u8>,
        is_table: bool,
        out: &mut dyn Write,
    ) -> Result<Vec<u8>, Fault> {
        if !file.is_empty() && pieces(&file).2.is_none() && (!is_table || self.settings.more.def_extensions) {
            let info = if is_table { RDDI_TABLEEXT } else { RDDI_ORDBAGEXT };
            file.extend(self.driver_ext(driver, info, out)?);
        }
        Ok(file)
    }

    /// `hb_dbExists( cTable, [cIndex], [cDriver] )`.
    fn table_exists(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let index = string_arg(args, 1).map(<[u8]>::to_vec);
        let (_, file, _) = self.named_table(args, index.as_deref(), 2, out)?;
        let found = rfs::find_on_path(&file, self.settings.codepage).is_some();
        Ok(Value::Logical(!file.is_empty() && found))
    }

    /// The memo file and the structural index next to a table.
    fn companions(&mut self, driver: &str, out: &mut dyn Write) -> Result<Vec<Vec<u8>>, Fault> {
        let mut exts = Vec::new();
        for info in [RDDI_MEMOEXT, RDDI_ORDSTRUCTEXT] {
            let ext = self.driver_ext(driver, info, out)?;
            if !ext.is_empty() {
                exts.push(ext);
            }
        }
        Ok(exts)
    }

    /// `hb_dbDrop( cTable, [cIndex], [cDriver] )`: with a table goes its
    /// memo file and structural index.
    fn table_drop(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let index = string_arg(args, 1).map(<[u8]>::to_vec);
        let (driver, file, is_table) = self.named_table(args, index.as_deref(), 2, out)?;
        let page = self.settings.codepage;
        let Some(found) = rfs::find_on_path(&file, page).filter(|_| !file.is_empty()) else {
            return Ok(Value::Logical(false));
        };
        if let Err(error) = std::fs::remove_file(rfs::os_path(&found, page)) {
            self.files.error = rfs::dos_error(&error);
            return Ok(Value::Logical(false));
        }
        self.files.error = 0;
        if is_table {
            let (dir, stem, _) = pieces(&found);
            for ext in self.companions(driver, out)? {
                let _ = std::fs::remove_file(rfs::os_path(&[dir, stem, &ext].concat(), page));
            }
        }
        Ok(Value::Logical(true))
    }

    /// `hb_dbRename( cTable, [cIndex], cNewName, [cDriver] )`; with two
    /// names the second is the new one.
    fn table_rename(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let second = string_arg(args, 1).map(<[u8]>::to_vec);
        let (index, new) = match string_arg(args, 2) {
            Some(new) => (second, Some(new.to_vec())),
            None => (None, second),
        };
        let Some(new) = new else {
            let name = self.db_native.as_deref().unwrap_or("HB_DBRENAME").to_string();
            return Err(dbcmd_error(gen::ARG, dbcmd::EVAL_BADPARAMETER, &name).into());
        };
        let (driver, file, is_table) = self.named_table(args, index.as_deref(), 3, out)?;
        let page = self.settings.codepage;
        let found = rfs::find_on_path(&file, page).filter(|_| !file.is_empty() && !new.is_empty());
        let Some(found) = found else {
            return Ok(Value::Logical(false));
        };
        let new = self.with_ext(driver, new, is_table, out)?;
        let (dir, stem, _) = pieces(&found);
        let (new_dir, new_stem, new_ext) = pieces(&new);
        let new_dir = if new_dir.is_empty() { dir } else { new_dir };
        let target = [new_dir, new_stem, new_ext.unwrap_or_default()].concat();
        // Unlike std::fs::rename() on Unix, Clipper never replaces a file.
        let rename = |from: &[u8], to: &[u8]| -> std::io::Result<()> {
            let (from, to) = (rfs::os_path(from, page), rfs::os_path(to, page));
            if Path::new(&to).exists() {
                return Err(std::io::ErrorKind::AlreadyExists.into());
            }
            std::fs::rename(from, to)
        };
        if let Err(error) = rename(&found, &target) {
            self.files.error = rfs::dos_error(&error);
            return Ok(Value::Logical(false));
        }
        self.files.error = 0;
        if is_table {
            for ext in self.companions(driver, out)? {
                let _ = rename(&[dir, stem, &ext].concat(), &[new_dir, new_stem, &ext].concat());
            }
        }
        Ok(Value::Logical(true))
    }

    /// hb_dbCreateTemp( cAlias, aStruct, [cDriver], [cCodePage] ): creates
    /// and opens a table in the temporary directory; its files disappear
    /// when it is closed.
    fn table_create_temp(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let (Some(alias @ Value::String(..)), Some(fields @ Value::Array(_))) = (args.first(), args.get(1)) else {
            return Err(dbcmd_error(gen::ARG, dbcmd::DBCMDBADPARAMETER, "HB_DBCREATETEMP").into());
        };
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Nil);
        let folder = std::env::temp_dir();
        let name = (0u32..)
            .map(|n| folder.join(format!("rhb{:x}_{n}.dbf", std::process::id())))
            .find(|path| !path.exists())
            .unwrap_or_default();
        let name = codepage::from_utf8(self.settings.codepage, name.to_string_lossy().as_bytes());
        let call = [
            Value::string(name),
            fields.clone(),
            arg(2),
            Value::Logical(true),
            alias.clone(),
            Value::Nil,
            arg(3),
        ];
        let created = self.db_create(&call, out)?;
        if matches!(created, Value::Logical(true)) {
            if let Some(area) = self.areas.current() {
                area.delete_on_close = true;
            }
        }
        Ok(created)
    }

    /// hb_rddGetTempAlias(): an alias that no table uses.
    fn temp_alias(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let free = (1..1000)
            .map(|n| format!("__HBTMP{n:03}"))
            .find(|alias| self.areas.alias_number(alias.as_bytes()).is_none());
        Ok(free.map_or(Value::Nil, Value::string))
    }

    /// hb_dbGetFilter(): the block of SET FILTER.
    fn filter_block(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let filter = self.areas.current_ref().and_then(|area| area.filter.as_ref());
        Ok(filter.map_or(Value::Nil, |(block, _)| block.clone()))
    }

    // ----- triggers and memo files of SIx Driver ----------------------------

    /// `hb_dbfTriggerDo()`: calls the trigger function of an area with the
    /// event, the area, the field and, by reference, a value. `true` when
    /// there is none or it returned `.T.`.
    pub(super) fn trigger(
        &mut self,
        number: u16,
        what: i64,
        field: usize,
        value: Option<&mut Value>,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        let name = match self.areas.get(number) {
            Some(area) if area.trigger_on => area.trigger.clone(),
            _ => None,
        };
        match name {
            Some(name) => self.trigger_call(&name, number, what, field, value, out),
            None => Ok(true),
        }
    }

    pub(super) fn trigger_call(
        &mut self,
        name: &str,
        number: u16,
        what: i64,
        field: usize,
        value: Option<&mut Value>,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        let mut args = vec![long(what), long(i64::from(number)), long(field as i64)];
        let cell = value.as_ref().map(|v| self.heap.new_cell((**v).clone()));
        args.extend(cell.map(Value::Ref));
        // A trigger may be called in the middle of a function of its own
        // name level; the functions it calls set theirs.
        let native = self.db_native.take();
        let result = self.call_named(name, &args, out);
        self.db_native = native;
        let result = result?;
        if let (Some(cell), Some(value)) = (cell, value) {
            *value = self.heap.cell(cell).clone();
        }
        Ok(truth(&result))
    }

    /// Drivers with indexes write the record before the events `PACK` and
    /// `PRECLOSE`.
    pub(super) fn writes_first(&mut self, number: u16) -> bool {
        self.areas.get(number).is_some_and(|a| matches!(a.driver, "DBFNTX" | "DBFCDX"))
    }

    /// The `UPDATE` event: a changed record is about to be written.
    pub(super) fn trigger_update(&mut self, number: u16, out: &mut dyn Write) -> Result<(), Fault> {
        let pending = match self.areas.get(number) {
            Some(area) if area.trigger_on && area.record_changed(area.rec_no()) => area.pending.take(),
            _ => return Ok(()),
        };
        self.trigger(number, event::UPDATE, 0, None, out)?;
        if let (Some(area), Some(pending)) = (self.areas.get(number), pending) {
            area.pending = Some(pending);
        }
        Ok(())
    }

    /// `hb_dbfTriggerSet()`: the function has to exist.
    pub(super) fn trigger_name(&mut self, name: &[u8], out: &mut dyn Write) -> Result<Option<String>, Fault> {
        if name.is_empty() || !truth(&self.is_function(&[Value::string(name)], out)?) {
            return Ok(None);
        }
        Ok(Some(String::from_utf8_lossy(name).to_ascii_uppercase()))
    }

    /// `DbInfo( DBI_TRIGGER, [cName|lOn] )`: the name before, or the state
    /// for a logical.
    pub(super) fn info_trigger(&mut self, new: &Value, out: &mut dyn Write) -> Result<Value, Fault> {
        let number = self.current_area();
        let (old, on) = match (number.and_then(|n| self.areas.get(n)), &self.opening) {
            (Some(area), _) => (area.trigger.clone(), area.trigger_on),
            (None, Some(opening)) => (opening.name.clone(), opening.on),
            _ => (None, false),
        };
        let (name, on) = match new {
            Value::Logical(on) => (old.clone(), *on && old.is_some()),
            Value::String(name, _) => {
                let name = self.trigger_name(name, out)?;
                let on = name.is_some();
                (name, on)
            }
            _ => (old.clone(), on),
        };
        match (number.and_then(|n| self.areas.get(n)), &mut self.opening) {
            (Some(area), _) => {
                area.trigger = name;
                area.trigger_on = on;
            }
            (None, Some(opening)) => *opening = OpeningTrigger { name, on },
            _ => {}
        }
        Ok(match new {
            Value::Logical(_) => Value::Logical(on),
            _ => Value::string(old.unwrap_or_default()),
        })
    }

    /// `Sx_SetTrigger( nAction, [cName], [cDriver] )`: returns the name of
    /// the trigger before.
    fn six_set_trigger(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let name = args.get(1).filter(|v| matches!(v, Value::String(..))).cloned();
        let action = args.first().filter(|v| v.is_numeric()).map_or(0, |_| long_arg(args, 0));
        if action == TRIGGER_PENDING {
            if let Some(name) = name {
                let driver = args.get(2).cloned().unwrap_or(Value::Nil);
                self.db_rdd_info(&[long(RDDI_PENDINGTRIGGER), name, driver], out)?;
            }
            return Ok(Value::string(""));
        }
        if self.current_area().is_none() && self.opening.is_none() {
            return Ok(Value::string(""));
        }
        let old = self.info_trigger(&Value::Nil, out)?;
        match (action, name) {
            (TRIGGER_ENABLE, _) => self.info_trigger(&Value::Logical(true), out)?,
            (TRIGGER_DISABLE, _) => self.info_trigger(&Value::Logical(false), out)?,
            (TRIGGER_REMOVE, _) => self.info_trigger(&Value::string(""), out)?,
            (TRIGGER_INSTALL, Some(name)) => self.info_trigger(&name, out)?,
            _ => Value::Nil,
        };
        Ok(old)
    }

    /// `Sx_MemoPack( [nBlockSize], [bBlock], [nStep] )`.
    fn six_memo_pack(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        Ok(Value::Logical(self.memo_pack(args, out)?))
    }

    /// `DbInfo( DBI_MEMOPACK, { [nBlockSize], [bBlock], [nStep] } )`
    /// (`hb_fptDoPack()`): the block runs before the first record, for
    /// every `nStep`-th one and after the last.
    pub(super) fn memo_pack(&mut self, args: &[Value], out: &mut dyn Write) -> Result<bool, Fault> {
        let Some(number) = self.current_area() else {
            return Ok(false);
        };
        if !self.areas.current_ref().is_some_and(Area::memo_supported) {
            return Ok(false);
        }
        self.trigger_update(number, out)?;
        let size = long_arg(args, 0).clamp(0, 0xFFFF) as u32;
        let block = block_arg(args, 1);
        let every = long_arg(args, 2);
        let Some(count) = self.rdd_settled(number, |a| a.memo_pack_start(size), out)? else {
            return Ok(false);
        };
        let Some(count) = count else {
            return Ok(true);
        };
        if let Some(block) = &block {
            self.goto_rec(number, 0, out)?;
            if let Some(area) = self.areas.get(number) {
                area.eof = false;
            }
            if self.eval_in_area(number, block, out)?.is_none() {
                return Ok(false);
            }
        }
        let mut left = every;
        for record in 1..=count {
            if self.goto_rec(number, record, out)?.is_none() {
                return Ok(false);
            }
            if let Some(block) = &block {
                left -= 1;
                if left <= 0 {
                    left = every;
                    if self.eval_in_area(number, block, out)?.is_none() {
                        return Ok(false);
                    }
                }
            }
            if self.rdd_raw(number, Area::memo_pack_record, out)?.is_none() {
                return Ok(false);
            }
        }
        if let Some(block) = &block {
            self.goto_rec(number, 0, out)?;
            if let Some(area) = self.areas.get(number) {
                area.bof = false;
            }
            if self.eval_in_area(number, block, out)?.is_none() {
                return Ok(false);
            }
        }
        Ok(self.rdd_raw(number, Area::memo_pack_finish, out)?.is_some())
    }
}
