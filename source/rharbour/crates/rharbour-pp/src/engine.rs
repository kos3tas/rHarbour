//! Matching rule patterns against statement tokens and writing results.
//!
//! This follows the algorithm of the xHarbour preprocessor
//! (`source/pp/ppcore.c`: `hb_pp_patternMatch`, `hb_pp_tokenMatch`,
//! `hb_pp_tokenSkipExp`, `hb_pp_patternStuff`).

use crate::rule::{MatchItem, MatchKind, ResultItem, ResultKind, Rule};
use crate::tok::{join, quote, tok_equal, tokens_text, Cmp, Tok};
use rharbour_lexer::TokenKind;
use rharbour_source::Span;

/// Matched token ranges of each marker.
type Results = Vec<Vec<(usize, usize)>>;

fn is_open(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace
    )
}

fn is_close(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace
    )
}

fn closing(kind: TokenKind) -> TokenKind {
    match kind {
        TokenKind::LParen => TokenKind::RParen,
        TokenKind::LBracket => TokenKind::RBracket,
        _ => TokenKind::RBrace,
    }
}

/// Operators may join two operands; values and closing brackets may not
/// follow each other inside one expression.
fn can_join(kind: Option<TokenKind>) -> bool {
    use TokenKind::*;
    match kind {
        None => true,
        Some(k) => {
            !(is_close(k) || matches!(k, Ident | MacroText | String | Int | Double | True | False))
        }
    }
}

/// Tokens that cannot start an expression.
fn needs_left(kind: TokenKind) -> bool {
    use TokenKind::*;
    matches!(
        kind,
        Assign | PlusEq | MinusEq | StarEq | SlashEq | PercentEq | PowerEq | Eq | EqEq
    )
}

struct Matcher<'a> {
    toks: &'a [Tok],
    cmp: Cmp,
    rule: &'a Rule,
}

impl Matcher<'_> {
    fn end(&self) -> usize {
        self.toks.len()
    }

    fn can_start_exp(&self, pos: usize) -> bool {
        let Some(tok) = self.toks.get(pos) else {
            return false;
        };
        if needs_left(tok.kind) {
            return false;
        }
        // `()` is no expression: `List()` is a call, not LIST with values.
        if tok.kind == TokenKind::LParen
            && self.toks.get(pos + 1).is_some_and(|t| t.kind == TokenKind::RParen)
        {
            return false;
        }
        if tok.kind != TokenKind::LBracket {
            return true;
        }
        self.toks[pos + 1..]
            .iter()
            .any(|t| t.kind == TokenKind::RBracket)
    }

    /// Skips one expression. With `list`, a comma after it is consumed and
    /// the second value tells whether the expression list stopped.
    fn skip_exp(&self, pos: &mut usize, stop: Option<&Tok>, list: bool) -> (bool, bool) {
        let start = *pos;
        let mut p = start;
        let mut prev: Option<TokenKind> = None;
        let mut braces = 0usize;
        let (mut lbr, mut rbr) = (TokenKind::LParen, TokenKind::RParen);
        let mut stopped = false;
        loop {
            if p >= self.end() {
                stopped = true;
                break;
            }
            let tok = &self.toks[p];
            let cur = tok.kind;
            if braces > 0 {
                if cur == lbr {
                    braces += 1;
                } else if cur == rbr {
                    braces -= 1;
                }
            } else if cur == TokenKind::Comma {
                if list {
                    p += 1;
                }
                break;
            } else if is_close(cur)
                || (!can_join(Some(cur)) && !can_join(prev))
                // `NEXT 5 &cField WITH …`: a macro is a value of its own, as
                // the MACROVAR token of the original preprocessors.
                || (cur == TokenKind::Amp && !can_join(prev) && self.is_macro(p))
                || stop.is_some_and(|s| tok_equal(tok, s, self.cmp))
            {
                stopped = true;
                break;
            } else if is_open(cur) {
                lbr = cur;
                rbr = closing(cur);
                braces = 1;
            }
            if !matches!(cur, TokenKind::Inc | TokenKind::Dec) {
                prev = Some(cur);
            }
            p += 1;
        }
        *pos = p;
        (p != start, stopped)
    }

    /// `&` written right before a name.
    fn is_macro(&self, pos: usize) -> bool {
        self.toks
            .get(pos + 1)
            .is_some_and(|t| t.kind == TokenKind::Ident && t.spaces == 0)
    }

    fn stop_token(stop: Option<&MatchItem>) -> Option<&Tok> {
        match stop {
            Some(MatchItem::Lit(tok)) => Some(tok),
            _ => None,
        }
    }

    fn token_match(
        &self,
        item: &MatchItem,
        next: Option<&MatchItem>,
        pos: &mut usize,
        stop: Option<&MatchItem>,
    ) -> bool {
        let stop = Self::stop_token(stop.or(next));
        match item {
            MatchItem::Lit(lit) => {
                if self
                    .toks
                    .get(*pos)
                    .is_some_and(|t| tok_equal(t, lit, self.cmp))
                {
                    *pos += 1;
                    true
                } else {
                    false
                }
            }
            MatchItem::Opt(_) => false,
            MatchItem::Marker { kind, .. } => match kind {
                MatchKind::Regular => self.can_start_exp(*pos) && self.skip_exp(pos, stop, false).0,
                MatchKind::List => {
                    let mut matched = false;
                    if self.can_start_exp(*pos) {
                        loop {
                            let (m, stopped) = self.skip_exp(pos, stop, true);
                            if !m {
                                break;
                            }
                            matched = true;
                            if stopped {
                                break;
                            }
                        }
                    }
                    matched
                }
                MatchKind::Restrict(alternatives) => self.restrict(alternatives, pos),
                MatchKind::Wild => {
                    if *pos < self.end() {
                        *pos = self.end();
                        true
                    } else {
                        false
                    }
                }
                MatchKind::Extended => {
                    let Some(first) = self.toks.get(*pos) else {
                        return false;
                    };
                    if matches!(
                        first.kind,
                        TokenKind::RParen | TokenKind::RBracket | TokenKind::Comma
                    ) || !self.can_start_exp(*pos)
                    {
                        return false;
                    }
                    if first.kind == TokenKind::LParen {
                        return self.skip_exp(pos, stop, false).0;
                    }
                    *pos += 1;
                    while *pos < self.end()
                        && self.toks[*pos].spaces == 0
                        && self.toks[*pos].kind != TokenKind::Comma
                    {
                        *pos += 1;
                    }
                    true
                }
                MatchKind::Name => {
                    if self.toks.get(*pos).is_some_and(|t| t.is(TokenKind::Ident)) {
                        *pos += 1;
                        true
                    } else {
                        false
                    }
                }
            },
        }
    }

    fn restrict(&self, alternatives: &[Vec<Tok>], pos: &mut usize) -> bool {
        for alt in alternatives {
            if alt.is_empty() {
                return true;
            }
            if alt.len() == 1 && alt[0].is(TokenKind::Amp) {
                if let Some(end) = self.macro_end(*pos) {
                    *pos = end;
                    return true;
                }
                continue;
            }
            let mut p = *pos;
            if alt.iter().all(|lit| {
                let ok = self
                    .toks
                    .get(p)
                    .is_some_and(|t| tok_equal(t, lit, self.cmp));
                p += 1;
                ok
            }) {
                *pos = p;
                return true;
            }
        }
        false
    }

    /// End of a macro (`&name` or `&( ... )`) starting at `pos`.
    fn macro_end(&self, pos: usize) -> Option<usize> {
        let amp = self.toks.get(pos).filter(|t| t.is(TokenKind::Amp))?;
        let _ = amp;
        let next = self.toks.get(pos + 1)?;
        if next.is(TokenKind::Ident) && next.spaces == 0 {
            return Some(pos + 2);
        }
        if next.is(TokenKind::LParen) {
            let mut depth = 1;
            let mut p = pos + 2;
            while depth > 0 && p < self.end() {
                match self.toks[p].kind {
                    TokenKind::LParen => depth += 1,
                    TokenKind::RParen => depth -= 1,
                    _ => {}
                }
                p += 1;
            }
            return Some(p);
        }
        None
    }

    fn add_result(&self, results: &mut Results, id: usize, range: (usize, usize)) -> bool {
        let marker = &self.rule.markers[id];
        if !marker.used {
            return true;
        }
        if results[id].is_empty() || marker.can_repeat {
            results[id].push(range);
            true
        } else {
            false
        }
    }

    fn pattern_match(
        &self,
        items: &[MatchItem],
        pos: &mut usize,
        stop: Option<&MatchItem>,
        mut results: Option<&mut Results>,
    ) -> bool {
        let mut p = *pos;
        let mut i = 0;
        let mut overflow = false;
        while i < items.len() && p < self.end() {
            if let MatchItem::Opt(_) = items[i] {
                let mut new_stop = i + 1;
                while matches!(items.get(new_stop), Some(MatchItem::Opt(_))) {
                    new_stop += 1;
                }
                let new_stop = items.get(new_stop);
                let mut opt = i;
                let mut last;
                loop {
                    last = opt;
                    let first = p;
                    let MatchItem::Opt(inner) = &items[opt] else {
                        unreachable!()
                    };
                    let mut q = p;
                    if self.pattern_match(inner, &mut q, new_stop, None) && q != first {
                        p = q;
                        if let Some(res) = results.as_deref_mut() {
                            let mut f = first;
                            if !self.pattern_match(inner, &mut f, new_stop, Some(res)) {
                                overflow = true;
                                break;
                            }
                        }
                        opt = i;
                    } else {
                        opt += 1;
                    }
                    if !(matches!(items.get(opt), Some(MatchItem::Opt(_))) && p < self.end()) {
                        break;
                    }
                }
                if overflow {
                    break;
                }
                i = last;
            } else {
                let first = p;
                if self.token_match(&items[i], items.get(i + 1), &mut p, stop) {
                    if let (Some(res), MatchItem::Marker { id, .. }) =
                        (results.as_deref_mut(), &items[i])
                    {
                        if first != p && !self.add_result(res, *id, (first, p)) {
                            overflow = true;
                            break;
                        }
                    }
                } else {
                    break;
                }
            }
            i += 1;
        }
        if overflow {
            return false;
        }
        while matches!(items.get(i), Some(MatchItem::Opt(_))) {
            i += 1;
        }
        if i == items.len() {
            *pos = p;
            true
        } else {
            false
        }
    }
}

/// A successful match: the end of the matched tokens and the marker values.
pub(crate) struct Match {
    pub end: usize,
    results: Results,
}

/// Tries `rule` at `start`. A command must match the whole statement.
pub(crate) fn pattern_cmp(rule: &Rule, toks: &[Tok], start: usize, command: bool) -> Option<Match> {
    let matcher = Matcher {
        toks,
        cmp: rule.cmp,
        rule,
    };
    let mut p = start;
    if !matcher.pattern_match(&rule.pattern, &mut p, None, None) {
        return None;
    }
    if command && p != toks.len() {
        return None;
    }
    let mut results = vec![Vec::new(); rule.markers.len()];
    let mut p = start;
    if matcher.pattern_match(&rule.pattern, &mut p, None, Some(&mut results)) {
        Some(Match { end: p, results })
    } else {
        None
    }
}

/// Writes the result of a match. `start` is the first matched token.
pub(crate) fn substitute(rule: &Rule, toks: &[Tok], start: usize, m: &Match) -> Vec<Tok> {
    let span = join(toks[start].span, toks[m.end.max(start + 1) - 1].span);
    let mut out = Vec::new();
    let stuffer = Stuffer {
        toks,
        results: &m.results,
        span,
    };
    stuffer.stuff(&rule.result, 0, &mut out);
    if let Some(first) = out.first_mut() {
        first.spaces = toks[start].spaces;
    }
    out
}

struct Stuffer<'a> {
    toks: &'a [Tok],
    results: &'a Results,
    span: Span,
}

impl Stuffer<'_> {
    fn value(&self, id: usize, index: usize) -> Option<(usize, usize)> {
        let values = &self.results[id];
        if values.len() == 1 {
            Some(values[0])
        } else {
            values.get(index).copied()
        }
    }

    fn stuff(&self, items: &[ResultItem], index: usize, out: &mut Vec<Tok>) {
        for item in items {
            match item {
                ResultItem::Lit(tok) => out.push(Tok {
                    span: self.span,
                    ..tok.clone()
                }),
                ResultItem::Marker { id, kind, spaces } => {
                    self.marker(*id, *kind, *spaces, index, out)
                }
                ResultItem::Opt(inner) => {
                    let count = inner
                        .iter()
                        .filter_map(|i| match i {
                            ResultItem::Marker { id, .. } => Some(self.results[*id].len()),
                            _ => None,
                        })
                        .max()
                        .unwrap_or(0);
                    for k in 0..count {
                        self.stuff(inner, k, out);
                    }
                }
            }
        }
    }

    fn marker(&self, id: usize, kind: ResultKind, spaces: u16, index: usize, out: &mut Vec<Tok>) {
        let value = self.value(id, index);
        match kind {
            ResultKind::Regular => {
                if let Some((s, e)) = value {
                    for (i, tok) in self.toks[s..e].iter().enumerate() {
                        let mut tok = tok.clone();
                        if i == 0 {
                            tok.spaces = spaces;
                        }
                        out.push(tok);
                    }
                }
            }
            ResultKind::Dump => {
                let (text, span) = match value {
                    Some((s, e)) => (
                        tokens_text(&self.toks[s..e]),
                        join(self.toks[s].span, self.toks[e - 1].span),
                    ),
                    None => (String::new(), self.span),
                };
                out.push(Tok::new(TokenKind::String, quote(&text), span, spaces));
            }
            ResultKind::Normal | ResultKind::Smart | ResultKind::Block => {
                if let Some((s, e)) = value {
                    self.list(kind, spaces, s, e, out);
                }
            }
            ResultKind::Logical => {
                let (kind, text) = if value.is_some() {
                    (TokenKind::True, ".T.")
                } else {
                    (TokenKind::False, ".F.")
                };
                out.push(Tok::new(kind, text, self.span, spaces));
            }
            ResultKind::Nul => {}
        }
    }

    /// Splits a list match at its top-level commas and converts each element.
    fn list(
        &self,
        kind: ResultKind,
        mut spaces: u16,
        start: usize,
        end: usize,
        out: &mut Vec<Tok>,
    ) {
        let mut first = true;
        let mut p = start;
        loop {
            let mut q = p;
            let mut depth = 0usize;
            while q < end {
                let k = self.toks[q].kind;
                if is_open(k) {
                    depth += 1;
                } else if is_close(k) {
                    depth = depth.saturating_sub(1);
                } else if k == TokenKind::Comma && depth == 0 {
                    break;
                }
                q += 1;
            }
            let elem = &self.toks[p..q];
            if !elem.is_empty() {
                self.element(kind, &mut spaces, &mut first, elem, out);
            }
            if q >= end {
                break;
            }
            let mut comma = self.toks[q].clone();
            if first {
                comma.spaces = spaces;
                first = false;
            }
            out.push(comma);
            p = q + 1;
        }
    }

    fn element(
        &self,
        kind: ResultKind,
        spaces: &mut u16,
        first: &mut bool,
        elem: &[Tok],
        out: &mut Vec<Tok>,
    ) {
        let span = join(elem[0].span, elem[elem.len() - 1].span);
        let clone_all = |elem: &[Tok], first: &mut bool, out: &mut Vec<Tok>| {
            for tok in elem {
                let mut tok = tok.clone();
                if *first {
                    tok.spaces = *spaces;
                    *first = false;
                }
                out.push(tok);
            }
        };
        if kind == ResultKind::Block {
            let is_block =
                elem.len() > 1 && elem[0].is(TokenKind::LBrace) && elem[1].is(TokenKind::Pipe);
            if !is_block {
                let s = if *first { *spaces } else { 1 };
                out.push(Tok::new(TokenKind::LBrace, "{", span, s));
                out.push(Tok::new(TokenKind::Pipe, "|", span, 0));
                out.push(Tok::new(TokenKind::Pipe, "|", span, 0));
                *first = false;
            }
            clone_all(elem, first, out);
            if !is_block {
                out.push(Tok::new(TokenKind::RBrace, "}", span, 0));
            }
            return;
        }
        let is_macro_var = elem.len() == 2
            && elem[0].is(TokenKind::Amp)
            && elem[1].is(TokenKind::Ident)
            && elem[1].spaces == 0;
        if is_macro_var {
            let s = if *first { *spaces } else { elem[0].spaces };
            out.push(Tok::new(
                TokenKind::Ident,
                elem[1].text.clone(),
                elem[1].span,
                s,
            ));
            *first = false;
            return;
        }
        let smart = kind == ResultKind::Smart
            && (elem[0].is(TokenKind::String) || elem[0].is(TokenKind::LParen));
        let macro_expr =
            elem.len() > 1 && elem[0].is(TokenKind::Amp) && elem[1].is(TokenKind::LParen);
        if smart || macro_expr {
            let elem = if macro_expr { &elem[1..] } else { elem };
            clone_all(elem, first, out);
            return;
        }
        if !*first {
            *spaces = elem[0].spaces;
        }
        out.push(Tok::new(
            TokenKind::String,
            quote(&tokens_text(elem)),
            span,
            *spaces,
        ));
        *first = false;
    }
}
