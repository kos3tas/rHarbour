//! Preprocessor compatible with the xHarbour preprocessor.
//!
//! It reads the token stream of the lexer, carries out directives
//! (`#define`, `#if…`, `#include`, `#command`, `#translate`, …) and rewrites
//! statements by the rules. The standard rules (`std.ch`) are built in, as in
//! the xHarbour compiler. Behaviour follows `source/pp/ppcore.c`; see
//! `docs/compatibility.md` for the differences.

mod calc;
mod engine;
mod rule;
mod tok;

use rharbour_diagnostics::{Diagnostic, Diagnostics};
use rharbour_lexer::{lex, lex_range, Mode, Token, TokenKind, TokenStream, SOURCE_TEXT};
use rharbour_source::{FileId, SourceMap, Span};
use rule::Rule;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use tok::{tokens_text, value_cmp, Cmp, Tok, BLOCK_LINE};

/// The built-in standard rules, with the Set() specifiers of set.ch first
/// (xHarbour's std.ch includes set.ch as well).
pub const STD_CH: &str = concat!(include_str!("include/set.ch"), include_str!("std.ch"));

/// Standard headers built into the compiler, used when no file of the
/// name is found on the include path.
const BUILTIN_HEADERS: &[(&str, &str)] = &[
    ("fileio.ch", include_str!("include/fileio.ch")),
    ("dbstruct.ch", include_str!("include/dbstruct.ch")),
    ("directry.ch", include_str!("include/directry.ch")),
    ("dbinfo.ch", include_str!("include/dbinfo.ch")),
    ("pscript.ch", include_str!("include/pscript.ch")),
    ("ct.ch", include_str!("include/ct.ch")),
    ("ctcom.ch", include_str!("include/ctcom.ch")),
    ("ctdisk.ch", include_str!("include/ctdisk.ch")),
    ("cterror.ch", include_str!("include/cterror.ch")),
    ("ctscan.ch", include_str!("include/ctscan.ch")),
    ("ctvideo.ch", include_str!("include/ctvideo.ch")),
    ("hbdyn.ch", include_str!("include/hbdyn.ch")),
    ("hbole.ch", include_str!("include/hbole.ch")),
    ("vt.ch", include_str!("include/vt.ch")),
    ("oleerr.ch", include_str!("include/oleerr.ch")),
    ("dll.ch", include_str!("include/dll.ch")),
    ("hbdll.ch", include_str!("include/hbdll.ch")),
    ("hbdll.h", include_str!("include/hbdll.h")),
    ("hbmemvar.ch", include_str!("include/hbmemvar.ch")),
    ("hbcom.ch", include_str!("include/hbcom.ch")),
    ("hbsxdef.ch", include_str!("include/hbsxdef.ch")),
    ("inkey.ch", include_str!("include/inkey.ch")),
    ("box.ch", include_str!("include/box.ch")),
    ("setcurs.ch", include_str!("include/setcurs.ch")),
    ("color.ch", include_str!("include/color.ch")),
    ("achoice.ch", include_str!("include/achoice.ch")),
    ("error.ch", include_str!("include/error.ch")),
    ("getexit.ch", include_str!("include/getexit.ch")),
    ("hboo.ch", include_str!("include/hboo.ch")),
    ("hbclass.ch", include_str!("include/hbclass.ch")),
    ("tbrowse.ch", include_str!("include/tbrowse.ch")),
    ("ftmenuto.ch", include_str!("include/ftmenuto.ch")),
    ("hblog.ch", include_str!("include/hblog.ch")),
    ("hblogdef.ch", include_str!("include/hblogdef.ch")),
    ("ttable.ch", include_str!("include/ttable.ch")),
    ("ord.ch", include_str!("include/ord.ch")),
    ("simpleio.ch", include_str!("include/simpleio.ch")),
    ("cgi.ch", include_str!("include/cgi.ch")),
    ("xhb.ch", include_str!("include/xhb.ch")),
    ("xhbcls.ch", include_str!("include/xhbcls.ch")),
    ("html.ch", include_str!("include/html.ch")),
    ("htmlclrs.ch", include_str!("include/htmlclrs.ch")),
    ("htmlform.ch", include_str!("include/htmlform.ch")),
    ("assert.ch", include_str!("include/assert.ch")),
    ("hbcompat.ch", include_str!("include/hbcompat.ch")),
    ("hbgtinfo.ch", include_str!("include/hbgtinfo.ch")),
    ("memoedit.ch", include_str!("include/memoedit.ch")),
    ("dbedit.ch", include_str!("include/dbedit.ch")),
    ("common.ch", include_str!("include/common.ch")),
    ("button.ch", include_str!("include/button.ch")),
    ("set.ch", include_str!("include/set.ch")),
    ("assocarr.ch", include_str!("include/assocarr.ch")),
    ("hb.ch", include_str!("include/hb.ch")),
    ("hbcomprs.ch", include_str!("include/hbcomprs.ch")),
    ("hbeol.ch", include_str!("include/hbeol.ch")),
    ("hbextcdp.ch", include_str!("include/hbextcdp.ch")),
    ("hbextern.ch", include_str!("include/hbextern.ch")),
    ("hbextlng.ch", include_str!("include/hbextlng.ch")),
    ("hbhash.ch", include_str!("include/hbhash.ch")),
    ("hblang.ch", include_str!("include/hblang.ch")),
    ("hbmemory.ch", include_str!("include/hbmemory.ch")),
    ("hbhrb.ch", include_str!("include/hbhrb.ch")),
    ("hbsocket.ch", include_str!("include/hbsocket.ch")),
    ("hbthread.ch", include_str!("include/hbthread.ch")),
    ("hbtrace.ch", include_str!("include/hbtrace.ch")),
    ("hbsetup.ch", include_str!("include/hbsetup.ch")),
    ("hbsix.ch", include_str!("include/hbsix.ch")),
    ("hbver.ch", include_str!("include/hbver.ch")),
    ("hbmzip.ch", include_str!("include/hbmzip.ch")),
    ("hbzlib.ch", include_str!("include/hbzlib.ch")),
    ("rddsys.ch", include_str!("include/rddsys.ch")),
];

/// Most rule substitutions in one statement (`HB_PP_MAX_CYCLES`).
const MAX_CYCLES: usize = 4096;
/// Most substitutions at one place (`HB_PP_MAX_REPATS`), plus the rule count.
const MAX_REPEATS: usize = 128;
/// Longest statement a substitution may produce.
const MAX_STATEMENT_TOKENS: usize = 1 << 16;
/// Deepest `#include` nesting.
const MAX_INCLUDE_DEPTH: usize = 64;

/// `iCondCompile` bits: the current branch is off, or the whole block is.
const COND_ELSE: u8 = 1;
const COND_DISABLE: u8 = 2;

#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Directories searched by `#include` after the including file's one.
    pub include_paths: Vec<PathBuf>,
    /// `-D` definitions: name and optional value.
    pub defines: Vec<(String, Option<String>)>,
    /// Header files read before every source, after the built-in `std.ch`
    /// (`-u+<file>` of the Harbour compiler).
    pub headers: Vec<PathBuf>,
    /// Headers kept in memory, name and text, used when no file of the name
    /// is found.
    pub texts: Vec<(String, String)>,
}

#[derive(Debug, Default)]
pub struct Output {
    pub stream: TokenStream,
    /// Texts of `#stdout` and `#message`, in order.
    pub messages: Vec<String>,
    /// Files read by `#include` and the directives that asked for them.
    pub includes: Vec<(FileId, Span)>,
}

/// Names and texts of the headers built into the compiler, without `std.ch`.
pub fn builtin_headers() -> impl Iterator<Item = (&'static str, &'static str)> {
    BUILTIN_HEADERS.iter().copied()
}

/// Preprocesses the file `main` and the files it includes.
pub fn preprocess(
    sources: &mut SourceMap,
    main: FileId,
    options: &Options,
    diagnostics: &mut Diagnostics,
) -> Output {
    let mut pp = Pp {
        sources,
        diags: diagnostics,
        options,
        defines: Vec::new(),
        translates: Vec::new(),
        commands: Vec::new(),
        cond: 0,
        cond_stack: Vec::new(),
        out: Vec::new(),
        messages: Vec::new(),
        includes: Vec::new(),
        depth: 0,
        cycle: 0,
    };
    pp.predefine(main);
    let std_id = pp.sources.add("std.ch", STD_CH);
    pp.file(std_id);
    for path in &options.headers {
        let name = path.to_string_lossy();
        let text = match pp.header_text(&name) {
            Some(text) if !path.is_file() => Some(text.to_string()),
            _ => None,
        };
        let loaded = match text {
            Some(text) => Ok(pp.sources.add(&*name, text)),
            None => pp.sources.load(path),
        };
        match loaded {
            Ok(id) => pp.file(id),
            Err(e) => pp.diags.push(Diagnostic::error("E0001", e.to_string())),
        }
        pp.cond = 0;
        pp.cond_stack.clear();
    }
    pp.cond = 0;
    pp.cond_stack.clear();
    pp.out.clear();
    pp.file(main);
    let end = pp.sources.file(main).text().len() as u32;
    pp.finish(Span::new(main, end, end))
}

struct Pp<'a> {
    sources: &'a mut SourceMap,
    diags: &'a mut Diagnostics,
    options: &'a Options,
    /// Most recent last.
    defines: Vec<(String, Rule)>,
    translates: Vec<Rule>,
    commands: Vec<Rule>,
    cond: u8,
    cond_stack: Vec<u8>,
    out: Vec<Tok>,
    messages: Vec<String>,
    includes: Vec<(FileId, Span)>,
    depth: usize,
    /// Substitutions in the current statement.
    cycle: usize,
}

/// Leading whitespace of the token at `start`, counted from the end of the
/// previous token (or the line start).
fn spaces_before(text: &str, from: usize, start: usize) -> u16 {
    let mut spaces: u16 = 0;
    for b in text.as_bytes()[from..start].iter() {
        match b {
            b' ' => spaces = spaces.saturating_add(1),
            b'\t' => spaces = spaces.saturating_add(4),
            b'\n' => spaces = 0,
            _ => {}
        }
    }
    spaces
}

impl Pp<'_> {
    fn error(&mut self, code: &'static str, message: impl Into<String>, span: Span) {
        self.diags
            .push(Diagnostic::error(code, message).with_span(span));
    }

    fn warning(&mut self, code: &'static str, message: impl Into<String>, span: Span) {
        self.diags
            .push(Diagnostic::warning(code, message).with_span(span));
    }

    // ----- predefined names --------------------------------------------

    fn predefine(&mut self, main: FileId) {
        let file_name = self.sources.file(main).path().display().to_string();
        let (date, time) = now();
        let platform = if cfg!(windows) {
            "WINDOWS"
        } else if cfg!(target_os = "macos") {
            "DARWIN"
        } else {
            "LINUX"
        };
        let mut defs: Vec<(String, String)> = vec![
            ("__XHARBOUR__".into(), "0x0132".into()),
            ("__HARBOUR__".into(), "0x0132".into()),
            ("__RHARBOUR__".into(), "0x0020".into()),
            (format!("__PLATFORM__{platform}"), "\"\"".into()),
            ("__DATE__".into(), format!("\"{date}\"")),
            ("__TIME__".into(), format!("\"{time}\"")),
            ("__FILE__".into(), tok::quote(&file_name)),
            ("__PRG__".into(), "1".into()),
        ];
        if cfg!(unix) {
            defs.push(("__PLATFORM__UNIX".into(), "\"\"".into()));
        }
        let size = std::mem::size_of::<usize>().to_string();
        defs.push((
            format!("__ARCH{}BIT__", size.parse::<usize>().unwrap() * 8),
            size.clone(),
        ));
        if cfg!(target_endian = "little") {
            defs.push(("__LITTLE_ENDIAN__".into(), size));
        } else {
            defs.push(("__BIG_ENDIAN__".into(), size));
        }
        for (name, value) in &self.options.defines {
            defs.push((name.clone(), value.clone().unwrap_or_default()));
        }
        let text: String = defs
            .iter()
            .map(|(name, value)| format!("#define {name} {value}\n"))
            .collect();
        let id = self.sources.add("<predefined>", text);
        self.file(id);
    }

    // ----- files --------------------------------------------------------

    fn file(&mut self, id: FileId) {
        // TEXT … ENDTEXT blocks are raw lines: the parts between them are
        // lexed on their own.
        let blocks = text_blocks(self.sources.file(id).text());
        let mut from = 0;
        for block in blocks {
            let tokens = {
                let text = self.sources.file(id).text();
                lex_range(id, text, from, block.header.0, Mode::Source, self.diags)
            };
            self.statements(id, &tokens);
            if self.cond == 0 {
                if block.pragma {
                    self.stream_block(id, &block);
                } else {
                    self.text_block(id, &block);
                }
            }
            from = block.end;
        }
        let tokens = {
            let text = self.sources.file(id).text();
            lex_range(id, text, from, text.len(), Mode::Source, self.diags)
        };
        self.statements(id, &tokens);
    }

    /// Emits a TEXT block (Clipper's `TEXT` command, xHarbour's
    /// `text <line>, <end>`): a call of the line function for each line,
    /// then the end call.
    fn text_block(&mut self, id: FileId, block: &TextBlock) {
        let (code, header_span) = {
            let text = self.sources.file(id).text();
            let header = text[block.header.0..block.header.1].trim();
            let rest = header[4..].trim();
            let words: Vec<&str> = rest.split_whitespace().collect();
            let upper = |i: usize| words.get(i).map(|w| w.to_ascii_uppercase());
            let target = |expr: &str| {
                let expr = expr.trim();
                if expr.starts_with(['"', '\'', '(', '[']) {
                    expr.to_string()
                } else {
                    tok::quote(expr)
                }
            };
            let (begin, line, end): (String, LineCall, String) =
                if rest.is_empty() {
                    (String::new(), Box::new(|l| format!("QOut( {l} )")), "QQOut()".into())
                } else if upper(0).as_deref() == Some("TO") && upper(1).as_deref() == Some("FILE") {
                    let after = &rest[rest.to_ascii_uppercase().find("FILE").unwrap() + 4..];
                    (
                        format!("__TextSave( {} )", target(after)),
                        Box::new(|l| format!("QOut( {l} )")),
                        "__TextRestore()".into(),
                    )
                } else if upper(0).as_deref() == Some("TO")
                    && upper(1).as_deref() == Some("PRINTER")
                {
                    (
                        "__TextSave( \"PRINTER\" )".into(),
                        Box::new(|l| format!("QOut( {l} )")),
                        "__TextRestore()".into(),
                    )
                } else if upper(0).as_deref() == Some("INTO") {
                    let var = rest[4..].trim().to_string();
                    let begin = format!("{var} := \"\"");
                    (
                        begin,
                        Box::new(move |l| format!("{var} += {l} + hb_eol()")),
                        String::new(),
                    )
                } else {
                    let mut parts = rest.splitn(2, ',');
                    let f = parts.next().unwrap_or("").trim().to_string();
                    let e = parts.next().unwrap_or("").trim().to_string();
                    let end = if e.is_empty() { String::new() } else { format!("{e}()") };
                    (String::new(), Box::new(move |l| format!("{f}( {l} )")), end)
                };
            let mut code = String::new();
            if !begin.is_empty() {
                code.push_str(&begin);
                code.push('\n');
            }
            for raw in text[block.body.0..block.body.1].split_inclusive('\n') {
                let raw = raw.trim_end_matches(['\n', '\r']);
                code.push_str(&line(&text_literal(raw)));
                code.push('\n');
            }
            if !end.is_empty() {
                code.push_str(&end);
                code.push('\n');
            }
            let start = block.header.0 as u32;
            (code, Span::new(id, start, block.header.1 as u32))
        };
        self.generated(code, header_span);
    }

    /// Harbour's `#pragma __text|<line>|<end>|<start>`, `#pragma __stream|…`
    /// and `#pragma __cstream|…` with the lines up to `#pragma __endtext` or
    /// `ENDTEXT`, and `#pragma __streaminclude "file"|…`. `%s` in the code
    /// stands for the text: each line of `__text`, the whole text in the
    /// others (`hb_pp_pragmaStream` in `src/pp/ppcore.c` of Harbour).
    fn stream_block(&mut self, id: FileId, block: &TextBlock) {
        let text = self.sources.file(id).text();
        let header = text[block.header.0..block.header.1].trim_end();
        let start = block.header.0 as u32;
        let span = Span::new(id, start, start + header.len() as u32);
        let (name, rest) = pragma_word(header.trim_start()).expect("checked by text_blocks()");
        let (name, rest) = (name.to_ascii_uppercase(), rest.trim().to_string());
        let body = text[block.body.0..block.body.1].to_string();
        self.stream(id, &name, rest, &body, span);
    }

    fn stream(&mut self, id: FileId, name: &str, mut rest: String, body: &str, span: Span) {
        let escaped = name.starts_with("__CSTREAM");
        let mut literal = String::new();
        if name.ends_with("INCLUDE") {
            let quoted = rest.starts_with(['"', '\'']).then(|| rest[1..].find(&rest[..1])).flatten();
            let Some(end) = quoted else {
                self.error("E4025", "Error in #pragma", span);
                return;
            };
            let file = rest[1..=end].to_string();
            rest = rest[end + 2..].trim().to_string();
            let Some(path) = self.find_include(id, &file) else {
                self.error("E4019", format!("Can't open #include file: '{file}'"), span);
                return;
            };
            // A text in another encoding than the sources goes in as it is.
            let raw = !escaped && !name.starts_with("__BINARY") && self.sources.load(&path).is_err();
            if raw || name.starts_with("__BINARY") {
                match std::fs::read(&path) {
                    Ok(bytes) => {
                        for byte in bytes {
                            match byte {
                                b' '..=b'~' if !matches!(byte, b'"' | b'\\') => {
                                    literal.push(char::from(byte))
                                }
                                _ => literal.push_str(&format!("\\{byte:03o}")),
                            }
                        }
                    }
                    Err(e) => {
                        let message = format!("Can't open #include file: '{file}' ({e})");
                        self.error("E4019", message, span);
                        return;
                    }
                }
            } else {
                match self.sources.load(&path) {
                    Ok(file) => {
                        escape_text(self.sources.file(file).text(), escaped, &mut literal)
                    }
                    Err(e) => {
                        let message = format!("Can't open #include file: '{file}' ({e})");
                        self.error("E4019", message, span);
                        return;
                    }
                }
            }
        } else if name != "__TEXT" {
            for line in body.lines() {
                escape_text(line, escaped, &mut literal);
                literal.push_str("\\n");
            }
        }
        let mut parts = rest.strip_prefix('|').unwrap_or("").splitn(3, '|').map(str::trim);
        let mut part = || parts.next().unwrap_or("").to_string();
        let (out, end, start) = (part(), part(), part());
        let mut code = String::new();
        let mut add = |statement: &str, literal: Option<&str>| {
            if !statement.is_empty() {
                let literal = literal.map(|l| format!("e\"{l}\"")).unwrap_or_default();
                code.push_str(&statement.replace("%s", &literal));
                code.push('\n');
            }
        };
        add(&start, None);
        if name == "__TEXT" {
            for line in body.lines() {
                let mut literal = String::new();
                escape_text(line, false, &mut literal);
                add(&out, Some(&literal));
            }
            add(&end, None);
        } else {
            add(&out, Some(&literal));
            add(&end, Some(&literal));
        }
        self.generated(code, span);
    }

    /// Preprocesses statements made from a block of text; they stand at its
    /// header.
    fn generated(&mut self, code: String, header_span: Span) {
        let virtual_id = self.sources.add("<text>", code);
        let tokens = {
            let text = self.sources.file(virtual_id).text();
            lex(virtual_id, text, self.diags)
        };
        let mut start = 0;
        while start < tokens.len() {
            let mut end = start;
            while end < tokens.len()
                && !matches!(tokens[end].kind, TokenKind::Newline | TokenKind::Eof)
            {
                end += 1;
            }
            let stmt = &tokens[start..end];
            start = end + 1;
            if stmt.is_empty() {
                continue;
            }
            let mut toks = self.convert(virtual_id, stmt);
            for t in &mut toks {
                t.span = header_span;
            }
            self.statement(toks);
        }
    }

    fn statements(&mut self, id: FileId, tokens: &[Token]) {
        let mut lines = tokens
            .split(|t| matches!(t.kind, TokenKind::Newline | TokenKind::Eof))
            .filter(|line| !line.is_empty());
        while let Some(line) = lines.next() {
            self.line(id, line, &mut lines);
        }
    }

    /// Preprocesses a line, with the lines of the codeblocks it opens.
    fn line<'t>(
        &mut self,
        id: FileId,
        line: &'t [Token],
        lines: &mut dyn Iterator<Item = &'t [Token]>,
    ) {
        if line[0].kind == TokenKind::Directive {
            self.directive(id, line[0]);
            return;
        }
        if self.cond != 0 {
            return;
        }
        let mut toks = self.convert(id, line);
        while opens_block(&toks) {
            let end = toks.last().expect("a block starts").span;
            let end = Span::new(end.file, end.end, end.end);
            toks.push(Tok::new(TokenKind::Newline, BLOCK_LINE, end, 0));
            // The statements are preprocessed on their own.
            let out = std::mem::take(&mut self.out);
            let mut closing = None;
            while let Some(line) = lines.next() {
                if line[0].kind == TokenKind::RBrace && self.cond == 0 {
                    closing = Some(line);
                    break;
                }
                self.line(id, line, lines);
            }
            for mut tok in std::mem::replace(&mut self.out, out) {
                if tok.is(TokenKind::Newline) {
                    tok.text = Rc::from(BLOCK_LINE);
                }
                toks.push(tok);
            }
            match closing {
                Some(line) => toks.extend(self.convert(id, line)),
                // The parser reports the missing `}`.
                None => break,
            }
        }
        self.statement(toks);
    }

    /// Lexer tokens to preprocessor tokens with text and spacing.
    fn convert(&self, id: FileId, tokens: &[Token]) -> Vec<Tok> {
        let text = self.sources.file(id).text();
        let mut prev_end = None;
        tokens
            .iter()
            .map(|t| {
                let start = t.span.start as usize;
                let from =
                    prev_end.unwrap_or_else(|| text[..start].rfind('\n').map_or(0, |p| p + 1));
                prev_end = Some(t.span.end as usize);
                Tok::new(
                    t.kind,
                    &text[start..t.span.end as usize],
                    t.span,
                    spaces_before(text, from, start),
                )
            })
            .collect()
    }

    /// Tokens of a directive after `#`. Lexing problems go to `diags`.
    fn directive_tokens(
        &self,
        id: FileId,
        span: Span,
        mode: Mode,
        diags: &mut Diagnostics,
    ) -> Vec<Tok> {
        let tokens = {
            let text = self.sources.file(id).text();
            lex_range(
                id,
                text,
                span.start as usize + 1,
                span.end as usize,
                mode,
                diags,
            )
        };
        let tokens: Vec<Token> = tokens
            .into_iter()
            .filter(|t| t.kind != TokenKind::Eof)
            .collect();
        // Statement separators inside a directive stay as tokens: `;` in a
        // rule result starts another statement.
        let mut toks = self.convert(id, &tokens);
        while toks.last().is_some_and(|t| t.is(TokenKind::Newline)) {
            toks.pop();
        }
        for (tok, token) in toks.iter_mut().zip(&tokens) {
            if token.kind == TokenKind::Newline {
                tok.text = Rc::from(";");
            }
        }
        toks
    }

    fn directive(&mut self, id: FileId, token: Token) {
        let span = token.span;
        // Rule directives are lexed again in rule mode, so their problems
        // are reported only then; `#include <name>` is read as written.
        let mut lex_diags = Diagnostics::new();
        let toks = self.directive_tokens(id, span, Mode::Directive, &mut lex_diags);
        let quiet = toks.first().is_some_and(|t| {
            t.is(TokenKind::Ident)
                && [
                    "TRANSLATE",
                    "XTRANSLATE",
                    "YTRANSLATE",
                    "COMMAND",
                    "XCOMMAND",
                    "YCOMMAND",
                    "UNTRANSLATE",
                    "XUNTRANSLATE",
                    "YUNTRANSLATE",
                    "UNCOMMAND",
                    "XUNCOMMAND",
                    "YUNCOMMAND",
                    "INCLUDE",
                ]
                .iter()
                .any(|w| value_cmp(&t.text, TokenKind::Ident, w, Cmp::Dbase))
        });
        if !quiet {
            for d in lex_diags.iter() {
                self.diags.push(d.clone());
            }
        }
        let Some(name_tok) = toks.first() else {
            self.error("E4022", "Invalid name follows #", span);
            return;
        };
        if span.start == 0 && name_tok.is(TokenKind::Not) && name_tok.spaces == 0 {
            return; // `#!` script line
        }
        if !name_tok.is(TokenKind::Ident) {
            self.error("E4022", "Invalid name follows #", span);
            return;
        }
        let name = name_tok.text.clone();
        let is = |word: &str| value_cmp(&name, TokenKind::Ident, word, Cmp::Dbase);
        let args = &toks[1..];
        if is("IFDEF") {
            self.if_defined(args, true, span);
        } else if is("IFNDEF") {
            self.if_defined(args, false, span);
        } else if is("IF") {
            let value = self.cond == 0 && self.condition(args, span);
            self.cond_push(value);
        } else if is("ELIF") {
            if self.cond_stack.is_empty() {
                self.error("E4012", "#else does not match #ifdef", span);
            } else if self.cond & COND_DISABLE == 0 {
                if self.cond != 0 {
                    if self.condition(args, span) {
                        self.cond ^= COND_ELSE;
                    }
                } else {
                    self.cond = COND_DISABLE;
                }
            }
        } else if is("ENDIF") {
            match self.cond_stack.pop() {
                Some(cond) => self.cond = cond,
                None => self.error("E4011", "#endif does not match #ifdef", span),
            }
        } else if is("ELSE") {
            if self.cond_stack.is_empty() {
                self.error("E4012", "#else does not match #ifdef", span);
            } else {
                self.cond ^= COND_ELSE;
            }
        } else if is("PRAGMA") {
            // Pragmas control xHarbour compiler switches; none apply yet.
        } else if self.cond != 0 {
            // Inside a false branch.
        } else if is("INCLUDE") {
            self.include(id, args, span);
        } else if value_cmp(&name, TokenKind::Ident, "REQUIRE", Cmp::Std) {
            // Harbour: hbmk2 reads `#require "lib"` to link a package; the
            // compiler ignores it (ppcore.c, hb_pp_directive).
        } else if is("STDOUT") {
            let text = tokens_text(args);
            self.messages.push(text);
        } else if is("ERROR") {
            let text = tokens_text(args);
            self.error("E4014", format!("#error: '{text}'"), span);
        } else if is("DEFINE") {
            self.define(args, span);
        } else if is("UNDEF") {
            match args {
                [name] if name.is(TokenKind::Ident) => {
                    if let Some(i) = self.defines.iter().rposition(|(n, _)| *n == *name.text) {
                        self.defines.remove(i);
                    }
                }
                _ => self.error("E4013", "Error in #undef", span),
            }
        } else if let Some(kind) = rule_directive(&name) {
            self.rule(id, span, kind);
        } else if is("LINE") {
            // Ignored, as in xHarbour.
        } else if is("MESSAGE") {
            if let Some(text) = args.first().filter(|t| t.is(TokenKind::String)) {
                let text = text.value().to_string();
                self.messages.push(text);
            }
        } else {
            self.error("E4022", "Invalid name follows #", span);
        }
    }

    // ----- conditional compilation -------------------------------------

    fn cond_push(&mut self, value: bool) {
        self.cond_stack.push(self.cond);
        self.cond = if self.cond != 0 {
            COND_DISABLE
        } else if value {
            0
        } else {
            COND_ELSE
        };
    }

    fn is_defined(&self, name: &str) -> bool {
        self.defines.iter().any(|(n, _)| n == name)
    }

    fn if_defined(&mut self, args: &[Tok], defined: bool, span: Span) {
        match args {
            [name] if name.is(TokenKind::Ident) => {
                let value = self.cond == 0 && self.is_defined(&name.text) == defined;
                self.cond_push(value);
            }
            _ => self.error("E4010", "Error in #ifdef", span),
        }
    }

    /// Value of an `#if` / `#elif` expression.
    fn condition(&mut self, args: &[Tok], span: Span) -> bool {
        // `defined( NAME )` first, then the defines.
        let mut toks: Vec<Tok> = Vec::new();
        let mut i = 0;
        while i < args.len() {
            let t = &args[i];
            if t.is(TokenKind::Ident)
                && *t.text == *"defined"
                && args.get(i + 1).is_some_and(|t| t.is(TokenKind::LParen))
                && args.get(i + 2).is_some_and(|t| t.is(TokenKind::Ident))
                && args.get(i + 3).is_some_and(|t| t.is(TokenKind::RParen))
            {
                let value = if self.is_defined(&args[i + 2].text) {
                    "1"
                } else {
                    "0"
                };
                toks.push(Tok::new(TokenKind::Int, value, t.span, t.spaces));
                i += 4;
            } else {
                toks.push(t.clone());
                i += 1;
            }
        }
        self.cycle = 0;
        self.process_defines(&mut toks);
        match calc::evaluate(&toks) {
            Some(value) => value != 0,
            None => {
                self.error("E4018", "Error in #if expression", span);
                false
            }
        }
    }

    // ----- #include -----------------------------------------------------

    fn include(&mut self, id: FileId, args: &[Tok], span: Span) {
        let name = match args.first() {
            Some(t) if t.is(TokenKind::String) => Some(t.value().to_string()),
            Some(t) if t.is(TokenKind::Lt) => {
                // The name as written between `<` and `>`.
                let text = &self.sources.file(id).text()[t.span.end as usize..span.end as usize];
                text.find('>')
                    .map(|end| text[..end].trim().to_string())
                    .filter(|name| !name.is_empty())
            }
            _ => None,
        };
        let Some(name) = name else {
            self.error("E4020", "Bad filename in #include", span);
            return;
        };
        if self.depth >= MAX_INCLUDE_DEPTH {
            self.error("E4021", "Too many nested #includes", span);
            return;
        }
        let new_id = match self.find_include(id, &name) {
            Some(path) => match self.sources.load(&path) {
                Ok(new_id) => new_id,
                Err(err) => {
                    self.error(
                        "E4019",
                        format!("Can't open #include file: '{name}' ({err})"),
                        span,
                    );
                    return;
                }
            },
            None if name.eq_ignore_ascii_case("std.ch") => {
                // Already built in; including it again changes nothing.
                return;
            }
            None if self.header_text(&name).is_some() => {
                let text = self.header_text(&name).unwrap_or_default().to_string();
                self.sources.add(&name, text)
            }
            None => match builtin_header(&name) {
                Some((header, text)) => self.sources.add(header, text),
                None => {
                    self.error("E4019", format!("Can't open #include file: '{name}'"), span);
                    return;
                }
            },
        };
        self.includes.push((new_id, span));
        self.depth += 1;
        self.file(new_id);
        self.depth -= 1;
    }

    /// A header kept in memory ([`Options::texts`]).
    fn header_text(&self, name: &str) -> Option<&str> {
        let mut texts = self.options.texts.iter();
        texts.find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, text)| text.as_str())
    }

    fn find_include(&self, id: FileId, name: &str) -> Option<PathBuf> {
        // DOS sources write `..\dir\file.ch`; `/` works on every system.
        let name = name.replace('\\', "/");
        let path = Path::new(&name);
        if path.is_absolute() {
            return path.is_file().then(|| path.to_path_buf());
        }
        let current = self.sources.file(id).path().parent().map(Path::to_path_buf);
        let dirs: Vec<PathBuf> = current
            .into_iter()
            .chain(self.options.include_paths.iter().cloned())
            .collect();
        dirs.iter().map(|dir| dir.join(path)).find(|p| p.is_file()).or_else(|| {
            // Rule of rHarbour: DOS sources name headers in any letter
            // case, so on a case-sensitive file system the name is also
            // looked up ignoring case (`SET.CH` finds `set.ch`).
            dirs.iter()
                .find_map(|dir| rharbour_source::find_ignoring_case(&dir.join(path)))
        })
    }

    // ----- rules --------------------------------------------------------

    fn define(&mut self, args: &[Tok], span: Span) {
        match rule::parse_define(args, span) {
            Ok((name, rule)) => {
                let existing = self.defines.iter().rposition(|(n, _)| *n == name);
                let params_used = rule.markers.iter().any(|m| m.used);
                match existing {
                    Some(i) if !params_used => {
                        self.warning(
                            "W4001",
                            format!("Redefinition or duplicate definition of #define {name}"),
                            span,
                        );
                        self.defines[i].1 = rule;
                    }
                    Some(_) => {
                        self.warning("W4002", format!("Overloaded #define {name}"), span);
                        self.defines.push((name, rule));
                    }
                    None => self.defines.push((name, rule)),
                }
            }
            Err((code, message, at)) => self.error(code, message, at),
        }
    }

    fn rule(&mut self, id: FileId, span: Span, kind: RuleDirective) {
        let mut diags = Diagnostics::new();
        let toks = self.directive_tokens(id, span, Mode::Rule, &mut diags);
        for d in diags.iter() {
            self.diags.push(d.clone());
        }
        self.apply_rule(&toks[1..], kind, span);
    }

    /// Adds a rule or removes one.
    fn apply_rule(&mut self, toks: &[Tok], kind: RuleDirective, span: Span) {
        let rules = if kind.command {
            &mut self.commands
        } else {
            &mut self.translates
        };
        let result = if kind.remove {
            rule::remove_rule(rules, toks, kind.cmp, span)
        } else {
            rule::parse_rule(toks, kind.cmp, span).map(|rule| rules.extend(rule))
        };
        if let Err((code, message, at)) = result {
            self.error(code, message, at);
        }
    }

    // ----- statements ---------------------------------------------------

    /// Preprocesses one statement and writes it out. Results of commands
    /// can hold several statements separated by `;`.
    fn statement(&mut self, toks: Vec<Tok>) {
        let mut pending = vec![toks];
        while let Some(mut toks) = pending.pop() {
            self.cycle = 0;
            loop {
                if let Some(nl) = toks.iter().position(Tok::is_statement_end) {
                    let rest = toks.split_off(nl + 1);
                    toks.pop();
                    pending.push(rest);
                }
                if toks.is_empty() || self.cycle > MAX_CYCLES {
                    break;
                }
                // A rule result can hold directives after `;`, as in
                // xHarbour (`hbclass.ch` defines rules this way).
                if matches!(toks[0].kind, TokenKind::Hash | TokenKind::NotEq)
                    && &*toks[0].text == "#"
                    && toks.get(1).is_some_and(|t| t.is(TokenKind::Ident))
                {
                    self.result_directive(&toks[1..]);
                    toks.clear();
                    break;
                }
                concatenate_keywords(&mut toks);
                if self.process_defines(&mut toks)
                    || self.process_translates(&mut toks)
                    || self.process_command(&mut toks)
                {
                    // A rule that keeps matching its own result can grow the
                    // statement faster than the cycle limit stops it.
                    if toks.len() > MAX_STATEMENT_TOKENS {
                        let span = toks[0].span;
                        let key = toks[0].text.to_string();
                        self.cyclic("E4017", "command", key, span);
                        toks.clear();
                    }
                    continue;
                }
                break;
            }
            join_brackets(&mut toks);
            split_arrows(&mut toks);
            if !toks.is_empty() {
                let end = toks.last().unwrap().span;
                self.out.extend(toks);
                self.out.push(Tok::new(
                    TokenKind::Newline,
                    "\n",
                    Span::new(end.file, end.end, end.end),
                    0,
                ));
            }
        }
    }

    /// A directive written by a rule result: `#define`, `#undef` and the
    /// rule directives. Others are ignored.
    fn result_directive(&mut self, toks: &[Tok]) {
        let span = toks[0].span;
        let name = toks[0].text.clone();
        let is = |word: &str| value_cmp(&name, TokenKind::Ident, word, Cmp::Dbase);
        let args = &toks[1..];
        if is("DEFINE") {
            self.define(args, span);
        } else if is("UNDEF") {
            if let [name] = args {
                if let Some(i) = self.defines.iter().rposition(|(n, _)| *n == *name.text) {
                    self.defines.remove(i);
                }
            }
        } else if let Some(kind) = rule_directive(&name) {
            self.apply_rule(args, kind, span);
        } else if is("PRAGMA") {
            // `#pragma __streaminclude <(file)> | …` in a command.
            if let Some(word) = args.first().map(|t| t.text.to_ascii_uppercase()) {
                if word.ends_with("STREAMINCLUDE") {
                    self.stream(span.file, &word, tokens_text(&args[1..]), "", span);
                }
            }
        }
    }

    fn cyclic(&mut self, code: &'static str, what: &str, key: String, span: Span) {
        self.cycle = MAX_CYCLES + 1;
        self.error(
            code,
            format!("Circularity detected in #{what}: '{key}'"),
            span,
        );
    }

    fn process_defines(&mut self, toks: &mut Vec<Tok>) -> bool {
        let mut changed = false;
        let mut start = 0;
        loop {
            let mut repeat = false;
            let mut first_failure = None;
            let mut here = 0;
            let mut i = start;
            while i < toks.len() {
                let mut replaced = false;
                let span_here = toks[i].span;
                if toks[i].is(TokenKind::Ident) {
                    let name = toks[i].text.clone();
                    let mut any = false;
                    for (n, rule) in self.defines.iter().rev() {
                        if **n != *name {
                            continue;
                        }
                        any = true;
                        if let Some(m) = engine::pattern_cmp(rule, toks, i, false) {
                            let result = engine::substitute(rule, toks, i, &m);
                            toks.splice(i..m.end, result);
                            replaced = true;
                            break;
                        }
                    }
                    if any && !replaced && first_failure.is_none() {
                        first_failure = Some(i);
                    }
                }
                if replaced {
                    let span = toks.get(i).map_or(span_here, |t| t.span);
                    changed = true;
                    repeat = true;
                    self.cycle += 1;
                    here += 1;
                    if self.cycle > MAX_CYCLES || here > MAX_REPEATS + self.defines.len() {
                        self.cyclic("E4015", "define", name_at(toks, i), span);
                        return true;
                    }
                    continue;
                }
                here = 0;
                i += 1;
            }
            match first_failure {
                Some(f) if repeat => start = f,
                _ => break,
            }
        }
        changed
    }

    fn process_translates(&mut self, toks: &mut Vec<Tok>) -> bool {
        let mut changed = false;
        loop {
            let mut repeat = false;
            let mut here = 0;
            let mut i = 0;
            while i < toks.len() {
                let found =
                    self.translates.iter().rev().find_map(|rule| {
                        engine::pattern_cmp(rule, toks, i, false).map(|m| (rule, m))
                    });
                if let Some((rule, m)) = found {
                    let key = rule.key();
                    let result = engine::substitute(rule, toks, i, &m);
                    let span = toks[i].span;
                    toks.splice(i..m.end, result);
                    changed = true;
                    repeat = true;
                    self.cycle += 1;
                    here += 1;
                    if self.cycle > MAX_CYCLES || here > MAX_REPEATS + self.translates.len() {
                        self.cyclic("E4016", "translate", key, span);
                        return true;
                    }
                    continue;
                }
                here = 0;
                i += 1;
            }
            if !repeat {
                break;
            }
        }
        changed
    }

    fn process_command(&mut self, toks: &mut Vec<Tok>) -> bool {
        let found = self
            .commands
            .iter()
            .rev()
            .find_map(|rule| engine::pattern_cmp(rule, toks, 0, true).map(|m| (rule, m)));
        let Some((rule, m)) = found else {
            return false;
        };
        let key = rule.key();
        let result = engine::substitute(rule, toks, 0, &m);
        let span = toks[0].span;
        *toks = result;
        self.cycle += 1;
        if self.cycle > MAX_CYCLES {
            self.cyclic("E4017", "command", key, span);
        }
        true
    }

    fn finish(self, eof: Span) -> Output {
        let mut stream = TokenStream::default();
        for tok in &self.out {
            let source = self.sources.snippet_checked(tok.span);
            let text = if source == Some(&*tok.text) || tok.is(TokenKind::Newline) {
                SOURCE_TEXT
            } else {
                stream.texts.push(tok.text.to_string());
                (stream.texts.len() - 1) as u32
            };
            stream.tokens.push(Token {
                kind: tok.kind,
                span: tok.span,
                text,
            });
        }
        stream.tokens.push(Token::new(TokenKind::Eof, eof));
        Output {
            includes: self.includes,
            stream,
            messages: self.messages,
        }
    }
}

/// A directive that adds or removes a rule.
#[derive(Clone, Copy)]
struct RuleDirective {
    cmp: Cmp,
    command: bool,
    remove: bool,
}

/// `#[x|y][un]command`, `#[x|y][un]translate`.
fn rule_directive(name: &str) -> Option<RuleDirective> {
    const NAMES: [(&str, Cmp, bool); 6] = [
        ("COMMAND", Cmp::Dbase, true),
        ("XCOMMAND", Cmp::Std, true),
        ("YCOMMAND", Cmp::Case, true),
        ("TRANSLATE", Cmp::Dbase, false),
        ("XTRANSLATE", Cmp::Std, false),
        ("YTRANSLATE", Cmp::Case, false),
    ];
    let upper = name.to_ascii_uppercase();
    let (adds, remove) = match (upper.strip_prefix("UN"), upper.get(..3)) {
        (Some(rest), _) => (rest.to_string(), true),
        (_, Some("XUN" | "YUN")) => (format!("{}{}", &upper[..1], &upper[3..]), true),
        _ => (upper, false),
    };
    NAMES
        .iter()
        .find(|(word, ..)| value_cmp(&adds, TokenKind::Ident, word, Cmp::Dbase))
        .map(|&(_, cmp, command)| RuleDirective {
            cmp,
            command,
            remove,
        })
}

/// Whether a line ends with the parameters of a codeblock, whose
/// statements follow on lines of their own: `{|x, y|`.
fn opens_block(toks: &[Tok]) -> bool {
    let [start @ .., last] = toks else {
        return false;
    };
    let open = start.iter().rposition(|t| t.is(TokenKind::Pipe));
    last.is(TokenKind::Pipe)
        && open.is_some_and(|i| i > 0 && start[i - 1].is(TokenKind::LBrace))
}

fn name_at(toks: &[Tok], i: usize) -> String {
    toks.get(i).map_or(String::new(), |t| t.text.to_string())
}

/// Joins a keyword with a keyword written right after it (`<x>Func`).
fn concatenate_keywords(toks: &mut Vec<Tok>) {
    let mut i = 0;
    while i + 1 < toks.len() {
        if toks[i].is(TokenKind::Ident)
            && toks[i + 1].is(TokenKind::Ident)
            && toks[i + 1].spaces == 0
        {
            let next = toks.remove(i + 1);
            let joined = format!("{}{}", toks[i].text, next.text);
            toks[i].text = joined.into();
            toks[i].span = tok::join(toks[i].span, next.span);
        } else {
            i += 1;
        }
    }
}

/// Current date (`YYYYMMDD`) and time (`HH:MM:SS`) in UTC; xHarbour uses
/// local time.
fn now() -> (String, String) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (
        format!("{year:04}{month:02}{day:02}"),
        format!("{:02}:{:02}:{:02}", rem / 3600, rem % 3600 / 60, rem % 60),
    )
}

/// A built-in standard header by its name, in any letter case.
fn builtin_header(name: &str) -> Option<(&'static str, &'static str)> {
    BUILTIN_HEADERS
        .iter()
        .copied()
        .find(|(header, _)| header.eq_ignore_ascii_case(name))
}


#[cfg(test)]
mod tests;


/// The call that a line of a TEXT block becomes.
type LineCall = Box<dyn Fn(&str) -> String>;

/// A TEXT block of a source: the byte ranges of its header line and its
/// body, and where the line after ENDTEXT starts.
struct TextBlock {
    header: (usize, usize),
    body: (usize, usize),
    end: usize,
    /// A `#pragma __text` … block of Harbour instead.
    pragma: bool,
}

/// The first word of a line, upper case.
fn first_word(line: &str) -> String {
    line.trim_start()
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .next()
        .unwrap_or("")
        .to_ascii_uppercase()
}

/// Finds the TEXT blocks: a line that is `TEXT` alone, `TEXT TO …`,
/// `TEXT INTO …` or xHarbour's `text <f>, <f>`, up to a line that starts
/// with ENDTEXT.
fn text_blocks(text: &str) -> Vec<TextBlock> {
    let mut blocks = Vec::new();
    let mut pos = 0;
    let mut in_comment = false;
    let mut continues = false;
    while pos < text.len() {
        let line_end = text[pos..].find('\n').map_or(text.len(), |n| pos + n + 1);
        let line = &text[pos..line_end];
        // Lines inside a block comment are not commands.
        if in_comment {
            if line.contains("*/") {
                in_comment = false;
            }
            pos = line_end;
            continue;
        }
        if let Some(open) = line.find("/*") {
            if !line[open..].contains("*/") {
                in_comment = true;
            }
        }
        let trimmed = line.trim();
        // `#pragma __cstream | c := %s`: everything up to the closing line
        // is text.
        let continued = std::mem::replace(&mut continues, trimmed.ends_with(';'));
        if trimmed.starts_with('#') && !continued {
            if let Some((name, _)) = pragma_word(trimmed) {
                let name = name.to_ascii_uppercase();
                let include = name.ends_with("STREAMINCLUDE");
                if include || matches!(name.as_str(), "__TEXT" | "__STREAM" | "__CSTREAM") {
                    let (body_end, end) = if include {
                        (line_end, line_end)
                    } else {
                        text_end(text, line_end, |line| {
                            first_word(line) == "ENDTEXT"
                                || pragma_word(line.trim())
                                    .is_some_and(|(w, _)| w.eq_ignore_ascii_case("__endtext"))
                        })
                    };
                    blocks.push(TextBlock {
                        header: (pos, line_end),
                        body: (line_end, body_end),
                        end,
                        pragma: true,
                    });
                    pos = end;
                    continue;
                }
            }
        }
        let is_header = first_word(trimmed) == "TEXT" && {
            let rest = trimmed[4..].trim();
            let next = first_word(rest);
            rest.is_empty()
                || next == "TO"
                || next == "INTO"
                || is_text_functions(rest)
        } && !trimmed[4..].trim_start().starts_with([':', '=', '(', '[', '-', '+']);
        if !is_header {
            pos = line_end;
            continue;
        }
        let body_start = line_end;
        let (body_end, end) = text_end(text, body_start, |line| first_word(line) == "ENDTEXT");
        blocks.push(TextBlock {
            header: (pos, line_end),
            body: (body_start, body_end),
            end,
            pragma: false,
        });
        pos = end;
    }
    blocks
}

/// The start and the end of the line that closes a block of text, or the end
/// of the file.
fn text_end(text: &str, from: usize, closes: impl Fn(&str) -> bool) -> (usize, usize) {
    let mut scan = from;
    while scan < text.len() {
        let next_end = text[scan..].find('\n').map_or(text.len(), |n| scan + n + 1);
        if closes(&text[scan..next_end]) {
            return (scan, next_end);
        }
        scan = next_end;
    }
    (text.len(), text.len())
}

/// The word after `#pragma` and the rest of the line.
fn pragma_word(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix('#')?.trim_start();
    let word = rest.get(..6).filter(|w| w.eq_ignore_ascii_case("pragma"))?;
    let rest = rest[word.len()..].trim_start();
    let end = rest
        .find(|c: char| c != '_' && !c.is_ascii_alphanumeric())
        .unwrap_or(rest.len());
    (end > 0).then(|| rest.split_at(end))
}

/// Writes text into an `e"…"` literal. With `escaped`, escape sequences of
/// the text itself (`\n`) stay in force.
fn escape_text(text: &str, escaped: bool, out: &mut String) {
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if escaped && chars.peek().is_some_and(|c| !matches!(c, '\r' | '\n')) => {
                out.push('\\');
                out.extend(chars.next());
            }
            '\\' | '"' => {
                out.push('\\');
                out.push(c);
            }
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\0' => out.push_str("\\000"),
            _ => out.push(c),
        }
    }
}

/// `{ key => value }` written by a rule: `=>` is one token only in rules, the
/// parser reads two.
fn split_arrows(toks: &mut Vec<Tok>) {
    while let Some(i) = toks.iter().position(|t| t.is(TokenKind::RuleArrow)) {
        let (span, spaces) = (toks[i].span, toks[i].spaces);
        let pair = [
            Tok::new(TokenKind::Eq, "=", span, spaces),
            Tok::new(TokenKind::Gt, ">", span, 0),
        ];
        toks.splice(i..=i, pair);
    }
}

/// `[text]` whose bracket came to a place where no index can stand, such as
/// the value of `#define X [a "b" c]` or `RETURN [text]`, is a string
/// (`hb_pp_tokenToString`, called by `complex.c` of Harbour).
fn join_brackets(toks: &mut Vec<Tok>) {
    let mut i = 0;
    while i < toks.len() {
        if toks[i].is(TokenKind::LBracket) && opens_string(toks, i) {
            let close = toks[i + 1..].iter().position(|t| t.is(TokenKind::RBracket));
            if let Some(close) = close.map(|n| i + 1 + n) {
                let mut text = String::from("[");
                for tok in &toks[i + 1..=close] {
                    text.extend(std::iter::repeat(' ').take(tok.spaces.into()));
                    text.push_str(&tok.text);
                }
                let span = tok::join(toks[i].span, toks[close].span);
                let spaces = toks[i].spaces;
                toks.splice(i..=close, [Tok::new(TokenKind::String, text, span, spaces)]);
            }
        }
        i += 1;
    }
}

/// Whether `[` at `at` follows an operator, an opening bracket or a word of
/// a statement that takes a value.
fn opens_string(toks: &[Tok], at: usize) -> bool {
    use TokenKind::*;
    let Some(before) = at.checked_sub(1).map(|i| &toks[i]) else {
        return false;
    };
    let word = |i: usize, words: &[&str]| {
        toks[i].is(Ident) && words.iter().any(|w| w.eq_ignore_ascii_case(&toks[i].text))
    };
    match before.kind {
        Ident => match at {
            1 => word(0, &["IF", "ELSEIF", "CASE", "RETURN", "BREAK", "WHILE", "SWITCH"]),
            2 => word(0, &["DO"]) && word(1, &["WHILE", "SWITCH"]),
            _ => false,
        },
        MacroText | Int | Double | String | True | False | RParen | RBracket | RBrace | Colon
        | Arrow | Amp | At => false,
        _ => true,
    }
}

/// xHarbour's `text <line>, [<end>]`: two function names.
fn is_text_functions(rest: &str) -> bool {
    let is_name = |s: &str| {
        let s = s.trim();
        s.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    };
    match rest.split_once(',') {
        Some((line, end)) => is_name(line) && (end.trim().is_empty() || is_name(end)),
        None => false,
    }
}

/// A line of a TEXT block as a string expression.
fn text_literal(line: &str) -> String {
    let parts: Vec<String> = line.split('"').map(|p| format!("\"{p}\"")).collect();
    parts.join(" + Chr( 34 ) + ")
}
