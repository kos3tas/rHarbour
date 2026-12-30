use crate::ast::*;
use rharbour_diagnostics::{Diagnostic, Diagnostics};
use rharbour_lexer::{Token, TokenKind, TokenStream, SOURCE_TEXT};
use rharbour_source::{SourceMap, Span};

/// Parses one preprocessed module. `module_name` names the implicit procedure
/// that holds statements written before the first FUNCTION or PROCEDURE.
pub fn parse(
    sources: &SourceMap,
    stream: &TokenStream,
    module_name: &str,
    diagnostics: &mut Diagnostics,
) -> Module {
    let mut parser = Parser::new(sources, stream, diagnostics);
    parser.module(module_name)
}

/// Parses the text of a macro: one expression and nothing after it.
pub fn parse_macro(
    sources: &SourceMap,
    stream: &TokenStream,
    diagnostics: &mut Diagnostics,
) -> Option<Expr> {
    macro_items(sources, stream, diagnostics, false)?.pop()
}

/// Parses a macro used as a list of values: `f( &cList )`.
pub fn parse_macro_list(
    sources: &SourceMap,
    stream: &TokenStream,
    diagnostics: &mut Diagnostics,
) -> Option<Vec<Expr>> {
    macro_items(sources, stream, diagnostics, true)
}

fn macro_items(
    sources: &SourceMap,
    stream: &TokenStream,
    diagnostics: &mut Diagnostics,
    list: bool,
) -> Option<Vec<Expr>> {
    let mut parser = Parser::new(sources, stream, diagnostics);
    let mut items = vec![parser.expr().ok()?];
    while list && parser.eat(TokenKind::Comma) {
        items.push(parser.expr().ok()?);
    }
    parser.eat(TokenKind::Newline);
    if parser.kind() != TokenKind::Eof {
        parser.unexpected("end of the macro");
        return None;
    }
    Some(items)
}

struct Parser<'a> {
    sources: &'a SourceMap,
    stream: &'a TokenStream,
    tokens: &'a [Token],
    pos: usize,
    diagnostics: &'a mut Diagnostics,
    /// Codeblocks being parsed.
    block_depth: usize,
    /// A macro variable was used in the outermost codeblock being parsed.
    block_macro: bool,
    /// Codeblocks with statements being parsed.
    stmt_blocks: usize,
    /// Statements that follow the one just parsed: a declaration of names
    /// and macros becomes several.
    more_stmts: Vec<Stmt>,
}

/// Marker for a syntax error that was already reported.
struct Reported;

type PResult<T> = Result<T, Reported>;

/// Words that end a block when they start a statement.
const BLOCK_END: [&str; 11] = [
    "DEFAULT",
    "ENDSWITCH",
    "ELSE",
    "ELSEIF",
    "ENDIF",
    "END",
    "ENDDO",
    "NEXT",
    "CASE",
    "OTHERWISE",
    "ENDCASE",
];

/// Statement keywords, including the second words of two-word statements.
/// As in Clipper and xHarbour (`LEX_ABBREVIATE 4` in harbour.slx), a word of
/// at least four letters that starts a keyword stands for the keyword:
/// `PRIV` is `PRIVATE`, `ENDI` is `ENDIF`, `RETU` is `RETURN`.
const KEYWORDS: [&str; 39] = [
    "ANNOUNCE",
    "BEGIN",
    "BREAK",
    "CASE",
    "CATCH",
    "DECLARE",
    "DEFAULT",
    "EACH",
    "ELSE",
    "ELSEIF",
    "END",
    "ENDCASE",
    "ENDDO",
    "ENDIF",
    "ENDSWITCH",
    "EXIT",
    "EXTERNAL",
    "FIELD",
    "FINALLY",
    "FUNCTION",
    "LOCAL",
    "LOOP",
    "MEMVAR",
    "NEXT",
    "OTHERWISE",
    "PARAMETERS",
    "PRIVATE",
    "PROCEDURE",
    "PUBLIC",
    "RECOVER",
    "RETURN",
    "SEQUENCE",
    "STATIC",
    "STEP",
    "SWITCH",
    "USING",
    "WHILE",
    "FOR",
    "IF",
];

/// The keyword an upper-case word stands for: the keyword itself or an
/// abbreviation of at least four letters. Other words come back unchanged.
fn keyword(word: String) -> String {
    if word.len() < 4 || KEYWORDS.contains(&word.as_str()) {
        return word;
    }
    match KEYWORDS.iter().find(|k| k.starts_with(word.as_str())) {
        Some(k) => (*k).to_string(),
        None => word,
    }
}

/// The value of a SWITCH constant (harbour.sly `Constant`): an integer,
/// negated, added or subtracted, in parentheses, or a one-character string
/// (its code).
fn switch_constant(expr: &Expr) -> Option<i64> {
    match &expr.kind {
        // `CASE Chr( 13 )` is a string of one character.
        ExprKind::Call { name, args } if name.key() == "CHR" => match args.as_slice() {
            [Some(code)] if matches!(code.kind, ExprKind::Number(_)) => {
                switch_constant(code).map(|code| code & 0xFF)
            }
            _ => None,
        },
        ExprKind::Number(text) => {
            let text = text.as_str();
            match text.get(..2) {
                Some("0x" | "0X") => i64::from_str_radix(&text[2..], 16).ok(),
                Some("0b" | "0B") => i64::from_str_radix(&text[2..], 2).ok(),
                _ if text.bytes().all(|b| b.is_ascii_digit()) => text.parse().ok(),
                _ => None,
            }
        }
        ExprKind::String(bytes) if bytes.len() == 1 => Some(i64::from(bytes[0])),
        ExprKind::Unary {
            op: UnaryOp::Neg,
            expr,
        } if matches!(expr.kind, ExprKind::Number(_)) => switch_constant(expr).map(|v| -v),
        ExprKind::Binary { .. } => {
            // The grammar rules bind to the right: `7 - 1 + 1` is
            // `7 - (1 + 1)` in xHarbour. Flatten the left-bound chain and
            // fold it from the right.
            let mut operands = Vec::new();
            let mut ops = Vec::new();
            let mut node = expr;
            while let ExprKind::Binary { op, left, right } = &node.kind {
                if !matches!(
                    op,
                    BinaryOp::Add | BinaryOp::Sub | BinaryOp::BitOr | BinaryOp::BitAnd
                ) {
                    return None;
                }
                // A group in parentheses (its span starts before its left
                // operand) is one operand.
                if !std::ptr::eq(node, expr) && node.span.start != left.span.start {
                    break;
                }
                operands.push(switch_constant(right)?);
                ops.push(*op);
                node = left;
            }
            let mut value = switch_constant(node)?;
            // operands and ops are in reverse order: a0 op0 a1 op1 a2 …
            operands.push(value);
            operands.reverse();
            ops.reverse();
            value = *operands.last().expect("operands");
            for (i, op) in ops.iter().enumerate().rev() {
                value = match op {
                    BinaryOp::Add => operands[i].wrapping_add(value),
                    BinaryOp::BitOr => operands[i] | value,
                    BinaryOp::BitAnd => operands[i] & value,
                    _ => operands[i].wrapping_sub(value),
                };
            }
            Some(value)
        }
        ExprKind::List(items) if items.len() == 1 => switch_constant(&items[0]),
        // `hb_keyCode( "+" )` and `Asc( "+" )` are constants in Harbour.
        ExprKind::Call { name, args } if matches!(name.key().as_str(), "HB_KEYCODE" | "ASC") => {
            match args.as_slice() {
                [Some(Expr { kind: ExprKind::String(bytes), .. })] => {
                    Some(bytes.first().map_or(0, |b| i64::from(*b)))
                }
                _ => None,
            }
        }
        _ => None,
    }
}

impl<'a> Parser<'a> {
    fn new(
        sources: &'a SourceMap,
        stream: &'a TokenStream,
        diagnostics: &'a mut Diagnostics,
    ) -> Self {
        Parser {
            sources,
            stream,
            tokens: &stream.tokens,
            pos: 0,
            diagnostics,
            block_depth: 0,
            block_macro: false,
            stmt_blocks: 0,
            more_stmts: Vec::new(),
        }
    }

    // ----- token helpers -------------------------------------------------

    fn tok(&self) -> Token {
        self.tokens[self.pos]
    }

    fn kind(&self) -> TokenKind {
        self.tok().kind
    }

    fn kind_at(&self, offset: usize) -> TokenKind {
        self.tokens
            .get(self.pos + offset)
            .map_or(TokenKind::Eof, |t| t.kind)
    }

    fn text(&self, token: Token) -> &str {
        self.stream.text(self.sources, token)
    }

    fn bump(&mut self) -> Token {
        let token = self.tok();
        if token.kind != TokenKind::Eof {
            self.pos += 1;
        }
        token
    }

    fn eat(&mut self, kind: TokenKind) -> bool {
        if self.kind() == kind {
            self.bump();
            true
        } else {
            false
        }
    }

    /// Upper-case keyword text of the token at `offset` when it is an
    /// identifier; an abbreviated keyword gives the whole keyword.
    fn word_at(&self, offset: usize) -> Option<String> {
        let token = *self.tokens.get(self.pos + offset)?;
        (token.kind == TokenKind::Ident)
            .then(|| keyword(self.text(token).to_ascii_uppercase()))
    }

    /// Skips `AS type` after a name in a declaration. The types are for
    /// the reader and for the checks of xHarbour (`-w3`); the value of a
    /// variable can be of any type.
    fn skip_type(&mut self) {
        if !self.at_word("AS") || self.kind_at(1) != TokenKind::Ident {
            return;
        }
        self.bump();
        let mut word = self.word_at(0);
        self.bump();
        if word.as_deref() == Some("ARRAY") && self.at_word("OF") {
            self.bump();
            word = self.word_at(0);
            self.bump();
        }
        if matches!(word.as_deref(), Some("CLASS" | "ENUMERATION")) && self.kind() == TokenKind::Ident {
            self.bump();
        }
    }

    fn at_word(&self, word: &str) -> bool {
        self.word_at(0).as_deref() == Some(word)
    }

    fn error_at(&mut self, span: Span, code: &'static str, message: impl Into<String>) -> Reported {
        self.diagnostics
            .push(Diagnostic::error(code, message).with_span(span));
        Reported
    }

    fn unexpected(&mut self, expected: &str) -> Reported {
        let token = self.tok();
        let found = match token.kind {
            TokenKind::Newline => "end of line".to_string(),
            TokenKind::Eof => "end of file".to_string(),
            _ => format!("`{}`", self.text(token)),
        };
        self.error_at(
            token.span,
            "E2001",
            format!("expected {expected}, found {found}"),
        )
    }

    fn expect(&mut self, kind: TokenKind, expected: &str) -> PResult<Token> {
        if self.kind() == kind {
            Ok(self.bump())
        } else {
            Err(self.unexpected(expected))
        }
    }

    fn expect_end_of_statement(&mut self) -> PResult<()> {
        if self.kind() == TokenKind::Eof || self.eat(TokenKind::Newline) {
            Ok(())
        } else {
            Err(self.unexpected("end of statement"))
        }
    }

    fn skip_statement(&mut self) {
        while !matches!(self.kind(), TokenKind::Newline | TokenKind::Eof) {
            self.bump();
        }
        self.eat(TokenKind::Newline);
    }

    fn ident(&mut self, expected: &str) -> PResult<Ident> {
        let token = self.expect(TokenKind::Ident, expected)?;
        Ok(Ident {
            name: self.text(token).to_string(),
            span: token.span,
        })
    }

    fn span_from(&self, start: Span) -> Span {
        let end = self.tokens[self.pos.saturating_sub(1)].span;
        start.to(end)
    }

    // ----- module and functions ------------------------------------------

    fn module(&mut self, module_name: &str) -> Module {
        let mut functions = Vec::new();
        self.eat(TokenKind::Newline);
        // Statements before the first FUNCTION/PROCEDURE form an implicit procedure.
        let start = self.tok().span;
        if !self.at_function_header() && self.kind() != TokenKind::Eof {
            let body = self.function_body();
            functions.push(Function {
                kind: FunctionKind::Implicit,
                is_static: false,
                phase: Phase::Call,
                variadic: false,
                critical: false,
                name: Ident {
                    name: module_name.to_ascii_uppercase(),
                    span: Span::new(start.file, 0, 0),
                },
                params: Vec::new(),
                body,
                span: self.span_from(start),
            });
        }
        while self.kind() != TokenKind::Eof {
            match self.function() {
                Ok(function) => functions.push(function),
                Err(Reported) => {
                    self.skip_statement();
                    // Keep the statements of a function with a broken header.
                    self.function_body();
                }
            }
        }
        Module { functions }
    }

    fn at_function_header(&self) -> bool {
        self.function_header().is_some()
    }

    /// `[INIT | EXIT | UTILITY | CRITICAL] [STATIC] FUNCTION | PROCEDURE
    /// name`: the number of words before FUNCTION or PROCEDURE, when the
    /// function runs and whether it is STATIC. UTILITY (xHarbour) changes
    /// nothing.
    fn function_header(&self) -> Option<(usize, Phase, bool)> {
        let mut at = 0;
        let mut phase = Phase::Call;
        match self.word_at(0).as_deref() {
            Some("INIT") => (at, phase) = (1, Phase::Init),
            Some("EXIT") => (at, phase) = (1, Phase::Exit),
            Some("UTILITY" | "CRITICAL") => at = 1,
            _ => {}
        }
        let is_static = phase == Phase::Call && self.word_at(at).as_deref() == Some("STATIC");
        at += usize::from(is_static);
        (matches!(self.word_at(at).as_deref(), Some("FUNCTION" | "PROCEDURE"))
            && self.kind_at(at + 1) == TokenKind::Ident)
            .then_some((at, phase, is_static))
    }

    fn function(&mut self) -> PResult<Function> {
        let start = self.tok().span;
        let critical = self.at_word("CRITICAL");
        let (words, phase, is_static) = self.function_header().unwrap_or_default();
        for _ in 0..words {
            self.bump();
        }
        let kind = if self.word_at(0).as_deref() == Some("FUNCTION") {
            FunctionKind::Function
        } else {
            FunctionKind::Procedure
        };
        self.bump();
        let mut name = self.ident("function name")?;
        if phase != Phase::Call {
            // As in xHarbour, so that no call can reach it and modules can
            // use the same name.
            name.name.push('$');
        }
        let mut params = Vec::new();
        // `( a, ... )`: any number of further parameters, read with
        // HB_AParams() and PValue() or passed on by `...`.
        let mut variadic = false;
        if self.eat(TokenKind::LParen) && !self.eat(TokenKind::RParen) {
            (params, variadic) = self.params("parameter name", TokenKind::RParen, "`)`")?;
        }
        self.skip_type();
        self.expect_end_of_statement()?;
        let mut body = self.function_body();
        if critical {
            let name = Ident { name: "__CRITICAL".to_string(), span: name.span };
            let span = name.span;
            let call = Expr { kind: ExprKind::Call { name, args: Vec::new() }, span };
            body.insert(0, Stmt { kind: StmtKind::Expr(call), span });
        }
        Ok(Function {
            kind,
            is_static,
            phase,
            name,
            params,
            variadic,
            critical,
            body,
            span: self.span_from(start),
        })
    }

    /// Parameter names up to and including `close`, and whether `...` ends
    /// them.
    fn params(&mut self, what: &str, close: TokenKind, close_text: &str) -> PResult<(Vec<Ident>, bool)> {
        let mut params = Vec::new();
        loop {
            if self.eat(TokenKind::Ellipsis) {
                self.expect(close, close_text)?;
                return Ok((params, true));
            }
            params.push(self.ident(what)?);
            self.skip_type();
            if self.eat(close) {
                return Ok((params, false));
            }
            self.expect(TokenKind::Comma, &format!("`,` or {close_text}"))?;
        }
    }

    /// A function body runs until the next function header or the end of
    /// file. A stray block-closing word (e.g. ENDIF without IF) is reported
    /// and skipped.
    fn function_body(&mut self) -> Vec<Stmt> {
        let mut body = Vec::new();
        loop {
            body.extend(self.block(&[]));
            if self.kind() == TokenKind::Eof || self.at_function_header() {
                return body;
            }
            let token = self.tok();
            let word = self.text(token).to_string();
            self.error_at(
                token.span,
                "E2002",
                format!("`{word}` without a matching opening statement"),
            );
            self.skip_statement();
        }
    }

    // ----- statements ------------------------------------------------------

    /// Parses statements until a block-ending word, a function header or EOF.
    /// `ends` lists the words that legitimately close the current block.
    fn block(&mut self, ends: &[&str]) -> Vec<Stmt> {
        let mut stmts = Vec::new();
        loop {
            while self.eat(TokenKind::Newline) {}
            if self.kind() == TokenKind::Eof || self.at_function_header() || self.at_block_end() {
                return stmts;
            }
            if let Some(word) = self.word_at(0) {
                let next = self.kind_at(1);
                let is_end_word =
                    ends.contains(&word.as_str()) || BLOCK_END.contains(&word.as_str());
                // `END := 1` or `NEXT(…)` would be an expression, not a block end;
                // `CASE (…)` and `ELSEIF (…)` stay clauses, as in xHarbour.
                let clause = matches!(word.as_str(), "CASE" | "ELSEIF")
                    && ends.contains(&word.as_str())
                    && next == TokenKind::LParen;
                if is_end_word
                    && (clause || !matches!(next, TokenKind::Assign | TokenKind::LParen | TokenKind::Eq))
                {
                    return stmts;
                }
            }
            if let Some(stmt) = self.statement_or_recover() {
                stmts.push(stmt);
                stmts.append(&mut self.more_stmts);
            }
        }
    }

    /// At the `}` that ends a codeblock with statements.
    fn at_block_end(&self) -> bool {
        self.stmt_blocks > 0 && self.kind() == TokenKind::RBrace
    }

    /// `REQUEST name, …`, `EXTERNAL name, …`, `DYNAMIC name, …` and
    /// `ANNOUNCE name` only link modules in xHarbour: here every function
    /// is found when it is called.
    fn request(&mut self) -> PResult<bool> {
        if self.at_type_declaration() {
            self.type_declaration()?;
            self.expect_end_of_statement()?;
            return Ok(true);
        }
        if self.kind_at(1) != TokenKind::Ident
            || !matches!(self.word_at(0).as_deref(), Some("REQUEST" | "EXTERNAL" | "DYNAMIC" | "ANNOUNCE"))
        {
            return Ok(false);
        }
        self.names()?;
        self.expect_end_of_statement()?;
        Ok(true)
    }

    /// At `DECLARE Name( … )` or `DECLARE Class member …`, which describe a
    /// function or a class for the checks of the compiler (`-w3`). `DECLARE`
    /// before names alone is PRIVATE.
    fn at_type_declaration(&self) -> bool {
        self.at_word("DECLARE")
            && self.kind_at(1) == TokenKind::Ident
            && match self.kind_at(2) {
                TokenKind::LParen => true,
                TokenKind::Ident => self.word_at(2).as_deref() != Some("AS"),
                _ => false,
            }
    }

    /// Reads a type declaration, which generates nothing: `Name [( [@]name
    /// [AS type], … )] [AS type] …`.
    fn type_declaration(&mut self) -> PResult<()> {
        self.bump();
        loop {
            self.ident("name")?;
            if self.eat(TokenKind::LParen) && !self.eat(TokenKind::RParen) {
                loop {
                    if self.at_word("OPTIONAL") && self.kind_at(1) != TokenKind::Comma {
                        self.bump();
                    }
                    self.eat(TokenKind::At);
                    self.ident("parameter name")?;
                    self.skip_type();
                    if self.eat(TokenKind::RParen) {
                        break;
                    }
                    self.expect(TokenKind::Comma, "`,` or `)`")?;
                }
            }
            self.skip_type();
            if self.kind() != TokenKind::Ident || self.at_word("IN") {
                return Ok(());
            }
        }
    }

    fn statement_or_recover(&mut self) -> Option<Stmt> {
        match self.request() {
            Ok(false) => {}
            Ok(true) => return None,
            Err(Reported) => {
                self.skip_statement();
                return None;
            }
        }
        match self.statement() {
            Ok(stmt) => Some(stmt),
            Err(Reported) => {
                self.skip_statement();
                None
            }
        }
    }

    fn statement(&mut self) -> PResult<Stmt> {
        let start = self.tok().span;
        let of_thread = self.at_word("THREAD") && self.word_at(1).as_deref() == Some("STATIC");
        if of_thread {
            self.bump();
        }
        let word = self.word_at(0);
        let mut next = self.kind_at(1);
        // `IF --n == 2` is an IF; only `if--` alone is the variable IF.
        if matches!(next, TokenKind::Inc | TokenKind::Dec)
            && !matches!(
                self.kind_at(2),
                TokenKind::Newline | TokenKind::Eof
            )
        {
            next = TokenKind::Minus;
        }
        let looks_like_expr = matches!(
            next,
            TokenKind::Assign
                | TokenKind::Eq
                | TokenKind::LParen
                | TokenKind::PlusEq
                | TokenKind::MinusEq
                | TokenKind::StarEq
                | TokenKind::SlashEq
                | TokenKind::PercentEq
                | TokenKind::PowerEq
                | TokenKind::Inc
                | TokenKind::Dec
        );
        // A keyword followed by an assignment is a variable (`Retu += 1`).
        let assigned = matches!(
            next,
            TokenKind::Assign
                | TokenKind::PlusEq
                | TokenKind::MinusEq
                | TokenKind::StarEq
                | TokenKind::SlashEq
                | TokenKind::PercentEq
                | TokenKind::PowerEq
                | TokenKind::Inc
                | TokenKind::Dec
        );
        let word = if assigned { None } else { word };
        let kind = match word.as_deref() {
            Some("LOCAL") if next == TokenKind::Ident => StmtKind::Local(self.decls()?),
            Some("STATIC") if next == TokenKind::Ident && of_thread => {
                StmtKind::ThreadStatic(self.decls()?)
            }
            Some("STATIC") if next == TokenKind::Ident => StmtKind::Static(self.decls()?),
            Some("GLOBAL")
                if self.word_at(1).as_deref() == Some("EXTERNAL")
                    && self.kind_at(2) == TokenKind::Ident =>
            {
                self.bump();
                StmtKind::GlobalExternal(self.names()?)
            }
            Some("GLOBAL") if next == TokenKind::Ident => StmtKind::Global(self.decls()?),
            Some("WITH") if self.word_at(1).as_deref() == Some("OBJECT") => {
                let opener = self.bump().span;
                self.bump();
                let object = self.expr()?;
                self.expect_end_of_statement()?;
                let body = self.block(&["ENDWITH"]);
                self.close_block(opener, "WITH OBJECT", &["END", "ENDWITH"])?;
                StmtKind::WithObject { object, body }
            }
            Some(word @ ("PRIVATE" | "PUBLIC"))
                if matches!(
                    next,
                    TokenKind::Ident | TokenKind::Amp | TokenKind::MacroText
                ) =>
            {
                self.memvar_decls(word == "PUBLIC")?
            }
            Some("DECLARE")
                if matches!(
                    next,
                    TokenKind::Ident | TokenKind::Amp | TokenKind::MacroText
                ) =>
            {
                self.memvar_decls(false)?
            }
            Some("BEGIN") if self.word_at(1).as_deref() == Some("SEQUENCE") => {
                self.sequence_statement()?
            }
            Some("TRY") if matches!(next, TokenKind::Newline | TokenKind::Eof) => {
                self.try_statement()?
            }
            Some("BREAK") if !looks_like_expr => {
                let name = self.ident("BREAK")?;
                let mut args = Vec::new();
                if !matches!(self.kind(), TokenKind::Newline | TokenKind::Eof) {
                    args.push(Some(self.expr()?));
                }
                let span = self.span_from(name.span);
                StmtKind::Expr(Expr {
                    kind: ExprKind::Call { name, args },
                    span,
                })
            }
            Some("MEMVAR") if next == TokenKind::Ident => StmtKind::Memvar(self.names()?),
            Some("FIELD") if next == TokenKind::Ident => {
                let names = self.names()?;
                let alias = if self.word_at(0).as_deref() == Some("IN") {
                    self.bump();
                    Some(self.ident("alias")?)
                } else {
                    None
                };
                StmtKind::Field { names, alias }
            }
            Some("PARAMETERS") if next == TokenKind::Ident => StmtKind::Parameters(self.names()?),
            Some("IF")
                if !looks_like_expr
                    || next == TokenKind::LParen && self.if_paren_is_statement() =>
            {
                self.if_statement()?
            }
            Some("DO") if self.word_at(1).as_deref() == Some("WHILE") => {
                self.bump();
                self.while_statement()?
            }
            Some("DO")
                if self.word_at(1).as_deref() == Some("CASE")
                    && matches!(self.kind_at(2), TokenKind::Newline | TokenKind::Eof) =>
            {
                self.case_statement()?
            }
            Some("DO")
                if matches!(next, TokenKind::Ident | TokenKind::Amp | TokenKind::MacroText)
                    && !matches!(self.word_at(1).as_deref(), Some("WHILE" | "CASE")) =>
            {
                self.do_statement()?
            }
            Some("WHILE") if !looks_like_expr || next == TokenKind::LParen => {
                self.while_statement()?
            }
            Some("SWITCH") if !looks_like_expr || next == TokenKind::LParen => {
                self.switch_statement()?
            }
            Some("FOR") if next == TokenKind::Ident => self.for_statement()?,
            Some("EXIT") if matches!(next, TokenKind::Newline | TokenKind::Eof) => {
                self.bump();
                StmtKind::Exit
            }
            Some("LOOP") if matches!(next, TokenKind::Newline | TokenKind::Eof) => {
                self.bump();
                StmtKind::Loop
            }
            Some("RETURN") if !matches!(next, TokenKind::Assign | TokenKind::Eq) => {
                self.bump();
                let value = if matches!(self.kind(), TokenKind::Newline | TokenKind::Eof) {
                    None
                } else {
                    Some(self.expr()?)
                };
                StmtKind::Return(value)
            }
            _ => {
                let expr = self.expr()?;
                StmtKind::Expr(statement_assignment(expr))
            }
        };
        // Block statements consume their own terminator line.
        if !matches!(
            kind,
            StmtKind::If { .. }
                | StmtKind::Case { .. }
                | StmtKind::While { .. }
                | StmtKind::Switch { .. }
                | StmtKind::For { .. }
                | StmtKind::Sequence { .. }
                | StmtKind::Try { .. }
                | StmtKind::WithObject { .. }
        ) {
            self.expect_end_of_statement()?;
        }
        Ok(Stmt {
            kind,
            span: self.span_from(start),
        })
    }

    /// `IF (cond)` at the start of a statement is the IF statement unless the
    /// parenthesised list holds three values, which makes it the IF() function.
    fn if_paren_is_statement(&self) -> bool {
        let mut depth = 0usize;
        let mut commas = 0usize;
        for token in &self.tokens[self.pos + 1..] {
            match token.kind {
                TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace => depth += 1,
                TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace => {
                    depth -= 1;
                    if depth == 0 {
                        // `IF ( x := 1, x ) == y`: the function would need
                        // three arguments.
                        return commas != 2;
                    }
                }
                TokenKind::Comma if depth == 1 => commas += 1,
                TokenKind::Newline | TokenKind::Eof => return true,
                _ => {}
            }
        }
        true
    }

    /// `WORD name, name …`
    fn names(&mut self) -> PResult<Vec<Ident>> {
        self.bump();
        let mut names = Vec::new();
        loop {
            names.push(self.ident("variable name")?);
            self.skip_type();
            if !self.eat(TokenKind::Comma) {
                return Ok(names);
            }
        }
    }

    /// `PRIVATE name [:= init], &name [:= init], …`: names and macros become
    /// statements of their own, run in the order they are written.
    fn memvar_decls(&mut self, public: bool) -> PResult<StmtKind> {
        self.bump();
        let mut kinds: Vec<(StmtKind, Span)> = Vec::new();
        loop {
            let start = self.tok().span;
            if matches!(self.kind(), TokenKind::Amp | TokenKind::MacroText) {
                let name = self.macro_name()?;
                self.skip_type();
                let init = match self.kind() {
                    TokenKind::LBracket => Some(self.dimensions(&Ident {
                        name: String::new(),
                        span: start,
                    })?),
                    _ if self.eat(TokenKind::Assign) => Some(self.expr()?),
                    _ => None,
                };
                let span = self.span_from(start);
                match kinds.last_mut() {
                    Some((StmtKind::MacroDecl { names, .. }, _)) => names.push(name.clone()),
                    _ => kinds.push((
                        StmtKind::MacroDecl {
                            public,
                            names: vec![name.clone()],
                        },
                        span,
                    )),
                }
                if let Some(value) = init {
                    let kind = ExprKind::Assign {
                        target: Target::Macro(Box::new(name)),
                        op: None,
                        value: Box::new(value),
                    };
                    kinds.push((StmtKind::Expr(Expr { kind, span }), span));
                }
            } else {
                let decl = self.decl()?;
                match kinds.last_mut() {
                    Some((StmtKind::Private(decls) | StmtKind::Public(decls), _)) => {
                        decls.push(decl);
                    }
                    _ if public => kinds.push((StmtKind::Public(vec![decl]), start)),
                    _ => kinds.push((StmtKind::Private(vec![decl]), start)),
                }
            }
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        let mut kinds = kinds.into_iter();
        let (first, _) = kinds.next().expect("a declaration");
        self.more_stmts = kinds.map(|(kind, span)| Stmt { kind, span }).collect();
        Ok(first)
    }

    /// `WORD name [:= init], …`
    fn decls(&mut self) -> PResult<Vec<LocalDecl>> {
        self.bump();
        let mut decls = vec![self.decl()?];
        while self.eat(TokenKind::Comma) {
            decls.push(self.decl()?);
        }
        Ok(decls)
    }

    /// `name [AS type] [:= init]` or `name[n, …] [AS type]`.
    fn decl(&mut self) -> PResult<LocalDecl> {
        let name = self.ident("variable name")?;
        self.skip_type();
        let init = if self.kind() == TokenKind::LBracket {
            let array = self.dimensions(&name)?;
            self.skip_type();
            Some(array)
        } else if self.eat(TokenKind::Assign) {
            Some(self.expr()?)
        } else {
            None
        };
        Ok(LocalDecl { name, init })
    }

    /// `name[n, m]` or `name[n][m]` in a declaration: the variable starts
    /// as `Array( n, m )` (harbour.sly: VarDef with DimList,
    /// hb_compVariableDim).
    fn dimensions(&mut self, name: &Ident) -> PResult<Expr> {
        let start = self.tok().span;
        let mut dims = Vec::new();
        while self.eat(TokenKind::LBracket) {
            dims.push(Some(self.expr()?));
            while self.eat(TokenKind::Comma) {
                dims.push(Some(self.expr()?));
            }
            self.expect(TokenKind::RBracket, "`,` or `]`")?;
        }
        let span = self.span_from(start);
        Ok(Expr {
            kind: ExprKind::Call {
                name: Ident {
                    name: "ARRAY".to_string(),
                    span: name.span,
                },
                args: dims,
            },
            span,
        })
    }

    /// The xHarbour compiler turns `IIF()` into inline code, never a call.
    fn iif(&mut self, name: Ident, args: Vec<Option<Expr>>, span: Span) -> PResult<Expr> {
        let Ok([cond, then_expr, else_expr]) = <[Option<Expr>; 3]>::try_from(args) else {
            self.error_at(
                span,
                "E2004",
                format!("{}() needs exactly three arguments", name.name),
            );
            return Ok(Expr {
                kind: ExprKind::Nil,
                span,
            });
        };
        let Some(cond) = cond else {
            self.error_at(span, "E2004", format!("{}() needs a condition", name.name));
            return Ok(Expr {
                kind: ExprKind::Nil,
                span,
            });
        };
        let kind = ExprKind::IIf {
            cond: Box::new(cond),
            then_expr: then_expr.map(Box::new),
            else_expr: else_expr.map(Box::new),
        };
        Ok(Expr { kind, span })
    }

    fn close_block(&mut self, opener: Span, what: &str, words: &[&str]) -> PResult<()> {
        match self.word_at(0) {
            Some(word) if words.contains(&word.as_str()) => {
                self.bump();
                // Clipper ignores the rest of a closing line (e.g. `ENDIF comment`).
                self.skip_statement();
                Ok(())
            }
            _ => {
                let expected = words.join(" or ");
                Err(self.error_at(opener, "E2003", format!("{what} without {expected}")))
            }
        }
    }

    fn if_statement(&mut self) -> PResult<StmtKind> {
        let opener = self.bump().span;
        let cond = self.expr()?;
        self.expect_end_of_statement()?;
        let mut branches = vec![(cond, self.block(&["ELSEIF", "ELSE", "ENDIF", "END"]))];
        let mut else_branch = None;
        loop {
            match self.word_at(0).as_deref() {
                Some("ELSEIF") => {
                    self.bump();
                    let cond = self.expr()?;
                    self.expect_end_of_statement()?;
                    branches.push((cond, self.block(&["ELSEIF", "ELSE", "ENDIF", "END"])));
                }
                Some("ELSE") if else_branch.is_none() => {
                    self.bump();
                    self.expect_end_of_statement()?;
                    else_branch = Some(self.block(&["ENDIF", "END"]));
                }
                _ => break,
            }
        }
        self.close_block(opener, "IF", &["ENDIF", "END"])?;
        Ok(StmtKind::If {
            branches,
            else_branch,
        })
    }

    /// `DO CASE`, then `CASE cond` sections, an optional `OTHERWISE` and
    /// `ENDCASE` (or `END`). Statements between `DO CASE` and the first
    /// `CASE` are an error, as in xHarbour (harbour.sly, DoCaseBegin).
    fn case_statement(&mut self) -> PResult<StmtKind> {
        let opener = self.bump().span;
        self.bump(); // CASE
        self.expect_end_of_statement()?;
        const SECTION_END: [&str; 4] = ["CASE", "OTHERWISE", "ENDCASE", "END"];
        let stray = self.block(&SECTION_END);
        if let Some(first) = stray.first() {
            self.error_at(first.span, "E2009", "Mayhem in CASE handler");
        }
        let mut branches = Vec::new();
        while self.at_word("CASE") {
            self.bump();
            let cond = self.expr()?;
            self.expect_end_of_statement()?;
            branches.push((cond, self.block(&SECTION_END)));
        }
        let otherwise = if self.at_word("OTHERWISE") {
            self.bump();
            self.expect_end_of_statement()?;
            let body = self.block(&SECTION_END);
            // Sections after OTHERWISE are reported and skipped.
            let mut reported = false;
            while self.at_word("CASE") || self.at_word("OTHERWISE") {
                if !reported {
                    let span = self.tok().span;
                    self.error_at(span, "E2010", "CASE or OTHERWISE does not match DO CASE");
                    reported = true;
                }
                self.skip_statement();
                self.block(&SECTION_END);
            }
            Some(body)
        } else {
            None
        };
        self.close_block(opener, "DO CASE", &["ENDCASE", "END"])?;
        Ok(StmtKind::Case {
            branches,
            otherwise,
        })
    }

    /// `SWITCH value`, then `CASE constant` sections, an optional `DEFAULT`
    /// and `ENDSWITCH` (or `END`), as harbour.sly of xHarbour parses them:
    /// at least one CASE, nothing before it, DEFAULT last.
    fn switch_statement(&mut self) -> PResult<StmtKind> {
        let opener = self.bump().span;
        let value = self.expr()?;
        self.expect_end_of_statement()?;
        // OTHERWISE stands for DEFAULT as in Harbour.
        const SECTION_END: [&str; 5] = ["CASE", "DEFAULT", "OTHERWISE", "ENDSWITCH", "END"];
        let stray = self.block(&SECTION_END);
        if let Some(first) = stray.first() {
            self.error_at(first.span, "E2012", "statements before the first CASE of SWITCH");
        }
        let mut cases = Vec::new();
        while self.at_word("CASE") {
            let start = self.bump().span;
            let constant = self.expr()?;
            let text = match &constant.kind {
                ExprKind::String(bytes) => Some(bytes.clone()),
                ExprKind::Call { name, .. } if name.key() == "CHR" => {
                    switch_constant(&constant).map(|code| vec![code as u8])
                }
                _ => None,
            };
            let value = match switch_constant(&constant) {
                Some(value) => value,
                // Harbour takes strings of any length.
                None if text.is_some() => 0,
                None => {
                    let text = self.sources.snippet_checked(constant.span).unwrap_or("").to_string();
                    self.error_at(
                        constant.span,
                        "E2011",
                        format!("Invalid SWITCH constant '{}'", text.trim()),
                    );
                    0
                }
            };
            self.expect_end_of_statement()?;
            let body = self.block(&SECTION_END);
            cases.push(SwitchCase {
                value,
                text,
                body,
                span: self.span_from(start),
            });
        }
        if cases.is_empty() {
            let span = self.tok().span;
            return Err(self.error_at(span, "E2010", "SWITCH needs a CASE"));
        }
        let default = if self.at_word("DEFAULT") || self.at_word("OTHERWISE") {
            self.bump();
            self.expect_end_of_statement()?;
            let body = self.block(&SECTION_END);
            let mut reported = false;
            while self.at_word("CASE") || self.at_word("DEFAULT") || self.at_word("OTHERWISE") {
                if !reported {
                    let span = self.tok().span;
                    self.error_at(span, "E2010", "CASE or DEFAULT does not match SWITCH");
                    reported = true;
                }
                self.skip_statement();
                self.block(&SECTION_END);
            }
            Some(body)
        } else {
            None
        };
        self.close_block(opener, "SWITCH", &["ENDSWITCH", "END"])?;
        Ok(StmtKind::Switch {
            value,
            cases,
            default,
        })
    }

    fn while_statement(&mut self) -> PResult<StmtKind> {
        let opener = self.bump().span;
        let cond = self.expr()?;
        self.expect_end_of_statement()?;
        let body = self.block(&["ENDDO", "END"]);
        self.close_block(opener, "DO WHILE", &["ENDDO", "END"])?;
        Ok(StmtKind::While { cond, body })
    }

    /// `&name` or a macro word after PRIVATE or PUBLIC.
    fn macro_name(&mut self) -> PResult<Expr> {
        let expr = self.primary()?;
        match expr.kind {
            ExprKind::Macro(name) => Ok(*name),
            _ => Err(self.error_at(expr.span, "E2007", "expected a macro variable")),
        }
    }

    /// `BEGIN SEQUENCE [WITH block] … [RECOVER [USING var] …]
    /// [ALWAYS …] END`
    ///
    /// `WITH block` (Harbour) makes the block the error handler while the
    /// body runs. It becomes a first statement `__SEQBLOCK( block )`, which
    /// swaps the error block for this sequence; leaving the sequence in any
    /// way restores it, as for TRY.
    fn sequence_statement(&mut self) -> PResult<StmtKind> {
        let opener = self.bump().span;
        self.bump();
        let with = if self.at_word("WITH") {
            let start = self.bump().span;
            let block = self.expr()?;
            let span = self.span_from(start);
            Some(Stmt {
                kind: StmtKind::Expr(Expr {
                    kind: ExprKind::Call {
                        name: Ident {
                            name: "__SEQBLOCK".to_string(),
                            span: start,
                        },
                        args: vec![Some(block)],
                    },
                    span,
                }),
                span,
            })
        } else {
            None
        };
        self.expect_end_of_statement()?;
        let mut body = self.block(&["RECOVER", "ALWAYS", "ENDSEQUENCE"]);
        if let Some(with) = with {
            body.insert(0, with);
        }
        let recover = if self.at_word("RECOVER") {
            let start = self.bump().span;
            let var = if self.at_word("USING") {
                self.bump();
                Some(self.ident("variable name")?)
            } else {
                None
            };
            self.expect_end_of_statement()?;
            let body = self.block(&["ALWAYS", "ENDSEQUENCE"]);
            Some(Recover {
                var,
                body,
                span: start,
            })
        } else {
            None
        };
        let always = if self.at_word("ALWAYS") {
            self.bump();
            self.expect_end_of_statement()?;
            Some(self.block(&["ENDSEQUENCE"]))
        } else {
            None
        };
        self.close_block(opener, "BEGIN SEQUENCE", &["END", "ENDSEQUENCE"])?;
        Ok(StmtKind::Sequence {
            body,
            recover,
            always,
        })
    }

    /// `TRY … [CATCH [var] …] [FINALLY …] END`
    fn try_statement(&mut self) -> PResult<StmtKind> {
        let opener = self.bump().span;
        self.expect_end_of_statement()?;
        let body = self.block(&["CATCH", "FINALLY"]);
        let catch = if self.at_word("CATCH") {
            let start = self.bump().span;
            let var = if self.kind() == TokenKind::Ident {
                Some(self.ident("variable name")?)
            } else {
                None
            };
            self.expect_end_of_statement()?;
            let body = self.block(&["FINALLY"]);
            Some(Recover {
                var,
                body,
                span: start,
            })
        } else {
            None
        };
        let finally = if self.at_word("FINALLY") {
            self.bump();
            self.expect_end_of_statement()?;
            Some(self.block(&[]))
        } else {
            None
        };
        if catch.is_none() && finally.is_none() {
            self.error_at(
                opener,
                "E2008",
                "TRY section requires a CATCH or FINALLY handler",
            );
        }
        self.close_block(opener, "TRY", &["END"])?;
        Ok(StmtKind::Try {
            body,
            catch,
            finally,
        })
    }

    fn for_statement(&mut self) -> PResult<StmtKind> {
        let opener = self.bump().span;
        if self.word_at(0).as_deref() == Some("EACH")
            && self.kind_at(1) == TokenKind::Ident
            && (self.word_at(2).as_deref() == Some("IN") || self.kind_at(2) == TokenKind::Comma)
        {
            return self.for_each(opener);
        }
        let var = self.ident("loop variable")?;
        if !self.eat(TokenKind::Assign) && !self.eat(TokenKind::Eq) {
            return Err(self.unexpected("`:=`"));
        }
        let start = self.expr()?;
        if !self.at_word("TO") {
            return Err(self.unexpected("`TO`"));
        }
        self.bump();
        let end = self.expr()?;
        let step = if self.at_word("STEP") {
            self.bump();
            Some(Box::new(self.expr()?))
        } else {
            None
        };
        self.expect_end_of_statement()?;
        let body = self.block(&["NEXT"]);
        self.close_block(opener, "FOR", &["NEXT"])?;
        Ok(StmtKind::For {
            var,
            start,
            end,
            step,
            body,
        })
    }

    /// `FOR EACH var, … IN expr, … [DESCEND] … NEXT` (DESCEND comes from
    /// Harbour). It becomes
    /// `IF __EnumStart( @var, expr [, lDescend, @var2, expr2 …] ); DO WHILE __EnumNext(); … ENDDO;
    /// __EnumEnd(); ENDIF`, so LOOP and EXIT work as in a DO WHILE.
    fn for_each(&mut self, opener: Span) -> PResult<StmtKind> {
        self.bump(); // EACH
        let mut vars = vec![self.ident("loop variable")?];
        while self.eat(TokenKind::Comma) {
            vars.push(self.ident("loop variable")?);
        }
        if !self.at_word("IN") {
            return Err(self.unexpected("`,` or `IN`"));
        }
        self.bump();
        let mut collections = vec![self.expr()?];
        while self.eat(TokenKind::Comma) {
            collections.push(self.expr()?);
        }
        if vars.len() != collections.len() {
            let span = self.span_from(opener);
            return Err(self.error_at(
                span,
                "E2014",
                "FOR EACH needs one collection for each variable",
            ));
        }
        let descend = self.at_word("DESCEND");
        let descend_span = self.tok().span;
        if descend {
            self.bump();
        }
        self.expect_end_of_statement()?;
        let body = self.block(&["NEXT"]);
        self.close_block(opener, "FOR", &["NEXT"])?;
        let call = |name: &str, args: Vec<Option<Expr>>| Expr {
            kind: ExprKind::Call {
                name: Ident {
                    name: name.to_string(),
                    span: opener,
                },
                args,
            },
            span: opener,
        };
        let mut start_args = Vec::new();
        let several = vars.len() > 1;
        for (var, collection) in vars.into_iter().zip(collections) {
            let first = start_args.is_empty();
            start_args.push(Some(Expr {
                span: var.span,
                kind: ExprKind::Ref(var),
            }));
            start_args.push(Some(collection));
            if first && (descend || several) {
                start_args.push(Some(Expr {
                    kind: ExprKind::Logical(descend),
                    span: descend_span,
                }));
            }
        }
        let start = call("__ENUMSTART", start_args);
        let looped = Stmt {
            kind: StmtKind::While {
                cond: call("__ENUMNEXT", Vec::new()),
                body,
            },
            span: opener,
        };
        let end = Stmt {
            kind: StmtKind::Expr(call("__ENUMEND", Vec::new())),
            span: opener,
        };
        Ok(StmtKind::If {
            branches: vec![(start, vec![looped, end])],
            else_branch: None,
        })
    }

    // ----- expressions -----------------------------------------------------

    fn expr(&mut self) -> PResult<Expr> {
        self.binary(0)
    }

    /// Precedence climbing. Operators of equal precedence associate to the
    /// left, as in the xHarbour compiler (`hb_compExprSetOperand`).
    fn binary(&mut self, min_level: u8) -> PResult<Expr> {
        let mut left = self.unary()?;
        loop {
            if min_level <= LEVEL_IN {
                if let Some(expr) = self.regex_operator(&left)? {
                    left = expr;
                    continue;
                }
            }
            let Some((op, level)) = self.binary_op() else {
                break;
            };
            if level < min_level {
                break;
            }
            self.bump();
            if matches!(op, BinaryOp::BitXor | BinaryOp::ShiftLeft | BinaryOp::ShiftRight) {
                // Two tokens.
                self.bump();
            }
            left = if op.is_bit_op() {
                // These associate to the right in the grammar, and
                // `bit_operation()` turns all but `a >> b << c` around.
                let right = self.binary(level)?;
                bit_operation(op, left, right)
            } else {
                let right = self.binary(level + 1)?;
                binary_expr(op, left, right)
            };
        }
        Ok(left)
    }

    /// The xHarbour operators `cString HAS cRegex` and `cString LIKE cRegex`
    /// at the level of `$`, as calls of `__Match()` and `__Like()`.
    fn regex_operator(&mut self, left: &Expr) -> PResult<Option<Expr>> {
        let name = if self.at_word("HAS") {
            "__MATCH"
        } else if self.at_word("LIKE") {
            "__LIKE"
        } else {
            return Ok(None);
        };
        let word = self.bump().span;
        let right = self.binary(LEVEL_IN + 1)?;
        let span = left.span.to(right.span);
        Ok(Some(Expr {
            kind: ExprKind::Call {
                name: Ident { name: name.to_string(), span: word },
                args: vec![Some(left.clone()), Some(right)],
            },
            span,
        }))
    }

    fn unary(&mut self) -> PResult<Expr> {
        let start = self.tok().span;
        let op = match self.kind() {
            TokenKind::Not => Some((UnaryOp::Not, LEVEL_NOT_OPERAND)),
            TokenKind::Minus => Some((UnaryOp::Neg, LEVEL_UNARY)),
            TokenKind::Plus => Some((UnaryOp::Plus, LEVEL_UNARY)),
            _ => None,
        };
        if let Some((op, operand_level)) = op {
            self.bump();
            let expr = if operand_level == LEVEL_UNARY {
                self.unary()?
            } else {
                self.binary(operand_level)?
            };
            let span = start.to(expr.span);
            return Ok(Expr {
                kind: ExprKind::Unary {
                    op,
                    expr: Box::new(expr),
                },
                span,
            });
        }
        if matches!(self.kind(), TokenKind::Inc | TokenKind::Dec) {
            let increment = self.bump().kind == TokenKind::Inc;
            let operand = self.indexed()?;
            let span = start.to(operand.span);
            if let Some((object, message)) = named_message(&operand) {
                let value = binary_expr(step(increment), operand, one(span));
                return Ok(assign_by_name(object, message, value));
            }
            let target = self.assign_target(operand, "`++`/`--`")?;
            return Ok(Expr {
                kind: ExprKind::IncDec {
                    target,
                    increment,
                    prefix: true,
                },
                span,
            });
        }
        self.postfix()
    }

    /// A primary expression followed by any number of `[index]` and
    /// `:message` suffixes.
    fn indexed(&mut self) -> PResult<Expr> {
        let opener = self.kind();
        let mut expr = self.primary()?;
        if self.kind() == TokenKind::Arrow
            && matches!(
                opener,
                TokenKind::LParen | TokenKind::Int | TokenKind::Amp | TokenKind::MacroText
            )
        {
            // `&cAlias->name`: the string is the alias itself.
            let alias = match expr.kind {
                ExprKind::Macro(name) if opener != TokenKind::LParen => name,
                _ => Box::new(expr),
            };
            expr = self.aliased(Alias::Expr(alias))?;
        }
        loop {
            if self.kind() == TokenKind::Colon
                && matches!(self.kind_at(1), TokenKind::Amp | TokenKind::MacroText)
            {
                // `o:&cName`, `o:&cName( args )`: the string names the message.
                // The name of a message is computed when it is sent, so the
                // codeblock around it stays an ordinary one.
                self.bump();
                let outer = self.block_macro;
                let token = self.bump();
                let message = Box::new(self.macro_operand(token)?);
                self.block_macro = outer;
                let args = if self.eat(TokenKind::LParen) {
                    self.call_args()?
                } else {
                    Vec::new()
                };
                let mut all = vec![Some(expr), Some(*message)];
                all.extend(args);
                expr = send_by_name(all);
                continue;
            }
            if self.kind() == TokenKind::Colon && self.kind_at(1) == TokenKind::Ident {
                self.bump();
                let message = self.ident("message name")?;
                let args = if self.eat(TokenKind::LParen) {
                    self.call_args()?
                } else {
                    Vec::new()
                };
                let span = self.span_from(expr.span);
                expr = Expr {
                    kind: ExprKind::Send {
                        object: Box::new(expr),
                        message,
                        args,
                    },
                    span,
                };
                continue;
            }
            if self.kind() != TokenKind::LBracket {
                break;
            }
            self.bump();
            loop {
                let index = self.list_item()?;
                let span = self.span_from(expr.span);
                expr = Expr {
                    kind: ExprKind::Index {
                        base: Box::new(expr),
                        index: Box::new(index),
                    },
                    span,
                };
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
            self.expect(TokenKind::RBracket, "`]`")?;
        }
        Ok(expr)
    }

    /// An expression, or `...` where a list of values may stand.
    fn list_item(&mut self) -> PResult<Expr> {
        let token = self.tok();
        if self.eat(TokenKind::Ellipsis) {
            return Ok(Expr {
                kind: ExprKind::Params,
                span: token.span,
            });
        }
        self.expr()
    }

    fn assign_target(&mut self, expr: Expr, what: &str) -> PResult<Target> {
        Target::from_expr(expr).map_err(|expr| {
            self.error_at(
                expr.span,
                "E2005",
                format!("{what} needs a variable or an array element"),
            )
        })
    }

    fn postfix(&mut self) -> PResult<Expr> {
        let expr = self.indexed()?;
        let assign_op = match self.kind() {
            TokenKind::Assign => Some(None),
            TokenKind::PlusEq => Some(Some(BinaryOp::Add)),
            TokenKind::MinusEq => Some(Some(BinaryOp::Sub)),
            TokenKind::StarEq => Some(Some(BinaryOp::Mul)),
            TokenKind::SlashEq => Some(Some(BinaryOp::Div)),
            TokenKind::PercentEq => Some(Some(BinaryOp::Mod)),
            TokenKind::PowerEq => Some(Some(BinaryOp::Pow)),
            _ => None,
        };
        if let Some(op) = assign_op {
            self.bump();
            let start = expr.span;
            if let Some((object, message)) = named_message(&expr) {
                let mut value = self.expr()?;
                if let Some(op) = op {
                    let span = value.span;
                    value = Expr {
                        kind: ExprKind::Binary {
                            op,
                            left: Box::new(expr.clone()),
                            right: Box::new(value),
                        },
                        span,
                    };
                }
                return Ok(assign_by_name(object, message, value));
            }
            let target = self.assign_target(expr, "assignment")?;
            let value = self.expr()?;
            let span = start.to(value.span);
            return Ok(Expr {
                kind: ExprKind::Assign {
                    target,
                    op,
                    value: Box::new(value),
                },
                span,
            });
        }
        if let (TokenKind::Inc | TokenKind::Dec, Some((object, message))) =
            (self.kind(), named_message(&expr))
        {
            // `o:&c++` is worth the old value: the new one stepped back.
            let increment = self.bump().kind == TokenKind::Inc;
            let span = self.span_from(expr.span);
            let value = binary_expr(step(increment), expr, one(span));
            let assigned = assign_by_name(object, message, value);
            return Ok(binary_expr(step(!increment), assigned, one(span)));
        }
        if matches!(self.kind(), TokenKind::Inc | TokenKind::Dec)
            && matches!(
                expr.kind,
                ExprKind::Var(_)
                    | ExprKind::Memvar(_)
                    | ExprKind::Field { .. }
                    | ExprKind::Index { .. }
                    | ExprKind::Macro(_)
                    | ExprKind::Send { .. }
            )
        {
            let increment = self.bump().kind == TokenKind::Inc;
            let span = self.span_from(expr.span);
            let target = self.assign_target(expr, "`++`/`--`")?;
            return Ok(Expr {
                kind: ExprKind::IncDec {
                    target,
                    increment,
                    prefix: false,
                },
                span,
            });
        }
        Ok(expr)
    }

    fn primary(&mut self) -> PResult<Expr> {
        let token = self.tok();
        let kind = match token.kind {
            TokenKind::Int | TokenKind::Double => {
                self.bump();
                let text = self.text(token).to_string();
                match text.get(..2) {
                    Some("0d" | "0D") => return self.date_number(&text[2..], token.span),
                    _ => ExprKind::Number(text),
                }
            }
            TokenKind::String => {
                self.bump();
                return self.string(token);
            }
            TokenKind::True | TokenKind::False => {
                self.bump();
                ExprKind::Logical(token.kind == TokenKind::True)
            }
            TokenKind::LParen => {
                self.bump();
                let inner = self.expr()?;
                if self.kind() != TokenKind::Comma {
                    self.expect(TokenKind::RParen, "`)`")?;
                    return Ok(Expr {
                        kind: inner.kind,
                        span: self.span_from(token.span),
                    });
                }
                let mut items = vec![inner];
                while self.eat(TokenKind::Comma) {
                    items.push(self.expr()?);
                }
                self.expect(TokenKind::RParen, "`)`")?;
                ExprKind::List(items)
            }
            TokenKind::LBrace if self.kind_at(1) == TokenKind::Pipe => return self.codeblock(),
            TokenKind::LBrace if self.kind_at(1) == TokenKind::Power => return self.date_literal(),
            TokenKind::At
                if self.kind_at(1) == TokenKind::Ident
                    && self.kind_at(2) == TokenKind::LParen
                    && self.kind_at(3) == TokenKind::RParen =>
            {
                self.bump();
                let name = self.ident("function name")?;
                self.bump();
                self.bump();
                ExprKind::FuncRef(name)
            }
            TokenKind::At if self.kind_at(1) == TokenKind::Ident => {
                self.bump();
                let name = self.ident("variable name")?;
                ExprKind::Ref(name)
            }
            // `::` is `Self:` (xHarbour's lexer reads it as SELF and `:`).
            TokenKind::Colon if self.kind_at(1) == TokenKind::Colon => {
                self.bump();
                ExprKind::Var(Ident {
                    name: "Self".to_string(),
                    span: token.span,
                })
            }
            // `:name` in WITH OBJECT: the caller reads the message.
            TokenKind::Colon
                if matches!(
                    self.kind_at(1),
                    TokenKind::Ident | TokenKind::Amp | TokenKind::MacroText
                ) =>
            {
                return Ok(Expr {
                    kind: ExprKind::With,
                    span: token.span,
                })
            }
            TokenKind::LBrace if self.is_hash_literal() => return self.hash_literal(),
            TokenKind::LBrace => {
                self.bump();
                let mut items = Vec::new();
                if !self.eat(TokenKind::RBrace) {
                    loop {
                        if matches!(self.kind(), TokenKind::Comma | TokenKind::RBrace) {
                            items.push(None);
                        } else {
                            items.push(Some(self.list_item()?));
                        }
                        if self.eat(TokenKind::RBrace) {
                            break;
                        }
                        self.expect(TokenKind::Comma, "`,` or `}`")?;
                    }
                }
                ExprKind::Array(items)
            }
            TokenKind::Ident => return self.identifier_expr(),
            TokenKind::Amp | TokenKind::MacroText => return self.macro_expr(),
            _ => return Err(self.unexpected("an expression")),
        };
        Ok(Expr {
            kind,
            span: token.span,
        })
    }

    /// `0dYYYYMMDD` (Harbour); `0d0` is the empty date.
    fn date_number(&mut self, digits: &str, span: Span) -> PResult<Expr> {
        let text = match digits {
            "0" => Some("0000-00-00".to_string()),
            _ if digits.len() == 8 && digits.is_ascii() => {
                Some(format!("{}-{}-{}", &digits[..4], &digits[4..6], &digits[6..]))
            }
            _ => None,
        };
        match text.and_then(|text| date_time(&text, false)) {
            Some(([year, month, day], _)) => Ok(Expr {
                kind: ExprKind::Date { year, month, day },
                span,
            }),
            None => Err(self.error_at(span, "E2015", format!("invalid date `0d{digits}`"))),
        }
    }

    /// The value of a string token, which may be an escaped string
    /// `e"…"`, a date `d"…"` or a timestamp `t"…"` (Harbour).
    fn string(&mut self, token: Token) -> PResult<Expr> {
        let raw = self.text(token).to_string();
        let prefix = raw.as_bytes()[0].to_ascii_lowercase();
        let quoted = if prefix.is_ascii_alphabetic() { &raw[1..] } else { &raw[..] };
        let inner = if quoted.len() >= 2 {
            &quoted[1..quoted.len() - 1]
        } else {
            &quoted[1..]
        };
        let span = token.span;
        let kind = match prefix {
            b'e' => return Ok(escaped_string(inner, span)),
            b'd' | b't' => match date_time(inner, prefix == b't') {
                Some(([year, month, day], None)) => ExprKind::Date { year, month, day },
                Some((date, Some(time))) => return Ok(timestamp(date, time, span)),
                None => {
                    let what = if prefix == b'd' { "date" } else { "timestamp" };
                    return Err(self.error_at(span, "E2015", format!("invalid {what} `{inner}`")));
                }
            },
            _ => ExprKind::String(inner.as_bytes().to_vec()),
        };
        Ok(Expr { kind, span })
    }

    /// `{^ year/month/day }`, a date, or with a time `{^ [y/m/d] hh:mm
    /// [:ss[.ccc]] [AM|PM] }`, a timestamp (xHarbour `HB_ET_DDATETIME`).
    /// A timestamp becomes a call of the built-in `__DateTimeLit()`.
    fn date_literal(&mut self) -> PResult<Expr> {
        let start = self.bump().span;
        self.bump();
        let mut parts = [0i64; 3];
        let time_only = self.kind() == TokenKind::Int && self.kind_at(1) == TokenKind::Colon;
        if !time_only {
            for (i, part) in parts.iter_mut().enumerate() {
                // Harbour writes `-` too.
                if i > 0 && !self.eat(TokenKind::Minus) {
                    self.expect(TokenKind::Slash, "`/`")?;
                }
                *part = self.literal_int("a number of the date")?;
            }
        }
        if self.kind() != TokenKind::Int {
            self.expect(TokenKind::RBrace, "`}`")?;
            return Ok(Expr {
                kind: ExprKind::Date {
                    year: parts[0],
                    month: parts[1],
                    day: parts[2],
                },
                span: self.span_from(start),
            });
        }
        let mut hour = self.literal_int("the hour")?;
        self.expect(TokenKind::Colon, "`:`")?;
        let mut minute = self.literal_int("the minutes")?;
        let (mut second, mut millis) = (0, 0);
        if self.eat(TokenKind::Colon) {
            let token = self.tok();
            if !matches!(token.kind, TokenKind::Int | TokenKind::Double) {
                return Err(self.unexpected("the seconds"));
            }
            self.bump();
            let text = self.text(token).to_string();
            let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
            second = whole.parse().unwrap_or(-1);
            let mut digits: String = fraction.chars().take(3).collect();
            while digits.len() < 3 {
                digits.push('0');
            }
            millis = digits.parse().unwrap_or(0);
        }
        // AM and PM as hb_datetimeEncode() reads them.
        let am_pm = match self.word_at(0).as_deref() {
            Some("AM") => 1,
            Some("PM") => 2,
            _ => 0,
        };
        if am_pm != 0 {
            self.bump();
            if hour <= 12 {
                hour = hour % 12 + if am_pm == 2 { 12 } else { 0 };
            } else {
                (hour, minute, second, millis) = (0, 0, 0, 0);
            }
        }
        self.expect(TokenKind::RBrace, "`}`")?;
        let span = self.span_from(start);
        Ok(timestamp(parts, [hour, minute, second, millis], span))
    }

    fn literal_int(&mut self, what: &str) -> PResult<i64> {
        let token = self.tok();
        if token.kind != TokenKind::Int {
            return Err(self.unexpected(what));
        }
        self.bump();
        Ok(self.text(token).parse().unwrap_or(-1))
    }

    /// `=>` written without a space at token `offset`: two tokens `=` and
    /// `>` that touch.
    fn hash_arrow_at(&self, offset: usize) -> bool {
        if self.kind_at(offset) != TokenKind::Eq || self.kind_at(offset + 1) != TokenKind::Gt {
            return false;
        }
        let at = self.pos + offset;
        let (eq, gt) = (self.tokens[at], self.tokens[at + 1]);
        // Tokens made by a command do not tell by their places whether they
        // touch.
        eq.span.end == gt.span.start || eq.text != SOURCE_TEXT || gt.text != SOURCE_TEXT
    }

    fn at_hash_arrow(&self) -> bool {
        self.hash_arrow_at(0)
    }

    /// Whether the `{` at the current position starts a hash literal: a
    /// `=>` comes before the first `,` or `}` outside nested brackets.
    fn is_hash_literal(&self) -> bool {
        let mut depth = 0usize;
        let mut offset = 1;
        loop {
            match self.kind_at(offset) {
                TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace => depth += 1,
                TokenKind::RParen | TokenKind::RBracket => depth = depth.saturating_sub(1),
                TokenKind::RBrace if depth == 0 => return false,
                TokenKind::RBrace => depth -= 1,
                TokenKind::Comma if depth == 0 => return false,
                TokenKind::Newline | TokenKind::Eof => return false,
                TokenKind::Eq if depth == 0 && self.hash_arrow_at(offset) => return true,
                _ => {}
            }
            offset += 1;
        }
    }

    /// `{ key => value, … }` or `{=>}`: as in the xHarbour grammar
    /// (`harbour.sly` Hash), a call of `Hash( key, value, … )`. A missing
    /// value is NIL.
    fn hash_literal(&mut self) -> PResult<Expr> {
        let start = self.bump().span;
        let mut args = Vec::new();
        if self.at_hash_arrow() {
            self.bump();
            self.bump();
        } else {
            loop {
                args.push(Some(self.expr()?));
                if !self.at_hash_arrow() {
                    return Err(self.unexpected("`=>`"));
                }
                self.bump();
                self.bump();
                if matches!(self.kind(), TokenKind::Comma | TokenKind::RBrace) {
                    args.push(None);
                } else {
                    args.push(Some(self.expr()?));
                }
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
        }
        self.expect(TokenKind::RBrace, "`}`")?;
        Ok(Expr {
            kind: ExprKind::Call {
                name: Ident {
                    name: "HASH".to_string(),
                    span: start,
                },
                args,
            },
            span: self.span_from(start),
        })
    }

    /// `{| a, b | expr, … }`
    fn codeblock(&mut self) -> PResult<Expr> {
        let first = self.pos;
        self.block_depth += 1;
        let result = self.codeblock_inner();
        self.block_depth -= 1;
        let mut expr = result?;
        if self.block_depth == 0 && std::mem::take(&mut self.block_macro) {
            let text = self.tokens_text(first, self.pos);
            if let ExprKind::Block { macro_text, .. } = &mut expr.kind {
                *macro_text = Some(text);
            }
        }
        Ok(expr)
    }

    /// Source text of the tokens `from..to`, separated by single spaces;
    /// a macro operator stays next to its name.
    fn tokens_text(&self, from: usize, to: usize) -> String {
        let mut text = String::new();
        for (i, token) in self.tokens[from..to].iter().enumerate() {
            if i > 0 && self.tokens[from + i - 1].kind != TokenKind::Amp {
                text.push(' ');
            }
            text.push_str(self.text(*token));
        }
        text
    }

    fn codeblock_inner(&mut self) -> PResult<Expr> {
        let start = self.bump().span;
        self.bump();
        let mut params = Vec::new();
        let mut variadic = false;
        if !self.eat(TokenKind::Pipe) {
            (params, variadic) = self.params("codeblock parameter", TokenKind::Pipe, "`|`")?;
        }
        if self.kind() == TokenKind::Newline {
            let stmts = self.block_statements()?;
            return Ok(Expr {
                kind: ExprKind::Block {
                    params,
                    body: BlockBody::Stmts(stmts),
                    variadic,
                    macro_text: None,
                },
                span: self.span_from(start),
            });
        }
        let mut body = Vec::new();
        if !self.eat(TokenKind::RBrace) {
            loop {
                body.push(self.expr()?);
                if self.eat(TokenKind::RBrace) {
                    break;
                }
                self.expect(TokenKind::Comma, "`,` or `}`")?;
            }
        }
        Ok(Expr {
            kind: ExprKind::Block {
                params,
                body: BlockBody::Exprs(body),
                variadic,
                macro_text: None,
            },
            span: self.span_from(start),
        })
    }

    /// The statements of a codeblock up to its `}`, which starts a line.
    /// Macros in them are compiled when the statement runs.
    fn block_statements(&mut self) -> PResult<Vec<Stmt>> {
        let outer = (std::mem::take(&mut self.block_depth), self.block_macro);
        self.stmt_blocks += 1;
        let mut stmts = Vec::new();
        loop {
            stmts.extend(self.block(&[]));
            if self.kind() == TokenKind::Eof || self.at_function_header() || self.at_block_end() {
                break;
            }
            let token = self.tok();
            let word = self.text(token).to_string();
            self.error_at(
                token.span,
                "E2002",
                format!("`{word}` without a matching opening statement"),
            );
            self.skip_statement();
        }
        self.stmt_blocks -= 1;
        (self.block_depth, self.block_macro) = outer;
        self.expect(TokenKind::RBrace, "`}` at the end of the codeblock")?;
        Ok(stmts)
    }

    /// `&name`, `&( expr )` or a macro word, optionally called.
    fn macro_expr(&mut self) -> PResult<Expr> {
        let token = self.bump();
        let name = self.macro_operand(token)?;
        let span = self.span_from(token.span);
        if self.eat(TokenKind::LParen) {
            let args = self.call_args()?;
            let span = self.span_from(token.span);
            return Ok(Expr {
                kind: ExprKind::MacroCall {
                    name: Box::new(name),
                    args,
                },
                span,
            });
        }
        Ok(Expr {
            kind: ExprKind::Macro(Box::new(name)),
            span,
        })
    }

    /// What stands behind the `&` that `token` is, or the macro word itself.
    fn macro_operand(&mut self, token: Token) -> PResult<Expr> {
        // Only `&name` makes a codeblock a macro block; a macro word or
        // `&( … )` does not (MacroVar in `source/compiler/harbour.sly`).
        Ok(if token.kind == TokenKind::MacroText {
            let text = self.text(token).to_string();
            macro_text_expr(&text, token.span)
        } else if self.kind() == TokenKind::LParen {
            self.bump();
            let inner = self.expr()?;
            self.expect(TokenKind::RParen, "`)`")?;
            inner
        } else {
            if self.block_depth > 0 {
                self.block_macro = true;
            }
            let name = self.ident("macro variable name")?;
            Expr {
                span: name.span,
                kind: ExprKind::Var(name),
            }
        })
    }

    /// Clipper's `DO <proc> [WITH <args>]`: a call of the procedure, a
    /// variable argument passed by reference.
    fn do_statement(&mut self) -> PResult<StmtKind> {
        let start = self.bump().span;
        let target = if self.kind() == TokenKind::Ident {
            Err(self.ident("procedure name")?)
        } else {
            Ok(self.macro_name()?)
        };
        let mut args = Vec::new();
        if self.word_at(0).as_deref() == Some("WITH") {
            self.bump();
            loop {
                if matches!(self.kind(), TokenKind::Comma) {
                    args.push(None);
                } else {
                    let by_ref = self.eat(TokenKind::At);
                    let arg = if by_ref { self.indexed()? } else { self.expr()? };
                    let span = arg.span;
                    let kind = match arg.kind {
                        ExprKind::Var(name) => ExprKind::Ref(name),
                        ExprKind::Index { base, index } if by_ref => {
                            ExprKind::RefIndex { base, index }
                        }
                        other => other,
                    };
                    args.push(Some(Expr { kind, span }));
                }
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
        }
        let span = self.span_from(start);
        let kind = match target {
            Err(name) => ExprKind::Call { name, args },
            Ok(name) => ExprKind::MacroCall { name: Box::new(name), args },
        };
        Ok(StmtKind::Expr(Expr { kind, span }))
    }

    /// At `@` before a variable, a message or a macro, not at `@name()`.
    fn at_reference(&self) -> bool {
        self.kind() == TokenKind::At
            && match self.kind_at(1) {
                TokenKind::Ident => self.kind_at(2) != TokenKind::LParen,
                TokenKind::Amp | TokenKind::MacroText => true,
                // `@::name`, and `@:name` in WITH OBJECT.
                TokenKind::Colon => true,
                _ => false,
            }
    }

    /// Arguments after `(` up to and including `)`; empty ones are `None`.
    fn call_args(&mut self) -> PResult<Vec<Option<Expr>>> {
        let mut args = Vec::new();
        if !self.eat(TokenKind::RParen) {
            loop {
                if matches!(self.kind(), TokenKind::Comma | TokenKind::RParen) {
                    args.push(None);
                } else if self.at_reference() {
                    let start = self.bump().span;
                    let target = self.indexed()?;
                    let kind = match target.kind {
                        ExprKind::Var(name) => ExprKind::Ref(name),
                        // xHarbour passes array elements by reference too
                        // (harbour.sly, Argument: HB_ET_ARRAYAT).
                        ExprKind::Index { base, index } => ExprKind::RefIndex { base, index },
                        ExprKind::Macro(_) | ExprKind::Memvar(_) => {
                            ExprKind::RefTarget(Box::new(target))
                        }
                        ExprKind::Send { ref args, .. } if args.is_empty() => {
                            ExprKind::RefTarget(Box::new(target))
                        }
                        _ => {
                            return Err(self.error_at(
                                target.span,
                                "E2013",
                                "invalid use of @ (pass by reference)",
                            ))
                        }
                    };
                    args.push(Some(Expr {
                        kind,
                        span: self.span_from(start),
                    }));
                } else {
                    args.push(Some(self.list_item()?));
                }
                if self.eat(TokenKind::RParen) {
                    break;
                }
                self.expect(TokenKind::Comma, "`,` or `)`")?;
            }
        }
        Ok(args)
    }

    /// After an alias, at `->`: a field `alias->name` or an aliased
    /// expression `alias->( expr, … )`.
    fn aliased(&mut self, alias: Alias) -> PResult<Expr> {
        let start = match &alias {
            Alias::Name(name) => name.span,
            Alias::Expr(expr) => expr.span,
        };
        self.expect(TokenKind::Arrow, "`->`")?;
        if self.kind() == TokenKind::LParen {
            let opener = self.bump().span;
            let mut items = vec![self.expr()?];
            while self.eat(TokenKind::Comma) {
                items.push(self.expr()?);
            }
            self.expect(TokenKind::RParen, "`)`")?;
            let inner = if items.len() == 1 {
                items.pop().expect("one item")
            } else {
                Expr {
                    kind: ExprKind::List(items),
                    span: self.span_from(opener),
                }
            };
            return Ok(Expr {
                kind: ExprKind::Aliased {
                    alias,
                    expr: Box::new(inner),
                },
                span: self.span_from(start),
            });
        }
        if matches!(self.kind(), TokenKind::Amp | TokenKind::MacroText) {
            let field = self.macro_name()?;
            let text = match alias {
                Alias::Name(name) => alias_text(&name.name, name.span, field),
                // The value of the expression is a name or a number.
                Alias::Expr(alias) => Expr {
                    kind: ExprKind::Call {
                        name: Ident {
                            name: "__ALIASTEXT".to_string(),
                            span: start,
                        },
                        args: vec![Some(*alias), Some(field)],
                    },
                    span: start,
                },
            };
            return Ok(Expr {
                kind: ExprKind::Macro(Box::new(text)),
                span: self.span_from(start),
            });
        }
        let name = self.ident("field name")?;
        Ok(Expr {
            span: start.to(name.span),
            kind: ExprKind::Field {
                alias: Some(alias),
                name,
            },
        })
    }

    fn identifier_expr(&mut self) -> PResult<Expr> {
        let name = self.ident("identifier")?;
        if self.kind() == TokenKind::Arrow {
            // `M->&name`, `FIELD->&name`.
            if matches!(self.kind_at(1), TokenKind::Amp | TokenKind::MacroText) {
                return self.aliased(Alias::Name(name));
            }
            return match name.key().as_str() {
                "M" | "MEMVAR" => {
                    self.bump();
                    let var = self.ident("variable name")?;
                    let span = name.span.to(var.span);
                    Ok(Expr {
                        kind: ExprKind::Memvar(var),
                        span,
                    })
                }
                "FIELD" | "_FIELD" | "FIEL" | "_FIEL" => {
                    self.bump();
                    // `FIELD->alias->name`, what REPLACE makes of a field
                    // with an alias, is the field of that alias.
                    if self.kind() == TokenKind::Ident && self.kind_at(1) == TokenKind::Arrow {
                        return self.identifier_expr();
                    }
                    if self.kind() == TokenKind::LParen {
                        let alias = self.primary()?;
                        return self.aliased(Alias::Expr(Box::new(alias)));
                    }
                    let field = self.ident("field name")?;
                    let span = name.span.to(field.span);
                    Ok(Expr {
                        kind: ExprKind::Field {
                            alias: None,
                            name: field,
                        },
                        span,
                    })
                }
                _ => self.aliased(Alias::Name(name)),
            };
        }
        if name.key() == "NIL" {
            return Ok(Expr {
                kind: ExprKind::Nil,
                span: name.span,
            });
        }
        if self.eat(TokenKind::LParen) {
            let args = self.call_args()?;
            let span = self.span_from(name.span);
            if matches!(name.key().as_str(), "IIF" | "IF") {
                return self.iif(name, args, span);
            }
            return Ok(Expr {
                kind: ExprKind::Call { name, args },
                span,
            });
        }
        Ok(Expr {
            span: name.span,
            kind: ExprKind::Var(name),
        })
    }
}

/// Operand level of `.NOT.`: binds looser than relational operators but
/// tighter than `.AND.`.
const LEVEL_NOT_OPERAND: u8 = LEVEL_BIT_OR;
const LEVEL_BIT_OR: u8 = 3;
const LEVEL_BIT_XOR: u8 = 4;
const LEVEL_BIT_AND: u8 = 5;
/// Level of `$` and of the words `IN`, `HAS` and `LIKE`.
const LEVEL_IN: u8 = 8;
const LEVEL_SHIFT: u8 = 9;
/// Marker for unary minus and plus, which bind tighter than any binary operator.
const LEVEL_UNARY: u8 = 100;

impl Parser<'_> {
    /// The binary operator at the current token. `=>` of a hash literal
    /// ends an expression; the word `IN` is `$` (xHarbour).
    fn binary_op(&self) -> Option<(BinaryOp, u8)> {
        if self.at_hash_arrow() {
            return None;
        }
        // Whether the current token and the next one touch.
        let touch = || self.tokens[self.pos].span.end == self.tokens[self.pos + 1].span.start;
        match (self.kind(), self.kind_at(1)) {
            // `&name` is a macro, a lone `&` the operator, as in the
            // xHarbour lexer.
            (TokenKind::Amp, TokenKind::Ident) if touch() => return None,
            (TokenKind::Power, TokenKind::Power)
                if touch() && self.text(self.tok()) == "^" =>
            {
                return Some((BinaryOp::BitXor, LEVEL_BIT_XOR));
            }
            (TokenKind::Lt, TokenKind::Lt) if touch() => {
                return Some((BinaryOp::ShiftLeft, LEVEL_SHIFT));
            }
            (TokenKind::Gt, TokenKind::Gt) if touch() => {
                return Some((BinaryOp::ShiftRight, LEVEL_SHIFT));
            }
            _ => {}
        }
        if self.at_word("IN") {
            return binary_op(TokenKind::Dollar);
        }
        binary_op(self.kind())
    }
}

fn binary_expr(op: BinaryOp, left: Expr, right: Expr) -> Expr {
    let span = left.span.to(right.span);
    Expr {
        kind: ExprKind::Binary {
            op,
            left: Box::new(left),
            right: Box::new(right),
        },
        span,
    }
}

/// Joins the operands of `&`, `|`, `^^`, `<<` and `>>` as xHarbour does.
/// Its grammar gives these operators low levels, so that everything before
/// them is the left operand; the compiler then puts the right operand in
/// order by a table where they bind tighter than any other operator
/// (`hb_compExprSetOperand()`). So `a = b & c` is `( a = b ) & c`, but
/// `a & b = c` is `( a & b ) = c`.
fn bit_operation(op: BinaryOp, left: Expr, right: Expr) -> Expr {
    match right.kind {
        // The operands of a group in parentheses stay together; its span
        // starts before its left operand.
        ExprKind::Binary { op: outer, left: first, right: rest }
            if right.span.start == first.span.start && !tighter_than(outer, op) =>
        {
            binary_expr(outer, bit_operation(op, left, *first), *rest)
        }
        kind => binary_expr(op, left, Expr { kind, span: right.span }),
    }
}

/// The order of the bit operators in the table of the xHarbour compiler.
fn tighter_than(outer: BinaryOp, op: BinaryOp) -> bool {
    let order = |op| match op {
        BinaryOp::BitAnd => 1,
        BinaryOp::BitOr => 2,
        BinaryOp::BitXor => 3,
        BinaryOp::ShiftRight => 4,
        BinaryOp::ShiftLeft => 5,
        _ => 0,
    };
    order(outer) > order(op)
}

/// Binary operators and their precedence levels, lowest first, following the
/// order of the xHarbour expression optimizer table.
fn binary_op(kind: TokenKind) -> Option<(BinaryOp, u8)> {
    use BinaryOp::*;
    Some(match kind {
        TokenKind::Or => (Or, 1),
        TokenKind::And => (And, 2),
        TokenKind::Eq => (Eq, 6),
        TokenKind::EqEq => (ExactEq, 6),
        TokenKind::NotEq => (NotEq, 6),
        TokenKind::Lt => (Lt, 7),
        TokenKind::Le => (Le, 7),
        TokenKind::Gt => (Gt, 7),
        TokenKind::Ge => (Ge, 7),
        TokenKind::Dollar => (In, LEVEL_IN),
        TokenKind::Plus => (Add, 10),
        TokenKind::Minus => (Sub, 10),
        TokenKind::Star => (Mul, 11),
        TokenKind::Slash => (Div, 11),
        TokenKind::Percent => (Mod, 11),
        TokenKind::Power => (Pow, 12),
        TokenKind::Pipe => (BitOr, LEVEL_BIT_OR),
        TokenKind::Amp => (BitAnd, LEVEL_BIT_AND),
        _ => return None,
    })
}

/// The string expression of a macro word such as `&a.b` or `x&y.`: name
/// parts and macro variables joined with `+`, as xHarbour's MacroText rule
/// in `source/compiler/harbour.sly` builds it.
fn macro_text_expr(text: &str, span: Span) -> Expr {
    let mut parts: Vec<Expr> = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'&' {
            let start = i + 1;
            i = start;
            while i < bytes.len() && (bytes[i] == b'_' || bytes[i].is_ascii_alphanumeric()) {
                i += 1;
            }
            parts.push(Expr {
                kind: ExprKind::Var(Ident {
                    name: text[start..i].to_string(),
                    span,
                }),
                span,
            });
            if i < bytes.len() && bytes[i] == b'.' {
                i += 1;
            }
        } else {
            let start = i;
            while i < bytes.len() && bytes[i] != b'&' {
                i += 1;
            }
            parts.push(Expr {
                kind: ExprKind::String(text.as_bytes()[start..i].to_vec()),
                span,
            });
        }
    }
    let mut parts = parts.into_iter();
    let first = parts.next().expect("a macro word has a part");
    parts.fold(first, |left, right| Expr {
        kind: ExprKind::Binary {
            op: BinaryOp::Add,
            left: Box::new(left),
            right: Box::new(right),
        },
        span,
    })
}

/// The macro text `name->field` for an alias identifier.
fn alias_text(alias: &str, span: Span, field: Expr) -> Expr {
    Expr {
        span,
        kind: ExprKind::Binary {
            op: BinaryOp::Add,
            left: Box::new(Expr {
                kind: ExprKind::String(format!("{alias}->").into_bytes()),
                span,
            }),
            right: Box::new(field),
        },
    }
}

/// A timestamp as a call of the built-in `__DateTimeLit()`.
fn timestamp(date: [i64; 3], time: [i64; 4], span: Span) -> Expr {
    let int = |value: &i64| {
        Some(Expr {
            kind: ExprKind::Number(value.to_string()),
            span,
        })
    };
    Expr {
        kind: ExprKind::Call {
            name: Ident {
                name: "__DATETIMELIT".to_string(),
                span,
            },
            args: date.iter().chain(&time).map(int).collect(),
        },
        span,
    }
}

/// Date and time of a literal.
type DateTime = ([i64; 3], Option<[i64; 4]>);

/// `yyyy-mm-dd` (also with `/` or `.`) and, for a timestamp, `hh:mm[:ss[.ccc]]`
/// after a blank or `T`; a timestamp may have only one of the two.
fn date_time(text: &str, with_time: bool) -> Option<DateTime> {
    let text = text.trim();
    let (date, time) = match text.split_once([' ', 'T', 't']) {
        Some((date, time)) if with_time => (date, Some(time.trim())),
        Some(_) => return None,
        None if with_time && text.contains(':') => ("", Some(text)),
        None => (text, None),
    };
    let number = |s: &str| {
        (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse::<i64>().ok())?
    };
    let mut parts = [0; 3];
    if !date.is_empty() {
        let mut fields = date.split(['-', '/', '.']);
        for part in &mut parts {
            *part = number(fields.next()?)?;
        }
        let days = match parts[1] {
            2 if parts[0] % 4 == 0 && (parts[0] % 100 != 0 || parts[0] % 400 == 0) => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            1..=12 => 31,
            _ => 0,
        };
        let empty = parts == [0; 3];
        if fields.next().is_some() || !empty && !(1..=days).contains(&parts[2]) {
            return None;
        }
    }
    let Some(time) = time else {
        return Some((parts, with_time.then_some([0; 4])));
    };
    let mut clock = [0; 4];
    for (i, field) in time.split(':').enumerate() {
        match i {
            0 | 1 => clock[i] = number(field)?,
            2 => {
                let (whole, fraction) = field.split_once('.').unwrap_or((field, "0"));
                clock[2] = number(whole)?;
                number(fraction)?;
                clock[3] = number(&format!("{fraction:0<3}")[..3])?;
            }
            _ => return None,
        }
    }
    (time.contains(':') && clock[0] < 24 && clock[1] < 60 && clock[2] < 60)
        .then_some((parts, Some(clock)))
}

/// The value of `e"…"`. A byte written by a number above 127 is not text:
/// it is joined to the string as `Chr( n )`, so that the code page of the
/// source does not change it.
fn escaped_string(text: &str, span: Span) -> Expr {
    let string = |bytes: Vec<u8>| Expr {
        kind: ExprKind::String(bytes),
        span,
    };
    let bytes = text.as_bytes();
    let mut parts: Vec<Expr> = Vec::new();
    let mut plain = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        i += 1;
        if c != b'\\' || i == bytes.len() {
            plain.push(c);
            continue;
        }
        let c = bytes[i];
        i += 1;
        let code = |i: &mut usize, radix: u32, most: usize, first: u32| {
            let mut value = first;
            for _ in 0..most {
                let Some(digit) = bytes.get(*i).and_then(|b| char::from(*b).to_digit(radix)) else {
                    break;
                };
                value = value.wrapping_mul(radix).wrapping_add(digit);
                *i += 1;
            }
            value as u8
        };
        let value = match c {
            b'r' => b'\r',
            b'n' => b'\n',
            b't' => b'\t',
            b'b' => 8,
            b'f' => 12,
            b'v' => 11,
            b'a' => 7,
            b'x' => code(&mut i, 16, usize::MAX, 0),
            b'0'..=b'7' => code(&mut i, 8, 2, u32::from(c - b'0')),
            // `\"`, `\\` and any other character stand for themselves.
            other => {
                plain.push(other);
                continue;
            }
        };
        if value < 128 {
            plain.push(value);
            continue;
        }
        parts.push(string(std::mem::take(&mut plain)));
        parts.push(Expr {
            kind: ExprKind::Call {
                name: Ident {
                    name: "CHR".to_string(),
                    span,
                },
                args: vec![Some(Expr {
                    kind: ExprKind::Number(value.to_string()),
                    span,
                })],
            },
            span,
        });
    }
    if parts.is_empty() || !plain.is_empty() {
        parts.push(string(plain));
    }
    let mut parts = parts.into_iter();
    let first = parts.next().expect("one part");
    parts.fold(first, |left, right| Expr {
        kind: ExprKind::Binary {
            op: BinaryOp::Add,
            left: Box::new(left),
            right: Box::new(right),
        },
        span,
    })
}

const SEND_BY_NAME: &str = "__OBJSENDMSG";

/// `__ObjSendMsg( oObject, cMessage, [args] )`.
fn send_by_name(args: Vec<Option<Expr>>) -> Expr {
    let span = args[0].as_ref().expect("an object").span;
    let last = args.iter().rev().flatten().next().expect("a message").span;
    Expr {
        kind: ExprKind::Call {
            name: Ident {
                name: SEND_BY_NAME.to_string(),
                span,
            },
            args,
        },
        span: span.to(last),
    }
}

fn step(increment: bool) -> BinaryOp {
    if increment {
        BinaryOp::Add
    } else {
        BinaryOp::Sub
    }
}

fn one(span: Span) -> Expr {
    Expr {
        kind: ExprKind::Number("1".to_string()),
        span,
    }
}

/// The object and the message of `o:&cName`.
fn named_message(expr: &Expr) -> Option<(Expr, Expr)> {
    match &expr.kind {
        ExprKind::Call { name, args } if name.name == SEND_BY_NAME => match args.as_slice() {
            [Some(object), Some(message)] => Some((object.clone(), message.clone())),
            _ => None,
        },
        _ => None,
    }
}

/// `o:&cName := value` sends the message `_name`.
fn assign_by_name(object: Expr, message: Expr, value: Expr) -> Expr {
    let span = message.span;
    let message = Expr {
        kind: ExprKind::Binary {
            op: BinaryOp::Add,
            left: Box::new(Expr {
                kind: ExprKind::String(b"_".to_vec()),
                span,
            }),
            right: Box::new(message),
        },
        span,
    };
    send_by_name(vec![Some(object), Some(message), Some(value)])
}

/// At statement level `x = value` assigns, as in Clipper.
fn statement_assignment(expr: Expr) -> Expr {
    if let ExprKind::Binary {
        op: BinaryOp::Eq,
        left,
        right,
    } = &expr.kind
    {
        if let Some((object, message)) = named_message(left) {
            return assign_by_name(object, message, (**right).clone());
        }
    }
    match expr.kind {
        ExprKind::Binary {
            op: BinaryOp::Eq,
            left,
            right,
        } if matches!(
            left.kind,
            ExprKind::Var(_)
                | ExprKind::Memvar(_)
                | ExprKind::Field { .. }
                | ExprKind::Index { .. }
                | ExprKind::Macro(_)
                | ExprKind::Send { .. }
        ) =>
        {
            let Ok(target) = Target::from_expr(*left) else {
                unreachable!()
            };
            Expr {
                kind: ExprKind::Assign {
                    target,
                    op: None,
                    value: right,
                },
                span: expr.span,
            }
        }
        kind => Expr {
            kind,
            span: expr.span,
        },
    }
}

#[cfg(test)]
mod tests;
