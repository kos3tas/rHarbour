//! zlib streams (RFC 1950/1951) of the PageScript-compatible printing:
//! inflating the image data of PNG files and compressing the streams of
//! PDF documents.

/// Bit reader of a deflate stream (least significant bit first).
struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    bit: u32,
    count: u32,
    /// Whether the data ended before the stream did.
    ended: bool,
}

impl Bits<'_> {
    fn need(&mut self, n: u32) -> Option<()> {
        while self.count < n {
            let Some(&byte) = self.data.get(self.pos) else {
                self.ended = true;
                return None;
            };
            self.pos += 1;
            self.bit |= u32::from(byte) << self.count;
            self.count += 8;
        }
        Some(())
    }

    fn take(&mut self, n: u32) -> Option<u32> {
        if n == 0 {
            return Some(0);
        }
        self.need(n)?;
        let v = self.bit & ((1 << n) - 1);
        self.bit >>= n;
        self.count -= n;
        Some(v)
    }

    fn align(&mut self) {
        self.bit = 0;
        self.count = 0;
    }
}

/// A canonical Huffman code: counts per length and symbols by code.
struct Huffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Huffman {
    fn new(lengths: &[u8]) -> Huffman {
        let mut counts = [0u16; 16];
        for &l in lengths {
            counts[l as usize] += 1;
        }
        counts[0] = 0;
        let mut offsets = [0u16; 16];
        for i in 1..16 {
            offsets[i] = offsets[i - 1] + counts[i - 1];
        }
        let mut symbols = vec![0u16; lengths.len()];
        for (s, &l) in lengths.iter().enumerate() {
            if l != 0 {
                symbols[offsets[l as usize] as usize] = s as u16;
                offsets[l as usize] += 1;
            }
        }
        Huffman { counts, symbols }
    }

    fn decode(&self, bits: &mut Bits<'_>) -> Option<u16> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..16 {
            code |= bits.take(1)? as i32;
            let count = i32::from(self.counts[len]);
            if code - count < first {
                return self.symbols.get((index + code - first) as usize).copied();
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        None
    }
}

const LEN_BASE: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LEN_EXTRA: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];

fn fixed_lengths() -> (Vec<u8>, Vec<u8>) {
    let mut lit = vec![8u8; 288];
    lit[144..256].fill(9);
    lit[256..280].fill(7);
    (lit, vec![5u8; 30])
}

/// The data of a zlib stream, `None` when it is damaged.
pub fn inflate_zlib(data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < 2 || data[0] & 0x0F != 8 {
        return None;
    }
    inflate(&data[2..])
}

/// The data of a raw deflate stream.
pub fn inflate(data: &[u8]) -> Option<Vec<u8>> {
    inflate_bits(&mut Bits { data, pos: 0, bit: 0, count: 0, ended: false })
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
    let start = if gzip { gzip_header(data)? } else { zlib_header(data)? };
    let mut bits = Bits { data, pos: start, bit: 0, count: 0, ended: false };
    let Some(out) = inflate_bits(&mut bits) else {
        return Err(if bits.ended { Damage::Truncated } else { Damage::Data });
    };
    let size = if gzip { 8 } else { 4 };
    let sum = data.get(bits.pos..bits.pos + size).ok_or(Damage::Truncated)?;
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

fn inflate_bits(bits: &mut Bits<'_>) -> Option<Vec<u8>> {
    let data = bits.data;
    let mut out: Vec<u8> = Vec::new();
    loop {
        let last = bits.take(1)?;
        match bits.take(2)? {
            0 => {
                bits.align();
                let p = bits.pos;
                let Some(head) = data.get(p..p + 4) else {
                    bits.ended = true;
                    return None;
                };
                let len = usize::from(u16::from_le_bytes([head[0], head[1]]));
                bits.ended = p + 4 + len > data.len();
                out.extend_from_slice(data.get(p + 4..p + 4 + len)?);
                bits.pos = p + 4 + len;
            }
            kind @ (1 | 2) => {
                let (lit, dist) = if kind == 1 {
                    let (l, d) = fixed_lengths();
                    (Huffman::new(&l), Huffman::new(&d))
                } else {
                    let hlit = bits.take(5)? as usize + 257;
                    let hdist = bits.take(5)? as usize + 1;
                    let hclen = bits.take(4)? as usize + 4;
                    const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
                    let mut cl = [0u8; 19];
                    for &i in ORDER.iter().take(hclen) {
                        cl[i] = bits.take(3)? as u8;
                    }
                    let code = Huffman::new(&cl);
                    let mut lengths = Vec::with_capacity(hlit + hdist);
                    while lengths.len() < hlit + hdist {
                        let sym = code.decode(bits)?;
                        match sym {
                            0..=15 => lengths.push(sym as u8),
                            16 => {
                                let prev = *lengths.last()?;
                                let n = 3 + bits.take(2)?;
                                lengths.extend(std::iter::repeat(prev).take(n as usize));
                            }
                            17 => {
                                let n = 3 + bits.take(3)?;
                                lengths.extend(std::iter::repeat(0).take(n as usize));
                            }
                            _ => {
                                let n = 11 + bits.take(7)?;
                                lengths.extend(std::iter::repeat(0).take(n as usize));
                            }
                        }
                    }
                    (Huffman::new(&lengths[..hlit]), Huffman::new(&lengths[hlit..]))
                };
                loop {
                    let sym = lit.decode(bits)? as usize;
                    if sym < 256 {
                        out.push(sym as u8);
                    } else if sym == 256 {
                        break;
                    } else {
                        let i = sym - 257;
                        let len = *LEN_BASE.get(i)? as usize + bits.take(u32::from(*LEN_EXTRA.get(i)?))? as usize;
                        let d = dist.decode(bits)? as usize;
                        let distance = *DIST_BASE.get(d)? as usize + bits.take(u32::from(*DIST_EXTRA.get(d)?))? as usize;
                        if distance > out.len() {
                            return None;
                        }
                        let start = out.len() - distance;
                        for k in 0..len {
                            out.push(out[start + k]);
                        }
                    }
                }
            }
            _ => return None,
        }
        if last == 1 {
            return Some(out);
        }
    }
}

/// Bit writer of a deflate stream.
struct Writer {
    out: Vec<u8>,
    bit: u32,
    count: u32,
}

impl Writer {
    fn put(&mut self, value: u32, n: u32) {
        self.bit |= value << self.count;
        self.count += n;
        while self.count >= 8 {
            self.out.push(self.bit as u8);
            self.bit >>= 8;
            self.count -= 8;
        }
    }

    /// A Huffman code, most significant bit first.
    fn code(&mut self, code: u32, len: u32) {
        let mut rev = 0;
        for i in 0..len {
            rev |= ((code >> i) & 1) << (len - 1 - i);
        }
        self.put(rev, len);
    }

    fn literal(&mut self, sym: u32) {
        match sym {
            0..=143 => self.code(0x30 + sym, 8),
            144..=255 => self.code(0x190 + sym - 144, 9),
            256..=279 => self.code(sym - 256, 7),
            _ => self.code(0xC0 + sym - 280, 8),
        }
    }
}

/// A zlib stream of the data.
pub fn compress_zlib(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    out.extend(deflate(data));
    out.extend_from_slice(&adler32(1, data).to_be_bytes());
    out
}

/// A gzip stream of the data, without a name and time.
pub fn compress_gzip(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 0xFF];
    out.extend(deflate(data));
    out.extend_from_slice(&crate::rtl::crc32(0, data).to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out
}

/// A raw deflate stream: the fixed codes and matches of a hash of three
/// bytes, or stored blocks when the data do not get smaller that way.
fn deflate(data: &[u8]) -> Vec<u8> {
    let packed = deflate_fixed(data);
    let blocks = data.len().div_ceil(0xFFFF).max(1);
    if packed.len() <= data.len() + 5 * blocks {
        return packed;
    }
    let mut out = Vec::with_capacity(data.len() + 5 * blocks);
    for (i, block) in data.chunks(0xFFFF).enumerate() {
        let len = block.len() as u16;
        out.push(u8::from(i + 1 == blocks));
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(block);
    }
    out
}

fn deflate_fixed(data: &[u8]) -> Vec<u8> {
    let mut w = Writer { out: Vec::new(), bit: 0, count: 0 };
    w.put(1, 1);
    w.put(1, 2);
    const HASH: usize = 1 << 15;
    let mut head = vec![usize::MAX; HASH];
    let mut i = 0;
    let hash = |p: usize| ((usize::from(data[p]) << 10) ^ (usize::from(data[p + 1]) << 5) ^ usize::from(data[p + 2])) & (HASH - 1);
    while i < data.len() {
        let mut best = 0;
        let mut best_dist = 0;
        if i + 3 <= data.len() {
            let h = hash(i);
            let cand = head[h];
            head[h] = i;
            if cand != usize::MAX && i - cand <= 32768 {
                let max = (data.len() - i).min(258);
                let mut l = 0;
                while l < max && data[cand + l] == data[i + l] {
                    l += 1;
                }
                if l >= 3 {
                    best = l;
                    best_dist = i - cand;
                }
            }
        }
        if best >= 3 {
            let li = LEN_BASE.iter().rposition(|&b| b as usize <= best).unwrap_or(0);
            w.literal(257 + li as u32);
            w.put((best - LEN_BASE[li] as usize) as u32, u32::from(LEN_EXTRA[li]));
            let di = DIST_BASE.iter().rposition(|&b| b as usize <= best_dist).unwrap_or(0);
            w.code(di as u32, 5);
            w.put((best_dist - DIST_BASE[di] as usize) as u32, u32::from(DIST_EXTRA[di]));
            for k in 1..best {
                if i + k + 3 <= data.len() {
                    head[hash(i + k)] = i + k;
                }
            }
            i += best;
        } else {
            w.literal(u32::from(data[i]));
            i += 1;
        }
    }
    w.literal(256);
    if w.count > 0 {
        w.out.push(w.bit as u8);
    }
    w.out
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
        for z in [compress_zlib(text), compress_gzip(text)] {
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
