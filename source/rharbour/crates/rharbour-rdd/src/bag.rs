//! An open index file of either format (`NTXINDEX` or `CDXINDEX`): the
//! work area keeps a list of bags and reaches both formats through this
//! type.

use crate::cdx::CdxIndex;
use crate::ntx::{NtxIndex, Tag, TagState};
use crate::tagtree::{IdxResult, TagTree};
use rharbour_runtime::codepage::Codepage;
use std::fs::File;
use std::path::{Path, PathBuf};

/// An index file with its orders.
// A work area holds few bags, so both variants stay inline.
#[allow(clippy::large_enum_variant)]
pub enum Bag {
    Ntx(NtxIndex),
    Cdx(CdxIndex),
}

macro_rules! each {
    ($self:expr, $b:ident => $e:expr) => {
        match $self {
            Bag::Ntx($b) => $e,
            Bag::Cdx($b) => $e,
        }
    };
}

impl Bag {
    /// A bag without orders of the given format.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        cdx: bool,
        file: File,
        file_name: Vec<u8>,
        path: PathBuf,
        shared: bool,
        readonly: bool,
        codepage: &'static Codepage,
        lock_scheme: u8,
    ) -> Bag {
        if cdx {
            Bag::Cdx(CdxIndex::new(file, file_name, path, shared, readonly, codepage, lock_scheme))
        } else {
            Bag::Ntx(NtxIndex::new(file, file_name, path, shared, readonly, codepage, lock_scheme))
        }
    }

    pub fn is_cdx(&self) -> bool {
        matches!(self, Bag::Cdx(_))
    }

    pub fn ntx(&mut self) -> Option<&mut NtxIndex> {
        match self {
            Bag::Ntx(b) => Some(b),
            Bag::Cdx(_) => None,
        }
    }

    pub fn cdx(&mut self) -> Option<&mut CdxIndex> {
        match self {
            Bag::Cdx(b) => Some(b),
            Bag::Ntx(_) => None,
        }
    }

    // ----- fields ----------------------------------------------------------------

    /// The selected order.
    pub fn t(&self) -> &TagState {
        each!(self, b => &b.t)
    }

    pub fn t_mut(&mut self) -> &mut TagState {
        each!(self, b => &mut b.t)
    }

    pub fn file(&self) -> &File {
        each!(self, b => &b.file)
    }

    /// File name as opened.
    pub fn file_name(&self) -> &[u8] {
        each!(self, b => &b.file_name)
    }

    pub fn path(&self) -> &Path {
        each!(self, b => &b.path)
    }

    pub fn shared(&self) -> bool {
        each!(self, b => b.shared)
    }

    pub fn set_shared(&mut self, v: bool) {
        each!(self, b => b.shared = v)
    }

    pub fn readonly(&self) -> bool {
        each!(self, b => b.readonly)
    }

    pub fn temporary(&self) -> bool {
        each!(self, b => b.temporary)
    }

    pub fn set_temporary(&mut self, v: bool) {
        each!(self, b => b.temporary = v)
    }

    pub fn production(&self) -> bool {
        each!(self, b => b.production)
    }

    pub fn set_production(&mut self, v: bool) {
        each!(self, b => b.production = v)
    }

    pub fn lock_scheme(&self) -> u8 {
        each!(self, b => b.lock_scheme)
    }

    pub fn set_lock_scheme(&mut self, v: u8) {
        each!(self, b => b.lock_scheme = v)
    }

    // ----- the orders --------------------------------------------------------------

    pub fn load_tags(&mut self, name: &str) -> IdxResult<()> {
        each!(self, b => b.load_tags(name))
    }

    pub fn header_lock_scheme(&self) -> Option<u8> {
        each!(self, b => b.header_lock_scheme())
    }

    pub fn is_compound(&self) -> bool {
        each!(self, b => b.is_compound())
    }

    pub fn is_large(&self) -> bool {
        each!(self, b => b.is_large())
    }

    pub fn version(&self) -> u32 {
        each!(self, b => b.version())
    }

    pub fn read_locked(&self) -> bool {
        each!(self, b => b.read_locked())
    }

    pub fn write_locked(&self) -> bool {
        each!(self, b => b.write_locked())
    }

    pub fn tag_count(&self) -> usize {
        each!(self, b => b.tag_count())
    }

    pub fn active(&self) -> usize {
        each!(self, b => b.active())
    }

    pub fn tag_at(&self, i: usize) -> &TagState {
        each!(self, b => b.tag_at(i))
    }

    pub fn tag_at_mut(&mut self, i: usize) -> &mut TagState {
        each!(self, b => b.tag_at_mut(i))
    }

    pub fn select(&mut self, i: usize) {
        each!(self, b => b.select(i))
    }

    pub fn find_tag_by_name(&self, name: &[u8]) -> Option<usize> {
        each!(self, b => b.find_tag_by_name(name))
    }

    pub fn can_add_tag(&self, name: &[u8]) -> bool {
        each!(self, b => b.can_add_tag(name))
    }

    pub fn add_tag(&mut self, tag: Tag) -> IdxResult<usize> {
        each!(self, b => b.add_tag(tag))
    }

    pub fn destroy_tag(&mut self, i: usize) -> IdxResult<()> {
        each!(self, b => b.destroy_tag(i))
    }

    pub fn tag_header_check(&mut self) -> bool {
        each!(self, b => b.tag_header_check())
    }

    pub fn trunc(&mut self) -> IdxResult<()> {
        each!(self, b => b.trunc())
    }

    pub fn reindex_start(&mut self) -> IdxResult<()> {
        each!(self, b => b.reindex_start())
    }

    pub fn flush(&mut self) -> IdxResult<()> {
        each!(self, b => b.flush())
    }

    pub fn dirty(&self) -> bool {
        each!(self, b => b.dirty())
    }

    pub fn mark_header_changed(&mut self, full: bool) {
        each!(self, b => b.mark_header_changed(full))
    }

    // ----- locks -------------------------------------------------------------------

    pub fn lock_read(&mut self) -> IdxResult<()> {
        each!(self, b => b.lock_read())
    }

    pub fn unlock_read(&mut self) {
        each!(self, b => b.unlock_read())
    }

    pub fn lock_write(&mut self) -> IdxResult<()> {
        each!(self, b => b.lock_write())
    }

    pub fn lock_write_check(&mut self, check: bool) -> IdxResult<()> {
        each!(self, b => b.lock_write_check(check))
    }

    pub fn unlock_write(&mut self) -> IdxResult<()> {
        each!(self, b => b.unlock_write())
    }

    pub fn tag_lock_read(&mut self) -> IdxResult<()> {
        each!(self, b => b.tag_lock_read())
    }

    pub fn tag_lock_write(&mut self) -> IdxResult<()> {
        each!(self, b => b.tag_lock_write())
    }

    // ----- keys --------------------------------------------------------------------

    pub fn find_record(&mut self, key: &[u8], rec: u32) -> IdxResult<bool> {
        each!(self, b => b.find_record(key, rec))
    }

    pub fn seek(&mut self, key: &[u8], last: bool) -> IdxResult<bool> {
        each!(self, b => b.seek(key, last))
    }

    pub fn has_root(&mut self) -> bool {
        each!(self, b => b.has_root())
    }

    pub fn positioned(&self) -> bool {
        each!(self, b => b.positioned())
    }

    pub fn reset_position(&mut self) {
        each!(self, b => b.reset_position())
    }

    pub fn key_add(&mut self, key: &[u8], rec: u32) -> IdxResult<bool> {
        each!(self, b => b.key_add(key, rec))
    }

    pub fn key_del(&mut self, key: &[u8], rec: u32) -> IdxResult<bool> {
        each!(self, b => b.key_del(key, rec))
    }

    pub fn sort_keys(&self, keys: &mut [(Vec<u8>, u32)]) {
        each!(self, b => b.sort_keys(keys))
    }

    pub fn build(&mut self, keys: Vec<(Vec<u8>, u32)>) -> IdxResult<()> {
        each!(self, b => b.build(keys))
    }

    pub fn count_rel_key_pos(&mut self) -> IdxResult<f64> {
        each!(self, b => b.count_rel_key_pos())
    }

    pub fn go_to_rel_key_pos(&mut self, pos: f64) -> IdxResult<()> {
        each!(self, b => b.go_to_rel_key_pos(pos))
    }
}

impl TagTree for Bag {
    fn st(&self) -> &TagState {
        each!(self, b => b.st())
    }

    fn st_mut(&mut self) -> &mut TagState {
        each!(self, b => b.st_mut())
    }

    fn is_shared(&self) -> bool {
        each!(self, b => b.is_shared())
    }

    fn compare(&self, a: &[u8], b2: &[u8], exact: bool) -> i32 {
        each!(self, b => TagTree::compare(b, a, b2, exact))
    }

    fn find_key(&mut self, key: &[u8], last: bool) -> IdxResult<bool> {
        each!(self, b => b.find_key(key, last))
    }

    fn top_key(&mut self) -> IdxResult<bool> {
        each!(self, b => TagTree::top_key(b))
    }

    fn bottom_key(&mut self) -> IdxResult<bool> {
        each!(self, b => TagTree::bottom_key(b))
    }

    fn next_key(&mut self) -> IdxResult<bool> {
        each!(self, b => TagTree::next_key(b))
    }

    fn prev_key(&mut self) -> IdxResult<bool> {
        each!(self, b => TagTree::prev_key(b))
    }

    fn count_all_keys(&mut self) -> IdxResult<u32> {
        each!(self, b => b.count_all_keys())
    }

    fn raw_key_no(&mut self) -> IdxResult<u32> {
        each!(self, b => b.raw_key_no())
    }

    // The provided methods that depend on the format of the scopes and
    // the walk go to the format, which may differ in its details.
    fn tag_go_top(&mut self) -> IdxResult<()> {
        each!(self, b => b.tag_go_top())
    }

    fn tag_go_bottom(&mut self) -> IdxResult<()> {
        each!(self, b => b.tag_go_bottom())
    }

    fn tag_skip_next(&mut self) -> IdxResult<()> {
        each!(self, b => b.tag_skip_next())
    }

    fn tag_skip_prev(&mut self) -> IdxResult<()> {
        each!(self, b => b.tag_skip_prev())
    }
}
