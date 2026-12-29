//! Encryption of PDF files: the standard security handler, revision 3
//! (RC4 with a 128 bit key, PDF 1.4), with MD5 and RC4 of its own.

/// MD5 digest of bytes.
pub fn md5(data: &[u8]) -> [u8; 16] {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    let k: Vec<u32> = (0..64).map(|i| ((i as f64 + 1.0).sin().abs() * 4_294_967_296.0) as u32).collect();
    let mut state: [u32; 4] = [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64).wrapping_mul(8)).to_le_bytes());
    for chunk in msg.chunks(64) {
        let m: Vec<u32> = chunk.chunks(4).map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]])).collect();
        let [mut a, mut b, mut c, mut d] = state;
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let t = d;
            d = c;
            c = b;
            b = b.wrapping_add(a.wrapping_add(f).wrapping_add(k[i]).wrapping_add(m[g]).rotate_left(S[i]));
            a = t;
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
    }
    let mut out = [0u8; 16];
    for (i, s) in state.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&s.to_le_bytes());
    }
    out
}

/// RC4 of bytes with a key (the same call encrypts and decrypts).
pub fn rc4(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut s: Vec<u8> = (0..=255).collect();
    let mut j = 0u8;
    for i in 0..256 {
        j = j.wrapping_add(s[i]).wrapping_add(key[i % key.len()]);
        s.swap(i, j as usize);
    }
    let (mut i, mut j) = (0u8, 0u8);
    data.iter()
        .map(|&b| {
            i = i.wrapping_add(1);
            j = j.wrapping_add(s[i as usize]);
            s.swap(i as usize, j as usize);
            b ^ s[s[i as usize].wrapping_add(s[j as usize]) as usize]
        })
        .collect()
}

const PAD: [u8; 32] = [
    0x28, 0xBF, 0x4E, 0x5E, 0x4E, 0x75, 0x8A, 0x41, 0x64, 0x00, 0x4E, 0x56, 0xFF, 0xFA, 0x01, 0x08, 0x2E, 0x2E, 0x00, 0xB6,
    0xD0, 0x68, 0x3E, 0x80, 0x2F, 0x0C, 0xA9, 0xFE, 0x64, 0x53, 0x69, 0x7A,
];

fn padded(password: &[u8]) -> Vec<u8> {
    let mut p: Vec<u8> = password.iter().copied().take(32).collect();
    p.extend_from_slice(&PAD[..32 - p.len()]);
    p
}

/// RC4 with the key, then 19 more times with the key XOR 1..19.
fn rc4_20(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut out = rc4(key, data);
    for i in 1..=19u8 {
        let k: Vec<u8> = key.iter().map(|b| b ^ i).collect();
        out = rc4(&k, &out);
    }
    out
}

/// MD5 applied 50 more times to the digest.
fn md5_51(data: &[u8]) -> [u8; 16] {
    let mut h = md5(data);
    for _ in 0..50 {
        h = md5(&h);
    }
    h
}

/// Printing (also in high quality), copying and extraction for
/// accessibility are allowed; changes, notes, forms and assembly need the
/// owner password.
pub const PERMISSIONS: i32 = -1324;

/// The encryption of one document.
pub struct Security {
    key: [u8; 16],
    pub owner: Vec<u8>,
    pub user: Vec<u8>,
    pub id: [u8; 16],
}

impl Security {
    /// Encryption with the owner password; the user password may be
    /// empty, then the document opens without asking.
    pub fn new(owner_password: &[u8], user_password: &[u8], id: [u8; 16]) -> Security {
        let owner_password = if owner_password.is_empty() { user_password } else { owner_password };
        let owner_key = md5_51(&padded(owner_password));
        let owner = rc4_20(&owner_key, &padded(user_password));
        let mut seed = padded(user_password);
        seed.extend_from_slice(&owner);
        seed.extend_from_slice(&PERMISSIONS.to_le_bytes());
        seed.extend_from_slice(&id);
        let key = md5_51(&seed);
        let mut check = PAD.to_vec();
        check.extend_from_slice(&id);
        let mut user = rc4_20(&key, &md5(&check));
        user.extend_from_slice(&[0u8; 16]);
        Security { key, owner, user, id }
    }

    /// Encrypts a string or stream of an object.
    pub fn encrypt(&self, object: usize, data: &[u8]) -> Vec<u8> {
        let mut seed = self.key.to_vec();
        seed.extend_from_slice(&(object as u32).to_le_bytes()[..3]);
        seed.extend_from_slice(&[0, 0]);
        rc4(&md5(&seed), data)
    }

    /// The encryption dictionary.
    pub fn dictionary(&self) -> String {
        format!(
            "<< /Filter /Standard /V 2 /R 3 /Length 128 /P {PERMISSIONS} /O <{}> /U <{}> >>",
            hex(&self.owner),
            hex(&self.user)
        )
    }
}

pub fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02X}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_known() {
        assert_eq!(hex(&md5(b"")), "D41D8CD98F00B204E9800998ECF8427E");
        assert_eq!(hex(&md5(b"The quick brown fox jumps over the lazy dog")), "9E107D9D372BB6826BD81D3542A419D6");
        assert_eq!(hex(&md5(&[b'a'; 100])), "36A92CC94A9E0FA21F625F8BFB007ADF");
    }

    #[test]
    fn rc4_known() {
        assert_eq!(hex(&rc4(b"Key", b"Plaintext")), "BBF316E8D940AF0AD3");
    }

    #[test]
    fn permissions_bits() {
        // Bits 3 (print), 5 (copy), 10 (accessibility) and 12 (high
        // quality print), the reserved bits 7, 8 and 13-32.
        let p = PERMISSIONS as u32;
        assert_eq!(p, 0xFFFF_F000 | 1 << 2 | 1 << 4 | 0xC0 | 1 << 9 | 1 << 11);
    }
}
