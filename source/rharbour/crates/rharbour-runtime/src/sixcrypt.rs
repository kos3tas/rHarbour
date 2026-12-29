//! The encryption of SIx Driver tables (`USE … PASSWORD`, `Sx_Encrypt()`):
//! a stream cipher of 16-bit pseudo random keys derived from an 8-byte
//! password. Each byte is rotated right by the low 3 bits of the key and
//! the low byte of the key is added. The format of the files and the key
//! schedule follow SIx 3 (as Harbour reads them, `src/rdd/hbsix/sxcrypt.c`),
//! so tables encrypted there open here.

/// The multipliers of the generator of SIx.
const MUL_LO: u32 = 0xDE6D;
const MUL_HI: u32 = 0x278D;

/// A password as the 8-byte key: cut or padded with zero bytes.
pub fn key_of(password: &[u8]) -> [u8; 8] {
    let mut key = [0u8; 8];
    let n = password.len().min(8);
    key[..n].copy_from_slice(&password[..n]);
    key
}

fn word(key: &[u8; 8], at: usize) -> u32 {
    u32::from(u16::from_le_bytes([key[at], key[at + 1]]))
}

/// The state of the generator: the seed and the current 16-bit key.
struct Stream<'a> {
    key: &'a [u8; 8],
    seed: u32,
    current: u16,
    pos: usize,
}

impl<'a> Stream<'a> {
    fn new(key: &'a [u8; 8]) -> Stream<'a> {
        let mut seed: u32 = 0;
        for at in 0..7 {
            seed = seed.rotate_left(16).wrapping_mul(17).wrapping_add(word(key, at));
        }
        seed |= 1;
        Stream { key, seed: seed.rotate_left(16), current: seed as u16, pos: 0 }
    }

    /// Moves to the key of the next byte.
    fn advance(&mut self) {
        let lo = self.seed & 0xFFFF;
        let first = MUL_LO * lo;
        let second = MUL_HI.wrapping_mul(lo).wrapping_add(first >> 16);
        let high = (MUL_LO.wrapping_mul(self.seed >> 16).wrapping_add(second)) as u16;
        self.seed = (u32::from(high) << 16) | (first & 0xFFFF);
        self.current = (high | 1).wrapping_add(word(self.key, self.pos) as u16);
        self.pos = (self.pos + 1) % 7;
    }
}

/// Encrypts bytes in place.
pub fn encrypt(data: &mut [u8], key: &[u8; 8]) {
    let mut stream = Stream::new(key);
    for byte in data.iter_mut() {
        let shift = (stream.current & 7) as u32;
        *byte = byte.rotate_right(shift).wrapping_add(stream.current as u8);
        stream.advance();
    }
}

/// Decrypts bytes in place.
pub fn decrypt(data: &mut [u8], key: &[u8; 8]) {
    let mut stream = Stream::new(key);
    for byte in data.iter_mut() {
        let shift = (stream.current & 7) as u32;
        *byte = byte.wrapping_sub(stream.current as u8).rotate_left(shift);
        stream.advance();
    }
}

/// The key a table is encrypted with: the password encrypted with itself.
pub fn table_key(password: &[u8]) -> [u8; 8] {
    let key = key_of(password);
    let mut table = key;
    encrypt(&mut table, &key);
    table
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(data: &[u8]) -> String {
        data.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// Vectors of the SIx 3 format (computed by the reference code).
    #[test]
    fn known_vectors() {
        let cases: [(&[u8], &str, &str); 4] = [
            (b"heslo", "481b131af078bf89", "8b5b3c0b03ba93d326c5c2841f7c4e4eb6d7341eff89a0db7be77b76b5099e0b42428cc5339917c2"),
            (b"", "016d69b5113df905", "c5f63b863508f5ee9940dbd0f1b27365293f68d0e2c4858943295ba1bd1ef7f3ae810dbe3521f384"),
            (b"ABCDEFGHIJ", "51ba6db7b9ffe4d8", "837ff71b85a3a1092287abd177d2d52d235fb928b6fde89b779fd9a5006f2785e0985971d68e384b"),
            (b"\x01\xff", "cdadc8378f230dd9", "0d3cd5e0558f65c6634068986c3baaeec12aedf9e356d18f7dd8032abd0cb1b88434b2edbf2ca950"),
        ];
        for (k, (password, table, data)) in cases.iter().enumerate() {
            let key = table_key(password);
            assert_eq!(hex(&key), *table);
            let plain: Vec<u8> = (0..40).map(|i| (i * 37 + k) as u8).collect();
            let mut bytes = plain.clone();
            encrypt(&mut bytes, &key);
            assert_eq!(hex(&bytes), *data);
            decrypt(&mut bytes, &key);
            assert_eq!(bytes, plain);
        }
    }

    #[test]
    fn round_trip() {
        let key = key_of(b"heslo");
        let mut data = b"Ahoj svete, 0123456789 \x00\xFF".to_vec();
        let plain = data.clone();
        encrypt(&mut data, &key);
        assert_ne!(data, plain);
        decrypt(&mut data, &key);
        assert_eq!(data, plain);
    }
}
