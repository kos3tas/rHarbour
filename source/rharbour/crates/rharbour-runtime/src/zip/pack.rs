//! Writing raw deflate streams (RFC 1951) of any length piece by piece:
//! hash chains, lazy matches and, for each block, the smallest of stored
//! data, the fixed codes and codes of its own. The levels 0 to 9 choose how
//! long the search for a match may take, as in zlib.

use super::inflate::{DIST_BASE, DIST_EXTRA, LEN_BASE, LEN_EXTRA, ORDER};

const WINDOW: usize = 1 << 15;
const BLOCK: usize = 1 << 16;
const HASH: usize = 1 << 15;
const MIN: usize = 3;
const MAX: usize = 258;
const NONE: u32 = u32::MAX;

/// How hard a level looks for matches.
struct Effort {
    /// Candidates to look at.
    chain: usize,
    /// A match of this length ends the search.
    nice: usize,
    /// Whether a match waits for a longer one at the next byte.
    lazy: bool,
}

const EFFORTS: [Effort; 10] = [
    Effort { chain: 0, nice: 0, lazy: false },
    Effort { chain: 4, nice: 8, lazy: false },
    Effort { chain: 6, nice: 16, lazy: false },
    Effort { chain: 16, nice: 32, lazy: false },
    Effort { chain: 16, nice: 32, lazy: true },
    Effort { chain: 32, nice: 64, lazy: true },
    Effort { chain: 96, nice: 128, lazy: true },
    Effort { chain: 256, nice: 200, lazy: true },
    Effort { chain: 1024, nice: MAX, lazy: true },
    Effort { chain: 4096, nice: MAX, lazy: true },
];

/// A deflate stream being written.
pub struct Packer {
    effort: &'static Effort,
    /// Up to a window of packed data, then what waits for packing.
    data: Vec<u8>,
    /// Where the waiting data start.
    start: usize,
    /// The last position of a hash, and the one before each position.
    head: Vec<u32>,
    prev: Vec<u32>,
    bits: Bits,
}

impl Packer {
    /// Levels outside of 0 to 9 mean the usual one, 6.
    pub fn new(level: i64) -> Packer {
        let level = usize::try_from(level).ok().filter(|&l| l < 10).unwrap_or(6);
        Packer {
            effort: &EFFORTS[level],
            data: Vec::new(),
            start: 0,
            head: vec![NONE; if level == 0 { 0 } else { HASH }],
            prev: Vec::new(),
            bits: Bits::default(),
        }
    }

    /// Takes more data; what is ready goes to the end of `out`.
    pub fn write(&mut self, mut data: &[u8], out: &mut Vec<u8>) {
        while !data.is_empty() {
            // One byte more than a block has to wait, so that the last
            // block of the stream is never an empty one.
            if self.data.len() - self.start > BLOCK {
                self.block(BLOCK, false, out);
            }
            let room = BLOCK + 1 - (self.data.len() - self.start);
            let (now, later) = data.split_at(room.min(data.len()));
            self.data.extend_from_slice(now);
            data = later;
        }
    }

    /// Ends the stream.
    pub fn finish(mut self, out: &mut Vec<u8>) {
        while self.data.len() - self.start > BLOCK {
            self.block(BLOCK, false, out);
        }
        self.block(self.data.len() - self.start, true, out);
        self.bits.align(out);
    }

    /// Packs the next `len` waiting bytes.
    fn block(&mut self, len: usize, last: bool, out: &mut Vec<u8>) {
        let end = self.start + len;
        if self.effort.chain == 0 {
            stored(&mut self.bits, &self.data[self.start..end], last, out);
        } else {
            let tokens = self.tokens(end);
            encode(&mut self.bits, &tokens, &self.data[self.start..end], last, out);
        }
        self.start = end;
        self.slide();
    }

    /// Forgets the data before the window.
    fn slide(&mut self) {
        let gone = self.start.saturating_sub(WINDOW);
        if gone == 0 {
            return;
        }
        self.data.drain(..gone);
        self.start -= gone;
        self.prev.drain(..gone.min(self.prev.len()));
        let gone = gone as u32;
        for at in self.head.iter_mut().chain(&mut self.prev) {
            *at = if *at == NONE || *at < gone { NONE } else { *at - gone };
        }
    }

    /// Puts all positions before `to` into the chains.
    fn insert(&mut self, to: usize) {
        for at in self.prev.len()..to {
            let last = match self.data.get(at..at + MIN) {
                Some(&[a, b, c]) => {
                    let key = (u32::from(a) << 16 | u32::from(b) << 8 | u32::from(c)).wrapping_mul(0x9E37_79B1);
                    std::mem::replace(&mut self.head[(key >> 17) as usize], at as u32)
                }
                _ => NONE,
            };
            self.prev.push(last);
        }
    }

    /// The longest match for the data at `at` that is longer than `best`:
    /// its length and distance.
    fn longest(&mut self, at: usize, end: usize, mut best: usize) -> Option<(usize, usize)> {
        let max = (end - at).min(MAX);
        if max < MIN || best >= max {
            return None;
        }
        self.insert(at + 1);
        let here = &self.data[at..at + max];
        let mut found = None;
        let mut candidate = self.prev[at];
        for _ in 0..self.effort.chain {
            let from = candidate as usize;
            if candidate == NONE || at - from > WINDOW {
                break;
            }
            let there = &self.data[from..from + max];
            if there[best] == here[best] {
                let length = common(there, here);
                if length > best {
                    best = length;
                    found = Some((length, at - from));
                    if length >= self.effort.nice || length == max {
                        break;
                    }
                }
            }
            candidate = self.prev[from];
        }
        found
    }

    /// The waiting data up to `end` as literals and matches.
    fn tokens(&mut self, end: usize) -> Vec<Token> {
        let mut tokens = Vec::with_capacity((end - self.start) / 3 + 1);
        let mut at = self.start;
        while at < end {
            let Some(mut found) = self.longest(at, end, MIN - 1) else {
                tokens.push(Token::literal(self.data[at]));
                at += 1;
                continue;
            };
            while self.effort.lazy && found.0 < self.effort.nice {
                let Some(better) = self.longest(at + 1, end, found.0) else { break };
                tokens.push(Token::literal(self.data[at]));
                at += 1;
                found = better;
            }
            tokens.push(Token { length: found.0 as u16, value: found.1 as u16 });
            at += found.0;
        }
        self.insert(end);
        tokens
    }
}

/// How many bytes at the start of both are the same.
fn common(a: &[u8], b: &[u8]) -> usize {
    let mut done = 0;
    for (x, y) in a.chunks_exact(8).zip(b.chunks_exact(8)) {
        let word = |s: &[u8]| s.iter().rev().fold(0u64, |w, &byte| w << 8 | u64::from(byte));
        let differ = word(x) ^ word(y);
        if differ != 0 {
            return done + differ.trailing_zeros() as usize / 8;
        }
        done += 8;
    }
    done + a[done..].iter().zip(&b[done..]).take_while(|(x, y)| x == y).count()
}

/// A literal (length 0, the byte) or a match (its length and distance; the
/// distance 32768 fits).
#[derive(Clone, Copy)]
struct Token {
    length: u16,
    value: u16,
}

impl Token {
    fn literal(byte: u8) -> Token {
        Token { length: 0, value: u16::from(byte) }
    }
}

/// The bits of a stream, the lowest first.
#[derive(Default)]
struct Bits {
    value: u64,
    count: u32,
}

impl Bits {
    fn put(&mut self, value: u32, count: u32, out: &mut Vec<u8>) {
        self.value |= u64::from(value) << self.count;
        self.count += count;
        while self.count >= 8 {
            out.push(self.value as u8);
            self.value >>= 8;
            self.count -= 8;
        }
    }

    fn align(&mut self, out: &mut Vec<u8>) {
        if self.count > 0 {
            out.push(self.value as u8);
        }
        *self = Bits::default();
    }
}

fn stored(bits: &mut Bits, data: &[u8], last: bool, out: &mut Vec<u8>) {
    let mut rest = data;
    loop {
        let (part, more) = rest.split_at(rest.len().min(0xFFFF));
        bits.put(u32::from(last && more.is_empty()), 3, out);
        bits.align(out);
        let len = part.len() as u16;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(part);
        rest = more;
        if rest.is_empty() {
            return;
        }
    }
}

/// The index of the last base that is not greater.
fn slot(bases: &[u16], value: u16) -> usize {
    bases.partition_point(|&base| base <= value) - 1
}

/// Lengths and codes of the symbols; the codes have their first bit lowest.
struct Codes {
    lengths: Vec<u8>,
    codes: Vec<u16>,
}

impl Codes {
    fn of_lengths(lengths: Vec<u8>) -> Codes {
        let mut next = [0u32; 17];
        for &length in &lengths {
            next[usize::from(length) + 1] += u32::from(length != 0);
        }
        for i in 1..17 {
            next[i] = (next[i] + next[i - 1]) << 1;
        }
        let codes = lengths
            .iter()
            .map(|&length| {
                if length == 0 {
                    return 0;
                }
                let code = next[usize::from(length)] as u16;
                next[usize::from(length)] += 1;
                code.reverse_bits() >> (16 - length)
            })
            .collect();
        Codes { lengths, codes }
    }

    /// The best codes of at most `limit` bits for symbols that come so
    /// often.
    fn of_counts(counts: &[u32], limit: u8) -> Codes {
        let mut counts = counts.to_vec();
        loop {
            let lengths = huffman(&counts);
            if lengths.iter().all(|&l| l <= limit) {
                return Codes::of_lengths(lengths);
            }
            // Flatter counts make a lower tree.
            for count in counts.iter_mut().filter(|c| **c > 0) {
                *count = *count / 2 + 1;
            }
        }
    }

    fn put(&self, symbol: usize, bits: &mut Bits, out: &mut Vec<u8>) {
        bits.put(u32::from(self.codes[symbol]), u32::from(self.lengths[symbol]), out);
    }

    /// Bits of the codes for symbols that come so often.
    fn cost(&self, counts: &[u32]) -> u64 {
        counts.iter().zip(&self.lengths).map(|(&n, &l)| u64::from(n) * u64::from(l)).sum()
    }
}

/// The lengths of Huffman codes. A lone symbol gets a second one, because
/// some readers refuse a code that is not complete.
fn huffman(counts: &[u32]) -> Vec<u8> {
    let mut lengths = vec![0u8; counts.len()];
    let mut leaves: Vec<(u32, usize)> = (0..counts.len()).filter(|&i| counts[i] > 0).map(|i| (counts[i], i)).collect();
    if leaves.len() < 2 {
        let used = leaves.first().map_or(0, |leaf| leaf.1);
        lengths[used] = 1;
        lengths[usize::from(used == 0)] = 1;
        return lengths;
    }
    leaves.sort_unstable();
    // Two queues: the leaves by weight, and the inner nodes, which are made
    // in the order of their weights.
    let n = leaves.len();
    let mut weights: Vec<u64> = leaves.iter().map(|leaf| u64::from(leaf.0)).collect();
    let mut parents = vec![0usize; 2 * n - 1];
    let (mut leaf, mut inner) = (0, n);
    while weights.len() < 2 * n - 1 {
        let mut sum = 0;
        for _ in 0..2 {
            let take_leaf = leaf < n && (inner >= weights.len() || weights[leaf] <= weights[inner]);
            let node = if take_leaf { &mut leaf } else { &mut inner };
            sum += weights[*node];
            parents[*node] = weights.len();
            *node += 1;
        }
        weights.push(sum);
    }
    let mut depths = vec![0u8; 2 * n - 1];
    for node in (0..2 * n - 2).rev() {
        depths[node] = depths[parents[node]] + 1;
        if node < n {
            lengths[leaves[node].1] = depths[node];
        }
    }
    lengths
}

/// The lengths of both codes as symbols of the code for lengths, each with
/// the value and number of its extra bits.
fn length_symbols(lengths: &[u8]) -> Vec<(u8, u8, u8)> {
    let mut symbols = Vec::new();
    let mut at = 0;
    while at < lengths.len() {
        let value = lengths[at];
        let mut run = lengths[at..].iter().take_while(|&&l| l == value).count();
        at += run;
        if value == 0 {
            while run >= 11 {
                let part = run.min(138);
                symbols.push((18, part as u8 - 11, 7));
                run -= part;
            }
            if run >= 3 {
                symbols.push((17, run as u8 - 3, 3));
                run = 0;
            }
        } else {
            symbols.push((value, 0, 0));
            run -= 1;
            while run >= 3 {
                let part = run.min(6);
                symbols.push((16, part as u8 - 3, 2));
                run -= part;
            }
        }
        symbols.extend(std::iter::repeat((value, 0, 0)).take(run));
    }
    symbols
}

/// Writes one block the shortest way.
fn encode(bits: &mut Bits, tokens: &[Token], data: &[u8], last: bool, out: &mut Vec<u8>) {
    let mut literals = [0u32; 286];
    let mut distances = [0u32; 30];
    literals[256] = 1;
    let mut extra = 0u64;
    for token in tokens {
        if token.length == 0 {
            literals[usize::from(token.value)] += 1;
        } else {
            let (l, d) = (slot(&LEN_BASE, token.length), slot(&DIST_BASE, token.value));
            literals[257 + l] += 1;
            distances[d] += 1;
            extra += u64::from(LEN_EXTRA[l]) + u64::from(DIST_EXTRA[d]);
        }
    }
    let own = (Codes::of_counts(&literals, 15), Codes::of_counts(&distances, 15));
    let used = |codes: &Codes, least: usize| codes.lengths.iter().rposition(|&l| l != 0).map_or(least, |i| least.max(i + 1));
    let (lit_count, dist_count) = (used(&own.0, 257), used(&own.1, 1));
    let symbols = length_symbols(&[&own.0.lengths[..lit_count], &own.1.lengths[..dist_count]].concat());
    let mut counts = [0u32; 19];
    for symbol in &symbols {
        counts[usize::from(symbol.0)] += 1;
    }
    let meta = Codes::of_counts(&counts, 7);
    let meta_count = ORDER.iter().rposition(|&i| meta.lengths[i] != 0).map_or(4, |i| (i + 1).max(4));
    let head = 14 + 3 * meta_count as u64 + meta.cost(&counts) + symbols.iter().map(|s| u64::from(s.2)).sum::<u64>();
    let dynamic = head + own.0.cost(&literals) + own.1.cost(&distances);

    let fixed = super::inflate::fixed_lengths();
    let fixed = (Codes::of_lengths(fixed.0), Codes::of_lengths(fixed.1));
    let plain = fixed.0.cost(&literals) + fixed.1.cost(&distances);

    // A stored block: a header of up to 7 + 35 bits for every 65535 bytes.
    if data.len() as u64 * 8 + 80 < plain.min(dynamic) + extra {
        return stored(bits, data, last, out);
    }
    bits.put(u32::from(last), 1, out);
    let codes = if plain <= dynamic {
        bits.put(1, 2, out);
        fixed
    } else {
        bits.put(2, 2, out);
        bits.put(lit_count as u32 - 257, 5, out);
        bits.put(dist_count as u32 - 1, 5, out);
        bits.put(meta_count as u32 - 4, 4, out);
        for &i in &ORDER[..meta_count] {
            bits.put(u32::from(meta.lengths[i]), 3, out);
        }
        for &(symbol, value, count) in &symbols {
            meta.put(usize::from(symbol), bits, out);
            bits.put(u32::from(value), u32::from(count), out);
        }
        own
    };
    for token in tokens {
        if token.length == 0 {
            codes.0.put(usize::from(token.value), bits, out);
            continue;
        }
        let (l, d) = (slot(&LEN_BASE, token.length), slot(&DIST_BASE, token.value));
        codes.0.put(257 + l, bits, out);
        bits.put(u32::from(token.length - LEN_BASE[l]), u32::from(LEN_EXTRA[l]), out);
        codes.1.put(d, bits, out);
        bits.put(u32::from(token.value - DIST_BASE[d]), u32::from(DIST_EXTRA[d]), out);
    }
    codes.0.put(256, bits, out);
}
