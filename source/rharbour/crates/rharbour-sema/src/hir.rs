//! Resolved program: names are bound to slots and literals are evaluated.

use rharbour_source::Span;
pub use rharbour_syntax::ast::{BinaryOp, Phase, UnaryOp};

#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    /// The first function is the program entry point. Codeblocks and the
    /// static initializer follow the functions of the source.
    pub functions: Vec<Function>,
    /// Number of STATIC variables of the whole module.
    pub static_count: u32,
    /// Static slot and upper-case name of each GLOBAL variable.
    pub globals: Vec<(u32, String)>,
    /// The `THREAD STATIC` variables.
    pub thread_statics: Vec<u32>,
    /// Upper-case name of each STATIC variable and the function that
    /// declares it (`None`: file-wide).
    pub statics: Vec<(String, Option<String>)>,
    /// Function that initializes the statics before the entry point runs.
    pub init: Option<u32>,
}

/// Where a variable lives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Var {
    /// Slot of the current frame: a parameter, LOCAL, codeblock parameter
    /// or captured variable.
    Local(u16),
    /// Module-wide static slot.
    Static(u32),
    /// PRIVATE or PUBLIC variable looked up by upper-case name at run time.
    Memvar(String),
    /// An undeclared name: read as a field of the current work area if it
    /// has one, otherwise as a memvar; assigned as a memvar (xHarbour's
    /// `HB_P_PUSHVARIABLE` and `HB_P_POPVARIABLE`).
    Unknown(String),
    /// A field of the current work area, or of the one an alias
    /// identifier names (`FIELD` declarations, `alias->name`).
    Field {
        alias: Option<String>,
        name: String,
    },
}

/// The work area of an aliased expression `alias->( expr )`.
#[derive(Clone, Debug, PartialEq)]
pub enum Area {
    /// An alias identifier.
    Name(String),
    /// The value of an expression: a number or an alias string.
    Expr(Box<Expr>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FunctionKind {
    Function,
    /// Codeblock body.
    Block,
    /// `(_INITSTATICS)`.
    Init,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Function {
    /// Upper-case symbol name.
    pub name: String,
    pub kind: FunctionKind,
    pub is_static: bool,
    pub phase: Phase,
    pub param_count: u16,
    /// Names of all slots: parameters first, then locals (or captures).
    pub slots: Vec<String>,
    /// For a codeblock: the slot of each captured variable, in the order
    /// of `captures` of [`ExprKind::Block`].
    pub captures: Vec<u16>,
    pub body: Vec<Stmt>,
    pub span: Span,
    pub line: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
    /// One-based source line, used by ProcLine() and error reports.
    pub line: u32,
}

/// A SWITCH CASE constant: an integer (a one-character string as its code,
/// as in xHarbour) or, as Harbour allows, a string of another length.
#[derive(Clone, Debug, PartialEq)]
pub enum SwitchConst {
    Int(i64),
    /// The integer of a one-character string and the string itself.
    Char(i64, Vec<u8>),
    Str(Vec<u8>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum StmtKind {
    Expr(Expr),
    If {
        branches: Vec<(Expr, Vec<Stmt>)>,
        else_branch: Vec<Stmt>,
    },
    While {
        cond: Expr,
        body: Vec<Stmt>,
    },
    /// SWITCH: the value is stored in the hidden local `slot`; the first
    /// equal CASE runs and falls through to the following sections (and
    /// DEFAULT) until EXIT; without a match DEFAULT runs.
    Switch {
        slot: u16,
        value: Expr,
        /// Constant, line of the CASE, statements.
        cases: Vec<(SwitchConst, u32, Vec<Stmt>)>,
        default: Vec<Stmt>,
    },
    /// PRIVATE or PUBLIC: every initializer is evaluated before the
    /// variables are created, as the xHarbour compiler generates it.
    MemvarDecl {
        public: bool,
        vars: Vec<(String, Option<Expr>)>,
    },
    /// PARAMETERS: each argument becomes a PRIVATE variable.
    Parameters(Vec<String>),
    For {
        var: Var,
        start: Expr,
        end: Expr,
        step: Option<Expr>,
        body: Vec<Stmt>,
    },
    Exit,
    Loop,
    Return(Option<Expr>),
    /// `BEGIN SEQUENCE … [RECOVER [USING var] …] END`.
    Sequence {
        body: Vec<Stmt>,
        recover: Option<Handler>,
    },
    /// `TRY … [CATCH [var] …] [FINALLY …] END`, or `BEGIN SEQUENCE …
    /// [RECOVER …] ALWAYS … END` when `is_try` is false.
    Try {
        is_try: bool,
        body: Vec<Stmt>,
        catch: Option<Handler>,
        finally: Option<Vec<Stmt>>,
    },
    /// `PRIVATE &name` or `PUBLIC &name`: each expression gives a name.
    MacroDecl {
        public: bool,
        names: Vec<Expr>,
    },
}

/// RECOVER or CATCH clause.
#[derive(Clone, Debug, PartialEq)]
pub struct Handler {
    /// Receives the value passed to BREAK (or the error object).
    pub var: Option<Var>,
    pub body: Vec<Stmt>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

impl Expr {
    /// Whether the expression gives a list of values, allowed only as a
    /// call argument, an array item or an index.
    pub fn is_list(&self) -> bool {
        matches!(self.kind, ExprKind::Params { .. } | ExprKind::MacroList(_) | ExprKind::Spread(_))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExprKind {
    Nil,
    /// `...`: the arguments beyond the declared parameters, as references
    /// where they were passed so when `by_ref`.
    Params {
        by_ref: bool,
    },
    /// `&expr` where a list of values may stand.
    MacroList(Box<Expr>),
    /// `hb_ArrayToParams( aItems )`: the items of the array.
    Spread(Box<Expr>),
    Logical(bool),
    Int(i64),
    /// Date constant as a julian day number (0 is the empty date).
    Date(i32),
    Double {
        value: f64,
        width: u16,
        decimals: u16,
    },
    String(Vec<u8>),
    Var(Var),
    AssignVar {
        var: Var,
        op: Option<BinaryOp>,
        value: Box<Expr>,
    },
    IncDec {
        var: Var,
        increment: bool,
        prefix: bool,
    },
    /// `@var` as a call argument.
    Ref(Var),
    /// `@name()`: a reference to the function of an upper-case name.
    FuncRef(String),
    /// Creates a codeblock of function `func`; `captures` are the slots of
    /// the current frame that the block shares.
    Block {
        func: u32,
        captures: Vec<u16>,
    },
    /// Array literal; empty elements are `Nil`.
    Array(Vec<Expr>),
    Index {
        base: Box<Expr>,
        index: Box<Expr>,
    },
    AssignIndex {
        base: Box<Expr>,
        index: Box<Expr>,
        op: Option<BinaryOp>,
        value: Box<Expr>,
    },
    IncDecIndex {
        base: Box<Expr>,
        index: Box<Expr>,
        increment: bool,
        prefix: bool,
    },
    /// Expression list: all items are evaluated, the value is the last.
    List(Vec<Expr>),
    /// Inline conditional; only the chosen branch is evaluated.
    IIf {
        cond: Box<Expr>,
        then_expr: Box<Expr>,
        else_expr: Box<Expr>,
    },
    /// Call by upper-case symbol name; omitted arguments are `Nil`.
    Call {
        name: String,
        args: Vec<Expr>,
    },
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// `&name`: the value of the string compiled at run time.
    Macro(Box<Expr>),
    AssignMacro {
        name: Box<Expr>,
        op: Option<BinaryOp>,
        value: Box<Expr>,
    },
    IncDecMacro {
        name: Box<Expr>,
        increment: bool,
        prefix: bool,
    },
    /// `&name( args )`: call of the function the string names.
    MacroCall {
        name: Box<Expr>,
        args: Vec<Expr>,
    },
    /// String literal whose `&name` parts are replaced at run time by
    /// the values of memvars.
    MacroText(Vec<u8>),
    /// `(expr)->name`: a field, or a memvar for the alias `"M"`.
    AliasField {
        alias: Box<Expr>,
        name: String,
    },
    AssignAliasField {
        alias: Box<Expr>,
        name: String,
        op: Option<BinaryOp>,
        value: Box<Expr>,
    },
    IncDecAliasField {
        alias: Box<Expr>,
        name: String,
        increment: bool,
        prefix: bool,
    },
    /// `alias->( expr )`: evaluated with the work area selected; the
    /// previous one is selected again afterwards.
    Aliased {
        area: Area,
        expr: Box<Expr>,
    },
    /// `object:message( args )`.
    Send {
        object: Box<Expr>,
        message: String,
        args: Vec<Expr>,
    },
    AssignSend {
        object: Box<Expr>,
        message: String,
        op: Option<BinaryOp>,
        value: Box<Expr>,
    },
    IncDecSend {
        object: Box<Expr>,
        message: String,
        increment: bool,
        prefix: bool,
    },
}
