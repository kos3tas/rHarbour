//! The table of work areas (`source/rdd/wacore.c` and `wafunc.c`).

use crate::dbf::Area;
use crate::memo::{memo_type, MemoConfig};
use rharbour_runtime::Value;
use std::collections::BTreeMap;

/// `HB_RDD_MAX_AREA_NUM`: work areas are numbered 1..65534; 65535 stands
/// for "the first free area" in aliases (`M`).
pub const MAX_AREA: u16 = 65535;

/// Known drivers in the order xHarbour registers them. All of them share
/// the DBF table code; `DBF` has no memo files, `DBFNTX` keeps DBT memos
/// and the others FPT memos. Index files of DBFNTX and DBFCDX arrive
/// later in milestone M7.
pub const DRIVERS: [&str; 4] = ["DBF", "DBFFPT", "DBFNTX", "DBFCDX"];

/// The transfer drivers (`RDT_TRANSFER`): text files of `COPY TO … SDF`
/// and `DELIMITED`.
pub const TEXT_DRIVERS: [&str; 2] = ["DELIM", "SDF"];

/// The memo settings of a driver (`RddInfo( RDDI_MEMO* )`).
#[derive(Clone, Debug, Default)]
pub struct DriverMemo {
    pub kind: u8,
    pub ext: Vec<u8>,
    pub block_size: u32,
    pub version: u8,
}

/// Open work areas and the selected one.
pub struct Workareas {
    areas: BTreeMap<u16, Area>,
    /// Selected area number; 0 means none (`HB_SET_WA( 0 )`).
    current: u16,
    /// Default driver (`RddSetDefault()`).
    pub default_driver: &'static str,
    /// `NetErr()` flag.
    pub net_err: bool,
    /// Memo settings of each driver of [`DRIVERS`].
    pub memo: [DriverMemo; 4],
    /// Locking scheme of each driver (`RddInfo( RDDI_LOCKSCHEME )`), 0
    /// when not set.
    pub lock_scheme: [u8; 4],
    /// The password of SIx encryption of each driver for every open
    /// (`RddInfo( RDDI_PASSWORD )`) and for the next one only
    /// (`RDDI_PENDINGPASSWORD`, `Sx_SetPass( cPass, 1 )`).
    pub password: [Option<Vec<u8>>; 4],
    pub pending_password: [Option<Vec<u8>>; 4],
    /// The trigger function of each driver for every open (`RDDI_TRIGGER`)
    /// and for the next one only (`RDDI_PENDINGTRIGGER`).
    pub trigger: [Option<String>; 4],
    pub pending_trigger: [Option<String>; 4],
    /// `RDDI_DIRTYREAD`, only kept.
    pub dirty_read: [bool; 4],
    /// Order settings of DBFNTX (`RddInfo( RDDI_MULTITAG )` and friends).
    pub ntx: NtxConfig,
    /// `RDDI_STRICTSTRUCT` of DBFCDX (`fStrictStruct` of its `DBFDATA`).
    pub cdx_strict_struct: bool,
    /// `RDDI_SETHEADER` of DELIM: a line with the field names.
    pub delim_header: bool,
    /// The id of the last relation set.
    last_relation: u64,
}

/// The order settings of DBFNTX kept in `DBFDATA` (`hb_ntxRddInfo()`).
#[derive(Clone, Copy, Debug)]
pub struct NtxConfig {
    /// `RDDI_MULTITAG`: named orders share one file (`fMultiTag`, on in
    /// `hb_ntxInit()`).
    pub multi_tag: bool,
    /// `RDDI_SORTRECNO`.
    pub sort_rec: bool,
    /// `RDDI_MULTIKEY`: custom orders take a key more than once.
    pub multi_key: bool,
    /// `RDDI_STRUCTORD` and `RDDI_STRICTSTRUCT`: kept, the production
    /// index is not opened automatically yet.
    pub struct_ord: bool,
    pub strict_struct: bool,
}

impl Default for NtxConfig {
    fn default() -> Self {
        NtxConfig {
            multi_tag: true,
            sort_rec: false,
            multi_key: false,
            struct_ord: false,
            strict_struct: false,
        }
    }
}

impl Default for Workareas {
    fn default() -> Self {
        Self::new()
    }
}

impl Workareas {
    pub fn new() -> Self {
        Workareas {
            areas: BTreeMap::new(),
            current: 1,
            default_driver: "DBFNTX",
            net_err: false,
            memo: [
                DriverMemo::default(),
                DriverMemo::default(),
                // `hb_ntxInit()` sets DBT memos.
                DriverMemo {
                    kind: memo_type::DBT,
                    ..DriverMemo::default()
                },
                DriverMemo::default(),
            ],
            lock_scheme: [0; 4],
            password: Default::default(),
            pending_password: Default::default(),
            trigger: Default::default(),
            pending_trigger: Default::default(),
            dirty_read: [false; 4],
            ntx: NtxConfig::default(),
            cdx_strict_struct: false,
            delim_header: false,
            last_relation: 0,
        }
    }

    /// No areas, with the settings of these, for a new thread.
    pub fn for_new_thread(&self) -> Self {
        Workareas {
            areas: BTreeMap::new(),
            current: 1,
            net_err: false,
            memo: self.memo.clone(),
            password: self.password.clone(),
            pending_password: Default::default(),
            trigger: self.trigger.clone(),
            pending_trigger: Default::default(),
            last_relation: 0,
            ..*self
        }
    }

    /// The driver with this name (case-insensitive, trailing spaces
    /// ignored).
    pub fn find_driver(name: &[u8]) -> Option<&'static str> {
        let name = name.trim_ascii();
        DRIVERS.iter().chain(&TEXT_DRIVERS).copied().find(|d| d.as_bytes().eq_ignore_ascii_case(name))
    }

    /// The locking scheme of a driver (`hb_dbfRddInfo( RDDI_LOCKSCHEME )`):
    /// its own setting or `_SET_DBFLOCKSCHEME`.
    pub fn lock_scheme(&self, driver: &str, set_scheme: i64) -> i64 {
        let index = DRIVERS.iter().position(|d| *d == driver).unwrap_or(0);
        match self.lock_scheme[index] {
            0 => set_scheme,
            scheme => i64::from(scheme),
        }
    }

    /// The password of the next open or create of a table of the driver:
    /// the pending one, which is used up, or the default one.
    pub fn take_password(&mut self, driver: &str) -> Option<Vec<u8>> {
        let index = DRIVERS.iter().position(|d| *d == driver)?;
        self.pending_password[index]
            .take()
            .or_else(|| self.password[index].clone())
    }

    /// The memo settings of a driver together with the SET values.
    pub fn memo_config(&self, driver: &str, set_block_size: i64, set_ext: &[u8]) -> MemoConfig {
        let index = DRIVERS.iter().position(|d| *d == driver).unwrap_or(0);
        let memo = &self.memo[index];
        MemoConfig {
            supported: index != 0,
            kind: memo.kind,
            ext: memo.ext.clone(),
            block_size: memo.block_size,
            version: memo.version,
            set_block_size,
            set_ext: set_ext.to_vec(),
        }
    }

    /// The memo settings of a driver to change.
    pub fn driver_memo(&mut self, driver: &str) -> Option<&mut DriverMemo> {
        let index = DRIVERS.iter().position(|d| *d == driver)?;
        Some(&mut self.memo[index])
    }

    pub fn current_number(&self) -> u16 {
        self.current
    }

    /// Selects an area by number without checks (`HB_SET_WA()`).
    pub fn set_current(&mut self, number: u16) {
        self.current = number;
    }

    /// `hb_rddSelectWorkAreaNumber()`: out of range numbers select none.
    pub fn select_number(&mut self, number: i64) -> bool {
        self.current = if (1..=i64::from(MAX_AREA)).contains(&number) {
            number as u16
        } else {
            0
        };
        self.areas.contains_key(&self.current)
    }

    pub fn current(&mut self) -> Option<&mut Area> {
        self.areas.get_mut(&self.current)
    }

    pub fn current_ref(&self) -> Option<&Area> {
        self.areas.get(&self.current)
    }

    pub fn get(&mut self, number: u16) -> Option<&mut Area> {
        self.areas.get_mut(&number)
    }

    /// Whether the records of one area can be copied into another as they
    /// are.
    pub fn same_records(&self, source: u16, dest: u16) -> bool {
        match (self.areas.get(&source), self.areas.get(&dest)) {
            (Some(source), Some(dest)) => source.same_records(dest),
            _ => false,
        }
    }

    /// `hb_rddSelectFirstAvailable()`.
    pub fn first_free(&self) -> Option<u16> {
        (1..MAX_AREA).find(|n| !self.areas.contains_key(n))
    }

    pub fn select_first_free(&mut self) -> bool {
        match self.first_free() {
            Some(number) => {
                self.current = number;
                true
            }
            None => false,
        }
    }

    /// Number of the area with this alias (case-insensitive), 0 if none.
    pub fn find_alias(&self, alias: &[u8]) -> u16 {
        let alias = alias.trim_ascii();
        self.areas
            .values()
            .find(|a| a.alias.as_bytes().eq_ignore_ascii_case(alias))
            .map_or(0, |a| a.number)
    }

    /// `hb_rddGetAliasNumber()`: a number, a letter A–K, `M` (65535) or
    /// an alias of an open area; `None` when the alias is unknown.
    pub fn alias_number(&self, alias: &[u8]) -> Option<u16> {
        let start = alias.iter().position(|c| *c != b' ').unwrap_or(alias.len());
        let text = &alias[start..];
        let first = *text.first()?;
        if first.is_ascii_digit() {
            let digits = text.iter().take_while(|c| c.is_ascii_digit()).fold(0i64, |n, c| {
                (n * 10 + i64::from(c - b'0')).min(i64::from(u32::MAX))
            });
            return Some(digits.clamp(0, i64::from(MAX_AREA)) as u16);
        }
        if text.len() == 1 || text[1] == b' ' {
            let upper = first.to_ascii_uppercase();
            if (b'A'..=b'K').contains(&upper) {
                return Some(u16::from(upper - b'A' + 1));
            }
            if upper == b'M' {
                return Some(MAX_AREA);
            }
        }
        match self.find_alias(text) {
            0 => None,
            number => Some(number),
        }
    }

    /// Whether opening the file at `path` conflicts with a table open in
    /// another area: either of them exclusive. The operating system
    /// refuses this on Windows; here it is checked everywhere so that
    /// programs behave the same (DOS error 32, sharing violation).
    pub fn in_use(&self, path: &std::path::Path, exclusive: bool) -> bool {
        self.areas
            .values()
            .any(|a| a.path == path && (exclusive || !a.shared))
    }

    /// Inserts an opened area under its number and selects it.
    pub fn insert(&mut self, area: Area) {
        self.current = area.number;
        self.areas.insert(area.number, area);
    }

    /// Takes an area out of the table.
    pub fn take(&mut self, number: u16) -> Option<Area> {
        self.areas.remove(&number)
    }

    /// Takes the current area out of the table (`hb_rddReleaseCurrentArea()`
    /// before the close); the number stays selected.
    pub fn take_current(&mut self) -> Option<Area> {
        self.areas.remove(&self.current)
    }

    /// The next area `hb_rddCloseAll()` closes: parents go before their
    /// children.
    pub fn next_to_close(&self) -> Option<u16> {
        let is_child = |number: &u16| {
            self.areas
                .values()
                .any(|a| a.relations.iter().any(|r| r.child == *number))
        };
        self.areas
            .keys()
            .find(|n| !is_child(n))
            .or_else(|| self.areas.keys().next())
            .copied()
    }

    pub fn numbers(&self) -> Vec<u16> {
        self.areas.keys().copied().collect()
    }

    pub fn is_empty(&self) -> bool {
        self.areas.is_empty()
    }

    /// Finds again which relations close a circle over older ones; returns
    /// whether relation `id` is one of them.
    pub fn mark_circles(&mut self, id: u64) -> bool {
        let mut links: Vec<(u64, u16, u16)> = self
            .areas
            .values()
            .flat_map(|a| a.relations.iter().map(|r| (r.id, a.number, r.child)))
            .collect();
        links.sort_unstable();
        let mut open: Vec<(u16, u16)> = Vec::new();
        let mut circular = Vec::new();
        for (link, parent, child) in links {
            let mut reached = vec![child];
            let mut next = 0;
            while let Some(&from) = reached.get(next) {
                for &(_, to) in open.iter().filter(|(p, _)| *p == from) {
                    if !reached.contains(&to) {
                        reached.push(to);
                    }
                }
                next += 1;
            }
            if reached.contains(&parent) {
                circular.push(link);
            } else {
                open.push((parent, child));
            }
        }
        for relation in self.areas.values_mut().flat_map(|a| &mut a.relations) {
            relation.circular = circular.contains(&relation.id);
        }
        circular.contains(&id)
    }

    pub fn new_relation_id(&mut self) -> u64 {
        self.last_relation += 1;
        self.last_relation
    }

    /// Values the areas hold (filter, LOCATE and relation blocks), roots for the
    /// garbage collector.
    pub fn values(&self) -> Vec<Value> {
        let mut values = Vec::new();
        for area in self.areas.values() {
            area_values(area, &mut values);
        }
        values
    }
}

/// The values one area holds.
pub fn area_values(area: &Area, values: &mut Vec<Value>) {
    if let Some((block, _)) = &area.filter {
        values.push(block.clone());
    }
    values.extend(area.relations.iter().map(|r| r.block.clone()));
    let scope = &area.locate;
    values.extend(scope.for_block.iter().cloned());
    values.extend(scope.while_block.iter().cloned());
    values.extend(scope.record.iter().cloned());
    for bag in area.bags() {
        for t in 0..bag.tag_count() {
            let state = bag.tag_at(t);
            values.push(state.key_block.clone());
            values.extend(state.for_block.iter().cloned());
            values.extend(state.scope_top.item.iter().cloned());
            values.extend(state.scope_bottom.item.iter().cloned());
        }
    }
    if let Some(cond) = &area.ord_cond {
        values.extend(cond.values().cloned());
    }
}
