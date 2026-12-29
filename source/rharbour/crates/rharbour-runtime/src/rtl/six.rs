//! Native parts of the SIx Driver functions (`source/rdd/hbsix/` of
//! xHarbour): compression, encryption and the version. The functions over orders,
//! locks and tables are PRG in `lib/hbsix.prg`.

use crate::error::RtError;
use crate::lzss;
use crate::sixcrypt;
use crate::value::Value;
use crate::{Builtin, Ctx};
use std::io::{Read, Write};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("_SX_STRCOMPRESS", str_compress),
    ("_SX_STRDECOMPRESS", str_decompress),
    ("SX_FCOMPRESS", file_compress),
    ("SX_FDECOMPRESS", file_decompress),
    ("SX_VERSION", version),
    ("__SXENCRYPT", encrypt),
    ("__SXDECRYPT", decrypt),
];

/// The PRG `Sx_Encrypt()` and `Sx_Decrypt()` of `lib/hbsix.prg` take the
/// key of the area when none is given; these do the work:
/// `__SxEnCrypt( cData, cKey )` with the key cut or padded to 8 bytes.
/// Data that is no text or empty and a key that is no text return the
/// data unchanged.
fn crypt(args: &[Value], encrypt: bool) -> Value {
    let original = args.first().cloned().unwrap_or(Value::Nil);
    let (Some(data), Some(key)) = (text(args, 0), text(args, 1)) else {
        return original;
    };
    if data.is_empty() {
        return original;
    }
    let key = sixcrypt::key_of(key);
    let mut out = data.to_vec();
    if encrypt {
        sixcrypt::encrypt(&mut out, &key);
    } else {
        sixcrypt::decrypt(&mut out, &key);
    }
    Value::string(out)
}

fn encrypt(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(crypt(args, true))
}

fn decrypt(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(crypt(args, false))
}

/// The length prefix of a string stored without compression (not SIx,
/// as in xHarbour).
const STORED: u32 = 0xFFFF_FFFF;

fn text(args: &[Value], index: usize) -> Option<&[u8]> {
    match args.get(index) {
        Some(Value::String(s, _)) => Some(s),
        _ => None,
    }
}

/// _sx_StrCompress( cText ): the length in four bytes (little endian)
/// and the compressed data. When the data would grow by more than 253
/// bytes, the text is stored as it is behind the length 0xFFFFFFFF.
fn str_compress(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(data) = text(args, 0) else {
        return Ok(args.first().cloned().unwrap_or(Value::Nil));
    };
    let packed = lzss::compress(data);
    let mut out = Vec::with_capacity(packed.len() + 4);
    if packed.len() > data.len() + 253 {
        out.extend_from_slice(&STORED.to_le_bytes());
        out.extend_from_slice(data);
    } else {
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&packed);
    }
    Ok(Value::string(out))
}

/// _sx_StrDecompress( cData ): the text; the argument itself if it is not
/// compressed data.
fn str_decompress(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let original = || args.first().cloned().unwrap_or(Value::Nil);
    let Some(data) = text(args, 0).filter(|d| d.len() >= 4) else {
        return Ok(original());
    };
    let size = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
    if size == STORED {
        return Ok(Value::string(&data[4..]));
    }
    match lzss::decompress(&data[4..], size as usize) {
        Some(mut out) => {
            // SIx gives the full length even when the data end early.
            out.resize(size as usize, 0);
            Ok(Value::string(out))
        }
        None => Ok(original()),
    }
}

fn names(ctx: &Ctx<'_>, args: &[Value]) -> Option<(std::path::PathBuf, std::path::PathBuf)> {
    let source = text(args, 0).filter(|s| !s.is_empty())?;
    let target = text(args, 1).filter(|s| !s.is_empty())?;
    let page = ctx.settings.codepage;
    Some((crate::fs::os_path(source, page), crate::fs::os_path(target, page)))
}

fn read_file(path: &std::path::Path) -> Option<Vec<u8>> {
    let mut data = Vec::new();
    std::fs::File::open(path).ok()?.read_to_end(&mut data).ok()?;
    Some(data)
}

fn write_file(path: &std::path::Path, parts: &[&[u8]]) -> bool {
    let Ok(mut file) = std::fs::File::create(path) else {
        return false;
    };
    parts.iter().all(|p| file.write_all(p).is_ok())
}

/// Sx_FCompress( cSource, cTarget ): compresses a file; the target starts
/// with the original size in four bytes.
fn file_compress(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some((source, target)) = names(ctx, args) else {
        return Ok(Value::Logical(false));
    };
    let Some(data) = read_file(&source) else {
        return Ok(Value::Logical(false));
    };
    let size = (data.len() as u32).to_le_bytes();
    let packed = lzss::compress(&data);
    Ok(Value::Logical(write_file(&target, &[&size, &packed])))
}

/// Sx_FDecompress( cSource, cTarget ): decompresses a file of
/// Sx_FCompress().
fn file_decompress(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some((source, target)) = names(ctx, args) else {
        return Ok(Value::Logical(false));
    };
    let Some(data) = read_file(&source) else {
        return Ok(Value::Logical(false));
    };
    // The first four bytes are the original size.
    let body = data.get(4..).unwrap_or(&[]);
    let out = lzss::decompress(body, usize::MAX).unwrap_or_default();
    Ok(Value::Logical(write_file(&target, &[&out])))
}

/// Sx_Version( [nInfo] ): the version of the SIx functions, the same
/// as xHarbour reports; 1 the date, 2 the time, 3 the full name.
fn version(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let info = args.first().and_then(Value::param_num).map_or(0, |n| n as i64);
    Ok(match info {
        1 => Value::Date(crate::date::encode(2007, 5, 30)),
        2 => Value::string("01:00"),
        3 => Value::string("rHarbour SIx3 compatible library, 1.00.00 2007/05/30 01:00"),
        _ => Value::string("1.00.00"),
    })
}
