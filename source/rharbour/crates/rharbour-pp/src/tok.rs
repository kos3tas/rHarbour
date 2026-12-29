//! Preprocessor tokens and token comparison.

use rharbour_lexer::TokenKind;
use rharbour_source::Span;
use std::rc::Rc;

/// A token with its own text and the whitespace written before it.
#[derive(Clone, Debug)]
pub(crate) struct Tok {
    pub kind: TokenKind,
    pub text: Rc<str>,
    pub span: Span,
    /// Leading whitespace: a space counts 1, a tab 4 (as in xHarbour).
    pub spaces: u16,
}

impl Tok {
    pub fn new(kind: TokenKind, text: impl Into<Rc<str>>, span: Span, spaces: u16) -> Self {
        Self {
            kind,
            text: text.into(),
            span,
            spaces,
        }
    }

    /// A string with a letter before the quote: `e"a\tb"`, `d"2026-12-31"`.
    fn is_prefixed(&self) -> bool {
        self.kind == TokenKind::String && self.text.starts_with(|c: char| c.is_ascii_alphabetic())
    }

    /// Value compared by rules: string contents without delimiters.
    pub fn value(&self) -> &str {
        if self.kind == TokenKind::String && self.text.len() >= 2 && !self.is_prefixed() {
            &self.text[1..self.text.len() - 1]
        } else {
            &self.text
        }
    }

    pub fn is(&self, kind: TokenKind) -> bool {
        self.kind == kind
    }
}

/// How rule keywords are compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cmp {
    /// `#command`, `#translate`: case-insensitive, words of more than four
    /// characters may be shortened to four.
    Dbase,
    /// `#xcommand`, `#xtranslate`: case-insensitive, whole words.
    Std,
    /// `#ycommand`, `#ytranslate`, `#define`: case-sensitive.
    Case,
}

fn has_value(kind: TokenKind) -> bool {
    use TokenKind::*;
    matches!(
        kind,
        Ident | MacroText | String | Int | Double | True | False
    )
}

/// Compares the text of an input token with a rule word.
pub(crate) fn value_cmp(input: &str, kind: TokenKind, pattern: &str, cmp: Cmp) -> bool {
    match cmp {
        Cmp::Case => input == pattern,
        Cmp::Dbase if input.len() >= 4 && matches!(kind, TokenKind::Ident | TokenKind::String) => {
            pattern.len() >= input.len()
                && pattern.as_bytes()[..input.len()].eq_ignore_ascii_case(input.as_bytes())
        }
        _ => input.eq_ignore_ascii_case(pattern),
    }
}

/// True when an input token matches a literal rule token.
pub(crate) fn tok_equal(input: &Tok, pattern: &Tok, cmp: Cmp) -> bool {
    if input.kind != pattern.kind {
        return false;
    }
    if !has_value(input.kind) {
        return true;
    }
    let (iv, pv) = (input.value(), pattern.value());
    (iv.len() == pv.len()
        || (cmp == Cmp::Dbase && pv.len() > 4 && iv.len() >= 4 && pv.len() > iv.len()))
        && value_cmp(iv, input.kind, pv, cmp)
}

/// Writes a string literal for `content`, choosing delimiters the way
/// xHarbour does: `"` if possible, then `'`, then `[]`.
pub(crate) fn quote(content: &str) -> String {
    let (dq, sq, rb) = (
        content.contains('"'),
        content.contains('\''),
        content.contains(']'),
    );
    if !dq {
        format!("\"{content}\"")
    } else if !sq {
        format!("'{content}'")
    } else if !rb {
        format!("[{content}]")
    } else {
        // No delimiter fits; keep the text readable and let the parser report it.
        format!("\"{content}\"")
    }
}

/// Text of tokens as written, with the original spacing between them.
pub(crate) fn tokens_text(tokens: &[Tok]) -> String {
    let mut out = String::new();
    for (i, tok) in tokens.iter().enumerate() {
        if i > 0 {
            for _ in 0..tok.spaces {
                out.push(' ');
            }
        }
        if tok.kind == TokenKind::String && !tok.is_prefixed() {
            out.push_str(&quote(tok.value()));
        } else {
            out.push_str(&tok.text);
        }
    }
    out
}

/// Text of a [`TokenKind::Newline`] between the lines of a codeblock with
/// statements, which does not end the statement around it.
pub(crate) const BLOCK_LINE: &str = "\r";

impl Tok {
    pub fn is_statement_end(&self) -> bool {
        self.kind == TokenKind::Newline && &*self.text != BLOCK_LINE
    }
}

/// Span covering `first` and `last` when both are in the same file.
pub(crate) fn join(first: Span, last: Span) -> Span {
    if first.file == last.file && first.start <= last.end {
        first.to(last)
    } else {
        first
    }
}
