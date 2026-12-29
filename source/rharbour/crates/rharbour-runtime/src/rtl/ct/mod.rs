//! Functions of the Clipper Tools library (CT3) as xHarbour has them in
//! `source/ct/`. The CT windows are in `rtl/ctwin.rs`.
//!
//! CT reports bad arguments only after `CSetArgErr()` (see `errors.rs`);
//! by default it ignores them and returns an empty value.

use crate::date;
use crate::value::Value;
use crate::{Builtin, Ctx};

mod chars;
mod com;
mod dates;
mod errors;
mod files;
mod keymap;
mod math;
mod numbers;
mod positions;
mod screen;
mod strings;
mod system;
mod token;
mod video;

use errors::{bad, bad_value};

pub(super) const FUNCTIONS: &[&[(&str, Builtin)]] = &[
    chars::FUNCTIONS,
    com::FUNCTIONS,
    dates::FUNCTIONS,
    errors::FUNCTIONS,
    files::FUNCTIONS,
    keymap::FUNCTIONS,
    math::FUNCTIONS,
    numbers::FUNCTIONS,
    positions::FUNCTIONS,
    screen::FUNCTIONS,
    strings::FUNCTIONS,
    system::FUNCTIONS,
    token::FUNCTIONS,
    video::FUNCTIONS,
];

/// State that CT keeps between calls (static variables in xHarbour).
#[derive(Clone, Debug, Default)]
pub struct State {
    /// Separators before and after the last token of `Token()`
    /// (`TokenSep()`).
    pub(crate) token_pre: Option<u8>,
    pub(crate) token_post: Option<u8>,
    /// The token environment of `TokenInit()`.
    pub(crate) tokens: Option<token::Tokens>,
    /// `SetAtLike()` mode 1: search with a wildcard character.
    pub(crate) at_like: bool,
    /// `SetAtLike()` wildcard character; `None` is the default '?'.
    pub(crate) at_like_char: Option<u8>,
    /// `CSetAtMuPa()`: matches may overlap.
    pub(crate) at_mupa: bool,
    /// `CSetRef()`: functions that change an argument passed by reference
    /// do not return the result.
    pub(crate) no_result: bool,
    /// `CSetArgErr()`.
    pub(crate) arg_errors: errors::Mode,
    /// `NumCount()`.
    pub(crate) counter: i32,
    /// `SetPrec()`; `None` is the default 16.
    pub(crate) precision: Option<u8>,
    /// State of the random numbers of `hb_Random()` and `Random()`; 0 until
    /// seeded.
    pub(crate) random: u64,
    /// `WaitPeriod()`: start and end in seconds since midnight.
    pub(crate) wait_set: f64,
    pub(crate) wait_until: f64,
    /// FileSeek(), FileCopy() and FileCDati().
    pub(crate) files: files::FileState,
}

/// `ISNUM()`: a numeric argument as xHarbour reads it.
fn num(args: &[Value], index: usize) -> Option<f64> {
    args.get(index).and_then(Value::param_num)
}

/// `hb_parnl()`: a number truncated to a C `long` of 32 bits (Windows), 0
/// for other types.
fn long(args: &[Value], index: usize) -> i64 {
    num(args, index).map_or(0, |n| i64::from(n as i64 as i32))
}

/// `hb_parc()`.
fn text(args: &[Value], index: usize) -> Option<&[u8]> {
    match args.get(index) {
        Some(Value::String(s, _)) => Some(s),
        _ => None,
    }
}

/// `ISLOG()` and its value.
fn logical(args: &[Value], index: usize) -> Option<bool> {
    match args.get(index) {
        Some(Value::Logical(b)) => Some(*b),
        _ => None,
    }
}

/// `ISBYREF()`.
fn by_ref(ctx: &Ctx<'_>, index: usize) -> bool {
    matches!(ctx.refs.get(index), Some(Value::Ref(_)))
}

/// A `size_t` argument: a negative number becomes a huge one, as when
/// xHarbour converts `hb_parnl()`.
fn size(args: &[Value], index: usize) -> Option<usize> {
    num(args, index).map(|_| long(args, index) as usize)
}

/// A character argument: the first byte of a string or a code.
fn char_of(args: &[Value], index: usize) -> Option<u8> {
    match text(args, index) {
        Some(s) => s.first().copied(),
        None => num(args, index).map(|_| long(args, index) as u8),
    }
}

/// Whether `CSetRef( .T. )` suppresses the result, because argument
/// `index` is passed by reference.
fn no_result(ctx: &Ctx<'_>, index: usize) -> bool {
    ctx.settings.ct.no_result && by_ref(ctx, index)
}

/// Stores the result to argument `index` passed by reference and returns
/// it, or `silent` after `CSetRef( .T. )`.
fn store(ctx: &mut Ctx<'_>, index: usize, result: Value, silent: Value) -> Value {
    if by_ref(ctx, index) {
        ctx.set_ref(index, result.clone());
    }
    if no_result(ctx, index) {
        silent
    } else {
        result
    }
}

/// `hb_retnl()` and `hb_retni()`.
fn int(n: i64) -> Value {
    Value::int_put(n)
}

/// `hb_retnd()`: a double with SET DECIMALS.
fn double(ctx: &Ctx<'_>, n: f64) -> Value {
    Value::double(n, ctx.settings.decimals)
}

/// Date argument (`hb_pardl()`): a date or the date of a timestamp.
fn date_of(args: &[Value], index: usize) -> Option<i32> {
    match args.get(index) {
        Some(Value::Date(j)) => Some(*j),
        Some(Value::Timestamp { julian, .. }) => Some(*julian),
        _ => None,
    }
}

fn today() -> i32 {
    date::today()
}

/// `hb_strAt()`: 0-based position of `sub` in `text`.
fn find(text: &[u8], sub: &[u8]) -> Option<usize> {
    if sub.is_empty() || sub.len() > text.len() {
        return None;
    }
    text.windows(sub.len()).position(|w| w == sub)
}

/// Next random number in 0..1 (`hb_random_num()`), seeded from the clock
/// on first use.
pub(crate) fn random(state: &mut State) -> f64 {
    if state.random == 0 {
        seed(state, None);
    }
    // xorshift64*
    let mut x = state.random;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    state.random = x;
    let r = x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11;
    r as f64 / (1u64 << 53) as f64
}

/// `hb_RandomSeed()`: a fixed seed gives the same numbers again.
pub(crate) fn seed(state: &mut State, value: Option<i64>) {
    let base = match value {
        Some(v) => v as u64,
        None => std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64),
    };
    // splitmix64 so that small seeds give different streams.
    let mut z = base.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    state.random = if z == 0 { 1 } else { z };
}

#[cfg(test)]
mod tests;
