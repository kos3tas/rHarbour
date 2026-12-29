//! Hover, signatures, definitions, references and symbols.

use crate::query::{Meaning, Query};
use crate::scan::{self, Define, Function, VarKind};
use crate::text::{path_uri, Lines, Range};
use crate::workspace::{has_extension, read_text, Callee, Place, SourceInfo, Workspace};
use rharbour_dap::json::Json;
use rharbour_dap::object;
use rharbour_lexer::{Token, TokenKind};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Most symbols a search returns.
const MAX_SYMBOLS: usize = 500;

/// Kinds of symbols in the protocol.
mod kind {
    pub const CLASS: i64 = 5;
    pub const METHOD: i64 = 6;
    pub const FIELD: i64 = 8;
    pub const FUNCTION: i64 = 12;
    pub const CONSTANT: i64 = 14;
}

/// Texts of the files that are open, by key, with the editor's addresses.
pub trait Texts {
    fn open(&self, key: &Path) -> Option<(&str, &str)>;
}

/// Makes addresses and ranges; reads files that are not open once.
pub struct Locator<'a> {
    pub workspace: &'a Workspace,
    pub texts: &'a dyn Texts,
    read: HashMap<PathBuf, (String, Lines)>,
}

impl<'a> Locator<'a> {
    pub fn new(workspace: &'a Workspace, texts: &'a dyn Texts) -> Self {
        Self { workspace, texts, read: HashMap::new() }
    }

    fn uri(&self, path: &Path) -> String {
        match self.texts.open(&rharbour_source::path_key(path)) {
            Some((uri, _)) => uri.to_string(),
            None => path_uri(path),
        }
    }

    fn load(&mut self, path: &Path) -> &(String, Lines) {
        let key = rharbour_source::path_key(path);
        if !self.read.contains_key(&key) {
            let text = match self.texts.open(&key) {
                Some((_, text)) => text.to_string(),
                None => read_text(path, self.workspace.encoding(&key)).unwrap_or_default(),
            };
            let lines = Lines::new(&text);
            self.read.insert(key.clone(), (text, lines));
        }
        &self.read[&key]
    }

    pub fn range(&mut self, path: &Path, range: Range) -> Json {
        let (text, lines) = self.load(path);
        lines.range(text, range)
    }

    pub fn location(&mut self, path: &Path, range: Range) -> Json {
        let uri = self.uri(path);
        object! { "uri": uri, "range": self.range(path, range) }
    }

    fn at(&mut self, place: Place<'_>, range: Range) -> Option<Json> {
        match place {
            Place::File(info) => Some(self.location(&info.path, range)),
            Place::BuiltIn(_) => None,
        }
    }
}

pub fn define_text(define: &Define) -> String {
    let params = match define.params.is_empty() {
        true => String::new(),
        false => format!("( {} )", define.params.join(", ")),
    };
    format!("#define {}{params} {}", define.name.text, define.value)
}

fn function_text(function: &Function) -> String {
    let word = if function.is_procedure { "PROCEDURE" } else { "FUNCTION" };
    match &function.class {
        Some(class) => format!("METHOD {} CLASS {class}", function.signature()),
        None if function.is_static => format!("STATIC {word} {}", function.signature()),
        None => format!("{word} {}", function.signature()),
    }
}

pub fn definition(query: &Query<'_>, offset: usize, locator: &mut Locator<'_>) -> Vec<Json> {
    let own = Place::File(query.info);
    let place = match query.meaning(offset) {
        None | Some(Meaning::BuiltInHeader(_) | Meaning::Function(Callee::Builtin(_))) => return Vec::new(),
        Some(Meaning::Include(path)) => return vec![locator.location(&path, Range::default())],
        Some(Meaning::Var(var)) => (own, var.name.range),
        Some(Meaning::Define(place, define)) => (place, define.name.range),
        Some(Meaning::Function(Callee::Source(place, function))) => (place, function.name.range),
        Some(Meaning::Class(place, class)) => (place, class.name.range),
        Some(Meaning::Method(place, function)) => (place, function.name.range),
        Some(Meaning::Members(members)) => {
            // Where a method is written, or else declared. On the method
            // itself the declaration.
            let on_method = query.outline().functions.iter().any(|f| f.name.range.touches(offset));
            let places = members.into_iter().filter_map(|(place, class, member)| {
                let written = query.implementation(&class.name.text, &member.name.text).filter(|_| !on_method);
                match written {
                    Some((place, function)) => locator.at(place, function.name.range),
                    None => locator.at(place, member.name.range),
                }
            });
            return places.collect();
        }
    };
    locator.at(place.0, place.1).into_iter().collect()
}

pub fn hover(query: &Query<'_>, offset: usize) -> Option<String> {
    let meaning = query.meaning(offset);
    let from = |place: Place<'_>| match place {
        Place::File(info) if info.path == query.info.path => String::new(),
        Place::File(info) => info.path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        Place::BuiltIn(info) if has_extension(&info.path, &["ch"]) => format!("{} (rHarbour)", info.path.display()),
        Place::BuiltIn(_) => "rHarbour".to_string(),
    };
    let (code, doc, origin) = match meaning {
        None => {
            let pattern = command(query, offset)?;
            (pattern, String::new(), String::new())
        }
        Some(Meaning::Var(var)) => {
            let code = match &var.alias {
                _ if var.kind == VarKind::Param => format!("{} (parameter)", var.name.text),
                _ if var.kind == VarKind::Block => format!("{} (codeblock parameter)", var.name.text),
                Some(alias) => format!("FIELD {} IN {alias}", var.name.text),
                None => format!("{} {}", var.kind.label(), var.name.text),
            };
            let chain = vec![scan::Link { name: var.name.text.clone(), call: false }];
            let class = query.class_of(&chain, query.outline().function_at(offset), offset);
            let doc = class.map(|(_, c)| format!("Object of class `{}`", c.name.text)).unwrap_or_default();
            (code, doc, String::new())
        }
        Some(Meaning::Define(place, define)) => (define_text(define), define.doc.clone(), from(place)),
        Some(Meaning::Function(Callee::Builtin(f))) => {
            (format!("{} -> {}", f.signature, f.result), f.description.to_string(), String::new())
        }
        Some(Meaning::Function(Callee::Source(place, f)) | Meaning::Method(place, f)) => {
            (function_text(f), f.doc.clone(), from(place))
        }
        Some(Meaning::Class(place, class)) => {
            let parents = class.parents.iter().filter(|p| !p.eq_ignore_ascii_case("HBObject"));
            let parents: Vec<&str> = parents.map(String::as_str).collect();
            let inherit = if parents.is_empty() { String::new() } else { format!(" INHERIT {}", parents.join(", ")) };
            (format!("CLASS {}{inherit}", class.name.text), class.doc.clone(), from(place))
        }
        Some(Meaning::Members(members)) => {
            let shown = members.iter().take(5);
            let code: Vec<String> = shown.map(|(_, c, m)| format!("{}: {}", c.name.text, m.text)).collect();
            let (place, class, member) = &members[0];
            let mut doc = member.doc.clone();
            if let Some((_, function)) = query.implementation(&class.name.text, &member.name.text) {
                if !function.doc.is_empty() {
                    doc.clone_from(&function.doc);
                }
            }
            let single = members.len() == 1;
            (code.join("\n"), if single { doc } else { String::new() }, if single { from(*place) } else { String::new() })
        }
        Some(Meaning::Include(path)) => (path.display().to_string(), String::new(), String::new()),
        Some(Meaning::BuiltInHeader(name)) => {
            (name.to_string(), "Standard header built into rHarbour".to_string(), String::new())
        }
    };
    let mut text = format!("```harbour\n{code}\n```");
    if !doc.is_empty() {
        // Lines of a comment stay lines.
        text.push_str(&format!("\n\n{}", doc.replace('\n', "  \n")));
    }
    if !origin.is_empty() {
        text.push_str(&format!("\n\n*{origin}*"));
    }
    Some(text)
}

/// The forms of the command whose first words hold the place.
fn command(query: &Query<'_>, offset: usize) -> Option<String> {
    let (at, _) = query.ident(offset)?;
    let s = query.toks();
    let first = s.list[..at]
        .iter()
        .rposition(|t| matches!(t.kind, TokenKind::Newline | TokenKind::Directive))
        .map_or(0, |i| i + 1);
    let mut words = Vec::new();
    for i in first..s.list.len() {
        if s.word(i).is_empty() {
            break;
        }
        words.push(s.word(i));
    }
    let position = (first..=at).filter(|i| !s.word(*i).is_empty()).count();
    let own = std::iter::once(Place::File(query.info));
    let mut best = 0;
    let mut forms: Vec<&str> = Vec::new();
    for place in own.chain(query.workspace.included(query.key)) {
        for rule in place.info().outline.rules.iter().filter(|r| r.is_command && !r.words.is_empty()) {
            let own: Vec<&str> = rule.words.split(' ').collect();
            let same = own.len() <= words.len() && own.iter().zip(&words).all(|(a, b)| scan::is_keyword(b, a));
            // The longest beginning wins, and the place must be in it.
            if !same || own.len() < position || own.len() < best {
                continue;
            }
            if own.len() > best {
                best = own.len();
                forms.clear();
            }
            forms.push(&rule.pattern);
        }
    }
    forms.dedup();
    forms.truncate(8);
    (!forms.is_empty()).then(|| forms.join("\n"))
}

pub fn signature_help(query: &Query<'_>, offset: usize) -> Option<Json> {
    if matches!(query.context(offset), crate::query::Context::Comment | crate::query::Context::Directive) {
        return None;
    }
    let (name, active) = query.enclosing_call(offset)?;
    let at = scan::range(&query.tokens[name]).end;
    let mut choices: Vec<(String, Vec<String>, String)> = Vec::new();
    let source = |f: &Function| (f.signature(), f.params.clone(), f.doc.clone());
    match query.meaning(at)? {
        Meaning::Function(Callee::Builtin(f)) => choices.push((
            format!("{} -> {}", f.signature, f.result),
            f.params.iter().map(|p| (*p).to_string()).collect(),
            f.description.to_string(),
        )),
        Meaning::Function(Callee::Source(_, f)) | Meaning::Method(_, f) => choices.push(source(f)),
        Meaning::Define(_, define) if !define.params.is_empty() => {
            choices.push((scan::signature(&define.name.text, &define.params), define.params.clone(), define.doc.clone()));
        }
        Meaning::Members(members) => {
            for (_, class, member) in members.iter().filter(|(_, _, m)| m.is_method).take(8) {
                choices.push(match query.implementation(&class.name.text, &member.name.text) {
                    Some((_, f)) => {
                        let (label, params, doc) = source(f);
                        (label, params, if doc.is_empty() { member.doc.clone() } else { doc })
                    }
                    None => (scan::signature(&member.name.text, &member.params), member.params.clone(), member.doc.clone()),
                });
            }
        }
        _ => {}
    }
    if choices.is_empty() {
        return None;
    }
    let signatures: Vec<Json> = choices
        .into_iter()
        .map(|(label, params, doc)| {
            // Places of parameters in the label, in UTF-16 (it is ASCII).
            let mut from = label.find('(').unwrap_or(0);
            let params: Vec<Json> = params
                .iter()
                .map(|param| {
                    let start = label[from..].find(param.as_str()).map_or(from, |i| from + i);
                    from = start + param.len();
                    object! { "label": vec![Json::from(start), Json::from(from)] }
                })
                .collect();
            // The last parameter of `...` stands for all others.
            let last = params.len().saturating_sub(1);
            let active = if label.contains("...") { active.min(last) } else { active };
            let mut signature = object! { "label": label, "parameters": params, "activeParameter": active };
            if !doc.is_empty() {
                signature.set("documentation", doc);
            }
            signature
        })
        .collect();
    let active = signatures[0].get("activeParameter").clone();
    Some(object! { "signatures": signatures, "activeSignature": 0, "activeParameter": active })
}

pub fn document_symbols(info: &SourceInfo, text: &str, lines: &Lines) -> Vec<Json> {
    let symbol = |name: String, detail: String, kind: i64, whole: Range, own: Range| {
        let whole = Range::new(whole.start.min(own.start), whole.end.max(own.end));
        object! {
            "name": name,
            "detail": detail,
            "kind": kind,
            "range": lines.range(text, whole),
            "selectionRange": lines.range(text, own),
        }
    };
    let outline = &info.outline;
    let mut symbols = Vec::new();
    for class in &outline.classes {
        let mut item = symbol(class.name.text.clone(), "class".into(), kind::CLASS, class.range, class.name.range);
        let members = class.members.iter().map(|m| {
            let kind = if m.is_method { kind::METHOD } else { kind::FIELD };
            symbol(m.name.text.clone(), String::new(), kind, m.name.range, m.name.range)
        });
        item.set("children", members.collect::<Vec<_>>());
        symbols.push((class.range.start, item));
    }
    for function in &outline.functions {
        let kind = if function.class.is_some() { kind::METHOD } else { kind::FUNCTION };
        let detail = format!("( {} )", function.params.join(", "));
        let detail = if function.params.is_empty() { "()".to_string() } else { detail };
        let item = symbol(function.label(), detail, kind, function.range, function.name.range);
        symbols.push((function.range.start, item));
    }
    for define in &outline.defines {
        let range = define.name.range;
        symbols.push((range.start, symbol(define.name.text.clone(), define.value.clone(), kind::CONSTANT, range, range)));
    }
    symbols.sort_by_key(|(start, _)| *start);
    symbols.into_iter().map(|(_, item)| item).collect()
}

pub fn workspace_symbols(text: &str, locator: &mut Locator<'_>) -> Vec<Json> {
    let wanted = text.to_ascii_uppercase();
    let mut found = Vec::new();
    for info in locator.workspace.files() {
        let outline = &info.outline;
        let functions = outline.functions.iter().map(|f| {
            (f.label(), if f.class.is_some() { kind::METHOD } else { kind::FUNCTION }, f.name.range)
        });
        let classes = outline.classes.iter().map(|c| (c.name.text.clone(), kind::CLASS, c.name.range));
        for (name, kind, range) in functions.chain(classes) {
            let upper = name.to_ascii_uppercase();
            if upper.contains(&wanted) {
                found.push((!upper.starts_with(&wanted), upper, name, kind, &info.path, range));
            }
        }
    }
    found.sort_by(|a, b| (a.0, &a.1, a.4).cmp(&(b.0, &b.1, b.4)));
    found.truncate(MAX_SYMBOLS);
    found
        .into_iter()
        .map(|(_, _, name, kind, path, range)| {
            object! { "name": name, "kind": kind, "location": locator.location(path, range) }
        })
        .collect()
}

/// Uses of the name at a place: in the function for its variables, in the
/// file for file-wide ones and in the program for others. `here` keeps to
/// the file.
pub fn references(query: &Query<'_>, offset: usize, here: bool, locator: &mut Locator<'_>) -> Vec<(PathBuf, Range)> {
    let Some((at, _)) = query.ident(offset) else {
        return Vec::new();
    };
    let s = query.toks();
    let name = s.word(at);
    let own = &query.info.path;
    let in_file = |text: &str, within: Option<Range>, fits: &dyn Fn(&[Token], usize, Range) -> bool| -> Vec<Range> {
        let tokens = scan::tokens(text);
        let named = tokens.iter().enumerate().filter(|(_, token)| token.kind == TokenKind::Ident);
        named
            .map(|(i, token)| (i, scan::range(token)))
            .filter(|(_, range)| text[range.start..range.end].eq_ignore_ascii_case(name))
            .filter(|(_, range)| within.map_or(true, |w| range.start >= w.start && range.end <= w.end))
            .filter(|(i, range)| fits(&tokens, *i, *range))
            .map(|(_, range)| range)
            .collect()
    };
    let before = |tokens: &[Token], i: usize| i.checked_sub(1).map(|i| tokens[i].kind);
    let plain = |tokens: &[Token], i: usize| !matches!(before(tokens, i), Some(TokenKind::Colon | TokenKind::Arrow));
    let only_own = |ranges: Vec<Range>| ranges.into_iter().map(|r| (own.clone(), r)).collect();
    match query.meaning(offset) {
        Some(Meaning::Var(var)) => {
            let function = query.outline().function_at(var.name.range.start);
            let within = function.map(|f| f.range);
            let is_field = var.kind == VarKind::Field;
            // A file-wide name does not count where a function has its own.
            let shadowed: Vec<Range> = query
                .outline()
                .functions
                .iter()
                .filter(|f| within.is_none() && f.vars.iter().any(|v| v.name.is(name) && v.kind != VarKind::Block))
                .map(|f| f.range)
                .collect();
            let ranges = in_file(query.text, within, &|tokens, i, _| is_field || plain(tokens, i));
            let is_shadowed = |r: &Range| shadowed.iter().any(|s| s.touches(r.start));
            only_own(ranges.into_iter().filter(|r| !is_shadowed(r)).collect())
        }
        None | Some(Meaning::Include(_) | Meaning::BuiltInHeader(_)) => only_own(in_file(query.text, None, &|_, _, _| true)),
        Some(meaning) => {
            let is_member = matches!(meaning, Meaning::Members(_) | Meaning::Method(..));
            let is_static = matches!(&meaning, Meaning::Function(Callee::Source(_, f)) if f.is_static);
            let is_function = matches!(meaning, Meaning::Function(_));
            let is_define = matches!(meaning, Meaning::Define(..));
            let mut files = if here || is_static { vec![query.info] } else { query.workspace.program(query.key) };
            if let (Meaning::Define(Place::File(info), _), false) = (&meaning, here) {
                if !files.iter().any(|f| std::ptr::eq(*f, *info)) {
                    files.push(info);
                }
            }
            let mut found = Vec::new();
            for info in files {
                let outline = &info.outline;
                let text = locator.load(&info.path).0.clone();
                let fits = |tokens: &[Token], i: usize, range: Range| {
                    let is = |n: &scan::Name| n.range == range;
                    if is_member {
                        return before(tokens, i) == Some(TokenKind::Colon)
                            || outline.functions.iter().any(|f| f.class.is_some() && is(&f.name))
                            || outline.classes.iter().any(|c| c.members.iter().any(|m| is(&m.name)));
                    }
                    if is_define {
                        // Their letters count with their case.
                        return &text[range.start..range.end] == name;
                    }
                    let is_call = tokens.get(i + 1).map(|t| t.kind) == Some(TokenKind::LParen)
                        || outline.functions.iter().any(|f| f.class.is_none() && is(&f.name))
                        || i > 0 && text[scan::range(&tokens[i - 1]).start..].get(..3).is_some_and(|w| w.eq_ignore_ascii_case("DO "));
                    plain(tokens, i) && (is_call || !is_function)
                };
                found.extend(in_file(&text, None, &fits).into_iter().map(|r| (info.path.clone(), r)));
                if is_define {
                    let own = outline.defines.iter().filter(|d| d.name.text == name);
                    found.extend(own.map(|d| (info.path.clone(), d.name.range)));
                }
            }
            found
        }
    }
}
