//! Orders (indexes) of a work area: the DBFNTX parts of
//! `source/rdd/dbfntx/dbfntx1.c` above the index file itself — the list
//! of open index files (bags) with their orders (tags), moving in an
//! order, SEEK, scopes and the upkeep of keys when records change.
//!
//! The driver has no virtual machine, so the caller evaluates key and FOR
//! expressions and hands the results over before the operations that
//! need them: [`Area::wants_hot_keys`], [`Area::wants_cold_keys`] and
//! [`Area::wants_cur_key`] say when. Operations that apply the record
//! filter between their steps (`hb_ntxOrdSkipWild()` and friends) are
//! split into parts the caller runs in turn.
//!
//! Orders are counted from 0 over all bags in their order (the order
//! numbers of `hb_ntxFindTagNum()` minus one).

use super::*;
use crate::bag::Bag;
use crate::ntx::{self, NtxError, Tag, TagState};
use crate::tagtree::TagTree;

/// Key and FOR result of the current record for each order, `None` for
/// orders that are not maintained.
pub type KeyVals = Vec<Option<(Vec<u8>, bool)>>;

/// `DBORDERCONDINFO`: the conditions of `OrdCondSet()` for the next new
/// order.
#[derive(Clone, Debug, Default)]
pub struct OrdCond {
    pub for_text: Option<Vec<u8>>,
    pub for_block: Option<Value>,
    pub all: bool,
    pub while_block: Option<Value>,
    pub eval_block: Option<Value>,
    pub step: i64,
    pub start_rec: Option<Value>,
    pub next: i64,
    pub record: Option<Value>,
    pub rest: bool,
    pub descending: bool,
    pub additive: bool,
    pub use_current: bool,
    pub custom: bool,
    pub temporary: bool,
    pub use_filter: bool,
    pub exclusive: bool,
}

impl OrdCond {
    /// The values it holds, roots for the garbage collector.
    pub fn values(&self) -> impl Iterator<Item = &Value> {
        [
            &self.for_block,
            &self.while_block,
            &self.eval_block,
            &self.start_rec,
            &self.record,
        ]
        .into_iter()
        .flatten()
    }
}

/// What the first part of a SEEK found (`hb_ntxSeek()`).
#[derive(Clone, Copy, Debug)]
pub struct SeekState {
    /// The record of an equal key, 0 when none.
    pub rec: u32,
    /// The work area went to EOF.
    pub eof: bool,
}

/// A new order for [`Area::create_order`] (`DBORDERCREATEINFO` with the
/// expressions already compiled and tested).
pub struct NewOrder<'a> {
    /// The bag (file) name; empty for none.
    pub bag: &'a [u8],
    /// The order (tag) name; empty for none.
    pub tag: &'a [u8],
    pub key_expr: &'a [u8],
    pub for_expr: Option<&'a [u8]>,
    pub key_block: Value,
    pub for_block: Option<Value>,
    /// Type, length and decimals of the key.
    pub key: (u8, u16, u16),
    pub ascend: bool,
    pub unique: bool,
    pub custom: bool,
    pub temporary: bool,
    pub exclusive: bool,
    /// `RDDI_MULTITAG`: a named order joins the other orders of its bag.
    pub multi_tag: bool,
    /// `RDDI_SORTRECNO`.
    pub sort_rec: bool,
    /// `RDDI_MULTIKEY`.
    pub multi_key: bool,
    /// `SET AUTOPEN`: a new structural index marks the table header.
    pub autopen: bool,
}

/// How `hb_ntxOrdSetRelKeyPos()` goes on after finding the place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelMove {
    /// The scope is empty: go to EOF.
    Eof,
    /// Go to `rec` (0 for none) and on through the filter; `top` when the
    /// place is the top of the scope.
    Forward { rec: u32, top: bool },
    /// Go to the bottom of the scope and back through the filter.
    Backward,
}

/// What `hb_ntxOrdSkipUnique()` found.
#[derive(Clone, Copy, Debug)]
pub struct UniqueMove {
    pub rec: u32,
    pub eof: bool,
    /// The walk left the order.
    pub out: bool,
}

impl Area {
    /// The error of an index operation (`hb_ntxErrorRT()`).
    pub fn index_error(&self, file: &[u8], error: NtxError) -> RtError {
        let (gen_code, sub_code, os) = match error {
            NtxError::Corrupt => (gen::CORRUPTION, edbf::CORRUPT, 0),
            NtxError::Read(os) => (gen::READ, edbf::READ, os),
            NtxError::Write(os) => (gen::WRITE, edbf::WRITE, os),
            NtxError::Lock => (gen::LOCK, edbf::LOCK, 0),
        };
        self.error(gen_code, sub_code, Some(file), os, 0)
    }

    fn bag_error(&self, b: usize, error: NtxError) -> RtError {
        self.index_error(self.bags[b].file_name(), error)
    }

    /// Whether the record pointer is on a record (`fPositioned`).
    pub fn positioned(&self) -> bool {
        self.positioned
    }

    /// Whether the driver keeps orders (DBFNTX; DBFCDX arrives later).
    pub fn has_order_support(&self) -> bool {
        self.driver == "DBFNTX" || self.driver == "DBFCDX"
    }

    /// Whether the orders are CDX tags (`DBFCDX`).
    pub fn is_cdx(&self) -> bool {
        self.driver == "DBFCDX"
    }

    /// The extension of index files of the driver (`DBOI_BAGEXT`).
    pub fn bag_ext(&self) -> &'static [u8] {
        if self.is_cdx() {
            b".cdx"
        } else {
            b".ntx"
        }
    }

    /// The table has a structural index (`fHasTags`).
    pub fn has_tags(&self) -> bool {
        self.has_tags
    }

    pub fn set_has_tags(&mut self, v: bool) {
        self.has_tags = v;
    }

    // ----- the list of orders --------------------------------------------------------

    /// The open index files (`lpIndexes`).
    pub fn bags(&self) -> &[Bag] {
        &self.bags
    }

    pub fn bags_mut(&mut self) -> &mut [Bag] {
        &mut self.bags
    }

    /// The number of open orders.
    pub fn order_count(&self) -> usize {
        self.bags.iter().map(Bag::tag_count).sum()
    }

    /// Bag and tag of order `n`.
    pub fn order_at(&self, n: usize) -> Option<(usize, usize)> {
        let mut n = n;
        for (b, bag) in self.bags.iter().enumerate() {
            if n < bag.tag_count() {
                return Some((b, n));
            }
            n -= bag.tag_count();
        }
        None
    }

    /// The number of tag `t` of bag `b` (`hb_ntxFindTagNum()` minus one).
    pub fn order_of(&self, b: usize, t: usize) -> usize {
        self.bags[..b]
            .iter()
            .map(Bag::tag_count)
            .sum::<usize>()
            + t
    }

    /// Order `n`.
    pub fn order_tag(&self, n: usize) -> &TagState {
        let (b, t) = self.order_at(n).expect("order number");
        self.bags[b].tag_at(t)
    }

    pub fn order_tag_mut(&mut self, n: usize) -> &mut TagState {
        let (b, t) = self.order_at(n).expect("order number");
        self.bags[b].tag_at_mut(t)
    }

    /// The bag of order `n`.
    pub fn order_bag(&self, n: usize) -> &Bag {
        let (b, _) = self.order_at(n).expect("order number");
        &self.bags[b]
    }

    /// The bag of order `n` with the order selected, to change its flags
    /// and scopes.
    pub fn order_index(&mut self, n: usize) -> &mut Bag {
        let (b, t) = self.order_at(n).expect("order number");
        let bag = &mut self.bags[b];
        bag.select(t);
        bag
    }

    /// The controlling order counted from 1, 0 for the natural order.
    pub fn order(&self) -> usize {
        self.cur_tag.map_or(0, |(b, t)| self.order_of(b, t) + 1)
    }

    /// The controlling order counted from 0.
    pub fn cur_order(&self) -> Option<usize> {
        self.cur_tag.map(|(b, t)| self.order_of(b, t))
    }

    /// Sets the controlling order (counted from 1, 0 for none); the
    /// record does not move.
    pub fn set_order(&mut self, order: usize) {
        self.cur_tag = order.checked_sub(1).and_then(|n| self.order_at(n));
    }

    /// `hb_ntxFindBag()`: the bag whose file has this name; the directory
    /// and extension count only when given.
    pub fn find_bag(&self, name: &[u8]) -> Option<usize> {
        let (dir, base, ext) = split_name(name);
        self.bags.iter().position(|bag| {
            let (bdir, bbase, bext) = split_name(bag.file_name());
            bbase.eq_ignore_ascii_case(base)
                && (dir.is_empty() || bdir.eq_ignore_ascii_case(dir))
                && ext.map_or(true, |e| bext.is_some_and(|be| be.eq_ignore_ascii_case(e)))
        })
    }

    /// Adds an opened bag at the end of the list.
    pub fn add_bag(&mut self, bag: Bag) -> usize {
        // `hb_cdxOrderListAdd()`: the structural index marks the table.
        if self.is_cdx() && bag.production() && !bag.temporary() {
            self.has_tags = true;
        }
        self.bags.push(bag);
        self.bags.len() - 1
    }

    /// Takes bag `b` out of the list and closes it (`hb_ntxIndexFree()`);
    /// the file of a temporary or destroyed bag is deleted.
    pub fn remove_bag(&mut self, b: usize) -> Result<()> {
        let mut bag = self.bags.remove(b);
        self.cur_tag = match self.cur_tag {
            Some((cb, _)) if cb == b => None,
            Some((cb, t)) if cb > b => Some((cb - 1, t)),
            other => other,
        };
        let name = bag.file_name().to_vec();
        let flushed = if bag.dirty() && !bag.readonly() {
            bag.lock_write_check(false)
                .and_then(|()| bag.unlock_write())
        } else {
            Ok(())
        };
        let delete = bag.temporary().then(|| bag.path().to_path_buf());
        drop(bag);
        if let Some(path) = delete {
            let _ = sfs::remove_file(path);
        }
        flushed.map_err(|e| self.index_error(&name, e))
    }

    /// `hb_ntxOrderListClear()`: closes every bag.
    pub fn clear_orders(&mut self) -> Result<()> {
        self.cur_tag = None;
        let mut result = Ok(());
        while !self.bags.is_empty() {
            let closed = self.remove_bag(0);
            if result.is_ok() {
                result = closed;
            }
        }
        result
    }

    /// `hb_cdxOrdListClear()`: closes the bags except `keep` and, with
    /// `keep_structural`, the structural index, which stays first.
    pub fn clear_cdx_orders(&mut self, keep: Option<usize>, keep_structural: bool) -> Result<usize> {
        let mut result = Ok(());
        let mut kept = keep;
        let mut b = self.bags.len();
        while b > 0 {
            b -= 1;
            let structural = keep_structural && self.bags[b].production();
            if Some(b) == kept || structural {
                continue;
            }
            let closed = self.remove_bag(b);
            if let Some(k) = kept {
                if k > b {
                    kept = Some(k - 1);
                }
            }
            if result.is_ok() {
                result = closed;
            }
        }
        result.map(|()| kept.unwrap_or(0))
    }

    /// Closes every bag except `keep` (a new order without ADDITIVE),
    /// which stays alone in the list.
    pub fn clear_other_orders(&mut self, keep: usize) -> Result<()> {
        let bag = self.bags.remove(keep);
        let cur = self.cur_tag.filter(|(b, _)| *b == keep).map(|(_, t)| t);
        let result = self.clear_orders();
        self.bags.push(bag);
        self.cur_tag = cur.map(|t| (0, t));
        result
    }

    /// `hb_ntxCreateFName()`: the index file name, the order name taken
    /// from it and whether it is the table's production index.
    pub fn index_name(&self, bag: &[u8]) -> (Vec<u8>, String, bool) {
        let bag_ext = self.bag_ext();
        let (file, tag) = index_file_name(bag, &self.file_name, bag_ext);
        // SET DEFAULT and SET PATH (`FXO_DEFAULTS` of `hb_ntxOrderListAdd()`
        // and `hb_ntxOrderCreate()`).
        let file = rfs::with_defaults(&file, self.codepage);
        let production = if bag.is_empty() {
            true
        } else {
            let (_, base, ext) = split_name(bag);
            let (_, table_base, _) = split_name(&self.file_name);
            !base.is_empty()
                && base.eq_ignore_ascii_case(table_base)
                && ext.map_or(true, |e| e.eq_ignore_ascii_case(bag_ext))
        };
        (file, tag, production)
    }

    /// Opens an index file for `OrdListAdd()` (`hb_ntxOrderListAdd()`);
    /// the caller compiles the expressions of its orders and adds it.
    pub fn open_index(&mut self, name: &[u8], runtime: &'static Codepage) -> Result<Bag> {
        let (file_name, tag_name, production) = self.index_name(name);
        let flags_open = (if self.readonly {
            fo::READ
        } else {
            fo::READWRITE
        }) | (if self.shared {
            fo::DENYNONE
        } else {
            fo::EXCLUSIVE
        });
        let mut options = OpenOptions::new();
        options.read(true).write(!self.readonly);
        rfs::share_mode(&mut options, flags_open);
        let path = rfs::os_path(&file_name, runtime);
        let open_error = |os: u16| {
            self.error(
                gen::OPEN,
                edbf::OPEN_INDEX,
                Some(&file_name),
                os,
                flags::CAN_RETRY | flags::CAN_DEFAULT,
            )
        };
        let file = options.open(&path).map_err(|e| open_error(os_error(&e)))?;
        if !flock::share_lock(&file, !self.readonly && !self.shared) {
            return Err(open_error(SHARING_VIOLATION));
        }
        let mut index = Bag::new(
            self.driver == "DBFCDX",
            file,
            file_name.clone(),
            full_path(&path),
            self.shared,
            self.readonly,
            self.codepage,
            self.lock_scheme,
        );
        index.set_production(production);
        let corrupt = self.error(gen::CORRUPTION, edbf::CORRUPT, Some(&file_name), 0, 0);
        if index.lock_read().is_err() {
            return Err(corrupt);
        }
        let loaded = index.load_tags(&tag_name);
        index.unlock_read();
        if loaded.is_err() {
            return Err(corrupt);
        }
        // `hb_ntxTagLoad()`: large files and CL53EXT flags set the scheme.
        if let Some(scheme) = index.header_lock_scheme() {
            self.lock_scheme = scheme;
            index.set_lock_scheme(scheme);
        }
        Ok(index)
    }

    /// The file part of `hb_ntxOrderCreate()`: finds, opens or creates
    /// the bag, locks it for writing and adds the new order. The caller
    /// collects the keys and calls [`Area::finish_order`]. Returns bag
    /// and tag.
    pub fn create_order(
        &mut self,
        new: NewOrder,
        runtime: &'static Codepage,
    ) -> Result<(usize, usize)> {
        if self.is_cdx() {
            return self.create_cdx_order(new, runtime);
        }
        let has_tag = !new.tag.is_empty();
        let has_bag = !new.bag.is_empty();
        let compound = has_tag && new.multi_tag;
        let source = if has_bag || compound {
            new.bag
        } else {
            new.tag
        };
        let (file_name, base_tag, production) = self.index_name(source);
        let tag_name = if has_tag {
            upper_tag(new.tag)
        } else {
            base_tag
        };
        let mut found = self.find_bag(&file_name);
        if let (Some(b), false) = (found, compound) {
            self.remove_bag(b)?;
            found = None;
        }
        let mut locked = false;
        let b = match found {
            Some(b) => {
                if self.bags[b].readonly() {
                    return Err(self.error(
                        gen::READONLY,
                        edbf::READONLY,
                        Some(self.bags[b].file_name()),
                        0,
                        0,
                    ));
                }
                b
            }
            None => {
                let index =
                    self.create_index_file(&file_name, compound, &new, production, runtime)?;
                let old =
                    compound && !new.temporary && index.file().metadata().is_ok_and(|m| m.len() != 0);
                let b = self.add_bag(index);
                if old {
                    let bag = &mut self.bags[b];
                    let loaded = bag.lock_write().and_then(|()| {
                        let loaded = bag.load_tags(&tag_name);
                        if loaded.is_err() {
                            let _ = bag.unlock_write();
                        }
                        loaded
                    });
                    if loaded.is_err() {
                        let _ = self.remove_bag(b);
                        return Err(self.error(
                            gen::CORRUPTION,
                            edbf::CORRUPT,
                            Some(&file_name),
                            0,
                            0,
                        ));
                    }
                    locked = true;
                }
                b
            }
        };
        let bag = &self.bags[b];
        let existing = bag.find_tag_by_name(tag_name.as_bytes());
        if !bag.can_add_tag(tag_name.as_bytes()) {
            let error = self.error(gen::LIMIT, edbf::LIMITEXCEEDED, Some(bag.file_name()), 0, 0);
            if locked {
                let _ = self.bags[b].unlock_write();
            }
            return Err(error);
        }
        let joins = bag.tag_count() > usize::from(existing.is_some());
        if !locked {
            if let Err(e) = self.bags[b].lock_write_check(joins) {
                let error = self.bag_error(b, e);
                let _ = self.remove_bag(b);
                return Err(error);
            }
        }
        // The replaced order, or all orders of a file that is emptied,
        // stop being the controlling order.
        if let Some((cb, ct)) = self.cur_tag {
            if cb == b && (!joins || Some(ct) == existing) {
                self.cur_tag = None;
            }
        }
        let (kind, len, dec) = new.key;
        let mut tag = Tag::new(
            &tag_name,
            has_tag,
            new.key_expr,
            new.for_expr,
            kind,
            len,
            dec,
            new.ascend,
            new.unique,
        );
        tag.custom = new.custom;
        tag.multi_key = new.custom && new.multi_key;
        tag.sort_rec = new.sort_rec;
        let added = self.bags[b].add_tag(tag);
        match added {
            Ok(t) => {
                let state = self.bags[b].tag_at_mut(t);
                state.key_block = new.key_block;
                state.for_block = new.for_block;
                Ok((b, t))
            }
            Err(e) => {
                let error = self.bag_error(b, e);
                let _ = self.bags[b].unlock_write();
                let _ = self.remove_bag(b);
                Err(error)
            }
        }
    }

    /// `hb_cdxOrderCreate()` up to the keys: without a bag the tag goes to
    /// the structural index of the table; a tag name adds the tag to its
    /// file, a bag alone makes a new file with the tag named after it.
    /// Returns bag and tag; the bag is locked for writing.
    fn create_cdx_order(
        &mut self,
        new: NewOrder,
        runtime: &'static Codepage,
    ) -> Result<(usize, usize)> {
        let has_tag = !new.tag.is_empty();
        let (file_name, base_name, production) = self.index_name(new.bag);
        let tag_name = if has_tag {
            upper_tag(new.tag)
        } else {
            base_name.clone()
        };
        let new_file = !has_tag;
        let mut found = self.find_bag(&file_name);
        if let (Some(b), true) = (found, new_file) {
            self.remove_bag(b)?;
            found = None;
        }
        let opened = found.is_some();
        let b = match found {
            Some(b) => {
                if self.bags[b].readonly() {
                    return Err(self.error(
                        gen::READONLY,
                        edbf::READONLY,
                        Some(self.bags[b].file_name()),
                        0,
                        0,
                    ));
                }
                if let Err(e) = self.bags[b].lock_write() {
                    return Err(self.bag_error(b, e));
                }
                b
            }
            None => {
                let mut index =
                    self.create_index_file(&file_name, !new_file, &new, production, runtime)?;
                let empty = new_file
                    || new.temporary
                    || index.file().metadata().map_or(true, |m| m.len() == 0);
                let corrupt = |s: &Self, e: NtxError| s.index_error(&file_name, e);
                if let Err(e) = index.lock_write_check(false) {
                    return Err(corrupt(self, e));
                }
                let Some(cdx) = index.cdx() else {
                    return Err(corrupt(self, NtxError::Corrupt));
                };
                // A file that cannot be read is made anew.
                let fresh = empty || cdx.load_tags(&base_name).is_err();
                if fresh {
                    if let Err(e) = cdx.create_structure(&base_name) {
                        let _ = index.unlock_write();
                        return Err(corrupt(self, e));
                    }
                }
                // The structural index goes first in the list.
                if production && !new.temporary {
                    self.bags.insert(0, index);
                    self.cur_tag = self.cur_tag.map(|(cb, t)| (cb + 1, t));
                    0
                } else {
                    self.add_bag(index)
                }
            }
        };
        // The replaced tag stops being the controlling order; the tags
        // after it move up.
        if let Some(i) = self.bags[b].find_tag_by_name(tag_name.as_bytes()) {
            self.cur_tag = match self.cur_tag {
                Some((cb, ct)) if cb == b && ct == i => None,
                Some((cb, ct)) if cb == b && ct > i => Some((cb, ct - 1)),
                other => other,
            };
        }
        let (kind, len, _) = new.key;
        let mut tag = Tag::new(
            &tag_name,
            true,
            new.key_expr,
            new.for_expr,
            kind,
            len,
            0,
            true,
            new.unique,
        );
        tag.cdx = true;
        tag.cdx_descend = !new.ascend;
        tag.usr_descend = !new.ascend;
        tag.custom = new.custom;
        tag.template = new.custom;
        tag.multi_key = new.custom;
        match self.bags[b].add_tag(tag) {
            Ok(t) => {
                let state = self.bags[b].tag_at_mut(t);
                state.key_block = new.key_block;
                state.for_block = new.for_block;
                // `fHasTags` and the header flag of a new structural index.
                if !self.has_tags && !opened && !new.temporary && production {
                    self.has_tags = true;
                    if !self.readonly && new.autopen {
                        if let Err(error) = self.write_header() {
                            let _ = self.bags[b].unlock_write();
                            return Err(error);
                        }
                    }
                }
                Ok((b, t))
            }
            Err(e) => {
                let error = self.bag_error(b, e);
                let _ = self.bags[b].unlock_write();
                let _ = self.remove_bag(b);
                Err(error)
            }
        }
    }

    /// Opens or creates the file of a new order (`hb_ntxOrderCreate()`):
    /// a compound bag keeps its contents, any other file is emptied; a
    /// temporary file goes to the temporary directory.
    fn create_index_file(
        &self,
        file_name: &[u8],
        keep: bool,
        new: &NewOrder,
        production: bool,
        runtime: &'static Codepage,
    ) -> Result<Bag> {
        let shared = self.shared && !new.temporary && !new.exclusive;
        let create_error = |os: u16| {
            self.error(
                gen::CREATE,
                edbf::CREATE_INDEX,
                Some(file_name),
                os,
                flags::CAN_RETRY | flags::CAN_DEFAULT,
            )
        };
        let (file, path) = if new.temporary {
            temp_file().map_err(|e| create_error(os_error(&e)))?
        } else {
            let path = rfs::os_path(file_name, runtime);
            let mut options = OpenOptions::new();
            options.read(true).write(true).create(true).truncate(false);
            rfs::share_mode(
                &mut options,
                fo::READWRITE | if shared { fo::DENYNONE } else { fo::EXCLUSIVE },
            );
            let file = options
                .open(&path)
                .map_err(|e| create_error(os_error(&e)))?;
            if !flock::share_lock(&file, !shared) || (!keep && file.set_len(0).is_err()) {
                return Err(create_error(ACCESS_DENIED));
            }
            (file, full_path(&path))
        };
        let mut index = Bag::new(
            self.driver == "DBFCDX",
            file,
            file_name.to_vec(),
            path,
            shared,
            false,
            self.codepage,
            self.lock_scheme,
        );
        index.set_temporary(new.temporary);
        index.set_production(production && !new.temporary);
        Ok(index)
    }

    /// Builds the new order `t` of bag `b` from its keys and unlocks the
    /// bag (`hb_ntxTagCreate()`); on failure the bag is closed.
    pub fn finish_order(
        &mut self,
        b: usize,
        t: usize,
        keys: Vec<(Vec<u8>, u32)>,
        partial: bool,
    ) -> Result<()> {
        let bag = &mut self.bags[b];
        bag.select(t);
        bag.t_mut().tag.partial = partial;
        let built = bag.build(keys);
        let unlocked = bag.unlock_write();
        if let Err(e) = built.and(unlocked) {
            let error = self.bag_error(b, e);
            let _ = self.remove_bag(b);
            return Err(error);
        }
        Ok(())
    }

    /// Closes bag `b` after the keys of its new order could not be
    /// collected (the error was raised already).
    pub fn drop_failed_order(&mut self, b: usize) {
        let _ = self.bags[b].unlock_write();
        let _ = self.remove_bag(b);
    }

    /// Starts a REINDEX of bag `b` (`hb_ntxReIndex()`): locked and
    /// emptied; the keys of its orders follow with [`Area::rebuild_tag`].
    pub fn reindex_bag(&mut self, b: usize) -> Result<()> {
        let bag = &mut self.bags[b];
        let result = bag.lock_write_check(false).and_then(|()| {
            let started = bag.reindex_start();
            if started.is_err() {
                let _ = bag.unlock_write();
            }
            started
        });
        result.map_err(|e| self.bag_error(b, e))
    }

    /// Builds order `t` of a bag being reindexed.
    pub fn rebuild_tag(
        &mut self,
        b: usize,
        t: usize,
        keys: Vec<(Vec<u8>, u32)>,
        partial: bool,
    ) -> Result<()> {
        let bag = &mut self.bags[b];
        bag.select(t);
        bag.t_mut().tag.partial = partial;
        let built = bag.build(keys);
        built.map_err(|e| self.bag_error(b, e))
    }

    /// Ends a REINDEX of bag `b`.
    pub fn reindex_end(&mut self, b: usize) -> Result<()> {
        let unlocked = self.bags[b].unlock_write();
        unlocked.map_err(|e| self.bag_error(b, e))
    }

    /// PACK, ZAP and REINDEX rebuild the orders only in exclusive mode
    /// (`hb_ntxOrderListRebuild()`).
    pub fn check_rebuild(&self) -> Result<()> {
        if self.shared {
            return Err(self.error(gen::SHARED, edbf::SHARED, Some(&self.file_name), 0, 0));
        }
        if self.readonly {
            return Err(self.error(gen::READONLY, edbf::READONLY, Some(&self.file_name), 0, 0));
        }
        Ok(())
    }

    /// `hb_ntxOrderDestroy()` of order `n`: the only order of a bag takes
    /// the file with it, else its space in the file is freed.
    /// `hb_cdxOrderDestroy()` also clears the header flag of the table
    /// when its structural index goes, written with `header`
    /// (`SET AUTOPEN` or `RDDI_STRICTSTRUCT`).
    pub fn destroy_order(&mut self, n: usize, header: bool) -> Result<()> {
        self.go_cold()?;
        let (b, t) = self.order_at(n).expect("order number");
        if self.bags[b].tag_count() == 1 {
            self.bags[b].set_temporary(true);
            let structural = self.is_cdx() && b == 0 && self.has_tags;
            let removed = self.remove_bag(b);
            if structural {
                self.has_tags = false;
                if !self.readonly && self.header[28] & 1 != 0 && header {
                    self.write_header()?;
                }
            }
            return removed;
        }
        if self.bags[b].readonly() {
            return Err(self.error(
                gen::READONLY,
                edbf::READONLY,
                Some(self.bags[b].file_name()),
                0,
                0,
            ));
        }
        if let Err(e) = self.bags[b].lock_write() {
            return Err(self.bag_error(b, e));
        }
        self.cur_tag = match self.cur_tag {
            Some((cb, ct)) if cb == b && ct == t => None,
            Some((cb, ct)) if cb == b && ct > t => Some((cb, ct - 1)),
            other => other,
        };
        let destroyed = self.bags[b].destroy_tag(t);
        let unlocked = self.bags[b].unlock_write();
        destroyed.and(unlocked).map_err(|e| self.bag_error(b, e))
    }

    /// `hb_ntxOrderListDelete()`: closes the bag of this name.
    ///
    /// `hb_cdxOrderListDelete()` leaves the structural index open when
    /// `keep_structural`.
    pub fn close_bag(&mut self, name: &[u8], keep_structural: bool) -> Result<()> {
        self.go_cold()?;
        let (file_name, _, production) = self.index_name(name);
        if self.is_cdx() && production && keep_structural {
            return Ok(());
        }
        match self.find_bag(&file_name) {
            Some(b) => self.remove_bag(b),
            None => Ok(()),
        }
    }

    // ----- keys from the caller ----------------------------------------------------------

    /// Whether the keys of order `n` follow the records: the caller
    /// evaluates the keys of these orders for GOHOT and GOCOLD.
    pub fn maintained(&self, n: usize) -> bool {
        let (b, t) = self.order_at(n).expect("order number");
        !self.bags[b].readonly() && !self.bags[b].tag_at(t).tag.custom
    }

    /// Keys of the record before it changes are needed (`hb_ntxGoHot()`):
    /// the next change makes the record hot.
    pub fn wants_hot_keys(&self) -> bool {
        !self.bags.is_empty()
            && !self.changed
            && !self.ntx_append
            && (0..self.order_count()).any(|n| self.maintained(n))
    }

    pub fn set_hot_keys(&mut self, keys: KeyVals) {
        self.hot_keys = Some(keys);
    }

    /// Keys of the changed record are needed: the next operation may write
    /// it (`hb_ntxGoCold()`).
    pub fn wants_cold_keys(&self) -> bool {
        !self.bags.is_empty()
            && (self.changed || self.ntx_append)
            && !(self.changed && self.appended && self.shared)
            && self.cold_keys.is_none()
            && (0..self.order_count()).any(|n| self.maintained(n))
    }

    pub fn set_cold_keys(&mut self, keys: KeyVals) {
        self.cold_keys = Some(keys);
    }

    /// The key of the current record in order `n` is needed to find its
    /// place there (`hb_ntxCurKeyRefresh()`).
    pub fn wants_cur_key(&self, n: usize) -> bool {
        let Some((b, t)) = self.order_at(n) else {
            return false;
        };
        let state = self.bags[b].tag_at(t);
        self.positioned && (self.shared || state.cur.rec != self.rec_no || !state.positioned())
    }

    pub fn set_cur_key(&mut self, n: usize, key: Vec<u8>) {
        self.cur_key = Some((n, self.rec_no, key));
    }

    /// Takes the hot keys handed over for the record going hot.
    pub(super) fn take_hot_keys(&mut self) {
        let keys = self.hot_keys.take();
        if self.ntx_append {
            return;
        }
        for n in 0..self.order_count() {
            let hot = keys.as_ref().and_then(|k| k.get(n).cloned().flatten());
            self.order_tag_mut(n).hot = hot;
        }
    }

    /// Updates the orders after the record was written
    /// (`hb_ntxGoCold()`); each bag is locked once.
    pub(super) fn update_orders(&mut self, changed: bool, appended: bool) -> Result<()> {
        if self.bags.is_empty() || !(changed || self.ntx_append) {
            return Ok(());
        }
        if appended && self.shared {
            // A shared append adds the keys at the next GOCOLD, after the
            // header lock is gone.
            self.ntx_append = true;
            return Ok(());
        }
        let append = if self.shared {
            std::mem::take(&mut self.ntx_append)
        } else {
            appended
        };
        let Some(keys) = self.cold_keys.take() else {
            return Ok(());
        };
        let rec = self.rec_no;
        let mut first_error = None;
        let mut n = 0;
        for b in 0..self.bags.len() {
            let mut locked = false;
            for t in 0..self.bags[b].tag_count() {
                let this = n;
                n += 1;
                let bag = &mut self.bags[b];
                let compound = bag.is_compound();
                let readonly = bag.readonly();
                let state = bag.tag_at_mut(t);
                let hot = state.hot.take();
                let Some((key, for_ok)) = keys.get(this).cloned().flatten() else {
                    continue;
                };
                if readonly
                    || state.tag.custom
                    || (compound && !state.has_head())
                    || (append && state.tag.chg_only)
                {
                    continue;
                }
                let mut add = for_ok;
                let mut del = false;
                let hot_key = hot.as_ref().map_or_else(|| key.clone(), |h| h.0.clone());
                if !append {
                    let hot_for = hot.as_ref().map_or(for_ok, |h| h.1);
                    bag.select(t);
                    if bag.compare(&key, &hot_key, true) == 0 {
                        if hot_for == add {
                            add = false;
                        } else {
                            del = !add;
                        }
                    } else {
                        del = hot_for || bag.t().tag.partial;
                    }
                }
                if !(add || del) {
                    continue;
                }
                if !locked {
                    if let Err(e) = bag.lock_write() {
                        first_error.get_or_insert(self.bag_error(b, e));
                        break;
                    }
                    locked = true;
                }
                let bag = &mut self.bags[b];
                bag.select(t);
                // An order that another program dropped from a compound
                // file has no header any more.
                if (bag.is_compound() && !bag.t().has_head()) || !bag.tag_header_check() {
                    continue;
                }
                if let Err(e) = change_keys(bag, &key, &hot_key, add, del, rec) {
                    first_error.get_or_insert(self.bag_error(b, e));
                }
            }
            if locked {
                if let Err(e) = self.bags[b].unlock_write() {
                    first_error.get_or_insert(self.bag_error(b, e));
                }
            }
        }
        match first_error {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    // ----- moving --------------------------------------------------------------------------

    /// Runs `op` on order `n` under its read lock; `op` gets the current
    /// record (0 when not positioned) and the key the caller handed over
    /// for it.
    fn with_order<T>(
        &mut self,
        n: usize,
        op: impl FnOnce(&mut Bag, u32, Option<Vec<u8>>) -> ntx::NtxResult<T>,
    ) -> Result<T> {
        let cur_key = self
            .cur_key
            .take()
            .filter(|(o, rec, _)| *o == n && *rec == self.rec_no)
            .map(|(_, _, k)| k);
        let rec = if self.positioned { self.rec_no } else { 0 };
        let (b, _) = self.order_at(n).expect("order number");
        let index = self.order_index(n);
        if let Err(e) = index.tag_lock_read() {
            return Err(self.bag_error(b, e));
        }
        let result = op(index, rec, cur_key);
        index.unlock_read();
        result.map_err(|e| self.bag_error(b, e))
    }

    /// The controlling order; it exists when called.
    fn cur(&self) -> usize {
        self.cur_order().expect("controlling order")
    }

    /// `hb_ntxGoTop()` up to the record filter.
    pub(super) fn order_go_top(&mut self) -> Result<()> {
        let rec = self.with_order(self.cur(), |index, _, _| {
            index.tag_go_top()?;
            Ok(if index.t().tag_eof { 0 } else { index.t().cur.rec })
        })?;
        self.top = true;
        self.bottom = false;
        self.goto(rec)
    }

    /// `hb_ntxGoBottom()` up to the record filter.
    pub(super) fn order_go_bottom(&mut self) -> Result<()> {
        let rec = self.with_order(self.cur(), |index, _, _| {
            index.tag_go_bottom()?;
            Ok(if index.t().tag_eof { 0 } else { index.t().cur.rec })
        })?;
        self.top = false;
        self.bottom = true;
        self.goto(rec)
    }

    /// `hb_ntxSkipRaw()`.
    pub(super) fn order_skip_raw(&mut self, count: i64) -> Result<()> {
        let positioned = self.positioned;
        let (rec, bof) = self.with_order(self.cur(), |index, rec, cur_key| {
            let forward = count > 0;
            let mut count = count;
            let mut out = false;
            if !cur_key_refresh(index, rec, cur_key)? {
                if forward || positioned {
                    out = true;
                } else {
                    index.tag_go_bottom()?;
                    out = index.t().tag_eof;
                    count += 1;
                }
            }
            if forward {
                while !out && !index.t().tag_eof && count > 0 {
                    count -= 1;
                    index.tag_skip_next()?;
                }
                let rec = if index.t().tag_eof || out {
                    0
                } else {
                    index.t().cur.rec
                };
                Ok((rec, None))
            } else {
                while !out && !index.t().tag_bof && count < 0 {
                    count += 1;
                    index.tag_skip_prev()?;
                }
                if out || index.t().tag_bof {
                    index.tag_go_top()?;
                    out = true;
                }
                let rec = if index.t().tag_eof { 0 } else { index.t().cur.rec };
                Ok((rec, Some(out)))
            }
        })?;
        self.goto(rec)?;
        if let Some(bof) = bof {
            self.bof = bof;
        }
        Ok(())
    }

    /// The first part of `hb_ntxSeek()`: finds the key and goes to its
    /// record. `key` holds the value converted with [`Tag::key_of`],
    /// `used` its significant length. The caller applies the record
    /// filter and then calls [`Area::seek_finish`].
    pub fn seek_start(
        &mut self,
        key: &[u8],
        used: usize,
        soft: bool,
        last: bool,
    ) -> Result<SeekState> {
        self.go_cold()?;
        if self.cur_tag.is_none() {
            return Err(self.error(gen::NOORDER, edbf::NOTINDEXED, None, 0, flags::CAN_DEFAULT));
        }
        self.top = false;
        self.bottom = false;
        self.eof = false;
        let (rec, eof, cur) = self.with_order(self.cur(), |index, _, _| {
            // `hb_cdxSeek()`: with `UsrUnique` the first record of the
            // key in the order's direction.
            let tag_last = if index.t().tag.usr_unique {
                index.t().tag.reversed()
            } else if index.t().tag.reversed() {
                !last
            } else {
                last
            };
            let rec = if index.tag_key_find(&key[..used], tag_last)? {
                index.t().cur.rec
            } else {
                0
            };
            let mut eof = (rec == 0 && !soft) || index.t().tag_eof;
            if !eof {
                let cur = index.t().cur.key.clone();
                if !index.in_bottom_scope(&cur) {
                    eof = true;
                } else if !index.in_top_scope(&cur) {
                    index.tag_go_top()?;
                    eof = index.t().cur.rec == 0 || index.t().tag_eof;
                }
            }
            Ok((rec, eof, index.t().cur.rec))
        })?;
        if !eof {
            self.goto(cur)?;
        }
        Ok(SeekState { rec, eof })
    }

    /// The end of `hb_ntxSeek()` after the record filter: sets FOUND() and
    /// goes to EOF when nothing fits.
    pub fn seek_finish(
        &mut self,
        state: SeekState,
        key: &[u8],
        used: usize,
        soft: bool,
    ) -> Result<()> {
        let mut eof = state.eof;
        let n = self.cur();
        let rec_no = self.rec_no;
        let positioned = self.positioned;
        let index = self.order_index(n);
        if !eof && state.rec != 0 && positioned {
            let found =
                state.rec == rec_no || index.compare(&key[..used], &index.t().cur.key, false) == 0;
            if !found && !soft {
                eof = true;
            }
            self.found = found;
        }
        let index = self.order_index(n);
        let cur = index.t().cur.key.clone();
        if eof || !index.key_in_scope(&cur) {
            self.goto(0)?;
        }
        if self.positioned || self.rec_no != 1 {
            self.bof = false;
        }
        Ok(())
    }

    // ----- order information (`hb_ntxOrderInfo()`) ----------------------------------------

    /// `hb_ntxOrdKeyCount()` of order `n`.
    pub fn order_key_count(&mut self, n: usize) -> Result<u32> {
        let filter = self.filter.is_some();
        if let Some(count) = self.order_index(n).known_key_count(filter) {
            return Ok(count);
        }
        self.with_order(n, |index, _, _| index.key_count(filter))
    }

    /// `hb_ntxOrdKeyNo()` of order `n`; 0 when the record is not in it.
    pub fn order_key_no(&mut self, n: usize) -> Result<u32> {
        let filter = self.filter.is_some();
        self.with_order(n, |index, rec, cur_key| {
            if cur_key_refresh(index, rec, cur_key)? {
                index.key_no(filter)
            } else {
                Ok(0)
            }
        })
    }

    /// `DBOI_KEYVAL`: the key of the current record in order `n` as
    /// stored, `None` when the record is not in it.
    pub fn order_key_val(&mut self, n: usize) -> Result<Option<Vec<u8>>> {
        self.with_order(n, |index, rec, cur_key| {
            Ok(if cur_key_refresh(index, rec, cur_key)? {
                Some(index.t().cur.key.clone())
            } else {
                None
            })
        })
    }

    /// The first part of `hb_ntxOrdKeyGoto()`: the record of key number
    /// `key_no` within the scope, 0 past the end.
    pub fn order_key_goto(&mut self, n: usize, key_no: u32) -> Result<u32> {
        self.with_order(n, |index, _, _| {
            index.tag_go_top()?;
            let mut left = key_no;
            while !index.t().tag_eof {
                left -= 1;
                if left == 0 {
                    break;
                }
                index.tag_skip_next()?;
            }
            Ok(if index.t().tag_eof { 0 } else { index.t().cur.rec })
        })
    }

    /// `hb_ntxOrdGetRelKeyPos()`.
    pub fn order_get_rel_key_pos(&mut self, n: usize) -> Result<f64> {
        self.with_order(n, |index, rec, cur_key| {
            let Some((start, stop)) = scope_range(index)? else {
                return Ok(0.0);
            };
            let mut pos = 0.0;
            if cur_key_refresh(index, rec, cur_key)? {
                let cur = index.t().cur.key.clone();
                if index.key_in_scope(&cur) {
                    if start >= stop - REL_FACT {
                        pos = 0.5;
                    } else {
                        pos = index.count_rel_key_pos()?;
                        pos = ((pos - start) / (stop - start)).clamp(0.0, 1.0);
                    }
                }
            }
            Ok(pos)
        })
    }

    /// The first part of `hb_ntxOrdSetRelKeyPos()`: where to go.
    pub fn order_set_rel_key_pos(&mut self, n: usize, pos: f64) -> Result<RelMove> {
        self.with_order(n, |index, _, _| {
            let mut forward = true;
            let mut top = false;
            if pos >= 1.0 {
                forward = false;
            } else if pos <= 0.0 {
                top = true;
            } else {
                let Some((start, stop)) = scope_range(index)? else {
                    return Ok(RelMove::Eof);
                };
                if start >= stop - REL_FACT {
                    top = true;
                } else {
                    index.go_to_rel_key_pos(pos * (stop - start) + start)?;
                    let cur = index.t().cur.key.clone();
                    if index.t().cur.rec == 0 {
                        forward = false;
                    } else if !index.in_top_scope(&cur) {
                        top = true;
                    } else if !index.in_bottom_scope(&cur) {
                        forward = false;
                    }
                }
            }
            if !forward {
                return Ok(RelMove::Backward);
            }
            if top {
                index.tag_go_top()?;
            }
            Ok(RelMove::Forward {
                rec: index.t().cur.rec,
                top,
            })
        })
    }

    /// The record at the end of order `n` within its scope, 0 when there
    /// is none (`hb_ntxTagGoBottom()`).
    pub fn order_bottom_rec(&mut self, n: usize) -> Result<u32> {
        self.with_order(n, |index, _, _| {
            index.tag_go_bottom()?;
            Ok(index.t().cur.rec)
        })
    }

    /// The first part of `hb_ntxOrdSkipUnique()`: the record to go to.
    pub fn order_skip_unique(&mut self, n: usize, forward: bool) -> Result<UniqueMove> {
        let positioned = self.positioned;
        self.top = false;
        self.bottom = false;
        self.with_order(n, |index, rec, cur_key| {
            let mut out = false;
            let mut eof = false;
            let eval_key = cur_key.clone();
            if cur_key_refresh(index, rec, cur_key)? {
                let key = index.t().cur.key.clone();
                loop {
                    if forward {
                        index.tag_skip_next()?;
                    } else {
                        index.tag_skip_prev()?;
                    }
                    out = index.t().tag_eof || index.t().tag_bof;
                    if out || index.compare(&index.t().cur.key, &key, true) != 0 {
                        break;
                    }
                }
            } else if !forward && !positioned {
                index.tag_go_bottom()?;
                eof = index.t().tag_eof;
            } else if index.is_cdx() && positioned {
                // `hb_cdxDBOISkipUnique()`: a record missing from the
                // order goes on from the place of its key.
                let cur = index.t().cur.clone();
                let reversed = index.t().tag.reversed();
                let tag_eof = cur.rec == 0;
                out = !forward && (tag_eof || !index.in_top_scope(&cur.key));
                if !out && !(forward && tag_eof) {
                    let from_place = cur.rec != 0
                        && if forward {
                            !reversed && index.in_top_scope(&cur.key)
                        } else {
                            reversed && index.in_bottom_scope(&cur.key)
                        };
                    let key = match (from_place, eval_key) {
                        (true, Some(key)) => {
                            index.t_mut().tag_eof = false;
                            index.t_mut().tag_bof = false;
                            key
                        }
                        _ => {
                            if forward {
                                index.tag_skip_next()?;
                            } else {
                                index.tag_skip_prev()?;
                            }
                            cur.key
                        }
                    };
                    loop {
                        let t = index.t();
                        if t.tag_eof || t.tag_bof || t.cur.rec == 0 {
                            out = true;
                            break;
                        }
                        if index.compare(&index.t().cur.key, &key, true) != 0 {
                            break;
                        }
                        if forward {
                            index.tag_skip_next()?;
                        } else {
                            index.tag_skip_prev()?;
                        }
                    }
                } else {
                    out = true;
                }
            } else {
                out = true;
            }
            if out {
                if forward {
                    eof = true;
                } else {
                    index.tag_go_top()?;
                    eof = index.t().tag_eof;
                }
            }
            Ok(UniqueMove {
                rec: if eof { 0 } else { index.t().cur.rec },
                eof,
                out,
            })
        })
    }

    /// The start of a walk (`hb_ntxOrdSkipWild()`, `hb_ntxOrdSkipEval()`):
    /// puts order `n` on the current record and returns its key there;
    /// `None` when the record is not in the order.
    pub fn order_walk_start(&mut self, n: usize) -> Result<Option<Vec<u8>>> {
        self.top = false;
        self.bottom = false;
        self.with_order(n, |index, rec, cur_key| {
            Ok(cur_key_refresh(index, rec, cur_key)?.then(|| index.t().cur.key.clone()))
        })
    }

    /// Whether `key` lies in the scope of order `n`.
    pub fn order_key_in_scope(&mut self, n: usize, key: &[u8]) -> bool {
        self.order_index(n).key_in_scope(key)
    }

    /// The first key of order `n` within its scope, `None` when the scope
    /// is empty (the start of the counting walks of DBFCDX).
    pub fn order_walk_top(&mut self, n: usize) -> Result<Option<u32>> {
        self.with_order(n, |index, _, _| {
            index.tag_go_top()?;
            Ok((!index.t().tag_eof).then(|| index.t().cur.rec))
        })
    }

    /// One step of a walk in order `n`: to the next or previous key, or
    /// with `seek` to the first key of a prefix (`last` for the order
    /// read backwards). Returns the record and key there, `None` at the
    /// end of the scope.
    pub fn order_walk_step(
        &mut self,
        n: usize,
        forward: bool,
        seek: Option<(&[u8], bool)>,
    ) -> Result<Option<(u32, Vec<u8>)>> {
        self.with_order(n, |index, _, _| {
            match seek {
                Some((key, last)) => {
                    if !index.tag_key_find(key, last)? {
                        if forward {
                            index.t_mut().tag_eof = true;
                        } else {
                            index.t_mut().tag_bof = true;
                        }
                    }
                }
                None if forward => index.tag_skip_next()?,
                None => index.tag_skip_prev()?,
            }
            let end = if forward {
                index.t().tag_eof
            } else {
                index.t().tag_bof
            };
            Ok((!end).then(|| (index.t().cur.rec, index.t().cur.key.clone())))
        })
    }

    /// The current key of order `n` as the last operation left it.
    pub fn order_cur(&self, n: usize) -> (u32, Vec<u8>) {
        let state = self.order_tag(n);
        (state.cur.rec, state.cur.key.clone())
    }

    /// `hb_ntxValCompare()` in order `n` without the exact length.
    pub fn order_compare(&mut self, n: usize, a: &[u8], b: &[u8]) -> i32 {
        self.order_index(n).compare(a, b, false)
    }

    /// `hb_ntxOrdFindRec()`: looks for record `rec` in order `n` from the
    /// top or, with `cont`, after the current record.
    pub fn order_find_rec(&mut self, n: usize, rec: u32, cont: bool) -> Result<bool> {
        let mut found = false;
        if rec != 0 {
            found = self.with_order(n, |index, cur, cur_key| {
                if cont {
                    if !cur_key_refresh(index, cur, cur_key)? {
                        return Ok(false);
                    }
                    index.tag_skip_next()?;
                } else {
                    index.tag_go_top()?;
                }
                while !index.t().tag_eof {
                    if index.t().cur.rec == rec {
                        return Ok(true);
                    }
                    index.tag_skip_next()?;
                }
                Ok(false)
            })?;
        }
        self.goto(if found { rec } else { 0 })?;
        Ok(found)
    }

    /// `hb_ntxOrdKeyAdd()` and `hb_ntxOrdKeyDel()` of a custom order under
    /// its write lock: `key` is the key given or evaluated by the caller;
    /// with `stored` the key of the current record in the order is
    /// deleted when it is there. `false` when nothing changed.
    pub fn order_custom_key(
        &mut self,
        n: usize,
        key: &[u8],
        add: bool,
        stored: bool,
    ) -> Result<bool> {
        let rec = self.rec_no;
        let cur_key = self
            .cur_key
            .take()
            .filter(|(o, r, _)| *o == n && *r == rec)
            .map(|(_, _, k)| k);
        let (b, _) = self.order_at(n).expect("order number");
        let index = self.order_index(n);
        if let Err(e) = index.tag_lock_write() {
            return Err(self.bag_error(b, e));
        }
        let mut result = Ok(false);
        let mut key = key.to_vec();
        if stored {
            match cur_key_refresh(index, rec, cur_key) {
                Ok(true) => key = index.t().cur.key.clone(),
                Ok(false) => {}
                Err(e) => result = Err(e),
            }
        }
        if result.is_ok() {
            result = if add {
                index.key_add(&key, rec)
            } else {
                index.key_del(&key, rec)
            };
        }
        if let Ok(true) = result {
            if !index.shared() && index.t().key_count != 0 && index.key_in_scope(&key) {
                if add {
                    index.t_mut().key_count += 1;
                } else {
                    index.t_mut().key_count -= 1;
                }
            }
        }
        let unlocked = index.unlock_write();
        let result = result.and_then(|changed| unlocked.map(|()| changed));
        result.map_err(|e| self.bag_error(b, e))
    }

    /// Changes the header of order `n` under the write lock of its bag
    /// (`hb_ntxTagLockWrite()` around a flag change); `false` when the
    /// lock failed.
    /// `op` answers whether the header changed and whether it is written
    /// whole.
    pub fn order_header_change(
        &mut self,
        n: usize,
        op: impl FnOnce(&mut Tag) -> Option<bool>,
    ) -> bool {
        let index = self.order_index(n);
        if index.tag_lock_write().is_err() {
            return false;
        }
        if let Some(full) = op(&mut index.t_mut().tag) {
            index.mark_header_changed(full);
        }
        let _ = index.unlock_write();
        true
    }

    /// `DBOI_READLOCK` and `DBOI_WRITELOCK` with a new value.
    pub fn order_lock(&mut self, n: usize, write: bool, lock: bool) -> bool {
        let index = self.order_index(n);
        match (write, lock) {
            (false, true) => index.lock_read().is_ok(),
            (false, false) => {
                let held = index.read_locked();
                index.unlock_read();
                held
            }
            (true, true) => index.lock_write().is_ok(),
            (true, false) => index.write_locked() && index.unlock_write().is_ok(),
        }
    }

    /// `DBOI_UPDATECOUNTER`: the update counter after reading the header
    /// again.
    pub fn order_update_counter(&mut self, n: usize) -> u32 {
        let index = self.order_index(n);
        if index.lock_read().is_ok() {
            index.unlock_read();
        }
        index.version()
    }
}

/// The smallest step of relative positions (`dFact`).
const REL_FACT: f64 = 0.000_000_000_000_1;

/// The relative positions of the scope ends in the selected order
/// (`hb_ntxOrdGetRelKeyPos()`): `None` when the scope is empty.
fn scope_range(index: &mut Bag) -> ntx::NtxResult<Option<(f64, f64)>> {
    let descend = index.t().tag.usr_descend;
    let front = if descend {
        index.t().scope_bottom.is_set()
    } else {
        index.t().scope_top.is_set()
    };
    let back = if descend {
        index.t().scope_top.is_set()
    } else {
        index.t().scope_bottom.is_set()
    };
    let mut start = 0.0;
    let mut stop = 1.0;
    if front {
        index.tag_go_top()?;
        if index.t().tag_eof {
            return Ok(None);
        }
        start = index.count_rel_key_pos()?;
    }
    if back {
        index.tag_go_bottom()?;
        if index.t().tag_bof {
            return Ok(None);
        }
        stop = index.count_rel_key_pos()?;
    }
    Ok(Some((start, stop)))
}

/// Deletes the hot key and adds the new key of record `rec` in the
/// selected order of a write-locked bag (`hb_ntxGoCold()`).
fn change_keys(
    index: &mut Bag,
    key: &[u8],
    hot: &[u8],
    add: bool,
    del: bool,
    rec: u32,
) -> ntx::NtxResult<()> {
    let mut add = add;
    if del {
        if index.key_del(hot, rec)? {
            if !index.shared() && index.t().key_count != 0 && index.key_in_scope(hot) {
                index.t_mut().key_count -= 1;
            }
        } else if index.t().tag.chg_only {
            add = false;
        } else if !index.t().tag.partial && !index.t().tag.unique {
            return Err(NtxError::Corrupt);
        }
    }
    if add
        && index.key_add(key, rec)?
        && !index.shared()
        && index.t().key_count != 0
        && index.key_in_scope(key)
    {
        index.t_mut().key_count += 1;
    }
    Ok(())
}

/// `hb_ntxCurKeyRefresh()`: puts the selected order on record `rec` (0
/// when the area is not positioned); `cur_key` is the record's key when
/// the caller evaluated it.
fn cur_key_refresh(
    index: &mut Bag,
    rec: u32,
    cur_key: Option<Vec<u8>>,
) -> ntx::NtxResult<bool> {
    if rec == 0 {
        index.reset_position();
        index.t_mut().tag_bof = true;
        index.t_mut().tag_eof = true;
        index.t_mut().cur.rec = 0;
        return Ok(false);
    }
    if !index.positioned() || index.t().cur.rec != rec {
        let mut tried: Option<Vec<u8>> = None;
        if index.t().cur.rec == rec {
            let key = index.t().cur.key.clone();
            index.find_record(&key, rec)?;
            tried = Some(key);
        }
        if index.t().cur.rec != rec {
            if let Some(key) = cur_key {
                if tried.as_ref() != Some(&key) {
                    index.find_record(&key, rec)?;
                }
            }
        }
        let found = index.t().cur.rec != 0 && index.t().cur.rec == rec;
        if found {
            index.t_mut().tag_bof = false;
            index.t_mut().tag_eof = false;
        }
        return Ok(found);
    }
    index.t_mut().tag_bof = false;
    index.t_mut().tag_eof = false;
    Ok(true)
}

/// A new temporary file (`hb_fileCreateTemp()`).
fn temp_file() -> io::Result<(File, PathBuf)> {
    use std::sync::atomic::{AtomicU32, Ordering as AtOrd};
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir();
    loop {
        let n = COUNTER.fetch_add(1, AtOrd::Relaxed);
        let path = dir.join(format!("hb{:x}{:04x}.tmp", std::process::id(), n));
        match OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => return Ok((file, path)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
}

/// `hb_ntxCreateFName()`: the index file name with the default `.ntx`
/// extension, and the order name from its base name. An empty name stands
/// for the table's.
pub fn index_file_name(name: &[u8], table: &[u8], bag_ext: &[u8]) -> (Vec<u8>, String) {
    let source = if name.is_empty() { table } else { name };
    let (dir, base, ext) = split_name(source);
    let mut file = [dir, base].concat();
    match ext {
        Some(ext) if !name.is_empty() => file.extend_from_slice(ext),
        _ => file.extend_from_slice(bag_ext),
    }
    (file, upper_tag(base))
}

/// `hb_strncpyUpperTrim()` to the length of an NTX order name.
pub fn upper_tag(name: &[u8]) -> String {
    let trimmed = name.trim_ascii();
    let n = trimmed.len().min(ntx::MAX_TAGNAME);
    String::from_utf8_lossy(&trimmed[..n].to_ascii_uppercase()).into_owned()
}
