//! Key codes of Harbour with their modifiers: `hb_key*()`
//! (`src/rtl/inkey.c` and `inkeyapi.c`). HB_KeyPut() is in `console.rs`.

use crate::error::RtError;
use crate::gt;
use crate::gt::ext;
use crate::value::Value;
use crate::{Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("HB_KEYCODE", hb_key_code),
    ("HB_KEYCHAR", hb_key_char),
    ("HB_KEYSTD", hb_key_std),
    ("HB_KEYMOD", hb_key_mod),
    ("HB_KEYVAL", hb_key_val),
    ("HB_KEYEXT", hb_key_ext),
    ("HB_KEYCLEAR", hb_key_clear),
    ("HB_KEYINS", hb_key_ins),
    ("HB_KEYLAST", hb_key_last),
];

fn key(args: &[Value]) -> i32 {
    args.first().and_then(Value::param_num).map_or(0, |n| n as i64 as i32)
}

fn number(n: i32) -> Result<Value, RtError> {
    Ok(Value::int_push(i64::from(n)))
}

/// hb_keyCode( cChar ): the key of the first character; above 127 an
/// extended code with the Unicode character.
fn hb_key_code(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    number(match args.first() {
        Some(Value::String(s, _)) => s.first().map_or(0, |&c| char_key(ctx, c)),
        _ => 0,
    })
}

fn char_key(ctx: &Ctx<'_>, c: u8) -> i32 {
    match ctx.settings.codepage.to_unicode(c) {
        code @ 128.. => ext::unicode(code),
        code => i32::from(code),
    }
}

/// hb_keyChar( nKey ): the character that the key types, or "".
fn hb_key_char(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let text: Vec<u8> = ext::text(key(args), ctx.settings.codepage).into_iter().collect();
    Ok(Value::string(text))
}

/// hb_keyStd( nKey ): the code of `inkey.ch` for an extended code.
fn hb_key_std(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    number(ext::standard(key(args), ctx.settings.codepage))
}

/// hb_keyMod( nKey ): `HB_KF_*` flags of an extended code.
fn hb_key_mod(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    number(ext::modifiers(key(args)))
}

/// hb_keyVal( nKey ): the key or character of an extended code.
fn hb_key_val(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    number(ext::value(key(args)))
}

/// hb_keyExt( nKey ): `HB_KX_*` of an extended code of a function key.
fn hb_key_ext(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    number(ext::function_key(key(args)))
}

/// hb_keyClear(): empties the keyboard buffer.
fn hb_key_clear(ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    ctx.gt.keys.reset(ctx.settings.term.typeahead);
    Ok(Value::Nil)
}

/// hb_keyIns( nKey|cText|aKeys ): puts keys before those that wait. Each
/// item of an array goes before the one put earlier.
fn hb_key_ins(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match args.first() {
        Some(Value::Array(list)) => {
            for item in ctx.heap.items(*list).to_vec() {
                insert(ctx, &item);
            }
        }
        Some(item) => insert(ctx, item),
        None => {}
    }
    Ok(Value::Nil)
}

fn insert(ctx: &mut Ctx<'_>, item: &Value) {
    match item {
        Value::String(text, _) => {
            for &c in text.iter().rev() {
                ctx.gt.keys.insert(i32::from(c));
            }
        }
        item => {
            if let Some(n) = item.param_num() {
                ctx.gt.keys.insert(n as i64 as i32);
            }
        }
    }
}

/// hb_keyLast( [nEventMask] ): LastKey() with the mask of SET EVENTMASK.
fn hb_key_last(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let mask = args
        .first()
        .and_then(Value::param_num)
        .map_or(ctx.settings.term.event_mask as i32, |n| n as i64 as i32);
    let last = ctx.gt.keys.last;
    number(if gt::key_passes(last, mask) { last } else { 0 })
}
