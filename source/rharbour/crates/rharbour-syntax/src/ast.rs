//! Abstract syntax tree. Every node carries the span of its source text.

use rharbour_source::Span;

#[derive(Clone, Debug, PartialEq)]
pub struct Ident {
    /// Name as written in the source; names are compared case-insensitively.
    pub name: String,
    pub span: Span,
}

impl Ident {
    /// Canonical (upper case) form used for lookups.
    pub fn key(&self) -> String {
        self.name.to_ascii_uppercase()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Module {
    pub functions: Vec<Function>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FunctionKind {
    Function,
    Procedure,
    /// Statements written before the first FUNCTION/PROCEDURE of a file.
    Implicit,
}

/// When a function runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    /// When it is called.
    #[default]
    Call,
    /// `INIT PROCEDURE`: before the main function.
    Init,
    /// `EXIT PROCEDURE`: when the program ends.
    Exit,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Function {
    pub kind: FunctionKind,
    pub is_static: bool,
    pub phase: Phase,
    /// The name; `$` is added to the name of an INIT or EXIT procedure.
    pub name: Ident,
    pub params: Vec<Ident>,
    /// The parameters end with `...`.
    pub variadic: bool,
    /// `CRITICAL` (xHarbour): one thread at a time runs it. The first
    /// statement takes the lock.
    pub critical: bool,
    pub body: Vec<Stmt>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LocalDecl {
    pub name: Ident,
    pub init: Option<Expr>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum StmtKind {
    Local(Vec<LocalDecl>),
    /// `STATIC` variables: inside a function, or file-wide before the first
    /// function.
    Static(Vec<LocalDecl>),
    /// `THREAD STATIC` (Harbour): every thread has its own.
    ThreadStatic(Vec<LocalDecl>),
    /// `GLOBAL` variables (xHarbour), shared by the modules of the program.
    Global(Vec<LocalDecl>),
    /// `GLOBAL EXTERNAL`: GLOBAL variables of another module.
    GlobalExternal(Vec<Ident>),
    /// `MEMVAR` declaration (compile time only).
    Memvar(Vec<Ident>),
    /// `FIELD name, … [IN alias]` declaration (compile time only).
    Field {
        names: Vec<Ident>,
        alias: Option<Ident>,
    },
    Private(Vec<LocalDecl>),
    Public(Vec<LocalDecl>),
    /// `PARAMETERS`: arguments as PRIVATE variables.
    Parameters(Vec<Ident>),
    Expr(Expr),
    If {
        branches: Vec<(Expr, Vec<Stmt>)>,
        else_branch: Option<Vec<Stmt>>,
    },
    /// `DO CASE … ENDCASE`: the first true `CASE` runs, else `OTHERWISE`.
    Case {
        branches: Vec<(Expr, Vec<Stmt>)>,
        otherwise: Option<Vec<Stmt>>,
    },
    While {
        cond: Expr,
        body: Vec<Stmt>,
    },
    /// `SWITCH value … CASE constant … [DEFAULT …] END[SWITCH]` (xHarbour):
    /// the first CASE equal to the value runs and execution falls through
    /// the following sections until EXIT; without a match DEFAULT runs.
    Switch {
        value: Expr,
        cases: Vec<SwitchCase>,
        default: Option<Vec<Stmt>>,
    },
    For {
        var: Ident,
        start: Expr,
        end: Expr,
        step: Option<Box<Expr>>,
        body: Vec<Stmt>,
    },
    Exit,
    Loop,
    Return(Option<Expr>),
    /// `BEGIN SEQUENCE … [RECOVER [USING var] …] [ALWAYS …] END`.
    Sequence {
        body: Vec<Stmt>,
        recover: Option<Recover>,
        always: Option<Vec<Stmt>>,
    },
    /// `WITH OBJECT object … END`: `:message` goes to the object.
    WithObject {
        object: Expr,
        body: Vec<Stmt>,
    },
    /// `TRY … [CATCH [var] …] [FINALLY …] END` (xHarbour).
    Try {
        body: Vec<Stmt>,
        catch: Option<Recover>,
        finally: Option<Vec<Stmt>>,
    },
    /// `PRIVATE &name` or `PUBLIC &name`: a memvar named at run time.
    MacroDecl {
        public: bool,
        names: Vec<Expr>,
    },
}

/// A `CASE` section of SWITCH: an integer constant (a one-character string
/// stands for its code) and the statements. `text` holds a string
/// constant; strings of other lengths than one are a Harbour extension.
#[derive(Clone, Debug, PartialEq)]
pub struct SwitchCase {
    pub value: i64,
    pub text: Option<Vec<u8>>,
    pub body: Vec<Stmt>,
    pub span: Span,
}

/// The RECOVER part of a sequence or the CATCH part of TRY.
#[derive(Clone, Debug, PartialEq)]
pub struct Recover {
    /// `RECOVER USING var` / `CATCH var`: receives the BREAK value.
    pub var: Option<Ident>,
    pub body: Vec<Stmt>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Plus,
    Not,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    /// `=`: equality, or prefix comparison of strings with SET EXACT OFF.
    Eq,
    /// `==`: exact equality.
    ExactEq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    /// `$`: substring test, membership of an array or hash.
    In,
    /// `&`, `|`, `^^`, `<<` and `>>` (xHarbour): operations on the bits.
    BitAnd,
    BitOr,
    BitXor,
    ShiftLeft,
    ShiftRight,
    And,
    Or,
}

impl BinaryOp {
    pub fn symbol(self) -> &'static str {
        match self {
            BinaryOp::Add => "+",
            BinaryOp::Sub => "-",
            BinaryOp::Mul => "*",
            BinaryOp::Div => "/",
            BinaryOp::Mod => "%",
            BinaryOp::Pow => "^",
            BinaryOp::Eq => "=",
            BinaryOp::ExactEq => "==",
            BinaryOp::NotEq => "<>",
            BinaryOp::Lt => "<",
            BinaryOp::Le => "<=",
            BinaryOp::Gt => ">",
            BinaryOp::Ge => ">=",
            BinaryOp::In => "$",
            BinaryOp::BitAnd => "&",
            BinaryOp::BitOr => "|",
            BinaryOp::BitXor => "^^",
            BinaryOp::ShiftLeft => "<<",
            BinaryOp::ShiftRight => ">>",
            BinaryOp::And => ".AND.",
            BinaryOp::Or => ".OR.",
        }
    }

    pub fn is_bit_op(self) -> bool {
        use BinaryOp::*;
        matches!(self, BitAnd | BitOr | BitXor | ShiftLeft | ShiftRight)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExprKind {
    Nil,
    Logical(bool),
    /// Numeric literal as written (`10`, `1.50`, `0xFF`).
    Number(String),
    /// String literal contents without delimiters.
    String(Vec<u8>),
    /// Date literal `{^ year/month/day }` as written.
    Date {
        year: i64,
        month: i64,
        day: i64,
    },
    Var(Ident),
    /// Function call; `None` marks an omitted argument such as in `F( , 2 )`.
    Call {
        name: Ident,
        args: Vec<Option<Expr>>,
    },
    /// `IIF( cond, a, b )` or `IF( cond, a, b )`: only the chosen branch is
    /// evaluated. An omitted branch is `None` and yields NIL.
    IIf {
        cond: Box<Expr>,
        then_expr: Option<Box<Expr>>,
        else_expr: Option<Box<Expr>>,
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
    /// Expression list `( expr, expr, … )`: evaluated left to right, the
    /// value is the last one.
    List(Vec<Expr>),
    /// Codeblock `{| params | expr, … }`. A block using a macro variable
    /// keeps its source text: xHarbour compiles such a block at run time,
    /// when it is created.
    Block {
        params: Vec<Ident>,
        body: BlockBody,
        /// The parameters end with `...`.
        variadic: bool,
        macro_text: Option<String>,
    },
    /// `...` in a list of arguments, items or indexes: the arguments
    /// beyond the declared parameters.
    Params,
    /// The object of the innermost WITH OBJECT.
    With,
    /// `&name`, `&( expr )` or a word like `&a.b`: the string value of the
    /// expression is compiled and evaluated at run time.
    Macro(Box<Expr>),
    /// `&name( args )`: calls the function the string names.
    MacroCall {
        name: Box<Expr>,
        args: Vec<Option<Expr>>,
    },
    /// `object:message` or `object:message( args )`.
    Send {
        object: Box<Expr>,
        message: Ident,
        args: Vec<Option<Expr>>,
    },
    /// `@name`: pass a variable by reference (call arguments and items of
    /// an array literal).
    Ref(Ident),
    /// `@base[index]`: pass an array element by reference (call arguments
    /// only).
    RefIndex {
        base: Box<Expr>,
        index: Box<Expr>,
    },
    /// `@object:message`, `@&name` or `@M->name`: pass a value that can be
    /// assigned by reference (call arguments only).
    RefTarget(Box<Expr>),
    /// `@name()`: a reference to a function (xHarbour function pointer).
    FuncRef(Ident),
    /// `M->name` or `MEMVAR->name`.
    Memvar(Ident),
    /// A field: `alias->name`, `(expr)->name`, `n->name`, or
    /// `FIELD->name` (no alias: the current work area).
    Field {
        alias: Option<Alias>,
        name: Ident,
    },
    /// `alias->( expr )`: `expr` evaluated with the work area selected.
    Aliased {
        alias: Alias,
        expr: Box<Expr>,
    },
    /// Array literal `{ a, b }`; `None` marks an empty element.
    Array(Vec<Option<Expr>>),
    /// `base[index]`; `a[i, j]` is parsed as `a[i][j]`.
    Index {
        base: Box<Expr>,
        index: Box<Expr>,
    },
    /// `:=`, `+=`, `-=` … ; `op` is `None` for plain assignment.
    Assign {
        target: Target,
        op: Option<BinaryOp>,
        value: Box<Expr>,
    },
    IncDec {
        target: Target,
        increment: bool,
        prefix: bool,
    },
}

/// What a codeblock does.
#[derive(Clone, Debug, PartialEq)]
pub enum BlockBody {
    /// `{|| expr, … }`: the value is the last expression.
    Exprs(Vec<Expr>),
    /// Statements on lines of their own (Harbour); the value is that of
    /// RETURN.
    Stmts(Vec<Stmt>),
}

/// The work area named before `->`.
#[derive(Clone, Debug, PartialEq)]
pub enum Alias {
    /// An alias identifier: `CUSTOMER->name`.
    Name(Ident),
    /// A parenthesised expression or a number: `(cAlias)->name`,
    /// `2->name`. A string value `"M"` or `"FIELD"` keeps its meaning.
    Expr(Box<Expr>),
}

/// Something that can be assigned to.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Var(Ident),
    Memvar(Ident),
    Field {
        alias: Option<Alias>,
        name: Ident,
    },
    Index {
        base: Box<Expr>,
        index: Box<Expr>,
    },
    /// `object:message := value` sends `_message`.
    Send {
        object: Box<Expr>,
        message: Ident,
    },
    /// `&name := value`.
    Macro(Box<Expr>),
}

impl Target {
    /// Converts a parsed expression into an assignment target.
    pub fn from_expr(expr: Expr) -> Result<Target, Expr> {
        match expr.kind {
            ExprKind::Var(name) => Ok(Target::Var(name)),
            ExprKind::Memvar(name) => Ok(Target::Memvar(name)),
            ExprKind::Field { alias, name } => Ok(Target::Field { alias, name }),
            ExprKind::Index { base, index } => Ok(Target::Index { base, index }),
            ExprKind::Send {
                object,
                message,
                args,
            } if args.is_empty() => Ok(Target::Send { object, message }),
            ExprKind::Macro(name) => Ok(Target::Macro(name)),
            kind => Err(Expr {
                kind,
                span: expr.span,
            }),
        }
    }
}
