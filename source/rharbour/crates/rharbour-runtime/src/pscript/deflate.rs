//! zlib streams (RFC 1950/1951) of the PageScript-compatible printing:
//! unpacking the image data of PNG files and compressing the streams of
//! PDF documents. The deflate streams themselves are in [`crate::zip`].

use crate::zip::{Fault, Inflater, Packer};

/// The data of a zlib stream, `None` when it is damaged.
pub fn inflate_zlib(data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < 2 || data[0] & 0x0F != 8 {
        return None;
    }
    inflate(&data[2..])
}

/// The data of a raw deflate stream.
pub fn inflate(data: &[u8]) -> Option<Vec<u8>> {
    Inflater::new(data).read_all().ok().map(|(out, _)| out)
}

/// Why a stream could not be read.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Damage {
    /// The data are not what was written.
    Data,
    /// The end is missing.
    Truncated,
}

/// The data of a zlib or gzip stream with its check sum verified; what
/// follows the stream is left alone.
pub fn unpack(data: &[u8]) -> Result<Vec<u8>, Damage> {
    let gzip = data.starts_with(&[0x1F, 0x8B]);
    let start = if gzip { gzip_header(data)? } else { zlib_header(data)? }.min(data.len());
    let (out, spare) = Inflater::new(&data[start..]).read_all().map_err(|fault| match fault {
        Fault::Data | Fault::File(_) => Damage::Data,
        Fault::Truncated => Damage::Truncated,
    })?;
    let end = data.len() - spare;
    let size = if gzip { 8 } else { 4 };
    let sum = data.get(end..end + size).ok_or(Damage::Truncated)?;
    let good = if gzip {
        let crc = crate::rtl::crc32(0, &out).to_le_bytes();
        let len = (out.len() as u32).to_le_bytes();
        sum == [crc, len].concat()
    } else {
        sum == adler32(1, &out).to_be_bytes()
    };
    if good { Ok(out) } else { Err(Damage::Data) }
}

fn zlib_header(data: &[u8]) -> Result<usize, Damage> {
    let [method, flags, ..] = data else {
        return Err(Damage::Truncated);
    };
    let check = u16::from_be_bytes([*method, *flags]) % 31 == 0;
    // A window over 32 KB or a preset dictionary is not zlib of today.
    if check && method & 0x0F == 8 && method >> 4 <= 7 && flags & 0x20 == 0 {
        Ok(2)
    } else {
        Err(Damage::Data)
    }
}

/// The length of the header of a gzip stream (RFC 1952).
fn gzip_header(data: &[u8]) -> Result<usize, Damage> {
    let byte = |at: usize| data.get(at).copied().ok_or(Damage::Truncated);
    if byte(2)? != 8 {
        return Err(Damage::Data);
    }
    let flags = byte(3)?;
    let mut at = 10;
    if flags & 4 != 0 {
        at += 2 + usize::from(u16::from_le_bytes([byte(at)?, byte(at + 1)?]));
    }
    // The name and the comment, both closed by a zero byte.
    for flag in [8, 16] {
        if flags & flag != 0 {
            while byte(at)? != 0 {
                at += 1;
            }
            at += 1;
        }
    }
    if flags & 2 != 0 {
        at += 2;
    }
    Ok(at)
}

/// Adler-32 (RFC 1950), continuing from `sum`; 1 starts a new one.
pub fn adler32(sum: u32, data: &[u8]) -> u32 {
    let (mut a, mut b) = (sum & 0xFFFF, sum >> 16);
    for &byte in data {
        a = (a + u32::from(byte)) % 65521;
        b = (b + a) % 65521;
    }
    b << 16 | a
}

/// A zlib stream of the data at the usual level.
pub fn compress_zlib(data: &[u8]) -> Vec<u8> {
    zlib(data, -1)
}

/// A zlib stream of the data; the level is 0 to 9, or -1 for the usual one.
pub fn zlib(data: &[u8], level: i64) -> Vec<u8> {
    let mut out = match level {
        0 | 1 => vec![0x78, 0x01],
        2..=5 => vec![0x78, 0x5E],
        7..=9 => vec![0x78, 0xDA],
        _ => vec![0x78, 0x9C],
    };
    out.extend(deflate(data, level));
    out.extend_from_slice(&adler32(1, data).to_be_bytes());
    out
}

/// A gzip stream of the data, without a name and time.
pub fn gzip(data: &[u8], level: i64) -> Vec<u8> {
    let mut out = vec![0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 0xFF];
    out.extend(deflate(data, level));
    out.extend_from_slice(&crate::rtl::crc32(0, data).to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out
}

/// A raw deflate stream of the data.
fn deflate(data: &[u8], level: i64) -> Vec<u8> {
    let mut out = Vec::new();
    let mut packer = Packer::new(level);
    packer.write(data, &mut out);
    packer.finish(&mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let text: Vec<u8> = b"abcabcabcabc hello hello hello 0 0 0 1 rg 0 0 0 1 rg "
            .iter()
            .cycle()
            .take(5000)
            .copied()
            .chain((0..=255u8).cycle().take(3000))
            .collect();
        let z = compress_zlib(&text);
        assert!(z.len() < text.len());
        assert_eq!(inflate_zlib(&z).unwrap(), text);
        assert_eq!(inflate_zlib(&compress_zlib(b"")).unwrap(), b"");
    }

    #[test]
    fn checked_streams() {
        let text = b"hello hello hello hello";
        for z in [compress_zlib(text), gzip(text, -1)] {
            assert_eq!(unpack(&z).unwrap(), text);
            assert_eq!(unpack(&z[..z.len() - 1]), Err(Damage::Truncated));
            assert_eq!(unpack(&z[..12]), Err(Damage::Truncated));
            let mut bad = z.clone();
            *bad.last_mut().unwrap() ^= 1;
            assert_eq!(unpack(&bad), Err(Damage::Data));
        }
        assert_eq!(unpack(b"plain text"), Err(Damage::Data));
        assert_eq!(unpack(b""), Err(Damage::Truncated));
    }

    #[test]
    fn data_that_cannot_shrink() {
        let data: Vec<u8> = (0..70_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8 | 0x90).collect();
        let z = compress_zlib(&data);
        assert!(z.len() <= data.len() + 16);
        assert_eq!(unpack(&z).unwrap(), data);
    }

    #[test]
    fn stored_block() {
        // zlib header, final stored block of 3 bytes, Adler-32.
        let z = [0x78, 0x01, 0x01, 3, 0, 0xFC, 0xFF, b'a', b'b', b'c', 0, 0, 0, 0];
        assert_eq!(inflate_zlib(&z).unwrap(), b"abc");
    }
}
