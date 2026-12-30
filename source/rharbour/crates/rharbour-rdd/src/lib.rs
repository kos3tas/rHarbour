//! Database drivers (RDD): the table of work areas and the DBF driver.
//!
//! Follows xHarbour's `source/rdd/` (`wacore.c`, `wafunc.c`,
//! `workarea.c`, `dbf1.c`) at commit `13f796c`. The work area operations
//! that evaluate codeblocks (SET FILTER, `DbEval()`, LOCATE) need the
//! virtual machine; it builds them from the primitives of this crate.

mod dbf;
pub mod bag;
pub mod cdx;
pub mod memo;
pub mod ntx;
pub mod tagtree;
mod workareas;

pub use dbf::{
    default_alias, driver_error, full_path, index_file_name, lock_scheme, table_file_name,
    is_text_driver, text_file_name, upper_tag, Area, Delimiters, Field, FieldSpec, FieldType, KeyVals, LockMethod, NewOrder, OpenParams,
    OrdCond, RelMove, Relation, Scope, SeekState, SortField, TextParams, UniqueMove,
};
pub use memo::{FieldCtx, MemoConfig};
pub use ntx::{KeyScope, NtxIndex, Tag, TagState};
pub use workareas::{area_values, DriverMemo, NtxConfig, Workareas, DRIVERS, MAX_AREA, TEXT_DRIVERS};

use rharbour_runtime::error::{description, flags, severity, RtError};

/// Subcodes of the DBCMD subsystem (`EDBCMD_*` in `include/hbapirdd.h`).
pub mod dbcmd {
    pub const SEEK_BADPARAMETER: u16 = 1001;
    pub const NOALIAS: u16 = 1002;
    pub const NOVAR: u16 = 1003;
    pub const USE_BADPARAMETER: u16 = 1005;
    pub const REL_BADPARAMETER: u16 = 1006;
    pub const FIELDNAME_BADPARAMETER: u16 = 1009;
    pub const BADALIAS: u16 = 1010;
    pub const DUPALIAS: u16 = 1011;
    pub const DBCMDBADPARAMETER: u16 = 1014;
    pub const BADPARAMETER: u16 = 1015;
    pub const INFOBADPARAMETER: u16 = 1032;
    pub const ORDLSTADD_BADPARAMETER: u16 = 1008;
    pub const DBINFOBADPARAMETER: u16 = 1034;
    pub const DBFILEPUTBADPARAMETER: u16 = 1041;
    pub const DBFILEGETBADPARAMETER: u16 = 1042;
    pub const NOTABLE: u16 = 2001;
    pub const EVAL_BADPARAMETER: u16 = 2019;
}

/// Subcodes of the DBF drivers (`EDBF_*` in `include/hbdbferr.h`).
pub mod edbf {
    pub const UNSUPPORTED: u16 = 1000;
    pub const OPEN_DBF: u16 = 1001;
    pub const OPEN_MEMO: u16 = 1002;
    pub const OPEN_INDEX: u16 = 1003;
    pub const CREATE_DBF: u16 = 1004;
    pub const CREATE_MEMO: u16 = 1005;
    pub const CREATE_INDEX: u16 = 1006;
    pub const READ: u16 = 1010;
    pub const WRITE: u16 = 1011;
    pub const CORRUPT: u16 = 1012;
    pub const DATATYPE: u16 = 1020;
    pub const DATAWIDTH: u16 = 1021;
    pub const UNLOCKED: u16 = 1022;
    pub const SHARED: u16 = 1023;
    pub const APPENDLOCK: u16 = 1024;
    pub const READONLY: u16 = 1025;
    pub const INVALIDKEY: u16 = 1026;
    pub const LIMITEXCEEDED: u16 = 1027;
    pub const LOCK: u16 = 1038;
    pub const INVALIDORDER: u16 = 1050;
    pub const NOTCUSTOM: u16 = 1052;
    pub const INVALIDFOR: u16 = 1053;
    pub const MEMOTYPE: u16 = 1056;
    pub const NOTINDEXED: u16 = 1201;
}

/// `hb_errRT_DBCMD()`: an error of the DBCMD subsystem; "work area not in
/// use" can be defaulted.
pub fn dbcmd_error(gen_code: u16, sub_code: u16, operation: &str) -> RtError {
    use rharbour_runtime::error::gen;
    let flags = if gen_code == gen::NOTABLE {
        flags::CAN_DEFAULT
    } else {
        0
    };
    dbcmd_error_ext(gen_code, sub_code, operation, flags)
}

/// `hb_errRT_DBCMD_Ext()`: a DBCMD error with the given flags.
pub fn dbcmd_error_ext(gen_code: u16, sub_code: u16, operation: &str, flags: u8) -> RtError {
    RtError {
        gen_code,
        subsystem: "DBCMD",
        sub_code,
        description: description(gen_code).into(),
        operation: operation.into(),
        args: Vec::new(),
        flags,
        severity: severity::ERROR,
        os_code: 0,
        file_name: "".into(),
        result: None,
        native: None,
    }
}

/// `hb_dbfGetEGcode()`: the generic code of a DBF subcode.
pub fn eg_code(sub_code: u16) -> u16 {
    use rharbour_runtime::error::gen;
    match sub_code {
        edbf::OPEN_DBF => gen::OPEN,
        edbf::CREATE_DBF => gen::CREATE,
        edbf::READ => gen::READ,
        edbf::WRITE => gen::WRITE,
        edbf::CORRUPT => gen::CORRUPTION,
        edbf::DATATYPE => gen::DATATYPE,
        edbf::DATAWIDTH => gen::DATAWIDTH,
        edbf::UNLOCKED => gen::UNLOCKED,
        edbf::SHARED => gen::SHARED,
        edbf::APPENDLOCK => gen::APPENDLOCK,
        edbf::LOCK => gen::LOCK,
        edbf::READONLY => gen::READONLY,
        _ => gen::UNSUPPORTED,
    }
}

/// `hb_rddVerifyAliasName()`: a letter or `_`, then letters, digits and
/// `_`; trailing spaces are ignored.
pub fn valid_alias(alias: &[u8]) -> bool {
    let trimmed = alias.trim_ascii_end();
    match trimmed.first() {
        Some(c) if c.is_ascii_alphabetic() || *c == b'_' => trimmed[1..]
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || *c == b'_'),
        _ => false,
    }
}
