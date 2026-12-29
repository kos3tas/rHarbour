//! Moving in an order, scopes and counting that do not depend on the
//! index file format (the parts of `hb_ntxTagGoTop()`, `hb_cdxTagGoTop()`
//! and their friends shared by NTX and CDX).

use crate::ntx::{KeyScope, NtxError, TagState};
use rharbour_runtime::Value;

/// The result of an index operation.
pub type IdxResult<T> = Result<T, NtxError>;

/// The primitives an index format provides; the provided methods work
/// on the selected order with them.
pub trait TagTree {
    /// The selected order.
    fn st(&self) -> &TagState;
    fn st_mut(&mut self) -> &mut TagState;
    /// Whether the file is shared with other programs.
    fn is_shared(&self) -> bool;
    /// Compares a (possibly shorter) value with a stored key.
    fn compare(&self, a: &[u8], b: &[u8], exact: bool) -> i32;
    /// Positions on the first key not below `key`, or with `last` on the
    /// last key not above it; `true` when an equal key was found.
    fn find_key(&mut self, key: &[u8], last: bool) -> IdxResult<bool>;
    fn top_key(&mut self) -> IdxResult<bool>;
    fn bottom_key(&mut self) -> IdxResult<bool>;
    fn next_key(&mut self) -> IdxResult<bool>;
    fn prev_key(&mut self) -> IdxResult<bool>;
    /// The number of all keys of the order.
    fn count_all_keys(&mut self) -> IdxResult<u32>;
    /// The position of the current key among all keys, counted from 1 in
    /// the order's direction.
    fn raw_key_no(&mut self) -> IdxResult<u32>;

    // ----- scopes (`hb_ntxInTopScope()` and friends) -------------------------------

    /// The scope that limits the start of the order in its current
    /// direction.
    fn front_scope(&self) -> &KeyScope {
        if self.st().tag.usr_descend {
            &self.st().scope_bottom
        } else {
            &self.st().scope_top
        }
    }

    fn back_scope(&self) -> &KeyScope {
        if self.st().tag.usr_descend {
            &self.st().scope_top
        } else {
            &self.st().scope_bottom
        }
    }

    /// `hb_ntxInTopScope()`.
    fn in_top_scope(&self, key: &[u8]) -> bool {
        let scope = self.front_scope();
        if !scope.is_set() {
            return true;
        }
        let i = self.compare(&scope.key[..scope.len], key, false);
        if self.st().tag.usr_descend {
            i >= 0
        } else {
            i <= 0
        }
    }

    /// `hb_ntxInBottomScope()`.
    fn in_bottom_scope(&self, key: &[u8]) -> bool {
        let scope = self.back_scope();
        if !scope.is_set() {
            return true;
        }
        let i = self.compare(&scope.key[..scope.len], key, false);
        if self.st().tag.usr_descend {
            i <= 0
        } else {
            i >= 0
        }
    }

    /// `hb_ntxKeyInScope()`.
    fn key_in_scope(&self, key: &[u8]) -> bool {
        self.in_top_scope(key) && self.in_bottom_scope(key)
    }

    /// Whether the order has a scope.
    fn scoped(&self) -> bool {
        self.st().scope_top.is_set() || self.st().scope_bottom.is_set()
    }

    /// The scope slot `n` (0 top, 1 bottom) of the selected order as the
    /// user sees it: `OrdDescend()` exchanges them.
    fn scope_mut(&mut self, n: usize) -> &mut KeyScope {
        let top = (n == 0) != self.st().tag.usr_descend;
        if top {
            &mut self.st_mut().scope_top
        } else {
            &mut self.st_mut().scope_bottom
        }
    }

    /// `hb_ntxTagSetScope()` with the key already made from the value.
    fn set_scope(&mut self, n: usize, key: Vec<u8>, len: usize, item: Value) {
        let top = (n == 0) != self.st().tag.usr_descend;
        let last = top != self.st().tag.ascend;
        let scope = self.scope_mut(n);
        scope.key = key;
        scope.len = len;
        scope.last = last;
        scope.item = Some(item);
        self.st_mut().key_count = 0;
    }

    /// `hb_ntxTagClearScope()`.
    fn clear_scope(&mut self, n: usize) {
        *self.scope_mut(n) = KeyScope::default();
        self.st_mut().key_count = 0;
    }

    // ----- moving in the order (`hb_ntxTagGoTop()` and friends) ----------------

    /// The first key in the order's direction within the scope;
    /// `tag_eof` when there is none.
    fn tag_go_top(&mut self) -> IdxResult<()> {
        let scope = self.front_scope().clone();
        if scope.is_set() {
            self.find_key(&scope.key[..scope.len], scope.last)?;
        } else if self.st().tag.reversed() {
            self.bottom_key()?;
        } else {
            self.top_key()?;
        }
        let cur = self.st().cur.key.clone();
        self.st_mut().tag_eof = self.st().cur.rec == 0 || !self.key_in_scope(&cur);
        self.st_mut().tag_bof = self.st().tag_eof;
        Ok(())
    }

    /// The last key in the order's direction within the scope.
    fn tag_go_bottom(&mut self) -> IdxResult<()> {
        let scope = self.back_scope().clone();
        if scope.is_set() {
            self.find_key(&scope.key[..scope.len], scope.last)?;
        } else if self.st().tag.reversed() {
            self.top_key()?;
        } else {
            self.bottom_key()?;
        }
        let cur = self.st().cur.key.clone();
        self.st_mut().tag_bof = self.st().cur.rec == 0 || !self.key_in_scope(&cur);
        self.st_mut().tag_eof = self.st().tag_bof;
        Ok(())
    }

    /// `hb_ntxTagSkipNext()`.
    fn tag_skip_next(&mut self) -> IdxResult<()> {
        self.st_mut().tag_bof = false;
        let cur = self.st().cur.key.clone();
        if self.st().stack.is_empty() {
            self.st_mut().tag_eof = true;
        } else if !self.in_top_scope(&cur) {
            self.tag_go_top()?;
        } else if self.st().tag.reversed() {
            self.st_mut().tag_eof = !self.prev_key()?;
        } else {
            self.st_mut().tag_eof = !self.next_key()?;
        }
        let cur = self.st().cur.key.clone();
        if !self.st().tag_eof && !self.key_in_scope(&cur) {
            self.st_mut().tag_eof = true;
        }
        Ok(())
    }

    /// `hb_ntxTagSkipPrev()`.
    fn tag_skip_prev(&mut self) -> IdxResult<()> {
        self.st_mut().tag_eof = false;
        if self.st().stack.is_empty() {
            self.tag_go_bottom()?;
        } else if self.st().tag.reversed() {
            self.st_mut().tag_bof = !self.next_key()?;
        } else {
            self.st_mut().tag_bof = !self.prev_key()?;
        }
        let cur = self.st().cur.key.clone();
        if !self.st().tag_bof && !self.key_in_scope(&cur) {
            self.st_mut().tag_bof = true;
        }
        Ok(())
    }

    /// Finds a key for a seek or a scope: `last` looks for the last equal
    /// key. Returns whether an equal key was found.
    fn tag_key_find(&mut self, key: &[u8], last: bool) -> IdxResult<bool> {
        self.find_key(key, last)
    }


    // ----- counting ----------------------------------------------------------

    /// The number of keys in the order within its scope (`OrdKeyCount()`
    /// under the read lock); `filter` says that the work area has a
    /// filter.
    fn key_count(&mut self, filter: bool) -> IdxResult<u32> {
        let count = if self.scoped() || filter || self.st().tag.usr_unique {
            let mut count = 0;
            self.tag_go_top()?;
            while !self.st().tag_eof {
                count += 1;
                self.tag_skip_next()?;
            }
            count
        } else {
            self.count_all_keys()?
        };
        if !filter {
            self.st_mut().key_count = count;
        }
        Ok(count)
    }

    /// The remembered key count when it can be used.
    fn known_key_count(&self, filter: bool) -> Option<u32> {
        (!self.is_shared() && self.st().key_count != 0 && !filter).then_some(self.st().key_count)
    }

    /// The position of the current key counted from 1 in the order's
    /// direction (`OrdKeyNo()` after the current key was found).
    fn key_no(&mut self, filter: bool) -> IdxResult<u32> {
        if self.scoped() || filter || self.st().tag.usr_unique {
            let mut count = 0;
            let cur = self.st().cur.key.clone();
            if self.key_in_scope(&cur) {
                loop {
                    count += 1;
                    self.tag_skip_prev()?;
                    if self.st().tag_bof {
                        break;
                    }
                }
            }
            return Ok(count);
        }
        self.raw_key_no()
    }
}
