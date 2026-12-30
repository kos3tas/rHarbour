//! Small functions of Harbour and xHarbour that belong to no other module:
//! the texts of the language (`src/rtl/langapi.c`), StrPeek() and
//! StrPoke() (`strpeek.c`), SecondsSleep() (`source/vm/thread.c`) and
//! hb_BuildDate().

use super::param_errors;
use crate::error::{gen, RtError};
use crate::lang::{Language, ITEMS};
use crate::value::Value;
use crate::{Builtin, Ctx};
use std::time::Duration;

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("HB_LANGNAME", hb_lang_name),
    ("HB_LANGERRMSG", hb_lang_err_msg),
    ("HB_LANGMESSAGE", hb_lang_message),
    ("__HB_LANGSELECT", super::cdp::lang_select),
    ("STRPEEK", str_peek),
    ("STRPOKE", str_poke),
    ("SECONDSSLEEP", seconds_sleep),
    ("THREADSLEEP", thread_sleep),
    ("HB_BUILDDATE", hb_build_date),
    ("HB_ARRAYTOPARAMS", hb_array_to_params),
    ("HB_I18N_GETTEXT", hb_i18n_gettext),
    ("HB_I18N_NGETTEXT", hb_i18n_ngettext),
];

fn num(args: &[Value], index: usize) -> Option<f64> {
    args.get(index).and_then(Value::param_num)
}

/// The language of argument `index`, the selected one without it. As in
/// Harbour, an ID without a code page gives texts in UTF-8.
fn language(ctx: &Ctx<'_>, args: &[Value], index: usize) -> Option<Language> {
    match args.get(index) {
        Some(Value::String(id, _)) => {
            Language::find(&String::from_utf8_lossy(id), None, crate::codepage::default_page())
        }
        _ => Some(ctx.settings.language.clone()),
    }
}

/// hb_langName( [cLangID] ): the name of a language.
fn hb_lang_name(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string(match language(ctx, args, 0) {
        Some(language) => language.title(),
        None => b"Harbour Language: (not installed)".to_vec(),
    }))
}

/// hb_langErrMsg( nGenCode ): the text of an error code of `error.ch`.
fn hb_lang_err_msg(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let code = num(args, 0).unwrap_or(0.0);
    let code = if (0.0..65536.0).contains(&code) { code as u16 } else { 0 };
    Ok(Value::string(ctx.settings.language.error(code)))
}

/// hb_langMessage( nMessage, [cLangID] ): a text of a language by the
/// numbers of `hblang.ch`: 0 the language, 6 months, 18 days, 25 messages of
/// NationMsg(), 38 errors, 89 internal errors, 115 the date format and the
/// letters of a logical value. Other numbers give "".
fn hb_lang_message(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let number = num(args, 0).filter(|n| (0.0..1000.0).contains(n)).map_or(ITEMS, |n| n as usize);
    Ok(Value::string(language(ctx, args, 1).map_or_else(Vec::new, |l| l.text(number))))
}

/// StrPeek( cText, nPos ): the code of a byte, 0 outside of the text.
/// Error 1099.
fn str_peek(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(Value::String(text, _)), Some(pos)) = (args.first(), num(args, 1)) else {
        return Err(RtError::arg(1099, "STRPEEK", &param_errors(args, 2)));
    };
    let byte = position(pos, text.len()).map_or(0, |i| text[i]);
    Ok(Value::int_push(i64::from(byte)))
}

fn position(pos: f64, len: usize) -> Option<usize> {
    (pos >= 1.0 && pos < len as f64 + 1.0).then(|| pos as usize - 1)
}

/// StrPoke( cText, nPos, nByte ): the text with another byte. Error 1099.
fn str_poke(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(Value::String(text, _)), Some(pos), Some(byte)) = (args.first(), num(args, 1), num(args, 2)) else {
        return Err(RtError::arg(1099, "STRPOKE", &param_errors(args, 3)));
    };
    let mut text = text.to_vec();
    if let Some(i) = position(pos, text.len()) {
        text[i] = byte as i64 as u8;
    }
    Ok(Value::string(text))
}

fn sleep(ctx: &mut Ctx<'_>, seconds: f64) {
    let _ = ctx.out.flush();
    if seconds > 0.0 {
        crate::threads::sleep(Duration::from_secs_f64(seconds.min(1e9)));
    }
}

/// SecondsSleep( nSeconds ): stops the program. Error 3012.
fn seconds_sleep(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(seconds) = num(args, 0) else {
        return Err(RtError::arg(3012, "SECONDSSLEEP", &param_errors(args, 1)));
    };
    sleep(ctx, seconds);
    Ok(Value::Nil)
}

/// ThreadSleep( nMilliseconds ). Error 3012.
fn thread_sleep(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(millis) = num(args, 0) else {
        return Err(RtError::arg(3012, "THREADSLEEP", &param_errors(args, 1)));
    };
    sleep(ctx, millis / 1000.0);
    Ok(Value::Nil)
}

/// hb_ArrayToParams( aItems ): the array itself; the compiler puts its
/// items in the place of the call among arguments.
fn hb_array_to_params(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match args.first() {
        Some(array @ Value::Array(_)) => Ok(array.clone()),
        _ => Err(RtError::base(gen::ARG, 1068, "array access", &param_errors(args, 1))),
    }
}

/// hb_i18n_gettext( cText, [cContext] ): the text itself, there are no
/// translations. Error 3012.
fn hb_i18n_gettext(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match args.first() {
        Some(text @ Value::String(..)) => Ok(text.clone()),
        _ => Err(RtError::arg(3012, "HB_I18N_GETTEXT", &param_errors(args, 1))),
    }
}

/// hb_i18n_ngettext( nCount, cText | aTexts, [cContext] ): the text, of an
/// array the English form for the count (one, or more). Error 3012.
fn hb_i18n_ngettext(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let form = match (num(args, 0), args.get(1)) {
        (Some(_), Some(text @ Value::String(..))) => Some(text.clone()),
        (Some(count), Some(Value::Array(texts))) => {
            let texts = ctx.heap.items(*texts);
            let other = if count == 1.0 { None } else { texts.get(1) };
            other.or(texts.first()).cloned()
        }
        _ => None,
    };
    match form {
        Some(text @ Value::String(..)) => Ok(text),
        _ => Err(RtError::arg(3012, "HB_I18N_NGETTEXT", &param_errors(args, 2))),
    }
}

/// hb_BuildDate(): when the program file was made, "Dec 29 2026 07:41:16".
fn hb_build_date(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    const MONTHS: [&str; 12] =
        ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let made = std::env::current_exe()
        .and_then(std::fs::metadata)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok());
    Ok(Value::string(made.map_or(String::new(), |time| {
        let (year, month, day, seconds) = crate::clock::local_time(time.as_secs() as i64);
        format!(
            "{} {day:2} {year} {:02}:{:02}:{:02}",
            MONTHS[(month - 1) as usize],
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        )
    })))
}
