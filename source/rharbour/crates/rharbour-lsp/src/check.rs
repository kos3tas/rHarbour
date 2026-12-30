//! Compiles a file as `rharbour build` does and gives its messages.

use crate::text::Range;
use crate::workspace::has_extension;
use rharbour_diagnostics::{Diagnostic, Diagnostics, Severity};
use rharbour_lexer::{TokenKind, TokenStream, SOURCE_TEXT};
use rharbour_source::{FileId, SourceEncoding, SourceMap};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Most messages shown for one file.
const MAX_PROBLEMS: usize = 200;

/// Words that stand before `(` without being a function.
const NOT_CALLS: &[&str] = &[
    "IF", "IIF", "ELSEIF", "WHILE", "CASE", "SWITCH", "RETURN", "FOR", "TO", "STEP", "IN", "EACH", "DO", "BREAK",
    "NOT", "AND", "OR", "LOCAL", "STATIC", "USING", "WITH", "SELF", "SUPER", "_GET_", "NIL", "HB_QWITH",
];

#[derive(Debug)]
pub struct Problem {
    pub range: Range,
    pub severity: Severity,
    pub code: &'static str,
    pub message: String,
    /// Where the problem really is, when it is in an included file: its
    /// path, zero-based line and column in characters.
    pub elsewhere: Option<(PathBuf, u32, u32)>,
}

pub struct Input<'a> {
    pub path: &'a Path,
    pub text: &'a str,
    pub options: &'a rharbour_pp::Options,
    pub encoding: Option<SourceEncoding>,
    /// Texts of the files open in the editor.
    pub overlay: HashMap<PathBuf, String>,
    /// Upper-case names of functions that can be called; `None` leaves
    /// unknown functions without a warning.
    pub callable: Option<&'a HashSet<String>>,
}

pub fn check(input: Input<'_>) -> Vec<Problem> {
    let mut sources = SourceMap::new();
    sources.set_encoding(input.encoding);
    sources.set_lossy(true);
    sources.set_overlay(input.overlay);
    let mut diagnostics = Diagnostics::new();
    let main = sources.add(input.path, input.text);
    let output = rharbour_pp::preprocess(&mut sources, main, input.options, &mut diagnostics);
    let header = has_extension(input.path, &["ch"]);
    let mut unknown = Vec::new();
    // As the compiler, stop after an error of the preprocessor: the rest
    // would only follow from it.
    if !header && !diagnostics.has_errors() {
        let stem = input.path.file_stem().map_or("MAIN".into(), |s| s.to_string_lossy());
        let module = rharbour_syntax::parse(&sources, &output.stream, &stem, &mut diagnostics);
        rharbour_sema::analyze(&sources, &module, &mut diagnostics);
        if let Some(callable) = input.callable {
            unknown = unknown_functions(&sources, &output.stream, main, callable);
        }
    }
    let place = Place { sources: &sources, main, includes: &output.includes };
    let mut problems: Vec<Problem> = diagnostics.iter().map(|d| place.problem(d)).collect();
    problems.extend(unknown);
    problems.sort_by_key(|p| (p.range.start, p.range.end));
    problems.dedup_by(|a, b| a.range == b.range && a.message == b.message);
    problems.truncate(MAX_PROBLEMS);
    problems
}

struct Place<'a> {
    sources: &'a SourceMap,
    main: FileId,
    includes: &'a [(FileId, rharbour_source::Span)],
}

impl Place<'_> {
    fn problem(&self, diagnostic: &Diagnostic) -> Problem {
        let mut message = diagnostic.message.clone();
        for note in &diagnostic.notes {
            message.push('\n');
            message.push_str(note);
        }
        let mut problem = Problem {
            range: Range::default(),
            severity: diagnostic.severity,
            code: diagnostic.code,
            message,
            elsewhere: None,
        };
        let Some(span) = diagnostic.span else {
            return problem;
        };
        if span.file == self.main {
            problem.range = Range::new(span.start as usize, span.end as usize);
            return problem;
        }
        let file = self.sources.file(span.file);
        let at = file.line_col(span.start);
        let name = file.path().file_name().unwrap_or(file.path().as_os_str());
        problem.message = format!("{}:{at}: {}", name.to_string_lossy(), problem.message);
        problem.elsewhere = Some((file.path().to_path_buf(), at.line - 1, at.column - 1));
        // Show it at the #include of this file that led there.
        let mut inner = span.file;
        while let Some((_, by)) = self.includes.iter().find(|(id, _)| *id == inner) {
            if by.file == self.main {
                problem.range = Range::new(by.start as usize, by.end as usize);
                break;
            }
            inner = by.file;
        }
        problem
    }
}

/// Calls of functions that nobody defines. The program would run and stop
/// with an error at such a call.
fn unknown_functions(
    sources: &SourceMap,
    stream: &TokenStream,
    main: FileId,
    callable: &HashSet<String>,
) -> Vec<Problem> {
    let tokens = &stream.tokens;
    let mut problems = Vec::new();
    for i in 0..tokens.len().saturating_sub(1) {
        let token = tokens[i];
        let is_call = token.kind == TokenKind::Ident && tokens[i + 1].kind == TokenKind::LParen;
        // Only what stands in the file itself, not what a command made.
        if !is_call || token.span.file != main || token.text != SOURCE_TEXT {
            continue;
        }
        if i > 0 {
            let before = tokens[i - 1];
            let declared = before.kind == TokenKind::Ident && {
                let word = stream.text(sources, before);
                ["FUNCTION", "PROCEDURE", "LOCAL", "STATIC", "PRIVATE", "PUBLIC"]
                    .iter()
                    .any(|keyword| crate::scan::is_keyword(word, keyword))
            };
            if declared || matches!(before.kind, TokenKind::Colon | TokenKind::Arrow | TokenKind::Amp) {
                continue;
            }
        }
        let name = stream.text(sources, token);
        let key = name.to_ascii_uppercase();
        if callable.contains(&key)
            || rharbour_vm::abbreviated(&key).is_some()
            || NOT_CALLS.contains(&key.as_str()) {
            continue;
        }
        problems.push(Problem {
            range: Range::new(token.span.start as usize, token.span.end as usize),
            severity: Severity::Warning,
            code: "W0004",
            message: format!("unknown function `{name}`: calling it is a runtime error"),
            elsewhere: None,
        });
    }
    problems
}
