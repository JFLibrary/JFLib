// bits -- the bit streams of zstd
//
//   Writer      forward, least significant bit first; close() adds the end marker (a 1 bit)
//               that the backward reader starts from (FSE, Huffman and sequence streams)
//   BackReader  reads such a stream from its end marker towards the start; reading past the
//               start yields zero bits and leaves pos() negative (FSE weight streams end that way)
//   Rev         (L2) the same in a 64-bit register refilled a word at a time (literals, sequences)
//   FwdReader   forward, least significant bit first (FSE table descriptions)

use alloc::vec::Vec;

#[inline(always)]
fn mask(n: u32) -> u64 {
    if n >= 64 { !0 } else { (1u64 << n) - 1 }
}

/// little-endian 64 bits from byte i (zero beyond the end)
#[inline(always)]
fn load64(b: &[u8], i: usize) -> u64 {
    // ((L2, P5) one load: the eight bytes as an array, not each byte with a check of its own)
    if let Some(w) = b.get(i..).and_then(|s| s.first_chunk::<8>()) {
        u64::from_le_bytes(*w)
    } else {
        let mut v = 0u64;
        for k in 0..8 {
            if let Some(&x) = b.get(i + k) {
                v |= (x as u64) << (8 * k);
            }
        }
        v
    }
}

pub struct Writer {
    pub out: Vec<u8>,
    acc: u64,
    n: u32,
}

impl Writer {
    pub fn new() -> Writer {
        Writer { out: Vec::new(), acc: 0, n: 0 }
    }

    /// append the low `bits` bits of v (bits <= 32)
    #[inline(always)]
    pub fn add(&mut self, v: u64, bits: u32) {
        if bits == 0 {
            return;
        }
        self.acc |= (v & mask(bits)) << self.n;
        self.n += bits;
        if self.n >= 32 {
            self.out.extend_from_slice(&(self.acc as u32).to_le_bytes());
            self.acc >>= 32;
            self.n -= 32;
        }
    }

    /// the bytes so far, the last one padded with zero bits
    pub fn finish(mut self) -> Vec<u8> {
        while self.n > 0 {
            self.out.push(self.acc as u8);
            self.acc >>= 8;
            self.n = self.n.saturating_sub(8);
        }
        self.out
    }

    /// the end marker, then finish
    pub fn close(mut self) -> Vec<u8> {
        self.add(1, 1);
        self.finish()
    }
}

pub struct BackReader<'a> {
    b: &'a [u8],
    /// bits not read yet (negative: read past the start)
    pos: isize,
}

impl<'a> BackReader<'a> {
    /// None for an empty stream or a last byte without the end marker
    pub fn new(b: &'a [u8]) -> Option<BackReader<'a>> {
        let last = *b.last()?;
        if last == 0 {
            return None;
        }
        let hb = 7 - last.leading_zeros() as isize;
        Some(BackReader { b, pos: (b.len() as isize - 1) * 8 + hb })
    }

    #[inline(always)]
    fn bits_at(&self, start: isize, n: u32) -> u64 {
        if start >= 0 {
            let s = start as usize;
            (load64(self.b, s / 8) >> (s % 8)) & mask(n)
        } else {
            let avail = start + n as isize;
            if avail <= 0 { 0 } else { (load64(self.b, 0) & mask(avail as u32)) << (-start) as u32 }
        }
    }

    /// the next n bits (n <= 56), most significant first in the value
    #[inline(always)]
    pub fn read(&mut self, n: u32) -> u64 {
        if n == 0 {
            return 0;
        }
        self.pos -= n as isize;
        self.bits_at(self.pos, n)
    }

    pub fn pos(&self) -> isize {
        self.pos
    }
}

/// (engine wave L2, P5) the same backward stream as BackReader in a register of 64 bits, refilled up to 8 bytes at a time:
/// peek/read/skip need no branch, refill() once per a few reads (afterwards at least 56 bits can be read, except where the
/// stream's start comes first: the bits below it read as zeros, as BackReader's).  left(): bits not read yet (negative: read
/// past the start)
pub struct Rev<'a> {
    b: &'a [u8],
    /// the window: bytes at..at + 8 of b (b shorter than 8: its bytes, zeros above them)
    at: usize,
    bits: u64,
    /// bits of the window taken from its top (the end marker and the zeros above it with them)
    used: u32,
}

impl<'a> Rev<'a> {
    /// None for an empty stream or a last byte without the end marker
    pub fn new(b: &'a [u8]) -> Option<Rev<'a>> {
        let last = *b.last()?;
        if last == 0 {
            return None;
        }
        let (at, pad) = if b.len() >= 8 { (b.len() - 8, 0) } else { (0, (8 - b.len()) as u32 * 8) };
        Some(Rev { b, at, bits: load64(b, at), used: pad + last.leading_zeros() + 1 })
    }

    /// the next n bits (n <= 56 after a refill), most significant first in the value
    #[inline(always)]
    pub fn peek(&self, n: u32) -> u64 {
        // (two shifts: n may be 0; past the start the register's low end is zeros, as the stream's bits below it are)
        (self.bits.wrapping_shl(self.used) >> (63 - n)) >> 1
    }

    #[inline(always)]
    pub fn skip(&mut self, n: u32) {
        self.used += n;
    }

    #[inline(always)]
    pub fn read(&mut self, n: u32) -> u64 {
        let v = self.peek(n);
        self.used += n;
        v
    }

    /// the window moved down by the whole bytes read
    #[inline(always)]
    pub fn refill(&mut self) {
        let k = ((self.used >> 3) as usize).min(self.at);
        self.at -= k;
        self.used -= 8 * k as u32;
        self.bits = load64(self.b, self.at);
    }

    pub fn left(&self) -> isize {
        self.at as isize * 8 + 64 - self.used as isize
    }
}

pub struct FwdReader<'a> {
    b: &'a [u8],
    pos: usize,
}

impl<'a> FwdReader<'a> {
    pub fn new(b: &'a [u8]) -> FwdReader<'a> {
        FwdReader { b, pos: 0 }
    }

    pub fn peek(&self, n: u32) -> u64 {
        (load64(self.b, self.pos / 8) >> (self.pos % 8)) & mask(n)
    }

    pub fn skip(&mut self, n: u32) {
        self.pos += n as usize;
    }

    pub fn read(&mut self, n: u32) -> u64 {
        let v = self.peek(n);
        self.skip(n);
        v
    }

    /// whole bytes touched so far
    pub fn bytes(&self) -> usize {
        self.pos.div_ceil(8)
    }
}
