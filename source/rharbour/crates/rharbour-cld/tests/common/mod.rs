//! Runs a program with the debugger on a screen in memory with typed keys.

#![allow(dead_code)]

use rharbour_runtime::codepage::{self, Codepage};
use rharbour_runtime::gt::{key, Cell, Device, Gt};
use rharbour_vm::Exit;
use std::cell::RefCell;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;

const ROWS: usize = 25;
const COLS: usize = 80;

pub const F1: i32 = key::F[0];
pub const F2: i32 = key::F[1];
pub const F3: i32 = key::F[2];
pub const F4: i32 = key::F[3];
pub const F5: i32 = key::F[4];
pub const F6: i32 = key::F[5];
pub const F7: i32 = key::F[6];
pub const F8: i32 = key::F[7];
pub const F9: i32 = key::F[8];
pub const F10: i32 = key::F[9];
pub const ALT_X: i32 = key::ALT_LETTERS[23];

/// What the screen shows at the moment.
#[derive(Clone)]
pub struct Shot {
    rows: Vec<Vec<(char, u8)>>,
}

impl Shot {
    pub fn row(&self, row: usize) -> String {
        self.rows[row].iter().map(|(ch, _)| ch).collect()
    }

    pub fn text(&self) -> String {
        let rows = (0..ROWS).map(|row| self.row(row).trim_end().to_string());
        rows.collect::<Vec<_>>().join("\n")
    }

    pub fn color(&self, row: usize, col: usize) -> u8 {
        self.rows[row][col].1
    }

    /// The line of the source that is highlighted as the next one,
    /// with or without a breakpoint.
    pub fn stands_at(&self) -> String {
        // Lists above the source have such a row, too.
        let row = (1..ROWS - 1).rev().find(|row| matches!(self.color(*row, 1), 0x1F | 0x1E));
        let row = row.unwrap_or_else(|| panic!("no active line:\n{}", self.text()));
        self.row(row).trim_matches(['│', '║', ' ']).to_string()
    }

    #[track_caller]
    pub fn has(&self, text: &str) -> &Self {
        assert!(self.text().contains(text), "`{text}` is not in\n{}", self.text());
        self
    }

    #[track_caller]
    pub fn lacks(&self, text: &str) -> &Self {
        assert!(!self.text().contains(text), "`{text}` is in\n{}", self.text());
        self
    }
}

#[derive(Default)]
struct Log {
    keys: Vec<i32>,
    next: usize,
    /// The screen when each key was read.
    shots: Vec<Shot>,
}

struct Fake {
    log: Rc<RefCell<Log>>,
    screen: Shot,
}

impl Device for Fake {
    fn name(&self) -> &'static str {
        "FAKE"
    }
    fn description(&self) -> &'static str {
        "Screen of a test"
    }
    fn size(&self) -> (i32, i32) {
        (ROWS as i32, COLS as i32)
    }
    fn init(&mut self, _: &mut dyn Write, _: &Codepage) -> io::Result<Option<(Vec<Cell>, i32, i32)>> {
        Ok(None)
    }
    fn put(&mut self, _: &mut dyn Write, row: i32, col: i32, cells: &[Cell], page: &Codepage) -> io::Result<()> {
        for (i, cell) in cells.iter().enumerate() {
            let ch = char::from_u32(u32::from(page.to_unicode(cell.ch))).unwrap_or(' ');
            self.screen.rows[row as usize][col as usize + i] = (ch, cell.color);
        }
        Ok(())
    }
    fn cursor(&mut self, _: &mut dyn Write, _: i32, _: i32, _: i32) -> io::Result<()> {
        Ok(())
    }
    fn flush(&mut self, _: &mut dyn Write) -> io::Result<()> {
        Ok(())
    }
    fn read_key(&mut self, wait_ms: Option<u64>, _: &Codepage) -> Option<i32> {
        // A look without waiting finds nothing.
        wait_ms?;
        let mut log = self.log.borrow_mut();
        let key = log.keys.get(log.next).copied();
        log.next += 1;
        log.shots.push(self.screen.clone());
        // A program that asks for more keys than there are ends.
        assert!(log.next < log.keys.len() + 50, "the program does not end:\n{}", self.screen.text());
        Some(key.unwrap_or(ALT_X))
    }
    fn bell(&mut self, _: &mut dyn Write) -> io::Result<()> {
        Ok(())
    }
    fn exit(&mut self, _: &mut dyn Write) -> io::Result<()> {
        Ok(())
    }
}

pub struct Session {
    pub shots: Vec<Shot>,
    pub exit: Exit,
    /// Keys nobody asked for.
    pub unread: usize,
}

/// One step of a test: a text to type or a key.
pub enum Type {
    Text(&'static str),
    Key(i32),
}

impl From<&'static str> for Type {
    fn from(text: &'static str) -> Self {
        Type::Text(text)
    }
}

impl From<i32> for Type {
    fn from(key: i32) -> Self {
        Type::Key(key)
    }
}

#[macro_export]
macro_rules! keys {
    ($($key:expr),* $(,)?) => { vec![$($crate::common::Type::from($key)),*] };
}

pub fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("rharbour-cld-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

pub fn compile(path: &Path) -> rharbour_bytecode::Module {
    let mut sources = rharbour_source::SourceMap::new();
    let mut diagnostics = rharbour_diagnostics::Diagnostics::new();
    let id = sources.load(path).unwrap();
    let options = rharbour_pp::Options::default();
    let output = rharbour_pp::preprocess(&mut sources, id, &options, &mut diagnostics);
    let ast = rharbour_syntax::parse(&sources, &output.stream, "TEST", &mut diagnostics);
    let hir = rharbour_sema::analyze(&sources, &ast, &mut diagnostics);
    assert!(!diagnostics.has_errors(), "{}", diagnostics.render(&sources));
    let mut module = rharbour_bytecode::generate(&rharbour_ir::lower(&hir), "test.prg");
    module.debug = Some(Box::new(rharbour_compiler::debug_info(&hir, &sources)));
    module
}

/// Runs `source`. `shots[n]` of the answer is the screen when key number
/// `n` was read; the characters of a text are keys, too.
pub fn debug(name: &str, source: &str, at_start: bool, steps: Vec<Type>) -> Session {
    let path = folder(name).join("test.prg");
    std::fs::write(&path, source).unwrap();
    let main = compile(&path);
    let mut vm = rharbour_vm::Vm::new(&main);
    vm.set_macro_compiler(rharbour_compiler::compile_macro);
    for module in rharbour_compiler::library() {
        vm.add_library(module);
    }
    let mut keys = Vec::new();
    for step in steps {
        match step {
            Type::Text(text) => keys.extend(text.chars().map(|ch| match ch {
                '\n' => key::ENTER,
                ch => ch as i32,
            })),
            Type::Key(key) => keys.push(key),
        }
    }
    let count = keys.len();
    let log = Rc::new(RefCell::new(Log {
        keys,
        ..Log::default()
    }));
    vm.gt = Gt::device(Box::new(Fake {
        log: log.clone(),
        screen: Shot {
            rows: vec![vec![(' ', 7); COLS]; ROWS],
        },
    }));
    vm.gt.page = codepage::default_page();
    rharbour_cld::attach(&mut vm, at_start);
    let exit = vm.run(&mut io::sink());
    drop(vm);
    let log = log.borrow();
    Session {
        shots: log.shots.clone(),
        exit,
        unread: count.saturating_sub(log.next),
    }
}
