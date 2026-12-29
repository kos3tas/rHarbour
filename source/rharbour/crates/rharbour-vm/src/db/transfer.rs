//! Copying records between work areas: `COPY TO`, `APPEND FROM` (tables,
//! `SDF` and `DELIMITED` text files) and `SORT`.
//!
//! Follows `hb_rddTransRecords()` and `hb_dbTransStruct()` of
//! `source/rdd/wafunc.c`, `__dbTrans()`, `__dbApp()`, `__dbCopy()` and
//! `__dbArrange()` of `dbcmd.c`, `hb_waTrans()` and `hb_waTransRec()` of
//! `workarea.c` and `hb_dbfSort()` of `dbf1.c`. The commands that open
//! the files around it are in the PRG library (`lib/dbcmds.prg`).

use super::*;
use rharbour_rdd::{is_text_driver, text_file_name, Delimiters, Field, SortField, TextParams};

pub(crate) const TRANSFER_FUNCTIONS: &[(&str, DbFn)] = &[
    ("__DBCOPY", Vm::db_copy),
    ("__DBAPP", Vm::db_app),
    ("__DBTRANS", Vm::db_trans),
    ("__DBARRANGE", Vm::db_arrange),
    ("__DBOPENSDF", Vm::db_open_sdf),
];

/// `DBTRANSINFO`: the areas and the pairs of 0-based fields to copy.
struct Transfer {
    source: u16,
    dest: u16,
    items: Vec<(usize, usize)>,
    /// `DBTF_RECALL`: deleted records arrive as not deleted.
    recall: bool,
}

/// The scope arguments from `first` on: FOR, WHILE, NEXT, RECORD, REST;
/// values of other types count as missing.
fn scope_args(args: &[Value], first: usize) -> Scope {
    Scope {
        for_block: block_arg(args, first),
        while_block: block_arg(args, first + 1),
        next: number_arg(args, first + 2).map(|n| n as i64),
        record: args.get(first + 3).filter(|v| !matches!(v, Value::Nil)).cloned(),
        rest: logical_arg(args, first + 4) == Some(true),
    }
}

/// The structure of a table as `DbCreate()` takes it.
fn field_spec(field: &Field) -> FieldSpec {
    FieldSpec {
        name: field.name.clone().into_bytes(),
        kind: field.kind.letter().as_bytes().to_vec(),
        len: i64::from(field.len),
        dec: i64::from(field.dec),
    }
}

/// `hb_rddFieldExpIndex()`: 1-based field of `name`, `FIELD->name` or
/// `alias->name`; 0 when there is none.
fn field_exp_index(area: &Area, name: &[u8]) -> usize {
    let mut rest = name.trim_ascii();
    while let Some(at) = rest.windows(2).position(|w| w == b"->") {
        let prefix = rest[..at].trim_ascii();
        let word = |word: &[u8]| {
            prefix.len() >= 4
                && prefix.len() <= word.len()
                && word[..prefix.len()].eq_ignore_ascii_case(prefix)
        };
        if !(prefix.eq_ignore_ascii_case(area.alias.as_bytes())
            || word(b"FIELD")
            || word(b"_FIELD"))
        {
            break;
        }
        rest = rest[at + 2..].trim_ascii();
    }
    area.field_index(rest)
}

impl Vm {
    /// The parameters of a text file: the delimiter argument is a text
    /// or `{ cDelimiter, cSeparator }`.
    pub(super) fn text_params(&self, delim: Option<&Value>) -> TextParams {
        let mut delimiters = Delimiters::default();
        match delim {
            Some(Value::String(text, _)) => delimiters = Delimiters::from_text(text),
            Some(Value::Array(items)) => {
                let items = self.heap.items(*items);
                let first = |n: usize| match items.get(n) {
                    Some(Value::String(s, _)) => Some(s.first().copied().unwrap_or(0)),
                    _ => None,
                };
                if let Some(c) = first(0) {
                    delimiters.delim = c;
                }
                if let Some(c) = first(1).filter(|c| *c != 0) {
                    delimiters.separator = c;
                }
            }
            _ => {}
        }
        TextParams {
            delimiters,
            header: self.areas.delim_header,
            eof_mark: self.settings.term.eof,
        }
    }

    /// Opens a text file for reading in a new area without an alias and
    /// selects it; `None` when it failed.
    fn open_text(
        &mut self,
        driver: &'static str,
        name: &[u8],
        page: Option<&'static codepage::Codepage>,
        specs: &[FieldSpec],
        delim: Option<&Value>,
        out: &mut dyn Write,
    ) -> Result<Option<u16>, Fault> {
        if !self.areas.select_first_free() {
            return Ok(None);
        }
        let number = self.areas.current_number();
        let text = self.text_params(delim);
        let params = OpenParams {
            name,
            shared: true,
            readonly: true,
            codepage: page,
            runtime: self.settings.codepage,
            memo: Default::default(),
            lock_scheme: lock_scheme::DEFAULT,
            password: None,
        };
        loop {
            match Area::text(driver, number, String::new(), &params, specs, &text, false) {
                Ok(area) => {
                    self.areas.insert(area);
                    return Ok(self.go_top(number, out)?.then_some(number));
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

    /// The file name of a table or text file with its default extension.
    pub(super) fn data_file_name(driver: &str, name: &[u8]) -> Vec<u8> {
        if is_text_driver(driver) {
            text_file_name(name)
        } else {
            table_file_name(name)
        }
    }

    /// The names in a field list: texts or structure items.
    fn field_names(&self, list: Option<&Value>) -> Vec<Vec<u8>> {
        let Some(Value::Array(list)) = list else {
            return Vec::new();
        };
        let text = |value: Option<&Value>| match value {
            Some(Value::String(s, _)) => s.to_vec(),
            _ => Vec::new(),
        };
        self.heap
            .items(*list)
            .iter()
            .map(|item| match item {
                Value::Array(desc) => text(self.heap.items(*desc).first()),
                item => text(Some(item)),
            })
            .collect()
    }

    /// `hb_dbTransStruct()` between two open areas.
    fn match_fields(&mut self, source: u16, dest: u16, names: &[Vec<u8>]) -> Vec<(usize, usize)> {
        let source: Vec<Vec<u8>> = match self.areas.get(source) {
            Some(area) if names.is_empty() => {
                area.fields().iter().map(|f| f.name.clone().into_bytes()).collect()
            }
            Some(area) => {
                let fields: Vec<_> = names.iter().map(|n| field_exp_index(area, n)).collect();
                // The position stands for the name from here on.
                let mut items = Vec::new();
                if let Some(target) = self.areas.get(dest) {
                    for (name, from) in names.iter().zip(fields) {
                        let to = field_exp_index(target, name);
                        if from > 0 && to > 0 {
                            items.push((from - 1, to - 1));
                        }
                    }
                }
                return items;
            }
            None => return Vec::new(),
        };
        let Some(target) = self.areas.get(dest) else {
            return Vec::new();
        };
        let mut items: Vec<(usize, usize)> = Vec::new();
        for (from, name) in source.iter().enumerate() {
            let to = field_exp_index(target, name);
            if to > 0 && !items.iter().any(|(_, used)| *used == to - 1) {
                items.push((from, to - 1));
            }
        }
        items
    }

    /// The fields of the current area picked by a list, all without one.
    fn pick_fields(&mut self, number: u16, names: &[Vec<u8>]) -> (Vec<usize>, Vec<FieldSpec>) {
        let Some(area) = self.areas.get(number) else {
            return Default::default();
        };
        let picked: Vec<usize> = if names.is_empty() {
            (0..area.fields().len()).collect()
        } else {
            names
                .iter()
                .filter_map(|name| field_exp_index(area, name).checked_sub(1))
                .collect()
        };
        let specs = picked.iter().map(|n| field_spec(&area.fields()[*n])).collect();
        (picked, specs)
    }

    /// `__dbCopy( cFile, aFields, bFor, bWhile, nNext, nRecord, lRest,
    /// cDriver, nConnection, cCodePage, xDelimiter )`.
    fn db_copy(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.transfer(args, true, out)
    }

    /// `__dbApp( … )` with the arguments of `__dbCopy()`.
    fn db_app(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.transfer(args, false, out)
    }

    /// `hb_rddTransRecords()`: the other area is closed and the current
    /// one selected again whatever happens.
    fn transfer(
        &mut self,
        args: &[Value],
        export: bool,
        out: &mut dyn Write,
    ) -> Result<Value, Fault> {
        let Some(current) = self.current_area() else {
            return Err(not_table(if export { "COPY TO" } else { "APPEND FROM" }));
        };
        let operation = self.db_native.as_deref().unwrap_or("__DBCOPY").to_string();
        let mut other = None;
        let result = self.transfer_with(args, export, current, &operation, &mut other, out);
        if let Some(number) = other {
            self.areas.set_current(number);
            let closed = self.release_current(out);
            self.areas.set_current(current);
            let done = result?;
            closed?;
            return Ok(Value::Logical(done));
        }
        self.areas.set_current(current);
        Ok(Value::Logical(result?))
    }

    fn transfer_with(
        &mut self,
        args: &[Value],
        export: bool,
        current: u16,
        operation: &str,
        other: &mut Option<u16>,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        let bad = || -> Fault {
            dbcmd_error(gen::ARG, dbcmd::USE_BADPARAMETER, operation).into()
        };
        let Some(name) = string_arg(args, 0).map(<[u8]>::to_vec) else {
            return Err(bad());
        };
        let names = self.field_names(args.get(1));
        let driver = self.driver(string_arg(args, 7)).ok_or_else(bad)?;
        let page_name = args.get(9).cloned().unwrap_or(Value::Nil);
        let page = string_arg(args, 9).and_then(|id| codepage::find(&String::from_utf8_lossy(id)));
        let delim = args.get(10).cloned();
        let (source, dest, items) = if export {
            let (picked, specs) = self.pick_fields(current, &names);
            if picked.is_empty() {
                return Ok(false);
            }
            let structure = specs
                .iter()
                .map(|s| {
                    self.heap.array(vec![
                        Value::string(&s.name),
                        Value::string(&s.kind),
                        long(s.len),
                        long(s.dec),
                    ])
                })
                .collect();
            let structure = self.heap.array(structure);
            let create = [
                Value::string(name),
                structure,
                Value::string(driver),
                Value::Logical(true),
                Value::string(""),
                delim.unwrap_or(Value::Nil),
                page_name,
            ];
            if self.db_create(&create, out)? != Value::Logical(true) {
                return Ok(false);
            }
            let dest = self.areas.current_number();
            *other = Some(dest);
            let items = picked.into_iter().enumerate().map(|(to, from)| (from, to)).collect();
            (current, dest, items)
        } else if is_text_driver(driver) {
            // The file has the fields of the table.
            let (picked, specs) = self.pick_fields(current, &names);
            if picked.is_empty() {
                return Ok(false);
            }
            let opened = self.open_text(driver, &name, page, &specs, delim.as_ref(), out);
            let number = self.areas.current_number();
            if number != current && self.areas.get(number).is_some() {
                *other = Some(number);
            }
            let Some(source) = opened? else {
                return Ok(false);
            };
            (source, current, picked.into_iter().enumerate().collect())
        } else {
            let open = [
                Value::Logical(true),
                Value::string(driver),
                Value::string(name),
                Value::string(""),
                Value::Logical(true),
                Value::Logical(true),
                page_name,
            ];
            if self.db_use_area(&open, out)? != Value::Logical(true) {
                return Ok(false);
            }
            let source = self.areas.current_number();
            *other = Some(source);
            (source, current, self.match_fields(source, current, &names))
        };
        let transfer = Transfer { source, dest, items, recall: false };
        self.trans(&transfer, &scope_args(args, 2), out)
    }

    /// `hb_waTrans()`: copies the records of the scope.
    fn trans(
        &mut self,
        transfer: &Transfer,
        scope: &Scope,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        if transfer.items.is_empty() {
            return Ok(false);
        }
        self.areas.set_current(transfer.source);
        let whole = !transfer.recall
            && transfer.items.iter().enumerate().all(|(n, item)| *item == (n, n))
            && self.areas.same_records(transfer.source, transfer.dest);
        self.scan_scope(
            transfer.source,
            scope,
            &mut |vm, out| vm.trans_record(transfer, whole, out),
            out,
        )
    }

    /// `hb_waTransRec()`.
    fn trans_record(
        &mut self,
        transfer: &Transfer,
        whole: bool,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        let (source, dest) = (transfer.source, transfer.dest);
        if whole {
            let Some(record) = self.rdd(source, Area::record_bytes, out)? else {
                return Ok(false);
            };
            if self.append_rec(dest, true, out)?.is_none() {
                return Ok(false);
            }
            return self.put_whole(dest, &record, out);
        }
        let deleted = if transfer.recall {
            false
        } else {
            match self.rdd(source, Area::deleted, out)? {
                Some(deleted) => deleted,
                None => return Ok(false),
            }
        };
        if self.append_rec(dest, true, out)?.is_none() {
            return Ok(false);
        }
        for (from, to) in &transfer.items {
            let copied = match self.get_value(source, *from, out)? {
                Some(value) => self.put_value(dest, *to, &value, out)?,
                None => false,
            };
            if !copied {
                self.rdd(dest, |a| a.set_deleted(true), out)?;
                return Ok(false);
            }
        }
        if deleted {
            return Ok(self.rdd(dest, |a| a.set_deleted(true), out)?.is_some());
        }
        Ok(true)
    }

    fn put_whole(&mut self, dest: u16, record: &[u8], out: &mut dyn Write) -> Result<bool, Fault> {
        // A record just appended is hot already, `rdd()` must not take
        // its keys before the bytes are in.
        if !self.prepare_hot(dest, out)? {
            return Ok(false);
        }
        let Some(area) = self.areas.get(dest) else {
            return Ok(false);
        };
        match area.put_record(record) {
            Ok(()) => Ok(true),
            Err(error) => {
                let level = self.db_native.clone();
                self.launch_rdd(error, level, out)?;
                Ok(false)
            }
        }
    }

    /// `__dbTrans( nDestArea, aFields, bFor, bWhile, nNext, nRecord,
    /// lRest )`.
    fn db_trans(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(dest) = number_arg(args, 0) else {
            return Err(dbcmd_error(gen::ARG, dbcmd::USE_BADPARAMETER, "__DBTRANS").into());
        };
        let previous = self.areas.current_number();
        let dest = (1.0..=f64::from(MAX_AREA)).contains(&dest).then_some(dest as u16);
        let (Some(source), Some(dest)) =
            (self.current_area(), dest.filter(|n| self.areas.get(*n).is_some()))
        else {
            return Err(not_table("__DBTRANS"));
        };
        let names = self.field_names(args.get(1));
        let items = self.match_fields(source, dest, &names);
        let transfer = Transfer { source, dest, items, recall: false };
        let result = self.trans(&transfer, &scope_args(args, 2), out);
        self.areas.set_current(previous);
        Ok(Value::Logical(result?))
    }

    /// `__dbArrange( nDestArea, aStruct, bFor, bWhile, nNext, nRecord,
    /// lRest, aSortFields )`: sort fields are `name[/A][/D][/C]`. Records
    /// with equal keys keep their order.
    fn db_arrange(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let (Some(source), Some(Value::Array(_))) = (self.current_area(), args.get(1)) else {
            return Ok(Value::Nil);
        };
        let dest = long_arg(args, 0).clamp(0, i64::from(MAX_AREA)) as u16;
        let names = self.field_names(args.get(1));
        let sort_names = self.field_names(args.get(7));
        let (picked, _) = self.pick_fields(source, &names);
        if picked.is_empty() || self.areas.get(dest).is_none() {
            return Ok(Value::Nil);
        }
        let mut keys = Vec::new();
        if let Some(area) = self.areas.get(source) {
            for text in sort_names {
                let text = text.to_ascii_uppercase();
                let mut parts = text.splitn(2, |c| *c == b'/');
                let field = field_exp_index(area, parts.next().unwrap_or_default());
                let switches = parts.next().unwrap_or_default();
                let at = |c: u8| switches.iter().position(|s| *s == c);
                if field > 0 {
                    keys.push(SortField {
                        field: field - 1,
                        descending: at(b'D') > at(b'A'),
                        ignore_case: at(b'C').is_some(),
                    });
                }
            }
        }
        let scope = scope_args(args, 2);
        let items: Vec<_> = picked.into_iter().map(|n| (n, n)).collect();
        let transfer = Transfer { source, dest, items, recall: true };
        if keys.is_empty() {
            let result = self.trans(&transfer, &scope, out);
            self.areas.set_current(source);
            result?;
            return Ok(Value::Nil);
        }
        let runtime = self.settings.codepage;
        let mut records: Vec<(Vec<u8>, u32)> = Vec::new();
        let done = self.scan_scope(
            source,
            &scope,
            &mut |vm, out| {
                let record = vm.rdd(
                    source,
                    |a| {
                        let mut record = a.record_bytes()?;
                        let page = a.codepage;
                        a.translate_record(&mut record, page, runtime);
                        record[0] = b' ';
                        Ok((record, a.rec_no()))
                    },
                    out,
                )?;
                records.extend(record);
                Ok(true)
            },
            out,
        )?;
        let Some(area) = self.areas.get(source).filter(|_| done) else {
            return Ok(Value::Nil);
        };
        records.sort_by(|a, b| area.compare_records(&a.0, &b.0, &keys));
        // Memo fields hold numbers of blocks in the memo file, such
        // records are copied by fields.
        let by_fields = area.has_memo();
        for (mut record, number) in records {
            let copied = if by_fields {
                self.goto_rec(source, number, out)?.is_some()
                    && self.trans_record(&transfer, false, out)?
            } else {
                let page = self.areas.get(dest).map_or(runtime, |a| a.codepage);
                if let Some(area) = self.areas.get(source) {
                    area.translate_record(&mut record, runtime, page);
                }
                self.append_rec(dest, true, out)?.is_some()
                    && self.put_whole(dest, &record, out)?
            };
            if !copied {
                break;
            }
        }
        if by_fields && scope.record.is_none() && scope.next.is_none() && scope.while_block.is_none()
        {
            // The scan ended at the end of file.
            self.goto_rec(source, 0, out)?;
        }
        Ok(Value::Nil)
    }

    /// `__dbOpenSDF( cFile, aStruct, cDriver, lNewArea, cAlias,
    /// xDelimiter, cCodePage )`: opens a text file as a table that is
    /// read forward.
    fn db_open_sdf(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let bad =
            || -> Fault { dbcmd_error(gen::ARG, dbcmd::DBCMDBADPARAMETER, "__DBOPENSDF").into() };
        let (Some(name), Some(Value::Array(structure))) = (string_arg(args, 0), args.get(1)) else {
            return Err(bad());
        };
        let name = name.to_vec();
        let specs = self.structure(*structure).ok_or_else(bad)?;
        let driver = self
            .driver(string_arg(args, 2))
            .filter(|d| is_text_driver(d))
            .ok_or_else(bad)?;
        let page = string_arg(args, 6).and_then(|id| codepage::find(&String::from_utf8_lossy(id)));
        let previous = self.areas.current_number();
        if logical_arg(args, 3) != Some(true) {
            self.release_current(out)?;
        }
        let Some(number) = self.open_text(driver, &name, page, &specs, args.get(5), out)? else {
            self.areas.set_current(previous);
            return Ok(Value::Logical(false));
        };
        let alias = string_arg(args, 4)
            .map_or_else(|| default_alias(&name).into_bytes(), <[u8]>::to_vec);
        if !alias.is_empty() {
            let Some(mut area) = self.areas.take_current() else {
                return Ok(Value::Logical(false));
            };
            if !self.set_alias(&mut area, &alias, out)? {
                self.close_area(area, out)?;
                self.areas.set_current(previous);
                return Ok(Value::Logical(false));
            }
            self.areas.insert(area);
        }
        self.areas.set_current(number);
        Ok(Value::Logical(true))
    }
}
