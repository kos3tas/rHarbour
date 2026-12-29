//! Relations between work areas (`SET RELATION`).
//!
//! Follows xHarbour's `source/rdd/workarea.c` (`hb_waSetRel()`,
//! `hb_waClearRel()`, `hb_waRelEval()`), `dbf1.c` (`hb_dbfChildSync()`,
//! `hb_dbfForceRel()`, `hb_dbfChildEnd()`) and `wafunc.c`
//! (`hb_rddCloseAllParentRelations()`).
//!
//! A move in a table does not move its children: it leaves the relation
//! pending in each of them. The expression is evaluated, and the child
//! moved, when something asks for the child's record.

use super::*;
use rharbour_rdd::tagtree::TagTree;
use rharbour_rdd::Relation;

pub(crate) const RELATION_FUNCTIONS: &[(&str, DbFn)] = &[
    ("DBSETRELATION", Vm::db_set_relation),
    ("__DBSETRELATION", Vm::db_set_relation),
    ("DBCLEARRELATION", Vm::db_clear_relation),
    ("__DBCLEARRELATION", Vm::db_clear_relation),
    ("DBRELATION", Vm::db_relation),
    ("DBRSELECT", Vm::db_rselect),
];

impl Vm {
    /// `SELF_FORCEREL()` when a relation is pending: moves area `number`
    /// to the record its parent asks for. `false` when that failed.
    pub(super) fn force_relation(
        &mut self,
        number: u16,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        let Some(area) = self.areas.get(number) else {
            return Ok(false);
        };
        let Some((parent, id)) = area.pending.take() else {
            return Ok(true);
        };
        // `hb_waRelEval()`: the position of the parent may wait for its
        // own parent.
        if !self.force_relation(parent, out)? {
            return Ok(false);
        }
        let Some((block, scoped, eof)) = self.areas.get(parent).and_then(|p| {
            let relation = p.relations.iter().find(|r| r.id == id)?;
            Some((relation.block.clone(), relation.scoped, p.eof))
        }) else {
            return Ok(true);
        };
        if eof {
            return Ok(self.goto_rec(number, 0, out)?.is_some());
        }
        let Some(value) = self.eval_in_area(parent, &block, out)? else {
            return Ok(false);
        };
        let Some(area) = self.areas.get(number) else {
            return Ok(false);
        };
        match area.cur_order() {
            Some(n) => {
                if scoped {
                    self.set_scope(number, n, 0, value.clone(), out)?;
                    self.set_scope(number, n, 1, value.clone(), out)?;
                }
                Ok(self.seek(number, &value, false, false, out)?.is_some())
            }
            // Without an order the value is a record number; any other
            // value moves to the end of file, as `SELF_GOTO()` does.
            None => {
                let record = value.as_f64().map_or(0, |n| {
                    if (1.0..=f64::from(u32::MAX)).contains(&n) {
                        n as u32
                    } else {
                        0
                    }
                });
                Ok(self.goto_rec(number, record, out)?.is_some())
            }
        }
    }

    /// Before a move to a given place: a pending relation no longer
    /// matters, only one that sets the scope still has to run.
    pub(super) fn settle_relation(
        &mut self,
        number: u16,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        let Some(area) = self.areas.get(number) else {
            return Ok(false);
        };
        let Some(pending) = area.pending else {
            return Ok(true);
        };
        if self.relation_scoped(pending) {
            return self.force_relation(number, out);
        }
        if let Some(area) = self.areas.get(number) {
            area.pending = None;
        }
        Ok(true)
    }

    /// Runs a pending relation that sets the scope, as reading or setting
    /// a scope does.
    pub(super) fn force_scoped(
        &mut self,
        number: u16,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        match self.areas.get(number).and_then(|a| a.pending) {
            Some(pending) if self.relation_scoped(pending) => self.force_relation(number, out),
            _ => Ok(true),
        }
    }

    fn relation_scoped(&mut self, (parent, id): (u16, u64)) -> bool {
        self.areas
            .get(parent)
            .is_some_and(|p| p.relations.iter().any(|r| r.id == id && r.scoped))
    }

    /// `SELF_SYNCCHILDREN()` after area `number` moved: leaves its
    /// relations pending in the children and in their children. A relation
    /// that closes a circle does not move its child; xHarbour recurses
    /// without end there.
    pub(super) fn sync_children(
        &mut self,
        number: u16,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        let relations: Vec<(u16, u64)> = self.areas.get(number).map_or_else(Vec::new, |a| {
            a.relations
                .iter()
                .filter(|r| !r.circular)
                .map(|r| (r.child, r.id))
                .collect()
        });
        for (child, id) in relations {
            if !self.sync_child(child, (number, id), out)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// `hb_dbfChildSync()`.
    fn sync_child(
        &mut self,
        child: u16,
        relation: (u16, u64),
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        self.trigger_update(child, out)?;
        if self.rdd_raw(child, Area::go_cold, out)?.is_none() {
            return Ok(false);
        }
        match self.areas.get(child) {
            Some(area) => area.pending = Some(relation),
            None => return Ok(false),
        }
        self.sync_children(child, out)
    }

    /// `SELF_CLEARREL()`: ends every relation of area `number`.
    pub(super) fn clear_relations(
        &mut self,
        number: u16,
        out: &mut dyn Write,
    ) -> Result<(), Fault> {
        while let Some((child, id, scoped)) = self
            .areas
            .get(number)
            .and_then(|a| a.relations.first())
            .map(|r| (r.child, r.id, r.scoped))
        {
            self.end_child(child, (number, id), scoped, out)?;
            if let Some(area) = self.areas.get(number) {
                area.relations.retain(|r| r.id != id);
            }
        }
        self.areas.mark_circles(0);
        Ok(())
    }

    /// `hb_dbfChildEnd()`: the child takes the place the relation asks
    /// for and loses the scope it set.
    fn end_child(
        &mut self,
        child: u16,
        relation: (u16, u64),
        scoped: bool,
        out: &mut dyn Write,
    ) -> Result<(), Fault> {
        if self.areas.get(child).and_then(|a| a.pending) == Some(relation) {
            self.force_relation(child, out)?;
        }
        if scoped {
            if let Some(area) = self.areas.get(child) {
                if let Some(n) = area.cur_order() {
                    area.order_index(n).clear_scope(0);
                    area.order_index(n).clear_scope(1);
                }
            }
        }
        Ok(())
    }

    /// The part of `hb_waClose()` before an area goes away: its filter
    /// and its relations in both directions end.
    pub(super) fn detach_area(&mut self, number: u16, out: &mut dyn Write) -> Result<(), Fault> {
        let Some(area) = self.areas.get(number) else {
            return Ok(());
        };
        area.pending = None;
        self.prepare_cold(number, out)?;
        if let Some(area) = self.areas.get(number) {
            area.filter = None;
        }
        self.clear_relations(number, out)?;
        for parent in self.areas.numbers() {
            while let Some((id, scoped)) = self.areas.get(parent).and_then(|a| {
                let relation = a.relations.iter().find(|r| r.child == number)?;
                Some((relation.id, relation.scoped))
            }) {
                self.end_child(number, (parent, id), scoped, out)?;
                if let Some(area) = self.areas.get(parent) {
                    area.relations.retain(|r| r.id != id);
                }
            }
        }
        self.areas.mark_circles(0);
        Ok(())
    }

    // ----- functions ------------------------------------------------------------------------

    /// `dbSetRelation( xArea, bRelation, [cRelation], [lScoped] )`.
    fn db_set_relation(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(number) = self.current_area() else {
            return Err(not_table("DBSETRELATION"));
        };
        let named = match args.first() {
            Some(Value::String(..)) => true,
            Some(v) if v.is_numeric() => false,
            _ => return Err(bad_relation()),
        };
        if args.len() < 2 || (!is_nil(args, 3) && logical_arg(args, 3).is_none()) {
            return Err(bad_relation());
        }
        let child = if named {
            let level = self.db_native.clone();
            let selected = self.select_alias_text(string_arg(args, 0).unwrap_or(b""), level, out);
            let child = self.areas.current_number();
            self.areas.set_current(number);
            selected?;
            child
        } else {
            long_arg(args, 0) as u16
        };
        if self.areas.get(child).is_none() {
            return Err(RtError::base(gen::NOALIAS, dbcmd::NOALIAS, "", &[]).into());
        }
        let id = self.areas.new_relation_id();
        let relation = Relation {
            id,
            child,
            block: block_arg(args, 1).unwrap_or(Value::Nil),
            text: string_arg(args, 2).map(<[u8]>::to_vec),
            scoped: logical_arg(args, 3) == Some(true),
            circular: false,
        };
        if let Some(area) = self.areas.get(number) {
            area.relations.push(relation);
        }
        if !self.areas.mark_circles(id) {
            self.sync_child(child, (number, id), out)?;
        }
        Ok(Value::Nil)
    }

    fn db_clear_relation(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        if let Some(number) = self.current_area() {
            self.clear_relations(number, out)?;
        }
        Ok(Value::Nil)
    }

    /// `dbRelation( [nRelation] )`: the text of the expression, NIL when
    /// the relation was set without one.
    fn db_relation(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let n = long_arg(args, 0) as u16;
        let relation = self
            .areas
            .current_ref()
            .and_then(|a| a.relations.get(usize::from(n.max(1)) - 1));
        Ok(match relation {
            Some(relation) => relation.text.as_ref().map_or(Value::Nil, Value::string),
            None => Value::string(""),
        })
    }

    /// `dbRSelect( nRelation )`: the number of the child's area.
    fn db_rselect(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let n = long_arg(args, 0) as u16;
        let relation = self
            .areas
            .current_ref()
            .and_then(|a| a.relations.get(usize::from(n).checked_sub(1)?));
        Ok(long(relation.map_or(0, |r| i64::from(r.child))))
    }
}

fn bad_relation() -> Fault {
    dbcmd_error(gen::ARG, dbcmd::REL_BADPARAMETER, "DBSETRELATION").into()
}
