//! QR codes of `PSQRCode()`: byte mode, error correction level M,
//! versions 1 to 40 (ISO/IEC 18004).

/// Error correction codewords per block, level M, by version.
const ECC_PER_BLOCK: [u8; 41] = [
    0, 10, 16, 26, 18, 24, 16, 18, 22, 22, 26, 30, 22, 22, 24, 24, 28, 28, 26, 26, 26, 26, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28,
    28, 28, 28, 28, 28, 28, 28, 28,
];

/// Number of blocks, level M, by version.
const BLOCKS: [u8; 41] = [
    0, 1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16, 17, 17, 18, 20, 21, 23, 25, 26, 28, 29, 31, 33, 35, 37, 38, 40,
    43, 45, 47, 49,
];

/// Bits of level M in the format information.
const LEVEL_M: u32 = 0;

/// A QR code: `size` × `size` modules, `true` dark.
pub struct QrCode {
    pub size: usize,
    modules: Vec<bool>,
    function: Vec<bool>,
}

impl QrCode {
    pub fn dark(&self, x: usize, y: usize) -> bool {
        self.modules[y * self.size + x]
    }

    fn set(&mut self, x: usize, y: usize, dark: bool) {
        self.modules[y * self.size + x] = dark;
        self.function[y * self.size + x] = true;
    }
}

/// Number of modules that carry data in a version.
fn raw_modules(version: usize) -> usize {
    let mut n = (16 * version + 128) * version + 64;
    if version >= 2 {
        let align = version / 7 + 2;
        n -= (25 * align - 10) * align - 55;
        if version >= 7 {
            n -= 36;
        }
    }
    n
}

fn data_codewords(version: usize) -> usize {
    raw_modules(version) / 8 - ECC_PER_BLOCK[version] as usize * BLOCKS[version] as usize
}

/// Centers of the alignment patterns of a version.
fn alignment(version: usize) -> Vec<usize> {
    if version == 1 {
        return Vec::new();
    }
    let count = version / 7 + 2;
    let size = version * 4 + 17;
    let step = if version == 32 { 26 } else { (version * 4 + count * 2 + 1) / (count * 2 - 2) * 2 };
    let mut result = vec![6];
    let mut pos = size - 7;
    let mut rest = Vec::new();
    for _ in 0..count - 1 {
        rest.push(pos);
        pos = pos.saturating_sub(step);
    }
    rest.reverse();
    result.extend(rest);
    result
}

/// Reed-Solomon over GF(256) with the polynomial 0x11D.
fn gf_mul(x: u8, y: u8) -> u8 {
    let mut z: u16 = 0;
    for i in (0..8).rev() {
        z = (z << 1) ^ ((z >> 7) * 0x11D);
        z ^= ((u16::from(y) >> i) & 1) * u16::from(x);
    }
    z as u8
}

fn rs_divisor(degree: usize) -> Vec<u8> {
    let mut result = vec![0u8; degree];
    result[degree - 1] = 1;
    let mut root = 1u8;
    for _ in 0..degree {
        for j in 0..degree {
            result[j] = gf_mul(result[j], root);
            if j + 1 < degree {
                result[j] ^= result[j + 1];
            }
        }
        root = gf_mul(root, 2);
    }
    result
}

fn rs_remainder(data: &[u8], divisor: &[u8]) -> Vec<u8> {
    let mut result = vec![0u8; divisor.len()];
    for &b in data {
        let factor = b ^ result[0];
        result.remove(0);
        result.push(0);
        for (r, &d) in result.iter_mut().zip(divisor) {
            *r ^= gf_mul(d, factor);
        }
    }
    result
}

/// The QR code of the bytes in the smallest version from `min_version`
/// that holds them; `None` when they do not fit in version 40.
pub fn encode(data: &[u8], min_version: usize) -> Option<QrCode> {
    let min_version = min_version.clamp(1, 40);
    let version = (min_version..=40).find(|&v| {
        let count_bits = if v <= 9 { 8 } else { 16 };
        4 + count_bits + data.len() * 8 <= data_codewords(v) * 8
    })?;
    let capacity = data_codewords(version);
    // Bit stream: mode 0100, count, bytes, terminator, padding.
    let mut bits: Vec<bool> = Vec::new();
    let mut push = |value: u32, n: usize| {
        for i in (0..n).rev() {
            bits.push((value >> i) & 1 == 1);
        }
    };
    push(4, 4);
    push(data.len() as u32, if version <= 9 { 8 } else { 16 });
    for &b in data {
        push(u32::from(b), 8);
    }
    let terminator = (capacity * 8 - bits.len()).min(4);
    bits.extend(std::iter::repeat(false).take(terminator));
    while bits.len() % 8 != 0 {
        bits.push(false);
    }
    let mut codewords: Vec<u8> = bits.chunks(8).map(|c| c.iter().fold(0u8, |a, &b| a << 1 | u8::from(b))).collect();
    let mut pad = [0xEC, 0x11].iter().cycle();
    while codewords.len() < capacity {
        codewords.push(*pad.next().unwrap_or(&0xEC));
    }
    // Blocks with their error correction, interleaved.
    let blocks = BLOCKS[version] as usize;
    let ecc_len = ECC_PER_BLOCK[version] as usize;
    let raw = raw_modules(version) / 8;
    let short_blocks = blocks - raw % blocks;
    let short_len = raw / blocks;
    let divisor = rs_divisor(ecc_len);
    let mut data_blocks = Vec::new();
    let mut ecc_blocks = Vec::new();
    let mut k = 0;
    for i in 0..blocks {
        let len = short_len - ecc_len + usize::from(i >= short_blocks);
        let block = codewords[k..k + len].to_vec();
        k += len;
        ecc_blocks.push(rs_remainder(&block, &divisor));
        data_blocks.push(block);
    }
    let mut stream = Vec::with_capacity(raw);
    for i in 0..=short_len - ecc_len {
        for block in &data_blocks {
            if let Some(&b) = block.get(i) {
                stream.push(b);
            }
        }
    }
    for i in 0..ecc_len {
        for block in &ecc_blocks {
            stream.push(block[i]);
        }
    }

    let size = version * 4 + 17;
    let mut qr = QrCode { size, modules: vec![false; size * size], function: vec![false; size * size] };
    // Timing patterns.
    for i in 0..size {
        qr.set(6, i, i % 2 == 0);
        qr.set(i, 6, i % 2 == 0);
    }
    // Finder patterns with their separators.
    for (cx, cy) in [(3, 3), (size - 4, 3), (3, size - 4)] {
        for dy in -4i32..=4 {
            for dx in -4i32..=4 {
                let (x, y) = (cx as i32 + dx, cy as i32 + dy);
                if x >= 0 && y >= 0 && (x as usize) < size && (y as usize) < size {
                    let dist = dx.abs().max(dy.abs());
                    qr.set(x as usize, y as usize, dist != 2 && dist != 4);
                }
            }
        }
    }
    // Alignment patterns.
    let centers = alignment(version);
    let last = centers.len().saturating_sub(1);
    for (i, &cy) in centers.iter().enumerate() {
        for (j, &cx) in centers.iter().enumerate() {
            if (i == 0 && j == 0) || (i == 0 && j == last) || (i == last && j == 0) {
                continue;
            }
            for dy in -2i32..=2 {
                for dx in -2i32..=2 {
                    qr.set((cx as i32 + dx) as usize, (cy as i32 + dy) as usize, dx.abs().max(dy.abs()) != 1);
                }
            }
        }
    }
    // Reserve the format areas (written after masking) and the version.
    draw_format(&mut qr, 0);
    if version >= 7 {
        let mut rem = version as u32;
        for _ in 0..12 {
            rem = (rem << 1) ^ ((rem >> 11) * 0x1F25);
        }
        let bits = (version as u32) << 12 | rem;
        for i in 0..18 {
            let dark = (bits >> i) & 1 == 1;
            let (a, b) = (size - 11 + i % 3, i / 3);
            qr.set(a, b, dark);
            qr.set(b, a, dark);
        }
    }
    // Data in the zigzag of column pairs from the bottom right.
    let mut i = 0;
    let mut right = size as i32 - 1;
    while right >= 1 {
        if right == 6 {
            right = 5;
        }
        for vert in 0..size {
            for j in 0..2 {
                let x = (right - j) as usize;
                let upward = (right + 1) & 2 == 0;
                let y = if upward { size - 1 - vert } else { vert };
                if !qr.function[y * size + x] && i < stream.len() * 8 {
                    qr.modules[y * size + x] = (stream[i >> 3] >> (7 - (i & 7))) & 1 == 1;
                    i += 1;
                }
            }
        }
        right -= 2;
    }
    // The mask with the smallest penalty.
    let mut best = (u32::MAX, 0);
    for mask in 0..8 {
        apply_mask(&mut qr, mask);
        draw_format(&mut qr, mask);
        let p = penalty(&qr);
        if p < best.0 {
            best = (p, mask);
        }
        apply_mask(&mut qr, mask);
    }
    apply_mask(&mut qr, best.1);
    draw_format(&mut qr, best.1);
    Some(qr)
}

fn draw_format(qr: &mut QrCode, mask: u32) {
    let data = LEVEL_M << 3 | mask;
    let mut rem = data;
    for _ in 0..10 {
        rem = (rem << 1) ^ ((rem >> 9) * 0x537);
    }
    let bits = (data << 10 | rem) ^ 0x5412;
    let bit = |i: u32| (bits >> i) & 1 == 1;
    let size = qr.size;
    for i in 0..=5 {
        qr.set(8, i, bit(i as u32));
    }
    qr.set(8, 7, bit(6));
    qr.set(8, 8, bit(7));
    qr.set(7, 8, bit(8));
    for i in 9..15 {
        qr.set(14 - i, 8, bit(i as u32));
    }
    for i in 0..8 {
        qr.set(size - 1 - i, 8, bit(i as u32));
    }
    for i in 8..15 {
        qr.set(8, size - 15 + i, bit(i as u32));
    }
    qr.set(8, size - 8, true);
}

fn apply_mask(qr: &mut QrCode, mask: u32) {
    let size = qr.size;
    for y in 0..size {
        for x in 0..size {
            let invert = match mask {
                0 => (x + y) % 2 == 0,
                1 => y % 2 == 0,
                2 => x % 3 == 0,
                3 => (x + y) % 3 == 0,
                4 => (x / 3 + y / 2) % 2 == 0,
                5 => x * y % 2 + x * y % 3 == 0,
                6 => (x * y % 2 + x * y % 3) % 2 == 0,
                _ => ((x + y) % 2 + x * y % 3) % 2 == 0,
            };
            if invert && !qr.function[y * size + x] {
                qr.modules[y * size + x] ^= true;
            }
        }
    }
}

/// The penalty of the masked code (rules 1 to 4 of the standard).
fn penalty(qr: &QrCode) -> u32 {
    let size = qr.size;
    let mut result = 0;
    let line = |get: &dyn Fn(usize) -> bool| -> u32 {
        let mut p = 0;
        let mut run = 1;
        for i in 1..size {
            if get(i) == get(i - 1) {
                run += 1;
            } else {
                if run >= 5 {
                    p += run - 2;
                }
                run = 1;
            }
        }
        if run >= 5 {
            p += run - 2;
        }
        // Finder-like 1:1:3:1:1 with four light modules on a side.
        let pattern = [true, false, true, true, true, false, true];
        for i in 0..size.saturating_sub(6) {
            if (0..7).all(|k| get(i + k) == pattern[k]) {
                let before = (i >= 4) && (i - 4..i).all(|k| !get(k));
                let after = i + 11 <= size && (i + 7..i + 11).all(|k| !get(k));
                if before || after {
                    p += 40;
                }
            }
        }
        p as u32
    };
    for y in 0..size {
        result += line(&|x| qr.dark(x, y));
    }
    for x in 0..size {
        result += line(&|y| qr.dark(x, y));
    }
    for y in 0..size - 1 {
        for x in 0..size - 1 {
            let c = qr.dark(x, y);
            if c == qr.dark(x + 1, y) && c == qr.dark(x, y + 1) && c == qr.dark(x + 1, y + 1) {
                result += 3;
            }
        }
    }
    let dark = qr.modules.iter().filter(|&&d| d).count();
    let total = size * size;
    let k = ((dark * 20).abs_diff(total * 10)).div_ceil(total).saturating_sub(1);
    result + k as u32 * 10
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacities() {
        // Bytes of level M: version 1 holds 14, version 40 holds 2331.
        assert_eq!(data_codewords(1), 16);
        assert_eq!(data_codewords(40), 2334);
        assert_eq!(encode(&[b'a'; 14], 1).unwrap().size, 21);
        assert_eq!(encode(&[b'a'; 15], 1).unwrap().size, 25);
        assert!(encode(&[0; 2332], 1).is_none());
        assert_eq!(alignment(7), [6, 22, 38]);
        assert_eq!(alignment(32), [6, 34, 60, 86, 112, 138]);
    }
}
