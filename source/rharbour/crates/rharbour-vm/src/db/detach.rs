//! Work areas that go from one thread to another: `hb_dbDetach()` and
//! `hb_dbRequest()` (behaviour of `src/rdd/dbdetach.c` and `wacore.c` of
//! Harbour).

use super::*;
use std::time::{Duration, Instant};

pub(crate) const DETACH_FUNCTIONS: &[(&str, DbFn)] = &[
    ("HB_DBDETACH", Vm::db_detach),
    ("HB_DBREQUEST", Vm::db_request),
    ("HB_DBDETACHEDLIST", Vm::db_detached_list),
];

/// A work area that belongs to no thread.
pub(crate) struct Detached {
    area: Area,
    cargo: Value,
}

impl Detached {
    pub(crate) fn values(&self, values: &mut Vec<Value>) {
        values.push(self.cargo.clone());
        rharbour_rdd::area_values(&self.area, values);
    }
}

impl Vm {
    /// Whether a table is open so that it cannot be opened now, in any
    /// thread.
    pub(super) fn table_in_use(&self, path: &std::path::Path, exclusive: bool) -> bool {
        let detached = self.threads.detached.iter().map(|d| &d.area);
        self.areas.in_use(path, exclusive)
            || self.threads.other_areas().any(|areas| areas.in_use(path, exclusive))
            || detached.into_iter().any(|a| a.path == path && (exclusive || !a.shared))
    }

    /// hb_dbDetach( [nWorkArea | cAlias], [xCargo] ): takes a work area
    /// away from the thread; another one gets it by hb_dbRequest(). Its
    /// record locks stay, its relations end.
    fn db_detach(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let number = match args.first() {
            None | Some(Value::Nil) => self.areas.current_number(),
            Some(Value::String(alias, _)) => self.areas.alias_number(alias).unwrap_or(0),
            Some(value) if value.is_numeric() => long_arg(args, 0).clamp(0, 65535) as u16,
            _ => return Err(dbcmd_error(gen::ARG, dbcmd::BADPARAMETER, "HB_DBDETACH").into()),
        };
        if self.areas.get(number).is_none() {
            return Err(not_table("HB_DBDETACH"));
        }
        let filter = self.areas.get(number).and_then(|a| a.filter.clone());
        self.detach_area(number, out)?;
        let Some(mut area) = self.areas.take(number) else {
            return Ok(Value::Logical(false));
        };
        area.filter = filter;
        let cargo = args.get(1).cloned().unwrap_or(Value::Nil);
        self.threads.detached.push(Detached { area, cargo });
        self.threads.wake_watchers();
        Ok(Value::Logical(true))
    }

    /// hb_dbRequest( [cAlias], [lNewArea], [@xCargo], [nTimeOut | lWait] ):
    /// opens a detached work area, the first one or the one with the
    /// alias, instead of the current one or in a new one. Waits for it at
    /// most `nTimeOut` seconds, or for ever with .T.
    fn db_request(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        if !is_nil(args, 0) && string_arg(args, 0).is_none() {
            return Err(dbcmd_error(gen::ARG, dbcmd::BADPARAMETER, "HB_DBREQUEST").into());
        }
        self.set_ref_arg(2, Value::Nil);
        let until = match args.get(3) {
            Some(Value::Logical(true)) => None,
            Some(value) => {
                let seconds = value.as_f64().filter(|s| *s > 0.0).unwrap_or(0.0);
                Some(Instant::now() + Duration::from_secs_f64(seconds.min(1e9)))
            }
            None => Some(Instant::now()),
        };
        if logical_arg(args, 1) == Some(true) {
            if !self.areas.select_first_free() {
                return Err(dbcmd_error(gen::ARG, dbcmd::BADPARAMETER, "HB_DBREQUEST").into());
            }
        } else if !self.release_current(out)? {
            return Ok(Value::Logical(false));
        }
        let mut wanted = None;
        if let Some(alias) = string_arg(args, 0) {
            let Some(name) = self.checked_alias(alias, out)? else {
                return Ok(Value::Logical(false));
            };
            wanted = Some(name);
        }
        loop {
            let found = self.threads.detached.iter().position(|d| {
                // An alias that is in use in this thread cannot come back.
                match &wanted {
                    Some(name) => d.area.alias == *name,
                    None => self.areas.find_alias(d.area.alias.as_bytes()) == 0,
                }
            });
            if let Some(at) = found {
                let Detached { mut area, cargo } = self.threads.detached.remove(at);
                if self.areas.current_number() == 0 {
                    self.areas.select_first_free();
                }
                area.number = self.areas.current_number();
                self.areas.insert(area);
                self.set_ref_arg(2, cargo);
                return Ok(Value::Logical(true));
            }
            let expired = until.is_some_and(|end| Instant::now() >= end);
            if expired || !self.watch(until, out) {
                return Ok(Value::Logical(false));
            }
        }
    }

    /// hb_dbDetachedList(): the aliases of the detached work areas.
    fn db_detached_list(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let names = self.threads.detached.iter().map(|d| Value::string(&d.area.alias)).collect();
        Ok(self.heap.array(names))
    }

    /// Closes the detached areas nobody asked for at the end of the
    /// program.
    pub(crate) fn close_detached(&mut self) {
        for detached in self.threads.detached.drain(..) {
            let _ = detached.area.close();
        }
    }
}
