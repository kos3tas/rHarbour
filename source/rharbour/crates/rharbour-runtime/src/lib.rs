//! Runtime shared by the VM and future native code: values, operators,
//! runtime errors, settings and the built-in function library.

pub mod bytes;
pub mod cipher;
pub mod clock;
pub mod codepage;
pub mod com;
pub mod date;
pub mod disk;
pub mod dynlib;
pub mod error;
pub mod flock;
pub mod fs;
pub mod gt;
pub mod hash;
pub mod inet;
pub mod lang;
pub mod threads;
pub mod tls;
pub mod heap;
pub mod lzss;
pub mod sixcrypt;
pub mod numfmt;
pub mod ole;
pub mod ops;
pub mod pipe;
pub mod pointer;
pub mod printer;
pub mod program;
pub mod pscript;
pub mod regex;
pub mod rtl;
pub mod value;
pub mod zip;

pub use codepage::Codepage;
pub use error::RtError;
pub use hash::Hash;
pub use heap::{ArrayRef, Block, BlockCode, BlockRef, CellRef, HashRef, Heap, Instance, ObjectRef};
pub use value::Value;

use std::io::Write;

/// Runtime settings (the SET system). Only the entries needed so far.
#[derive(Clone, Debug)]
pub struct Settings {
    /// SET DECIMALS, default 2.
    pub decimals: u16,
    /// SET FIXED, default OFF.
    pub fixed: bool,
    /// SET EXACT, default OFF.
    pub exact: bool,
    /// Code page of strings (`HB_SetCodepage()`), default `EN`.
    pub codepage: &'static Codepage,
    /// Console output translation (`HB_SetDispCP()`), if any.
    pub display: Option<Display>,
    /// SET DATE FORMAT, default `mm/dd/yy`.
    pub date_format: Vec<u8>,
    /// SET TIME FORMAT (xHarbour), default `hh:mm:ss.ccc`.
    pub time_format: Vec<u8>,
    /// SET CENTURY, default OFF.
    pub century: bool,
    /// SET EPOCH, default 1900.
    pub epoch: i32,
    /// SET DELETED, default OFF.
    pub deleted: bool,
    /// SET EXCLUSIVE, default ON.
    pub exclusive: bool,
    /// SET SOFTSEEK, default OFF.
    pub softseek: bool,
    /// SET UNIQUE, default OFF.
    pub unique: bool,
    /// SET MBLOCKSIZE (`_SET_MBLOCKSIZE`), default 0.
    pub memo_block_size: i64,
    /// SET MFILEEXT (`_SET_MFILEEXT`), default empty.
    pub memo_ext: Vec<u8>,
    /// `_SET_DBFLOCKSCHEME` (`DB_DBFLOCK_*`, 0 = driver default).
    pub dbf_lock_scheme: i64,
    /// SET AUTOPEN, default ON: USE opens the structural index.
    pub autopen: bool,
    /// SET AUTORDER, default 0: the order selected after the structural
    /// index was opened.
    pub autorder: i64,
    /// Settings of the terminal (`_SET_CONSOLE` …).
    pub term: TermSettings,
    /// The command line and the file of the program.
    pub program: program::Program,
    /// State of the CT functions and of the random numbers.
    pub ct: rtl::CtState,
    /// The language of `hb_LangSelect()`: names of days and months, messages.
    pub language: lang::Language,
    /// The PageScript printing engine (`PS*` functions).
    pub pscript: pscript::Handle,
    /// SETs the runtime keeps but does not act on yet.
    pub more: MoreSets,
    /// `SET PATH` as given; its directories are in [`fs::set_search_path`].
    pub search_path: Vec<u8>,
    /// DosError(): the OS code of the last error launched.
    pub dos_error: u16,
    /// `HB_CompressError()`: the result of the last HB_Compress() or
    /// HB_Uncompress().
    pub compress_error: i32,
}

/// `Set()` values of Clipper 5.3, Harbour and xHarbour that are only kept
/// (`source/vm/set.c`, `hb_setInitialize()`).
#[derive(Clone, Debug)]
pub struct MoreSets {
    pub strict_read: bool,
    pub optimize: bool,
    pub autoshare: i64,
    pub idle_repeat: bool,
    /// `HB_SET_CASE_*`: 0 mixed, 1 lower, 2 upper.
    pub file_case: i64,
    pub dir_case: i64,
    pub dir_separator: u8,
    pub hard_commit: bool,
    pub force_opt: bool,
    pub def_extensions: bool,
    pub eol: Vec<u8>,
    pub trim_file_name: bool,
    pub os_codepage: Vec<u8>,
    pub background_tasks: bool,
    pub background_tick: i64,
    pub error_log: Vec<u8>,
    pub error_log_append: bool,
    pub error_loop: i64,
    pub macro_block_vars: bool,
    pub output_safety: bool,
    pub printer_job: Option<Vec<u8>>,
    pub trace: bool,
    pub trace_file: Vec<u8>,
    pub trace_stack: i64,
    pub workareas_shared: bool,
}

impl Default for MoreSets {
    fn default() -> Self {
        MoreSets {
            strict_read: false,
            optimize: true,
            autoshare: 0,
            idle_repeat: true,
            file_case: 0,
            dir_case: 0,
            dir_separator: std::path::MAIN_SEPARATOR as u8,
            hard_commit: true,
            force_opt: false,
            def_extensions: true,
            eol: if cfg!(windows) { b"\r\n".to_vec() } else { b"\n".to_vec() },
            trim_file_name: false,
            os_codepage: Vec::new(),
            background_tasks: false,
            background_tick: 1000,
            error_log: b"error.log".to_vec(),
            error_log_append: false,
            error_loop: 8,
            macro_block_vars: false,
            output_safety: true,
            printer_job: None,
            trace: true,
            trace_file: b"trace.log".to_vec(),
            trace_stack: 2,
            workareas_shared: false,
        }
    }
}

/// SET values of the console and the keyboard (`source/vm/set.c`).
#[derive(Clone, Debug)]
pub struct TermSettings {
    pub cancel: bool,
    pub debug: bool,
    pub typeahead: i64,
    pub console: bool,
    pub alternate: bool,
    pub alt_file: Option<Vec<u8>>,
    pub device: Vec<u8>,
    pub extra: bool,
    pub extra_file: Option<Vec<u8>>,
    pub printer: bool,
    pub print_file: Option<Vec<u8>>,
    pub margin: i64,
    pub bell: bool,
    pub confirm: bool,
    pub escape: bool,
    pub insert: bool,
    pub exit: bool,
    pub intensity: bool,
    pub scoreboard: bool,
    pub delimiters: bool,
    pub delim_chars: Vec<u8>,
    pub wrap: bool,
    pub message: i64,
    pub mcenter: bool,
    pub scrollbreak: bool,
    pub event_mask: i64,
    pub video_mode: i64,
    /// `_SET_EOF`: Chr(26) at the end of text files (off on Unix).
    pub eof: bool,
}

impl Default for TermSettings {
    fn default() -> Self {
        Self {
            cancel: true,
            debug: false,
            typeahead: gt::keys_default_typeahead(),
            console: true,
            alternate: false,
            alt_file: None,
            device: b"SCREEN".to_vec(),
            extra: false,
            extra_file: None,
            printer: false,
            print_file: None,
            margin: 0,
            bell: false,
            confirm: false,
            escape: true,
            insert: false,
            exit: false,
            intensity: true,
            scoreboard: true,
            delimiters: false,
            delim_chars: b"::".to_vec(),
            wrap: false,
            message: 0,
            mcenter: false,
            scrollbreak: true,
            event_mask: i64::from(gt::key::INKEY_KEYBOARD),
            video_mode: 0,
            eof: !cfg!(unix),
        }
    }
}

/// Where console output is translated to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DisplayTarget {
    Page(&'static Codepage),
    /// rHarbour extension: a UTF-8 terminal.
    Utf8,
}

/// Translation of console output from `host` to `target`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Display {
    pub host: &'static Codepage,
    pub target: DisplayTarget,
}

impl Display {
    pub fn apply(&self, bytes: &[u8]) -> Vec<u8> {
        match self.target {
            DisplayTarget::Page(page) => codepage::translate(bytes, self.host, page),
            DisplayTarget::Utf8 => codepage::to_utf8(self.host, bytes),
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            decimals: 2,
            fixed: false,
            exact: false,
            codepage: codepage::default_page(),
            display: None,
            date_format: b"mm/dd/yy".to_vec(),
            time_format: b"hh:mm:ss.ccc".to_vec(),
            century: false,
            epoch: 1900,
            deleted: false,
            exclusive: true,
            softseek: false,
            unique: false,
            memo_block_size: 0,
            memo_ext: Vec::new(),
            dbf_lock_scheme: 0,
            autopen: true,
            autorder: 0,
            term: TermSettings::default(),
            program: program::Program::default(),
            ct: rtl::CtState::default(),
            language: lang::Language::default(),
            pscript: pscript::Handle::default(),
            more: MoreSets::default(),
            search_path: Vec::new(),
            dos_error: 0,
            compress_error: 0,
        }
    }
}

/// State a built-in function can use.
pub struct Ctx<'a> {
    pub settings: &'a mut Settings,
    pub heap: &'a mut Heap,
    pub out: &'a mut dyn Write,
    /// The arguments as passed, so that a function can store into one
    /// passed by reference (`@var`); the function gets their values.
    pub refs: &'a [Value],
    /// Open files of the file functions.
    pub files: &'a mut fs::Files,
    /// The terminal.
    pub gt: &'a mut gt::Gt,
}

impl Ctx<'_> {
    /// Stores `value` into argument `index` (zero-based) when it was passed
    /// by reference; otherwise does nothing.
    pub fn set_ref(&mut self, index: usize, value: Value) {
        if let Some(Value::Ref(cell)) = self.refs.get(index) {
            self.heap.set_cell(*cell, value);
        }
    }
}

/// Line terminator written by `?`, as on the host operating system.
pub const EOL: &str = if cfg!(windows) { "\r\n" } else { "\n" };

/// Signature of a built-in function.
pub type Builtin = fn(&mut Ctx<'_>, &[Value]) -> Result<Value, RtError>;
