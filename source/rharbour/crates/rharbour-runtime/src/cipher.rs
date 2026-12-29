//! Ciphers of Harbour and xHarbour that the crates of the project do not
//! have: Blowfish, the MD5 stream cipher, NXS of `HB_Crypt()`, and the
//! digest SHA-224.

use crate::pscript::crypt::md5;
use crate::pscript::deflate::adler32;
use std::sync::OnceLock;

// ----- SHA-224 -------------------------------------------------------------

/// The round constants of SHA-2: the first 32 bits of the fractional parts
/// of the cube roots of the first 64 primes.
fn round_constants() -> &'static [u32; 64] {
    static K: OnceLock<[u32; 64]> = OnceLock::new();
    K.get_or_init(|| {
        let primes = (2u128..).filter(|n| (2..*n).take_while(|d| d * d <= *n).all(|d| n % d != 0));
        let mut k = [0u32; 64];
        for (k, prime) in k.iter_mut().zip(primes) {
            // The integer cube root of prime * 2^96, bit by bit.
            let wanted = prime << 96;
            let mut root = 0u128;
            for bit in (0..36).rev() {
                let next = root | 1 << bit;
                if next * next * next <= wanted {
                    root = next;
                }
            }
            *k = root as u32;
        }
        k
    })
}

pub fn sha224(data: &[u8]) -> [u8; 28] {
    let mut h: [u32; 8] = [
        0xc105_9ed8, 0x367c_d507, 0x3070_dd17, 0xf70e_5939, 0xffc0_0b31, 0x6858_1511, 0x64f9_8fa7, 0xbefa_4fa4,
    ];
    let mut message = data.to_vec();
    message.push(0x80);
    message.resize(message.len().next_multiple_of(64) + if message.len() % 64 > 56 || message.len() % 64 == 0 { 64 } else { 0 }, 0);
    let end = message.len() - 8;
    message[end..].copy_from_slice(&(data.len() as u64 * 8).to_be_bytes());
    for block in message.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (w, bytes) in w.iter_mut().zip(block.chunks_exact(4)) {
            *w = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        }
        for i in 16..64 {
            let (a, b) = (w[i - 15], w[i - 2]);
            let s0 = a.rotate_right(7) ^ a.rotate_right(18) ^ a >> 3;
            let s1 = b.rotate_right(17) ^ b.rotate_right(19) ^ b >> 10;
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for (k, w) in round_constants().iter().zip(w) {
            let [a, b, c, d, e, f, g, last] = v;
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let choice = (e & f) ^ (!e & g);
            let t1 = last.wrapping_add(s1).wrapping_add(choice).wrapping_add(*k).wrapping_add(w);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let majority = (a & b) ^ (a & c) ^ (b & c);
            v = [t1.wrapping_add(s0).wrapping_add(majority), a, b, c, d.wrapping_add(t1), e, f, g];
        }
        for (h, v) in h.iter_mut().zip(v) {
            *h = h.wrapping_add(v);
        }
    }
    let mut out = [0u8; 28];
    for (out, h) in out.chunks_exact_mut(4).zip(h) {
        out.copy_from_slice(&h.to_be_bytes());
    }
    out
}

pub fn hmac_sha224(key: &[u8], data: &[u8]) -> [u8; 28] {
    let mut block = [0u8; 64];
    if key.len() > 64 {
        block[..28].copy_from_slice(&sha224(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let inner: Vec<u8> = block.iter().map(|b| b ^ 0x36).chain(data.iter().copied()).collect();
    let outer: Vec<u8> = block.iter().map(|b| b ^ 0x5C).chain(sha224(&inner)).collect();
    sha224(&outer)
}

// ----- Blowfish ------------------------------------------------------------

const SUBKEYS: usize = 18;
const WORDS: usize = SUBKEYS + 4 * 256;
/// Length of a prepared key: its words, the lowest byte first.
pub const BLOWFISH_KEY: usize = WORDS * 4;

/// The start of Blowfish is the fractional part of pi, here from Machin's
/// formula pi = 16 atan( 1/5 ) - 4 atan( 1/239 ).
fn pi_words() -> &'static [u32; WORDS] {
    static PI: OnceLock<Box<[u32; WORDS]>> = OnceLock::new();
    PI.get_or_init(|| {
        // Fixed point numbers: the whole part, the wanted words and two
        // more that take the rounding.
        const LEN: usize = WORDS + 3;
        fn divide(n: &mut [u32; LEN], by: u32) {
            let mut rest = 0u64;
            for word in n.iter_mut() {
                let value = rest << 32 | u64::from(*word);
                *word = (value / u64::from(by)) as u32;
                rest = value % u64::from(by);
            }
        }
        fn add(sum: &mut [u32; LEN], n: &[u32; LEN], minus: bool) {
            let mut carry = 0i64;
            for (sum, &word) in sum.iter_mut().zip(n).rev() {
                let word = if minus { -i64::from(word) } else { i64::from(word) };
                let value = i64::from(*sum) + word + carry;
                *sum = value as u32;
                carry = value >> 32;
            }
        }
        let mut pi = [0u32; LEN];
        for (factor, x, minus) in [(16, 5u32, false), (4, 239, true)] {
            let mut power = [0u32; LEN];
            power[0] = factor;
            divide(&mut power, x);
            let mut odd = 1u32;
            while power.iter().any(|&word| word != 0) {
                let mut term = power;
                divide(&mut term, odd);
                add(&mut pi, &term, minus != (odd % 4 == 3));
                divide(&mut power, x * x);
                odd += 2;
            }
        }
        let mut words = Box::new([0u32; WORDS]);
        words.copy_from_slice(&pi[1..=WORDS]);
        words
    })
}

pub struct Blowfish(Box<[u32; WORDS]>);

impl Blowfish {
    /// The key schedule of a password, which must not be empty.
    pub fn new(password: &[u8]) -> Blowfish {
        let mut key = Blowfish(Box::new(*pi_words()));
        let mut letters = password.iter().cycle();
        for word in &mut key.0[..SUBKEYS] {
            for shift in [24, 16, 8, 0] {
                *word ^= u32::from(*letters.next().unwrap_or(&0)) << shift;
            }
        }
        let mut pair = (0, 0);
        for i in (0..WORDS).step_by(2) {
            pair = key.encrypt(pair);
            (key.0[i], key.0[i + 1]) = pair;
        }
        key
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        self.0.iter().flat_map(|word| word.to_le_bytes()).collect()
    }

    /// A key made by [`Blowfish::to_bytes`]; None for another length.
    pub fn from_bytes(bytes: &[u8]) -> Option<Blowfish> {
        if bytes.len() != BLOWFISH_KEY {
            return None;
        }
        let mut words = Box::new([0u32; WORDS]);
        for (word, bytes) in words.iter_mut().zip(bytes.chunks_exact(4)) {
            *word = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        }
        Some(Blowfish(words))
    }

    fn round(&self, x: u32) -> u32 {
        let [a, b, c, d] = x.to_be_bytes().map(usize::from);
        let s = &self.0[SUBKEYS..];
        (s[a].wrapping_add(s[256 + b]) ^ s[512 + c]).wrapping_add(s[768 + d])
    }

    fn encrypt(&self, (mut left, mut right): (u32, u32)) -> (u32, u32) {
        for i in 0..16 {
            left ^= self.0[i];
            right ^= self.round(left);
            std::mem::swap(&mut left, &mut right);
        }
        (right ^ self.0[17], left ^ self.0[16])
    }

    fn decrypt(&self, (mut left, mut right): (u32, u32)) -> (u32, u32) {
        for i in (2..18).rev() {
            left ^= self.0[i];
            right ^= self.round(left);
            std::mem::swap(&mut left, &mut right);
        }
        (right ^ self.0[0], left ^ self.0[1])
    }

    fn block(&self, block: &mut [u8], work: impl Fn(&Self, (u32, u32)) -> (u32, u32)) {
        let word = |b: &[u8]| u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
        let (left, right) = work(self, (word(&block[..4]), word(&block[4..])));
        block[..4].copy_from_slice(&left.to_be_bytes());
        block[4..].copy_from_slice(&right.to_be_bytes());
    }

    /// Each block of 8 bytes by itself (ECB). The last one is filled with
    /// zeros and, unless `raw`, the count of the added bytes.
    pub fn encrypt_blocks(&self, data: &[u8], raw: bool) -> Vec<u8> {
        let mut out = data.to_vec();
        let size = if raw { data.len().div_ceil(8) } else { data.len() / 8 + 1 } * 8;
        out.resize(size, 0);
        if !raw {
            out[size - 1] = (size - data.len()) as u8;
        }
        for block in out.chunks_exact_mut(8) {
            self.block(block, Self::encrypt);
        }
        out
    }

    /// The reverse; None for data of a wrong length or filling.
    pub fn decrypt_blocks(&self, data: &[u8], raw: bool) -> Option<Vec<u8>> {
        if data.is_empty() || data.len() % 8 != 0 {
            return None;
        }
        let mut out = data.to_vec();
        for block in out.chunks_exact_mut(8) {
            self.block(block, Self::decrypt);
        }
        if !raw {
            let filled = usize::from(out[out.len() - 1]);
            if !(1..=8).contains(&filled) || filled == out.len() {
                return None;
            }
            out.truncate(out.len() - filled);
        }
        Some(out)
    }

    /// Cipher feedback: each block is mixed with the encrypted one before.
    pub fn feedback(&self, data: &[u8], seed: &[u8], encrypt: bool) -> Vec<u8> {
        let mut vector = [0u8; 8];
        for (i, byte) in vector.iter_mut().enumerate() {
            *byte = i as u8 ^ if seed.is_empty() { 0 } else { seed[i % seed.len()] };
        }
        feedback(data, &mut vector, encrypt, |vector| self.block(vector, Self::encrypt))
    }
}

/// Mixes the data with a vector that `next` changes before each block and
/// that takes over the encrypted text.
fn feedback(data: &[u8], vector: &mut [u8], encrypt: bool, mut next: impl FnMut(&mut [u8])) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    for block in data.chunks(vector.len()) {
        next(vector);
        for (mask, &byte) in vector.iter_mut().zip(block) {
            let mixed = *mask ^ byte;
            out.push(mixed);
            *mask = if encrypt { mixed } else { byte };
        }
    }
    out
}

/// `hb_MD5Encrypt()` and `hb_MD5Decrypt()`: a stream made of digests of
/// the password, which must not be empty.
pub fn md5_feedback(data: &[u8], password: &[u8], encrypt: bool) -> Vec<u8> {
    let mut vector = md5(password);
    feedback(data, &mut vector, encrypt, |vector| {
        for (byte, letter) in vector.iter_mut().zip(password.iter().cycle()) {
            *byte ^= letter;
        }
        let digest = md5(vector);
        vector.copy_from_slice(&digest);
    })
}

// ----- NXS -----------------------------------------------------------------

/// Longest used part of a key of NXS.
const NXS_KEY: usize = 512;

/// The order in which NXS puts the bytes of a block, by the letters of the
/// key; equal letters end as this way of sorting leaves them.
fn nxs_order(key: &[u8]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..key.len()).collect();
    for i in 0..order.len() {
        while let Some(j) = (i + 1..order.len()).find(|&j| key[order[j]] < key[order[i]]) {
            order.swap(i, j);
        }
    }
    order
}

/// Moves the bytes of each block by the order of the key letters.
fn nxs_scramble(data: &mut [u8], key: &[u8], encrypt: bool) {
    let key = &key[..key.len().min(data.len())];
    for block in data.chunks_mut(key.len().max(1)) {
        let old = block.to_vec();
        for (i, to) in nxs_order(&key[..block.len()]).into_iter().enumerate() {
            if encrypt {
                block[to] = old[i];
            } else {
                block[i] = old[to];
            }
        }
    }
}

/// Turns the bits of each block by three and mixes it with the key.
fn nxs_mix(data: &mut [u8], key: &[u8], encrypt: bool) {
    for block in data.chunks_mut(key.len()) {
        if !encrypt {
            block.iter_mut().zip(key).for_each(|(byte, letter)| *byte ^= letter);
        }
        let old = block.to_vec();
        let len = old.len();
        for (i, byte) in block.iter_mut().enumerate() {
            *byte = if encrypt {
                old[i] << 3 | old[(i + 1) % len] >> 5
            } else {
                old[i] >> 3 | old[(i + len - 1) % len] << 5
            };
        }
        if encrypt {
            block.iter_mut().zip(key).for_each(|(byte, letter)| *byte ^= letter);
        }
    }
}

/// Mixes the data with three numbers made of the key that change after
/// each 12 bytes.
fn nxs_stream(data: &mut [u8], key: &[u8]) {
    const PRIME: u64 = 65521;
    fn next(seed: u32) -> u32 {
        let (low, high) = (u64::from(seed & 0xFFFF), u64::from(seed >> 16));
        ((high * PRIME * PRIME) & 0xFFFF | (low * PRIME * PRIME) & 0xFFFF_0000) as u32
    }
    let seed = |from: usize, cut: usize| match key.len().checked_sub(cut) {
        Some(len) => adler32(0, &key[from..from + len]),
        None => 1,
    };
    let mut seeds = [seed(0, 2), seed(2, 4), seed(1, 2)];
    for block in data.chunks_mut(12) {
        seeds = seeds.map(next);
        let mask = seeds.iter().flat_map(|seed| seed.to_le_bytes());
        block.iter_mut().zip(mask).for_each(|(byte, mask)| *byte ^= mask);
    }
}

/// `HB_Crypt()` of xHarbour. The key should have at least 6 letters; an
/// empty one, which xHarbour does not check, leaves the data as they are.
pub fn nxs(data: &[u8], key: &[u8], encrypt: bool) -> Vec<u8> {
    let key = &key[..key.len().min(NXS_KEY)];
    let mut data = data.to_vec();
    if key.is_empty() || data.is_empty() {
        return data;
    }
    if encrypt {
        nxs_scramble(&mut data, key, true);
        nxs_mix(&mut data, key, true);
        nxs_stream(&mut data, key);
    } else {
        nxs_stream(&mut data, key);
        nxs_mix(&mut data, key, false);
        nxs_scramble(&mut data, key, false);
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(data: &[u8]) -> String {
        data.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn sha224_of_the_standard() {
        assert_eq!(hex(&sha224(b"abc")), "23097d223405d8228642a477bda255b32aadbce4bda0b3f7e36c9da7");
        assert_eq!(hex(&sha224(b"")), "d14a028c2a3a2bc9476102bb288234c415a2b01f828ea62ac5b3e42f");
        for len in 50..70 {
            // The padding at the edges of a block.
            assert_eq!(sha224(&vec![b'a'; len]).len(), 28);
        }
    }

    #[test]
    fn blowfish_of_the_author() {
        // A pair of Schneier's test vectors: key and text of zeros.
        let key = Blowfish::new(&[0u8; 8]);
        assert_eq!(hex(&key.encrypt_blocks(&[0u8; 8], true)), "4ef997456198dd78");
        assert_eq!(&pi_words()[..2], &[0x243f_6a88, 0x85a3_08d3]);
    }

    #[test]
    fn ciphers_return_the_text() {
        let text = b"Text that has more than one block.";
        for len in 0..text.len() {
            let text = &text[..len];
            for key in [&b"a"[..], b"abc", b"heslo123", b"a longer key than the text itself has, really"] {
                assert_eq!(nxs(&nxs(text, key, true), key, false), text);
                assert_eq!(md5_feedback(&md5_feedback(text, key, true), key, false), text);
                let fish = Blowfish::from_bytes(&Blowfish::new(key).to_bytes()).unwrap();
                assert_eq!(fish.feedback(&fish.feedback(text, b"s", true), b"s", false), text);
                if !text.is_empty() {
                    assert_eq!(fish.decrypt_blocks(&fish.encrypt_blocks(text, false), false).unwrap(), text);
                }
            }
        }
    }
}
