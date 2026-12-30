//! Intermediate representation: per-function control flow graphs of basic
//! blocks holding stack-machine instructions over numbered slots.

mod lower;
mod validate;

pub use lower::lower;
pub use rharbour_sema::hir::{BinaryOp, Phase, UnaryOp, Var};
pub use validate::validate;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BlockId(pub u32);

#[derive(Clone, Debug, PartialEq)]
pub enum Inst {
    PushNil,
    /// Pushes the return register: the result of the last statement call
    /// (the value of a bare RETURN, as in xHarbour).
    PushReturn,
    PushLogical(bool),
    PushInt(i64),
    /// Date constant (julian day).
    PushDate(i32),
    PushDouble {
        value: f64,
        width: u16,
        decimals: u16,
    },
    PushString(Vec<u8>),
    /// Pushes the value of a variable.
    Load(Var),
    /// Pops the top value into a variable.
    Store(Var),
    /// Pushes a reference to a variable (`@var` argument).
    PushRef(Var),
    /// Pushes a reference to the function of an upper-case name.
    PushFunc(String),
    /// Pushes a new codeblock of function `func` sharing the given slots.
    MakeBlock {
        func: u32,
        captures: Vec<u16>,
    },
    /// Creates a PRIVATE (or PUBLIC) variable.
    MemvarCreate {
        name: String,
        public: bool,
    },
    /// Creates a PRIVATE variable from argument `index` (PARAMETERS).
    MemvarParam {
        name: String,
        index: u16,
    },
    Dup,
    /// Duplicates the two top values.
    Dup2,
    Pop,
    /// Pops `n` values and pushes an array of them.
    ArrayNew(u32),
    /// Pushes an array of the arguments beyond the declared parameters.
    PushParams {
        by_ref: bool,
    },
    /// Pops a string, evaluates it as a list of expressions and pushes an
    /// array of the values.
    MacroList,
    /// Pops a value and adds it to the array below it.
    ListAdd,
    /// Pops an array and adds its items to the array below it.
    ListJoin,
    /// Pops an array and calls the function with its items as arguments.
    CallList(String),
    /// Pops an array and the object below it and sends the message.
    SendList(String),
    /// Pops an array and the string below it and calls the function the
    /// string names.
    MacroCallList,
    /// Pops an array and the base below it, indexes the base with all but
    /// the last item and pushes the result and that last item.
    IndexList,
    /// Pops base and index; pushes `base[index]`.
    Index,
    /// Pops value, base and index (index on top) and stores the value.
    IndexStore,
    /// Pops base, index and value (value on top), stores the value and
    /// pushes it back.
    IndexStoreKeep,
    Unary(UnaryOp),
    /// `++` (true) or `--` (false) of the top value.
    IncDec(bool),
    /// Any binary operator except `.AND.`/`.OR.`, which lower to branches.
    Binary(BinaryOp),
    /// FOR loop test: pops counter, end and step; pushes `counter <= end`
    /// for a non-negative step, otherwise `counter >= end`.
    ForTest,
    /// SWITCH test: pops the value and pushes whether it is the integer
    /// constant (a one-character string compares its code); another value
    /// is a runtime error.
    SwitchCase(i64),
    /// Calls a function by upper-case symbol name; pushes its result.
    Call {
        name: String,
        argc: u16,
    },
    /// Sends a message to the object below the arguments; pushes the result.
    Send {
        name: String,
        argc: u16,
    },
    /// Ends the innermost BEGIN SEQUENCE or TRY normally.
    SeqEnd,
    /// Ends code guarded by a FINALLY section normally.
    GuardEnd,
    /// Ends a FINALLY section, resuming a delayed BREAK or RETURN.
    EndFinally,
    /// Pops a string, compiles and evaluates it as an expression.
    MacroPush,
    /// Pops a value and the string below it, assigns the value to what the
    /// string names and pushes the value back.
    MacroPop,
    /// Calls the function named by the string below the `argc` arguments.
    MacroCall(u16),
    /// Text substitution of `&name` in a string literal.
    MacroText,
    /// Pops the name of a PRIVATE or PUBLIC variable to create.
    MacroDeclare {
        public: bool,
    },
    /// Pushes the number of the current work area.
    PushArea,
    /// Selects the work area an alias identifier names.
    SelectAlias(String),
    /// Pops a work area number or alias and selects it.
    SelectArea,
    /// Pops a value and the work area number below it, selects that work
    /// area and pushes the value back.
    SwapArea,
    /// Pops an alias value and pushes the named field of its work area
    /// (or memvar, for the alias `"M"`).
    LoadAliased(String),
    /// Pops a value and the alias value below it, assigns the field and
    /// pushes the value back.
    StoreAliased(String),
    /// Marks the source line of the following instructions.
    Line(u32),
}

impl Inst {
    /// Values popped and pushed by the instruction.
    pub fn stack_effect(&self) -> (u32, u32) {
        match self {
            Inst::PushNil
            | Inst::PushReturn
            | Inst::PushLogical(_)
            | Inst::PushInt(_)
            | Inst::PushDate(_)
            | Inst::PushDouble { .. }
            | Inst::PushString(_)
            | Inst::Load(_)
            | Inst::PushRef(_)
            | Inst::PushFunc(_)
            | Inst::PushParams { .. }
            | Inst::MakeBlock { .. }
            | Inst::PushArea => (0, 1),
            Inst::SelectAlias(_) => (0, 0),
            Inst::SelectArea => (1, 0),
            Inst::SwapArea | Inst::StoreAliased(_) => (2, 1),
            Inst::LoadAliased(_) => (1, 1),
            Inst::Store(_) | Inst::Pop => (1, 0),
            Inst::MemvarCreate { .. } | Inst::MemvarParam { .. } => (0, 0),
            Inst::Dup => (1, 2),
            Inst::Dup2 => (2, 4),
            Inst::ArrayNew(n) => (*n, 1),
            Inst::Index => (2, 1),
            Inst::IndexStore => (3, 0),
            Inst::IndexStoreKeep => (3, 1),
            Inst::Unary(_) | Inst::IncDec(_) | Inst::SwitchCase(_) => (1, 1),
            Inst::Binary(_) => (2, 1),
            Inst::ForTest => (3, 1),
            Inst::Call { argc, .. } => (u32::from(*argc), 1),
            Inst::Send { argc, .. } | Inst::MacroCall(argc) => (u32::from(*argc) + 1, 1),
            Inst::MacroPush | Inst::MacroText | Inst::MacroList | Inst::CallList(_) => (1, 1),
            Inst::ListAdd | Inst::ListJoin | Inst::SendList(_) | Inst::MacroCallList => (2, 1),
            Inst::IndexList => (2, 2),
            Inst::MacroPop => (2, 1),
            Inst::MacroDeclare { .. } => (1, 0),
            Inst::Line(_) | Inst::SeqEnd | Inst::GuardEnd | Inst::EndFinally => (0, 0),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Terminator {
    Jump(BlockId),
    /// Pops a logical value; a non-logical value is a runtime error.
    Branch {
        then_block: BlockId,
        else_block: BlockId,
    },
    /// Pops the return value.
    Return,
    /// Starts a BEGIN SEQUENCE (or TRY) and continues in `body`; a BREAK
    /// continues in `recover` with its value pushed.
    SeqBegin {
        body: BlockId,
        recover: BlockId,
        is_try: bool,
    },
    /// Guards the code from `body` up to `Inst::GuardEnd` with the FINALLY
    /// section `finally`.
    GuardBegin {
        body: BlockId,
        finally: BlockId,
        /// QUIT runs the section, too.
        always: bool,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub insts: Vec<Inst>,
    pub term: Terminator,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Function {
    pub name: String,
    pub is_static: bool,
    pub phase: Phase,
    pub param_count: u16,
    /// Number of slots including parameters.
    pub slot_count: u16,
    /// Slots of the captured variables of a codeblock.
    pub captures: Vec<u16>,
    pub line: u32,
    /// Block 0 is the entry block.
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    /// The first function is the entry point.
    pub functions: Vec<Function>,
    pub static_count: u32,
    /// Static slot and upper-case name of each GLOBAL variable.
    pub globals: Vec<(u32, String)>,
    pub thread_statics: Vec<u32>,
    /// Function run before the entry point to initialize statics.
    pub init: Option<u32>,
}
