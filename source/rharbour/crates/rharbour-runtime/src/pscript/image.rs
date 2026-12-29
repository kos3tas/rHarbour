//! Pictures of `PSBitmap()`: BMP, GIF and PNG files decoded to RGB, JPEG
//! files kept as they are (PDF shows them itself).

use super::deflate;

/// The pixels of a picture.
#[derive(Clone, Debug, PartialEq)]
pub enum Pixels {
    /// A JPEG file with its number of color components and whether the
    /// CMYK values are inverted (Adobe).
    Jpeg { data: Vec<u8>, components: u8, inverted: bool },
    /// Rows of RGB from the top, with an alpha value per pixel when the
    /// picture has transparency.
    Rgb { rgb: Vec<u8>, alpha: Option<Vec<u8>> },
}

/// A decoded picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Pixels,
}

/// Reads a picture file; `None` for a file that is missing, damaged or of
/// another kind.
pub fn load(path: &std::path::Path) -> Option<Image> {
    decode(&std::fs::read(path).ok()?)
}

pub fn decode(data: &[u8]) -> Option<Image> {
    if data.starts_with(b"\xFF\xD8") {
        jpeg(data)
    } else if data.starts_with(b"BM") {
        bmp(data)
    } else if data.starts_with(b"GIF8") {
        gif(data)
    } else if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        png(data)
    } else {
        None
    }
}

fn u16le(d: &[u8], p: usize) -> Option<u32> {
    Some(u32::from(u16::from_le_bytes([*d.get(p)?, *d.get(p + 1)?])))
}

fn u32le(d: &[u8], p: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(p..p + 4)?.try_into().ok()?))
}

fn u32be(d: &[u8], p: usize) -> Option<u32> {
    Some(u32::from_be_bytes(d.get(p..p + 4)?.try_into().ok()?))
}

/// Size and components of a JPEG file from its frame header.
fn jpeg(data: &[u8]) -> Option<Image> {
    let mut p = 2;
    let mut inverted = false;
    while p + 4 <= data.len() {
        if data[p] != 0xFF {
            p += 1;
            continue;
        }
        let marker = data[p + 1];
        if marker == 0xFF || marker == 0x01 || (0xD0..=0xD8).contains(&marker) {
            p += 2;
            continue;
        }
        let len = u16::from_be_bytes([data[p + 2], *data.get(p + 3)?]) as usize;
        if marker == 0xEE && data.get(p + 4..p + 9) == Some(b"Adobe") {
            inverted = true;
        }
        if matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
            let height = u32::from(u16::from_be_bytes([*data.get(p + 5)?, *data.get(p + 6)?]));
            let width = u32::from(u16::from_be_bytes([*data.get(p + 7)?, *data.get(p + 8)?]));
            let components = *data.get(p + 9)?;
            return (width > 0 && height > 0).then(|| Image {
                width,
                height,
                pixels: Pixels::Jpeg { data: data.to_vec(), components, inverted: inverted && components == 4 },
            });
        }
        p += 2 + len;
    }
    None
}

/// A Windows bitmap: 1, 4, 8, 16, 24 or 32 bits, uncompressed or RLE.
fn bmp(d: &[u8]) -> Option<Image> {
    let offset = u32le(d, 10)? as usize;
    let header = u32le(d, 14)? as usize;
    let (width, height, bits, compression, colors) = if header == 12 {
        (u16le(d, 18)? as i32, u16le(d, 20)? as i32, u16le(d, 24)?, 0, 0)
    } else {
        (u32le(d, 18)? as i32, u32le(d, 22)? as i32, u16le(d, 28)?, u32le(d, 30)?, u32le(d, 46)?)
    };
    let top_down = height < 0;
    let (w, h) = (width.unsigned_abs() as usize, height.unsigned_abs() as usize);
    if w == 0 || h == 0 || w * h > 100_000_000 {
        return None;
    }
    let entry = if header == 12 { 3 } else { 4 };
    let n_colors = if colors > 0 { colors as usize } else if bits <= 8 { 1 << bits } else { 0 };
    let palette: Vec<[u8; 3]> = (0..n_colors)
        .filter_map(|i| {
            let p = 14 + header + i * entry;
            Some([*d.get(p + 2)?, *d.get(p + 1)?, *d.get(p)?])
        })
        .collect();
    let mut rgb = vec![0u8; w * h * 3];
    let mut set = |x: usize, y: usize, c: [u8; 3]| {
        if x < w && y < h {
            let row = if top_down { y } else { h - 1 - y };
            rgb[(row * w + x) * 3..(row * w + x) * 3 + 3].copy_from_slice(&c);
        }
    };
    let color = |i: usize| palette.get(i).copied().unwrap_or([0, 0, 0]);
    if compression == 1 || compression == 2 {
        // RLE8 / RLE4, rows from the bottom.
        let (mut x, mut y, mut p) = (0usize, 0usize, offset);
        while p + 1 < d.len() {
            let (n, v) = (d[p] as usize, d[p + 1]);
            p += 2;
            if n > 0 {
                for k in 0..n {
                    let i = if compression == 1 { v } else if k % 2 == 0 { v >> 4 } else { v & 15 };
                    set(x, y, color(i as usize));
                    x += 1;
                }
                continue;
            }
            match v {
                0 => {
                    x = 0;
                    y += 1;
                }
                1 => break,
                2 => {
                    x += *d.get(p)? as usize;
                    y += *d.get(p + 1)? as usize;
                    p += 2;
                }
                count => {
                    let count = count as usize;
                    for k in 0..count {
                        let i = if compression == 1 {
                            *d.get(p + k)?
                        } else {
                            let b = *d.get(p + k / 2)?;
                            if k % 2 == 0 { b >> 4 } else { b & 15 }
                        };
                        set(x, y, color(i as usize));
                        x += 1;
                    }
                    let used = if compression == 1 { count } else { count.div_ceil(2) };
                    p += used.div_ceil(2) * 2;
                }
            }
        }
        return Some(Image { width: w as u32, height: h as u32, pixels: Pixels::Rgb { rgb, alpha: None } });
    }
    if compression != 0 && compression != 3 {
        return None;
    }
    // Masks of 16 and 32 bits (BI_BITFIELDS) or the default ones.
    let masks = if compression == 3 {
        [u32le(d, 54)?, u32le(d, 58)?, u32le(d, 62)?]
    } else if bits == 16 {
        [0x7C00, 0x03E0, 0x001F]
    } else {
        [0xFF0000, 0xFF00, 0xFF]
    };
    let channel = |v: u32, m: u32| -> u8 {
        if m == 0 {
            return 0;
        }
        let shift = m.trailing_zeros();
        let max = m >> shift;
        (((v & m) >> shift) * 255 / max) as u8
    };
    let stride = (w * bits as usize).div_ceil(32) * 4;
    for y in 0..h {
        let row = offset + y * stride;
        for x in 0..w {
            let c = match bits {
                1 | 4 | 8 => {
                    let bit = x * bits as usize;
                    let b = *d.get(row + bit / 8)?;
                    let i = (b >> (8 - bits as usize - bit % 8)) & ((1u16 << bits) - 1) as u8;
                    color(i as usize)
                }
                16 => {
                    let v = u16le(d, row + x * 2)?;
                    [channel(v, masks[0]), channel(v, masks[1]), channel(v, masks[2])]
                }
                24 => [*d.get(row + x * 3 + 2)?, *d.get(row + x * 3 + 1)?, *d.get(row + x * 3)?],
                32 => {
                    let v = u32le(d, row + x * 4)?;
                    [channel(v, masks[0]), channel(v, masks[1]), channel(v, masks[2])]
                }
                _ => return None,
            };
            set(x, y, c);
        }
    }
    Some(Image { width: w as u32, height: h as u32, pixels: Pixels::Rgb { rgb, alpha: None } })
}

/// The first picture of a GIF file, with its transparent color.
fn gif(d: &[u8]) -> Option<Image> {
    let w = u16le(d, 6)? as usize;
    let h = u16le(d, 8)? as usize;
    let flags = *d.get(10)?;
    let mut p = 13;
    let mut global = Vec::new();
    if flags & 0x80 != 0 {
        let n = 3 << ((flags & 7) + 1);
        global = d.get(p..p + n)?.to_vec();
        p += n;
    }
    let mut transparent = None;
    loop {
        match *d.get(p)? {
            0x21 => {
                let label = *d.get(p + 1)?;
                p += 2;
                if label == 0xF9 && *d.get(p)? >= 4 && d.get(p + 1)? & 1 != 0 {
                    transparent = Some(*d.get(p + 4)?);
                }
                while *d.get(p)? != 0 {
                    p += 1 + d[p] as usize;
                }
                p += 1;
            }
            0x2C => break,
            _ => return None,
        }
    }
    let left = u16le(d, p + 1)? as usize;
    let top = u16le(d, p + 3)? as usize;
    let iw = u16le(d, p + 5)? as usize;
    let ih = u16le(d, p + 7)? as usize;
    let iflags = *d.get(p + 9)?;
    p += 10;
    let palette = if iflags & 0x80 != 0 {
        let n = 3 << ((iflags & 7) + 1);
        let local = d.get(p..p + n)?.to_vec();
        p += n;
        local
    } else {
        global
    };
    let min_code = *d.get(p)? as u32;
    p += 1;
    let mut stream = Vec::new();
    while *d.get(p)? != 0 {
        let n = d[p] as usize;
        stream.extend_from_slice(d.get(p + 1..p + 1 + n)?);
        p += 1 + n;
    }
    let indices = lzw(&stream, min_code, iw * ih)?;
    // Rows of an interlaced picture come in four passes.
    let rows: Vec<usize> = if iflags & 0x40 != 0 {
        (0..ih).step_by(8).chain((4..ih).step_by(8)).chain((2..ih).step_by(4)).chain((1..ih).step_by(2)).collect()
    } else {
        (0..ih).collect()
    };
    let mut rgb = vec![255u8; w * h * 3];
    let mut alpha = transparent.map(|_| vec![0u8; w * h]);
    if let Some(a) = &mut alpha {
        a.fill(0);
    }
    for (k, &row) in rows.iter().enumerate() {
        for x in 0..iw {
            let Some(&i) = indices.get(k * iw + x) else { break };
            let (px, py) = (left + x, top + row);
            if px >= w || py >= h {
                continue;
            }
            let at = py * w + px;
            if Some(i) == transparent {
                continue;
            }
            let c = palette.get(i as usize * 3..i as usize * 3 + 3).unwrap_or(&[0, 0, 0]);
            rgb[at * 3..at * 3 + 3].copy_from_slice(c);
            if let Some(a) = &mut alpha {
                a[at] = 255;
            }
        }
    }
    Some(Image { width: w as u32, height: h as u32, pixels: Pixels::Rgb { rgb, alpha } })
}

/// The color indices of the LZW data of a GIF picture.
fn lzw(data: &[u8], min_code: u32, count: usize) -> Option<Vec<u8>> {
    if !(1..=11).contains(&min_code) {
        return None;
    }
    let clear = 1u32 << min_code;
    let end = clear + 1;
    let mut prefix: Vec<u16> = vec![0; 4096];
    let mut suffix: Vec<u8> = vec![0; 4096];
    for i in 0..clear {
        suffix[i as usize] = i as u8;
    }
    let mut out = Vec::with_capacity(count);
    let (mut size, mut next, mut old): (u32, u32, Option<u32>) = (min_code + 1, end + 1, None);
    let (mut bit, mut bits, mut pos) = (0u32, 0u32, 0usize);
    let mut stack = Vec::new();
    loop {
        while bits < size {
            let Some(&b) = data.get(pos) else { return Some(out) };
            bit |= u32::from(b) << bits;
            bits += 8;
            pos += 1;
        }
        let code = bit & ((1 << size) - 1);
        bit >>= size;
        bits -= size;
        if code == clear {
            size = min_code + 1;
            next = end + 1;
            old = None;
            continue;
        }
        if code == end {
            return Some(out);
        }
        let Some(prev) = old else {
            if code >= clear {
                return None;
            }
            out.push(code as u8);
            old = Some(code);
            continue;
        };
        let mut c = if code < next { code } else { prev };
        stack.clear();
        while c >= clear {
            stack.push(suffix[c as usize]);
            c = u32::from(prefix[c as usize]);
        }
        let first = c as u8;
        stack.push(first);
        if code >= next {
            stack.insert(0, first);
        }
        out.extend(stack.iter().rev());
        if next < 4096 {
            prefix[next as usize] = prev as u16;
            suffix[next as usize] = first;
            next += 1;
            if next == 1 << size && size < 12 {
                size += 1;
            }
        }
        old = Some(code);
        if out.len() >= count {
            return Some(out);
        }
    }
}

/// A PNG file of any color type, 8 or fewer bits, with transparency.
fn png(d: &[u8]) -> Option<Image> {
    let mut p = 8;
    let (mut w, mut h, mut depth, mut ctype, mut interlace) = (0usize, 0usize, 0u8, 0u8, 0u8);
    let mut idat = Vec::new();
    let mut palette = Vec::new();
    let mut trns = Vec::new();
    while p + 8 <= d.len() {
        let len = u32be(d, p)? as usize;
        let kind = d.get(p + 4..p + 8)?;
        let body = d.get(p + 8..p + 8 + len)?;
        match kind {
            b"IHDR" => {
                w = u32be(body, 0)? as usize;
                h = u32be(body, 4)? as usize;
                depth = body[8];
                ctype = body[9];
                interlace = body[12];
            }
            b"PLTE" => palette = body.to_vec(),
            b"tRNS" => trns = body.to_vec(),
            b"IDAT" => idat.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
        p += 12 + len;
    }
    if w == 0 || h == 0 || w * h > 100_000_000 {
        return None;
    }
    let channels = match ctype {
        0 | 3 => 1,
        2 => 3,
        4 => 2,
        6 => 4,
        _ => return None,
    };
    let bpp_bits = channels * depth as usize;
    let raw = deflate::inflate_zlib(&idat)?;
    let mut rgb = vec![0u8; w * h * 3];
    let mut alpha = vec![255u8; w * h];
    let mut has_alpha = ctype == 4 || ctype == 6;
    // Passes of Adam7, or one pass of the whole picture.
    let passes: Vec<(usize, usize, usize, usize)> = if interlace == 1 {
        vec![(0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4), (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2)]
    } else {
        vec![(0, 0, 1, 1)]
    };
    let mut at = 0;
    for (x0, y0, dx, dy) in passes {
        let pw = if w > x0 { (w - x0).div_ceil(dx) } else { 0 };
        let ph = if h > y0 { (h - y0).div_ceil(dy) } else { 0 };
        if pw == 0 || ph == 0 {
            continue;
        }
        let stride = (pw * bpp_bits).div_ceil(8);
        let bpp = bpp_bits.div_ceil(8).max(1);
        let mut prev = vec![0u8; stride];
        for py in 0..ph {
            let filter = *raw.get(at)?;
            let mut line = raw.get(at + 1..at + 1 + stride)?.to_vec();
            at += 1 + stride;
            for i in 0..stride {
                let a = if i >= bpp { line[i - bpp] } else { 0 };
                let b = prev[i];
                let c = if i >= bpp { prev[i - bpp] } else { 0 };
                line[i] = line[i].wrapping_add(match filter {
                    0 => 0,
                    1 => a,
                    2 => b,
                    3 => ((u16::from(a) + u16::from(b)) / 2) as u8,
                    4 => {
                        let pa = (i16::from(b) - i16::from(c)).abs();
                        let pb = (i16::from(a) - i16::from(c)).abs();
                        let pc = (i16::from(a) + i16::from(b) - 2 * i16::from(c)).abs();
                        if pa <= pb && pa <= pc {
                            a
                        } else if pb <= pc {
                            b
                        } else {
                            c
                        }
                    }
                    _ => return None,
                });
            }
            for px in 0..pw {
                let sample = |k: usize| -> u16 {
                    if depth == 16 {
                        u16::from(line[(px * channels + k) * 2])
                    } else if depth == 8 {
                        u16::from(line[px * channels + k])
                    } else {
                        let bit = (px * channels + k) * depth as usize;
                        u16::from((line[bit / 8] >> (8 - depth as usize - bit % 8)) & ((1u16 << depth) - 1) as u8)
                    }
                };
                let scale = |v: u16| -> u8 {
                    if depth >= 8 {
                        v as u8
                    } else {
                        (u32::from(v) * 255 / ((1u32 << depth) - 1)) as u8
                    }
                };
                let (c, a) = match ctype {
                    0 => {
                        let v = sample(0);
                        let g = scale(v);
                        let transparent = trns.len() >= 2 && u16::from_be_bytes([trns[0], trns[1]]) >> if depth == 16 { 8 } else { 0 } == v;
                        ([g, g, g], if transparent { 0 } else { 255 })
                    }
                    2 => {
                        let c = [scale(sample(0)), scale(sample(1)), scale(sample(2))];
                        let key = trns.len() >= 6 && (0..3).all(|k| u16::from_be_bytes([trns[k * 2], trns[k * 2 + 1]]) >> if depth == 16 { 8 } else { 0 } == sample(k));
                        (c, if key { 0 } else { 255 })
                    }
                    3 => {
                        let i = sample(0) as usize;
                        let c = palette.get(i * 3..i * 3 + 3).map_or([0, 0, 0], |s| [s[0], s[1], s[2]]);
                        (c, trns.get(i).copied().unwrap_or(255))
                    }
                    4 => {
                        let g = scale(sample(0));
                        ([g, g, g], scale(sample(1)))
                    }
                    _ => ([scale(sample(0)), scale(sample(1)), scale(sample(2))], scale(sample(3))),
                };
                let (x, y) = (x0 + px * dx, y0 + py * dy);
                let at = y * w + x;
                rgb[at * 3..at * 3 + 3].copy_from_slice(&c);
                alpha[at] = a;
                if a != 255 {
                    has_alpha = true;
                }
            }
            prev = line;
        }
    }
    let alpha = has_alpha.then_some(alpha);
    Some(Image { width: w as u32, height: h as u32, pixels: Pixels::Rgb { rgb, alpha } })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bmp24(w: u32, h: u32, pixel: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
        let stride = (w * 3).div_ceil(4) * 4;
        let size = 54 + stride * h;
        let mut d = b"BM".to_vec();
        d.extend(size.to_le_bytes());
        d.extend([0; 4]);
        d.extend(54u32.to_le_bytes());
        d.extend(40u32.to_le_bytes());
        d.extend(w.to_le_bytes());
        d.extend(h.to_le_bytes());
        d.extend(1u16.to_le_bytes());
        d.extend(24u16.to_le_bytes());
        d.extend([0; 24]);
        for y in (0..h).rev() {
            let mut row = Vec::new();
            for x in 0..w {
                let [r, g, b] = pixel(x, y);
                row.extend([b, g, r]);
            }
            row.resize(stride as usize, 0);
            d.extend(row);
        }
        d
    }

    #[test]
    fn bitmap() {
        let img = decode(&bmp24(3, 2, |x, y| [x as u8 * 10, y as u8 * 20, 7])).unwrap();
        assert_eq!((img.width, img.height), (3, 2));
        let Pixels::Rgb { rgb, alpha } = img.pixels else { panic!() };
        assert_eq!(&rgb[..6], &[0, 0, 7, 10, 0, 7]);
        assert_eq!(&rgb[9..12], &[0, 20, 7]);
        assert!(alpha.is_none());
    }

    #[test]
    fn png_rgb() {
        // 2 x 1 RGB, filter 0, through our own zlib writer.
        let raw = [0u8, 255, 0, 0, 0, 0, 255];
        let mut d = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut chunk = |kind: &[u8], body: &[u8]| {
            d.extend((body.len() as u32).to_be_bytes());
            d.extend(kind);
            d.extend(body);
            d.extend([0; 4]);
        };
        chunk(b"IHDR", &[0, 0, 0, 2, 0, 0, 0, 1, 8, 2, 0, 0, 0]);
        chunk(b"IDAT", &deflate::compress_zlib(&raw));
        chunk(b"IEND", &[]);
        let img = decode(&d).unwrap();
        let Pixels::Rgb { rgb, .. } = img.pixels else { panic!() };
        assert_eq!(rgb, [255, 0, 0, 0, 0, 255]);
    }

    #[test]
    fn gif_two_colors() {
        // 2 x 2 GIF: black, white / white, black.
        // Written by PIL: 8 bits per code, palette of four colors.
        let d = [
            0x47, 0x49, 0x46, 0x38, 0x37, 0x61, 0x02, 0x00, 0x02, 0x00, 0x81, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x2c, 0x00, 0x00, 0x00, 0x00, 0x02, 0x00, 0x02, 0x00, 0x00, 0x08, 0x07, 0x00, 0x01, 0x04, 0x08, 0x00, 0x20, 0x20, 0x00, 0x3b,
        ];
        let img = decode(&d).unwrap();
        let Pixels::Rgb { rgb, .. } = img.pixels else { panic!() };
        assert_eq!(rgb, [0, 0, 0, 255, 255, 255, 255, 255, 255, 0, 0, 0]);
    }
}
