//! Semantic analysis: binds names to variables, checks declarations and
//! produces the resolved program ([`hir`]).
//!
//! Name resolution follows Clipper: a name is a LOCAL or parameter of the
//! function or of an enclosing codeblock, then a STATIC of the function,
//! then a file-wide STATIC, and otherwise a PRIVATE/PUBLIC variable
//! (memvar) looked up at run time. Codeblocks share the locals they use
//! with the function that created them ("detached locals").

pub mod hir;
pub mod number;

use hir::*;
use number::Number;
use rharbour_diagnostics::{Diagnostic, Diagnostics};
use rharbour_source::{SourceMap, Span};
use rharbour_syntax::ast;
use std::collections::HashMap;

/// Name of the function that initializes statics, as in xHarbour.
pub const INIT_STATICS: &str = "(_INITSTATICS)";

/// Resolves a parsed module.
pub fn analyze(
    sources: &SourceMap,
    module: &ast::Module,
    diagnostics: &mut Diagnostics,
) -> Program {
    // An implicit procedure that only declares file-wide statics and
    // memvars produces no code.
    let kept: Vec<&ast::Function> = module
        .functions
        .iter()
        .filter(|f| f.kind != ast::FunctionKind::Implicit || has_code(&f.body))
        .collect();
    let mut analyzer = Analyzer {
        sources,
        diagnostics,
        block_base: kept.len() as u32,
        blocks: Vec::new(),
        statics: Vec::new(),
        globals: Vec::new(),
        thread_statics: Vec::new(),
        init_body: Vec::new(),
        init_span: None,
        file_names: HashMap::new(),
        aliases: Vec::new(),
    };
    for function in &module.functions {
        if function.kind == ast::FunctionKind::Implicit {
            analyzer.file_declarations(function);
        }
    }
    let mut seen: HashMap<String, Span> = HashMap::new();
    let mut functions = Vec::new();
    for function in kept {
        let key = function.name.key();
        if let Some(first) = seen.get(&key) {
            let line = sources.file(first.file).line_col(first.start).line;
            analyzer.diagnostics.push(
                Diagnostic::error(
                    "E3001",
                    format!("duplicate function `{}`", function.name.name),
                )
                .with_span(function.name.span)
                .with_note(format!("first defined on line {line}")),
            );
        } else {
            seen.insert(key, function.name.span);
        }
        functions.push(Resolver::new(&mut analyzer, function).function(function));
    }
    functions.append(&mut analyzer.blocks);
    let init = analyzer.init_span.map(|span| {
        functions.push(Function {
            name: INIT_STATICS.to_string(),
            kind: FunctionKind::Init,
            is_static: true,
            phase: Phase::Call,
            param_count: 0,
            slots: Vec::new(),
            captures: Vec::new(),
            body: std::mem::take(&mut analyzer.init_body),
            line: sources.file(span.file).line_col(span.start).line,
            span,
        });
        functions.len() as u32 - 1
    });
    Program {
        functions,
        static_count: analyzer.statics.len() as u32,
        statics: analyzer.statics,
        globals: analyzer.globals,
        thread_statics: analyzer.thread_statics,
        init,
    }
}

/// True when a statement list holds more than STATIC and MEMVAR declarations.
fn has_code(body: &[ast::Stmt]) -> bool {
    body.iter()
        .any(|s| {
            !matches!(
                s.kind,
                ast::StmtKind::Static(_)
                    | ast::StmtKind::ThreadStatic(_)
                    | ast::StmtKind::Global(_)
                    | ast::StmtKind::GlobalExternal(_)
                    | ast::StmtKind::Memvar(_)
                    | ast::StmtKind::Field { .. }
            )
        })
}

/// Functions that Harbour computes while it compiles when their arguments are
/// constants (`src/common/expropt2.c`, `hbfunchk.c`), so that they can stand
/// in the initializer of a STATIC. `hb_mutexCreate()` is allowed there, too.
const INITIALIZERS: &[&str] = &[
    "AT", "ASC", "CHR", "CTOD", "DTOS", "EMPTY", "HB_BCHAR", "HB_BCODE", "HB_BITAND", "HB_BITNOT",
    "HB_BITOR", "HB_BITRESET", "HB_BITSET", "HB_BITSHIFT", "HB_BITTEST", "HB_BITXOR",
    "HB_MUTEXCREATE", "HB_STOD", "HB_STOT", "INT", "LEN", "LOWER", "MAX", "MIN", "STOD", "UPPER",
];

/// Whether a STATIC initializer is a constant: xHarbour accepts literals,
/// codeblocks, arrays and `Array()` calls of constants and expressions the
/// compiler folds (`hb_compExprAssignStatic` in `include/hbexpra.c`).
fn is_constant(expr: &ast::Expr) -> bool {
    match &expr.kind {
        ast::ExprKind::FuncRef(_) => true,
        ast::ExprKind::Nil
        | ast::ExprKind::Logical(_)
        | ast::ExprKind::Number(_)
        | ast::ExprKind::String(_)
        | ast::ExprKind::Date { .. }
        | ast::ExprKind::Block { .. } => true,
        ast::ExprKind::Unary { expr, .. } => is_constant(expr),
        ast::ExprKind::Binary { left, right, .. } => is_constant(left) && is_constant(right),
        ast::ExprKind::Array(items) => items.iter().flatten().all(is_constant),
        ast::ExprKind::Call { name, args } => {
            (matches!(name.key().as_str(), "ARRAY" | "HASH" | "__DATETIMELIT")
                || INITIALIZERS.contains(&name.key().as_str()))
                && args.iter().flatten().all(is_constant)
        }
        _ => false,
    }
}

/// A field reference: a variable, or an expression alias evaluated at
/// run time.
enum FieldRef {
    Var(Var),
    Aliased(Box<Expr>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Binding {
    Slot(u16),
    Static(u32),
    Memvar,
    /// A FIELD declaration; the alias of `IN alias` is an index into
    /// [`Analyzer::aliases`].
    Field(Option<u32>),
}

/// State shared by all functions of a module.
struct Analyzer<'a> {
    sources: &'a SourceMap,
    diagnostics: &'a mut Diagnostics,
    /// Index of the first codeblock function.
    block_base: u32,
    blocks: Vec<Function>,
    /// Name and function of each STATIC variable.
    statics: Vec<(String, Option<String>)>,
    /// Static slot and name of each GLOBAL variable.
    globals: Vec<(u32, String)>,
    thread_statics: Vec<u32>,
    init_body: Vec<Stmt>,
    /// Span of the first STATIC; set when an init function is needed.
    init_span: Option<Span>,
    /// File-wide STATIC, MEMVAR and FIELD declarations.
    file_names: HashMap<String, Binding>,
    /// Aliases of `FIELD … IN alias` declarations.
    aliases: Vec<String>,
}

impl Analyzer<'_> {
    fn error(&mut self, code: &'static str, message: String, span: Span) {
        self.diagnostics
            .push(Diagnostic::error(code, message).with_span(span));
    }

    fn line(&self, span: Span) -> u32 {
        self.sources.file(span.file).line_col(span.start).line
    }

    fn new_static(&mut self, name: &ast::Ident, function: Option<&str>) -> u32 {
        self.init_span.get_or_insert(name.span);
        self.statics.push((name.key(), function.map(str::to_string)));
        self.statics.len() as u32 - 1
    }

    /// Declares the STATIC and MEMVAR names of the implicit procedure,
    /// which are visible in every function of the file.
    fn file_declarations(&mut self, function: &ast::Function) {
        for stmt in &function.body {
            match &stmt.kind {
                ast::StmtKind::Static(decls)
                | ast::StmtKind::ThreadStatic(decls)
                | ast::StmtKind::Global(decls) => {
                    let of_thread = matches!(stmt.kind, ast::StmtKind::ThreadStatic(_));
                    let global = matches!(stmt.kind, ast::StmtKind::Global(_));
                    for decl in decls {
                        let init = decl.init.as_ref().map(|e| {
                            let mut resolver = Resolver::for_init(self, HashMap::new());
                            resolver.static_init(&decl.name, e)
                        });
                        let key = decl.name.key();
                        if self.file_names.contains_key(&key) {
                            self.error(
                                "E3002",
                                format!("variable `{}` is declared twice", decl.name.name),
                                decl.name.span,
                            );
                            continue;
                        }
                        let index = self.new_static(&decl.name, None);
                        if global {
                            self.globals.push((index, key.clone()));
                        }
                        if of_thread {
                            self.thread_statics.push(index);
                        }
                        self.file_names.insert(key, Binding::Static(index));
                        self.push_init(index, init, decl.name.span);
                    }
                }
                ast::StmtKind::GlobalExternal(names) => {
                    for name in names {
                        let key = name.key();
                        if !self.file_names.contains_key(&key) {
                            let index = self.new_static(name, None);
                            self.globals.push((index, key.clone()));
                            self.file_names.insert(key, Binding::Static(index));
                        }
                    }
                }
                ast::StmtKind::Memvar(names) => {
                    for name in names {
                        self.file_names.entry(name.key()).or_insert(Binding::Memvar);
                    }
                }
                ast::StmtKind::Field { names, alias } => {
                    let binding = self.field_binding(alias.as_ref());
                    for name in names {
                        self.file_names.entry(name.key()).or_insert(binding);
                    }
                }
                _ => {}
            }
        }
    }

    fn field_binding(&mut self, alias: Option<&ast::Ident>) -> Binding {
        Binding::Field(alias.map(|alias| {
            self.aliases.push(alias.key());
            self.aliases.len() as u32 - 1
        }))
    }

    fn push_init(&mut self, index: u32, value: Option<Expr>, span: Span) {
        if let Some(value) = value {
            let span = span.to(value.span);
            let line = self.line(span);
            self.init_body.push(Stmt {
                kind: StmtKind::Expr(Expr {
                    kind: ExprKind::AssignVar {
                        var: Var::Static(index),
                        op: None,
                        value: Box::new(value),
                    },
                    span,
                }),
                span,
                line,
            });
        }
    }
}

/// Variables of a function or codeblock.
#[derive(Default)]
struct Scope {
    slots: Vec<String>,
    names: HashMap<String, Binding>,
    /// For a codeblock: the slot of each captured variable in the
    /// enclosing scope and in this one.
    captures: Vec<(u16, u16)>,
    /// A codeblock with statements, which has variables of its own.
    statements: bool,
    /// A codeblock with statements or a function may use `...`.
    variadic: bool,
}

impl Scope {
    fn add_slot(&mut self, key: String) -> u16 {
        let slot = self.slots.len() as u16;
        self.slots.push(key.clone());
        self.names.insert(key, Binding::Slot(slot));
        slot
    }
}

struct Resolver<'r, 'a> {
    an: &'r mut Analyzer<'a>,
    /// The function scope first, then one scope per enclosing codeblock.
    scopes: Vec<Scope>,
    /// Name shown for codeblocks created here (`(b)NAME`).
    function_name: String,
    /// Open loops and SWITCH statements, with the SEQUENCE and FINALLY
    /// depth at which each began and whether LOOP may continue it (not a
    /// SWITCH).
    loops: Vec<(u32, u32, bool)>,
    /// Number of enclosing SEQUENCE/TRY bodies (before RECOVER or CATCH).
    seq_depth: u32,
    /// Number of enclosing FINALLY clauses (and CATCH clauses followed by
    /// FINALLY).
    finally_depth: u32,
    /// Scope index of the outermost codeblock that uses a macro variable.
    macro_block_base: Option<usize>,
    /// Local or static references found inside that codeblock.
    declared_refs: u32,
    seen_executable: bool,
    implicit: bool,
    /// Array elements passed by reference in the call being resolved:
    /// hidden variables for the array, the index and the value.
    elem_refs: Vec<ElemRef>,
    /// Hidden variables that hold the objects of the open WITH OBJECT
    /// statements.
    with_objects: Vec<ast::Ident>,
}

/// `@base[index]`, `@object:message` or `@&name` as a call argument. The
/// value is copied into a hidden variable that is passed by reference and
/// copied back after the call.
struct ElemRef {
    before: Vec<Expr>,
    after: Expr,
}

impl<'r, 'a> Resolver<'r, 'a> {
    fn new(an: &'r mut Analyzer<'a>, function: &ast::Function) -> Self {
        Self {
            an,
            scopes: vec![Scope {
                variadic: function.variadic,
                ..Scope::default()
            }],
            function_name: function.name.key(),
            loops: Vec::new(),
            seq_depth: 0,
            finally_depth: 0,
            macro_block_base: None,
            declared_refs: 0,
            seen_executable: false,
            implicit: function.kind == ast::FunctionKind::Implicit,
            elem_refs: Vec::new(),
            with_objects: Vec::new(),
        }
    }

    /// A resolver for a STATIC initializer, which runs in the init
    /// function and sees only statics and memvars.
    fn for_init(an: &'r mut Analyzer<'a>, names: HashMap<String, Binding>) -> Self {
        Self {
            an,
            scopes: vec![Scope {
                names,
                ..Scope::default()
            }],
            function_name: INIT_STATICS.to_string(),
            loops: Vec::new(),
            seq_depth: 0,
            finally_depth: 0,
            macro_block_base: None,
            declared_refs: 0,
            seen_executable: true,
            implicit: false,
            elem_refs: Vec::new(),
            with_objects: Vec::new(),
        }
    }

    fn error(&mut self, code: &'static str, message: String, span: Span) {
        self.an.error(code, message, span);
    }

    fn line(&self, span: Span) -> u32 {
        self.an.line(span)
    }

    fn duplicate(&mut self, name: &ast::Ident) {
        self.error(
            "E3002",
            format!("variable `{}` is declared twice", name.name),
            name.span,
        );
    }

    /// Declares a slot in the innermost scope.
    fn declare(&mut self, name: &ast::Ident) -> u16 {
        let key = name.key();
        let scope = self.scopes.last_mut().expect("a scope");
        if let Some(Binding::Slot(slot)) = scope.names.get(&key) {
            let slot = *slot;
            self.duplicate(name);
            return slot;
        }
        if scope.names.contains_key(&key) {
            self.duplicate(name);
        }
        self.scopes.last_mut().expect("a scope").add_slot(key)
    }

    /// Binds a name of the function (or of the codeblock with statements)
    /// to a static or memvar.
    fn bind(&mut self, name: &ast::Ident, binding: Binding) {
        let key = name.key();
        let scope = self.scopes.last_mut().expect("a scope");
        match scope.names.get(&key) {
            Some(Binding::Memvar) if binding == Binding::Memvar => {}
            Some(_) => self.duplicate(name),
            None => {
                scope.names.insert(key, binding);
            }
        }
    }

    fn lookup(&mut self, name: &ast::Ident) -> Var {
        let key = name.key();
        let depth = self.scopes.len();
        for i in (0..depth).rev() {
            let Some(&binding) = self.scopes[i].names.get(&key) else {
                continue;
            };
            if self
                .macro_block_base
                .is_some_and(|base| i < base || !matches!(binding, Binding::Slot(_)))
                && !matches!(binding, Binding::Memvar | Binding::Field(_))
            {
                self.declared_refs += 1;
            }
            return match binding {
                Binding::Static(index) => Var::Static(index),
                Binding::Memvar => Var::Memvar(key),
                Binding::Field(alias) => self.field_var(alias, key),
                Binding::Slot(mut slot) => {
                    // Capture through every codeblock between the
                    // declaring scope and the current one.
                    for scope in &mut self.scopes[i + 1..] {
                        let inner = scope.add_slot(key.clone());
                        scope.captures.push((slot, inner));
                        slot = inner;
                    }
                    Var::Local(slot)
                }
            };
        }
        match self.an.file_names.get(&key) {
            Some(Binding::Static(index)) => {
                if self.macro_block_base.is_some() {
                    self.declared_refs += 1;
                }
                Var::Static(*index)
            }
            Some(Binding::Memvar) => Var::Memvar(key),
            Some(&Binding::Field(alias)) => self.field_var(alias, key),
            _ => Var::Unknown(key),
        }
    }

    fn field_var(&self, alias: Option<u32>, name: String) -> Var {
        Var::Field {
            alias: alias.map(|a| self.an.aliases[a as usize].clone()),
            name,
        }
    }

    /// A field written `alias->name` or `FIELD->name`; an alias given by
    /// an expression makes an expression of its own.
    fn field_target(&mut self, alias: &Option<ast::Alias>, name: &ast::Ident) -> FieldRef {
        match alias {
            None => FieldRef::Var(Var::Field {
                alias: None,
                name: name.key(),
            }),
            Some(ast::Alias::Name(alias)) => FieldRef::Var(Var::Field {
                alias: Some(alias.key()),
                name: name.key(),
            }),
            Some(ast::Alias::Expr(alias)) => FieldRef::Aliased(Box::new(self.expr(alias))),
        }
    }

    /// Whether a name is a LOCAL, parameter or STATIC visible here.
    fn is_declared(&self, key: &str) -> bool {
        self.scopes.iter().any(|s| {
            matches!(
                s.names.get(key),
                Some(Binding::Slot(_) | Binding::Static(_))
            )
        }) || matches!(self.an.file_names.get(key), Some(Binding::Static(_)))
    }

    /// A string literal with `&name` is substituted at run time, which
    /// sees only memvars (`hb_compExprCheckMacroVar` in
    /// `include/hbexprc.c`, `hb_compVariableMacroCheck` in
    /// `source/compiler/harbour.c`).
    fn string_literal(&mut self, text: &[u8], span: Span) -> ExprKind {
        let mut macro_text = false;
        let mut i = 0;
        while i < text.len() {
            if text[i] == b'&'
                && text
                    .get(i + 1)
                    .is_some_and(|c| *c == b'_' || c.is_ascii_alphabetic())
            {
                let start = i + 1;
                i = start;
                while i < text.len() && (text[i] == b'_' || text[i].is_ascii_alphanumeric()) {
                    i += 1;
                }
                let name = String::from_utf8_lossy(&text[start..i]).to_ascii_uppercase();
                if self.is_declared(&name) {
                    self.error("E3010", format!("Macro of declared symbol: '{name}'"), span);
                }
                macro_text = true;
            } else {
                i += 1;
            }
        }
        if macro_text {
            ExprKind::MacroText(text.to_vec())
        } else {
            ExprKind::String(text.to_vec())
        }
    }

    fn sequence_error(&mut self, word: &str, span: Span) {
        self.error(
            "E3009",
            format!("Invalid {word} from within of SEQUENCE code"),
            span,
        );
    }

    fn handler(&mut self, handler: &ast::Recover) -> Handler {
        Handler {
            var: handler.var.as_ref().map(|v| self.lookup(v)),
            body: self.block(&handler.body),
        }
    }

    /// Whether a name is declared (local, static, field or memvar).
    fn is_any_declared(&self, key: &str) -> bool {
        self.scopes.iter().any(|s| s.names.contains_key(key)) || self.an.file_names.contains_key(key)
    }

    /// `_GET_( v, cName, cPicture, bValid, bWhen, … )` of the `@ … GET`
    /// command, rewritten as in xHarbour (harbour.sly, rule Get):
    /// `__GET( {|_1| iif( _1 == NIL, v, v := _1 ) }, cName, … )` for a
    /// declared variable, an aliased variable or a message; `__GET( NIL, … )`
    /// for an undeclared name or a macro (resolved at run time); and
    /// `__GETA( {|| a }, cName, …, { i, j } )` for an array element.
    fn get_call(&self, name: &ast::Ident, args: &[Option<ast::Expr>], span: Span) -> ast::Expr {
        let ident = |text: &str| ast::Ident {
            name: text.to_string(),
            span,
        };
        let node = |kind: ast::ExprKind| ast::Expr { kind, span };
        let mut rest: Vec<Option<ast::Expr>> = args.iter().skip(1).cloned().collect();
        let Some(Some(target)) = args.first() else {
            return node(ast::ExprKind::Call {
                name: name.clone(),
                args: args.to_vec(),
            });
        };
        let mut function = "__GET";
        let first = match &target.kind {
            ast::ExprKind::Index { .. } => {
                function = "__GETA";
                let mut indexes = Vec::new();
                let mut base = target;
                while let ast::ExprKind::Index { base: inner, index } = &base.kind {
                    indexes.push(Some((**index).clone()));
                    base = inner;
                }
                indexes.reverse();
                // The name is the array's: "a[ 1 ]" becomes "a".
                if let Some(Some(ast::Expr {
                    kind: ast::ExprKind::String(text),
                    ..
                })) = rest.first_mut()
                {
                    if let Some(at) = text.iter().position(|&b| b == b'[') {
                        let base: Vec<u8> = text[..at].trim_ascii_end().to_vec();
                        *text = base;
                    }
                }
                while rest.len() < 4 {
                    rest.push(None);
                }
                rest.insert(4, Some(node(ast::ExprKind::Array(indexes))));
                match &base.kind {
                    ast::ExprKind::Macro(inner) => {
                        rest[0] = Some((**inner).clone());
                        node(ast::ExprKind::Nil)
                    }
                    _ => node(ast::ExprKind::Block {
                        params: Vec::new(),
                        body: ast::BlockBody::Exprs(vec![base.clone()]),
                        variadic: false,
                        macro_text: None,
                    }),
                }
            }
            ast::ExprKind::Macro(inner) => {
                rest[0] = Some((**inner).clone());
                node(ast::ExprKind::Nil)
            }
            ast::ExprKind::Var(var) if !self.is_any_declared(&var.key()) => node(ast::ExprKind::Nil),
            ast::ExprKind::Var(_)
            | ast::ExprKind::Memvar(_)
            | ast::ExprKind::Field { .. }
            | ast::ExprKind::Send { .. } => {
                let param = || node(ast::ExprKind::Var(ident("_1")));
                let assign = match ast::Target::from_expr(target.clone()) {
                    Ok(t) => node(ast::ExprKind::Assign {
                        target: t,
                        op: None,
                        value: Box::new(param()),
                    }),
                    Err(e) => e,
                };
                let test = node(ast::ExprKind::Binary {
                    op: ast::BinaryOp::ExactEq,
                    left: Box::new(param()),
                    right: Box::new(node(ast::ExprKind::Nil)),
                });
                node(ast::ExprKind::Block {
                    params: vec![ident("_1")],
                    body: ast::BlockBody::Exprs(vec![node(ast::ExprKind::IIf {
                        cond: Box::new(test),
                        then_expr: Some(Box::new(target.clone())),
                        else_expr: Some(Box::new(assign)),
                    })]),
                    variadic: false,
                    macro_text: None,
                })
            }
            _ => target.clone(),
        };
        let mut all = vec![Some(first)];
        all.extend(rest);
        node(ast::ExprKind::Call {
            name: ident(function),
            args: all,
        })
    }

    fn args(&mut self, args: &[Option<ast::Expr>], span: Span) -> Vec<Expr> {
        args.iter()
            .map(|arg| match arg {
                Some(ast::Expr {
                    kind: ast::ExprKind::Ref(name),
                    span,
                }) => {
                    let var = self.lookup(name);
                    if matches!(var, Var::Field { .. }) {
                        self.error(
                            "E3012",
                            format!("field `{}` cannot be passed by reference", name.name),
                            *span,
                        );
                    }
                    Expr {
                        kind: ExprKind::Ref(var),
                        span: *span,
                    }
                }
                Some(ast::Expr {
                    kind: ast::ExprKind::RefTarget(target),
                    span,
                }) => match &target.kind {
                    ast::ExprKind::Memvar(name) => Expr {
                        kind: ExprKind::Ref(Var::Memvar(name.key())),
                        span: *span,
                    },
                    _ => self.elem_ref(target, *span),
                },
                Some(ast::Expr {
                    kind: ast::ExprKind::RefIndex { base, index },
                    span,
                }) => {
                    let element = ast::Expr {
                        kind: ast::ExprKind::Index {
                            base: base.clone(),
                            index: index.clone(),
                        },
                        span: *span,
                    };
                    self.elem_ref(&element, *span)
                }
                Some(e) => self.list_item(e, true),
                None => Self::nil(span),
            })
            .collect()
    }

    /// An argument, array item or index: `...` and `&expr` stand for any
    /// number of values there.
    fn list_item(&mut self, expr: &ast::Expr, by_ref: bool) -> Expr {
        let kind = match &expr.kind {
            ast::ExprKind::Params => {
                if !self.scopes.last().expect("a scope").variadic {
                    self.error(
                        "E3013",
                        "`...` outside of a function or codeblock with `...` parameters".to_string(),
                        expr.span,
                    );
                }
                ExprKind::Params { by_ref }
            }
            ast::ExprKind::Macro(text) => ExprKind::MacroList(Box::new(self.expr(text))),
            // Harbour does so only among arguments.
            ast::ExprKind::Call { name, .. } if by_ref && name.key() == "HB_ARRAYTOPARAMS" => {
                ExprKind::Spread(Box::new(self.expr(expr)))
            }
            _ => return self.expr(expr),
        };
        Expr {
            kind,
            span: expr.span,
        }
    }

    /// A hidden variable of the function (or of the codeblock with
    /// statements), seen from the current scope (a codeblock captures it
    /// like any local).
    fn hidden_var(&mut self, span: Span) -> Var {
        let name = self.hidden_name(span);
        self.lookup(&name)
    }

    fn hidden_name(&mut self, span: Span) -> ast::Ident {
        let owner = self.scopes.iter().rposition(|s| s.statements).unwrap_or(0);
        let name = format!("$REF{owner}_{}", self.scopes[owner].slots.len());
        self.scopes[owner].add_slot(name.clone());
        ast::Ident { name, span }
    }

    /// The hidden variable passed for `@target`, and the expressions that
    /// fill it before the call and store it back after the call. The parts
    /// of the target are evaluated once.
    fn elem_ref(&mut self, target: &ast::Expr, span: Span) -> Expr {
        let node = |kind| ast::Expr { kind, span };
        let assign = |target, value| {
            node(ast::ExprKind::Assign {
                target,
                op: None,
                value: Box::new(value),
            })
        };
        let mut before = Vec::new();
        let mut keep = |resolver: &mut Self, part: &ast::Expr| {
            let part = resolver.expr(part);
            let name = resolver.hidden_name(span);
            before.push(Expr {
                kind: ExprKind::AssignVar {
                    var: resolver.lookup(&name),
                    op: None,
                    value: Box::new(part),
                },
                span,
            });
            Box::new(node(ast::ExprKind::Var(name)))
        };
        let place = node(match &target.kind {
            ast::ExprKind::Index { base, index } => ast::ExprKind::Index {
                base: keep(self, base),
                index: keep(self, index),
            },
            ast::ExprKind::Send { object, message, .. } => ast::ExprKind::Send {
                object: match &object.kind {
                    // `Self` keeps its access to hidden messages.
                    ast::ExprKind::Var(_) => object.clone(),
                    _ => keep(self, object),
                },
                message: message.clone(),
                args: Vec::new(),
            },
            ast::ExprKind::Macro(name) => ast::ExprKind::Macro(keep(self, name)),
            _ => unreachable!("the parser checks what `@` takes"),
        });
        let value = self.hidden_name(span);
        let read = assign(ast::Target::Var(value.clone()), place.clone());
        before.push(self.expr(&read));
        let Ok(place) = ast::Target::from_expr(place) else {
            unreachable!("the parser checks what `@` takes")
        };
        let write = assign(place, node(ast::ExprKind::Var(value.clone())));
        let after = self.expr(&write);
        self.elem_refs.push(ElemRef { before, after });
        Expr {
            kind: ExprKind::Ref(self.lookup(&value)),
            span,
        }
    }

    /// Wraps a call whose arguments passed array elements by reference
    /// (`elem_refs` beyond `saved`): the elements are read into hidden
    /// variables before the call and stored back after it, so that
    /// `Foo( @a[ i ] )` changes `a[ i ]` as in xHarbour.
    fn with_elem_refs(&mut self, saved: Vec<ElemRef>, call: ExprKind, span: Span) -> ExprKind {
        let refs = std::mem::replace(&mut self.elem_refs, saved);
        if refs.is_empty() {
            return call;
        }
        let node = |kind| Expr { kind, span };
        let mut items = Vec::new();
        let mut after = Vec::new();
        for r in refs {
            items.extend(r.before);
            after.push(r.after);
        }
        let result = self.hidden_var(span);
        items.push(node(ExprKind::AssignVar {
            var: result.clone(),
            op: None,
            value: Box::new(node(call)),
        }));
        items.extend(after);
        items.push(node(ExprKind::Var(result)));
        ExprKind::List(items)
    }

    fn function(mut self, function: &ast::Function) -> Function {
        for param in &function.params {
            self.declare(param);
        }
        let mut body = Vec::new();
        if let (true, Some(first)) = (function.critical, function.body.first()) {
            // The lock comes before the declarations.
            self.stmt(first, &mut body);
            self.seen_executable = false;
            body.extend(self.block(&function.body[1..]));
        } else {
            body = self.block(&function.body);
        }
        let scope = self.scopes.pop().expect("function scope");
        Function {
            name: function.name.key(),
            kind: FunctionKind::Function,
            is_static: function.is_static,
            phase: function.phase,
            captures: Vec::new(),
            param_count: function.params.len() as u16,
            slots: scope.slots,
            line: self.line(function.span),
            span: function.span,
            body,
        }
    }

    fn block(&mut self, stmts: &[ast::Stmt]) -> Vec<Stmt> {
        let mut out = Vec::new();
        for stmt in stmts {
            self.stmt(stmt, &mut out);
        }
        out
    }

    fn push(&self, out: &mut Vec<Stmt>, kind: StmtKind, span: Span) {
        out.push(Stmt {
            kind,
            span,
            line: self.line(span),
        });
    }

    fn declaration_order(&mut self, word: &str, span: Span) {
        if self.seen_executable {
            self.error(
                "E3003",
                format!("{word} declaration follows an executable statement"),
                span,
            );
        }
    }

    /// Resolves a STATIC initializer in the init function's context.
    fn static_init(&mut self, name: &ast::Ident, init: &ast::Expr) -> Expr {
        if !is_constant(init) {
            self.an.diagnostics.push(
                Diagnostic::error(
                    "E3007",
                    format!("illegal initializer of STATIC `{}`", name.name),
                )
                .with_span(init.span)
                .with_note("a STATIC is initialized once, before the program starts, so its value must be a constant"),
            );
        }
        let names = self.scopes[0]
            .names
            .iter()
            .filter(|(_, b)| !matches!(b, Binding::Slot(_)))
            .map(|(k, b)| (k.clone(), *b))
            .collect();
        let mut resolver = Resolver::for_init(self.an, names);
        resolver.expr(init)
    }

    fn stmt(&mut self, stmt: &ast::Stmt, out: &mut Vec<Stmt>) {
        match &stmt.kind {
            ast::StmtKind::Local(decls) => {
                self.declaration_order("LOCAL", stmt.span);
                for decl in decls {
                    // The initializer is resolved before the name is visible.
                    let init = decl.init.as_ref().map(|e| self.expr(e));
                    let slot = self.declare(&decl.name);
                    if let Some(value) = init {
                        let span = decl.name.span.to(value.span);
                        let assign = Expr {
                            kind: ExprKind::AssignVar {
                                var: Var::Local(slot),
                                op: None,
                                value: Box::new(value),
                            },
                            span,
                        };
                        self.push(out, StmtKind::Expr(assign), span);
                    }
                }
                return;
            }
            ast::StmtKind::Static(decls) | ast::StmtKind::ThreadStatic(decls) => {
                self.declaration_order("STATIC", stmt.span);
                if self.implicit {
                    // Declared file-wide by `Analyzer::file_declarations`.
                    return;
                }
                for decl in decls {
                    let init = decl.init.as_ref().map(|e| self.static_init(&decl.name, e));
                    let index = self.an.new_static(&decl.name, Some(&self.function_name));
                    if matches!(stmt.kind, ast::StmtKind::ThreadStatic(_)) {
                        self.an.thread_statics.push(index);
                    }
                    self.bind(&decl.name, Binding::Static(index));
                    self.an.push_init(index, init, decl.name.span);
                }
                return;
            }
            ast::StmtKind::Global(_) | ast::StmtKind::GlobalExternal(_) => {
                // Declared file-wide by `Analyzer::file_declarations`.
                if !self.implicit || self.scopes.len() > 1 {
                    self.error(
                        "E3015",
                        "GLOBAL is allowed only before the first function of a file".to_string(),
                        stmt.span,
                    );
                }
                return;
            }
            ast::StmtKind::WithObject { object, body } => {
                self.seen_executable = true;
                let object = self.expr(object);
                let name = self.hidden_name(stmt.span);
                let var = self.lookup(&name);
                let assign = |value| Expr {
                    kind: ExprKind::AssignVar {
                        var: var.clone(),
                        op: None,
                        value: Box::new(value),
                    },
                    span: stmt.span,
                };
                let release = assign(Self::nil(stmt.span));
                self.push(out, StmtKind::Expr(assign(object)), stmt.span);
                self.with_objects.push(name);
                for stmt in body {
                    self.stmt(stmt, out);
                }
                self.with_objects.pop();
                out.push(Stmt {
                    line: out.last().map_or(0, |s| s.line),
                    kind: StmtKind::Expr(release),
                    span: stmt.span,
                });
                return;
            }
            ast::StmtKind::Memvar(names) => {
                self.declaration_order("MEMVAR", stmt.span);
                for name in names {
                    self.bind(name, Binding::Memvar);
                }
                return;
            }
            ast::StmtKind::Field { names, alias } => {
                self.declaration_order("FIELD", stmt.span);
                if self.implicit {
                    // Declared file-wide by `Analyzer::file_declarations`.
                    return;
                }
                let binding = self.an.field_binding(alias.as_ref());
                for name in names {
                    self.bind(name, binding);
                }
                return;
            }
            _ => {}
        }
        let declarations_open = std::mem::replace(&mut self.seen_executable, true);
        let kind = match &stmt.kind {
            ast::StmtKind::Local(_)
            | ast::StmtKind::Static(_)
            | ast::StmtKind::ThreadStatic(_)
            | ast::StmtKind::Global(_)
            | ast::StmtKind::GlobalExternal(_)
            | ast::StmtKind::WithObject { .. }
            | ast::StmtKind::Memvar(_)
            | ast::StmtKind::Field { .. } => unreachable!(),
            ast::StmtKind::Private(decls) | ast::StmtKind::Public(decls) => {
                let public = matches!(stmt.kind, ast::StmtKind::Public(_));
                let vars = decls
                    .iter()
                    .map(|d| (d.name.key(), d.init.as_ref().map(|e| self.expr(e))))
                    .collect();
                for decl in decls {
                    self.bind(&decl.name, Binding::Memvar);
                }
                StmtKind::MemvarDecl { public, vars }
            }
            ast::StmtKind::Parameters(names) => {
                // LOCAL and STATIC may follow PARAMETERS, as in Clipper.
                self.seen_executable = declarations_open;
                for name in names {
                    self.bind(name, Binding::Memvar);
                }
                StmtKind::Parameters(names.iter().map(|n| n.key()).collect())
            }
            ast::StmtKind::Expr(expr) => StmtKind::Expr(self.expr(expr)),
            ast::StmtKind::If {
                branches,
                else_branch,
            } => StmtKind::If {
                branches: branches
                    .iter()
                    .map(|(cond, body)| (self.expr(cond), self.block(body)))
                    .collect(),
                else_branch: else_branch
                    .as_ref()
                    .map(|b| self.block(b))
                    .unwrap_or_default(),
            },
            ast::StmtKind::Case {
                branches,
                otherwise,
            } => StmtKind::If {
                branches: branches
                    .iter()
                    .map(|(cond, body)| (self.expr(cond), self.block(body)))
                    .collect(),
                else_branch: otherwise
                    .as_ref()
                    .map(|b| self.block(b))
                    .unwrap_or_default(),
            },
            ast::StmtKind::While { cond, body } => {
                let cond = self.expr(cond);
                self.loops.push((self.seq_depth, self.finally_depth, true));
                let body = self.block(body);
                self.loops.pop();
                StmtKind::While { cond, body }
            }
            ast::StmtKind::Switch {
                value,
                cases,
                default,
            } => {
                let value = self.expr(value);
                let function = self.scopes.last_mut().expect("a scope");
                let slot = function.slots.len() as u16;
                function.slots.push(format!("$SWITCH{slot}"));
                self.loops.push((self.seq_depth, self.finally_depth, false));
                let cases = cases
                    .iter()
                    .map(|case| {
                        let constant = match &case.text {
                            Some(text) if text.len() == 1 => {
                                SwitchConst::Char(case.value, text.clone())
                            }
                            Some(text) => SwitchConst::Str(text.clone()),
                            None => SwitchConst::Int(case.value),
                        };
                        (constant, self.line(case.span), self.block(&case.body))
                    })
                    .collect();
                let default = default
                    .as_ref()
                    .map(|b| self.block(b))
                    .unwrap_or_default();
                self.loops.pop();
                StmtKind::Switch {
                    slot,
                    value,
                    cases,
                    default,
                }
            }
            ast::StmtKind::For {
                var,
                start,
                end,
                step,
                body,
            } => {
                let var = self.lookup(var);
                let start = self.expr(start);
                let end = self.expr(end);
                let step = step.as_ref().map(|s| self.expr(s));
                self.loops.push((self.seq_depth, self.finally_depth, true));
                let body = self.block(body);
                self.loops.pop();
                StmtKind::For {
                    var,
                    start,
                    end,
                    step,
                    body,
                }
            }
            ast::StmtKind::Exit | ast::StmtKind::Loop => {
                let is_exit = matches!(stmt.kind, ast::StmtKind::Exit);
                let word = if is_exit { "EXIT" } else { "LOOP" };
                // EXIT leaves the innermost loop or SWITCH, LOOP continues
                // the innermost loop (`hb_compLoopLoop()` in harbour.sly).
                let target = if is_exit {
                    self.loops.last()
                } else {
                    self.loops.iter().rev().find(|l| l.2)
                };
                match target {
                    None => {
                        self.error("E3005", format!("{word} outside of a loop"), stmt.span);
                    }
                    // Leaving a SEQUENCE or FINALLY by a jump is not
                    // allowed (`hb_compLoopExit` in harbour.sly).
                    Some(&(seq, finally, _))
                        if seq != self.seq_depth || finally != self.finally_depth =>
                    {
                        self.sequence_error(word, stmt.span);
                    }
                    Some(_) => {}
                }
                if is_exit {
                    StmtKind::Exit
                } else {
                    StmtKind::Loop
                }
            }
            ast::StmtKind::Return(value) => {
                if self.seq_depth > 0 {
                    self.sequence_error("RETURN", stmt.span);
                }
                StmtKind::Return(value.as_ref().map(|v| self.expr(v)))
            }
            ast::StmtKind::Sequence {
                body,
                recover,
                always: None,
            } => {
                self.seq_depth += 1;
                let body = self.block(body);
                self.seq_depth -= 1;
                let recover = recover.as_ref().map(|r| self.handler(r));
                StmtKind::Sequence { body, recover }
            }
            ast::StmtKind::Sequence {
                body,
                recover: catch,
                always: finally,
            }
            | ast::StmtKind::Try {
                body,
                catch,
                finally,
            } => {
                self.seq_depth += 1;
                let body = self.block(body);
                self.seq_depth -= 1;
                // EXIT/LOOP in a CATCH followed by FINALLY would skip it.
                let guarded = u32::from(finally.is_some());
                self.finally_depth += guarded;
                let catch = catch.as_ref().map(|c| self.handler(c));
                self.finally_depth -= guarded;
                let finally = finally.as_ref().map(|f| {
                    self.finally_depth += 1;
                    let body = self.block(f);
                    self.finally_depth -= 1;
                    body
                });
                StmtKind::Try {
                    is_try: matches!(stmt.kind, ast::StmtKind::Try { .. }),
                    body,
                    catch,
                    finally,
                }
            }
            ast::StmtKind::MacroDecl { public, names } => StmtKind::MacroDecl {
                public: *public,
                names: names.iter().map(|n| self.expr(n)).collect(),
            },
        };
        self.push(out, kind, stmt.span);
    }

    fn nil(span: Span) -> Expr {
        Expr {
            kind: ExprKind::Nil,
            span,
        }
    }

    fn codeblock(
        &mut self,
        params: &[ast::Ident],
        body: &ast::BlockBody,
        variadic: bool,
        span: Span,
    ) -> ExprKind {
        self.scopes.push(Scope {
            statements: matches!(body, ast::BlockBody::Stmts(_)),
            variadic,
            ..Scope::default()
        });
        for param in params {
            self.declare(param);
        }
        let body = match body {
            ast::BlockBody::Exprs(exprs) => self.block_exprs(exprs, span),
            ast::BlockBody::Stmts(stmts) => self.block_stmts(stmts, span),
        };
        let scope = self.scopes.pop().expect("block scope");
        let (captures, slots) = scope.captures.into_iter().unzip();
        let func = self.an.block_base + self.an.blocks.len() as u32;
        self.an.blocks.push(Function {
            name: format!("(b){}", self.function_name),
            kind: FunctionKind::Block,
            is_static: true,
            phase: Phase::Call,
            param_count: params.len() as u16,
            slots: scope.slots,
            captures: slots,
            body,
            span,
            line: self.line(span),
        });
        ExprKind::Block { func, captures }
    }

    /// The statements of a codeblock, a function body of its own. Without
    /// RETURN its value is NIL.
    fn block_stmts(&mut self, stmts: &[ast::Stmt], span: Span) -> Vec<Stmt> {
        let loops = std::mem::take(&mut self.loops);
        let elem_refs = std::mem::take(&mut self.elem_refs);
        let depths = (self.seq_depth, self.finally_depth, self.seen_executable, self.implicit);
        (self.seq_depth, self.finally_depth, self.seen_executable, self.implicit) =
            (0, 0, false, false);
        let mut body = self.block(stmts);
        (self.seq_depth, self.finally_depth, self.seen_executable, self.implicit) = depths;
        self.loops = loops;
        self.elem_refs = elem_refs;
        body.push(Stmt {
            span,
            line: body.last().map_or_else(|| self.line(span), |s| s.line),
            kind: StmtKind::Return(Some(Self::nil(span))),
        });
        body
    }

    fn block_exprs(&mut self, body: &[ast::Expr], span: Span) -> Vec<Stmt> {
        let mut exprs: Vec<Expr> = body.iter().map(|e| self.expr(e)).collect();
        let line = self.line(span);
        let result = exprs.pop().unwrap_or_else(|| Self::nil(span));
        let mut stmts: Vec<Stmt> = exprs
            .into_iter()
            .map(|e| Stmt {
                span: e.span,
                kind: StmtKind::Expr(e),
                line,
            })
            .collect();
        stmts.push(Stmt {
            span: result.span,
            kind: StmtKind::Return(Some(result)),
            line,
        });
        stmts
    }

    /// A codeblock that uses `&name` is compiled from its source text when
    /// it is created, unless it is just `{|| &name }`, which compiles
    /// `"{||" + name + "}"` (codeblock rule in `source/compiler/harbour.sly`).
    fn macro_block(
        &mut self,
        params: &[ast::Ident],
        body: &ast::BlockBody,
        variadic: bool,
        text: &str,
        span: Span,
    ) -> ExprKind {
        let string = |text: &str| Expr {
            kind: ExprKind::String(text.as_bytes().to_vec()),
            span,
        };
        let single = match body {
            ast::BlockBody::Exprs(exprs) => exprs.as_slice(),
            ast::BlockBody::Stmts(_) => &[],
        };
        if let [ast::Expr {
            kind: ast::ExprKind::Macro(name),
            ..
        }] = single
        {
            if matches!(name.kind, ast::ExprKind::Var(_)) {
                let plus = |left: Expr, right: Expr| Expr {
                    kind: ExprKind::Binary {
                        op: BinaryOp::Add,
                        left: Box::new(left),
                        right: Box::new(right),
                    },
                    span,
                };
                let text = plus(plus(string("{||"), self.expr(name)), string("}"));
                return ExprKind::Macro(Box::new(text));
            }
        }
        // Resolve the block only to find references to declared variables.
        let blocks = self.an.blocks.len();
        let outer = (self.macro_block_base, self.declared_refs);
        self.macro_block_base = Some(self.scopes.len());
        self.declared_refs = 0;
        self.codeblock(params, body, variadic, span);
        let declared = self.declared_refs > 0;
        (self.macro_block_base, self.declared_refs) = outer;
        self.an.blocks.truncate(blocks);
        if declared {
            self.error(
                "E3011",
                "Code block contains both macro and declared symbol references".to_string(),
                span,
            );
            return ExprKind::Nil;
        }
        ExprKind::Macro(Box::new(string(text)))
    }

    fn expr(&mut self, expr: &ast::Expr) -> Expr {
        let kind = match &expr.kind {
            ast::ExprKind::Nil => ExprKind::Nil,
            ast::ExprKind::Logical(v) => ExprKind::Logical(*v),
            ast::ExprKind::Date { year, month, day } => {
                ExprKind::Date(number::julian_day(*year, *month, *day))
            }
            ast::ExprKind::String(s) => self.string_literal(s, expr.span),
            ast::ExprKind::Number(text) => match number::parse_number(text) {
                Some(Number::Int(v)) => ExprKind::Int(v),
                Some(Number::Double {
                    value,
                    width,
                    decimals,
                }) => ExprKind::Double {
                    value,
                    width,
                    decimals,
                },
                None => {
                    self.error(
                        "E3006",
                        format!("invalid numeric literal `{text}`"),
                        expr.span,
                    );
                    ExprKind::Nil
                }
            },
            ast::ExprKind::Var(name) => ExprKind::Var(self.lookup(name)),
            ast::ExprKind::Memvar(name) => ExprKind::Var(Var::Memvar(name.key())),
            ast::ExprKind::Field { alias, name } => match self.field_target(alias, name) {
                FieldRef::Var(var) => ExprKind::Var(var),
                FieldRef::Aliased(alias) => ExprKind::AliasField {
                    alias,
                    name: name.key(),
                },
            },
            ast::ExprKind::Aliased { alias, expr: inner } => ExprKind::Aliased {
                area: match alias {
                    ast::Alias::Name(name) => Area::Name(name.key()),
                    ast::Alias::Expr(e) => Area::Expr(Box::new(self.expr(e))),
                },
                expr: Box::new(self.expr(inner)),
            },
            ast::ExprKind::FuncRef(name) => ExprKind::FuncRef(name.key()),
            ast::ExprKind::Ref(name) => {
                self.error(
                    "E3008",
                    format!("`@{}` is allowed only as a function argument", name.name),
                    expr.span,
                );
                ExprKind::Var(self.lookup(name))
            }
            ast::ExprKind::RefIndex { base, .. } | ast::ExprKind::RefTarget(base) => {
                self.error(
                    "E3008",
                    "`@` is allowed only as a function argument".to_string(),
                    expr.span,
                );
                return self.expr(base);
            }
            ast::ExprKind::Block {
                params,
                body,
                variadic,
                macro_text,
            } => match macro_text {
                None => self.codeblock(params, body, *variadic, expr.span),
                Some(text) => self.macro_block(params, body, *variadic, text, expr.span),
            },
            // The parser accepts `...` only where `list_item()` reads it.
            ast::ExprKind::Params => ExprKind::Nil,
            ast::ExprKind::With => match self.with_objects.last().cloned() {
                Some(name) => ExprKind::Var(self.lookup(&name)),
                None => {
                    self.error(
                        "E3014",
                        "message without an object outside of WITH OBJECT".to_string(),
                        expr.span,
                    );
                    ExprKind::Nil
                }
            },
            // The object of the innermost WITH OBJECT of the source.
            ast::ExprKind::Call { name, args } if args.is_empty() && name.key() == "HB_QWITH" => {
                match self.with_objects.last().cloned() {
                    Some(name) => ExprKind::Var(self.lookup(&name)),
                    None => ExprKind::Nil,
                }
            }
            ast::ExprKind::Macro(name) => ExprKind::Macro(Box::new(self.expr(name))),
            ast::ExprKind::MacroCall { name, args } => {
                let saved = std::mem::take(&mut self.elem_refs);
                let call = ExprKind::MacroCall {
                    name: Box::new(self.expr(name)),
                    args: self.args(args, expr.span),
                };
                self.with_elem_refs(saved, call, expr.span)
            }
            // `var:__enumIndex()` and the other messages of a FOR EACH
            // variable: Harbour sends them to the enumerator reference,
            // rHarbour asks the VM by the variable (`__EnumMsg()`).
            ast::ExprKind::Send {
                object,
                message,
                args,
            } if message.key().starts_with("__ENUM")
                && !matches!(&*message.key(), "__ENUMSTART" | "__ENUMSKIP" | "__ENUMSTOP")
                && matches!(&object.kind, ast::ExprKind::Var(_) | ast::ExprKind::Ref(_)) =>
            {
                let (ast::ExprKind::Var(var) | ast::ExprKind::Ref(var)) = &object.kind else {
                    unreachable!()
                };
                let mut call_args = vec![
                    Some(ast::Expr {
                        kind: ast::ExprKind::Ref(var.clone()),
                        span: object.span,
                    }),
                    Some(ast::Expr {
                        kind: ast::ExprKind::String(message.key().as_bytes()[6..].to_vec()),
                        span: message.span,
                    }),
                ];
                call_args.extend(args.iter().cloned());
                let call = ast::Expr {
                    kind: ast::ExprKind::Call {
                        name: ast::Ident {
                            name: "__ENUMMSG".to_string(),
                            span: message.span,
                        },
                        args: call_args,
                    },
                    span: expr.span,
                };
                return self.expr(&call);
            }
            ast::ExprKind::Send {
                object,
                message,
                args,
            } => {
                let saved = std::mem::take(&mut self.elem_refs);
                let call = ExprKind::Send {
                    object: Box::new(self.expr(object)),
                    message: message.key(),
                    args: self.args(args, expr.span),
                };
                self.with_elem_refs(saved, call, expr.span)
            }
            ast::ExprKind::List(items) => {
                ExprKind::List(items.iter().map(|item| self.expr(item)).collect())
            }
            ast::ExprKind::IIf {
                cond,
                then_expr,
                else_expr,
            } => {
                let mut branch = |e: &Option<Box<ast::Expr>>| match e {
                    Some(e) => self.expr(e),
                    None => Self::nil(expr.span),
                };
                let then_expr = Box::new(branch(then_expr));
                let else_expr = Box::new(branch(else_expr));
                ExprKind::IIf {
                    cond: Box::new(self.expr(cond)),
                    then_expr,
                    else_expr,
                }
            }
            ast::ExprKind::Call { name, args } if name.key() == "_GET_" => {
                let call = self.get_call(name, args, expr.span);
                return self.expr(&call);
            }
            ast::ExprKind::Call { name, args } => {
                let saved = std::mem::take(&mut self.elem_refs);
                let call = ExprKind::Call {
                    name: name.key(),
                    args: self.args(args, expr.span),
                };
                self.with_elem_refs(saved, call, expr.span)
            }
            ast::ExprKind::Unary { op, expr } => ExprKind::Unary {
                op: *op,
                expr: Box::new(self.expr(expr)),
            },
            ast::ExprKind::Binary { op, left, right } => ExprKind::Binary {
                op: *op,
                left: Box::new(self.expr(left)),
                right: Box::new(self.expr(right)),
            },
            ast::ExprKind::Array(items) => ExprKind::Array(
                items
                    .iter()
                    .map(|item| match item {
                        // `{ @name }`: the item stands for the variable.
                        Some(ast::Expr { kind: ast::ExprKind::Ref(_), .. }) => {
                            let mut items = self.args(std::slice::from_ref(item), expr.span);
                            items.pop().expect("one item")
                        }
                        Some(e) => self.list_item(e, false),
                        None => Self::nil(expr.span),
                    })
                    .collect(),
            ),
            ast::ExprKind::Index { base, index } => ExprKind::Index {
                base: Box::new(self.expr(base)),
                index: Box::new(self.list_item(index, false)),
            },
            ast::ExprKind::Assign { target, op, value } => {
                let value = Box::new(self.expr(value));
                match target {
                    ast::Target::Var(name) => ExprKind::AssignVar {
                        var: self.lookup(name),
                        op: *op,
                        value,
                    },
                    ast::Target::Memvar(name) => ExprKind::AssignVar {
                        var: Var::Memvar(name.key()),
                        op: *op,
                        value,
                    },
                    ast::Target::Field { alias, name } => match self.field_target(alias, name) {
                        FieldRef::Var(var) => ExprKind::AssignVar {
                            var,
                            op: *op,
                            value,
                        },
                        FieldRef::Aliased(alias) => ExprKind::AssignAliasField {
                            alias,
                            name: name.key(),
                            op: *op,
                            value,
                        },
                    },
                    ast::Target::Index { base, index } => ExprKind::AssignIndex {
                        base: Box::new(self.expr(base)),
                        index: Box::new(self.list_item(index, false)),
                        op: *op,
                        value,
                    },
                    ast::Target::Macro(name) => ExprKind::AssignMacro {
                        name: Box::new(self.expr(name)),
                        op: *op,
                        value,
                    },
                    ast::Target::Send { object, message } => ExprKind::AssignSend {
                        object: Box::new(self.expr(object)),
                        message: message.key(),
                        op: *op,
                        value,
                    },
                }
            }
            ast::ExprKind::IncDec {
                target,
                increment,
                prefix,
            } => match target {
                ast::Target::Var(name) => ExprKind::IncDec {
                    var: self.lookup(name),
                    increment: *increment,
                    prefix: *prefix,
                },
                ast::Target::Memvar(name) => ExprKind::IncDec {
                    var: Var::Memvar(name.key()),
                    increment: *increment,
                    prefix: *prefix,
                },
                ast::Target::Field { alias, name } => match self.field_target(alias, name) {
                    FieldRef::Var(var) => ExprKind::IncDec {
                        var,
                        increment: *increment,
                        prefix: *prefix,
                    },
                    FieldRef::Aliased(alias) => ExprKind::IncDecAliasField {
                        alias,
                        name: name.key(),
                        increment: *increment,
                        prefix: *prefix,
                    },
                },
                ast::Target::Index { base, index } => ExprKind::IncDecIndex {
                    base: Box::new(self.expr(base)),
                    index: Box::new(self.list_item(index, false)),
                    increment: *increment,
                    prefix: *prefix,
                },
                ast::Target::Macro(name) => ExprKind::IncDecMacro {
                    name: Box::new(self.expr(name)),
                    increment: *increment,
                    prefix: *prefix,
                },
                ast::Target::Send { object, message } => ExprKind::IncDecSend {
                    object: Box::new(self.expr(object)),
                    message: message.key(),
                    increment: *increment,
                    prefix: *prefix,
                },
            },
        };
        Expr {
            kind,
            span: expr.span,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rharbour_source::SourceMap;

    fn analyze_text(text: &str) -> (Program, String) {
        let mut map = SourceMap::new();
        let id = map.add("t.prg", text);
        let mut diags = Diagnostics::new();
        let stream =
            rharbour_pp::preprocess(&mut map, id, &rharbour_pp::Options::default(), &mut diags)
                .stream;
        let module = rharbour_syntax::parse(&map, &stream, "t", &mut diags);
        let program = analyze(&map, &module, &mut diags);
        (program, diags.render(&map))
    }

    #[test]
    fn binds_parameters_and_locals_to_slots() {
        let (program, errors) =
            analyze_text("FUNCTION F( a, b )\nLOCAL c := a, d\nd := b\nRETURN c\n");
        assert_eq!(errors, "");
        let f = &program.functions[0];
        assert_eq!(f.param_count, 2);
        assert_eq!(f.slots, vec!["A", "B", "C", "D"]);
        assert!(matches!(
            &f.body[0].kind,
            StmtKind::Expr(Expr {
                kind: ExprKind::AssignVar {
                    var: Var::Local(2),
                    ..
                },
                ..
            })
        ));
        assert_eq!(f.body[0].line, 2);
    }

    #[test]
    fn names_are_case_insensitive() {
        let (_, errors) = analyze_text("PROCEDURE P\nLOCAL nCount := 1\n? NCOUNT + ncount\n");
        assert_eq!(errors, "");
    }

    #[test]
    fn reports_semantic_errors() {
        let (_, errors) =
            analyze_text("PROCEDURE P( a )\nLOCAL a\n? 1\nLOCAL b\nSTATIC s := F()\nx := @a\nEXIT\nPROCEDURE p\n");
        for code in ["E3002", "E3003", "E3007", "E3008", "E3005", "E3001"] {
            assert!(errors.contains(code), "missing {code} in\n{errors}");
        }
    }

    #[test]
    fn reports_misplaced_harbour_syntax() {
        let (_, errors) = analyze_text("PROCEDURE P( a )\nF( a, ... )\n");
        assert!(errors.contains("E3013"), "{errors}");
        // The codeblock around it decides, not the function.
        let (_, errors) = analyze_text("PROCEDURE P( ... )\nx := {|| F( ... ) }\n");
        assert!(errors.contains("E3013"), "{errors}");
        let (_, errors) = analyze_text("PROCEDURE P()\nx := {|...| F( ... ) }\n");
        assert_eq!(errors, "");
        let (_, errors) = analyze_text("PROCEDURE P( o )\nWITH OBJECT o\n:a()\nEND\n:b()\n");
        assert_eq!(errors.matches("E3014").count(), 1, "{errors}");
        let (_, errors) = analyze_text("PROCEDURE P()\nGLOBAL a\n");
        assert!(errors.contains("E3015"), "{errors}");
    }

    #[test]
    fn codeblocks_with_statements_have_variables_of_their_own() {
        let (program, errors) = analyze_text(
            "PROCEDURE P( n )\nLOCAL b := {|x|\nLOCAL y := x\nn += y\nRETURN y\n}\nEval( b, 1 )\n",
        );
        assert_eq!(errors, "");
        let block = program
            .functions
            .iter()
            .find(|f| f.kind == FunctionKind::Block)
            .expect("a codeblock");
        assert_eq!(block.param_count, 1);
        assert_eq!(block.slots, ["X", "Y", "N"]);
        assert_eq!(block.captures, [2]);
        let (_, errors) =
            analyze_text("PROCEDURE P()\nWHILE .T.\nx := {||\nEXIT\n}\nENDDO\n");
        assert!(errors.contains("E3005"), "{errors}");
    }

    fn assigned(stmt: &Stmt) -> (&Var, &Expr) {
        match &stmt.kind {
            StmtKind::Expr(Expr {
                kind: ExprKind::AssignVar { var, value, .. },
                ..
            }) => (var, value),
            other => panic!("not an assignment: {other:?}"),
        }
    }

    #[test]
    fn initializer_cannot_see_its_own_variable() {
        let (program, errors) = analyze_text("PROCEDURE P\nLOCAL a := a\n");
        assert_eq!(errors, "");
        let (var, value) = assigned(&program.functions[0].body[0]);
        assert_eq!(var, &Var::Local(0));
        assert_eq!(value.kind, ExprKind::Var(Var::Unknown("A".into())));
    }

    #[test]
    fn undeclared_names_are_fields_or_memvars() {
        let (program, errors) = analyze_text("PROCEDURE P\nMEMVAR m\nx := m\nPRIVATE y := M->z\nx := q\n");
        assert_eq!(errors, "");
        let (var, value) = assigned(&program.functions[0].body[0]);
        // An undeclared name is assigned as a memvar but read as a field
        // first (HB_P_POPVARIABLE and HB_P_PUSHVARIABLE).
        assert_eq!(var, &Var::Unknown("X".into()));
        assert_eq!(value.kind, ExprKind::Var(Var::Memvar("M".into())));
        let (_, value) = assigned(&program.functions[0].body[2]);
        assert_eq!(value.kind, ExprKind::Var(Var::Unknown("Q".into())));
    }

    #[test]
    fn field_declarations() {
        let (program, errors) = analyze_text(
            "FIELD f IN cust\nPROCEDURE P\nFIELD g\nLOCAL l\nl := f\nl := g\ng := 1\nFoo( @g )\n",
        );
        assert!(errors.contains("E3012"), "{errors}");
        let body = &program.functions[0].body;
        let (_, value) = assigned(&body[0]);
        assert_eq!(
            value.kind,
            ExprKind::Var(Var::Field {
                alias: Some("CUST".into()),
                name: "F".into()
            })
        );
        let (_, value) = assigned(&body[1]);
        assert_eq!(value.kind, ExprKind::Var(Var::Field { alias: None, name: "G".into() }));
        let (var, _) = assigned(&body[2]);
        assert_eq!(var, &Var::Field { alias: None, name: "G".into() });
    }

    #[test]
    fn statics_are_module_wide_slots() {
        let (program, errors) = analyze_text(
            "STATIC s := 1\nPROCEDURE P\nSTATIC t := { 2 }\ns := t\nPROCEDURE Q\nSTATIC s\n? s\n",
        );
        assert_eq!(errors, "");
        // The implicit procedure only declared statics, so it is dropped.
        let names: Vec<_> = program.functions.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["P", "Q", INIT_STATICS]);
        assert_eq!(program.static_count, 3);
        assert_eq!(program.init, Some(2));
        assert_eq!(program.functions[2].body.len(), 2);
        let (var, value) = assigned(&program.functions[0].body[0]);
        assert_eq!(var, &Var::Static(0));
        assert_eq!(value.kind, ExprKind::Var(Var::Static(1)));
        let StmtKind::Expr(Expr {
            kind: ExprKind::Call { args, .. },
            ..
        }) = &program.functions[1].body[0].kind
        else {
            panic!()
        };
        assert_eq!(args[0].kind, ExprKind::Var(Var::Static(2)));
    }

    #[test]
    fn codeblocks_capture_through_nesting() {
        let (program, errors) =
            analyze_text("PROCEDURE P\nLOCAL a, b\nb := {|x| {|y| a + x + y } }\n");
        assert_eq!(errors, "");
        let (_, value) = assigned(&program.functions[0].body[0]);
        assert_eq!(
            value.kind,
            ExprKind::Block {
                func: 2,
                captures: vec![0]
            }
        );
        // Blocks are added innermost first.
        let inner = &program.functions[1];
        let outer = &program.functions[2];
        assert_eq!(outer.name, "(b)P");
        assert_eq!(outer.slots, ["X", "A"]);
        assert_eq!(inner.slots, ["Y", "A", "X"]);
        let StmtKind::Return(Some(Expr {
            kind: ExprKind::Block { func, captures },
            ..
        })) = &outer.body[0].kind
        else {
            panic!()
        };
        assert_eq!((*func, captures.as_slice()), (1, &[1u16, 0][..]));
    }

    #[test]
    fn sequence_rules() {
        let (_, errors) = analyze_text(
            "PROCEDURE P\nLOCAL i\nBEGIN SEQUENCE\nRETURN\nEND\n\
             FOR i := 1 TO 2\nBEGIN SEQUENCE\nEXIT\nRECOVER\nLOOP\nEND\nNEXT\n\
             FOR i := 1 TO 2\nTRY\n? 1\nCATCH\nEXIT\nFINALLY\n? 2\nEND\nNEXT\n",
        );
        assert_eq!(errors.matches("E3009").count(), 3, "{errors}");
        assert!(errors.contains("Invalid RETURN from within of SEQUENCE code"));
        assert!(errors.contains("Invalid EXIT from within of SEQUENCE code"));
        // A loop inside the sequence and RECOVER/CATCH without FINALLY are fine.
        let (_, errors) = analyze_text(
            "PROCEDURE P\nLOCAL i\nBEGIN SEQUENCE\nFOR i := 1 TO 2\nEXIT\nNEXT\nEND\n\
             TRY\n? 1\nCATCH\nRETURN\nEND\n",
        );
        assert_eq!(errors, "");
    }

    #[test]
    fn macro_rules() {
        let (program, errors) = analyze_text(
            "PROCEDURE P\nMEMVAR m\nLOCAL l\n? \"&m and &x.\", \"a & b\"\n? \"&l\"\n\
             ? {|| &m }, {|p| &m + p }, {|| &m + l }\n",
        );
        assert!(errors.contains("Macro of declared symbol: 'L'"), "{errors}");
        assert!(
            errors.contains("Code block contains both macro and declared symbol references"),
            "{errors}"
        );
        assert_eq!(errors.matches("error[").count(), 2, "{errors}");
        let StmtKind::Expr(Expr {
            kind: ExprKind::Call { args, .. },
            ..
        }) = &program.functions[0].body[0].kind
        else {
            panic!()
        };
        assert!(matches!(args[0].kind, ExprKind::MacroText(_)));
        assert!(matches!(args[1].kind, ExprKind::String(_)));
    }
}
