//! What is at a place of a file: the names, the types of objects, and
//! where they are declared.

use crate::scan::{Chain, Class, Define, Function, Member, Outline, Toks, Var, VarKind};
use crate::text::Range;
use crate::workspace::{library, Callee, Place, SourceInfo, Workspace};
use rharbour_lexer::{Token, TokenKind};
use std::path::{Path, PathBuf};

/// Longest way followed to find the class of an object.
const MAX_STEPS: usize = 12;

/// A file with its text, open in the editor.
#[derive(Clone, Copy)]
pub struct Query<'a> {
    pub workspace: &'a Workspace,
    pub key: &'a Path,
    pub info: &'a SourceInfo,
    pub text: &'a str,
    pub tokens: &'a [Token],
}

/// What a name means.
pub enum Meaning<'a> {
    Var(&'a Var),
    Define(Place<'a>, &'a Define),
    Function(Callee<'a>),
    Class(Place<'a>, &'a Class),
    /// Members of that name; more of them when the class is not known.
    Members(Vec<(Place<'a>, &'a Class, &'a Member)>),
    /// The implementation of a method.
    Method(Place<'a>, &'a Function),
    Include(PathBuf),
    BuiltInHeader(&'a str),
}

/// What the text around a place is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Context {
    Code,
    Text,
    Comment,
    Directive,
}

impl<'a> Query<'a> {
    pub fn toks(&self) -> Toks<'a> {
        Toks { text: self.text, list: self.tokens }
    }

    pub fn outline(&self) -> &'a Outline {
        &self.info.outline
    }

    /// The identifier at a place: its token and range.
    pub fn ident(&self, offset: usize) -> Option<(usize, Range)> {
        let from = self.tokens.partition_point(|t| (t.span.end as usize) < offset);
        (from..self.tokens.len())
            .take_while(|i| self.tokens[*i].span.start as usize <= offset)
            .find(|i| self.tokens[*i].kind == TokenKind::Ident)
            .map(|i| (i, crate::scan::range(&self.tokens[i])))
    }

    pub fn context(&self, offset: usize) -> Context {
        let at = self.tokens.partition_point(|t| (t.span.end as usize) < offset);
        for token in self.tokens[at..].iter().take(3) {
            let (start, end) = (token.span.start as usize, token.span.end as usize);
            match token.kind {
                TokenKind::Directive if start < offset && offset <= end => return Context::Directive,
                TokenKind::String if start < offset => {
                    let text = &self.text[start..end];
                    let first = text.as_bytes()[0];
                    let close = if first == b'[' { b']' } else { first };
                    let closed = text.len() > 1 && text.as_bytes()[text.len() - 1] == close;
                    if offset < end || offset == end && !closed {
                        return Context::Text;
                    }
                }
                TokenKind::Newline | TokenKind::Directive => {}
                _ if start < offset && offset <= end => return Context::Code,
                _ => {}
            }
        }
        // Comments are in no token.
        let from = self.tokens[..at]
            .iter()
            .rev()
            .find(|t| t.kind != TokenKind::Newline)
            .map_or(0, |t| t.span.end as usize);
        if from < offset && in_comment(self.text, from, offset) {
            return Context::Comment;
        }
        Context::Code
    }

    /// The class of the object that a chain gives, seen from a function.
    pub fn class_of(&self, chain: &Chain, function: Option<&'a Function>, offset: usize) -> Option<(Place<'a>, &'a Class)> {
        let own = function
            .and_then(|f| f.class.as_deref())
            .or_else(|| self.outline().class_at(offset).map(|c| c.name.text.as_str()));
        self.chain_class(chain, function, own, 0)
    }

    /// `own` is the class of the method the chain is in.
    fn chain_class(
        &self,
        chain: &Chain,
        function: Option<&'a Function>,
        own: Option<&str>,
        steps: usize,
    ) -> Option<(Place<'a>, &'a Class)> {
        let (first, messages) = chain.split_first()?;
        if steps > MAX_STEPS {
            return None;
        }
        let mut class = if first.call {
            match self.class(&first.name) {
                Some(class) => class,
                None => {
                    let maker = self.maker(&first.name)?;
                    let mut returns = maker.returns.iter();
                    returns.find_map(|chain| self.chain_class(chain, Some(maker), None, steps + 1))?
                }
            }
        } else if first.name.eq_ignore_ascii_case("Self") {
            self.class(own?)?
        } else {
            let function = function?;
            let mut assigned = function.assigned.iter().filter(|a| !a.to_self && a.name.eq_ignore_ascii_case(&first.name));
            assigned.find_map(|a| self.chain_class(&a.from, Some(function), own, steps + 1))?
        };
        for message in messages {
            class = self.message_class(class, &message.name, steps + 1)?;
        }
        Some(class)
    }

    /// The source of a function that may make objects.
    fn maker(&self, name: &str) -> Option<&'a Function> {
        match self.workspace.function(self.key, name)? {
            Callee::Source(_, function) => Some(function),
            Callee::Builtin(_) => {
                let mut functions = library().iter().flat_map(|info| &info.outline.functions);
                functions.find(|f| f.name.is(name) && f.class.is_none())
            }
        }
    }

    /// The class of what a message to an object of a class returns.
    fn message_class(&self, class: (Place<'a>, &'a Class), message: &str, steps: usize) -> Option<(Place<'a>, &'a Class)> {
        if ["New", "Init", "Super"].iter().any(|m| m.eq_ignore_ascii_case(message)) {
            return Some(class);
        }
        // `::Parent:message` sends to a superclass.
        if let Some(parent) = class.1.parents.iter().find(|p| p.eq_ignore_ascii_case(message)) {
            return self.class(parent);
        }
        let (place, owner, member) = self.members(class).into_iter().find(|(_, _, m)| m.name.is(message))?;
        let name = Some(class.1.name.text.as_str());
        if let Some(found) = member.class.as_deref().and_then(|c| self.class(c)) {
            return Some(found);
        }
        let outline = &place.info().outline;
        if member.is_method {
            let method = self.implementation(&owner.name.text, message)?.1;
            return method
                .returns
                .iter()
                .find_map(|chain| self.chain_class(chain, Some(method), name, steps + 1));
        }
        if let Some(found) = self.chain_class(&member.init, None, name, steps + 1) {
            return Some(found);
        }
        let methods = outline.functions.iter().filter(|f| f.class.as_deref().is_some_and(|c| owner.name.is(c)));
        methods
            .flat_map(|f| f.assigned.iter().map(move |a| (f, a)))
            .filter(|(_, a)| a.to_self && a.name.eq_ignore_ascii_case(message))
            .find_map(|(f, a)| self.chain_class(&a.from, Some(f), name, steps + 1))
    }

    pub fn class(&self, name: &str) -> Option<(Place<'a>, &'a Class)> {
        self.workspace.class(self.key, name)
    }

    /// Members of a class and of its superclasses, the nearest first.
    pub fn members(&self, class: (Place<'a>, &'a Class)) -> Vec<(Place<'a>, &'a Class, &'a Member)> {
        let mut result: Vec<(Place<'a>, &'a Class, &'a Member)> = Vec::new();
        let mut names = std::collections::HashSet::new();
        let mut queue = vec![class];
        let mut at = 0;
        while at < queue.len() {
            let (place, class) = queue[at];
            at += 1;
            for member in &class.members {
                if names.insert(member.name.text.to_ascii_uppercase()) {
                    result.push((place, class, member));
                }
            }
            for parent in &class.parents {
                if let Some(found) = self.class(parent) {
                    if !queue.iter().any(|(_, c)| std::ptr::eq(*c, found.1)) {
                        queue.push(found);
                    }
                }
            }
        }
        result
    }

    /// Files where classes are looked for, the nearest first.
    pub fn class_places(&self) -> Vec<Place<'a>> {
        let program = self.workspace.program(self.key).into_iter().map(Place::File);
        program
            .chain(self.workspace.included(self.key))
            .chain(library().iter().map(Place::BuiltIn))
            .collect()
    }

    /// The function that implements a method.
    pub fn implementation(&self, class: &str, method: &str) -> Option<(Place<'a>, &'a Function)> {
        self.class_places().into_iter().find_map(|place| {
            let mut functions = place.info().outline.functions.iter();
            functions
                .find(|f| f.name.is(method) && f.class.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(class)))
                .map(|f| (place, f))
        })
    }

    /// A variable visible in a function: the nearest declaration.
    pub fn var(&self, name: &str, offset: usize) -> Option<&'a Var> {
        let function = self.outline().function_at(offset);
        let own = function.and_then(|f| {
            // Of blocks with parameters of one name take the one before.
            let named = || f.vars.iter().filter(|v| v.name.is(name));
            named()
                .rfind(|v| v.kind == VarKind::Block && v.name.range.start <= offset && self.same_statement(v, offset))
                .or_else(|| named().find(|v| v.kind != VarKind::Block))
        });
        own.or_else(|| self.outline().vars.iter().find(|v| v.name.is(name)))
    }

    fn same_statement(&self, var: &Var, offset: usize) -> bool {
        let from = self.tokens.partition_point(|t| (t.span.start as usize) < var.name.range.start);
        let mut rest = self.tokens[from..].iter();
        rest.find(|t| t.kind == TokenKind::Newline)
            .map_or(true, |t| offset <= t.span.start as usize)
    }

    pub fn define(&self, name: &str) -> Option<(Place<'a>, &'a Define)> {
        let own = std::iter::once(Place::File(self.info));
        own.chain(self.workspace.included(self.key)).find_map(|place| {
            // The last definition counts.
            let mut defines = place.info().outline.defines.iter();
            defines.rfind(|d| d.name.text == name).map(|d| (place, d))
        })
    }

    pub fn meaning(&self, offset: usize) -> Option<Meaning<'a>> {
        if let Some(include) = self.outline().includes.iter().find(|i| i.range.touches(offset)) {
            let options = self.workspace.options(self.key);
            if let Some(path) = self.workspace.include_path(self.info, &include.name, &options) {
                return Some(Meaning::Include(path));
            }
            let mut headers = crate::workspace::headers().iter().filter_map(|h| h.path.to_str());
            return headers
                .find(|name| name.eq_ignore_ascii_case(&include.name))
                .map(Meaning::BuiltInHeader);
        }
        let Some((at, _)) = self.ident(offset) else {
            let word = self.word(offset)?;
            return match self.context(offset) {
                Context::Directive => self.name(word, offset, true),
                _ => None,
            };
        };
        let s = self.toks();
        let name = s.word(at);
        // The name of a method where it is implemented or declared.
        if let Some(function) = self.outline().functions.iter().find(|f| f.name.range.touches(offset)) {
            let Some(class) = &function.class else {
                return Some(Meaning::Function(Callee::Source(Place::File(self.info), function)));
            };
            let members = self.class(class).map(|c| self.members(c)).unwrap_or_default();
            let declared = members.into_iter().find(|(_, _, m)| m.name.is(name));
            return match declared {
                Some(member) => Some(Meaning::Members(vec![member])),
                None => Some(Meaning::Method(Place::File(self.info), function)),
            };
        }
        for class in &self.outline().classes {
            if let Some(member) = class.members.iter().find(|m| m.name.range.touches(offset)) {
                return match self.implementation(&class.name.text, &member.name.text) {
                    Some((place, function)) => Some(Meaning::Method(place, function)),
                    None => Some(Meaning::Members(vec![(Place::File(self.info), class, member)])),
                };
            }
        }
        let before = at.checked_sub(1).and_then(|i| s.kind(i));
        match before {
            Some(TokenKind::Colon) => {
                let function = self.outline().function_at(offset);
                let chain = s.receiver(at - 1);
                if let Some(class) = self.class_of(&chain, function, offset) {
                    let members = self.members(class);
                    let found = members.into_iter().find(|(_, _, m)| m.name.is(name));
                    return found
                        .map(|m| Meaning::Members(vec![m]))
                        .or_else(|| self.class(name).map(|(p, c)| Meaning::Class(p, c)));
                }
                let mut all = Vec::new();
                for place in self.class_places() {
                    for class in &place.info().outline.classes {
                        all.extend(class.members.iter().filter(|m| m.name.is(name)).map(|m| (place, class, m)));
                    }
                }
                (!all.is_empty()).then_some(Meaning::Members(all))
            }
            Some(TokenKind::Arrow) => self
                .var(name, offset)
                .filter(|v| matches!(v.kind, VarKind::Field | VarKind::Memvar | VarKind::Private | VarKind::Public))
                .map(Meaning::Var),
            _ if s.kind(at + 1) == Some(TokenKind::Arrow) => None,
            _ => {
                let after_do = at > 0 && s.word(at - 1).eq_ignore_ascii_case("DO");
                self.name(name, offset, after_do || s.kind(at + 1) == Some(TokenKind::LParen))
            }
        }
    }

    fn name(&self, name: &str, offset: usize, call: bool) -> Option<Meaning<'a>> {
        if let Some((place, define)) = self.define(name) {
            return Some(Meaning::Define(place, define));
        }
        if !call {
            if let Some(var) = self.var(name, offset) {
                return Some(Meaning::Var(var));
            }
        }
        if let Some((place, class)) = self.class(name) {
            return Some(Meaning::Class(place, class));
        }
        // Without parentheses it is a word of a command, or a variable.
        call.then(|| self.workspace.function(self.key, name).map(Meaning::Function))?
    }

    /// The word around a place, where no token has it (in a directive).
    fn word(&self, offset: usize) -> Option<&'a str> {
        let is_name = |b: &u8| *b == b'_' || b.is_ascii_alphanumeric();
        let bytes = self.text.as_bytes();
        let start = offset - bytes[..offset].iter().rev().take_while(|b| is_name(b)).count();
        let end = offset + bytes[offset..].iter().take_while(|b| is_name(b)).count();
        (start < end).then(|| &self.text[start..end])
    }

    /// The call whose parameters hold a place: the token of its name and
    /// the zero-based parameter.
    pub fn enclosing_call(&self, offset: usize) -> Option<(usize, usize)> {
        use TokenKind::*;
        let end = self.tokens.partition_point(|t| (t.span.end as usize) <= offset);
        let mut depth = 0;
        let mut commas = 0;
        for i in (0..end).rev() {
            match self.tokens[i].kind {
                RParen | RBracket | RBrace => depth += 1,
                LParen if depth == 0 => {
                    if i > 0 && self.tokens[i - 1].kind == Ident {
                        return Some((i - 1, commas));
                    }
                    commas = 0;
                }
                // Commas counted so far were inside an array or index.
                LBracket | LBrace if depth == 0 => commas = 0,
                LParen | LBracket | LBrace => depth -= 1,
                Comma if depth == 0 => commas += 1,
                Newline | Directive => return None,
                _ => {}
            }
        }
        None
    }
}

/// Whether a comment that began after `from` holds the place `offset`.
/// Between the two there is no token.
fn in_comment(text: &str, from: usize, offset: usize) -> bool {
    let bytes = text.as_bytes();
    let mut i = from;
    while i < offset {
        if bytes[i..].starts_with(b"/*") {
            match text[i + 2..].find("*/") {
                Some(length) if i + 2 + length + 2 <= offset => i += length + 4,
                _ => return i + 2 <= offset,
            }
            continue;
        }
        let is_note = bytes.get(i..i + 4).is_some_and(|w| w.eq_ignore_ascii_case(b"NOTE"));
        let is_line = is_note || matches!(bytes[i], b'/' | b'&' | b'*');
        if is_line {
            let end = text[i..].find('\n').map_or(text.len(), |n| i + n);
            if offset <= end {
                // `/` alone is a comment being typed or an operator.
                return bytes[i] == b'*' || offset - i >= 2;
            }
            i = end;
        }
        i += 1;
    }
    false
}
