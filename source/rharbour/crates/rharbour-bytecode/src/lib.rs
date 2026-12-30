//! rHarbour bytecode: a flat stack-machine instruction stream per function,
//! generated from the IR, stored in `.rbc` files and checked by a verifier
//! before the VM runs it.

mod codegen;
mod format;
mod verify;

pub use codegen::generate;
pub use rharbour_ir::Phase;
pub use format::{
    decode, decode_hrb, encode, encode_hrb, is_hrb, FormatError, FORMAT_VERSION, HRB_SIGNATURE, MAGIC,
};
pub use verify::{verify, VerifyError};

/// One instruction. Jump targets are instruction indexes within the function.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    PushNil,
    /// Pushes the return register: the result of the last call made as a
    /// statement (`hb_stackReturnItem()`), the value of a bare RETURN.
    PushReturn,
    PushLogical(bool),
    /// Integer constant; its display width follows `hb_vmCalcIntWidth`.
    PushInt(i64),
    /// Date constant (julian day).
    PushDate(i32),
    PushDouble {
        value: f64,
        width: u16,
        decimals: u16,
    },
    /// Index into the module string table.
    PushString(u32),
    /// Pushes a local slot; a shared slot is read through its cell.
    LoadLocal(u16),
    /// Pops into a local slot; a shared slot is written through its cell.
    StoreLocal(u16),
    LoadStatic(u32),
    StoreStatic(u32),
    /// Pushes the memvar named by symbol; error 1003 if it does not exist.
    LoadMemvar(u32),
    /// Pops into the memvar named by symbol, creating a PRIVATE variable
    /// of the current function if none exists.
    StoreMemvar(u32),
    /// Pushes an undeclared variable: the field of that name in the
    /// current work area, otherwise the memvar (error 1003 if neither).
    LoadVar(u32),
    /// Pushes a field of the current work area.
    LoadField(u32),
    /// Pops into a field of the current work area.
    StoreField(u32),
    /// Pushes a field of the work area named by the alias symbol.
    LoadAliasedField {
        alias: u32,
        field: u32,
    },
    /// Pops into a field of the work area named by the alias symbol.
    StoreAliasedField {
        alias: u32,
        field: u32,
    },
    /// `alias field →` value: the alias is a work area number or name;
    /// the names `"M"`/`"MEMVAR"` and `"FIELD"` keep their meaning.
    LoadAliasedVar(u32),
    /// `alias value → value`: assigns the field (or memvar) and keeps
    /// the value.
    StoreAliasedVar(u32),
    /// Pushes the number of the current work area.
    PushArea,
    /// Selects the work area named by the alias symbol.
    SelectAlias(u32),
    /// Pops a work area number or alias and selects it.
    SelectArea,
    /// `area value → value`: selects the work area number below the value.
    SwapArea,
    /// Pushes a reference to a variable (`@var` argument).
    RefLocal(u16),
    RefStatic(u32),
    RefMemvar(u32),
    /// Pushes a new codeblock of function `func`; the listed local slots
    /// become shared cells that fill the block's capture slots.
    MakeBlock {
        func: u32,
        captures: Vec<u16>,
    },
    /// Creates a PRIVATE variable named by symbol, initially NIL.
    MemvarPrivate(u32),
    /// Creates a PUBLIC variable named by symbol unless one exists.
    MemvarPublic(u32),
    /// Creates a PRIVATE variable holding argument `index` (PARAMETERS).
    MemvarParam {
        symbol: u32,
        index: u16,
    },
    Dup,
    Dup2,
    Pop,
    /// Pops `n` values into a new array.
    ArrayNew(u32),
    /// Pushes a new array of the arguments of the function beyond its
    /// declared parameters (`...`), as references where they were passed
    /// so when `by_ref`.
    PushParams {
        by_ref: bool,
    },
    /// `text → array`: evaluates a macro as a list of expressions
    /// (`f( &cList )`).
    MacroList,
    /// `array value → array`: adds a value at the end.
    ListAdd,
    /// `array array → array`: adds the items of the second one.
    ListJoin,
    /// `array → value`: calls the function named by symbol with the items
    /// of the array as its arguments.
    CallList(u32),
    /// `object array → value`: sends a message with the items as arguments.
    SendList(u32),
    /// `text array → value`: [`Op::MacroCall`] with the items as arguments.
    MacroCallList,
    /// `base array → base' index`: indexes with every item but the last
    /// one, which stays on the stack for the instruction that follows.
    IndexList,
    /// `base index → base[index]`.
    Index,
    /// `value base index →` stores the element.
    IndexStore,
    /// `base index value → value` stores the element.
    IndexStoreKeep,
    Negate,
    /// `++` (true) or `--` (false) of the top value.
    IncDec(bool),
    Not,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    Equal,
    ExactEqual,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    InString,
    BitAnd,
    BitOr,
    BitXor,
    ShiftLeft,
    ShiftRight,
    ForTest,
    /// SWITCH test of the top value against an integer constant.
    SwitchCase(i64),
    /// Pushes a reference to the function named by symbol `symbol`
    /// (`@name()`).
    PushFunc(u32),
    /// Calls the function named by symbol `symbol` with `argc` arguments.
    Call {
        symbol: u32,
        argc: u16,
    },
    Line(u32),
    /// Sends message `symbol` to the object below the `argc` arguments
    /// (`obj:name( args )`; an assignment `obj:name := v` sends `_NAME`).
    Send {
        symbol: u32,
        argc: u16,
    },
    /// Starts a BEGIN SEQUENCE (or TRY, which also makes the error block
    /// BREAK). A BREAK continues at `recover` with its value pushed.
    SeqBegin {
        recover: u32,
        is_try: bool,
    },
    /// Ends the innermost sequence normally.
    SeqEnd,
    /// Guards the code up to [`Op::GuardEnd`] with a FINALLY section at
    /// `finally`: a BREAK or RETURN runs it before it goes on.
    /// With `always` QUIT runs it, too (ALWAYS of Harbour).
    GuardBegin { finally: u32, always: bool },
    /// Ends the guarded code normally; the FINALLY section follows.
    GuardEnd,
    /// Ends a FINALLY section: resumes the BREAK or RETURN it delayed.
    EndFinally,
    /// `&expr`: pops a string, compiles and evaluates it, pushes the value.
    MacroPush,
    /// `&expr := value`: pops the value and the string below it, assigns,
    /// pushes the value back.
    MacroPop,
    /// `&expr( args )`: calls the function named by the string below the
    /// arguments.
    MacroCall(u16),
    /// Replaces `&name` in a string literal by the value of memvar `name`.
    MacroText,
    /// `PRIVATE &expr` / `PUBLIC &expr`: pops the name of a new memvar.
    MacroDeclare {
        public: bool,
    },
    Jump(u32),
    /// Pops a logical value and jumps when it is false.
    JumpFalse(u32),
    /// Pops the return value and leaves the function.
    Return,
}

impl Op {
    /// Values popped and pushed.
    pub fn stack_effect(&self) -> (u32, u32) {
        match self {
            Op::PushNil
            | Op::PushReturn
            | Op::PushLogical(_)
            | Op::PushInt(_)
            | Op::PushDate(_)
            | Op::PushDouble { .. }
            | Op::PushString(_)
            | Op::LoadLocal(_)
            | Op::LoadStatic(_)
            | Op::LoadMemvar(_)
            | Op::RefLocal(_)
            | Op::RefStatic(_)
            | Op::RefMemvar(_)
            | Op::MakeBlock { .. }
            | Op::PushFunc(_)
            | Op::PushParams { .. }
            | Op::LoadVar(_)
            | Op::LoadField(_)
            | Op::LoadAliasedField { .. }
            | Op::PushArea => (0, 1),
            Op::StoreField(_) | Op::StoreAliasedField { .. } | Op::SelectArea => (1, 0),
            Op::LoadAliasedVar(_) => (1, 1),
            Op::StoreAliasedVar(_) | Op::SwapArea => (2, 1),
            Op::SelectAlias(_) => (0, 0),
            Op::StoreLocal(_)
            | Op::StoreStatic(_)
            | Op::StoreMemvar(_)
            | Op::Pop
            | Op::JumpFalse(_)
            | Op::Return => (1, 0),
            Op::MemvarPrivate(_) | Op::MemvarPublic(_) | Op::MemvarParam { .. } => (0, 0),
            Op::Dup => (1, 2),
            Op::Dup2 => (2, 4),
            Op::ArrayNew(n) => (*n, 1),
            Op::Index => (2, 1),
            Op::IndexStore => (3, 0),
            Op::IndexStoreKeep => (3, 1),
            Op::Negate | Op::IncDec(_) | Op::Not => (1, 1),
            Op::Add
            | Op::Sub
            | Op::Mul
            | Op::Div
            | Op::Mod
            | Op::Pow
            | Op::Equal
            | Op::ExactEqual
            | Op::NotEqual
            | Op::Less
            | Op::LessEqual
            | Op::Greater
            | Op::GreaterEqual
            | Op::InString
            | Op::BitAnd
            | Op::BitOr
            | Op::BitXor
            | Op::ShiftLeft
            | Op::ShiftRight => (2, 1),
            Op::ForTest => (3, 1),
            Op::SwitchCase(_) => (1, 1),
            Op::Call { argc, .. } => (u32::from(*argc), 1),
            Op::Send { argc, .. } => (u32::from(*argc) + 1, 1),
            Op::MacroCall(argc) => (u32::from(*argc) + 1, 1),
            Op::MacroPush | Op::MacroText | Op::MacroList | Op::CallList(_) => (1, 1),
            Op::ListAdd | Op::ListJoin | Op::SendList(_) | Op::MacroCallList => (2, 1),
            Op::IndexList => (2, 2),
            Op::MacroPop => (2, 1),
            Op::MacroDeclare { .. } => (1, 0),
            Op::Line(_)
            | Op::Jump(_)
            | Op::SeqBegin { .. }
            | Op::SeqEnd
            | Op::GuardBegin { .. }
            | Op::GuardEnd
            | Op::EndFinally => (0, 0),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Function {
    /// Upper-case name.
    pub name: String,
    pub is_static: bool,
    pub phase: Phase,
    pub param_count: u16,
    /// Parameters plus locals.
    pub slot_count: u16,
    /// For a codeblock: the slot of each captured variable, in the order
    /// of `captures` of [`Op::MakeBlock`].
    pub captures: Vec<u16>,
    /// Line of the declaration.
    pub line: u32,
    pub code: Vec<Op>,
}

/// A compiled module, the content of one `.rbc` file.
#[derive(Clone, Debug, PartialEq)]
pub struct Module {
    /// Source file name shown in error reports (`ProcFile()`).
    pub source_name: String,
    /// Code page of the string constants, selected when the program
    /// starts (`--codepage`); `None` keeps the default `EN`.
    pub codepage: Option<String>,
    pub strings: Vec<Vec<u8>>,
    /// Upper-case names of called functions and memvars.
    pub symbols: Vec<String>,
    /// Number of STATIC variables.
    pub static_count: u32,
    /// GLOBAL variables: the STATIC slot and the upper-case name; modules
    /// share the variables of the same name.
    pub globals: Vec<(u32, String)>,
    /// STATIC variables every thread has for itself (`THREAD STATIC`).
    pub thread_statics: Vec<u32>,
    /// Function run before the entry point to initialize statics.
    pub init: Option<u32>,
    /// The first function is the entry point.
    pub functions: Vec<Function>,
    pub debug: Option<Box<DebugInfo>>,
}

/// What a debugger needs to know about a module. It is made only for a
/// debugger and with the option `-b`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DebugInfo {
    /// Absolute paths of the source files the functions come from.
    pub files: Vec<String>,
    /// One entry for each function of the module.
    pub functions: Vec<FunctionDebug>,
    /// One entry for each STATIC variable, by its index.
    pub statics: Vec<StaticDebug>,
    /// Code page of the sources, when it is not UTF-8.
    pub source_codepage: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FunctionDebug {
    /// Index into [`DebugInfo::files`].
    pub file: u32,
    /// Upper-case names of the slots: parameters, then locals.
    pub slots: Vec<String>,
    /// Made by the compiler (the initialization of statics): the debugger
    /// never stops there.
    pub hidden: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StaticDebug {
    /// Upper-case name.
    pub name: String,
    /// The function that declares it; `None` for a file-wide STATIC.
    pub function: Option<String>,
}

/// A macro compiled at run time. Function 0 evaluates the expression; for
/// an assignment it takes the assigned value as its only parameter.
#[derive(Clone, Debug, PartialEq)]
pub struct MacroUnit {
    pub module: Module,
    /// The expression is a codeblock literal (`Type()` answers "B").
    pub is_block: bool,
}

/// What a macro is compiled for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MacroKind {
    /// The value of one expression.
    Value,
    /// The target of an assignment.
    Assign,
    /// A list of expressions; the value is an array of them.
    List,
}

/// Compiles the UTF-8 text of a macro. The error is a message for diagnostics only.
pub type MacroCompiler = fn(text: &str, kind: MacroKind) -> Result<MacroUnit, String>;

/// What `hb_compile()`, `hb_compileBuf()` and `hb_compileFromBuf()` give
/// to the compiler.
#[derive(Clone, Debug, Default)]
pub struct CompileRequest {
    /// The source text; without it the files among the arguments are
    /// compiled.
    pub source: Option<Vec<u8>>,
    /// Header files kept in memory: name and text.
    pub headers: Vec<(String, Vec<u8>)>,
    /// The options and file names, without the name of the compiler.
    pub arguments: Vec<String>,
}

/// An error or a warning of the compiler.
#[derive(Clone, Debug, PartialEq)]
pub struct CompileMessage {
    pub is_error: bool,
    /// The number of its code (`E2001` is 2001).
    pub code: u16,
    pub text: String,
    /// The file and the line; no file for the source text of the request.
    pub place: Option<(Option<String>, u32)>,
}

/// One compiled source.
#[derive(Clone, Debug)]
pub struct CompiledSource {
    /// The file it was read from; `None` for the text of the request.
    pub path: Option<std::path::PathBuf>,
    /// `None` when it has errors.
    pub module: Option<Module>,
}

/// The answer of a [`ModuleCompiler`].
#[derive(Clone, Debug, Default)]
pub struct Compiled {
    pub sources: Vec<CompiledSource>,
    pub messages: Vec<CompileMessage>,
    /// The messages as the command line shows them.
    pub report: Vec<u8>,
    /// Texts of `#stdout`.
    pub output: Vec<u8>,
    /// `-gh`: `hb_compile()` writes modules.
    pub writes_modules: bool,
    /// `-s`: only the syntax is checked.
    pub syntax_only: bool,
    /// `-o`: the name or the folder (with a separator at the end) of the
    /// module written.
    pub target: Option<String>,
    /// `-q2`: nothing is shown.
    pub silent: bool,
}

/// Compiles the sources of modules at run time.
pub type ModuleCompiler = fn(request: &CompileRequest) -> Compiled;

impl Module {
    /// Line in effect at instruction `pc` of function `func`.
    pub fn line_at(&self, func: usize, pc: usize) -> u32 {
        let function = &self.functions[func];
        function.code[..pc.min(function.code.len())]
            .iter()
            .rev()
            .find_map(|op| match op {
                Op::Line(line) => Some(*line),
                _ => None,
            })
            .unwrap_or(function.line)
    }
}

#[cfg(test)]
mod tests;
