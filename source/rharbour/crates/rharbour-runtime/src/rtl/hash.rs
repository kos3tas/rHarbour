//! Hash functions (`source/vm/hash.c` HB_FUNC section). HEval(), HScan(),
//! HCopy() and HMerge() call codeblocks and live in the VM.

use super::param_errors;
use crate::error::{gen, RtError};
use crate::hash::{self, Hash};
use crate::heap::HashRef;
use crate::ops;
use crate::value::Value;
use crate::{Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("HASH", hash_new),
    ("HGETPOS", hgetpos),
    ("HHASKEY", hhaskey),
    ("HGET", hget),
    ("HSET", hset),
    ("HDEL", hdel),
    ("HGETKEYAT", hgetkeyat),
    ("HGETVALUEAT", hgetvalueat),
    ("HSETVALUEAT", hsetvalueat),
    ("HGETPAIRAT", hgetpairat),
    ("HDELAT", hdelat),
    ("HGETKEYS", hgetkeys),
    ("HGETVALUES", hgetvalues),
    ("HFILL", hfill),
    ("HCLONE", hclone),
    ("HSETCASEMATCH", hsetcasematch),
    ("HGETCASEMATCH", hgetcasematch),
    ("HSETAUTOADD", hsetautoadd),
    ("HGETAUTOADD", hgetautoadd),
    ("HSETPARTITION", hsetpartition),
    ("HGETPARTITION", hgetpartition),
    ("HALLOCATE", hallocate),
    ("HSETAACOMPATIBILITY", hsetaacompatibility),
    ("HGETAACOMPATIBILITY", hgetaacompatibility),
    ("HAAGETKEYAT", haagetkeyat),
    ("HAAGETVALUEAT", haagetvalueat),
    ("HAASETVALUEAT", haasetvalueat),
    ("HAADELAT", haadelat),
    ("HAAGETPOS", haagetpos),
    ("HAAGETREALPOS", haagetrealpos),
    ("HGETVAAPOS", hgetvaapos),
    // Names of Harbour (`src/vm/hashfunc.c`) for the same functions.
    ("HB_HASH", hash_new),
    ("HB_HPOS", hgetpos),
    ("HB_HHASKEY", hhaskey),
    ("HB_HGET", hb_hget),
    ("HB_HSET", hb_hset),
    ("HB_HDEL", hb_hdel),
    ("HB_HKEYAT", hgetkeyat),
    ("HB_HVALUEAT", hb_hvalueat),
    ("HB_HPAIRAT", hgetpairat),
    ("HB_HDELAT", hb_hdelat),
    ("HB_HKEYS", hgetkeys),
    ("HB_HVALUES", hgetvalues),
    ("HB_HFILL", hb_hfill),
    ("HB_HCLONE", hclone),
    ("HB_HGETDEF", hb_hgetdef),
    ("HB_HSETDEF", hb_hsetdef),
    ("HB_HCASEMATCH", hb_hcasematch),
    ("HB_HAUTOADD", hb_hautoadd),
    ("HB_HKEEPORDER", hb_hkeeporder),
    ("HB_HBINARY", hb_hbinary),
    ("HB_HSETAUTOADD", hb_hsetautoadd),
    ("HB_HSETCASEMATCH", hb_hsetcasematch),
    ("HB_HSETORDER", hb_hsetorder),
    ("HB_HSETBINARY", hb_hsetbinary),
    ("HB_HCLEAR", hb_hclear),
    ("HB_HSORT", hb_hsort),
    ("HB_HALLOCATE", hb_hallocate),
    ("HB_HDEFAULT", hb_hdefault),
    ("HB_HGETREF", hb_hgetref),
];

/// hb_HGetDef( hHash, xKey, [xDefault] ): the value, or the default for
/// a missing key.
fn hb_hgetdef(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(h), Some(key)) = (hash_arg(args, 0), key_arg(args, 1)) else {
        return Err(arg_error("HB_HGETDEF", args, 2));
    };
    let value = ctx.heap.hash(h).get(key).cloned();
    Ok(value.unwrap_or_else(|| args.get(2).cloned().unwrap_or(Value::Nil)))
}

/// hb_HSetDef( hHash, xKey, [xDefault] ): adds the default for a missing
/// key; the value of the key.
fn hb_hsetdef(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(h), Some(key)) = (hash_arg(args, 0), key_arg(args, 1)) else {
        return Err(arg_error("HB_HSETDEF", args, 2));
    };
    if let Some(value) = ctx.heap.hash(h).get(key) {
        return Ok(value.clone());
    }
    let value = args.get(2).cloned().unwrap_or(Value::Nil);
    ops::hash_add(ctx.heap, h, key.clone(), value.clone())?;
    Ok(value)
}

/// hb_HCaseMatch( hHash, [lFlag] ): the setting before the change.
fn hb_hcasematch(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(h) = hash_arg(args, 0) else {
        return Err(arg_error("HB_HCASEMATCH", args, 2));
    };
    let old = ctx.heap.hash(h).case_match;
    if let Some(Value::Logical(on)) = args.get(1) {
        ctx.heap.hash_mut(h).set_case_match(*on);
    }
    Ok(logical(old))
}

/// hb_HAutoAdd( hHash, [lFlag|nMode], [xDefault] ): when a missing key
/// is added: never (0), on access (1), on assignment (2) or both (3). The
/// result is the mode before the change. .T. means assignment, with a
/// default value both.
fn hb_hautoadd(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(h) = hash_arg(args, 0) else {
        return Err(harbour_error("HB_HAUTOADD", args, 2017));
    };
    let table = ctx.heap.hash_mut(h);
    let old = i64::from(table.add_on_access) + 2 * i64::from(table.auto_add);
    if let Some(default) = args.get(2) {
        table.default = Some(default.clone()).filter(|v| *v != Value::Nil);
    }
    let mode = match args.get(1) {
        Some(Value::Logical(true)) if table.default.is_some() => 3,
        Some(Value::Logical(on)) => 2 * i64::from(*on),
        Some(v) if v.is_numeric() => v.as_f64().unwrap_or(0.0) as i64,
        _ => old,
    };
    table.add_on_access = mode & 1 != 0;
    table.auto_add = mode & 2 != 0;
    Ok(Value::int_put(old))
}

/// hb_HKeepOrder( hHash, [lFlag] ): whether positions follow the order in
/// which the keys were added. Off for a new hash, as xHarbour sorts keys
/// (Harbour has it on). The result is the setting before the change.
fn hb_hkeeporder(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(h) = hash_arg(args, 0) else {
        return Err(harbour_error("HB_HKEEPORDER", args, 2017));
    };
    let table = ctx.heap.hash_mut(h);
    let old = table.keeps_order();
    if let Some(Value::Logical(on)) = args.get(1) {
        table.set_keep_order(*on);
    }
    Ok(logical(old))
}

// The same settings returning the hash.

fn hb_hsetautoadd(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    hb_hautoadd(ctx, args).map(|_| args[0].clone())
}

fn hb_hsetcasematch(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    hb_hcasematch(ctx, args).map(|_| args[0].clone())
}

fn hb_hsetorder(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    hb_hkeeporder(ctx, args).map(|_| args[0].clone())
}

fn hb_hsetbinary(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    hb_hbinary(ctx, args).map(|_| args[0].clone())
}

/// The argument error of the functions that only Harbour has: all the
/// arguments of the call.
fn harbour_error(name: &str, args: &[Value], sub_code: u16) -> RtError {
    RtError::base(gen::ARG, sub_code, name, args)
}

/// hb_HGet( hHash, xKey ): error 1132 for a missing key.
fn hb_hget(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(_), Some(key)) = (hash_arg(args, 0), key_arg(args, 1)) else {
        return Err(harbour_error("HB_HGET", args, 1123));
    };
    ops::hash_default(ctx.heap, &args[0], key);
    match hash_arg(args, 0).and_then(|h| ctx.heap.hash(h).get(key)) {
        Some(value) => Ok(value.clone()),
        None => Err(RtError::base(gen::BOUND, 1132, "array access", &args[..2])),
    }
}

/// hb_HSet( hHash, xKey, xValue ) → hHash; adds the key always.
fn hb_hset(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(h), Some(key), Some(value)) = (hash_arg(args, 0), key_arg(args, 1), args.get(2)) else {
        return Err(harbour_error("HB_HSET", args, 1123));
    };
    ctx.heap.hash_mut(h).insert(key.clone(), value.clone());
    Ok(args[0].clone())
}

/// hb_HDel( hHash, xKey ) → hHash; a missing key is no error.
fn hb_hdel(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(h), Some(key)) = (hash_arg(args, 0), key_arg(args, 1)) else {
        return Err(harbour_error("HB_HDEL", args, 1123));
    };
    if let Ok(index) = ctx.heap.hash(h).scan(key) {
        ctx.heap.hash_mut(h).remove_at(index);
    }
    Ok(args[0].clone())
}

/// hb_HDelAt( hHash, nPos ) → hHash; error 1133 outside of the hash.
fn hb_hdelat(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(h), Some(pos)) = (hash_arg(args, 0), pos_arg(args, 1)) else {
        return Err(harbour_error("HB_HDELAT", args, 1123));
    };
    let Some(index) = index_of(ctx, h, pos) else {
        return Err(RtError::base(gen::BOUND, 1133, "array assign", &args[..2]));
    };
    ctx.heap.hash_mut(h).remove_at(index);
    Ok(args[0].clone())
}

/// hb_HFill( hHash, xValue ) → hHash.
fn hb_hfill(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if args.len() < 2 || hash_arg(args, 0).is_none() {
        return Err(harbour_error("HB_HFILL", args, 1123));
    }
    hfill(ctx, args)?;
    Ok(args[0].clone())
}

/// hb_HClear( hHash ) → hHash without pairs.
fn hb_hclear(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(h) = hash_arg(args, 0) else {
        return Err(harbour_error("HB_HCLEAR", args, 1123));
    };
    ctx.heap.hash_mut(h).clear();
    Ok(args[0].clone())
}

/// hb_HSort( hHash ) → hHash with the keys in their order.
fn hb_hsort(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(h) = hash_arg(args, 0) else {
        return Err(harbour_error("HB_HSORT", args, 2017));
    };
    ctx.heap.hash_mut(h).sort();
    Ok(args[0].clone())
}

/// hb_HAllocate( hHash, nItems ): only reserves memory in Harbour.
fn hb_hallocate(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match (hash_arg(args, 0), pos_arg(args, 1)) {
        (Some(_), Some(_)) => Ok(Value::Nil),
        _ => Err(harbour_error("HB_HALLOCATE", args, 2017)),
    }
}

/// hb_HDefault( hHash, [xDefault] ): the default value before the change.
fn hb_hdefault(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(h) = hash_arg(args, 0) else {
        return Err(harbour_error("HB_HDEFAULT", args, 2017));
    };
    let table = ctx.heap.hash_mut(h);
    let old = table.default.clone().unwrap_or(Value::Nil);
    if let Some(default) = args.get(1) {
        table.default = Some(default.clone()).filter(|v| *v != Value::Nil);
    }
    Ok(old)
}

/// hb_HGetRef( hHash, xKey, [@xValue] ): whether the key exists; its
/// value goes to the variable.
fn hb_hgetref(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(h), Some(key)) = (hash_arg(args, 0), key_arg(args, 1)) else {
        return Ok(logical(false));
    };
    ops::hash_default(ctx.heap, &args[0], key);
    let value = ctx.heap.hash(h).get(key).cloned();
    let found = value.is_some();
    ctx.set_ref(2, value.unwrap_or(Value::Nil));
    Ok(logical(found))
}

/// hb_HBinary( hHash, [lFlag] ): keys always compare as bytes in
/// rHarbour; always .T.
fn hb_hbinary(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if hash_arg(args, 0).is_none() {
        return Err(arg_error("HB_HBINARY", args, 2));
    }
    Ok(logical(true))
}

/// hb_HValueAt( hHash, nPos, [xNewValue] ): the value at a position;
/// with a third argument it is set, and the new value returned.
fn hb_hvalueat(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if args.len() < 3 {
        return hgetvalueat(ctx, args);
    }
    hsetvalueat(ctx, args)?;
    Ok(args[2].clone())
}

fn hash_arg(args: &[Value], index: usize) -> Option<HashRef> {
    match args.get(index) {
        Some(Value::Hash(h)) => Some(*h),
        _ => None,
    }
}

/// A key argument: a string, a number or a date.
fn key_arg(args: &[Value], index: usize) -> Option<&Value> {
    args.get(index).filter(|v| hash::is_key(v))
}

/// A position argument (`hb_param( n, HB_IT_NUMERIC )`).
fn pos_arg(args: &[Value], index: usize) -> Option<i64> {
    args.get(index).and_then(Value::param_num).map(|n| n as i64)
}

/// Substitutable argument error 1123 with `n` arguments.
fn arg_error(name: &str, args: &[Value], n: usize) -> RtError {
    RtError::arg(1123, name, &param_errors(args, n))
}

/// Argument error 2017 (not substitutable) with `n` arguments.
fn base_error(name: &str, args: &[Value], n: usize) -> RtError {
    RtError::base(gen::ARG, 2017, name, &param_errors(args, n))
}

/// Error 1187 of a position outside the hash or a missing key.
fn bound_error(name: &str, args: &[Value], n: usize) -> RtError {
    RtError::base(gen::BOUND, 1187, name, &param_errors(args, n))
}

fn not_aa(name: &str, args: &[Value], n: usize) -> RtError {
    arg_error(name, args, n).with_description("Is not a Hash with Associative Array compatibility")
}

fn dimension_error(description: &str) -> RtError {
    RtError::base(gen::BOUND, 1131, "array dimension", &[]).with_description(description)
}

fn logical(v: bool) -> Value {
    Value::Logical(v)
}

/// The zero-based index of a one-based position, if it is in the hash.
fn index_of(ctx: &Ctx<'_>, hash: HashRef, pos: i64) -> Option<usize> {
    (pos >= 1 && pos as usize <= ctx.heap.hash(hash).len()).then(|| pos as usize - 1)
}

/// Hash( [xKey1, xValue1, …] ): also the `{ k => v }` literal. Errors 1131.
fn hash_new(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if args.len() % 2 != 0 {
        return Err(dimension_error("Hash arguments must be in pairs"));
    }
    let mut table = Hash::new();
    for pair in args.chunks(2) {
        if !hash::is_key(&pair[0]) {
            return Err(dimension_error(
                "Hash keys must be strings, numbers or dates",
            ));
        }
        table.insert(pair[0].clone(), pair[1].clone());
    }
    Ok(Value::Hash(ctx.heap.new_hash(table)))
}

/// HGetPos( hHash, xKey ): position of the key or 0.
fn hgetpos(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(h), Some(key)) = (hash_arg(args, 0), key_arg(args, 1)) else {
        return Err(arg_error("HGETPOS", args, 2));
    };
    Ok(Value::int_put(ctx.heap.hash(h).position(key) as i64))
}

/// HHasKey( hHash, xKey ).
fn hhaskey(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(h), Some(key)) = (hash_arg(args, 0), key_arg(args, 1)) else {
        return Err(arg_error("HHASKEY", args, 2));
    };
    Ok(logical(ctx.heap.hash(h).position(key) > 0))
}

/// HGet( hHash, xKey ): error 1187 for a missing key.
fn hget(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(h), Some(key)) = (hash_arg(args, 0), key_arg(args, 1)) else {
        return Err(arg_error("HGET", args, 2));
    };
    match ctx.heap.hash(h).get(key) {
        Some(value) => Ok(value.clone()),
        None => Err(bound_error("HGET", args, 2).with_description("Hash key not found")),
    }
}

/// HSet( hHash, xKey, xValue ).
fn hset(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(h), Some(key), Some(value)) = (hash_arg(args, 0), key_arg(args, 1), args.get(2))
    else {
        return Err(arg_error("HSET", args, 3));
    };
    ops::hash_add(ctx.heap, h, key.clone(), value.clone())?;
    Ok(Value::Nil)
}

/// HDel( hHash, xKey ): error 1187 for a missing key.
fn hdel(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(h), Some(key)) = (hash_arg(args, 0), key_arg(args, 1)) else {
        return Err(arg_error("HDEL", args, 2));
    };
    match ctx.heap.hash(h).scan(key) {
        Ok(index) => {
            ctx.heap.hash_mut(h).remove_at(index);
            Ok(Value::Nil)
        }
        Err(_) => Err(bound_error("HDEL", args, 2).with_description("Hash key not found")),
    }
}

/// The hash and the zero-based index of a position argument, with the
/// errors of the `H*At()` functions.
fn at_args(
    ctx: &Ctx<'_>,
    name: &str,
    args: &[Value],
    n: usize,
) -> Result<(HashRef, usize), RtError> {
    let (Some(h), Some(pos)) = (hash_arg(args, 0), pos_arg(args, 1)) else {
        return Err(arg_error(name, args, n));
    };
    match index_of(ctx, h, pos) {
        Some(index) => Ok((h, index)),
        None => Err(bound_error(name, args, n)),
    }
}

/// HGetKeyAt( hHash, nPos ).
fn hgetkeyat(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (h, index) = at_args(ctx, "HGETKEYAT", args, 2)?;
    Ok(ctx.heap.hash(h).keys()[index].clone())
}

/// HGetValueAt( hHash, nPos ).
fn hgetvalueat(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (h, index) = at_args(ctx, "HGETVALUEAT", args, 2)?;
    Ok(ctx.heap.hash(h).value_at(index).clone())
}

/// HSetValueAt( hHash, nPos, xValue ).
fn hsetvalueat(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if args.len() < 3 {
        return Err(arg_error("HSETVALUEAT", args, 3));
    }
    let (h, index) = at_args(ctx, "HSETVALUEAT", args, 3)?;
    ctx.heap.hash_mut(h).set_value_at(index, args[2].clone());
    Ok(Value::Nil)
}

/// HGetPairAt( hHash, nPos, [@xKey], [@xValue] ): `{ key, value }`, or
/// NIL with both stored when both are passed by reference. Error 1123.
fn hgetpairat(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(h), Some(pos)) = (hash_arg(args, 0), pos_arg(args, 1)) else {
        return Err(arg_error("HGETPAIRAT", args, 4));
    };
    let Some(index) = index_of(ctx, h, pos) else {
        return Err(arg_error("HGETPAIRAT", args, 4));
    };
    let table = ctx.heap.hash(h);
    let (key, value) = (table.keys()[index].clone(), table.value_at(index).clone());
    let by_ref = |i: usize| matches!(ctx.refs.get(i), Some(Value::Ref(_)));
    if by_ref(2) && by_ref(3) {
        ctx.set_ref(2, key);
        ctx.set_ref(3, value);
        return Ok(Value::Nil);
    }
    Ok(ctx.heap.array(vec![key, value]))
}

/// HDelAt( hHash, nPos ).
fn hdelat(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (h, index) = at_args(ctx, "HDELAT", args, 2)?;
    ctx.heap.hash_mut(h).remove_at(index);
    Ok(Value::Nil)
}

/// HGetKeys( hHash ): the keys in key order.
fn hgetkeys(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(h) = hash_arg(args, 0) else {
        return Err(arg_error("HGETKEYS", args, 1));
    };
    let keys = ctx.heap.hash(h).keys().to_vec();
    Ok(ctx.heap.array(keys))
}

/// HGetValues( hHash ): the values in key order.
fn hgetvalues(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(h) = hash_arg(args, 0) else {
        return Err(arg_error("HGETVALUES", args, 1));
    };
    let values = ctx.heap.hash(h).values().to_vec();
    Ok(ctx.heap.array(values))
}

/// HFill( hHash, xValue ): every value becomes `xValue`.
fn hfill(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(h), Some(value)) = (hash_arg(args, 0), args.get(1)) else {
        return Err(arg_error("HFILL", args, 2));
    };
    ctx.heap.hash_mut(h).fill(value);
    Ok(Value::Nil)
}

/// HClone( hHash ): a new hash with the same pairs and options; values
/// such as arrays stay shared.
fn hclone(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(h) = hash_arg(args, 0) else {
        return Err(base_error("HCLONE", args, 1));
    };
    let copy = ctx.heap.hash(h).clone();
    Ok(Value::Hash(ctx.heap.new_hash(copy)))
}

/// HSetCaseMatch( hHash, lOn ) → hHash.
fn hsetcasematch(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(h), Some(Value::Logical(on))) = (hash_arg(args, 0), args.get(1)) else {
        return Err(base_error("HSETCASEMATCH", args, 2));
    };
    ctx.heap.hash_mut(h).set_case_match(*on);
    Ok(args[0].clone())
}

/// HGetCaseMatch( hHash ).
fn hgetcasematch(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(h) = hash_arg(args, 0) else {
        return Err(base_error("HGETCASEMATCH", args, 1));
    };
    Ok(logical(ctx.heap.hash(h).case_match))
}

/// HSetAutoAdd( hHash, lOn ) → hHash.
fn hsetautoadd(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(h), Some(Value::Logical(on))) = (hash_arg(args, 0), args.get(1)) else {
        return Err(base_error("HSETAUTOADD", args, 1));
    };
    ctx.heap.hash_mut(h).auto_add = *on;
    Ok(args[0].clone())
}

/// HGetAutoAdd( hHash ).
fn hgetautoadd(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(h) = hash_arg(args, 0) else {
        return Err(base_error("HGETAUTOADD", args, 1));
    };
    Ok(logical(ctx.heap.hash(h).auto_add))
}

/// HSetPartition( hHash, [nPageSize], [nLevel] ). Only an empty hash
/// without associative array compatibility; level 1 to 8. xHarbour stores
/// the level minus one, so a one-level partition is no partition.
fn hsetpartition(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(h) = hash_arg(args, 0) else {
        return Err(base_error("HSETPARTITION", args, 3));
    };
    let table = ctx.heap.hash(h);
    let refuse = |text: &str| Err(base_error("HSETPARTITION", args, 3).with_description(text));
    if !table.is_empty() {
        return refuse("Can't change partitioning in a non-empty hash");
    }
    if table.is_aa() {
        return refuse("Can't set partitioning in a hash with associative array compatibility");
    }
    let level = pos_arg(args, 2).unwrap_or(1);
    if !(1..=8).contains(&level) {
        return refuse("Pagination level must be between 1 and 8");
    }
    let size = pos_arg(args, 1).unwrap_or(0);
    let table = ctx.heap.hash_mut(h);
    if size == 0 {
        table.level = 0;
        table.page_size = 0;
    } else {
        table.level = (level - 1) as u16;
        table.page_size = size as u64;
    }
    Ok(Value::Nil)
}

/// HGetPartition( hHash, [@nPageSize], [@nLevel] ): whether the hash is
/// paged; the size and level go to the references.
fn hgetpartition(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(h) = hash_arg(args, 0) else {
        return Err(base_error("HGETPARTITION", args, 3));
    };
    let table = ctx.heap.hash(h);
    let (paged, size, level) = (table.level > 0, table.page_size, table.level);
    if paged {
        ctx.set_ref(1, Value::int_put(size as i64));
        ctx.set_ref(2, Value::int_put(i64::from(level)));
    }
    Ok(logical(paged))
}

/// HAllocate( hHash, nItems ): only reserves memory in xHarbour.
fn hallocate(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match (hash_arg(args, 0), pos_arg(args, 1)) {
        (Some(_), Some(n)) if n > 0 => Ok(Value::Nil),
        _ => Err(base_error("HALLOCATE", args, 2)),
    }
}

/// HSetAACompatibility( hHash, lOn ): keeps the insertion order; only for
/// an empty, unpaged hash.
fn hsetaacompatibility(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(h), Some(Value::Logical(on))) = (hash_arg(args, 0), args.get(1)) else {
        return Err(base_error("HSETAACOMPATIBILITY", args, 2));
    };
    if ctx.heap.hash_mut(h).set_aa(*on) {
        Ok(logical(true))
    } else {
        Err(base_error("HSETAACOMPATIBILITY", args, 2))
    }
}

/// HGetAACompatibility( hHash ).
fn hgetaacompatibility(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(h) = hash_arg(args, 0) else {
        return Err(base_error("HGETAACOMPATIBILITY", args, 1));
    };
    Ok(logical(ctx.heap.hash(h).is_aa()))
}

/// The hash and the zero-based key index of the `n`-th pair in insertion
/// order, with the errors of the `HAA*At()` functions.
fn aa_at_args(
    ctx: &Ctx<'_>,
    name: &str,
    args: &[Value],
    n: usize,
) -> Result<(HashRef, usize), RtError> {
    let (Some(h), Some(pos)) = (hash_arg(args, 0), pos_arg(args, 1)) else {
        return Err(arg_error(name, args, n));
    };
    let table = ctx.heap.hash(h);
    if !table.is_aa() {
        return Err(not_aa(name, args, n));
    }
    if pos < 1 || pos as usize > table.len() {
        return Err(bound_error(name, args, n));
    }
    Ok((h, table.aa_real_pos(pos as usize) - 1))
}

/// HAAGetKeyAt( hHash, nPos ): key of the `nPos`-th pair added.
fn haagetkeyat(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (h, index) = aa_at_args(ctx, "HAAGETKEYAT", args, 2)?;
    Ok(ctx.heap.hash(h).keys()[index].clone())
}

/// HAAGetValueAt( hHash, nPos ).
fn haagetvalueat(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (h, index) = aa_at_args(ctx, "HAAGETVALUEAT", args, 2)?;
    Ok(ctx.heap.hash(h).value_at(index).clone())
}

/// HAASetValueAt( hHash, nPos, xValue ).
fn haasetvalueat(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    if args.len() < 3 {
        return Err(arg_error("HAASETVALUEAT", args, 3));
    }
    let (h, index) = aa_at_args(ctx, "HAASETVALUEAT", args, 3)?;
    ctx.heap.hash_mut(h).set_value_at(index, args[2].clone());
    Ok(Value::Nil)
}

/// HAADelAt( hHash, nPos ).
fn haadelat(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (h, index) = aa_at_args(ctx, "HAADELAT", args, 2)?;
    ctx.heap.hash_mut(h).remove_at(index);
    Ok(Value::Nil)
}

/// HAAGetPos( hHash, xKey ): insertion position of a key, 0 if missing.
/// The error names the operation `HGETAAPOS`, as xHarbour does.
fn haagetpos(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(h), Some(key)) = (hash_arg(args, 0), key_arg(args, 1)) else {
        return Err(arg_error("HGETAAPOS", args, 2));
    };
    let table = ctx.heap.hash(h);
    if !table.is_aa() {
        return Err(arg_error("HGETAAPOS", args, 2));
    }
    let position = table.position(key);
    if position == 0 {
        return Ok(Value::int_put(0));
    }
    let found = table.aa_positions().iter().position(|&p| p == position);
    Ok(Value::int_put(found.map_or(0, |i| i as i64 + 1)))
}

/// HAAGetRealPos( hHash, nPos ): key position of the `nPos`-th pair added.
fn haagetrealpos(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(h) = hash_arg(args, 0) else {
        return Err(base_error("HAAGETREALPOS", args, 1));
    };
    let n = pos_arg(args, 1).unwrap_or(0);
    let real = if n >= 1 {
        ctx.heap.hash(h).aa_real_pos(n as usize)
    } else {
        0
    };
    Ok(Value::int_put(real as i64))
}

/// HGetVAAPos( hHash ): key positions in insertion order. rHarbour rule:
/// an empty array for a hash without associative array compatibility
/// (xHarbour reads a null pointer).
fn hgetvaapos(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(h) = hash_arg(args, 0) else {
        return Err(arg_error("HGETVAAPOS", args, 1));
    };
    let positions: Vec<Value> = ctx
        .heap
        .hash(h)
        .aa_positions()
        .iter()
        .map(|&p| Value::int_put(p as i64))
        .collect();
    Ok(ctx.heap.array(positions))
}
