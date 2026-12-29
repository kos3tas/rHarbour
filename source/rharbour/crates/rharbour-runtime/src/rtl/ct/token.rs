//! CT token functions (`source/ct/token1.c`, `token2.c` of xHarbour).

use super::{bad, bad_value, by_ref, int, logical, long, no_result, num, store, text};
use crate::error::RtError;
use crate::value::Value;
use crate::{Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("TOKEN", token),
    ("NUMTOKEN", num_token),
    ("ATTOKEN", at_token),
    ("TOKENLOWER", token_lower),
    ("TOKENUPPER", token_upper),
    ("TOKENSEP", token_sep),
    ("TOKENINIT", token_init),
    ("TOKENNEXT", token_next),
    ("TOKENNUM", token_num),
    ("TOKENEND", token_end),
    ("TOKENEXIT", token_exit),
    ("TOKENAT", token_at),
    ("SAVETOKEN", save_token),
    ("RESTTOKEN", rest_token),
    ("CTEXIT", ct_exit),
    ("CTCEXIT", ct_exit),
];

/// Default separators of the token functions.
const SEPARATORS: &[u8] = b"\x00\x09\x0A\x0C\x1A\x20\x8A\x8C,.;:!?/\\<>()#&%+-*";

/// Every token, as the counters of xHarbour mean it (`ULONG_MAX`).
const ALL: u64 = u32::MAX as u64;

fn separators(args: &[Value], index: usize) -> &[u8] {
    match text(args, index) {
        Some(s) if !s.is_empty() => s,
        _ => SEPARATORS,
    }
}

/// A counter argument where 0 or none means every token.
fn counter(args: &[Value], index: usize) -> u64 {
    let n = if num(args, index).is_some() {
        long(args, index) as u32 as u64
    } else {
        0
    };
    if n == 0 {
        ALL
    } else {
        n
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Token,
    NumToken,
    AtToken,
    Lower,
    Upper,
}

/// The scan of `do_token1`: finds token number `wanted` (`ALL` for the
/// last one), skipping at most `skip` successive separators between two
/// tokens.
struct Scan {
    /// Start and end of the token found.
    start: usize,
    end: usize,
    /// Number of tokens passed.
    count: u64,
    /// The string ended with separators before the token.
    ended: bool,
    /// Separators before and after the token (`Token()` only).
    pre: Option<u8>,
    post: Option<u8>,
    /// Start of every token passed.
    starts: Vec<usize>,
}

fn scan(s: &[u8], seps: &[u8], wanted: u64, skip: u64, mut pre: Option<u8>, mut post: Option<u8>) -> Scan {
    let is_sep = |b: u8| seps.contains(&b);
    // `pc` is the separator found last; it starts before the string.
    let mut pc: isize = -1;
    let mut sub: usize = 0;
    let mut count = 0u64;
    let mut starts = Vec::new();
    loop {
        if count >= wanted {
            break;
        }
        let mut skipped = 0u64;
        let mut found;
        loop {
            sub = (pc + 1) as usize;
            found = s[sub..].iter().position(|&b| is_sep(b)).map(|p| sub + p);
            pre = post;
            post = found.map(|p| s[p]);
            skipped += 1;
            if !(skipped < skip && found == Some(sub)) {
                break;
            }
            pc = sub as isize;
        }
        if sub >= s.len() {
            return Scan {
                start: s.len(),
                end: s.len(),
                count,
                ended: true,
                pre,
                post,
                starts,
            };
        }
        starts.push(sub);
        count += 1;
        let Some(end) = found else {
            return Scan {
                start: sub,
                end: s.len(),
                count,
                ended: false,
                pre,
                post,
                starts,
            };
        };
        pc = end as isize;
        if wanted == ALL {
            // The last token: stop when only separators follow.
            if skip == ALL {
                if s[end + 1..].iter().all(|&b| is_sep(b)) {
                    break;
                }
            } else if end + 1 == s.len() {
                break;
            }
        }
    }
    Scan {
        start: sub,
        end: pc as usize,
        count,
        ended: false,
        pre,
        post,
        starts,
    }
}

fn token1(ctx: &mut Ctx<'_>, args: &[Value], kind: Kind) -> Result<Value, RtError> {
    if kind == Kind::Token {
        ctx.settings.ct.token_pre = None;
        ctx.settings.ct.token_post = None;
    }
    let Some(s) = text(args, 0) else {
        if kind == Kind::Token {
            store_separators(ctx);
        }
        let (name, count) = match kind {
            Kind::Token => ("TOKEN", 6),
            Kind::NumToken => ("NUMTOKEN", 3),
            Kind::AtToken => ("ATTOKEN", 4),
            Kind::Lower => ("TOKENLOWER", 4),
            Kind::Upper => ("TOKENUPPER", 4),
        };
        let nothing = match kind {
            Kind::NumToken | Kind::AtToken => int(0),
            Kind::Lower | Kind::Upper if no_result(ctx, 0) => Value::Logical(false),
            _ => Value::string(""),
        };
        return bad(ctx, args, name, count, nothing);
    };
    let seps = separators(args, 1);
    let (wanted, skip) = if kind == Kind::NumToken {
        (ALL, counter(args, 2))
    } else {
        (counter(args, 2), counter(args, 3))
    };
    if matches!(kind, Kind::Lower | Kind::Upper) && s.is_empty() {
        return Ok(if no_result(ctx, 0) {
            Value::Logical(false)
        } else {
            Value::string("")
        });
    }
    let found = scan(s, seps, wanted, skip, None, None);
    if kind == Kind::Token {
        ctx.settings.ct.token_pre = found.pre;
        ctx.settings.ct.token_post = found.post;
        store_separators(ctx);
    }
    let hit = !found.ended && (wanted == ALL || found.count == wanted);
    Ok(match kind {
        Kind::Token => Value::string(if hit { &s[found.start..found.end] } else { &[][..] }),
        Kind::NumToken => int(found.count as i64),
        Kind::AtToken => int(if hit { found.start as i64 + 1 } else { 0 }),
        Kind::Lower | Kind::Upper => {
            let page = ctx.settings.codepage;
            let mut out = s.to_vec();
            for &start in &found.starts {
                // A token of letters that are separators is not changed.
                if !seps.contains(&s[start]) {
                    out[start] = if kind == Kind::Lower {
                        page.to_lower(s[start])
                    } else {
                        page.to_upper(s[start])
                    };
                }
            }
            store(ctx, 0, Value::string(out), Value::Logical(false))
        }
    })
}

/// Stores the separators around the last token into arguments 5 and 6
/// passed by reference.
fn store_separators(ctx: &mut Ctx<'_>) {
    let as_value = |c: Option<u8>| Value::string(c.map(|b| vec![b]).unwrap_or_default());
    let (pre, post) = (ctx.settings.ct.token_pre, ctx.settings.ct.token_post);
    ctx.set_ref(4, as_value(pre));
    ctx.set_ref(5, as_value(post));
}

/// Token( cString, [cSeparators], [nToken], [nSkip], [@cPre], [@cPost] ):
/// token number `nToken`, the last one by default.
fn token(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    token1(ctx, args, Kind::Token)
}

/// NumToken( cString, [cSeparators], [nSkip] ).
fn num_token(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    token1(ctx, args, Kind::NumToken)
}

/// AtToken( cString, [cSeparators], [nToken], [nSkip] ): position of a
/// token.
fn at_token(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    token1(ctx, args, Kind::AtToken)
}

/// TokenLower( cString, [cSeparators], [nTokens], [nSkip] ): the first
/// letter of the tokens in lower case.
fn token_lower(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    token1(ctx, args, Kind::Lower)
}

/// TokenUpper( cString, [cSeparators], [nTokens], [nSkip] ).
fn token_upper(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    token1(ctx, args, Kind::Upper)
}

/// TokenSep( [lBehind] ): separator before (or behind) the last token of
/// `Token()`.
fn token_sep(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let c = if logical(args, 0) == Some(true) {
        ctx.settings.ct.token_post
    } else {
        ctx.settings.ct.token_pre
    };
    Ok(Value::string(c.map(|b| vec![b]).unwrap_or_default()))
}

/// Token positions of `TokenInit()` and the index of the next one.
#[derive(Clone, Debug, Default)]
pub struct Tokens {
    positions: Vec<(usize, usize)>,
    next: usize,
}

impl Tokens {
    /// The environment as a string for a variable passed by reference.
    /// rHarbour rule: its own layout (xHarbour stores a C structure).
    fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 + self.positions.len() * 8);
        out.extend_from_slice(&(self.positions.len() as u32).to_le_bytes());
        out.extend_from_slice(&(self.next as u32).to_le_bytes());
        for &(start, end) in &self.positions {
            out.extend_from_slice(&(start as u32).to_le_bytes());
            out.extend_from_slice(&(end as u32).to_le_bytes());
        }
        out
    }

    fn decode(bytes: &[u8]) -> Option<Tokens> {
        let word = |i: usize| -> Option<usize> {
            let b = bytes.get(i * 4..i * 4 + 4)?;
            Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
        };
        let count = word(0)?;
        let next = word(1)?;
        let positions = (0..count)
            .map(|i| Some((word(2 + i * 2)?, word(3 + i * 2)?)))
            .collect::<Option<Vec<_>>>()?;
        Some(Tokens { positions, next })
    }
}

/// The token environment of argument `index` passed by reference as a
/// string, or the one of the last `TokenInit()`.
fn environment(ctx: &Ctx<'_>, args: &[Value], index: usize) -> Option<Tokens> {
    if by_ref(ctx, index) {
        if let Some(bytes) = text(args, index) {
            return Tokens::decode(bytes);
        }
    }
    ctx.settings.ct.tokens.clone()
}

/// Puts a changed environment back where it came from.
fn save_environment(ctx: &mut Ctx<'_>, args: &[Value], index: usize, tokens: Tokens) {
    if by_ref(ctx, index) && text(args, index).is_some() {
        ctx.set_ref(index, Value::string(tokens.encode()));
    } else {
        ctx.settings.ct.tokens = Some(tokens);
    }
}

/// TokenInit( [cString], [cSeparators], [nSkip], [@cEnvironment] ): finds
/// the tokens for TokenNext(); without a string rewinds to the first one.
fn token_init(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(s) = text(args, 0) else {
        let Some(mut tokens) = environment(ctx, args, 3) else {
            return bad(ctx, args, "TOKENINIT", 4, Value::Logical(false));
        };
        let ok = !tokens.positions.is_empty();
        if ok {
            tokens.next = 0;
        }
        save_environment(ctx, args, 3, tokens);
        return Ok(Value::Logical(ok));
    };
    let seps = separators(args, 1);
    let skip = counter(args, 2);
    let mut positions = Vec::new();
    let mut pc: isize = -1;
    loop {
        let mut skipped = 0u64;
        let mut sub;
        let mut found;
        loop {
            sub = (pc + 1) as usize;
            found = s[sub..].iter().position(|b| seps.contains(b)).map(|p| sub + p);
            skipped += 1;
            if !(skipped < skip && found == Some(sub)) {
                break;
            }
            pc = sub as isize;
        }
        if sub >= s.len() {
            break;
        }
        match found {
            Some(end) => {
                positions.push((sub, end));
                pc = end as isize;
            }
            None => {
                positions.push((sub, s.len()));
                break;
            }
        }
    }
    let tokens = Tokens { positions, next: 0 };
    if by_ref(ctx, 3) {
        ctx.set_ref(3, Value::string(tokens.encode()));
    } else {
        ctx.settings.ct.tokens = Some(tokens);
    }
    Ok(Value::Logical(true))
}

/// TokenNext( cString, [nToken], [@cEnvironment] ): the next token (or
/// token number `nToken`) of the string given to TokenInit().
fn token_next(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(s) = text(args, 0) else {
        return bad(ctx, args, "TOKENNEXT", 3, Value::string(""));
    };
    let Some(mut tokens) = environment(ctx, args, 2) else {
        return bad_value(ctx, args, "TOKENNEXT", 3, Value::string(""));
    };
    let position = if num(args, 1).is_some() {
        usize::try_from(long(args, 1) - 1)
            .ok()
            .and_then(|i| tokens.positions.get(i).copied())
    } else {
        let p = tokens.positions.get(tokens.next).copied();
        if p.is_some() {
            tokens.next += 1;
        }
        p
    };
    save_environment(ctx, args, 2, tokens);
    match position {
        Some((start, end)) if start < s.len() => Ok(Value::string(&s[start..end.min(s.len())])),
        _ => bad_value(ctx, args, "TOKENNEXT", 3, Value::string("")),
    }
}

/// TokenNum( [@cEnvironment] ): number of tokens.
fn token_num(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match environment(ctx, args, 0) {
        Some(tokens) => Ok(int(tokens.positions.len() as i64)),
        None => bad(ctx, args, "TOKENNUM", 1, int(0)),
    }
}

/// TokenEnd( [@cEnvironment] ): .T. after the last token (and without
/// TokenInit()).
fn token_end(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match environment(ctx, args, 0) {
        Some(tokens) => Ok(Value::Logical(tokens.next >= tokens.positions.len())),
        None => bad(ctx, args, "TOKENEND", 1, Value::Logical(true)),
    }
}

/// TokenExit(): releases the environment of TokenInit().
fn token_exit(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::Logical(ctx.settings.ct.tokens.take().is_some()))
}

/// TokenAt( [lSeparator], [nToken], [@cEnvironment] ): position of the
/// current token, or of the separator behind it.
fn token_at(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(tokens) = environment(ctx, args, 2) else {
        return bad_value(ctx, args, "TOKENAT", 3, int(0));
    };
    let index = if num(args, 1).is_some() {
        usize::try_from(long(args, 1) - 1).ok()
    } else {
        Some(tokens.next)
    };
    let Some((start, end)) = index.and_then(|i| tokens.positions.get(i).copied()) else {
        return bad_value(ctx, args, "TOKENAT", 3, int(0));
    };
    let separator = logical(args, 0) == Some(true);
    Ok(int(if separator { end as i64 + 1 } else { start as i64 + 1 }))
}

/// SaveToken(): the environment of the last TokenInit() as a string, ""
/// for none.
fn save_token(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    let tokens = ctx.settings.ct.tokens.as_ref();
    Ok(Value::string(tokens.map(Tokens::encode).unwrap_or_default()))
}

/// RestToken( cEnvironment ): puts back an environment of SaveToken() and
/// returns the one that it replaces.
fn rest_token(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(saved) = text(args, 0) else {
        return bad(ctx, args, "RESTTOKEN", 1, Value::string(""));
    };
    let old = save_token(ctx, args);
    ctx.settings.ct.tokens = Tokens::decode(saved);
    old
}

/// CtExit() and CtCExit(): releases what CT keeps.
fn ct_exit(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    ctx.settings.ct.tokens = None;
    Ok(Value::Nil)
}
