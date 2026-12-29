//! Completion.

use crate::query::{Context, Query};
use crate::scan::{Function, Member, Var, VarKind};
use crate::text::Range;
use crate::workspace::{has_extension, headers, library, Place};
use rharbour_dap::json::Json;
use rharbour_dap::object;
use rharbour_lexer::TokenKind;
use std::collections::HashSet;

/// Kinds of items in the protocol.
mod kind {
    pub const METHOD: i64 = 2;
    pub const FUNCTION: i64 = 3;
    pub const FIELD: i64 = 5;
    pub const VARIABLE: i64 = 6;
    pub const CLASS: i64 = 7;
    pub const KEYWORD: i64 = 14;
    pub const SNIPPET: i64 = 15;
    pub const FILE: i64 = 17;
    pub const CONSTANT: i64 = 21;
}

/// Statements with their usual shape; `$1` marks places to fill in.
const SNIPPETS: &[(&str, &str, &str)] = &[
    ("IF", "IF … ENDIF", "IF ${1:condition}\n   $0\nENDIF"),
    ("IF", "IF … ELSE … ENDIF", "IF ${1:condition}\n   $2\nELSE\n   $0\nENDIF"),
    ("FOR", "FOR … NEXT", "FOR ${1:n} := ${2:1} TO ${3:nCount}\n   $0\nNEXT"),
    ("FOR", "FOR EACH … NEXT", "FOR EACH ${1:xItem} IN ${2:aItems}\n   $0\nNEXT"),
    ("DO", "DO WHILE … ENDDO", "DO WHILE ${1:condition}\n   $0\nENDDO"),
    ("DO", "DO CASE … ENDCASE", "DO CASE\nCASE ${1:condition}\n   $0\nOTHERWISE\nENDCASE"),
    ("SWITCH", "SWITCH … ENDSWITCH", "SWITCH ${1:value}\nCASE ${2:constant}\n   $0\n   EXIT\nDEFAULT\nENDSWITCH"),
    ("BEGIN", "BEGIN SEQUENCE … END", "BEGIN SEQUENCE\n   $0\nRECOVER USING ${1:oError}\nEND SEQUENCE"),
    ("WITH", "WITH OBJECT … END", "WITH OBJECT ${1:oObject}\n   $0\nEND WITH"),
    ("INIT", "INIT PROCEDURE … RETURN", "INIT PROCEDURE ${1:Name}()\n\n   $0\n\nRETURN"),
    ("EXIT", "EXIT PROCEDURE … RETURN", "EXIT PROCEDURE ${1:Name}()\n\n   $0\n\nRETURN"),
    ("TRY", "TRY … CATCH … END", "TRY\n   $0\nCATCH ${1:oError}\nEND"),
    ("FUNCTION", "FUNCTION … RETURN", "FUNCTION ${1:Name}( $2 )\n\n   $0\n\nRETURN ${3:NIL}"),
    ("PROCEDURE", "PROCEDURE … RETURN", "PROCEDURE ${1:Name}( $2 )\n\n   $0\n\nRETURN"),
    ("STATIC", "STATIC FUNCTION … RETURN", "STATIC FUNCTION ${1:Name}( $2 )\n\n   $0\n\nRETURN ${3:NIL}"),
    (
        "CREATE",
        "CREATE CLASS … ENDCLASS",
        "CREATE CLASS ${1:Name}\n\n   VAR ${2:cName}\n\n   METHOD New( $3 )\n\nENDCLASS\n\nMETHOD New( $3 ) CLASS ${1:Name}\n\n   $0\n\nRETURN Self",
    ),
    ("METHOD", "METHOD … CLASS … RETURN", "METHOD ${1:Name}( $2 ) CLASS ${3:Class}\n\n   $0\n\nRETURN ${4:Self}"),
];

const STATEMENTS: &[&str] = &[
    "ALWAYS", "ANNOUNCE", "BEGIN SEQUENCE", "BREAK", "CASE", "CATCH", "CREATE CLASS", "DO CASE", "DO WHILE", "ELSE", "ELSEIF", "END",
    "ENDCASE", "ENDCLASS", "ENDDO", "ENDIF", "ENDSWITCH", "EXIT", "EXIT PROCEDURE", "FIELD", "FINALLY", "FOR", "FOR EACH", "FUNCTION",
    "GLOBAL", "GLOBAL EXTERNAL", "IF", "INIT PROCEDURE", "LOCAL", "LOOP", "MEMVAR", "METHOD", "NEXT", "OTHERWISE", "PARAMETERS", "PRIVATE", "PROCEDURE", "PUBLIC",
    "RECOVER USING", "RETURN", "STATIC", "STATIC FUNCTION", "STATIC PROCEDURE", "SWITCH", "TRY",
    "WITH OBJECT",
];

const CLASS_BODY: &[&str] = &[
    "ACCESS", "ASSIGN", "CLASSDATA", "CLASSVAR", "DATA", "DESTRUCTOR", "ENDCLASS", "ERROR HANDLER", "EXPORTED:",
    "FRIEND CLASS", "FRIEND FUNCTION", "HIDDEN:", "MESSAGE", "METHOD", "PROTECTED:", "VAR",
];

const DIRECTIVES: &[&str] = &[
    "command", "define", "elif", "else", "endif", "error", "if", "ifdef", "ifndef", "include", "pragma", "stdout",
    "translate", "uncommand", "undef", "untranslate", "xcommand", "xtranslate", "xuncommand", "xuntranslate",
];

const EXPRESSION_WORDS: &[&str] = &["NIL", "Self"];

/// A list being made for the word before the cursor.
struct List<'a> {
    query: &'a Query<'a>,
    typed: &'a str,
    range: Range,
    /// The client can fill in parameters.
    snippets: bool,
    /// The text after the cursor is `(` already.
    has_paren: bool,
    seen: HashSet<String>,
    items: Vec<Json>,
}

pub fn complete(query: &Query<'_>, range_of: &dyn Fn(Range) -> Json, offset: usize, snippets: bool) -> Json {
    let text = query.text;
    let is_name = |b: &u8| *b == b'_' || b.is_ascii_alphanumeric();
    let length = text.as_bytes()[..offset].iter().rev().take_while(|b| is_name(b)).count();
    let start = offset - length;
    let rest = &text[offset..];
    let after = rest.trim_start_matches(|c: char| c == '_' || c.is_ascii_alphanumeric());
    let mut list = List {
        query,
        typed: &text[start..offset],
        range: Range::new(start, offset),
        snippets,
        has_paren: after.starts_with('('),
        seen: HashSet::new(),
        items: Vec::new(),
    };
    let range = range_of(list.range);
    let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
    let before = &text[line_start..start];
    if before.trim_start().starts_with('#') {
        list.directive(before.trim_start());
    } else if query.context(offset) == Context::Code && !list.typed.starts_with(|c: char| c.is_ascii_digit()) {
        list.code(offset);
    }
    for item in &mut list.items {
        let label = item.get("insertText").str().unwrap_or("").to_string();
        item.set("textEdit", object! { "range": range.clone(), "newText": label });
        if let Json::Object(members) = item {
            members.retain(|(name, _)| name != "insertText");
        }
    }
    // With a word begun the list holds only what matches, so ask again.
    object! { "isIncomplete": length > 0, "items": list.items }
}

impl<'a> List<'a> {
    /// Adds an item. `group` orders kinds of items, `insert` may have
    /// places to fill in when it differs from the label.
    fn add(&mut self, group: char, label: &str, kind: i64, detail: &str, insert: Option<String>) {
        self.item(group, label, label, kind, detail, "", insert);
    }

    #[allow(clippy::too_many_arguments)]
    fn item(&mut self, group: char, label: &str, word: &str, kind: i64, detail: &str, doc: &str, insert: Option<String>) {
        let matches = word.len() >= self.typed.len()
            && word.is_char_boundary(self.typed.len())
            && word[..self.typed.len()].eq_ignore_ascii_case(self.typed);
        // The middle of a name counts from three letters.
        let is_keyword = matches!(kind, kind::KEYWORD | kind::SNIPPET);
        let inside = self.typed.len() >= 3
            && !is_keyword
            && word.to_ascii_uppercase().contains(&self.typed.to_ascii_uppercase());
        if !matches && !inside || !self.seen.insert(label.to_ascii_uppercase()) {
            return;
        }
        // Who writes keywords in lower case gets them so.
        let lower = !self.typed.is_empty() && !self.typed.bytes().any(|b| b.is_ascii_uppercase());
        let is_snippet = insert.is_some() && self.snippets;
        let mut insert = insert.filter(|_| self.snippets).unwrap_or_else(|| word.to_string());
        if is_keyword && lower && word.bytes().all(|b| !b.is_ascii_lowercase()) {
            insert = lower_words(&insert);
        }
        let order = format!("{}{group}", u8::from(!matches));
        let mut item = object! {
            "label": label,
            "kind": kind,
            "sortText": format!("{order}{}", word.to_ascii_lowercase()),
            // Editors may compare letters with their case.
            "filterText": if lower { word.to_lowercase() } else { word.to_string() },
            "insertText": insert,
        };
        if !detail.is_empty() {
            item.set("detail", detail);
        }
        if !doc.is_empty() {
            item.set("documentation", doc);
        }
        if is_snippet {
            item.set("insertTextFormat", 2);
        }
        self.items.push(item);
    }

    /// `Name( | )`, or the bare name before a parenthesis.
    fn call(&self, name: &str, has_params: bool) -> Option<String> {
        match (self.has_paren, has_params) {
            (true, _) => None,
            (false, true) => Some(format!("{name}( $0 )")),
            (false, false) => Some(format!("{name}()$0")),
        }
    }

    fn directive(&mut self, before: &str) {
        let body = before[1..].trim_start();
        if body.is_empty() {
            for word in DIRECTIVES {
                self.add('a', word, kind::KEYWORD, "", None);
            }
        } else if body.to_ascii_lowercase().starts_with("include") {
            self.include_names(body);
        } else {
            self.defines();
            self.functions();
        }
    }

    /// Headers after `#include "`.
    fn include_names(&mut self, body: &str) {
        let Some(open) = body.find(['"', '<', '\'']) else {
            return;
        };
        // The name so far has characters that are not in a word.
        let written = &body[open + 1..];
        let folder = written.rfind(['/', '\\']).map_or("", |i| &written[..=i]);
        let start = self.range.start - (written.len() - folder.len());
        self.range.start = start;
        self.typed = &self.query.text[start..self.range.end];
        let options = self.query.workspace.options(self.query.key);
        let own = self.query.info.path.parent().map(|p| p.to_path_buf());
        for path in own.into_iter().chain(options.include_paths) {
            let Ok(entries) = std::fs::read_dir(path.join(folder.replace('\\', "/"))) else {
                continue;
            };
            for entry in entries.flatten() {
                if has_extension(&entry.path(), &["ch"]) {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    self.add('a', &name, kind::FILE, "", None);
                }
            }
        }
        if folder.is_empty() {
            for header in headers().iter().skip(1) {
                self.add('b', &header.path.to_string_lossy(), kind::FILE, "rHarbour", None);
            }
        }
    }

    fn code(&mut self, offset: usize) {
        let s = self.query.toks();
        // Tokens before the word being typed.
        let start = self.range.start;
        let count = s.list.partition_point(|t| (t.span.end as usize) <= start);
        let before = count.checked_sub(1).and_then(|i| s.kind(i));
        match before {
            Some(TokenKind::Colon) => return self.members(count - 1, offset),
            Some(TokenKind::Arrow) => return self.fields(s.word(count.wrapping_sub(2))),
            // `x:` has no members to offer for a number and the like.
            Some(TokenKind::Dot) => return,
            _ => {}
        }
        let is_start = matches!(before, None | Some(TokenKind::Newline | TokenKind::Directive));
        let in_class = self.query.outline().class_at(start.saturating_sub(1)).is_some()
            && self.query.outline().function_at(start).map_or(true, |f| f.class.is_none());
        if is_start && in_class {
            for word in CLASS_BODY {
                self.add('a', word, kind::KEYWORD, "", None);
            }
            return;
        }
        // Names after these words are new ones.
        let previous = s.word(count.wrapping_sub(1)).to_ascii_uppercase();
        let declares = ["FUNCTION", "PROCEDURE", "LOCAL", "STATIC", "GLOBAL", "MEMVAR", "PARAMETERS"];
        if declares.contains(&previous.as_str()) && !is_start {
            if previous == "STATIC" {
                self.add('a', "FUNCTION", kind::KEYWORD, "", None);
                self.add('a', "PROCEDURE", kind::KEYWORD, "", None);
            }
            return;
        }
        if matches!(previous.as_str(), "CLASS" | "INHERIT" | "FROM") {
            self.classes(false);
            return;
        }
        self.variables(offset);
        if is_start {
            self.statements();
        } else {
            for word in EXPRESSION_WORDS {
                self.add('h', word, kind::KEYWORD, "", None);
            }
            self.clause_words(count);
        }
        self.functions();
        self.classes(true);
        self.defines();
    }

    fn variables(&mut self, offset: usize) {
        let query = self.query;
        let function = query.outline().function_at(offset);
        let own: &[Var] = function.map_or(&[], |f| &f.vars);
        let block = |v: &&Var| v.kind != VarKind::Block || query.var(&v.name.text, offset).is_some_and(|found| std::ptr::eq(found, *v));
        for var in own.iter().filter(block).chain(&query.outline().vars) {
            // Not the name that is just being typed.
            if var.name.range.end != offset {
                self.variable('a', var);
            }
        }
    }

    fn variable(&mut self, group: char, var: &Var) {
        let kind = if var.kind == VarKind::Field { kind::FIELD } else { kind::VARIABLE };
        let detail = match &var.alias {
            Some(alias) => format!("{} IN {alias}", var.kind.label()),
            None => var.kind.label().to_string(),
        };
        self.add(group, &var.name.text, kind, &detail, None);
    }

    fn statements(&mut self) {
        if self.snippets {
            for (word, label, insert) in SNIPPETS {
                self.item('d', label, word, kind::SNIPPET, "", "", Some((*insert).to_string()));
            }
        }
        for word in STATEMENTS {
            self.add('e', word, kind::KEYWORD, "", None);
        }
        let query = self.query;
        let own = std::iter::once(Place::File(query.info));
        for place in own.chain(query.workspace.included(query.key)) {
            // Its commands belong to the body of a class.
            if matches!(place, Place::BuiltIn(info) if info.path.ends_with("hbclass.ch")) {
                continue;
            }
            for rule in place.info().outline.rules.iter().filter(|r| r.is_command) {
                if !rule.words.is_empty() && !rule.words.starts_with("__") {
                    self.item('f', &rule.words, &rule.words, kind::KEYWORD, &rule.pattern, "", None);
                }
            }
        }
    }

    /// Words of the commands that begin as the statement at the cursor.
    fn clause_words(&mut self, count: usize) {
        let query = self.query;
        let s = query.toks();
        let first = s.list[..count].iter().rposition(|t| matches!(t.kind, TokenKind::Newline | TokenKind::Directive));
        let first = first.map_or(0, |i| i + 1);
        let word = if s.kind(first) == Some(TokenKind::At) { "@" } else { s.word(first) };
        if word.is_empty() {
            return;
        }
        let own = std::iter::once(Place::File(query.info));
        for place in own.chain(query.workspace.included(query.key)) {
            for rule in place.info().outline.rules.iter().filter(|r| r.is_command) {
                let mut words = rule.pattern.split(|c: char| c != '@' && c != '_' && !c.is_ascii_alphanumeric());
                if !words.next().is_some_and(|w| w.eq_ignore_ascii_case(word)) {
                    continue;
                }
                // Markers `<name>` are not words of the command.
                let mut depth = 0;
                let mut clause = String::new();
                for c in rule.pattern[word.len()..].chars().chain([' ']) {
                    match c {
                        '<' => depth += 1,
                        '>' => depth -= 1,
                        _ if depth == 0 && (c == '_' || c.is_ascii_alphabetic()) => {
                            clause.push(c);
                            continue;
                        }
                        _ => {}
                    }
                    if clause.len() > 1 && clause.bytes().all(|b| !b.is_ascii_lowercase()) {
                        self.add('g', &clause, kind::KEYWORD, "", None);
                    }
                    clause.clear();
                }
            }
        }
    }

    fn functions(&mut self) {
        let query = self.query;
        let own = &query.info.path;
        let mut places: Vec<Place<'_>> = vec![Place::File(query.info)];
        places.extend(query.workspace.program(query.key).into_iter().map(Place::File));
        places.extend(query.workspace.included(query.key));
        for place in places {
            let info = place.info();
            let is_own = info.path == *own;
            let file = info.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            for function in &info.outline.functions {
                if function.class.is_none() && (is_own || !function.is_static) {
                    self.function(if is_own { 'b' } else { 'c' }, function, &file);
                }
            }
        }
        let internal = self.typed.starts_with('_');
        for function in crate::functions::all() {
            if internal || !function.name.starts_with('_') {
                let insert = self.call(function.name, !function.params.is_empty());
                let detail = format!("{} -> {}", function.signature, function.result);
                self.item('i', function.name, function.name, kind::FUNCTION, &detail, function.description, insert);
            }
        }
        for info in library() {
            for function in &info.outline.functions {
                let public = function.class.is_none() && !function.is_static;
                if public && (internal || !function.name.text.starts_with('_')) {
                    self.function('i', function, "rHarbour");
                }
            }
        }
    }

    fn function(&mut self, group: char, function: &Function, from: &str) {
        let name = &function.name.text;
        let insert = self.call(name, !function.params.is_empty());
        let detail = format!("{}  ({from})", function.signature());
        self.item(group, name, name, kind::FUNCTION, &detail, &function.doc, insert);
    }

    fn classes(&mut self, call: bool) {
        for place in self.query.class_places() {
            for class in &place.info().outline.classes {
                let name = &class.name.text;
                let insert = if call { self.call(name, false) } else { None };
                self.item('c', name, name, kind::CLASS, "class", &class.doc, insert);
            }
        }
    }

    fn defines(&mut self) {
        let query = self.query;
        let own = std::iter::once(Place::File(query.info));
        for place in own.chain(query.workspace.included(query.key)) {
            for define in &place.info().outline.defines {
                let name = &define.name.text;
                // Guards of headers and constants of the implementation.
                if define.value.is_empty() || name.starts_with('_') && !self.typed.starts_with('_') {
                    continue;
                }
                let detail = crate::features::define_text(define);
                self.item('g', name, name, kind::CONSTANT, &detail, &define.doc, None);
            }
        }
    }

    /// Members after a colon.
    fn members(&mut self, colon: usize, offset: usize) {
        let query = self.query;
        let chain = query.toks().receiver(colon);
        let function = query.outline().function_at(offset);
        match query.class_of(&chain, function, offset) {
            Some(class) => {
                for (_, owner, member) in query.members(class) {
                    let inherited = !std::ptr::eq(owner, class.1);
                    self.member(if inherited { 'b' } else { 'a' }, &owner.name.text, member);
                }
            }
            None => {
                for place in query.class_places() {
                    for class in &place.info().outline.classes {
                        for member in &class.members {
                            self.member('c', &class.name.text, member);
                        }
                    }
                }
            }
        }
    }

    fn member(&mut self, group: char, class: &str, member: &Member) {
        let name = &member.name.text;
        if name.starts_with('_') && !self.typed.starts_with('_') {
            return;
        }
        let insert = if member.is_method { self.call(name, !member.params.is_empty()) } else { None };
        let kind = if member.is_method { kind::METHOD } else { kind::FIELD };
        let detail = format!("{class}: {}", member.text);
        self.item(group, name, name, kind, &detail, &member.doc, insert);
    }

    /// Fields after `alias->`: the declared ones and those the program
    /// uses with an alias.
    fn fields(&mut self, alias: &str) {
        let query = self.query;
        let is_memvar = ["M", "MEMVAR"].iter().any(|m| m.eq_ignore_ascii_case(alias));
        let vars = query.outline().functions.iter().flat_map(|f| &f.vars).chain(&query.outline().vars);
        for var in vars {
            let fits = match var.kind {
                VarKind::Field => {
                    !is_memvar && (alias.eq_ignore_ascii_case("FIELD") || var.alias.as_deref().map_or(true, |a| a.eq_ignore_ascii_case(alias)))
                }
                VarKind::Private | VarKind::Public | VarKind::Memvar => is_memvar,
                _ => false,
            };
            if fits {
                self.variable('a', var);
            }
        }
        if is_memvar {
            return;
        }
        let s = query.toks();
        let general = alias.is_empty() || alias.eq_ignore_ascii_case("FIELD");
        for i in 2..s.list.len() {
            if s.kind(i - 1) != Some(TokenKind::Arrow) || s.word(i).is_empty() || s.kind(i + 1) == Some(TokenKind::LParen) {
                continue;
            }
            let of = s.word(i - 2);
            let same = of.eq_ignore_ascii_case(alias) || of.eq_ignore_ascii_case("FIELD") || general;
            let is_typed = crate::scan::range(&s.list[i]).start == self.range.start;
            if same && !is_typed && !["M", "MEMVAR"].iter().any(|m| m.eq_ignore_ascii_case(of)) {
                self.add('b', s.word(i), kind::FIELD, of, None);
            }
        }
    }
}

/// Keywords of a snippet in lower case; names to fill in stay.
fn lower_words(snippet: &str) -> String {
    let mut result = String::new();
    let mut depth = 0;
    for c in snippet.chars() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        result.push(if depth > 0 { c } else { c.to_ascii_lowercase() });
    }
    result
}
