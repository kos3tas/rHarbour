//! Rules made by `#define`, `#translate` and `#command`, and their parsing.

use crate::tok::{Cmp, Tok};
use rharbour_lexer::TokenKind;
use rharbour_source::Span;

/// One item of a match pattern.
#[derive(Clone, Debug)]
pub(crate) enum MatchItem {
    /// A token that must be present.
    Lit(Tok),
    Marker {
        id: usize,
        kind: MatchKind,
    },
    /// `[ ... ]`: may be present, in any order with the neighbouring
    /// optional clauses, and repeated.
    Opt(Vec<MatchItem>),
}

#[derive(Clone, Debug)]
pub(crate) enum MatchKind {
    /// `<x>`: one expression.
    Regular,
    /// `<x,...>`: comma separated expressions.
    List,
    /// `<x: a, b c, &>`: one of the given word sequences. An empty
    /// alternative matches nothing, `&` matches a macro.
    Restrict(Vec<Vec<Tok>>),
    /// `<*x*>`: the rest of the statement.
    Wild,
    /// `<(x)>`: an expression in parentheses or adjacent tokens.
    Extended,
    /// `<!x!>`: one name.
    Name,
}

/// One item of a result pattern.
#[derive(Clone, Debug)]
pub(crate) enum ResultItem {
    Lit(Tok),
    Marker {
        id: usize,
        kind: ResultKind,
        spaces: u16,
    },
    /// `[ ... ]`: written once for every value of the markers inside.
    Opt(Vec<ResultItem>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ResultKind {
    /// `<x>`
    Regular,
    /// `#<x>`: the whole match as one string.
    Dump,
    /// `<"x">`: each list element as a string.
    Normal,
    /// `<(x)>`: like `<"x">` but strings and parenthesised expressions stay.
    Smart,
    /// `<{x}>`: each element as a codeblock.
    Block,
    /// `<.x.>`: `.T.` when the marker matched.
    Logical,
    /// `<-x->`: nothing.
    Nul,
}

#[derive(Clone, Debug)]
pub(crate) struct Marker {
    pub name: String,
    /// Used in the result pattern; only such markers record matches.
    pub used: bool,
    /// Used only inside optional result clauses, so it may match many times.
    pub can_repeat: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Rule {
    pub pattern: Vec<MatchItem>,
    pub result: Vec<ResultItem>,
    pub cmp: Cmp,
    pub markers: Vec<Marker>,
}

/// Whether two patterns are the same apart from the names of the markers.
fn same_items(a: &[MatchItem], b: &[MatchItem], cmp: Cmp) -> bool {
    let words = |a: &[Tok], b: &[Tok]| {
        a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_tok(a, b, cmp))
    };
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| match (a, b) {
            (MatchItem::Lit(a), MatchItem::Lit(b)) => same_tok(a, b, cmp),
            (MatchItem::Opt(a), MatchItem::Opt(b)) => same_items(a, b, cmp),
            (MatchItem::Marker { kind: a, .. }, MatchItem::Marker { kind: b, .. }) => {
                match (a, b) {
                    (MatchKind::Restrict(a), MatchKind::Restrict(b)) => {
                        a.len() == b.len() && a.iter().zip(b).all(|(a, b)| words(a, b))
                    }
                    _ => std::mem::discriminant(a) == std::mem::discriminant(b),
                }
            }
            _ => false,
        })
}

fn same_tok(a: &Tok, b: &Tok, cmp: Cmp) -> bool {
    a.kind == b.kind
        && if cmp == Cmp::Case {
            a.text == b.text
        } else {
            a.text.eq_ignore_ascii_case(&b.text)
        }
}

/// `#uncommand` and `#untranslate`: removes the newest rule with the pattern
/// (Harbour writes `=>` after it, xHarbour does not). A single word without
/// a rule of its own removes all the rules that start with it.
pub(crate) fn remove_rule(
    rules: &mut Vec<Rule>,
    tokens: &[Tok],
    cmp: Cmp,
    at: Span,
) -> Result<(), RuleError> {
    let end = tokens
        .iter()
        .position(|t| t.is(TokenKind::RuleArrow))
        .unwrap_or(tokens.len());
    let mut parser = RuleParser {
        markers: Vec::new(),
        at,
    };
    let pattern = parser.match_items(&tokens[..end], &mut 0, false)?;
    let found = rules
        .iter()
        .rposition(|r| r.cmp == cmp && same_items(&r.pattern, &pattern, cmp));
    if let Some(index) = found {
        rules.remove(index);
    } else if pattern.len() == 1 {
        rules.retain(|r| r.cmp != cmp || !same_items(&r.pattern[..1], &pattern, cmp));
    }
    Ok(())
}

impl Rule {
    /// Text of the first pattern token, for messages.
    pub fn key(&self) -> String {
        match self.pattern.first() {
            Some(MatchItem::Lit(tok)) => tok.text.to_string(),
            _ => String::new(),
        }
    }
}

/// Error found in a rule definition: diagnostic code, message and location.
pub(crate) type RuleError = (&'static str, String, Span);

/// Builds a `#define` rule from the tokens after `#define`.
pub(crate) fn parse_define(tokens: &[Tok], at: Span) -> Result<(String, Rule), RuleError> {
    let Some(name) = tokens.first().filter(|t| t.is(TokenKind::Ident)) else {
        return Err(("E4001", "Syntax error in #define".into(), at));
    };
    let mut pattern = vec![MatchItem::Lit(name.clone())];
    let mut markers: Vec<Marker> = Vec::new();
    let mut body = &tokens[1..];
    let function_like = body
        .first()
        .is_some_and(|t| t.is(TokenKind::LParen) && t.spaces == 0);
    if function_like {
        pattern.push(MatchItem::Lit(body[0].clone()));
        let mut i = 1;
        if body.get(i).is_some_and(|t| t.is(TokenKind::RParen)) {
            pattern.push(MatchItem::Lit(body[i].clone()));
            i += 1;
        } else {
            loop {
                let Some(t) = body.get(i).filter(|t| t.is(TokenKind::Ident)) else {
                    return Err(("E4002", "Label missing in #define".into(), at));
                };
                let id = match markers.iter().position(|m| m.name == *t.text) {
                    Some(id) => id,
                    None => {
                        markers.push(Marker {
                            name: t.text.to_string(),
                            used: false,
                            can_repeat: false,
                        });
                        markers.len() - 1
                    }
                };
                pattern.push(MatchItem::Marker {
                    id,
                    kind: MatchKind::Regular,
                });
                i += 1;
                match body.get(i) {
                    Some(t) if t.is(TokenKind::RParen) => {
                        pattern.push(MatchItem::Lit(t.clone()));
                        i += 1;
                        break;
                    }
                    Some(t) if t.is(TokenKind::Comma) => {
                        pattern.push(MatchItem::Lit(t.clone()));
                        i += 1;
                    }
                    _ => {
                        return Err((
                            "E4003",
                            "Comma or right parenthesis missing in #define".into(),
                            at,
                        ))
                    }
                }
            }
        }
        body = &body[i..];
    }
    let result = body
        .iter()
        .map(|t| {
            if t.is(TokenKind::Ident) {
                if let Some(id) = markers.iter().position(|m| m.name == *t.text) {
                    markers[id].used = true;
                    return ResultItem::Marker {
                        id,
                        kind: ResultKind::Regular,
                        spaces: t.spaces,
                    };
                }
            }
            ResultItem::Lit(t.clone())
        })
        .collect();
    Ok((
        name.text.to_string(),
        Rule {
            pattern,
            result,
            cmp: Cmp::Case,
            markers,
        },
    ))
}

/// Builds a `#command` / `#translate` rule from the tokens after the
/// directive name. `None` means a rule without a pattern, which xHarbour
/// accepts and ignores.
pub(crate) fn parse_rule(tokens: &[Tok], cmp: Cmp, at: Span) -> Result<Option<Rule>, RuleError> {
    let Some(arrow) = tokens.iter().position(|t| t.is(TokenKind::RuleArrow)) else {
        return Err(("E4004", "Missing => in #translate/#command".into(), at));
    };
    if arrow == 0 {
        return Ok(None);
    }
    let mut parser = RuleParser {
        markers: Vec::new(),
        at,
    };
    let mut pos = 0;
    let pattern = parser.match_items(&tokens[..arrow], &mut pos, false)?;
    let mut result_tokens: Vec<Tok> = tokens[arrow + 1..].to_vec();
    for tok in &mut result_tokens {
        tok.spaces = tok.spaces.min(1);
    }
    let mut pos = 0;
    let result = parser.result_items(&result_tokens, &mut pos, false)?;
    Ok(Some(Rule {
        pattern,
        result,
        cmp,
        markers: parser.markers,
    }))
}

struct RuleParser {
    markers: Vec<Marker>,
    at: Span,
}

impl RuleParser {
    fn error(&self, code: &'static str, message: String) -> RuleError {
        (code, message, self.at)
    }

    fn marker_id(&mut self, name: &str) -> usize {
        if let Some(id) = self.markers.iter().position(|m| m.name == name) {
            return id;
        }
        self.markers.push(Marker {
            name: name.to_string(),
            used: false,
            can_repeat: true,
        });
        self.markers.len() - 1
    }

    fn match_items(
        &mut self,
        toks: &[Tok],
        pos: &mut usize,
        nested: bool,
    ) -> Result<Vec<MatchItem>, RuleError> {
        let mut items = Vec::new();
        // The previous item when it is an optional clause; see below.
        let mut last_opt: Option<usize> = None;
        while *pos < toks.len() {
            let tok = &toks[*pos];
            if tok.kind != TokenKind::LBracket {
                last_opt = None;
            }
            match tok.kind {
                TokenKind::Backslash if *pos + 1 < toks.len() => {
                    items.push(MatchItem::Lit(toks[*pos + 1].clone()));
                    *pos += 2;
                }
                TokenKind::LBracket => {
                    *pos += 1;
                    let inner = self.match_items(toks, pos, true)?;
                    if *pos >= toks.len() {
                        return Err(self.error(
                            "E4009",
                            "Unclosed optional clause in #translate/#command".into(),
                        ));
                    }
                    *pos += 1;
                    if inner.is_empty() {
                        return Err(self.error(
                            "E4008",
                            "Empty optional clause in #translate/#command".into(),
                        ));
                    }
                    // `hb_pp_matchPatternNew()`: of two neighbouring
                    // optional clauses the one with a keyword is tried
                    // first, so `[<x>] [<y: KEY>]` does not take KEY as x.
                    let mut inner = inner;
                    if let Some(p) = last_opt {
                        if let MatchItem::Opt(prev) = &mut items[p] {
                            if !has_keywords(prev) {
                                if !has_keywords(&inner) {
                                    return Err(self.error(
                                        "E4024",
                                        "Ambiguous match pattern in #translate/#command".into(),
                                    ));
                                }
                                std::mem::swap(prev, &mut inner);
                            }
                        }
                    }
                    items.push(MatchItem::Opt(inner));
                    last_opt = Some(items.len() - 1);
                }
                TokenKind::RBracket if nested => return Ok(items),
                TokenKind::Lt => items.push(self.match_marker(toks, pos)?),
                _ => {
                    items.push(MatchItem::Lit(tok.clone()));
                    *pos += 1;
                }
            }
        }
        Ok(items)
    }

    fn bad_marker(&self, toks: &[Tok], start: usize) -> RuleError {
        let text: String = toks[start..(start + 3).min(toks.len())]
            .iter()
            .map(|t| t.text.to_string())
            .collect();
        self.error(
            "E4007",
            format!("Bad match marker '{text}' in #translate/#command"),
        )
    }

    /// Parses a match marker starting at `<`.
    fn match_marker(&mut self, toks: &[Tok], pos: &mut usize) -> Result<MatchItem, RuleError> {
        use TokenKind::*;
        let start = *pos;
        let kind_at = |i: usize| toks.get(i).map(|t| t.kind);
        let ident_at = |i: usize| toks.get(i).filter(|t| t.is(Ident)).map(|t| t.text.clone());
        let p = start + 1;
        let (name, kind, end) = match kind_at(p) {
            Some(Star)
                if ident_at(p + 1).is_some()
                    && kind_at(p + 2) == Some(Star)
                    && kind_at(p + 3) == Some(Gt) =>
            {
                (ident_at(p + 1).unwrap(), MatchKind::Wild, p + 4)
            }
            Some(LParen)
                if ident_at(p + 1).is_some()
                    && kind_at(p + 2) == Some(RParen)
                    && kind_at(p + 3) == Some(Gt) =>
            {
                (ident_at(p + 1).unwrap(), MatchKind::Extended, p + 4)
            }
            Some(Not)
                if ident_at(p + 1).is_some()
                    && kind_at(p + 2) == Some(Not)
                    && kind_at(p + 3) == Some(Gt) =>
            {
                (ident_at(p + 1).unwrap(), MatchKind::Name, p + 4)
            }
            Some(Ident) => {
                let name = ident_at(p).unwrap();
                match kind_at(p + 1) {
                    Some(Gt) => (name, MatchKind::Regular, p + 2),
                    Some(Comma)
                        if kind_at(p + 2) == Some(Ellipsis) && kind_at(p + 3) == Some(Gt) =>
                    {
                        (name, MatchKind::List, p + 4)
                    }
                    Some(Colon) => {
                        let mut q = p + 2;
                        let mut alternatives = vec![Vec::new()];
                        while q < toks.len() && !toks[q].is(Gt) {
                            if toks[q].is(Comma) {
                                alternatives.push(Vec::new());
                            } else if toks[q].is(Backslash) && q + 1 < toks.len() {
                                q += 1;
                                alternatives.last_mut().unwrap().push(toks[q].clone());
                            } else {
                                alternatives.last_mut().unwrap().push(toks[q].clone());
                            }
                            q += 1;
                        }
                        if q >= toks.len() {
                            return Err(self.bad_marker(toks, start));
                        }
                        // A trailing empty alternative never matches.
                        if alternatives.len() > 1 && alternatives.last().unwrap().is_empty() {
                            alternatives.pop();
                        }
                        (name, MatchKind::Restrict(alternatives), q + 1)
                    }
                    _ => return Err(self.bad_marker(toks, start)),
                }
            }
            _ => return Err(self.bad_marker(toks, start)),
        };
        *pos = end;
        let id = self.marker_id(&name);
        Ok(MatchItem::Marker { id, kind })
    }

    fn result_items(
        &mut self,
        toks: &[Tok],
        pos: &mut usize,
        optional: bool,
    ) -> Result<Vec<ResultItem>, RuleError> {
        use TokenKind::*;
        let mut items = Vec::new();
        while *pos < toks.len() {
            let tok = &toks[*pos];
            match tok.kind {
                Backslash if *pos + 1 < toks.len() => {
                    items.push(ResultItem::Lit(toks[*pos + 1].clone()));
                    *pos += 2;
                }
                LBracket => {
                    if optional {
                        return Err(self.error(
                            "E4023",
                            "Result pattern contains nested clauses in #translate/#command".into(),
                        ));
                    }
                    let bracket_spaces = tok.spaces;
                    *pos += 1;
                    let mut inner = self.result_items(toks, pos, true)?;
                    // `<a> [<b>]`: the clause is spaced by its bracket.
                    match inner.first_mut() {
                        Some(ResultItem::Lit(t)) if t.spaces == 0 => t.spaces = bracket_spaces,
                        Some(ResultItem::Marker { spaces, .. }) if *spaces == 0 => {
                            *spaces = bracket_spaces
                        }
                        _ => {}
                    }
                    if *pos >= toks.len() {
                        return Err(self.error(
                            "E4009",
                            "Unclosed optional clause in #translate/#command".into(),
                        ));
                    }
                    *pos += 1;
                    items.push(ResultItem::Opt(inner));
                }
                RBracket if optional => return Ok(items),
                Hash if toks.get(*pos + 1).is_some_and(|t| t.is(Lt)) => {
                    let spaces = tok.spaces;
                    *pos += 1;
                    match self.result_marker(toks, pos, optional, spaces, true)? {
                        Some(item) => items.push(item),
                        None => items.push(ResultItem::Lit(Tok {
                            kind: NotEq,
                            ..tok.clone()
                        })),
                    }
                }
                Lt => match self.result_marker(toks, pos, optional, tok.spaces, false)? {
                    Some(item) => items.push(item),
                    None => {
                        items.push(ResultItem::Lit(tok.clone()));
                        *pos += 1;
                    }
                },
                // Rule-only tokens written in a result mean their usual operators.
                Hash => {
                    items.push(ResultItem::Lit(Tok {
                        kind: NotEq,
                        ..tok.clone()
                    }));
                    *pos += 1;
                }
                _ => {
                    items.push(ResultItem::Lit(tok.clone()));
                    *pos += 1;
                }
            }
        }
        Ok(items)
    }

    /// Parses a result marker at `<`. Returns `None` when the tokens are not
    /// marker syntax, so `<` is an ordinary token.
    fn result_marker(
        &mut self,
        toks: &[Tok],
        pos: &mut usize,
        optional: bool,
        spaces: u16,
        dump: bool,
    ) -> Result<Option<ResultItem>, RuleError> {
        use TokenKind::*;
        let p = *pos + 1;
        let kind_at = |i: usize| toks.get(i).map(|t| t.kind);
        let ident_at = |i: usize| toks.get(i).filter(|t| t.is(Ident)).map(|t| t.text.clone());
        let found = match kind_at(p) {
            Some(Ident) if kind_at(p + 1) == Some(Gt) => Some((
                ident_at(p).unwrap(),
                if dump {
                    ResultKind::Dump
                } else {
                    ResultKind::Regular
                },
                p + 2,
            )),
            _ if dump => None,
            Some(String)
                if kind_at(p + 1) == Some(Gt)
                    && toks[p]
                        .value()
                        .chars()
                        .all(|c| c == '_' || c.is_ascii_alphanumeric())
                    && !toks[p].value().is_empty() =>
            {
                Some((toks[p].value().into(), ResultKind::Normal, p + 2))
            }
            Some(LParen)
                if ident_at(p + 1).is_some()
                    && kind_at(p + 2) == Some(RParen)
                    && kind_at(p + 3) == Some(Gt) =>
            {
                Some((ident_at(p + 1).unwrap(), ResultKind::Smart, p + 4))
            }
            Some(LBrace)
                if ident_at(p + 1).is_some()
                    && kind_at(p + 2) == Some(RBrace)
                    && kind_at(p + 3) == Some(Gt) =>
            {
                Some((ident_at(p + 1).unwrap(), ResultKind::Block, p + 4))
            }
            Some(Dot)
                if ident_at(p + 1).is_some()
                    && kind_at(p + 2) == Some(Dot)
                    && kind_at(p + 3) == Some(Gt) =>
            {
                Some((ident_at(p + 1).unwrap(), ResultKind::Logical, p + 4))
            }
            Some(Minus) if ident_at(p + 1).is_some() && kind_at(p + 2) == Some(Arrow) => {
                Some((ident_at(p + 1).unwrap(), ResultKind::Nul, p + 3))
            }
            _ => None,
        };
        let Some((name, kind, end)) = found else {
            return Ok(None);
        };
        let Some(id) = self.markers.iter().position(|m| *m.name == *name) else {
            return Err(self.error(
                "E4005",
                format!("Unknown result marker in #translate/#command: '{name}'"),
            ));
        };
        self.markers[id].used = true;
        if !optional {
            self.markers[id].can_repeat = false;
        }
        *pos = end;
        Ok(Some(ResultItem::Marker { id, kind, spaces }))
    }
}

/// `hb_pp_matchHasKeywords()`: whether an optional clause holds more than
/// match markers at its top level; a restricted marker counts as a
/// keyword, nested optional clauses do not (as in Clipper).
fn has_keywords(items: &[MatchItem]) -> bool {
    items.iter().any(|item| match item {
        MatchItem::Lit(_) => true,
        MatchItem::Marker { kind, .. } => matches!(kind, MatchKind::Restrict(_)),
        MatchItem::Opt(_) => false,
    })
}
