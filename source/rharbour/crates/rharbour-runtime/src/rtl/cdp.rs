//! Code page functions (`source/rtl/cdpapi.c`, `source/rtl/strcase.c`,
//! `source/rtl/gtfunc.c`).

use crate::codepage::{self, Codepage};
use crate::error::{gen, RtError};
use crate::lang::Language;
use crate::value::Value;
use crate::{Builtin, Ctx, Display, DisplayTarget};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("UPPER", upper),
    ("LOWER", lower),
    ("HB_CDPSELECT", cdp_select),
    ("HB_SETCODEPAGE", cdp_select),
    ("HB_CDPLIST", cdp_list),
    ("HB_LANGSELECT", lang_select),
    ("HB_TRANSLATE", translate),
    ("HB_STRTOUTF8", str_to_utf8),
    ("HB_UTF8TOSTR", utf8_to_str),
    ("HB_UTF8TOSTRBOX", utf8_to_str),
    ("HB_SETDISPCP", set_disp_cp),
    ("HB_SETTERMCP", set_disp_cp),
];

fn string_arg(args: &[Value], index: usize) -> Option<&[u8]> {
    match args.get(index) {
        Some(Value::String(s, _)) => Some(s),
        _ => None,
    }
}

/// hb_LangSelect( [cLangID], [cCodepage] ): the ID of the previous language
/// ("EN" at the start). Error 1303 for an unknown one, as in Harbour.
pub(super) fn lang_select(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let old = Value::string(ctx.settings.language.id());
    if let Some(id) = string_arg(args, 0) {
        let page = string_arg(args, 1).map(String::from_utf8_lossy);
        match Language::find(&String::from_utf8_lossy(id), page.as_deref(), ctx.settings.codepage) {
            Some(language) => ctx.settings.language = language,
            None => return Err(RtError::base(gen::ARG, 1303, "HB_LANGSELECT", args).with_result(old)),
        }
    }
    Ok(old)
}

/// Code page named by a string argument; the current one when missing.
fn page_arg(ctx: &Ctx<'_>, args: &[Value], index: usize) -> Option<&'static Codepage> {
    match string_arg(args, index) {
        Some(id) => codepage::find(&String::from_utf8_lossy(id)),
        None => Some(ctx.settings.codepage),
    }
}

fn map_case(ctx: &Ctx<'_>, text: &[u8], upper: bool) -> Vec<u8> {
    let page = ctx.settings.codepage;
    text.iter()
        .map(|&b| {
            if page.has_alphabet() {
                if upper {
                    page.to_upper(b)
                } else {
                    page.to_lower(b)
                }
            } else if upper {
                b.to_ascii_uppercase()
            } else {
                b.to_ascii_lowercase()
            }
        })
        .collect()
}

/// Upper( cString ), error 1102.
fn upper(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match string_arg(args, 0) {
        Some(text) => Ok(Value::string(map_case(ctx, text, true))),
        None => Err(RtError::arg(1102, "UPPER", &args[..args.len().min(1)])),
    }
}

/// Lower( cString ), error 1103.
fn lower(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match string_arg(args, 0) {
        Some(text) => Ok(Value::string(map_case(ctx, text, false))),
        None => Err(RtError::arg(1103, "LOWER", &args[..args.len().min(1)])),
    }
}

/// HB_CdpSelect( [cNewId] ) / HB_SetCodepage(): returns the previous id.
/// An unknown id leaves the code page unchanged, as in xHarbour.
pub(super) fn cdp_select(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let previous = Value::string(ctx.settings.codepage.id);
    if let Some(id) = string_arg(args, 0) {
        if let Some(page) = codepage::find(&String::from_utf8_lossy(id)) {
            ctx.settings.codepage = page;
        }
    }
    Ok(previous)
}

/// HB_CdpList(): array of all code page ids.
fn cdp_list(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    let ids = codepage::ids().map(Value::string).collect();
    Ok(ctx.heap.array(ids))
}

/// HB_Translate( cString, [cIdIn], [cIdOut] ).
fn translate(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let text = string_arg(args, 0).unwrap_or_default();
    let has_ids = string_arg(args, 1).is_some() || string_arg(args, 2).is_some();
    if text.is_empty() || !has_ids {
        return Ok(Value::string(""));
    }
    // UTF8 as either side (Harbour has it as a code page).
    match (is_utf8(args, 1), is_utf8(args, 2)) {
        (true, true) => return Ok(args[0].clone()),
        (false, true) => {
            return Ok(page_arg(ctx, args, 1).map_or(args[0].clone(), |p| Value::string(codepage::to_utf8(p, text))));
        }
        (true, false) => {
            return Ok(page_arg(ctx, args, 2).map_or(args[0].clone(), |p| Value::string(codepage::from_utf8(p, text))));
        }
        (false, false) => {}
    }
    match (page_arg(ctx, args, 1), page_arg(ctx, args, 2)) {
        (Some(from), Some(to)) => Ok(Value::string(codepage::translate(text, from, to))),
        _ => Ok(args[0].clone()),
    }
}

/// A character set named by an argument: UTF-8 or a code page.
#[derive(Clone, Copy)]
pub(super) enum Charset {
    Utf8,
    Page(&'static Codepage),
}

impl Charset {
    /// The character set of argument `index`; `None` when it is missing or
    /// unknown.
    pub fn arg(args: &[Value], index: usize) -> Option<Charset> {
        if is_utf8(args, index) {
            return Some(Charset::Utf8);
        }
        string_arg(args, index).and_then(super::hb::find_page).map(Charset::Page)
    }

    /// Text of the current code page in this character set.
    pub fn encode(self, ctx: &Ctx<'_>, text: &[u8]) -> Vec<u8> {
        match self {
            Charset::Utf8 => codepage::to_utf8(ctx.settings.codepage, text),
            Charset::Page(page) => codepage::translate(text, ctx.settings.codepage, page),
        }
    }

    /// Text of this character set in the current code page.
    pub fn decode(self, ctx: &Ctx<'_>, text: &[u8]) -> Vec<u8> {
        match self {
            Charset::Utf8 => codepage::from_utf8(ctx.settings.codepage, text),
            Charset::Page(page) => codepage::translate(text, page, ctx.settings.codepage),
        }
    }
}

/// Whether argument `index` names UTF-8 ("UTF8" or "UTF-8").
pub(super) fn is_utf8(args: &[Value], index: usize) -> bool {
    string_arg(args, index).is_some_and(|id| id.eq_ignore_ascii_case(b"UTF8") || id.eq_ignore_ascii_case(b"UTF-8"))
}

/// HB_StrToUTF8( cString, [cCodepage] ).
fn str_to_utf8(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let text = string_arg(args, 0).unwrap_or_default();
    match page_arg(ctx, args, 1) {
        Some(page) => Ok(Value::string(codepage::to_utf8(page, text))),
        None => Ok(Value::string(text)),
    }
}

/// HB_UTF8ToStr( cUtf8, [cCodepage] ).
fn utf8_to_str(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let text = string_arg(args, 0).unwrap_or_default();
    match page_arg(ctx, args, 1) {
        Some(page) => Ok(Value::string(codepage::from_utf8(page, text))),
        None => Ok(Value::string(text)),
    }
}

/// HB_SetDispCP( cTermCP, [cHostCP] ) and HB_SetTermCP(): console output
/// is translated from the host code page (default: the current one) to the
/// terminal code page. `UTF8` as the terminal is an rHarbour extension.
fn set_disp_cp(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(term) = string_arg(args, 0) else {
        return Err(RtError::arg(1089, "HB_SETDISPCP", args));
    };
    let term = String::from_utf8_lossy(term);
    let host = match args.get(1) {
        Some(Value::String(..)) => page_arg(ctx, args, 1),
        _ => Some(ctx.settings.codepage),
    };
    let target = if term.eq_ignore_ascii_case("UTF8") || term.eq_ignore_ascii_case("UTF-8") {
        Some(DisplayTarget::Utf8)
    } else {
        codepage::find(&term).map(DisplayTarget::Page)
    };
    if let (Some(host), Some(target)) = (host, target) {
        ctx.settings.display = Some(Display { host, target });
    }
    Ok(Value::Nil)
}
