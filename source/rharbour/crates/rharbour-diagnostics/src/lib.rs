//! Diagnostics shared by all compiler and runtime phases.

use rharbour_source::{SourceMap, Span};
use std::fmt::{self, Write};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Note,
    Warning,
    Error,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Severity::Note => "note",
            Severity::Warning => "warning",
            Severity::Error => "error",
        })
    }
}

/// Characters of a source line shown with a message.
const MAX_LINE: usize = 200;
/// Errors shown at once; the rest mostly follows from them.
const MAX_ERRORS: usize = 100;

/// One message with an optional primary location and extra notes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    /// Stable code such as `E0001`, used in tests and documentation.
    pub code: &'static str,
    pub message: String,
    pub span: Option<Span>,
    pub notes: Vec<String>,
}

impl Diagnostic {
    pub fn error(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(Severity::Error, code, message)
    }

    pub fn warning(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(Severity::Warning, code, message)
    }

    fn new(severity: Severity, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            severity,
            code,
            message: message.into(),
            span: None,
            notes: Vec::new(),
        }
    }

    pub fn with_span(mut self, span: Span) -> Self {
        self.span = Some(span);
        self
    }

    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }

    /// Renders the diagnostic as `path:line:col: severity[code]: message`,
    /// followed by the source line with a caret marker.
    pub fn render(&self, sources: &SourceMap) -> String {
        let mut out = String::new();
        if let Some(span) = self.span {
            let file = sources.file(span.file);
            let start = file.line_col(span.start);
            let _ = write!(out, "{}:{}: ", file.path().display(), start);
            let _ = writeln!(out, "{}[{}]: {}", self.severity, self.code, self.message);
            let line = file.line_text(start.line);
            let end = file.line_col(span.end);
            let width = if end.line == start.line {
                (end.column - start.column).max(1)
            } else {
                1
            };
            let gutter = start.line.to_string().len();
            let _ = writeln!(out, "{:gutter$} |", "");
            // Of a very long line only the part around the place is shown.
            let column = start.column as usize - 1;
            let length = line.chars().count();
            let (line, column, width) = if length > MAX_LINE {
                let from = column.saturating_sub(MAX_LINE / 2);
                let part: String = line.chars().skip(from).take(MAX_LINE).collect();
                let before = if from > 0 { "..." } else { "" };
                let after = if from + MAX_LINE < length { "..." } else { "" };
                let shown = MAX_LINE - (column - from);
                (
                    std::borrow::Cow::Owned(format!("{before}{part}{after}")),
                    column - from + before.len(),
                    width.min(shown.max(1) as u32),
                )
            } else {
                (std::borrow::Cow::Borrowed(line), column, width)
            };
            let _ = writeln!(out, "{} | {}", start.line, line);
            let _ = writeln!(
                out,
                "{:gutter$} | {}{}",
                "",
                " ".repeat(column),
                "^".repeat(width as usize)
            );
        } else {
            let _ = writeln!(out, "{}[{}]: {}", self.severity, self.code, self.message);
        }
        for note in &self.notes {
            let _ = writeln!(out, "  = note: {note}");
        }
        out
    }
}

/// Collects diagnostics of one phase.
#[derive(Debug, Default)]
pub struct Diagnostics {
    items: Vec<Diagnostic>,
}

impl Diagnostics {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, diagnostic: Diagnostic) {
        self.items.push(diagnostic);
    }

    pub fn has_errors(&self) -> bool {
        self.items.iter().any(|d| d.severity == Severity::Error)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Diagnostic> {
        self.items.iter()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn render(&self, sources: &SourceMap) -> String {
        let mut out = String::new();
        let mut errors = 0;
        for item in &self.items {
            if item.severity == Severity::Error {
                errors += 1;
                if errors > MAX_ERRORS {
                    let all = self.items.iter().filter(|d| d.severity == Severity::Error);
                    let _ = writeln!(out, "{} more errors are not shown", all.count() - MAX_ERRORS);
                    break;
                }
            }
            out.push_str(&item.render(sources));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_location_line_and_caret() {
        let mut sources = SourceMap::new();
        let id = sources.add("hello.prg", "PROCEDURE Main\n   ? cName\nRETURN\n");
        let diagnostic = Diagnostic::error("E0001", "undeclared variable `cName`")
            .with_span(Span::new(id, 20, 25))
            .with_note("declare it with LOCAL");
        let text = diagnostic.render(&sources);
        assert_eq!(
            text,
            "hello.prg:2:6: error[E0001]: undeclared variable `cName`\n  |\n2 |    ? cName\n  |      ^^^^^\n  = note: declare it with LOCAL\n"
        );
    }

    #[test]
    fn renders_without_span() {
        let sources = SourceMap::new();
        let text = Diagnostic::warning("W0001", "nothing to do").render(&sources);
        assert_eq!(text, "warning[W0001]: nothing to do\n");
    }

    #[test]
    fn collection_tracks_errors() {
        let mut all = Diagnostics::new();
        assert!(all.is_empty());
        all.push(Diagnostic::warning("W0001", "w"));
        assert!(!all.has_errors());
        all.push(Diagnostic::error("E0001", "e"));
        assert!(all.has_errors());
        assert_eq!(all.len(), 2);
    }
}
