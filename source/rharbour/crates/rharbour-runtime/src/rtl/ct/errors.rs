//! Argument errors of CT (`CSetArgErr()`, `ct_error()` and
//! `ct_error_subst()` of xHarbour's `source/ct/ctc.c`).

use super::{int, long, num};
use crate::error::{flags, gen, RtError};
use crate::rtl::param_errors;
use crate::value::Value;
use crate::{Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[("CSETARGERR", cset_arg_err)];

/// Mode of `CSetArgErr()`: severity of the errors or [`IGNORE`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mode(i8);

impl Default for Mode {
    fn default() -> Self {
        Mode(IGNORE)
    }
}

/// `CT_ARGERR_IGNORE`: errors are not reported.
const IGNORE: i8 = -1;

/// Error codes by function (`CT_ERROR_*` of `cterror.ch`), sorted by name.
const CODES: &[(&str, u16)] = &[
    ("ACOS", 8413), ("ADDASCII", 3111), ("AFTERATNUM", 3121), ("ASCIISUM", 3132),
    ("ASCPOS", 3142), ("ASIN", 8423), ("ATADJUST", 3151), ("ATAN", 8433), ("ATN2", 8443),
    ("ATNUM", 3162), ("ATREPL", 3171), ("ATTOKEN", 3182), ("BEFORATNUM", 3191),
    ("CEILING", 8452), ("CELSIUS", 4523), ("CHARADD", 3211), ("CHARAND", 3221),
    ("CHAREVEN", 3231), ("CHARMIRR", 3261), ("CHARMIX", 3271), ("CHARNOT", 3291),
    ("CHARODD", 3301), ("CHARONE", 3311), ("CHARONLY", 3321), ("CHAROR", 3331),
    ("CHARRELA", 3352), ("CHARRELREP", 3361), ("CHARREM", 3371), ("CHARREPL", 3381),
    ("CHARRLL", 3391), ("CHARRLR", 3401), ("CHARSHL", 3411), ("CHARSHR", 3421),
    ("CHARSORT", 3441), ("CHARSUB", 3461), ("CHARSWAP", 3471), ("CHARXOR", 3491),
    ("COS", 8463), ("COSH", 8663), ("COT", 8473), ("COUNTLEFT", 3512),
    ("COUNTRIGHT", 3522), ("CSETARGERR", 1032), ("CSETATMUPA", 3544), ("CSETREF", 3554),
    ("FACT", 8492), ("FAHRENHEIT", 4583), ("FLOOR", 8502), ("FV", 8513),
    ("GETPREC", 8522), ("JUSTLEFT", 3571), ("JUSTRIGHT", 3581), ("LOG10", 8533),
    ("NUMAT", 3622), ("NUMTOKEN", 3642), ("PADLEFT", 3651), ("PADRIGHT", 3661),
    ("PAYMENT", 8543), ("PERIODS", 8552), ("POSALPHA", 3672), ("POSCHAR", 3681),
    ("POSDEL", 3691), ("POSDIFF", 3702), ("POSEQUAL", 3712), ("POSINS", 3721),
    ("POSLOWER", 3732), ("POSRANGE", 3742), ("POSREPL", 3751), ("POSUPPER", 3762),
    ("PV", 8573), ("RANGEREM", 3771), ("RANGEREPL", 3781), ("RATE", 8583),
    ("REMALL", 3791), ("REMLEFT", 3801), ("REMRIGHT", 3811), ("REPLALL", 3821),
    ("REPLLEFT", 3831), ("REPLRIGHT", 3841), ("RESTTOKEN", 3851), ("RTOD", 8593),
    ("SETATLIKE", 3872), ("SETPREC", 8612), ("SIGN", 8622), ("SIN", 8633), ("SINH", 8653),
    ("STRDIFF", 3882), ("STRSWAP", 3891), ("TABEXPAND", 3901), ("TABPACK", 3911),
    ("TAN", 8643), ("TANH", 8673), ("TOKEN", 3921), ("TOKENAT", 3932), ("TOKENEND", 3944),
    ("TOKENINIT", 3954), ("TOKENLOWER", 3961), ("TOKENNEXT", 3971), ("TOKENNUM", 3982),
    ("TOKENUPPER", 4001), ("VALPOS", 4012), ("WORDONE", 4021), ("WORDONLY", 4031),
    ("WORDREM", 4041), ("WORDREPL", 4051), ("WORDSWAP", 4061), ("WORDTOCHAR", 4071),
];

fn code(name: &str) -> u16 {
    CODES
        .binary_search_by(|(n, _)| (*n).cmp(name))
        .map_or(0, |i| CODES[i].1)
}

fn error(ctx: &Ctx<'_>, args: &[Value], name: &str, count: usize) -> Option<RtError> {
    let severity = ctx.settings.ct.arg_errors.0;
    if severity == IGNORE {
        return None;
    }
    let mut error = RtError::base(gen::ARG, code(name), name, &param_errors(args, count));
    error.subsystem = "CT";
    error.severity = severity as u16;
    Some(error)
}

/// Bad arguments (`ct_error_subst()`): the value of the error block is the
/// result. When `CSetArgErr()` ignores errors, the result is `value`.
/// `name` is the function and `count` the number of its arguments that go
/// to the error object.
pub(super) fn bad(
    ctx: &Ctx<'_>,
    args: &[Value],
    name: &str,
    count: usize,
    value: Value,
) -> Result<Value, RtError> {
    match error(ctx, args, name, count) {
        Some(e) => Err(e.with_flags(flags::CAN_SUBSTITUTE)),
        None => Ok(value),
    }
}

/// Bad values (`ct_error()`): the result is `value` whatever the error
/// block returns.
pub(super) fn bad_value(
    ctx: &Ctx<'_>,
    args: &[Value],
    name: &str,
    count: usize,
    value: Value,
) -> Result<Value, RtError> {
    match error(ctx, args, name, count) {
        Some(e) => Err(e.with_flags(flags::CAN_DEFAULT).with_result(value)),
        None => Ok(value),
    }
}

/// CSetArgErr( [nMode] ): severity of errors for bad arguments (0 to 3),
/// or -1 to ignore them (the default); returns the previous mode.
fn cset_arg_err(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let old = int(i64::from(ctx.settings.ct.arg_errors.0));
    if args.is_empty() {
        return Ok(old);
    }
    match num(args, 0).map(|_| long(args, 0)) {
        Some(mode @ -1..=3) => {
            ctx.settings.ct.arg_errors.0 = mode as i8;
            Ok(old)
        }
        _ => bad_value(ctx, args, "CSETARGERR", 1, old),
    }
}
