//! The order positions of DBFCDX that apply the record filter
//! (`hb_cdxDBOIKeyCount()`, `hb_cdxDBOIKeyNo()`, `hb_cdxDBOIKeyGoto()`
//! and `hb_cdxCheckRecordFilter()` in `source/rdd/dbfcdx/dbfcdx1.c`).
//! DBFNTX counts the keys without looking at the filter; DBFCDX counts
//! only the records that pass it when the work area has a filter.

use super::*;

impl Vm {
    /// The filter block of a DBFCDX work area; positions and counts of
    /// its orders then look at each record (`fCheckFilter`).
    pub(super) fn cdx_filter(&mut self, number: u16) -> Option<Value> {
        self.areas
            .get(number)
            .filter(|a| a.is_cdx())
            .and_then(|a| a.filter.as_ref().map(|(block, _)| block.clone()))
    }

    /// `hb_cdxCheckRecordFilter()`: goes to `rec` and tells whether SET
    /// DELETED and the filter let it through. `None` when the area went
    /// away or an error was raised.
    fn cdx_record_passes(
        &mut self,
        number: u16,
        rec: u32,
        block: &Value,
        out: &mut dyn Write,
    ) -> Result<Option<bool>, Fault> {
        let at = self.areas.get(number).map(|a| a.rec_no());
        if at != Some(rec) && self.goto_rec(number, rec, out)?.is_none() {
            return Ok(None);
        }
        if self.settings.deleted {
            match self.rdd(number, Area::deleted, out)? {
                Some(true) => return Ok(Some(false)),
                Some(false) => {}
                None => return Ok(None),
            }
        }
        Ok(self
            .eval_in_area(number, block, out)?
            .map(|result| result != Value::Logical(false)))
    }

    /// `hb_cdxDBOIKeyCount()` with a filter: the keys of order `n` in its
    /// scope whose records pass the filter.
    pub(super) fn cdx_key_count(
        &mut self,
        number: u16,
        n: usize,
        block: &Value,
        out: &mut dyn Write,
    ) -> Result<Option<u32>, Fault> {
        let Some(saved) = self.areas.get(number).map(|a| a.rec_no()) else {
            return Ok(None);
        };
        let mut count = 0;
        let mut next = self.rdd(number, |a| a.order_walk_top(n), out)?.flatten();
        while let Some(rec) = next {
            match self.cdx_record_passes(number, rec, block, out)? {
                Some(true) => count += 1,
                Some(false) => {}
                None => return Ok(None),
            }
            next = self
                .rdd(number, |a| a.order_walk_step(n, true, None), out)?
                .flatten()
                .map(|(rec, _)| rec);
        }
        self.goto_rec(number, saved, out)?;
        Ok(Some(count))
    }

    /// `hb_cdxDBOIKeyNo()` with a filter: the place of the current record
    /// among the keys whose records pass the filter; 0 when the record is
    /// not in the order, out of the scope or filtered out.
    pub(super) fn cdx_key_no(
        &mut self,
        number: u16,
        n: usize,
        block: &Value,
        out: &mut dyn Write,
    ) -> Result<Option<u32>, Fault> {
        let Some(area) = self.areas.get(number) else {
            return Ok(None);
        };
        if !area.positioned() {
            return Ok(Some(0));
        }
        let saved = area.rec_no();
        let Some(start) = self.rdd(number, |a| a.order_walk_start(n), out)? else {
            return Ok(None);
        };
        let in_scope = match &start {
            Some(key) => self
                .areas
                .get(number)
                .is_some_and(|a| a.order_key_in_scope(n, key)),
            None => false,
        };
        if !in_scope {
            return Ok(Some(0));
        }
        match self.cdx_record_passes(number, saved, block, out)? {
            Some(true) => {}
            Some(false) => return Ok(Some(0)),
            None => return Ok(None),
        }
        let mut count = 0;
        let mut next = Some(saved);
        while let Some(rec) = next {
            match self.cdx_record_passes(number, rec, block, out)? {
                Some(true) => count += 1,
                Some(false) => {}
                None => return Ok(None),
            }
            next = self
                .rdd(number, |a| a.order_walk_step(n, false, None), out)?
                .flatten()
                .map(|(rec, _)| rec);
        }
        self.goto_rec(number, saved, out)?;
        Ok(Some(count))
    }

    /// `hb_cdxDBOIKeyGoto()`: key number `key_no` of order `n` counted in
    /// its scope (with `filter` only the records that pass it); the work
    /// area goes there without skipping filtered records, to EOF past the
    /// last key or for 0.
    pub(super) fn cdx_key_goto(
        &mut self,
        number: u16,
        n: usize,
        key_no: u32,
        filter: Option<&Value>,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        if key_no == 0 {
            return Ok(self.goto_rec(number, 0, out)?.is_some());
        }
        if !self.refresh_scope(number, n, out)? {
            return Ok(false);
        }
        let rec = match filter {
            None => {
                let Some(rec) = self.rdd(number, |a| a.order_key_goto(n, key_no), out)? else {
                    return Ok(false);
                };
                rec
            }
            Some(block) => {
                let mut left = key_no;
                let mut found = 0;
                let mut next = self.rdd(number, |a| a.order_walk_top(n), out)?.flatten();
                while let Some(rec) = next {
                    match self.cdx_record_passes(number, rec, block, out)? {
                        Some(true) => {
                            left -= 1;
                            if left == 0 {
                                found = rec;
                                break;
                            }
                        }
                        Some(false) => {}
                        None => return Ok(false),
                    }
                    next = self
                        .rdd(number, |a| a.order_walk_step(n, true, None), out)?
                        .flatten()
                        .map(|(rec, _)| rec);
                }
                found
            }
        };
        Ok(self.goto_rec(number, rec, out)?.is_some())
    }

    /// `hb_cdxDBOIKeyCount()` and `hb_cdxDBOIKeyGoto()` without an order
    /// but with a filter: the records that pass it in natural order.
    pub(super) fn cdx_natural_count(
        &mut self,
        number: u16,
        out: &mut dyn Write,
    ) -> Result<Option<u32>, Fault> {
        let Some(saved) = self.areas.get(number).map(|a| a.rec_no()) else {
            return Ok(None);
        };
        let mut count = 0;
        if self.go_top(number, out)? {
            while self.areas.get(number).is_some_and(|a| !a.eof) {
                count += 1;
                if !self.skip(number, 1, out)? {
                    break;
                }
            }
            self.goto_rec(number, saved, out)?;
        }
        Ok(Some(count))
    }

    /// `hb_cdxDBOIKeyNo()` without an order but with a filter: the place
    /// of the current record among the records that pass it.
    pub(super) fn cdx_natural_no(
        &mut self,
        number: u16,
        out: &mut dyn Write,
    ) -> Result<Option<u32>, Fault> {
        let Some(block) = self.cdx_filter(number) else {
            return Ok(Some(0));
        };
        let Some(saved) = self.areas.get(number).map(|a| a.rec_no()) else {
            return Ok(None);
        };
        let mut count = 0;
        match self.cdx_record_passes(number, saved, &block, out)? {
            Some(true) => {}
            Some(false) => return Ok(Some(0)),
            None => return Ok(None),
        }
        loop {
            count += 1;
            if !self.skip(number, -1, out)? || !self.areas.get(number).is_some_and(|a| !a.bof) {
                break;
            }
        }
        self.goto_rec(number, saved, out)?;
        Ok(Some(count))
    }
}
