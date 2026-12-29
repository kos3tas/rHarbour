//! The LZSS compression of SIx Driver (`Sx_Compress()`, `Sx_FCompress()`),
//! as `source/rdd/hbsix/sxcompr.c` of xHarbour describes the format.
//!
//! The data are groups of up to eight items, each group led by a byte
//! whose bits (lowest first) tell the kind of the item: 1 a plain byte,
//! 0 a pair of bytes that copies 3 to 18 bytes from a ring buffer of 2048
//! bytes. The low byte of a pair holds bits 0–7 of the ring position, the
//! high nibble of the second byte bits 8–11 and its low nibble the length
//! minus 3. The ring starts filled with spaces, writing begins at position
//! 2030, and every byte produced goes into the ring at once, also while a
//! pair copies (so a copy may repeat bytes it has just written).
//!
//! The encoder is written for rHarbour: it finds matches through hash
//! chains, so its output can differ from that of SIx, but both decode to
//! the same data.

const RING: usize = 2048;
const MASK: usize = RING - 1;
const MIN_MATCH: usize = 3;
const MAX_MATCH: usize = 18;
const START: usize = RING - MAX_MATCH;
/// Candidates tried at one position.
const CHAIN: usize = 256;
const HASH_SIZE: usize = 1 << 14;

fn hash(data: &[u8]) -> usize {
    let v = (usize::from(data[0]) << 10) ^ (usize::from(data[1]) << 5) ^ usize::from(data[2]);
    v & (HASH_SIZE - 1)
}

/// Compresses `data` to the item stream (without the length prefix).
pub fn compress(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() / 2 + 16);
    let mut ring = [b' '; RING];
    let mut head = vec![usize::MAX; HASH_SIZE];
    let mut prev = vec![usize::MAX; data.len()];
    let mut flag_at = 0;
    let mut items = 8;
    let mut i = 0;
    let insert = |pos: usize, head: &mut [usize], prev: &mut [usize]| {
        if pos + MIN_MATCH <= data.len() {
            let h = hash(&data[pos..]);
            prev[pos] = head[h];
            head[h] = pos;
        }
    };
    while i < data.len() {
        if items == 8 {
            flag_at = out.len();
            out.push(0);
            items = 0;
        }
        let index = (START + i) & MASK;
        let limit = MAX_MATCH.min(data.len() - i);
        let mut best_len = 0;
        let mut best_pos = 0;
        if limit >= MIN_MATCH {
            let mut cand = head[hash(&data[i..])];
            let mut tries = 0;
            while cand != usize::MAX && tries < CHAIN && i - cand < RING {
                tries += 1;
                let pos = (START + cand) & MASK;
                let mut len = 0;
                while len < limit {
                    let p = (pos + len) & MASK;
                    let written = p.wrapping_sub(index) & MASK;
                    let byte = if written < len { data[i + written] } else { ring[p] };
                    if byte != data[i + len] {
                        break;
                    }
                    len += 1;
                }
                if len > best_len {
                    best_len = len;
                    best_pos = pos;
                    if len == limit {
                        break;
                    }
                }
                cand = prev[cand];
            }
        }
        let len = if best_len >= MIN_MATCH {
            out.push(best_pos as u8);
            out.push((((best_pos >> 8) << 4) | (best_len - MIN_MATCH)) as u8);
            best_len
        } else {
            out[flag_at] |= 1 << items;
            out.push(data[i]);
            1
        };
        items += 1;
        for k in 0..len {
            ring[(index + k) & MASK] = data[i + k];
            insert(i + k, &mut head, &mut prev);
        }
        i += len;
    }
    out
}

/// Decompresses an item stream; `None` if it gives more than `limit`
/// bytes.
pub fn decompress(data: &[u8], limit: usize) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(limit.min(1 << 24));
    let mut ring = [b' '; RING];
    let mut index = START;
    let mut bytes = data.iter().copied();
    'groups: while let Some(flags) = bytes.next() {
        for bit in 0..8 {
            let Some(c) = bytes.next() else {
                break 'groups;
            };
            if flags & (1 << bit) != 0 {
                if out.len() >= limit {
                    return None;
                }
                out.push(c);
                ring[index] = c;
                index = (index + 1) & MASK;
            } else {
                let Some(h) = bytes.next() else {
                    break 'groups;
                };
                let pos = usize::from(c) | (usize::from(h & 0xF0) << 4);
                let len = usize::from(h & 0x0F) + MIN_MATCH;
                for k in 0..len {
                    let byte = ring[(pos + k) & MASK];
                    if out.len() >= limit {
                        return None;
                    }
                    out.push(byte);
                    ring[index] = byte;
                    index = (index + 1) & MASK;
                }
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let samples: Vec<Vec<u8>> = vec![
            b"".to_vec(),
            b"a".to_vec(),
            b"abcabcabcabcabcabcabcabcabc".to_vec(),
            b"                                        x".to_vec(),
            (0..20_000u32).map(|i| (i * 7 % 251) as u8).collect(),
            (0..20_000u32).map(|i| b"hello world "[(i % 12) as usize]).collect(),
        ];
        for s in samples {
            let c = compress(&s);
            assert_eq!(decompress(&c, s.len()).as_deref(), Some(&s[..]));
        }
    }

    #[test]
    fn repeats_shrink() {
        let s = vec![b'x'; 1000];
        assert!(compress(&s).len() < 200);
    }
}
