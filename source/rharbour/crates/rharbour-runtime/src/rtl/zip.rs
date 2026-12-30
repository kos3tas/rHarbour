//! Compression in memory: `hb_ZCompress()` and its family of Harbour
//! (`hbzlib.c`) and `HB_Compress()` of xHarbour (`hbcomprs.c`). The streams
//! are zlib and gzip. ZIP archives are in [`super::ziparc`].

use super::hb::{int, text};
use crate::error::RtError;
use crate::pscript::deflate::{self, Damage};
use crate::value::Value;
use crate::{Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("HB_ZCOMPRESS", |ctx, args| compress(ctx, args, "HB_ZCOMPRESS", deflate::zlib)),
    ("HB_GZCOMPRESS", |ctx, args| compress(ctx, args, "HB_GZCOMPRESS", deflate::gzip)),
    ("HB_ZUNCOMPRESS", hb_zuncompress),
    ("HB_ZUNCOMPRESSLEN", hb_zuncompresslen),
    ("HB_ZCOMPRESSBOUND", |_, args| bound(args, "HB_ZCOMPRESSBOUND", 0)),
    ("HB_GZCOMPRESSBOUND", |_, args| bound(args, "HB_GZCOMPRESSBOUND", 12)),
    ("HB_ZERROR", error_text),
    ("HB_COMPRESS", hb_compress),
    ("HB_UNCOMPRESS", hb_uncompress),
    ("HB_COMPRESSBUFLEN", hb_compressbuflen),
    ("HB_COMPRESSERROR", |ctx, _| Ok(int(i64::from(ctx.settings.compress_error)))),
    ("HB_COMPRESSERRORDESC", error_text),
];

type Result<T> = std::result::Result<T, RtError>;

/// The result codes of zlib.
const OK: i32 = 0;
const DATA_ERROR: i32 = -3;
const BUF_ERROR: i32 = -5;

fn number(args: &[Value], index: usize) -> Option<i64> {
    args.get(index).filter(|a| a.is_numeric()).and_then(Value::as_f64).map(|n| n as i64)
}

fn by_ref(ctx: &Ctx<'_>, index: usize) -> bool {
    matches!(ctx.refs.get(index), Some(Value::Ref(_)))
}

fn unpack(data: &[u8]) -> std::result::Result<Vec<u8>, i32> {
    deflate::unpack(data).map_err(|damage| match damage {
        Damage::Data => DATA_ERROR,
        Damage::Truncated => BUF_ERROR,
    })
}

/// Hands over the data the way the second argument (a length or a buffer
/// by reference) and the third one (the result by reference) ask for.
fn deliver(
    ctx: &mut Ctx<'_>,
    args: &[Value],
    data: std::result::Result<Vec<u8>, i32>,
) -> Value {
    let buffer = text(args, 1).filter(|_| by_ref(ctx, 1));
    let room = match buffer {
        Some(b) => Some(b.len()),
        None => number(args, 1).map(|n| n.max(0) as usize),
    };
    let data = data.and_then(|d| if room.is_some_and(|r| d.len() > r) { Err(BUF_ERROR) } else { Ok(d) });
    let code = data.as_ref().err().copied().unwrap_or(OK);
    if let (Some(buffer), Ok(data)) = (buffer, &data) {
        let mut filled = buffer.to_vec();
        filled[..data.len()].copy_from_slice(data);
        ctx.set_ref(1, Value::string(filled));
    }
    ctx.set_ref(2, int(i64::from(code)));
    data.map_or(Value::Nil, Value::string)
}

/// hb_ZCompress( cData, [nLen | @cBuffer], [@nResult], [nLevel] ): NIL when
/// the buffer is too small.
fn compress(
    ctx: &mut Ctx<'_>,
    args: &[Value],
    name: &'static str,
    pack: fn(&[u8], i64) -> Vec<u8>,
) -> Result<Value> {
    let Some(data) = text(args, 0) else {
        return Err(RtError::arg(3012, name, args));
    };
    if data.is_empty() {
        ctx.set_ref(2, int(0));
        return Ok(Value::string(""));
    }
    Ok(deliver(ctx, args, Ok(pack(data, number(args, 3).unwrap_or(-1)))))
}

/// hb_ZUncompress( cData, [nLen | @cBuffer], [@nResult] ): a zlib or gzip
/// stream; NIL when it is damaged.
fn hb_zuncompress(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let Some(data) = text(args, 0) else {
        return Err(RtError::arg(3012, "HB_ZUNCOMPRESS", args));
    };
    if data.is_empty() {
        ctx.set_ref(2, int(0));
        return Ok(Value::string(""));
    }
    let data = unpack(data);
    Ok(deliver(ctx, args, data))
}

/// hb_ZUncompressLen( cData, [@nResult] ): -1 for a damaged stream.
fn hb_zuncompresslen(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let Some(data) = text(args, 0) else {
        return Err(RtError::arg(3012, "HB_ZUNCOMPRESSLEN", args));
    };
    let data = if data.is_empty() { Ok(Vec::new()) } else { unpack(data) };
    ctx.set_ref(1, int(i64::from(data.as_ref().err().copied().unwrap_or(OK))));
    Ok(int(data.map_or(-1, |d| d.len() as i64)))
}

/// hb_ZCompressBound( cData | nLen ): room that is always enough.
fn bound(args: &[Value], name: &'static str, more: i64) -> Result<Value> {
    let Some(len) = text(args, 0).map(|s| s.len() as i64).or_else(|| number(args, 0)) else {
        return Err(RtError::arg(3012, name, args));
    };
    Ok(int(len + (len >> 12) + (len >> 14) + (len >> 25) + 13 + more))
}

/// The text of a result code.
fn error_text(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    Ok(Value::string(match number(args, 0).unwrap_or(0) {
        2 => "need dictionary",
        1 => "stream end",
        -1 => "file error",
        -2 => "stream error",
        -3 => "data error",
        -4 => "insufficient memory",
        -5 => "buffer error",
        -6 => "incompatible version",
        _ => "",
    }))
}

// ----- xHarbour ------------------------------------------------------------

/// The first `len` bytes when the caller gives a length.
fn part(data: &[u8], len: Option<i64>) -> &[u8] {
    &data[..len.map_or(data.len(), |n| data.len().min(n.max(0) as usize))]
}

/// A buffer by reference of at least `room` bytes; the error of a missing
/// or short one.
fn buffer(ctx: &Ctx<'_>, args: &[Value], index: usize, room: i64, name: &'static str) -> Result<Vec<u8>> {
    match text(args, index) {
        Some(b) if by_ref(ctx, index) && room >= 0 && b.len() as i64 >= room => Ok(b.to_vec()),
        _ => Err(RtError::arg(3012, name, &super::param_errors(args, 1))),
    }
}

/// HB_Compress( [nLevel,] cSource, [nLen] ) → the stream or NIL, or
/// HB_Compress( [nLevel,] cSource, nLen, @cDest, @nDestLen ) → the result
/// code.
fn hb_compress(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let first = usize::from(args.first().is_some_and(Value::is_numeric));
    let Some(source) = text(args, first) else {
        return Err(RtError::arg(3012, "HB_COMPRESS", &super::param_errors(args, 1)));
    };
    let source = part(source, number(args, first + 1));
    let level = if first == 1 { number(args, 0).unwrap_or(-1) } else { -1 };
    if args.len() != first + 4 {
        ctx.settings.compress_error = OK;
        return Ok(Value::string(deflate::zlib(source, level)));
    }
    let room = number(args, first + 3).filter(|&n| n > 0 && by_ref(ctx, first + 3)).unwrap_or(-1);
    let mut dest = buffer(ctx, args, first + 2, room, "HB_COMPRESS")?;
    let data = deflate::zlib(source, level);
    let code = if data.len() as i64 > room {
        BUF_ERROR
    } else {
        dest[..data.len()].copy_from_slice(&data);
        ctx.set_ref(first + 2, Value::string(dest));
        ctx.set_ref(first + 3, int(data.len() as i64));
        OK
    };
    ctx.settings.compress_error = code;
    Ok(int(i64::from(code)))
}

/// HB_Uncompress( nDestLen, cSource, [nLen] ) → the data or NIL, or
/// HB_Uncompress( nDestLen, cSource, nLen, @cDest ) → the result code.
fn hb_uncompress(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let (Some(room), Some(source)) = (number(args, 0), text(args, 1)) else {
        return Err(RtError::arg(3012, "HB_UNCOMPRESS", &super::param_errors(args, 1)));
    };
    let source = part(source, number(args, 2));
    let dest = match args.len() {
        4 => Some(buffer(ctx, args, 3, room, "HB_UNCOMPRESS")?),
        _ => None,
    };
    // `uncompress()` of zlib takes a stream without its end for damaged and
    // reports only missing room as a buffer error.
    let data = deflate::unpack(source).map_err(|_| DATA_ERROR);
    let data = data.and_then(|d| if d.len() as i64 > room { Err(BUF_ERROR) } else { Ok(d) });
    let code = data.as_ref().err().copied().unwrap_or(OK);
    ctx.settings.compress_error = code;
    let Some(mut dest) = dest else {
        return Ok(data.map_or(Value::Nil, Value::string));
    };
    if let Ok(data) = data {
        dest[..data.len()].copy_from_slice(&data);
        ctx.set_ref(3, Value::string(dest));
    }
    Ok(int(i64::from(code)))
}

/// HB_CompressBufLen( nLen ): room for the stream as xHarbour counts it.
fn hb_compressbuflen(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value> {
    let len = number(args, 0).unwrap_or(0);
    Ok(int(len + len / 100 * 15 + 12 + if len % 100 != 0 { 15 } else { 0 }))
}
