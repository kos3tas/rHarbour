//! The outline of a source file: functions, classes, variables and
//! directives. It is read from the tokens of the source itself, not from
//! the preprocessed program, so names have their places in the file and
//! the outline is there while the text has errors.

use crate::text::Range;
use rharbour_diagnostics::Diagnostics;
use rharbour_lexer::{lex, Token, TokenKind};
use rharbour_source::SourceMap;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Name {
    pub text: String,
    pub range: Range,
}

impl Name {
    pub fn is(&self, name: &str) -> bool {
        self.text.eq_ignore_ascii_case(name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VarKind {
    Param,
    Local,
    Static,
    Private,
    Public,
    Memvar,
    Field,
    /// Parameter of a codeblock.
    Block,
}

impl VarKind {
    pub fn label(self) -> &'static str {
        match self {
            VarKind::Param => "parameter",
            VarKind::Local => "LOCAL",
            VarKind::Static => "STATIC",
            VarKind::Private => "PRIVATE",
            VarKind::Public => "PUBLIC",
            VarKind::Memvar => "MEMVAR",
            VarKind::Field => "FIELD",
            VarKind::Block => "codeblock parameter",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Var {
    pub name: Name,
    pub kind: VarKind,
    /// `FIELD … IN alias`
    pub alias: Option<String>,
}

/// One part of `Base():message( … ):message`.
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub name: String,
    pub call: bool,
}

/// What a value comes from. `::name` starts with the variable `Self`.
pub type Chain = Vec<Link>;

/// `variable := chain` or `::variable := chain`.
#[derive(Clone, Debug)]
pub struct Assigned {
    pub name: String,
    pub to_self: bool,
    pub from: Chain,
}

#[derive(Clone, Debug, Default)]
pub struct Function {
    pub name: Name,
    pub is_procedure: bool,
    pub is_static: bool,
    /// The class of a method.
    pub class: Option<String>,
    pub params: Vec<String>,
    /// Parameters first.
    pub vars: Vec<Var>,
    pub range: Range,
    pub doc: String,
    pub assigned: Vec<Assigned>,
    pub returns: Vec<Chain>,
}

impl Function {
    pub fn signature(&self) -> String {
        signature(&self.name.text, &self.params)
    }

    pub fn label(&self) -> String {
        match &self.class {
            Some(class) => format!("{class}:{}", self.name.text),
            None => self.name.text.clone(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Member {
    pub name: Name,
    /// A method, not a variable (also not ACCESS and ASSIGN).
    pub is_method: bool,
    pub params: Vec<String>,
    /// The declaration as written.
    pub text: String,
    pub doc: String,
    /// `AS type`, or what INIT gives.
    pub class: Option<String>,
    pub init: Chain,
}

#[derive(Clone, Debug, Default)]
pub struct Class {
    pub name: Name,
    pub parents: Vec<String>,
    pub members: Vec<Member>,
    pub range: Range,
    pub doc: String,
}

#[derive(Clone, Debug)]
pub struct Define {
    pub name: Name,
    pub params: Vec<String>,
    pub value: String,
    pub doc: String,
}

/// `#command`, `#translate` and their variants.
#[derive(Clone, Debug)]
pub struct Rule {
    /// The words before the first marker.
    pub words: String,
    pub pattern: String,
    pub is_command: bool,
    pub range: Range,
}

#[derive(Clone, Debug)]
pub struct Include {
    pub name: String,
    /// The whole directive.
    pub range: Range,
}

#[derive(Clone, Debug, Default)]
pub struct Outline {
    pub functions: Vec<Function>,
    pub classes: Vec<Class>,
    /// File-wide STATIC, MEMVAR and FIELD declarations.
    pub vars: Vec<Var>,
    pub defines: Vec<Define>,
    pub rules: Vec<Rule>,
    pub includes: Vec<Include>,
}

impl Outline {
    pub fn function_at(&self, offset: usize) -> Option<&Function> {
        self.functions.iter().rev().find(|f| f.range.touches(offset))
    }

    pub fn class_at(&self, offset: usize) -> Option<&Class> {
        self.classes.iter().find(|c| c.range.touches(offset))
    }
}

pub fn signature(name: &str, params: &[String]) -> String {
    match params {
        [] => format!("{name}()"),
        _ => format!("{name}( {} )", params.join(", ")),
    }
}

/// Whether `word` is the keyword or its abbreviation of at least four
/// letters.
pub fn is_keyword(word: &str, keyword: &str) -> bool {
    word.eq_ignore_ascii_case(keyword)
        || word.len() >= 4
            && word.len() < keyword.len()
            && keyword.as_bytes()[..word.len()].eq_ignore_ascii_case(word.as_bytes())
}

/// The tokens of a text, without the end mark.
pub fn tokens(text: &str) -> Vec<Token> {
    let mut sources = SourceMap::new();
    let file = sources.add("", "");
    let mut tokens = lex(file, text, &mut Diagnostics::new());
    tokens.retain(|t| t.kind != TokenKind::Eof);
    tokens
}

pub fn range(token: &Token) -> Range {
    Range::new(token.span.start as usize, token.span.end as usize)
}

/// A run of tokens with their text.
#[derive(Clone, Copy)]
pub struct Toks<'a> {
    pub text: &'a str,
    pub list: &'a [Token],
}

impl<'a> Toks<'a> {
    pub fn kind(&self, i: usize) -> Option<TokenKind> {
        self.list.get(i).map(|t| t.kind)
    }

    pub fn str(&self, i: usize) -> &'a str {
        self.list.get(i).map_or("", |t| &self.text[range(t).start..range(t).end])
    }

    /// The text of an identifier, "" for other tokens.
    pub fn word(&self, i: usize) -> &'a str {
        if self.kind(i) == Some(TokenKind::Ident) {
            self.str(i)
        } else {
            ""
        }
    }

    fn is(&self, i: usize, keyword: &str) -> bool {
        is_keyword(self.word(i), keyword)
    }

    fn name(&self, i: usize) -> Name {
        Name {
            text: self.word(i).to_string(),
            range: self.list.get(i).map(range).unwrap_or_default(),
        }
    }

    /// The index after the bracket that closes the one at `i`.
    fn skip_brackets(&self, i: usize) -> usize {
        let mut depth = 0;
        for (at, token) in self.list.iter().enumerate().skip(i) {
            depth += nesting(token.kind);
            if depth <= 0 {
                return at + 1;
            }
        }
        self.list.len()
    }

    /// Reads `Base():message( … )` or `::message` at `i`, up to a token
    /// that does not belong to it.
    fn chain(&self, mut i: usize) -> Chain {
        use TokenKind::*;
        let mut chain = Vec::new();
        if self.kind(i) == Some(Colon) && self.kind(i + 1) == Some(Colon) {
            chain.push(Link { name: "Self".into(), call: false });
            i += 1;
        } else if self.kind(i) != Some(Ident) {
            return chain;
        } else {
            i = self.link(i, &mut chain);
        }
        while self.kind(i) == Some(Colon) && self.kind(i + 1) == Some(Ident) {
            i = self.link(i + 1, &mut chain);
        }
        // `a + b`, `a[ 1 ]` and the like have a type of their own.
        match self.kind(i) {
            None | Some(Newline | Comma | RParen | RBracket | RBrace | Ident) => chain,
            _ => Vec::new(),
        }
    }

    fn link(&self, i: usize, chain: &mut Chain) -> usize {
        let call = self.kind(i + 1) == Some(TokenKind::LParen);
        chain.push(Link { name: self.word(i).to_string(), call });
        if call {
            self.skip_brackets(i + 1)
        } else {
            i + 1
        }
    }

    /// The object a message is sent to: the chain that ends before the
    /// colon at `colon`.
    pub fn receiver(&self, colon: usize) -> Chain {
        use TokenKind::*;
        let mut chain = Vec::new();
        let mut colon = colon;
        loop {
            if colon == 0 {
                return Vec::new();
            }
            if self.kind(colon - 1) == Some(Colon) {
                chain.push(Link { name: "Self".into(), call: false });
                break;
            }
            let mut i = colon - 1;
            let call = self.kind(i) == Some(RParen);
            if call {
                let mut depth = 0;
                loop {
                    depth -= nesting(self.list[i].kind);
                    if depth == 0 {
                        break;
                    }
                    if i == 0 {
                        return Vec::new();
                    }
                    i -= 1;
                }
                if i == 0 {
                    return Vec::new();
                }
                i -= 1;
            }
            if self.kind(i) != Some(Ident) {
                return Vec::new();
            }
            chain.push(Link { name: self.word(i).to_string(), call });
            if i == 0 || self.kind(i - 1) != Some(Colon) {
                break;
            }
            colon = i - 1;
        }
        chain.reverse();
        chain
    }
}

fn nesting(kind: TokenKind) -> i32 {
    use TokenKind::*;
    match kind {
        LParen | LBracket | LBrace => 1,
        RParen | RBracket | RBrace => -1,
        _ => 0,
    }
}

/// Reads the outline of a source.
pub fn outline(text: &str, tokens: &[Token]) -> Outline {
    let mut scan = Scan {
        text,
        out: Outline::default(),
        in_class: false,
        in_function: false,
    };
    for list in tokens.split(|t| t.kind == TokenKind::Newline) {
        if let Some(first) = list.first() {
            if first.kind == TokenKind::Directive {
                scan.directive(range(first));
            } else {
                scan.statement(Toks { text, list });
            }
        }
    }
    let end = text.len();
    if scan.in_function {
        if let Some(function) = scan.out.functions.last_mut() {
            function.range.end = end;
        }
    }
    if scan.in_class {
        if let Some(class) = scan.out.classes.last_mut() {
            class.range.end = end;
        }
    }
    scan.out
}

struct Scan<'a> {
    text: &'a str,
    out: Outline,
    in_class: bool,
    in_function: bool,
}

impl<'a> Scan<'a> {
    /// Ends the open function or class before `at`.
    fn close(&mut self, at: usize) {
        if self.in_function {
            if let Some(function) = self.out.functions.last_mut() {
                function.range.end = at.saturating_sub(1).max(function.range.start);
            }
        }
        if self.in_class {
            if let Some(class) = self.out.classes.last_mut() {
                class.range.end = at.saturating_sub(1).max(class.range.start);
            }
        }
        self.in_function = false;
        self.in_class = false;
    }

    fn statement(&mut self, s: Toks<'a>) {
        let start = range(&s.list[0]).start;
        let class_word = s.is(0, "CLASS") && !matches!(s.word(1), "" | "VAR" | "var" | "Var");
        if class_word || s.is(0, "CREATE") && s.is(1, "CLASS") {
            return self.class(s, usize::from(!class_word) + 1);
        }
        if self.in_class {
            let end = s.is(0, "ENDCLASS") || s.is(0, "END") && matches!(s.kind(1), None | Some(TokenKind::Ident));
            if end {
                if let Some(class) = self.out.classes.last_mut() {
                    class.range.end = range(&s.list[s.list.len() - 1]).end;
                }
                self.in_class = false;
                return;
            }
            // A function inside means that ENDCLASS is missing.
            if !self.header(s, start) {
                self.member(s);
            }
            return;
        }
        if self.header(s, start) || self.method(s, start) {
            return;
        }
        self.body(s);
    }

    /// `[STATIC | INIT | EXIT] FUNCTION | PROCEDURE name( … )`
    fn header(&mut self, s: Toks<'a>, start: usize) -> bool {
        let is_static = s.is(0, "STATIC");
        let at = usize::from(is_static || s.is(0, "INIT") || s.is(0, "EXIT"));
        let is_procedure = s.is(at, "PROCEDURE");
        if !is_procedure && !s.is(at, "FUNCTION") || s.word(at + 1).is_empty() {
            return false;
        }
        // `PROCEDURE name CLASS class` is a method.
        if self.class_clause(s, at + 2).is_some() {
            return !self.in_class && self.method(s, start);
        }
        self.function(s, at + 1, start, is_procedure, is_static, None);
        true
    }

    /// The class of `… CLASS name` after a method name and parameters.
    fn class_clause(&self, s: Toks<'a>, mut i: usize) -> Option<String> {
        if s.kind(i) == Some(TokenKind::LParen) {
            i = s.skip_brackets(i);
        }
        (s.is(i, "CLASS") && !s.word(i + 1).is_empty()).then(|| s.word(i + 1).to_string())
    }

    /// The implementation of a method after ENDCLASS.
    fn method(&mut self, s: Toks<'a>, start: usize) -> bool {
        let mut i = 1;
        let mut is_procedure = s.is(0, "PROCEDURE");
        if s.is(0, "METHOD") {
            is_procedure = s.is(1, "PROCEDURE") && !s.word(2).is_empty();
            if is_procedure || s.is(1, "FUNCTION") && !s.word(2).is_empty() {
                i = 2;
            }
        } else if !is_procedure && !s.is(0, "ACCESS") && !s.is(0, "ASSIGN") {
            return false;
        }
        if s.word(i).is_empty() {
            return false;
        }
        let class = if s.kind(i + 1) == Some(TokenKind::Colon) && !s.word(i + 2).is_empty() {
            let class = s.word(i).to_string();
            i += 2;
            class
        } else if let Some(class) = self.class_clause(s, i + 1) {
            class
        } else if let Some(class) = self.out.classes.last().filter(|_| s.is(0, "METHOD")) {
            class.name.text.clone()
        } else {
            return false;
        };
        self.function(s, i, start, is_procedure, true, Some(class));
        true
    }

    fn function(
        &mut self,
        s: Toks<'a>,
        name: usize,
        start: usize,
        is_procedure: bool,
        is_static: bool,
        class: Option<String>,
    ) {
        self.close(start);
        let params = self.params(s, name + 1);
        self.out.functions.push(Function {
            name: s.name(name),
            is_procedure,
            is_static,
            class,
            params: params.iter().map(|p| p.text.clone()).collect(),
            vars: params
                .into_iter()
                .filter(|p| p.text != "...")
                .map(|name| Var { name, kind: VarKind::Param, alias: None })
                .collect(),
            range: Range::new(start, start),
            doc: doc_before(self.text, start),
            ..Function::default()
        });
        self.in_function = true;
    }

    /// The names in `( … )` at `i`.
    fn params(&self, s: Toks<'a>, i: usize) -> Vec<Name> {
        if s.kind(i) != Some(TokenKind::LParen) {
            return Vec::new();
        }
        let end = s.skip_brackets(i);
        (i + 1..end)
            .filter(|at| matches!(s.kind(at - 1), Some(TokenKind::LParen | TokenKind::Comma)))
            .filter_map(|at| match s.kind(at) {
                Some(TokenKind::Ident) => Some(s.name(at)),
                Some(TokenKind::Ellipsis) => Some(Name {
                    text: "...".into(),
                    range: range(&s.list[at]),
                }),
                _ => None,
            })
            .collect()
    }

    fn class(&mut self, s: Toks<'a>, name: usize) {
        let start = range(&s.list[0]).start;
        self.close(start);
        let mut parents = Vec::new();
        if s.is(name + 1, "FROM") || s.is(name + 1, "INHERIT") {
            let mut i = name + 2;
            while !s.word(i).is_empty() {
                parents.push(s.word(i).to_string());
                if s.kind(i + 1) != Some(TokenKind::Comma) {
                    break;
                }
                i += 2;
            }
        }
        if parents.is_empty() && !s.word(name).eq_ignore_ascii_case("HBObject") {
            parents.push("HBObject".into());
        }
        self.out.classes.push(Class {
            name: s.name(name),
            parents,
            members: Vec::new(),
            range: Range::new(start, start),
            doc: doc_before(self.text, start),
        });
        self.in_class = true;
    }

    /// A statement of a class body.
    fn member(&mut self, s: Toks<'a>) {
        const DATA: [&str; 9] = [
            "DATA", "VAR", "CLASSDATA", "CLASSVAR", "EXPORT", "PROTECT", "HIDDEN", "EXPORTED", "PROTECTED",
        ];
        const METHODS: [&str; 6] = ["METHOD", "MESSAGE", "ACCESS", "ASSIGN", "DELEGATE", "CONSTRUCTOR"];
        let first = range(&s.list[0]);
        let last = range(&s.list[s.list.len() - 1]);
        let mut member = Member {
            text: one_line(&self.text[first.start..last.end]),
            doc: doc_before(self.text, first.start),
            ..Member::default()
        };
        let mut found = Vec::new();
        let mut i = usize::from(s.is(0, "CLASS")) + 1;
        if DATA.iter().any(|w| s.word(i - 1).eq_ignore_ascii_case(w)) {
            while !s.word(i).is_empty() {
                found.push(s.name(i));
                i += 1;
                if s.kind(i) != Some(TokenKind::Comma) {
                    break;
                }
                i += 1;
            }
            if s.is(i, "AS") {
                let class = i + 1 + usize::from(s.is(i + 1, "CLASS"));
                member.class = Some(s.word(class).to_string()).filter(|c| !c.is_empty());
            }
            if let Some(init) = (i..s.list.len()).find(|at| s.is(*at, "INIT")) {
                member.init = s.chain(init + 1);
            }
        } else if METHODS.iter().any(|w| s.is(0, w)) {
            let named = (s.is(1, "PROCEDURE") || s.is(1, "FUNCTION")) && !s.word(2).is_empty();
            i = 1 + usize::from(named);
            if s.word(i).is_empty() {
                return;
            }
            member.is_method = !s.is(0, "ACCESS") && !s.is(0, "ASSIGN");
            member.params = self.params(s, i + 1).into_iter().map(|p| p.text).collect();
            found.push(s.name(i));
        }
        let Some(class) = self.out.classes.last_mut() else {
            return;
        };
        for name in found {
            // ACCESS and ASSIGN of one name are one variable.
            if !class.members.iter().any(|m| m.name.is(&name.text)) {
                class.members.push(Member { name, ..member.clone() });
            }
        }
    }

    /// Declarations, assignments and RETURN.
    fn body(&mut self, s: Toks<'a>) {
        let mut vars = Vec::new();
        self.block_params(s, &mut vars);
        let kind = [
            ("LOCAL", VarKind::Local),
            ("STATIC", VarKind::Static),
            ("GLOBAL", VarKind::Static),
            ("PRIVATE", VarKind::Private),
            ("PUBLIC", VarKind::Public),
            ("MEMVAR", VarKind::Memvar),
            ("FIELD", VarKind::Field),
            ("PARAMETERS", VarKind::Param),
        ]
        .into_iter()
        .find(|(word, _)| s.is(0, word))
        .map(|(_, kind)| kind)
        .filter(|_| !s.word(1).is_empty());
        let mut assigned = Vec::new();
        if let Some(kind) = kind {
            let alias = (1..s.list.len())
                .find(|at| kind == VarKind::Field && s.is(*at, "IN"))
                .map(|at| s.word(at + 1).to_string());
            let mut i = 1 + usize::from(s.is(0, "GLOBAL") && s.is(1, "EXTERNAL"));
            while i < s.list.len() {
                if !s.word(i).is_empty() {
                    vars.push(Var { name: s.name(i), kind, alias: alias.clone() });
                    if s.kind(i + 1) == Some(TokenKind::Assign) {
                        self.assignment(s, i, &mut assigned);
                    }
                }
                while i < s.list.len() && s.kind(i) != Some(TokenKind::Comma) {
                    i = if nesting(s.list[i].kind) > 0 { s.skip_brackets(i) } else { i + 1 };
                }
                i += 1;
            }
        } else {
            for i in 1..s.list.len() {
                if s.kind(i) == Some(TokenKind::Assign) && !s.word(i - 1).is_empty() {
                    self.assignment(s, i - 1, &mut assigned);
                }
            }
        }
        // What CATCH and RECOVER USING get is an error object, as a rule.
        let caught = if s.is(0, "CATCH") {
            s.word(1)
        } else if s.is(0, "RECOVER") && s.is(1, "USING") {
            s.word(2)
        } else {
            ""
        };
        if !caught.is_empty() {
            assigned.push(Assigned {
                name: caught.to_string(),
                to_self: false,
                from: vec![Link { name: "ErrorNew".into(), call: true }],
            });
        }
        if !self.in_function {
            self.out.vars.extend(vars);
            return;
        }
        if let Some(function) = self.out.functions.last_mut() {
            for var in vars {
                let known = function.vars.iter().any(|v| v.name.is(&var.name.text));
                if !known || var.kind != VarKind::Block {
                    function.vars.push(var);
                }
            }
            function.assigned.extend(assigned);
            if s.is(0, "RETURN") {
                let chain = s.chain(1);
                if !chain.is_empty() {
                    function.returns.push(chain);
                }
            }
        }
    }

    fn assignment(&self, s: Toks<'a>, name: usize, assigned: &mut Vec<Assigned>) {
        let from = s.chain(name + 2);
        if from.is_empty() {
            return;
        }
        let colon = |back: usize| name >= back && s.kind(name - back) == Some(TokenKind::Colon);
        let to_self = colon(1) && (colon(2) || name >= 2 && s.is(name - 2, "Self"));
        if colon(1) && !to_self {
            return;
        }
        assigned.push(Assigned {
            name: s.word(name).to_string(),
            to_self,
            from,
        });
    }

    fn block_params(&self, s: Toks<'a>, vars: &mut Vec<Var>) {
        for i in 1..s.list.len() {
            if s.kind(i) != Some(TokenKind::Pipe) || s.kind(i - 1) != Some(TokenKind::LBrace) {
                continue;
            }
            let mut at = i + 1;
            while !s.word(at).is_empty() {
                vars.push(Var { name: s.name(at), kind: VarKind::Block, alias: None });
                if s.kind(at + 1) != Some(TokenKind::Comma) {
                    break;
                }
                at += 2;
            }
        }
    }

    fn directive(&mut self, range: Range) {
        let text = &self.text[range.start..range.end];
        let body = text[1..].trim_start();
        let word_end = body.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(body.len());
        let (word, rest) = body.split_at(word_end);
        let rest_start = range.end - rest.len() + (rest.len() - rest.trim_start().len());
        let rest = rest.trim_start();
        let word = word.to_ascii_uppercase();
        if is_keyword(&word, "INCLUDE") {
            let name = rest.trim_matches(|c| matches!(c, '"' | '\'' | '<' | '>' | ' '));
            self.out.includes.push(Include { name: name.to_string(), range });
        } else if is_keyword(&word, "DEFINE") {
            let end = rest
                .find(|c: char| c != '_' && !c.is_ascii_alphanumeric())
                .unwrap_or(rest.len());
            if end == 0 {
                return;
            }
            let (name, mut value) = rest.split_at(end);
            let mut params = Vec::new();
            if let Some(close) = value.starts_with('(').then(|| value.find(')')).flatten() {
                let list = value[1..close].split(',').map(|p| p.trim().to_string());
                params = list.filter(|p| !p.is_empty()).collect();
                value = &value[close + 1..];
            }
            self.out.defines.push(Define {
                name: Name {
                    text: name.to_string(),
                    range: Range::new(rest_start, rest_start + end),
                },
                params,
                value: one_line(value),
                doc: doc_before(self.text, range.start),
            });
        } else {
            let word = word.trim_start_matches(['X', 'Y']);
            let is_command = is_keyword(word, "COMMAND");
            if !is_command && !is_keyword(word, "TRANSLATE") {
                return;
            }
            let pattern = one_line(rest.split("=>").next().unwrap_or(""));
            let mut words = Vec::new();
            for word in pattern.split(' ') {
                if word.is_empty() || !word.chars().all(|c| c == '_' || c.is_ascii_alphanumeric()) {
                    break;
                }
                words.push(word);
            }
            self.out.rules.push(Rule {
                words: words.join(" "),
                pattern,
                is_command,
                range,
            });
        }
    }
}

/// A text with continued lines on one line.
fn one_line(text: &str) -> String {
    let lines = text.lines().map(|line| line.trim_end().trim_end_matches(';'));
    let joined = lines.collect::<Vec<_>>().join(" ");
    joined.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The comment right above a declaration that starts at `start`.
fn doc_before(text: &str, start: usize) -> String {
    let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
    let above = text[..line_start].trim_end_matches(['\r', '\n', ' ', '\t']);
    let gap = text[above.len()..line_start].matches('\n').count();
    if gap != 1 {
        return String::new();
    }
    let mut lines = Vec::new();
    if above.ends_with("*/") {
        let Some(open) = above.rfind("/*") else {
            return String::new();
        };
        // The comment of a statement, not of the declaration.
        let before = text[..open].rfind('\n').map_or(0, |i| i + 1);
        if !text[before..open].trim().is_empty() {
            return String::new();
        }
        for line in above[open + 2..above.len() - 2].lines() {
            let line = line.trim();
            lines.push(line.strip_prefix('*').unwrap_or(line).trim());
        }
    } else {
        for line in above.lines().rev() {
            let line = line.trim();
            let Some(line) = ["//", "&&", "*"].iter().find_map(|mark| line.strip_prefix(mark)) else {
                break;
            };
            lines.push(line.trim());
        }
        lines.reverse();
    }
    let decoration = |c: char| matches!(c, '-' | '=' | '*' | '/' | '+' | '#' | '_');
    let lines: Vec<&str> = lines
        .into_iter()
        .map(|line| line.trim_matches(decoration).trim())
        .collect();
    let joined = lines.join("\n");
    joined.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan(text: &str) -> Outline {
        outline(text, &tokens(text))
    }

    #[test]
    fn functions_and_variables() {
        let text = "\
#include \"box.ch\"
#define MAX_N 10 // limit
#define SQR( x ) ((x)*(x))
STATIC s_n
MEMVAR gUser

/* Main program.
 * More of it. */
PROC Main( cFile, ... )
   LOCAL oB := TBrowseNew( 1, 2 ), a[ 10 ], b := { 1, 2 }, ;
         c
   FIELD NAME, CITY IN CUST
   AEval( a, {|x, i| QOut( x ) } )
   ::oList := HBListBox():New( 1 )
   RETURN

// Adds.
STATIC FUNCTION Add( a, b )
RETURN a + b
";
        let out = scan(text);
        assert_eq!(out.includes[0].name, "box.ch");
        assert_eq!((out.defines[0].name.text.as_str(), out.defines[0].value.as_str()), ("MAX_N", "10"));
        assert_eq!(out.defines[1].params, ["x"]);
        assert_eq!(out.vars.len(), 2);
        let main = &out.functions[0];
        assert_eq!(main.signature(), "Main( cFile, ... )");
        assert_eq!(main.doc, "Main program.\nMore of it.");
        let names: Vec<&str> = main.vars.iter().map(|v| v.name.text.as_str()).collect();
        assert_eq!(names, ["cFile", "oB", "a", "b", "c", "NAME", "CITY", "x", "i"]);
        assert_eq!(main.vars[5].alias.as_deref(), Some("CUST"));
        assert_eq!(main.assigned[0].from, [Link { name: "TBrowseNew".into(), call: true }]);
        assert!(main.assigned[1].to_self);
        assert_eq!(main.assigned[1].from[1], Link { name: "New".into(), call: true });
        let add = &out.functions[1];
        assert!(add.is_static && add.doc == "Adds.");
        assert!(add.returns.is_empty());
        assert!(text[main.range.start..main.range.end].ends_with("RETURN\n\n// Adds."));
    }

    #[test]
    fn classes() {
        let out = scan(
            "CREATE CLASS Person INHERIT Base, Other\n   EXPORTED:\n   VAR cName, nAge AS NUMERIC INIT 0\n   \
             VAR oTop INIT Get():New()\n   METHOD New( cName ) CONSTRUCTOR\n   ACCESS Full INLINE ::cName\n\
             ENDCLASS\n\nMETHOD New( cName ) CLASS Person\n   ::cName := cName\nRETURN Self\n\
             METHOD Person:Old()\nRETURN NIL\nMETHOD Last\nRETURN 1\n",
        );
        let class = &out.classes[0];
        assert_eq!(class.parents, ["Base", "Other"]);
        let names: Vec<&str> = class.members.iter().map(|m| m.name.text.as_str()).collect();
        assert_eq!(names, ["cName", "nAge", "oTop", "New", "Full"]);
        assert!(class.members[3].is_method && !class.members[4].is_method);
        assert_eq!(class.members[2].init.len(), 2);
        let labels: Vec<String> = out.functions.iter().map(Function::label).collect();
        assert_eq!(labels, ["Person:New", "Person:Old", "Person:Last"]);
        assert_eq!(out.functions[0].returns, [vec![Link { name: "Self".into(), call: false }]]);
    }

    #[test]
    fn globals_and_init_procedures() {
        let out = scan(
            "GLOBAL a := 1, b\nGLOBAL EXTERNAL c\nINIT PROCEDURE Start( x AS NUMERIC, ... )\n\
             LOCAL bBlock := {|n|\nLOCAL z := n\nRETURN z\n}\nRETURN\n",
        );
        let names: Vec<&str> = out.vars.iter().map(|v| v.name.text.as_str()).collect();
        assert_eq!(names, ["a", "b", "c"]);
        assert_eq!(out.functions[0].params, ["x", "..."]);
        let names: Vec<&str> = out.functions[0].vars.iter().map(|v| v.name.text.as_str()).collect();
        assert_eq!(names, ["x", "n", "bBlock", "z"]);
    }

    #[test]
    fn rules() {
        let out = scan("#xcommand PUT <x> [AT <y>] => ;\n   Put( <x> )\n#command SET FOO <x:ON,OFF> => F()\n");
        assert_eq!(out.rules[0].words, "PUT");
        assert_eq!(out.rules[0].pattern, "PUT <x> [AT <y>]");
        assert_eq!(out.rules[1].words, "SET FOO");
    }

    #[test]
    fn receivers() {
        let of = |text: &str| {
            let tokens = tokens(text);
            let s = Toks { text, list: &tokens };
            let colon = (0..tokens.len()).rev().find(|i| s.kind(*i) == Some(TokenKind::Colon)).unwrap();
            let chain = s.receiver(colon);
            chain.iter().map(|l| format!("{}{}", l.name, if l.call { "()" } else { "" })).collect::<Vec<_>>().join(":")
        };
        assert_eq!(of("x := oB:"), "oB");
        assert_eq!(of("x := y + ::oB:"), "Self:oB");
        assert_eq!(of("::"), "Self");
        assert_eq!(of("? ::x"), "Self");
        assert_eq!(of("f( Get():New( 1, (2) ):"), "Get():New()");
        assert_eq!(of("a[ 1 ]:x"), "");
    }

    #[test]
    fn broken_text_does_not_stop_the_scan() {
        for text in ["CLASS", "FUNCTION", "METHOD (", "LOCAL a := {", "x := f(", "#", "#define", "::", ")", "CLASS X\nVAR"] {
            scan(text);
        }
    }
}
