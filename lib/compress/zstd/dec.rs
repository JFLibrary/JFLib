// dec -- the zstd frame decoder (RFC 8878): frames and skippable frames, raw / RLE /
// compressed blocks, raw / RLE / Huffman / treeless literals with 1 or 4 streams, sequences
// with predefined / RLE / FSE / repeat tables, repeat offsets, content size and checksum.
// A frame that names a dictionary needs it (decompress_with_dict; dict.rs): its tables and
// repeat offsets start the frame, its content stands before the output.  Every length,
// offset and table is checked: corrupt input gives None, never a panic or more than max_out
// bytes.

use alloc::vec::Vec;

use super::bits::Rev;
use super::dict::Dictionary;
use super::fse::{self, DTable};
use super::huf;
use super::seq::*;
use crate::xxh::xxh64;

pub const MAGIC: u32 = 0xFD2F_B528;
pub const BLOCK_MAX: usize = 128 << 10;

/// what carries over from block to block inside a frame
pub(super) struct State {
    huf: Option<huf::Table>,
    ll: Option<DTable>,
    of: Option<DTable>,
    ml: Option<DTable>,
    rep: [u64; 3],
    lits: Vec<u8>,
    /// (L2, P5) the literal lengths', offsets' and match lengths' tables as SeqEntry (made a block)
    seq: [Vec<SeqEntry>; 3],
}

impl State {
    pub(super) fn new() -> State {
        State { huf: None, ll: None, of: None, ml: None, rep: [1, 4, 8], lits: Vec::new(), seq: [Vec::new(), Vec::new(), Vec::new()] }
    }

    /// the state a frame with this dictionary starts in
    pub(super) fn with(dict: Option<&Dictionary>) -> State {
        let mut st = State::new();
        if let Some(d) = dict {
            st.rep = d.rep.map(|r| r as u64);
            if let Some(e) = &d.ent {
                st.huf = Some(e.huf.clone());
                st.of = DTable::build(&e.of.norm, e.of.log);
                st.ml = DTable::build(&e.ml.norm, e.ml.log);
                st.ll = DTable::build(&e.ll.norm, e.ll.log);
            }
        }
        st
    }
}

/// the dictionary a frame header names: Ok(None) for none, Err when the frame names one that
/// is not given.  A frame that names none takes the given one (raw content dictionaries).
pub(super) fn pick<'a>(id: u32, dict: Option<&'a Dictionary>) -> Result<Option<&'a Dictionary>, ()> {
    match dict {
        Some(d) if id == 0 || d.id == id => Ok(Some(d)),
        _ if id == 0 => Ok(None),
        _ => Err(()),
    }
}

pub(super) fn rd_le(b: &[u8]) -> u64 {
    b.iter().rev().fold(0u64, |a, &x| a << 8 | x as u64)
}

/// decode all frames of src -> None on corruption, unsupported features or > max_out bytes
pub fn decompress(src: &[u8], max_out: usize) -> Option<Vec<u8>> {
    frames(src, max_out, None)
}

/// decompress with a dictionary: frames that name it or none (None also for a frame that
/// names another one)
pub fn decompress_with_dict(src: &[u8], max_out: usize, dict: &Dictionary) -> Option<Vec<u8>> {
    frames(src, max_out, Some(dict))
}

/// the dictionary ID a frame header names (None: none, or not a zstd frame)
pub fn dictionary_id(src: &[u8]) -> Option<u32> {
    if rd_le(src.get(..4)?) as u32 != MAGIC {
        return None;
    }
    let fhd = *src.get(4)?;
    let p = 5 + usize::from(fhd & 0x20 == 0);
    let n = [0, 1, 2, 4][(fhd & 3) as usize];
    let id = rd_le(src.get(p..p + n)?) as u32;
    (id != 0).then_some(id)
}

fn frames(src: &[u8], max_out: usize, dict: Option<&Dictionary>) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < src.len() {
        let magic = rd_le(src.get(i..i + 4)?) as u32;
        if magic & 0xFFFF_FFF0 == 0x184D_2A50 {
            let n = rd_le(src.get(i + 4..i + 8)?) as usize;
            i = i.checked_add(n)?.checked_add(8).filter(|&e| e <= src.len())?;
            continue;
        }
        if magic != MAGIC {
            return None;
        }
        i += frame(&src[i..], &mut out, max_out, dict)?;
    }
    Some(out)
}

/// the content size a frame header declares (None: not stated or not a zstd frame)
pub fn content_size(src: &[u8]) -> Option<u64> {
    if rd_le(src.get(..4)?) as u32 != MAGIC {
        return None;
    }
    let fhd = *src.get(4)?;
    let single = fhd & 0x20 != 0;
    let mut p = 5 + if single { 0 } else { 1 };
    p += [0, 1, 2, 4][(fhd & 3) as usize];
    match (fhd >> 6, single) {
        (0, false) => None,
        (0, true) => Some(*src.get(p)? as u64),
        (1, _) => Some(rd_le(src.get(p..p + 2)?) + 256),
        (2, _) => Some(rd_le(src.get(p..p + 4)?)),
        _ => Some(rd_le(src.get(p..p + 8)?)),
    }
}

fn frame(src: &[u8], out: &mut Vec<u8>, max_out: usize, dict: Option<&Dictionary>) -> Option<usize> {
    let fhd = *src.get(4)?;
    if fhd & 0x08 != 0 {
        return None; // reserved bit
    }
    let single = fhd & 0x20 != 0;
    let checksum = fhd & 0x04 != 0;
    let mut p = 5;
    let mut window = 0u64;
    if !single {
        let wd = *src.get(p)?;
        p += 1;
        let exp = (wd >> 3) as u32 + 10;
        if exp > 41 {
            return None;
        }
        let base = 1u64 << exp;
        window = base + (base / 8) * (wd & 7) as u64;
    }
    let did_size = [0, 1, 2, 4][(fhd & 3) as usize];
    let id = rd_le(src.get(p..p + did_size)?) as u32;
    p += did_size;
    let dict = pick(id, dict).ok()?;
    let fcs_size = match fhd >> 6 {
        0 => usize::from(single),
        1 => 2,
        2 => 4,
        _ => 8,
    };
    let fcs = if fcs_size > 0 {
        let v = rd_le(src.get(p..p + fcs_size)?) + if fcs_size == 2 { 256 } else { 0 };
        p += fcs_size;
        if v > (max_out - out.len()) as u64 {
            return None;
        }
        Some(v)
    } else {
        None
    };
    // the frame's window: its Window_Size, the content size when that is smaller (a single
    // segment: the content size); a match reaches no farther back than it and the dictionary's
    // content, as in the stream decoder (sdec.rs) and the zstd tool
    if single {
        window = fcs.unwrap_or(0);
    }
    if let Some(n) = fcs {
        window = window.min(n);
    }
    let reach = usize::try_from(window).unwrap_or(usize::MAX).saturating_add(dict.map_or(0, |d| d.content.len()));
    // the dictionary's content stands before the frame's output while it is decoded: a history
    // of its own (block's prefix), not copied into the output for each frame (a frame of nine
    // bytes copied all of it)
    let prefix: &[u8] = dict.map_or(&[], |d| &d.content);
    let start = out.len();
    if let Some(n) = fcs {
        out.reserve((n as usize).min(64 << 20));
    }
    let mut st = State::with(dict);
    loop {
        let h = rd_le(src.get(p..p + 3)?) as usize;
        p += 3;
        let last = h & 1 != 0;
        let size = h >> 3;
        if size > BLOCK_MAX {
            return None;
        }
        match (h >> 1) & 3 {
            0 => {
                let b = src.get(p..p + size)?;
                if b.len() > max_out - out.len() {
                    return None;
                }
                out.extend_from_slice(b);
                p += size;
            }
            1 => {
                let b = *src.get(p)?;
                if size > max_out - out.len() {
                    return None;
                }
                out.resize(out.len() + size, b);
                p += 1;
            }
            2 => {
                let b = src.get(p..p + size)?;
                block(&mut st, b, out, start, max_out, reach, prefix)?;
                p += size;
            }
            _ => return None,
        }
        if last {
            break;
        }
    }
    if fcs.is_some_and(|n| n != (out.len() - start) as u64) {
        return None;
    }
    if checksum {
        let c = rd_le(src.get(p..p + 4)?) as u32;
        if xxh64(&out[start..], 0) as u32 != c {
            return None;
        }
        p += 4;
    }
    Some(p)
}

/// the literals section -> bytes used and, for raw literals, where they lie in src (they are not copied); else the literals
/// land in st.lits
fn literals(st: &mut State, src: &[u8]) -> Option<(usize, Option<(usize, usize)>)> {
    let b0 = *src.first()? as usize;
    let ty = b0 & 3;
    let sf = (b0 >> 2) & 3;
    if ty < 2 {
        let (n, hs) = match sf {
            0 | 2 => (b0 >> 3, 1),
            1 => ((b0 >> 4) | (*src.get(1)? as usize) << 4, 2),
            _ => ((b0 >> 4) | (*src.get(1)? as usize) << 4 | (*src.get(2)? as usize) << 12, 3),
        };
        if n > BLOCK_MAX {
            return None;
        }
        if ty == 0 {
            // ((L2, P5) read where they are)
            src.get(hs..hs + n)?;
            return Some((hs + n, Some((hs, hs + n))));
        }
        let b = *src.get(hs)?;
        st.lits.clear();
        st.lits.resize(n, b);
        return Some((hs + 1, None));
    }
    let (hs, bits, streams) = match sf {
        0 => (3, 10, 1),
        1 => (3, 10, 4),
        2 => (4, 14, 4),
        _ => (5, 18, 4),
    };
    // the header has up to 40 bits (5 bytes): taken apart in u64, as a usize of 32 bits (wasm32)
    // would lose the compressed size's upper bits
    let h = rd_le(src.get(..hs)?);
    let m = (1u64 << bits) - 1;
    let regen = ((h >> 4) & m) as usize;
    let csize = ((h >> (4 + bits)) & m) as usize;
    if regen > BLOCK_MAX {
        return None;
    }
    let mut data = src.get(hs..hs + csize)?;
    if ty == 2 {
        let (t, used) = huf::read_table(data)?;
        st.huf = Some(t);
        data = &data[used..];
    }
    let t = st.huf.as_ref()?;
    // ((L2, P5) into the literals' buffer at their size, the four streams side by side; only what it grows by is zeroed)
    st.lits.truncate(regen);
    st.lits.resize(regen, 0);
    if streams == 1 {
        if !huf::decode_into(t, data, &mut st.lits) {
            return None;
        }
    } else {
        if data.len() < 10 {
            return None;
        }
        let s1 = rd_le(&data[0..2]) as usize;
        let s2 = rd_le(&data[2..4]) as usize;
        let s3 = rd_le(&data[4..6]) as usize;
        let rest = data.len() - 6;
        let s4 = rest.checked_sub(s1 + s2 + s3)?;
        let seg = regen.div_ceil(4);
        regen.checked_sub(3 * seg)?;
        let (a, b, c) = (6 + s1, 6 + s1 + s2, 6 + s1 + s2 + s3);
        if !huf::decode4_into(t, [&data[6..a], &data[a..b], &data[b..c], &data[c..c + s4]], &mut st.lits, seg) {
            return None;
        }
    }
    Some((hs + csize, None))
}

/// one table of the sequences section -> bytes used
fn table(mode: u8, src: &[u8], prev: &mut Option<DTable>, def: &[i16], def_log: u32, max_sym: usize, max_log: u32) -> Option<usize> {
    match mode {
        0 => {
            *prev = Some(DTable::build(def, def_log)?);
            Some(0)
        }
        1 => {
            let s = *src.first()?;
            if s as usize > max_sym {
                return None;
            }
            *prev = Some(DTable::rle(s));
            Some(1)
        }
        2 => {
            let (counts, log, used) = fse::read_ncount(src, max_sym, max_log)?;
            *prev = Some(DTable::build(&counts, log)?);
            Some(used)
        }
        _ => prev.is_some().then_some(0),
    }
}

/// one compressed block appended to out (out[start..]: the frame's output so far, `prefix`
/// before it: the dictionary's content; a match reaches at most `window` back)
pub(super) fn block(st: &mut State, src: &[u8], out: &mut Vec<u8>, start: usize, max_out: usize, window: usize, prefix: &[u8]) -> Option<()> {
    let (mut p, raw) = literals(st, src)?;
    let limit = max_out.min(out.len() + BLOCK_MAX);
    let b0 = *src.get(p)? as usize;
    let nseq = if b0 < 128 {
        p += 1;
        b0
    } else if b0 < 255 {
        p += 2;
        ((b0 - 128) << 8) + *src.get(p - 1)? as usize
    } else {
        p += 3;
        rd_le(src.get(p - 2..p)?) as usize + 0x7F00
    };
    let mut lits = core::mem::take(&mut st.lits);
    if nseq == 0 {
        let l = raw.map_or(&lits[..], |(a, b)| &src[a..b]);
        if p != src.len() || l.len() > limit - out.len() {
            return None;
        }
        out.extend_from_slice(l);
        st.lits = lits;
        return Some(());
    }
    let modes = *src.get(p)?;
    p += 1;
    if modes & 3 != 0 {
        return None;
    }
    p += table(modes >> 6, src.get(p..)?, &mut st.ll, &LL_DEFAULT, LL_DEFAULT_LOG, LL_MAX, LL_LOG_MAX)?;
    p += table((modes >> 4) & 3, src.get(p..)?, &mut st.of, &OF_DEFAULT, OF_DEFAULT_LOG, OF_MAX, OF_LOG_MAX)?;
    p += table((modes >> 2) & 3, src.get(p..)?, &mut st.ml, &ML_DEFAULT, ML_DEFAULT_LOG, ML_MAX, ML_LOG_MAX)?;
    let (llt, oft, mlt) = (st.ll.as_ref()?, st.of.as_ref()?, st.ml.as_ref()?);
    // ((L2, P5) each table's entries with the code's base value and extra bits in them: one look a field)
    seq_table(&mut st.seq[0], llt, &LL_BASE, &LL_BITS)?;
    seq_table(&mut st.seq[1], oft, &OF_BASE, &OF_BITS)?;
    seq_table(&mut st.seq[2], mlt, &ML_BASE, &ML_BITS)?;
    let bits = src.get(p..)?;
    // ((L2, P5) the block's output written in place: out grows by what the block may make and 32 bytes, literals and matches
    // copied in pieces of 16 bytes (copy_match; a shorter period first one by one): the pieces may reach past the end, what lies
    // there is written again or cut off; out cut to what was made at the end, also when the block is refused)
    let base = out.len();
    out.resize(limit + 32, 0);
    let logs = [llt.log, oft.log, mlt.log];
    // (raw literals: the block's bytes from them on, so that a piece of 16 may reach past them; else 16 zeros behind them)
    let (made, nl);
    if let Some((a, b)) = raw {
        nl = b - a;
        made = sequences(bits, &st.seq, logs, nseq, &mut st.rep, &src[a..], nl, out, base, start, limit, window, prefix);
    } else {
        nl = lits.len();
        lits.resize(nl + 16, 0);
        made = sequences(bits, &st.seq, logs, nseq, &mut st.rep, &lits, nl, out, base, start, limit, window, prefix);
        lits.truncate(nl);
    }
    st.lits = lits;
    match made {
        Some(o) => {
            out.truncate(o);
            Some(())
        }
        None => {
            out.truncate(base);
            None
        }
    }
}

/// (L2, P5) an entry of a sequence table: the next state's base and bits, the code's value base and extra bits
#[derive(Clone, Copy, Default)]
pub(super) struct SeqEntry {
    state: u16,
    nb: u8,
    extra: u8,
    value: u32,
}

/// the entries of a sequence table (its size or more; 512 entries: a state, masked, never needs a check)
const SEQ: usize = 512;

/// the offsets' value bases and extra bits (code c: 2^c and c bits)
const OF_BASE: [u32; 32] = {
    let mut b = [0u32; 32];
    let mut c = 0;
    while c < 32 {
        b[c] = 1 << c;
        c += 1;
    }
    b
};
const OF_BITS: [u8; 32] = {
    let mut b = [0u8; 32];
    let mut c = 0;
    while c < 32 {
        b[c] = c as u8;
        c += 1;
    }
    b
};

/// a DTable's entries with their code's base and extra bits into `out` (SEQ entries) -> None: a symbol beyond the codes
fn seq_table(out: &mut Vec<SeqEntry>, t: &DTable, base: &[u32], bits: &[u8]) -> Option<()> {
    if t.t.len() > SEQ {
        return None;
    }
    out.clear();
    out.resize(SEQ, SeqEntry::default());
    for (o, e) in out.iter_mut().zip(&t.t) {
        *o = SeqEntry { state: e.base, nb: e.nb, extra: *bits.get(e.sym as usize)?, value: *base.get(e.sym as usize)? };
    }
    Some(())
}

/// 16 bytes of `b` from `from` to `to` (to >= from + 16 or the other way round)
#[inline(always)]
fn copy16(b: &mut [u8], from: usize, to: usize) {
    let mut t = [0u8; 16];
    t.copy_from_slice(&b[from..from + 16]);
    b[to..to + 16].copy_from_slice(&t);
}

/// `n` bytes from `from` to `to` in b (from < to; where they overlap the source repeats with the period to - from); b has 16
/// bytes after to + n.  (L2, P5) Also the LZ4 block decoder's
#[inline(always)]
pub(crate) fn copy_match(b: &mut [u8], from: usize, to: usize, n: usize) {
    let d = to - from;
    if d >= 16 && n <= 32 {
        // (short: two pieces at most, no call)
        let mut k = 0;
        while k < n {
            copy16(b, from + k, to + k);
            k += 16;
        }
    } else if d >= 16 {
        // (long: copy_within in pieces that do not overlap their source, each as long as all that is there before it)
        let mut done = 0;
        while done < n {
            let k = (d + done).min(n - done);
            b.copy_within(from..from + k, to + done);
            done += k;
        }
    } else {
        // (a shorter period: its first bytes one by one up to a multiple of it of at least 16, then pieces of 16 from that far
        // back, or for a long one copy_within of what is there, doubling)
        let p = d * 16usize.div_ceil(d.max(1));
        let first = n.min(p);
        for k in 0..first {
            b[to + k] = b[from + k];
        }
        let mut k = first;
        if n - k <= 64 {
            while k < n {
                copy16(b, to + k - p, to + k);
                k += 16;
            }
        } else {
            while k < n {
                let c = k.min(n - k);
                b.copy_within(to..to + c, to + k);
                k += c;
            }
        }
    }
}

/// the sequences of a block from their bit stream into out[base..] (out is longer than `limit` by 32), the literals `lits[..nl]`
/// (lits longer: pieces of 16) -> the output's length (None: refused)
#[allow(clippy::too_many_arguments)]
fn sequences(bits: &[u8], seq: &[Vec<SeqEntry>; 3], logs: [u32; 3], nseq: usize, rep_io: &mut [u64; 3], lits: &[u8], nl: usize, out: &mut [u8], base: usize, start: usize,
             limit: usize, window: usize, prefix: &[u8]) -> Option<usize> {
    let mut r = Rev::new(bits)?;
    let lt = <&[SeqEntry; SEQ]>::try_from(&seq[0][..]).ok()?;
    let ot = <&[SeqEntry; SEQ]>::try_from(&seq[1][..]).ok()?;
    let mt = <&[SeqEntry; SEQ]>::try_from(&seq[2][..]).ok()?;
    if out.len() < limit + 32 {
        return None;
    }
    r.refill();
    let mut sll = r.read(logs[0]) as usize;
    let mut sof = r.read(logs[1]) as usize;
    let mut sml = r.read(logs[2]) as usize;
    let mut lp = 0usize;
    let mut o = base;
    let mut rep = *rep_io;
    for i in 0..nseq {
        let (el, eo, em) = (lt[sll & (SEQ - 1)], ot[sof & (SEQ - 1)], mt[sml & (SEQ - 1)]);
        let (ofc, mlb, llb) = (eo.extra as u32, em.extra as u32, el.extra as u32);
        // (a refill leaves at least 57 bits: the offset's (up to 31), the lengths' (16 each) and the next states' (26) need a
        // second one only when they come to more; as zstd's own decoder)
        r.refill();
        let ov = eo.value as u64 + r.read(ofc);
        if ofc > 25 {
            r.refill();
        }
        let ml = em.value as usize + r.read(mlb) as usize;
        let ll = el.value as usize + r.read(llb) as usize;
        if ofc + mlb + llb > 31 {
            r.refill();
        }
        let off = if ov > 3 {
            let o = ov - 3;
            rep = [o, rep[0], rep[1]];
            o
        } else {
            match ov as usize - 1 + usize::from(ll == 0) {
                0 => rep[0],
                1 => {
                    rep = [rep[1], rep[0], rep[2]];
                    rep[0]
                }
                2 => {
                    rep = [rep[2], rep[0], rep[1]];
                    rep[0]
                }
                _ => {
                    let o = rep[0].checked_sub(1).filter(|&o| o > 0)?;
                    rep = [o, rep[0], rep[1]];
                    o
                }
            }
        };
        if i + 1 < nseq {
            sll = el.state as usize + r.read(el.nb as u32) as usize;
            sml = em.state as usize + r.read(em.nb as u32) as usize;
            sof = eo.state as usize + r.read(eo.nb as u32) as usize;
        }
        // literals, then the match (it may overlap its own output)
        if ll > nl - lp || ll + ml > limit - o {
            return None;
        }
        if ll <= 16 && lp + 16 <= lits.len() {
            out[o..o + 16].copy_from_slice(&lits[lp..lp + 16]);
        } else {
            out[o..o + ll].copy_from_slice(&lits[lp..lp + ll]);
        }
        lp += ll;
        o += ll;
        let off = off as usize;
        let have = o - start;
        if off == 0 || off > have + prefix.len() || off > window {
            return None;
        }
        let mut rem = ml;
        let from = if off > have {
            // the match starts in the prefix; what is left of it goes on at the frame's first byte
            let at = prefix.len() - (off - have);
            let k = rem.min(prefix.len() - at);
            out[o..o + k].copy_from_slice(&prefix[at..at + k]);
            o += k;
            rem -= k;
            start
        } else {
            o - off
        };
        copy_match(out, from, o, rem);
        o += rem;
    }
    if r.left() != 0 || nl - lp > limit - o {
        return None;
    }
    out[o..o + nl - lp].copy_from_slice(&lits[lp..nl]);
    *rep_io = rep;
    Some(o + nl - lp)
}
