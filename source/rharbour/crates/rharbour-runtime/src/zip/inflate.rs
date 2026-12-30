//! Reading raw deflate streams (RFC 1951) of any length piece by piece.

use std::io::{self, Read};

pub(super) const LEN_BASE: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
pub(super) const LEN_EXTRA: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
pub(super) const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
pub(super) const DIST_EXTRA: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];
/// The order of the lengths of the code for lengths.
pub(super) const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

const WINDOW: usize = 1 << 15;
const FAST: u32 = 10;

/// The lengths of the fixed codes.
pub(super) fn fixed_lengths() -> (Vec<u8>, Vec<u8>) {
    let mut literals = vec![8u8; 288];
    literals[144..256].fill(9);
    literals[256..280].fill(7);
    (literals, vec![5u8; 30])
}

/// Why a stream cannot be read.
#[derive(Debug)]
pub enum Fault {
    /// The data are not what was written.
    Data,
    /// The end is missing.
    Truncated,
    /// The file behind the stream cannot be read.
    File(io::Error),
}

type Result<T> = std::result::Result<T, Fault>;

/// The bits of a source, the lowest first.
struct Bits<R> {
    source: R,
    buffer: Vec<u8>,
    pos: usize,
    value: u64,
    count: u32,
}

impl<R: Read> Bits<R> {
    fn byte(&mut self) -> Result<Option<u8>> {
        if self.pos == self.buffer.len() {
            self.pos = 0;
            self.buffer.resize(1 << 14, 0);
            let read = loop {
                match self.source.read(&mut self.buffer) {
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    result => break result,
                }
            };
            self.buffer.truncate(*read.as_ref().unwrap_or(&0));
            if read.map_err(Fault::File)? == 0 {
                return Ok(None);
            }
        }
        self.pos += 1;
        Ok(Some(self.buffer[self.pos - 1]))
    }

    /// Tries to have at least 48 bits.
    fn fill(&mut self) -> Result<()> {
        while self.count <= 48 {
            let Some(byte) = self.byte()? else { break };
            self.value |= u64::from(byte) << self.count;
            self.count += 8;
        }
        Ok(())
    }

    fn skip(&mut self, count: u32) {
        self.value >>= count;
        self.count -= count;
    }

    fn take(&mut self, count: u32) -> Result<u32> {
        if self.count < count {
            self.fill()?;
            if self.count < count {
                return Err(Fault::Truncated);
            }
        }
        let value = (self.value & ((1 << count) - 1)) as u32;
        self.skip(count);
        Ok(value)
    }
}

/// A canonical Huffman code: short codes in a table by the next bits, the
/// others by counts per length.
struct Huffman {
    fast: Vec<u16>,
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Huffman {
    /// None for lengths that no code can have.
    fn new(lengths: &[u8]) -> Option<Huffman> {
        let mut counts = [0u16; 16];
        for &length in lengths {
            counts[usize::from(length)] += 1;
        }
        counts[0] = 0;
        let mut offsets = [0u16; 16];
        let mut codes = [0u32; 16];
        let mut room = 1i32;
        for i in 1..16 {
            offsets[i] = offsets[i - 1] + counts[i - 1];
            codes[i] = (codes[i - 1] + u32::from(counts[i - 1])) << 1;
            room = room * 2 - i32::from(counts[i]);
            if room < 0 {
                return None;
            }
        }
        let mut symbols = vec![0u16; lengths.len()];
        let mut fast = vec![0u16; 1 << FAST];
        for (symbol, &length) in lengths.iter().enumerate().filter(|(_, &l)| l != 0) {
            let l = usize::from(length);
            symbols[usize::from(offsets[l])] = symbol as u16;
            offsets[l] += 1;
            let code = codes[l];
            codes[l] += 1;
            if u32::from(length) <= FAST {
                let first = (code as u16).reverse_bits() >> (16 - length);
                for entry in fast[usize::from(first)..].iter_mut().step_by(1 << length) {
                    *entry = (symbol as u16) << 4 | u16::from(length);
                }
            }
        }
        Some(Huffman { fast, counts, symbols })
    }

    fn decode<R: Read>(&self, bits: &mut Bits<R>) -> Result<usize> {
        if bits.count < 15 {
            bits.fill()?;
        }
        let entry = self.fast[(bits.value & ((1 << FAST) - 1)) as usize];
        let length = u32::from(entry & 15);
        if length != 0 && length <= bits.count {
            bits.skip(length);
            return Ok(usize::from(entry >> 4));
        }
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for length in 1..16 {
            if bits.count < length {
                return Err(Fault::Truncated);
            }
            code |= (bits.value >> (length - 1) & 1) as i32;
            let count = i32::from(self.counts[length as usize]);
            if code - count < first {
                bits.skip(length);
                return Ok(usize::from(self.symbols[(index + code - first) as usize]));
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err(Fault::Data)
    }
}

enum State {
    /// Before the header of a block.
    Header,
    /// Inside of a stored block, bytes left.
    Stored(usize),
    /// Inside of a block with codes.
    Codes(Box<(Huffman, Huffman)>),
    End,
}

/// A deflate stream being read.
pub struct Inflater<R> {
    bits: Bits<R>,
    state: State,
    last: bool,
    /// The window and after it what the reader has not taken.
    data: Vec<u8>,
    /// Where the data for the reader start.
    ready: usize,
}

impl<R: Read> Inflater<R> {
    pub fn new(source: R) -> Inflater<R> {
        Inflater {
            bits: Bits { source, buffer: Vec::new(), pos: 0, value: 0, count: 0 },
            state: State::Header,
            last: false,
            data: Vec::new(),
            ready: 0,
        }
    }

    /// Fills the buffer as far as the stream goes; the bytes read.
    pub fn read(&mut self, buffer: &mut [u8]) -> Result<usize> {
        let mut done = 0;
        while done < buffer.len() {
            if self.ready == self.data.len() {
                if self.ready > 4 * WINDOW {
                    self.data.drain(..self.ready - WINDOW);
                    self.ready = WINDOW;
                }
                self.step(self.ready + WINDOW)?;
                if self.ready == self.data.len() {
                    break;
                }
            }
            let count = (buffer.len() - done).min(self.data.len() - self.ready);
            buffer[done..done + count].copy_from_slice(&self.data[self.ready..self.ready + count]);
            self.ready += count;
            done += count;
        }
        Ok(done)
    }

    /// The rest of the stream.
    pub fn read_all(mut self) -> Result<(Vec<u8>, usize)> {
        self.step(usize::MAX)?;
        // Whole bytes read ahead belong to what follows the stream.
        let spare = self.bits.count as usize / 8 + self.bits.buffer.len() - self.bits.pos;
        Ok((self.data, spare))
    }

    /// Reads on until there are `goal` bytes of data or the stream ends.
    fn step(&mut self, goal: usize) -> Result<()> {
        while self.data.len() < goal {
            match &mut self.state {
                State::End => return Ok(()),
                State::Header if self.last => self.state = State::End,
                State::Header => {
                    self.last = self.bits.take(1)? == 1;
                    self.state = match self.bits.take(2)? {
                        0 => {
                            self.bits.skip(self.bits.count % 8);
                            let len = self.bits.take(16)?;
                            if self.bits.take(16)? != len ^ 0xFFFF {
                                return Err(Fault::Data);
                            }
                            State::Stored(len as usize)
                        }
                        1 => codes(&fixed_lengths().0, &fixed_lengths().1)?,
                        2 => own_codes(&mut self.bits)?,
                        _ => return Err(Fault::Data),
                    };
                }
                State::Stored(0) => self.state = State::Header,
                State::Stored(left) => {
                    self.data.push(self.bits.take(8)? as u8);
                    *left -= 1;
                }
                State::Codes(pair) => {
                    if run(&mut self.bits, pair, &mut self.data, goal)? {
                        self.state = State::Header;
                    }
                }
            }
        }
        Ok(())
    }
}

fn codes(literals: &[u8], distances: &[u8]) -> Result<State> {
    match (Huffman::new(literals), Huffman::new(distances)) {
        (Some(l), Some(d)) => Ok(State::Codes(Box::new((l, d)))),
        _ => Err(Fault::Data),
    }
}

/// The codes in the header of a block.
fn own_codes<R: Read>(bits: &mut Bits<R>) -> Result<State> {
    let literals = bits.take(5)? as usize + 257;
    let distances = bits.take(5)? as usize + 1;
    let count = bits.take(4)? as usize + 4;
    if literals > 286 || distances > 30 {
        return Err(Fault::Data);
    }
    let mut meta = [0u8; 19];
    for &i in &ORDER[..count] {
        meta[i] = bits.take(3)? as u8;
    }
    let meta = Huffman::new(&meta).ok_or(Fault::Data)?;
    let mut lengths = Vec::with_capacity(literals + distances);
    while lengths.len() < literals + distances {
        let (value, times) = match meta.decode(bits)? {
            16 => (*lengths.last().ok_or(Fault::Data)?, 3 + bits.take(2)?),
            17 => (0, 3 + bits.take(3)?),
            18 => (0, 11 + bits.take(7)?),
            length => (length as u8, 1),
        };
        lengths.extend(std::iter::repeat(value).take(times as usize));
    }
    if lengths.len() > literals + distances {
        return Err(Fault::Data);
    }
    codes(&lengths[..literals], &lengths[literals..])
}

/// Reads literals and matches up to the goal; true at the end of the block.
fn run<R: Read>(bits: &mut Bits<R>, codes: &(Huffman, Huffman), data: &mut Vec<u8>, goal: usize) -> Result<bool> {
    while data.len() < goal {
        let symbol = codes.0.decode(bits)?;
        if symbol < 256 {
            data.push(symbol as u8);
            continue;
        }
        if symbol == 256 {
            return Ok(true);
        }
        let i = symbol - 257;
        let base = *LEN_BASE.get(i).ok_or(Fault::Data)?;
        let length = usize::from(base) + bits.take(u32::from(LEN_EXTRA[i]))? as usize;
        let i = codes.1.decode(bits)?;
        let base = *DIST_BASE.get(i).ok_or(Fault::Data)?;
        let distance = usize::from(base) + bits.take(u32::from(DIST_EXTRA[i]))? as usize;
        if distance > data.len() {
            return Err(Fault::Data);
        }
        let start = data.len() - distance;
        if distance >= length {
            data.extend_from_within(start..start + length);
        } else {
            for at in start..start + length {
                data.push(data[at]);
            }
        }
    }
    Ok(false)
}
