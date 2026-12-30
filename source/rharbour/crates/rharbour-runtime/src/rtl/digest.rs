//! Digests, encodings and time helpers of Harbour used by network code:
//! hb_MD5(), hb_SHA*(), hb_HMAC_*(), hb_CRC32(), hb_Base64*(),
//! hb_StrToHex(), hb_HexToStr(), hb_UTCOffset(), hb_MilliSeconds().

use super::param_errors;
use crate::cipher::{self, Blowfish};
use crate::error::{gen, RtError};
use crate::pscript::deflate;
use crate::value::Value;
use crate::{Builtin, Ctx};
use ring::{digest, hmac};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("HB_MD5", hb_md5),
    ("HB_MD5FILE", hb_md5file),
    ("HB_SHA1", hb_sha1),
    ("HB_SHA224", hb_sha224),
    ("HB_HMAC_SHA224", hb_hmac_sha224),
    ("HB_BLOWFISHKEY", hb_blowfishkey),
    ("HB_BLOWFISHENCRYPT", hb_blowfishencrypt),
    ("HB_BLOWFISHDECRYPT", hb_blowfishdecrypt),
    ("HB_BLOWFISHENCRYPT_CFB", hb_blowfishencrypt_cfb),
    ("HB_BLOWFISHDECRYPT_CFB", hb_blowfishdecrypt_cfb),
    ("HB_MD5ENCRYPT", |_, args| Ok(md5_cipher(args, true))),
    ("HB_MD5DECRYPT", |_, args| Ok(md5_cipher(args, false))),
    ("HB_CRYPT", |_, args| Ok(Value::string(cipher::nxs(bytes(args, 0), bytes(args, 1), true)))),
    ("HB_DECRYPT", |_, args| Ok(Value::string(cipher::nxs(bytes(args, 0), bytes(args, 1), false)))),
    ("HB_SHA256", hb_sha256),
    ("HB_SHA384", hb_sha384),
    ("HB_SHA512", hb_sha512),
    ("HB_HMAC_MD5", hb_hmac_md5),
    ("HB_HMAC_SHA1", hb_hmac_sha1),
    ("HB_HMAC_SHA256", hb_hmac_sha256),
    ("HB_HMAC_SHA384", hb_hmac_sha384),
    ("HB_HMAC_SHA512", hb_hmac_sha512),
    ("HB_CRC32", hb_crc32),
    ("HB_BASE64ENCODE", hb_base64encode),
    ("HB_BASE64DECODE", hb_base64decode),
    ("HB_STRTOHEX", hb_strtohex),
    ("HB_HEXTOSTR", hb_hextostr),
    ("STRTOHEX", strtohex),
    ("HEXTOSTR", hextostr),
    ("HB_MILLISECONDS", hb_milliseconds),
    ("HB_ADLER32", hb_adler32),
    ("HB_CRC16", hb_crc16),
    ("HB_CRC", hb_crc),
    ("HB_CRCCT", hb_crcct),
];

fn bytes(args: &[Value], i: usize) -> &[u8] {
    match args.get(i) {
        Some(Value::String(s, _)) => s,
        _ => b"",
    }
}

fn raw(args: &[Value], i: usize) -> bool {
    matches!(args.get(i), Some(Value::Logical(true)))
}

/// Lower case hex digits, as the digest functions of Harbour return them.
fn hex(data: &[u8]) -> Vec<u8> {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    data.iter().flat_map(|&b| [DIGITS[usize::from(b >> 4)], DIGITS[usize::from(b & 15)]]).collect()
}

fn result(digest: &[u8], raw: bool) -> Value {
    Value::string(if raw { digest.to_vec() } else { hex(digest) })
}

/// hb_MD5( cData, [lRaw] ).
fn hb_md5(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(result(&crate::pscript::crypt::md5(bytes(args, 0)), raw(args, 1)))
}

/// hb_SHA224( cData, [lRaw] ).
fn hb_sha224(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(result(&cipher::sha224(bytes(args, 0)), raw(args, 1)))
}

/// hb_HMAC_SHA224( cData, cKey, [lRaw] ).
fn hb_hmac_sha224(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(result(&cipher::hmac_sha224(bytes(args, 1), bytes(args, 0)), raw(args, 2)))
}

/// hb_blowfishKey( cPassword ): the key for the other functions; NIL for
/// an empty password.
fn hb_blowfishkey(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(match bytes(args, 0) {
        b"" => Value::Nil,
        password => Value::string(Blowfish::new(password).to_bytes()),
    })
}

/// The key and the text of a Blowfish function; NIL without them, "" for
/// an empty text.
fn blowfish(args: &[Value], work: impl Fn(&Blowfish, &[u8]) -> Option<Vec<u8>>) -> Value {
    match (Blowfish::from_bytes(bytes(args, 0)), args.get(1)) {
        (Some(_), Some(Value::String(text, _))) if text.is_empty() => Value::string(""),
        (Some(key), Some(Value::String(text, _))) => work(&key, text).map_or(Value::Nil, Value::string),
        _ => Value::Nil,
    }
}

/// hb_blowfishEncrypt( cKey, cText, [lRaw] ): blocks of 8 bytes; the last
/// one is filled (ANSI X.923), with `lRaw` only by zeros.
fn hb_blowfishencrypt(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(blowfish(args, |key, text| Some(key.encrypt_blocks(text, raw(args, 2)))))
}

/// hb_blowfishDecrypt( cKey, cCipher, [lRaw] ): NIL for a wrong text.
fn hb_blowfishdecrypt(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(blowfish(args, |key, text| key.decrypt_blocks(text, raw(args, 2))))
}

/// hb_blowfishEncrypt_CFB( cKey, cText, [cSeed] ): keeps the length.
fn hb_blowfishencrypt_cfb(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(blowfish(args, |key, text| Some(key.feedback(text, bytes(args, 2), true))))
}

/// hb_blowfishDecrypt_CFB( cKey, cCipher, [cSeed] ).
fn hb_blowfishdecrypt_cfb(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(blowfish(args, |key, text| Some(key.feedback(text, bytes(args, 2), false))))
}

/// hb_MD5Encrypt( cText, cPassword ), hb_MD5Decrypt(): NIL without a
/// password.
fn md5_cipher(args: &[Value], encrypt: bool) -> Value {
    match (args.first(), bytes(args, 1)) {
        (Some(Value::String(text, _)), password) if !password.is_empty() => {
            Value::string(cipher::md5_feedback(text, password, encrypt))
        }
        _ => Value::Nil,
    }
}

/// hb_MD5File( cFileName, [lRaw] ): "" when the file cannot be read.
fn hb_md5file(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let name = String::from_utf8_lossy(bytes(args, 0)).into_owned();
    match std::fs::read(name) {
        Ok(data) => Ok(result(&crate::pscript::crypt::md5(&data), raw(args, 1))),
        Err(_) => Ok(Value::string(Vec::new())),
    }
}

fn sha(args: &[Value], algorithm: &'static digest::Algorithm) -> Value {
    result(digest::digest(algorithm, bytes(args, 0)).as_ref(), raw(args, 1))
}

/// hb_SHA1( cData, [lRaw] ).
fn hb_sha1(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(sha(args, &digest::SHA1_FOR_LEGACY_USE_ONLY))
}

fn hb_sha256(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(sha(args, &digest::SHA256))
}

fn hb_sha384(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(sha(args, &digest::SHA384))
}

fn hb_sha512(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(sha(args, &digest::SHA512))
}

/// HMAC with MD5 (RFC 2104), which ring does not offer.
fn hmac_md5(key: &[u8], data: &[u8]) -> [u8; 16] {
    let md5 = crate::pscript::crypt::md5;
    let mut block = [0u8; 64];
    if key.len() > 64 {
        block[..16].copy_from_slice(&md5(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut inner: Vec<u8> = block.iter().map(|b| b ^ 0x36).collect();
    inner.extend_from_slice(data);
    let mut outer: Vec<u8> = block.iter().map(|b| b ^ 0x5c).collect();
    outer.extend_from_slice(&md5(&inner));
    md5(&outer)
}

/// hb_HMAC_MD5( cData, cKey, [lRaw] ).
fn hb_hmac_md5(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(result(&hmac_md5(bytes(args, 1), bytes(args, 0)), raw(args, 2)))
}

fn hmac_with(args: &[Value], algorithm: hmac::Algorithm) -> Value {
    let key = hmac::Key::new(algorithm, bytes(args, 1));
    result(hmac::sign(&key, bytes(args, 0)).as_ref(), raw(args, 2))
}

fn hb_hmac_sha1(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(hmac_with(args, hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY))
}

fn hb_hmac_sha256(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(hmac_with(args, hmac::HMAC_SHA256))
}

fn hb_hmac_sha384(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(hmac_with(args, hmac::HMAC_SHA384))
}

fn hb_hmac_sha512(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(hmac_with(args, hmac::HMAC_SHA512))
}

/// CRC-32 of zlib (polynomial 0xEDB88320), continuing from `crc`.
pub(crate) fn crc32(mut crc: u32, data: &[u8]) -> u32 {
    /// What a byte does to the sum when 0 to 7 bytes follow it.
    const TABLES: [[u32; 256]; 8] = {
        let mut tables = [[0u32; 256]; 8];
        let mut i = 0;
        while i < 256 {
            let mut value = i as u32;
            let mut bit = 0;
            while bit < 8 {
                value = if value & 1 != 0 { (value >> 1) ^ 0xEDB8_8320 } else { value >> 1 };
                bit += 1;
            }
            tables[0][i] = value;
            i += 1;
        }
        i = 0;
        while i < 256 * 7 {
            let before = tables[i / 256][i % 256];
            tables[i / 256 + 1][i % 256] = (before >> 8) ^ tables[0][(before & 0xFF) as usize];
            i += 1;
        }
        tables
    };
    crc = !crc;
    let mut words = data.chunks_exact(8);
    for word in &mut words {
        let start = crc.to_le_bytes();
        crc = 0;
        for (i, &byte) in word.iter().enumerate() {
            let byte = if i < 4 { byte ^ start[i] } else { byte };
            crc ^= TABLES[7 - i][usize::from(byte)];
        }
    }
    for &byte in words.remainder() {
        crc = (crc >> 8) ^ TABLES[0][usize::from(crc as u8 ^ byte)];
    }
    !crc
}

/// hb_CRC32( cData, [nStart] ).
fn hb_crc32(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (data, start) = sum_args(args, "HB_CRC32")?;
    Ok(Value::int_put(i64::from(crc32(start as u32, data))))
}

fn number(args: &[Value], i: usize) -> Option<i64> {
    args.get(i).and_then(Value::param_num).map(|n| n as i64)
}

/// The data of a check sum and the value it goes on from.
fn sum_args<'a>(args: &'a [Value], name: &'static str) -> Result<(&'a [u8], u64), RtError> {
    match args.first() {
        Some(Value::String(s, _)) => Ok((s, number(args, 1).unwrap_or(0) as u64)),
        _ => Err(RtError::base(gen::ARG, 3012, name, args)),
    }
}

/// The polynomial with its top bit; CRC-16-CCITT when it is not given.
fn polynomial(args: &[Value]) -> u64 {
    match number(args, 2).unwrap_or(0) as u64 {
        0 => 0x11021,
        n => n,
    }
}

/// hb_Adler32( cData, [nStart] ).
pub(super) fn hb_adler32(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (data, start) = sum_args(args, "HB_ADLER32")?;
    Ok(Value::int_put(i64::from(deflate::adler32(start as u32, data))))
}

/// hb_CRC16( cData, [nStart] ): polynomial 0x8005, reflected.
fn hb_crc16(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (data, start) = sum_args(args, "HB_CRC16")?;
    let mut crc = !(start as u16);
    for &b in data {
        crc ^= u16::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { crc >> 1 ^ 0xA001 } else { crc >> 1 };
        }
    }
    Ok(Value::int_put(i64::from(!crc)))
}

/// hb_CRC( cData, [nStart], [nPolynomial] ): any reflected CRC, inverted at
/// both ends.
fn hb_crc(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (data, mut crc) = sum_args(args, "HB_CRC")?;
    let poly = polynomial(args);
    let bits = poly.ilog2();
    if !data.is_empty() && bits > 0 {
        let reversed = (poly ^ 1 << bits).reverse_bits() >> (64 - bits);
        let mask = (1u64 << bits) - 1;
        crc ^= mask;
        for &b in data {
            crc ^= u64::from(b);
            for _ in 0..8 {
                crc = if crc & 1 != 0 { crc >> 1 ^ reversed } else { crc >> 1 };
            }
        }
        crc ^= mask;
    }
    Ok(Value::int_put(crc as i64))
}

/// hb_CRCCT( cData, [nStart], [nPolynomial] ): any CRC from the top bit
/// down, not inverted.
fn hb_crcct(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (data, mut crc) = sum_args(args, "HB_CRCCT")?;
    let mut poly = polynomial(args);
    let mut bits = poly.ilog2();
    if !data.is_empty() && bits > 0 {
        // A shorter one is counted in the top bits of a byte.
        let up = 8u32.saturating_sub(bits);
        poly <<= up;
        crc <<= up;
        bits += up;
        let top = 1u64 << (bits - 1);
        for &b in data {
            crc ^= u64::from(b) << (bits - 8);
            for _ in 0..8 {
                crc = if crc & top != 0 { crc << 1 ^ poly } else { crc << 1 };
            }
        }
        crc = (crc & (top << 1).wrapping_sub(1)) >> up;
    }
    Ok(Value::int_put(crc as i64))
}

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Base64 (RFC 4648) with CR LF after every `line` characters (0 = one
/// line).
pub(crate) fn base64_encode(data: &[u8], line: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len().div_ceil(3) * 4 + 2);
    let mut column = 0;
    for chunk in data.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for i in 0..4 {
            if line > 0 && column == line {
                out.extend_from_slice(b"\r\n");
                column = 0;
            }
            out.push(if i <= chunk.len() { BASE64[(n >> (18 - 6 * i) & 63) as usize] } else { b'=' });
            column += 1;
        }
    }
    out
}

/// Decodes Base64; characters outside the alphabet are skipped.
pub(crate) fn base64_decode(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0);
    for &c in text {
        if c == b'=' {
            break;
        }
        let Some(v) = BASE64.iter().position(|&b| b == c) else {
            continue;
        };
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

/// hb_Base64Encode( cData, [nLineLength] ).
fn hb_base64encode(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let line = args.get(1).and_then(Value::param_num).map_or(0, |n| n.max(0.0) as usize);
    Ok(Value::string(base64_encode(bytes(args, 0), line)))
}

fn hb_base64decode(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::string(base64_decode(bytes(args, 0))))
}

/// hb_StrToHex( cData, [cSeparator] ): upper case digits.
fn hb_strtohex(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(Value::String(data, _)) = args.first() else {
        return Err(RtError::arg(3012, "HB_STRTOHEX", &param_errors(args, args.len().max(1))));
    };
    let sep = bytes(args, 1);
    let mut out = Vec::new();
    for (i, b) in data.iter().enumerate() {
        if i > 0 {
            out.extend_from_slice(sep);
        }
        out.extend(hex(&[*b]).iter().map(u8::to_ascii_uppercase));
    }
    Ok(Value::string(out))
}

/// hb_HexToStr( cHex ): pairs of hex digits, other characters skipped.
fn hb_hextostr(_ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(Value::String(text, _)) = args.first() else {
        return Err(RtError::arg(3012, "HB_HEXTOSTR", &param_errors(args, args.len().max(1))));
    };
    let digits: Vec<u8> = text.iter().filter_map(|c| (*c as char).to_digit(16).map(|d| d as u8)).collect();
    Ok(Value::string(digits.chunks(2).filter(|p| p.len() == 2).map(|p| p[0] << 4 | p[1]).collect::<Vec<u8>>()))
}

/// StrToHex( cData, [cSeparator] ) of xHarbour.
fn strtohex(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    hb_strtohex(ctx, args).map_err(|_| RtError::arg(3012, "STRTOHEX", &param_errors(args, 2)))
}

/// HexToStr( cHex ) of xHarbour.
fn hextostr(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    hb_hextostr(ctx, args).map_err(|_| RtError::arg(3012, "HEXTOSTR", &param_errors(args, 1)))
}

fn unix_now() -> std::time::Duration {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default()
}

/// Seconds the local time is ahead of UTC.
pub(crate) fn utc_offset() -> i64 {
    let now = unix_now().as_secs() as i64;
    let (y, m, d, secs) = crate::clock::local_time(now);
    let days = i64::from(crate::date::encode(y, m, d)) - i64::from(crate::date::encode(1970, 1, 1));
    let local = days * 86_400 + secs;
    // Whole minutes; the clock moved between the two readings at most.
    ((local - now) as f64 / 60.0).round() as i64 * 60
}


/// hb_MilliSeconds(): milliseconds since 1970-01-01 UTC.
fn hb_milliseconds(_ctx: &mut Ctx<'_>, _args: &[Value]) -> Result<Value, RtError> {
    Ok(Value::int_put(unix_now().as_millis() as i64))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_round_trip() {
        assert_eq!(base64_encode(b"Man", 0), b"TWFu");
        assert_eq!(base64_encode(b"Ma", 0), b"TWE=");
        assert_eq!(base64_encode(b"M", 0), b"TQ==");
        assert_eq!(base64_encode(b"abcdefgh", 4), b"YWJj\r\nZGVm\r\nZ2g=");
        assert_eq!(base64_decode(b"YWJj\r\nZGVm\r\nZ2g="), b"abcdefgh");
    }

    #[test]
    fn hmac_md5_rfc2104() {
        let key = [0x0bu8; 16];
        assert_eq!(hex(&hmac_md5(&key, b"Hi There")), b"9294727a3638bb1c13f48ef8158bfc9d");
        assert_eq!(hex(&hmac_md5(b"Jefe", b"what do ya want for nothing?")), b"750c783e6ab0b503eaa86e310a5db738");
    }

    #[test]
    fn crc32_check() {
        assert_eq!(crc32(0, b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(crc32(0, b"12345"), b"6789"), 0xCBF4_3926);
    }
}
