//! Key translation of CT (`SetKXLat()` and `SetKXTab()`, `kxlat.prg` of
//! Harbour's hbct; xHarbour does not have it).
//!
//! CT names a key by two characters, its ASCII and scan code
//! (`ctscan.ch`); a second set of functions takes `Inkey()` codes. The
//! translation applies to every key that `Inkey()` returns.

use super::{int, num, text};
use crate::error::RtError;
use crate::hash::Hash;
use crate::value::Value;
use crate::{Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("SETKXLAT", set_kxlat),
    ("GETKXLAT", get_kxlat),
    ("SETKXTAB", set_kxtab),
    ("GETKXTAB", get_kxtab),
    ("HBCT_SETKXLAT", hbct_set_kxlat),
    ("HBCT_GETKXLAT", hbct_get_kxlat),
    ("HBCT_SETKXTAB", hbct_set_kxtab),
    ("HBCT_GETKXTAB", hbct_get_kxtab),
    ("__HBCT_KEY_C_TO_N", key_c_to_n),
    ("__HBCT_KEY_N_TO_C", key_n_to_c),
];

type Outcome = Result<Value, RtError>;

/// Keys of `ctscan.ch` and their `Inkey()` codes; the first one is
/// KS_DISABLE. Keys of the numeric pad have the codes of the same keys
/// outside of it, because rHarbour does not tell them apart.
#[rustfmt::skip]
const KEYS: &[([u8; 2], i32)] = &[
    ([255, 255], 0), ([65, 16], 65), ([66, 48], 66), ([67, 46], 67), ([68, 32], 68),
    ([69, 18], 69), ([70, 33], 70), ([71, 34], 71), ([72, 35], 72), ([73, 23], 73),
    ([74, 36], 74), ([75, 37], 75), ([76, 38], 76), ([77, 39], 77), ([78, 49], 78),
    ([79, 24], 79), ([80, 25], 80), ([81, 30], 81), ([82, 19], 82), ([83, 31], 83),
    ([84, 20], 84), ([85, 22], 85), ([86, 47], 86), ([87, 44], 87), ([88, 45], 88),
    ([89, 21], 89), ([90, 17], 90), ([97, 16], 97), ([98, 48], 98), ([99, 46], 99),
    ([100, 32], 100), ([101, 18], 101), ([102, 33], 102), ([103, 34], 103), ([104, 35], 104),
    ([105, 23], 105), ([106, 36], 106), ([107, 37], 107), ([108, 38], 108), ([109, 39], 109),
    ([110, 49], 110), ([111, 24], 111), ([112, 25], 112), ([113, 30], 113), ([114, 19], 114),
    ([115, 31], 115), ([116, 20], 116), ([117, 22], 117), ([118, 47], 118), ([119, 44], 119),
    ([120, 45], 120), ([121, 21], 121), ([122, 17], 122), ([49, 2], 49), ([50, 3], 50),
    ([51, 4], 51), ([52, 5], 52), ([53, 6], 53), ([54, 7], 54), ([55, 8], 55), ([56, 9], 56),
    ([57, 10], 57), ([48, 11], 48), ([46, 52], 46), ([44, 51], 44), ([1, 30], 1), ([2, 48], 2),
    ([3, 46], 3), ([4, 32], 4), ([5, 18], 5), ([6, 33], 6), ([7, 34], 7), ([8, 35], 8),
    ([9, 23], 9), ([13, 50], 13), ([14, 49], 14), ([18, 19], 18), ([19, 31], 19), ([20, 20], 20),
    ([21, 22], 21), ([22, 47], 22), ([23, 17], 23), ([24, 45], 24), ([25, 21], 25),
    ([26, 44], 26), ([0, 30], 286), ([0, 48], 304), ([0, 46], 302), ([0, 32], 288),
    ([0, 18], 274), ([0, 33], 289), ([0, 34], 290), ([0, 35], 291), ([0, 23], 279),
    ([0, 36], 292), ([0, 37], 293), ([0, 38], 294), ([0, 50], 306), ([0, 49], 305),
    ([0, 24], 280), ([0, 25], 281), ([0, 16], 272), ([0, 19], 275), ([0, 31], 287),
    ([0, 20], 276), ([0, 22], 278), ([0, 47], 303), ([0, 17], 273), ([0, 45], 301),
    ([0, 21], 277), ([0, 44], 300), ([0, 120], 376), ([0, 121], 377), ([0, 122], 378),
    ([0, 123], 379), ([0, 124], 380), ([0, 125], 381), ([0, 126], 382), ([0, 127], 383),
    ([0, 128], 384), ([0, 129], 385), ([0, 59], 28), ([0, 60], -1), ([0, 61], -2), ([0, 62], -3),
    ([0, 63], -4), ([0, 64], -5), ([0, 65], -6), ([0, 66], -7), ([0, 67], -8), ([0, 68], -9),
    ([0, 133], -40), ([0, 134], -41), ([0, 84], -10), ([0, 85], -11), ([0, 86], -12),
    ([0, 87], -13), ([0, 88], -14), ([0, 89], -15), ([0, 90], -16), ([0, 91], -17),
    ([0, 92], -18), ([0, 93], -19), ([0, 135], -42), ([0, 136], -43), ([0, 94], -20),
    ([0, 95], -21), ([0, 96], -22), ([0, 97], -23), ([0, 98], -24), ([0, 99], -25),
    ([0, 100], -26), ([0, 101], -27), ([0, 102], -28), ([0, 103], -29), ([0, 137], -44),
    ([0, 138], -45), ([0, 104], -30), ([0, 105], -31), ([0, 106], -32), ([0, 107], -33),
    ([0, 108], -34), ([0, 109], -35), ([0, 110], -36), ([0, 111], -37), ([0, 112], -38),
    ([0, 113], -39), ([0, 139], -46), ([0, 140], -47), ([8, 14], 8), ([27, 1], 27), ([9, 15], 9),
    ([0, 15], 271), ([0, 14], 270), ([0, 1], 257), ([0, 165], 421), ([13, 28], 13),
    ([10, 28], 10), ([0, 28], 284), ([13, 224], 13), ([10, 224], 10), ([0, 166], 422),
    ([224, 82], 22), ([224, 83], 7), ([224, 71], 1), ([224, 79], 6), ([224, 73], 18),
    ([224, 81], 3), ([224, 72], 5), ([224, 75], 19), ([224, 80], 24), ([224, 77], 4),
    ([224, 146], 402), ([224, 147], 403), ([224, 119], 29), ([224, 117], 23), ([224, 132], 31),
    ([224, 118], 30), ([224, 141], 397), ([224, 115], 26), ([224, 145], 401), ([224, 116], 2),
    ([0, 162], 418), ([0, 163], 419), ([0, 151], 407), ([0, 159], 415), ([0, 153], 409),
    ([0, 161], 417), ([0, 152], 408), ([0, 155], 411), ([0, 160], 416), ([0, 157], 413),
    ([0, 82], 22), ([0, 83], 7), ([0, 71], 1), ([0, 79], 6), ([0, 73], 18), ([0, 81], 3),
    ([0, 72], 5), ([0, 75], 19), ([0, 80], 24), ([0, 77], 4), ([0, 146], 402), ([0, 147], 403),
    ([0, 119], 29), ([0, 117], 23), ([0, 132], 31), ([0, 118], 30), ([0, 141], 397),
    ([0, 115], 26), ([0, 145], 401), ([0, 116], 2), ([47, 224], 420), ([42, 55], 311),
    ([45, 74], 330), ([43, 78], 334), ([0, 149], 405), ([0, 150], 406), ([0, 142], 398),
    ([0, 144], 400), ([0, 164], 420), ([0, 55], 311), ([0, 74], 330), ([0, 78], 334),
];

/// The `Inkey()` code of a key, 0 for an unknown one and for KS_DISABLE.
fn code_of(name: &[u8]) -> i32 {
    KEYS.iter().find(|(n, _)| n == name).map_or(0, |(_, code)| *code)
}

/// The two characters of a key, `Chr( 0 ) + Chr( 0 )` for an unknown one.
fn name_of(code: i32) -> [u8; 2] {
    KEYS.iter().find(|(_, c)| *c == code).map_or([0, 0], |(name, _)| *name)
}

/// Sets the translation of a key, `None` removes it. Returns whether it
/// changed something.
fn translate(ctx: &mut Ctx<'_>, from: i32, to: Option<i32>) -> bool {
    let table = &mut ctx.gt.translation;
    let at = table.iter().position(|(key, _)| *key == from);
    match (at, to) {
        _ if from == 0 => return false,
        (Some(i), Some(to)) => table[i].1 = to,
        (Some(i), None) => {
            table.remove(i);
        }
        (None, Some(to)) => table.push((from, to)),
        (None, None) => return false,
    }
    true
}

/// The body of SetKXLat() and hbct_SetKXLat() on `Inkey()` codes: no key
/// removes every translation, one removes its own.
fn set(ctx: &mut Ctx<'_>, args: &[Value], code: fn(&[Value], usize) -> Option<i32>) -> Outcome {
    let done = match (args.len(), code(args, 0)) {
        (0, _) => {
            ctx.gt.translation.clear();
            true
        }
        (1, Some(from)) => translate(ctx, from, None),
        (_, Some(from)) => match code(args, 1) {
            Some(to) => translate(ctx, from, Some(to)),
            None => false,
        },
        (_, None) => false,
    };
    Ok(Value::Logical(done))
}

/// The new code of a key: 0 for a key without a translation, -1 for one
/// that is turned off.
fn get(ctx: &Ctx<'_>, code: Option<i32>) -> i32 {
    let found = ctx.gt.translation.iter().find(|(key, _)| Some(*key) == code);
    match found {
        None => 0,
        Some((_, 0)) => -1,
        Some((_, to)) => *to,
    }
}

fn by_name(args: &[Value], index: usize) -> Option<i32> {
    text(args, index).map(code_of)
}

fn by_code(args: &[Value], index: usize) -> Option<i32> {
    num(args, index).map(|_| super::long(args, index) as i32)
}

/// SetKXLat( [cKey], [cNewKey] ): translates a key to another one, or
/// turns it off with KS_DISABLE.
fn set_kxlat(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    set(ctx, args, by_name)
}

/// GetKXLat( cKey ): the new key; 0 without a translation, -1 for a key
/// that is turned off (numbers, as in Harbour).
fn get_kxlat(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    Ok(int(i64::from(get(ctx, by_name(args, 0)))))
}

/// SetKXTab( [cTable] ): the whole table, four characters for a key; none
/// removes every translation.
fn set_kxtab(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    ctx.gt.translation.clear();
    let table = text(args, 0).unwrap_or(b"");
    for entry in table.chunks_exact(4) {
        translate(ctx, code_of(&entry[..2]), Some(code_of(&entry[2..])));
    }
    Ok(Value::Logical(true))
}

/// GetKXTab().
fn get_kxtab(ctx: &mut Ctx<'_>, _args: &[Value]) -> Outcome {
    let table = ctx.gt.translation.iter();
    let names = table.flat_map(|(from, to)| [name_of(*from), name_of(*to)]);
    Ok(Value::string(names.flatten().collect::<Vec<u8>>()))
}

/// hbct_SetKXLat( [nKey], [nNewKey] ): `SetKXLat()` with `Inkey()` codes.
fn hbct_set_kxlat(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    set(ctx, args, by_code)
}

/// hbct_GetKXLat( nKey ).
fn hbct_get_kxlat(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    Ok(int(i64::from(get(ctx, by_code(args, 0)))))
}

/// hbct_SetKXTab( hTable ): a hash of codes and new codes.
fn hbct_set_kxtab(ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    let Some(Value::Hash(table)) = args.first() else {
        return Ok(Value::Logical(false));
    };
    let table = ctx.heap.hash(*table);
    let pairs: Vec<(i32, i32)> = table
        .keys()
        .iter()
        .zip(table.values())
        .filter_map(|(from, to)| Some((from.param_num()? as i32, to.param_num()? as i32)))
        .collect();
    ctx.gt.translation.clear();
    for (from, to) in pairs {
        translate(ctx, from, Some(to));
    }
    Ok(Value::Logical(true))
}

/// hbct_GetKXTab(): the table as a hash.
fn hbct_get_kxtab(ctx: &mut Ctx<'_>, _args: &[Value]) -> Outcome {
    let mut table = Hash::new();
    for (from, to) in &ctx.gt.translation {
        table.insert(int(i64::from(*from)), int(i64::from(*to)));
    }
    Ok(Value::Hash(ctx.heap.new_hash(table)))
}

/// __hbct_key_c_to_n( cKey ): the `Inkey()` code of a key of `ctscan.ch`,
/// NIL for no string.
fn key_c_to_n(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    Ok(by_name(args, 0).map_or(Value::Nil, |code| int(i64::from(code))))
}

/// __hbct_key_n_to_c( nKey ): the other direction.
fn key_n_to_c(_ctx: &mut Ctx<'_>, args: &[Value]) -> Outcome {
    Ok(Value::string(by_code(args, 0).map_or([0, 0], name_of)))
}
