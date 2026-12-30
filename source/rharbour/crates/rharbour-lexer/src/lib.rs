//! Lexer for the xHarbour language profile.
//!
//! The lexer turns source text into tokens with byte spans. Statements are
//! line based: a line break (or a `;` that is not a line continuation) ends a
//! statement and is reported as [`TokenKind::Newline`].

use rharbour_diagnostics::{Diagnostic, Diagnostics};
use rharbour_source::{FileId, SourceMap, Span};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    Ident,
    /// A word mixing name characters and macro variables, such as `&a.b`,
    /// `x&y.` or `&a&b`. `&name` alone is [`TokenKind::Amp`] followed by
    /// [`TokenKind::Ident`].
    MacroText,
    /// Integer literal, decimal (`123`) or hexadecimal (`0x1F`).
    Int,
    /// Numeric literal with a decimal point (`1.5`, `.5`, `10.`).
    Double,
    /// String literal including its delimiters: `"..."`, `'...'` or `[...]`.
    String,
    True,
    False,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    /// `**` or `^`
    Power,
    /// `=`
    Eq,
    /// `==`
    EqEq,
    /// `!=`, `<>` or `#`
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    Dollar,
    /// `:=`
    Assign,
    PlusEq,
    MinusEq,
    StarEq,
    SlashEq,
    PercentEq,
    PowerEq,
    Inc,
    Dec,
    /// `!` or `.NOT.`
    Not,
    And,
    Or,
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Comma,
    Colon,
    Arrow,
    Amp,
    At,
    Pipe,
    Question,
    DoubleQuestion,
    /// A whole preprocessor directive line starting with `#`, including its
    /// `;` continuation lines. Only produced in [`Mode::Source`].
    Directive,
    /// `#` inside a directive (dump stringify marker `#<x>`).
    Hash,
    /// `\` inside a directive (escapes the next rule token).
    Backslash,
    /// `.` inside a rule that is not part of a number or dot word.
    Dot,
    /// `...` inside a rule (list match marker).
    Ellipsis,
    /// `=>` inside a rule, separating the pattern from the result.
    RuleArrow,
    /// End of a statement: line break or `;` separator.
    Newline,
    Eof,
}

/// Marks a token whose text is its source span.
pub const SOURCE_TEXT: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
    /// Index into [`TokenStream::texts`], or [`SOURCE_TEXT`] when the text is
    /// the source covered by `span`. Tokens made by the preprocessor carry
    /// their own text while their span points at the code they replace.
    pub text: u32,
}

impl Token {
    pub fn new(kind: TokenKind, span: Span) -> Self {
        Self {
            kind,
            span,
            text: SOURCE_TEXT,
        }
    }
}

/// Tokens of one compilation unit after preprocessing, with the texts of
/// generated tokens.
#[derive(Clone, Debug, Default)]
pub struct TokenStream {
    pub tokens: Vec<Token>,
    pub texts: Vec<String>,
}

impl TokenStream {
    pub fn from_tokens(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            texts: Vec::new(),
        }
    }

    pub fn text<'a>(&'a self, sources: &'a SourceMap, token: Token) -> &'a str {
        if token.text == SOURCE_TEXT {
            sources.snippet(token.span)
        } else {
            &self.texts[token.text as usize]
        }
    }
}

/// What the lexer is reading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Program source: `#` at the start of a statement makes a
    /// [`TokenKind::Directive`] token.
    Source,
    /// Body of a directive such as `#define`: `#` and `\` are tokens.
    Directive,
    /// Body of `#command` / `#translate`: like `Directive`, and `[` is always
    /// a bracket, `=>`, `...` and marker dots are tokens.
    Rule,
}

/// Lexes one source file. Problems are reported to `diagnostics`; the token
/// stream always ends with [`TokenKind::Eof`].
pub fn lex(file: FileId, text: &str, diagnostics: &mut Diagnostics) -> Vec<Token> {
    lex_range(file, text, 0, text.len(), Mode::Source, diagnostics)
}

/// Lexes the bytes `start..end` of a file in the given mode. Spans are
/// offsets in the whole file.
pub fn lex_range(
    file: FileId,
    text: &str,
    start: usize,
    end: usize,
    mode: Mode,
    diagnostics: &mut Diagnostics,
) -> Vec<Token> {
    Lexer {
        file,
        bytes: &text.as_bytes()[..end],
        pos: start,
        mode,
        tokens: Vec::new(),
        diagnostics,
    }
    .run()
}

struct Lexer<'a> {
    file: FileId,
    bytes: &'a [u8],
    pos: usize,
    mode: Mode,
    tokens: Vec<Token>,
    diagnostics: &'a mut Diagnostics,
}

impl Lexer<'_> {
    fn run(mut self) -> Vec<Token> {
        while self.pos < self.bytes.len() {
            self.next_token();
        }
        if !matches!(
            self.tokens.last(),
            None | Some(Token {
                kind: TokenKind::Newline,
                ..
            })
        ) {
            self.push(TokenKind::Newline, self.pos, self.pos);
        }
        self.push(TokenKind::Eof, self.pos, self.pos);
        self.tokens
    }

    fn peek(&self, offset: usize) -> u8 {
        self.bytes.get(self.pos + offset).copied().unwrap_or(0)
    }

    fn span(&self, start: usize, end: usize) -> Span {
        Span::new(self.file, start as u32, end as u32)
    }

    fn push(&mut self, kind: TokenKind, start: usize, end: usize) {
        if kind == TokenKind::Newline
            && matches!(
                self.tokens.last(),
                None | Some(Token {
                    kind: TokenKind::Newline,
                    ..
                })
            )
        {
            return;
        }
        self.tokens.push(Token::new(kind, self.span(start, end)));
    }

    fn error(&mut self, code: &'static str, message: &str, start: usize, end: usize) {
        let span = self.span(start, end);
        self.diagnostics
            .push(Diagnostic::error(code, message).with_span(span));
    }

    /// True when no token has been produced yet on the current statement line.
    /// Directive bodies never start a statement.
    fn at_statement_start(&self) -> bool {
        self.mode == Mode::Source
            && matches!(
                self.tokens.last(),
                None | Some(Token {
                    kind: TokenKind::Newline,
                    ..
                })
            )
    }

    /// True when the previous token ends a value, so `[` starts an index.
    fn after_value(&self) -> bool {
        matches!(
            self.tokens.last().map(|t| t.kind),
            Some(
                TokenKind::Ident
                    | TokenKind::MacroText
                    | TokenKind::Int
                    | TokenKind::Double
                    | TokenKind::String
                    | TokenKind::True
                    | TokenKind::False
                    | TokenKind::RParen
                    | TokenKind::RBracket
                    | TokenKind::RBrace
            )
        )
    }

    fn skip_to_line_end(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos] != b'\n' {
            self.pos += 1;
        }
    }

    fn next_token(&mut self) {
        let start = self.pos;
        let c = self.peek(0);
        match c {
            b' ' | b'\t' | b'\r' | 0x0c => self.pos += 1,
            b'\n' => {
                self.pos += 1;
                self.push(TokenKind::Newline, start, self.pos);
            }
            b';' => {
                self.pos += 1;
                if self.continues_line() {
                    return;
                }
                self.push(TokenKind::Newline, start, self.pos);
            }
            b'/' if self.peek(1) == b'/' => self.skip_to_line_end(),
            b'&' if self.peek(1) == b'&' => self.skip_to_line_end(),
            b'&' if self.mode == Mode::Source && is_name_start(self.peek(1)) => {
                self.macro_word(start, false)
            }
            b'*' if self.at_statement_start() => self.skip_to_line_end(),
            b'/' if self.peek(1) == b'*' => self.block_comment(),
            b'#' if self.at_statement_start() => self.directive(),
            b'#' if self.mode != Mode::Source => self.single(TokenKind::Hash),
            b'\\' => self.single(TokenKind::Backslash),
            b'"' | b'\'' => self.string(c),
            b'[' if self.mode != Mode::Rule && !self.after_value() => self.string(b']'),
            // `e"a\tb"` (xHarbour), `d"2026-12-31"` and `t"…"` (Harbour).
            b'e' | b'E' | b'd' | b'D' | b't' | b'T' if self.peek(1) == b'"' => {
                self.prefixed_string(c.eq_ignore_ascii_case(&b'e'))
            }
            b'0'..=b'9' => self.number(),
            b'.' if self.peek(1).is_ascii_digit() => self.number(),
            b'.' if self.mode == Mode::Rule && self.rule_dot() => {}
            b'.' => self.dot_word(),
            b'=' if self.mode == Mode::Rule && self.peek(1) == b'>' => {
                self.pos += 2;
                self.push(TokenKind::RuleArrow, start, self.pos);
            }
            c if c == b'_' || c.is_ascii_alphabetic() => self.ident(),
            _ => self.operator(),
        }
    }

    fn single(&mut self, kind: TokenKind) {
        let start = self.pos;
        self.pos += 1;
        self.push(kind, start, self.pos);
    }

    /// `...` and the dots of `<.x.>` markers inside a rule.
    fn rule_dot(&mut self) -> bool {
        let start = self.pos;
        if self.peek(1) == b'.' && self.peek(2) == b'.' {
            self.pos += 3;
            self.push(TokenKind::Ellipsis, start, self.pos);
            return true;
        }
        let after_lt = matches!(self.tokens.last(), Some(t) if t.kind == TokenKind::Lt && t.span.end as usize == start);
        if after_lt || self.peek(1) == b'>' || self.match_dot_word(start).is_none() {
            self.single(TokenKind::Dot);
            return true;
        }
        false
    }

    /// `#` at the start of a statement: the directive runs to the end of the
    /// line and over following lines while a line ends with `;`.
    fn directive(&mut self) {
        let start = self.pos;
        let mut end;
        loop {
            let mut quote = 0u8;
            let mut last = 0u8;
            end = self.pos;
            while self.pos < self.bytes.len() && self.bytes[self.pos] != b'\n' {
                let c = self.bytes[self.pos];
                if quote != 0 {
                    if c == quote {
                        quote = 0;
                    }
                } else if c == b'"' || c == b'\'' {
                    quote = c;
                } else if c == b'/' && self.peek(1) == b'*' {
                    // A block comment may go on over the next lines; the
                    // directive continues after it, as xHarbour reads it
                    // (hb_pp_readLine joins the lines of a comment).
                    let rest = &self.bytes[self.pos + 2..];
                    if let Some(close) = rest.windows(2).position(|w| w == b"*/") {
                        self.pos += 2 + close + 2;
                        end = self.pos;
                        continue;
                    }
                } else if (c == b'/' && self.peek(1) == b'/') || (c == b'&' && self.peek(1) == b'&')
                {
                    // A line comment ends the significant text of the line.
                    while self.pos < self.bytes.len() && self.bytes[self.pos] != b'\n' {
                        self.pos += 1;
                    }
                    break;
                }
                if !matches!(c, b' ' | b'\t' | b'\r') {
                    last = c;
                }
                self.pos += 1;
                if quote != 0 || !matches!(c, b' ' | b'\t' | b'\r') {
                    end = self.pos;
                }
            }
            if last == b';' && self.pos < self.bytes.len() {
                self.pos += 1;
                continue;
            }
            break;
        }
        self.push(TokenKind::Directive, start, end);
    }

    /// After a `;`: a line continuation when only blanks or comments follow
    /// on the same line (`; /* note */` too). Consumes the line break in
    /// that case.
    fn continues_line(&mut self) -> bool {
        let mut p = self.pos;
        loop {
            while p < self.bytes.len() && matches!(self.bytes[p], b' ' | b'\t' | b'\r') {
                p += 1;
            }
            if !self.bytes[p..].starts_with(b"/*") {
                break;
            }
            match self.bytes[p + 2..].windows(2).position(|w| w == b"*/") {
                Some(end) => p += 2 + end + 2,
                None => return false,
            }
        }
        let rest = &self.bytes[p..];
        if rest.is_empty() || rest[0] == b'\n' || rest.starts_with(b"//") || rest.starts_with(b"&&")
        {
            while p < self.bytes.len() && self.bytes[p] != b'\n' {
                p += 1;
            }
            self.pos = (p + 1).min(self.bytes.len());
            return true;
        }
        false
    }

    fn block_comment(&mut self) {
        let start = self.pos;
        self.pos += 2;
        loop {
            if self.pos >= self.bytes.len() {
                self.error("E1003", "unterminated comment", start, start + 2);
                return;
            }
            if self.bytes[self.pos] == b'*' && self.peek(1) == b'/' {
                self.pos += 2;
                return;
            }
            self.pos += 1;
        }
    }

    fn string(&mut self, close: u8) {
        let start = self.pos;
        self.pos += 1;
        while self.pos < self.bytes.len() && self.bytes[self.pos] != close {
            if self.bytes[self.pos] == b'\n' {
                break;
            }
            self.pos += 1;
        }
        if self.pos < self.bytes.len() && self.bytes[self.pos] == close {
            self.pos += 1;
            self.push(TokenKind::String, start, self.pos);
        } else {
            self.error("E1001", "unterminated string", start, self.pos);
            self.push(TokenKind::String, start, self.pos);
        }
    }

    /// A string with a letter before the quote; in an escaped one `\` takes
    /// the next character with it.
    fn prefixed_string(&mut self, escaped: bool) {
        let start = self.pos;
        self.pos += 2;
        while self.pos < self.bytes.len() && !matches!(self.bytes[self.pos], b'"' | b'\n') {
            let skip = escaped && self.bytes[self.pos] == b'\\' && self.peek(1) != b'\n';
            self.pos += if skip { 2 } else { 1 };
        }
        self.pos = self.pos.min(self.bytes.len());
        if self.peek(0) == b'"' {
            self.pos += 1;
        } else {
            self.error("E1001", "unterminated string", start, self.pos);
        }
        self.push(TokenKind::String, start, self.pos);
    }

    fn number(&mut self) {
        let start = self.pos;
        if self.peek(0) == b'0'
            && matches!(self.peek(1), b'x' | b'X')
            && self.peek(2).is_ascii_hexdigit()
        {
            self.pos += 2;
            while self.peek(0).is_ascii_hexdigit() {
                self.pos += 1;
            }
            self.push(TokenKind::Int, start, self.pos);
            return;
        }
        while self.peek(0).is_ascii_digit() {
            self.pos += 1;
        }
        let mut kind = TokenKind::Int;
        // A dot belongs to the number unless it starts a dot word such as `.AND.`.
        if self.peek(0) == b'.' && !self.dot_word_at(self.pos) {
            kind = TokenKind::Double;
            self.pos += 1;
            while self.peek(0).is_ascii_digit() {
                self.pos += 1;
            }
        }
        // Letters behind the digits stay in the token: a word of a command may
        // look so (`3D`). As a number it is refused by the compiler (E3006).
        while self.peek(0) == b'_' || self.peek(0).is_ascii_alphanumeric() {
            self.pos += 1;
        }
        self.push(kind, start, self.pos);
    }

    fn dot_word_at(&self, at: usize) -> bool {
        self.match_dot_word(at).is_some()
    }

    fn match_dot_word(&self, at: usize) -> Option<(TokenKind, usize)> {
        const WORDS: [(&[u8], TokenKind); 7] = [
            (b".T.", TokenKind::True),
            (b".Y.", TokenKind::True),
            (b".F.", TokenKind::False),
            (b".N.", TokenKind::False),
            (b".AND.", TokenKind::And),
            (b".OR.", TokenKind::Or),
            (b".NOT.", TokenKind::Not),
        ];
        let rest = &self.bytes[at..];
        WORDS.iter().find_map(|(word, kind)| {
            (rest.len() >= word.len() && rest[..word.len()].eq_ignore_ascii_case(word))
                .then_some((*kind, word.len()))
        })
    }

    fn dot_word(&mut self) {
        let start = self.pos;
        // `...`: the variable parameters of `FUNCTION f( ... )`.
        if self.peek(1) == b'.' && self.peek(2) == b'.' {
            self.pos += 3;
            self.push(TokenKind::Ellipsis, start, self.pos);
            return;
        }
        if let Some((kind, len)) = self.match_dot_word(start) {
            self.pos += len;
            self.push(kind, start, self.pos);
        } else {
            // A lone dot is a token of its own, as in xHarbour: commands
            // join it with its neighbours into a file name
            // (`USE GOODS.DBF`); the parser rejects it anywhere else.
            self.single(TokenKind::Dot);
        }
    }

    fn ident(&mut self) {
        let start = self.pos;
        while self.peek(0) == b'_' || self.peek(0).is_ascii_alphanumeric() {
            self.pos += 1;
        }
        if self.at_statement_start() && self.bytes[start..self.pos].eq_ignore_ascii_case(b"NOTE") {
            self.skip_to_line_end();
            return;
        }
        if self.mode == Mode::Source && self.peek(0) == b'&' && is_name_start(self.peek(1)) {
            self.macro_word(start, true);
            return;
        }
        self.push(TokenKind::Ident, start, self.pos);
    }

    /// A word with macro variables (`&name`, ended by an optional `.`) and
    /// name characters, as the MACROVAR and MACROTEXT tokens of xHarbour's
    /// `source/compiler/harbour.slx`. `&name` and `&name.` alone become
    /// [`TokenKind::Amp`] and [`TokenKind::Ident`]; the ending dot is dropped.
    fn macro_word(&mut self, start: usize, mut text: bool) {
        let mut parts = 0;
        let mut name = (0, 0);
        let mut after_dot = text;
        loop {
            if self.peek(0) == b'&' && is_name_start(self.peek(1)) {
                self.pos += 1;
                let name_start = self.pos;
                while is_name_char(self.peek(0)) {
                    self.pos += 1;
                }
                name = (name_start, self.pos);
                parts += 1;
                after_dot = self.peek(0) == b'.';
                if after_dot {
                    self.pos += 1;
                }
            } else if after_dot && is_name_char(self.peek(0)) {
                while is_name_char(self.peek(0)) {
                    self.pos += 1;
                }
                text = true;
                after_dot = false;
            } else {
                break;
            }
        }
        if parts == 1 && !text {
            self.push(TokenKind::Amp, start, start + 1);
            self.push(TokenKind::Ident, name.0, name.1);
        } else {
            self.push(TokenKind::MacroText, start, self.pos);
        }
    }

    fn operator(&mut self) {
        use TokenKind::*;
        let start = self.pos;
        let three = [self.peek(0), self.peek(1), self.peek(2)];
        let (kind, len) = match three {
            [b'*', b'*', b'='] => (PowerEq, 3),
            [b'*', b'*', _] => (Power, 2),
            [b':', b'=', _] => (Assign, 2),
            [b'=', b'=', _] => (EqEq, 2),
            [b'!', b'=', _] | [b'<', b'>', _] => (NotEq, 2),
            [b'<', b'=', _] => (Le, 2),
            [b'>', b'=', _] => (Ge, 2),
            [b'+', b'=', _] => (PlusEq, 2),
            [b'-', b'=', _] => (MinusEq, 2),
            [b'*', b'=', _] => (StarEq, 2),
            [b'/', b'=', _] => (SlashEq, 2),
            [b'%', b'=', _] => (PercentEq, 2),
            [b'^', b'=', _] => (PowerEq, 2),
            [b'+', b'+', _] => (Inc, 2),
            [b'-', b'-', _] => (Dec, 2),
            [b'-', b'>', _] => (Arrow, 2),
            [b'?', b'?', _] => (DoubleQuestion, 2),
            [b'+', ..] => (Plus, 1),
            [b'-', ..] => (Minus, 1),
            [b'*', ..] => (Star, 1),
            [b'/', ..] => (Slash, 1),
            [b'%', ..] => (Percent, 1),
            [b'^', ..] => (Power, 1),
            [b'=', ..] => (Eq, 1),
            [b'#', ..] => (NotEq, 1),
            [b'<', ..] => (Lt, 1),
            [b'>', ..] => (Gt, 1),
            [b'$', ..] => (Dollar, 1),
            [b'!', ..] => (Not, 1),
            [b'(', ..] => (LParen, 1),
            [b')', ..] => (RParen, 1),
            [b'[', ..] => (LBracket, 1),
            [b']', ..] => (RBracket, 1),
            [b'{', ..] => (LBrace, 1),
            [b'}', ..] => (RBrace, 1),
            [b',', ..] => (Comma, 1),
            [b':', ..] => (Colon, 1),
            [b'&', ..] => (Amp, 1),
            [b'@', ..] => (At, 1),
            [b'|', ..] => (Pipe, 1),
            [b'?', ..] => (Question, 1),
            _ => {
                // Skip one whole UTF-8 character so the span stays on a char boundary.
                // More of them in a row (a binary or damaged file) are one error.
                loop {
                    self.pos += utf8_width(self.peek(0));
                    let next = self.peek(0);
                    let blank = matches!(next, b'\t' | b'\n' | b'\r' | 0x0c);
                    if self.pos >= self.bytes.len() || blank || matches!(next, b' '..=b'~') {
                        break;
                    }
                }
                self.pos = self.pos.min(self.bytes.len());
                self.error("E1002", "unexpected character", start, self.pos);
                return;
            }
        };
        self.pos += len;
        self.push(kind, start, self.pos);
    }
}

fn is_name_start(c: u8) -> bool {
    c == b'_' || c.is_ascii_alphabetic()
}

fn is_name_char(c: u8) -> bool {
    c == b'_' || c.is_ascii_alphanumeric()
}

fn utf8_width(first: u8) -> usize {
    match first {
        0xf0..=0xff => 4,
        0xe0..=0xef => 3,
        0xc0..=0xdf => 2,
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rharbour_source::SourceMap;
    use TokenKind::*;

    fn kinds(text: &str) -> Vec<TokenKind> {
        let mut map = SourceMap::new();
        let id = map.add("t.prg", text);
        let mut diags = Diagnostics::new();
        let tokens = lex(id, map.file(id).text(), &mut diags);
        assert!(diags.is_empty(), "{}", diags.render(&map));
        tokens.into_iter().map(|t| t.kind).collect()
    }

    fn texts(text: &str) -> Vec<std::string::String> {
        let mut map = SourceMap::new();
        let id = map.add("t.prg", text);
        let mut diags = Diagnostics::new();
        lex(id, map.file(id).text(), &mut diags)
            .into_iter()
            .map(|t| map.snippet(t.span).to_string())
            .collect()
    }

    #[test]
    fn statements_and_newlines() {
        assert_eq!(
            kinds("LOCAL x := 1\n? x"),
            vec![Ident, Ident, Assign, Int, Newline, Question, Ident, Newline, Eof]
        );
    }

    #[test]
    fn semicolon_continues_or_separates() {
        assert_eq!(
            kinds("x := 1 + ;\n 2"),
            vec![Ident, Assign, Int, Plus, Int, Newline, Eof]
        );
        assert_eq!(
            kinds("x := 1 ; y := 2"),
            vec![Ident, Assign, Int, Newline, Ident, Assign, Int, Newline, Eof]
        );
        assert_eq!(
            kinds("x := 1 + ; // note\n 2"),
            vec![Ident, Assign, Int, Plus, Int, Newline, Eof]
        );
    }

    #[test]
    fn comments() {
        assert_eq!(
            kinds("* whole line\nx // tail\ny && tail\n/* a\nb */ z"),
            vec![Ident, Newline, Ident, Newline, Ident, Newline, Eof]
        );
        assert_eq!(kinds("NOTE old style\nx"), vec![Ident, Newline, Eof]);
        // `*` in the middle of a statement is multiplication.
        assert_eq!(kinds("x * y"), vec![Ident, Star, Ident, Newline, Eof]);
    }

    #[test]
    fn numbers_and_dot_words() {
        assert_eq!(
            texts("1.5 .5 10. 0x1F 1.AND.2"),
            vec!["1.5", ".5", "10.", "0x1F", "1", ".AND.", "2", "", ""]
        );
        assert_eq!(
            kinds(".t. .F. .y. .n. .not. !x"),
            vec![True, False, True, False, Not, Not, Ident, Newline, Eof]
        );
    }

    #[test]
    fn strings_and_brackets() {
        assert_eq!(
            texts("\"a'b\" + 'c' + [d]"),
            vec!["\"a'b\"", "+", "'c'", "+", "[d]", "", ""]
        );
        assert_eq!(
            kinds("a[1]"),
            vec![Ident, LBracket, Int, RBracket, Newline, Eof]
        );
    }

    #[test]
    fn operators_longest_match() {
        assert_eq!(
            kinds("a == b != c <> d # e <= f >= g ** h ^ i := j += k ++ -- -> ??"),
            vec![
                Ident,
                EqEq,
                Ident,
                NotEq,
                Ident,
                NotEq,
                Ident,
                NotEq,
                Ident,
                Le,
                Ident,
                Ge,
                Ident,
                Power,
                Ident,
                Power,
                Ident,
                Assign,
                Ident,
                PlusEq,
                Ident,
                Inc,
                Dec,
                Arrow,
                DoubleQuestion,
                Newline,
                Eof
            ]
        );
    }

    #[test]
    fn reports_unterminated_string() {
        let mut map = SourceMap::new();
        let id = map.add("t.prg", "? \"abc\n");
        let mut diags = Diagnostics::new();
        lex(id, map.file(id).text(), &mut diags);
        assert!(diags.has_errors());
        assert_eq!(diags.iter().next().unwrap().code, "E1001");
    }
}

#[cfg(test)]
mod directive_tests {
    use super::*;
    use rharbour_source::SourceMap;
    use TokenKind::*;

    fn lexed(text: &str, mode: Mode) -> (SourceMap, Vec<Token>) {
        let mut map = SourceMap::new();
        let id = map.add("t.prg", text);
        let mut diags = Diagnostics::new();
        let tokens = lex_range(id, map.file(id).text(), 0, text.len(), mode, &mut diags);
        assert!(diags.is_empty(), "{}", diags.render(&map));
        (map, tokens)
    }

    #[test]
    fn directives_span_continued_lines() {
        let (map, tokens) = lexed(
            "#define A 1 // c\n#command X <a> => ;\n   Y(<a>)\nx := a # b\n",
            Mode::Source,
        );
        let texts: Vec<_> = tokens
            .iter()
            .map(|t| (t.kind, map.snippet(t.span)))
            .collect();
        assert_eq!(texts[0], (Directive, "#define A 1"));
        assert_eq!(texts[2], (Directive, "#command X <a> => ;\n   Y(<a>)"));
        assert_eq!(texts[7], (NotEq, "#"));
    }

    #[test]
    fn directive_comment_over_lines() {
        let (map, tokens) = lexed("#define A 1 /* a\n b */\nx\n", Mode::Source);
        assert_eq!(tokens[0].kind, Directive);
        assert_eq!(map.snippet(tokens[0].span), "#define A 1 /* a\n b */");
        assert_eq!(map.snippet(tokens[2].span), "x");
    }

    #[test]
    fn rule_mode_tokens() {
        let (_, tokens) = lexed("<.x.> <x,...> #<y> \\[ [a] => <-z->", Mode::Rule);
        let kinds: Vec<_> = tokens.iter().map(|t| t.kind).collect();
        assert_eq!(
            kinds,
            vec![
                Lt, Dot, Ident, Dot, Gt, Lt, Ident, Comma, Ellipsis, Gt, Hash, Lt, Ident, Gt,
                Backslash, LBracket, LBracket, Ident, RBracket, RuleArrow, Lt, Minus, Ident, Arrow,
                Newline, Eof
            ]
        );
    }
}
