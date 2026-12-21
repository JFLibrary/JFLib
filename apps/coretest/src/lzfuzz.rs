// lzfuzz -- (engine wave L2, P5) the zstd and LZ4 decoders on damaged frames: real frames (pieces of the given data packed at
// zstd levels 1, 3, 9 and 19, as LZ4 blocks and LZ4 frames) with bits flipped, bytes overwritten, cut off, inserted or taken
// out, and pieces of two frames joined or copied over each other.  Each damaged frame goes through zstd::decompress (or
// lz4::decompress / frame_decompress) with an output limit and through the stream decoder (zstd::Decoder, lz4::FrameDecoder)
// in pieces of 1 to 7 bytes or of up to 64 KiB with output buffers of 1 byte to 64 KiB.  A panic ends the program (the
// failure this looks for); counted as bad: more output than the limit, a stream decoder that makes no progress, a stream
// decoder that finishes a frame with other bytes than the one-shot decoder.
//
//   coretest --zstd fuzz N [SEED] [FILE..]   N cases over lz.rs's samples and the files; exit code 1 when one is bad
//   the group compress runs a short one (lz::run)
//
// Only alloc and compress: the same file is built into a bench of its own with overflow checks (docs/ENGINE_LEISTUNG.md
// "Nachtrag").

use alloc::vec::Vec;

use compress::stream::{Decode, Status};
use compress::{lz4, zstd};

/// a reproducible pseudo-random generator (xorshift)
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { (self.next() % n as u64) as usize }
    }
}

/// a frame and the length of what it holds
type Frame = (Vec<u8>, usize);

/// the frames a run damages
pub struct Frames {
    pub zstd: Vec<Frame>,
    pub lz4: Vec<Frame>,
    pub lz4f: Vec<Frame>,
}

/// up to `pieces` pieces of each input (1 byte to 24 KiB, small inputs whole), each as zstd frames of the four levels (19 for
/// pieces up to 8 KiB), an LZ4 block and an LZ4 frame
pub fn frames(inputs: &[Vec<u8>], pieces: usize, rng: &mut Rng) -> Frames {
    let mut f = Frames { zstd: Vec::new(), lz4: Vec::new(), lz4f: Vec::new() };
    for data in inputs {
        for k in 0..pieces {
            let piece: &[u8] = if data.len() <= 24 << 10 && k == 0 {
                data
            } else {
                let n = 1 + rng.below((24 << 10).min(data.len().max(1)));
                let at = rng.below(data.len().saturating_sub(n) + 1);
                &data[at..(at + n).min(data.len())]
            };
            for level in [1, 3, 9, 19] {
                if level == 19 && piece.len() > 8 << 10 {
                    continue;
                }
                f.zstd.push((zstd::compress(piece, level), piece.len()));
            }
            f.lz4.push((lz4::compress(piece), piece.len()));
            f.lz4f.push((lz4::frame_compress(piece), piece.len()));
        }
    }
    f
}

/// what a run saw
#[derive(Default, Debug)]
pub struct Tally {
    pub cases: u64,
    /// one-shot decodes refused, taken
    pub refused: u64,
    pub taken: u64,
    /// stream decodes that ended a frame, refused
    pub stream_end: u64,
    pub stream_refused: u64,
    /// more output than the limit, a stuck stream decoder, a stream that ends with other bytes than the one-shot decode
    pub bad: u64,
}

/// one damage to `g` (other: the frames of its kind, for joins)
fn damage(g: &mut Vec<u8>, other: &[Frame], rng: &mut Rng) {
    match rng.below(7) {
        0 => {
            for _ in 0..1 + rng.below(8) {
                if !g.is_empty() {
                    let b = rng.below(g.len() * 8);
                    g[b / 8] ^= 1 << (b % 8);
                }
            }
        }
        1 => {
            for _ in 0..1 + rng.below(16) {
                if !g.is_empty() {
                    let at = rng.below(g.len());
                    g[at] = rng.next() as u8;
                }
            }
        }
        2 => {
            let n = rng.below(g.len() + 1);
            g.truncate(n);
        }
        3 => {
            // the start of this frame, the end of another
            let o = &other[rng.below(other.len())].0;
            let a = rng.below(g.len() + 1);
            let b = rng.below(o.len() + 1);
            g.truncate(a);
            g.extend_from_slice(&o[b..]);
        }
        4 => {
            let at = rng.below(g.len() + 1);
            let n = 1 + rng.below(64);
            let ins: Vec<u8> = (0..n).map(|_| rng.next() as u8).collect();
            g.splice(at..at, ins);
        }
        5 => {
            if !g.is_empty() {
                let at = rng.below(g.len());
                let n = (1 + rng.below(64)).min(g.len() - at);
                g.drain(at..at + n);
            }
        }
        _ => {
            // bytes of another frame copied over a place of this one
            let o = &other[rng.below(other.len())].0;
            if !g.is_empty() && !o.is_empty() {
                let n = 1 + rng.below(256.min(o.len()));
                let from = rng.below(o.len() - n + 1);
                let to = rng.below(g.len());
                let n = n.min(g.len() - to);
                g[to..to + n].copy_from_slice(&o[from..from + n]);
            }
        }
    }
}

/// a stream decoder over `g` in pieces -> Some(output) when it ended a frame, None when it refused or stopped (`bad` counts a
/// stuck one); at most `cap` bytes of output are kept
fn stream(d: &mut dyn Decode, g: &[u8], rng: &mut Rng, cap: usize, bad: &mut u64) -> Option<Vec<u8>> {
    let small = rng.below(2) == 0;
    let mut out = Vec::new();
    let mut buf = alloc::vec![0u8; if rng.below(2) == 0 { 1 + rng.below(4096) } else { 64 << 10 }];
    let mut at = 0;
    let mut stuck = 0;
    loop {
        let n = if small { 1 + rng.below(7) } else { 1 + rng.below(64 << 10) };
        let piece = &g[at..(at + n).min(g.len())];
        let step = match d.decode(piece, &mut buf) {
            Ok(s) => s,
            Err(_) => return None,
        };
        if step.read > piece.len() || step.written > buf.len() {
            *bad += 1;
            return None;
        }
        at += step.read;
        if out.len() < cap {
            out.extend_from_slice(&buf[..step.written.min(cap - out.len())]);
        }
        match step.status {
            Status::End => return Some(out),
            _ if step.read == 0 && step.written == 0 => {
                if at >= g.len() {
                    // all input given: it ends here, whole or not
                    return d.finish().ok().map(|_| out);
                }
                stuck += 1;
                if stuck > 3 {
                    *bad += 1;
                    return None;
                }
            }
            _ => stuck = 0,
        }
        if out.len() >= cap {
            return None;
        }
    }
}

/// the frames as they are through the stream decoders: how many of each kind end with the bytes the one-shot decoder gives
/// (all of them, or the harness is wrong)
pub fn clean(f: &Frames, rng: &mut Rng) -> (usize, usize, usize, usize) {
    let mut bad = 0u64;
    let (mut z, mut l) = (0, 0);
    for (g, _) in &f.zstd {
        let mut d = zstd::Decoder::single().with_window_max(8 << 20);
        if stream(&mut d, g, rng, 4 << 20, &mut bad) == zstd::decompress(g, 1 << 24) {
            z += 1;
        }
    }
    for (g, _) in &f.lz4f {
        let mut d = lz4::FrameDecoder::single();
        if stream(&mut d, g, rng, 4 << 20, &mut bad) == lz4::frame_decompress(g, 1 << 24) {
            l += 1;
        }
    }
    (z, f.zstd.len(), l, f.lz4f.len())
}

/// n damaged frames through the decoders
pub fn run(f: &Frames, n: u64, rng: &mut Rng, t: &mut Tally) {
    for _ in 0..n {
        let kind = rng.below(10);
        let set = if kind < 6 { &f.zstd } else if kind < 8 { &f.lz4 } else { &f.lz4f };
        if set.is_empty() {
            continue;
        }
        let (orig, len) = &set[rng.below(set.len())];
        let mut g = orig.clone();
        for _ in 0..1 + rng.below(2) {
            damage(&mut g, set, rng);
        }
        let limit = match rng.below(4) {
            0 => *len,
            1 => len / 2,
            2 => len + 100,
            _ => 1 << 20,
        };
        t.cases += 1;
        let one = match kind {
            0..6 => zstd::decompress(&g, limit),
            6 | 7 => lz4::decompress(&g, limit),
            _ => lz4::frame_decompress(&g, limit),
        };
        match &one {
            Some(o) if o.len() > limit => t.bad += 1,
            Some(_) => t.taken += 1,
            None => t.refused += 1,
        }
        if kind >= 6 && kind < 8 {
            continue;
        }
        // the stream decoder of the same frames: when it ends a single frame the one-shot decoder took whole, the same bytes
        let cap = 4 << 20;
        let s = if kind < 6 {
            let mut d = zstd::Decoder::single().with_window_max(8 << 20);
            stream(&mut d, &g, rng, cap, &mut t.bad)
        } else {
            let mut d = lz4::FrameDecoder::single();
            stream(&mut d, &g, rng, cap, &mut t.bad)
        };
        match s {
            Some(s) => {
                t.stream_end += 1;
                // (the one-shot decoder reads every frame of g: compare only where g is one frame it took whole)
                if let Some(o) = &one {
                    if limit >= 1 << 20 && o.len() == s.len() && *o != s {
                        t.bad += 1;
                    }
                }
            }
            None => t.stream_refused += 1,
        }
    }
}
