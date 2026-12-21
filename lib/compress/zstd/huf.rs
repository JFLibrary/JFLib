// huf -- the Huffman code of zstd's literals
//
//   read_table(b) -> (Table, used)   a tree description: weights stored directly (4 bits each)
//                                    or FSE compressed (two interleaved states); the weight of
//                                    the last symbol is implied (the code is complete)
//   decode_into(table, stream, out)  one backward stream of out.len() symbols; (L2) decode4_into: zstd's four side by side
//   Code::build(hist)                length-limited (11 bits) optimal code by package-merge
//   Code::build_max(hist, bits)      the same with fewer bits (a dictionary's table)
//   Code::from_weights(w)            the code of a tree description (a dictionary's)
//   code.write_table / encode        the description and one stream
//
// Codes are canonical in zstd's order: lower weights (longer codes) take the lower values.

use alloc::vec;
use alloc::vec::Vec;

use super::bits::{BackReader, Rev, Writer};
use super::fse::{self, highbit, CTable, DTable};

pub const MAX_BITS: u32 = 11;

/// a decoding table: entry = symbol | bits << 8.  ((L2, P5) always 2^MAX_BITS entries, those of a smaller table repeated: the
/// next MAX_BITS bits of a stream pick the entry whatever the table's log, without a check of the index.  `d`: the same bits
/// read as up to two symbols, first | second << 8 | their bits << 16 | how many (1, 2) << 24: two where the second's code
/// fits in what the first leaves of the 11 bits)
#[derive(Clone)]
pub struct Table {
    pub t: Vec<u16>,
    pub d: Vec<u32>,
}

const FULL: usize = 1 << MAX_BITS;

/// a tree description -> the table and the bytes it took
pub fn read_table(b: &[u8]) -> Option<(Table, usize)> {
    let (w, used) = read_weights(b)?;
    Some((from_weights(w)?, used))
}

/// the explicit weights of a tree description and its size
pub(super) fn read_weights(b: &[u8]) -> Option<(Vec<u8>, usize)> {
    let hb = *b.first()? as usize;
    let mut w: Vec<u8> = Vec::new();
    if hb < 128 {
        let data = b.get(1..1 + hb)?;
        let (counts, log, n) = fse::read_ncount(data, 255, 6)?;
        let dt = DTable::build(&counts, log)?;
        let mut r = BackReader::new(&data[n..])?;
        let mut s1 = r.read(log) as usize;
        let mut s2 = r.read(log) as usize;
        loop {
            if w.len() > 253 {
                return None;
            }
            let e = dt.t[s1];
            w.push(e.sym);
            s1 = e.base as usize + r.read(e.nb as u32) as usize;
            if r.pos() < 0 {
                w.push(dt.t[s2].sym);
                break;
            }
            let e = dt.t[s2];
            w.push(e.sym);
            s2 = e.base as usize + r.read(e.nb as u32) as usize;
            if r.pos() < 0 {
                w.push(dt.t[s1].sym);
                break;
            }
        }
        Some((w, 1 + hb))
    } else {
        let n = hb - 127;
        let bytes = b.get(1..1 + n.div_ceil(2))?;
        for i in 0..n {
            let x = bytes[i / 2];
            w.push(if i % 2 == 0 { x >> 4 } else { x & 15 });
        }
        Some((w, 1 + n.div_ceil(2)))
    }
}

/// the explicit weights and the implied last one -> (all weights, the table's log)
pub(super) fn full_weights(mut w: Vec<u8>) -> Option<(Vec<u8>, u32)> {
    let mut total = 0u32;
    for &x in &w {
        if x as u32 > MAX_BITS {
            return None;
        }
        if x > 0 {
            total += 1 << (x - 1);
        }
    }
    if total == 0 {
        return None;
    }
    let log = highbit(total) + 1;
    if log > MAX_BITS {
        return None;
    }
    let rest = (1u32 << log) - total;
    if !rest.is_power_of_two() {
        return None;
    }
    w.push((highbit(rest) + 1) as u8);
    Some((w, log))
}

pub(super) fn from_weights(w: Vec<u8>) -> Option<Table> {
    let (w, log) = full_weights(w)?;
    let mut rank = [0u32; 13];
    for &x in &w {
        rank[x as usize] += 1;
    }
    if rank[1] < 2 || rank[1] & 1 != 0 {
        return None;
    }
    let mut start = [0u32; 13];
    let mut next = 0;
    for wt in 1..=log as usize {
        start[wt] = next;
        next += rank[wt] << (wt - 1);
    }
    let mut t = vec![0u16; 1 << log];
    for (s, &x) in w.iter().enumerate() {
        if x == 0 {
            continue;
        }
        let len = 1u32 << (x - 1);
        let e = s as u16 | ((log + 1 - x as u32) as u16) << 8;
        for slot in &mut t[start[x as usize] as usize..(start[x as usize] + len) as usize] {
            *slot = e;
        }
        start[x as usize] += len;
    }
    let t: Vec<u16> = (0..FULL).map(|i| t[i >> (MAX_BITS - log)]).collect();
    let d = (0..FULL)
        .map(|i| {
            let e1 = t[i] as u32;
            let n1 = e1 >> 8;
            let e2 = t[(i << n1) & (FULL - 1)] as u32;
            let n2 = e2 >> 8;
            if n1 + n2 <= MAX_BITS { (e1 & 0xff) | (e2 & 0xff) << 8 | (n1 + n2) << 16 | 2 << 24 } else { (e1 & 0xff) | n1 << 16 | 1 << 24 }
        })
        .collect();
    Some(Table { t, d })
}

/// the tables of `t` as arrays (their index never checked)
fn arrays(t: &Table) -> Option<(&[u16; FULL], &[u32; FULL])> {
    Some((<&[u16; FULL]>::try_from(&t.t[..]).ok()?, <&[u32; FULL]>::try_from(&t.d[..]).ok()?))
}

/// symbols one at a time into all of `o`, four a refill
#[inline(always)]
fn singles(r: &mut Rev, tt: &[u16; FULL], o: &mut [u8]) {
    let mut chunks = o.chunks_exact_mut(4);
    for c in &mut chunks {
        r.refill();
        for x in c.iter_mut() {
            let e = tt[r.peek(MAX_BITS) as usize & (FULL - 1)];
            *x = e as u8;
            r.skip((e >> 8) as u32);
        }
    }
    r.refill();
    for x in chunks.into_remainder() {
        let e = tt[r.peek(MAX_BITS) as usize & (FULL - 1)];
        *x = e as u8;
        r.skip((e >> 8) as u32);
    }
}

/// one or two symbols at o[j..] from the next 11 bits (both bytes written: o has a byte after them) -> how many
#[inline(always)]
fn double(r: &mut Rev, dt: &[u32; FULL], o: &mut [u8], j: usize) -> usize {
    let e = dt[r.peek(MAX_BITS) as usize & (FULL - 1)];
    o[j] = e as u8;
    o[j + 1] = (e >> 8) as u8;
    r.skip((e >> 16) & 0xff);
    (e >> 24) as usize
}

/// (engine wave L2, P5) decode one stream into `out`, a symbol per byte of it (the stream must be used up exactly): one or
/// two symbols a look into the table, five looks (at most 55 bits) a refill; the last ten or so one at a time
pub fn decode_into(t: &Table, src: &[u8], out: &mut [u8]) -> bool {
    let Some(mut r) = Rev::new(src) else { return false };
    let Some((tt, dt)) = arrays(t) else { return false };
    rest(&mut r, dt, tt, out, 0);
    r.left() == 0
}

/// two streams side by side into their outputs: two looks of each, five times a refill, while each has 11 symbols left; the
/// rest of each one at a time
#[inline(always)]
fn pair(ra: &mut Rev, rb: &mut Rev, dt: &[u32; FULL], tt: &[u16; FULL], oa: &mut [u8], ob: &mut [u8]) {
    let (mut ja, mut jb) = (0usize, 0usize);
    while ja + 11 <= oa.len() && jb + 11 <= ob.len() {
        ra.refill();
        rb.refill();
        for _ in 0..5 {
            ja += double(ra, dt, oa, ja);
            jb += double(rb, dt, ob, jb);
        }
    }
    rest(ra, dt, tt, oa, ja);
    rest(rb, dt, tt, ob, jb);
}

/// the rest of a stream from o[j..] on: two symbols a look while 11 are left, then one at a time
#[inline(always)]
fn rest(r: &mut Rev, dt: &[u32; FULL], tt: &[u16; FULL], o: &mut [u8], mut j: usize) {
    while j + 11 <= o.len() {
        r.refill();
        for _ in 0..5 {
            j += double(r, dt, o, j);
        }
    }
    singles(r, tt, &mut o[j..]);
}

/// (engine wave L2, P5) four streams side by side into four parts of `out` (zstd's four streams of literals: the first three
/// `seg` symbols each, the last the rest): the four registers interleaved, two symbols a look where they fit
pub fn decode4_into(t: &Table, src: [&[u8]; 4], out: &mut [u8], seg: usize) -> bool {
    let (Some(mut r0), Some(mut r1), Some(mut r2), Some(mut r3)) = (Rev::new(src[0]), Rev::new(src[1]), Rev::new(src[2]), Rev::new(src[3])) else { return false };
    if out.len() < 3 * seg {
        return false;
    }
    let Some((tt, dt)) = arrays(t) else { return false };
    let (o0, rest) = out.split_at_mut(seg);
    let (o1, rest) = rest.split_at_mut(seg);
    let (o2, o3) = rest.split_at_mut(seg);
    // (two streams side by side, then the other two: fewer values to hold than four at once)
    pair(&mut r0, &mut r1, dt, tt, o0, o1);
    pair(&mut r2, &mut r3, dt, tt, o2, o3);
    r0.left() == 0 && r1.left() == 0 && r2.left() == 0 && r3.left() == 0
}

/// a code for compression
#[derive(Clone)]
pub struct Code {
    pub log: u32,
    pub code: [u16; 256],
    pub nb: [u8; 256],
    /// the largest symbol with a code (its weight is implied)
    pub max_sym: usize,
}

/// code lengths limited to max_bits (package-merge; at least two symbols)
fn lengths(hist: &[u32; 256], syms: &[usize], max_bits: u32) -> [u8; 256] {
    let m = syms.len();
    let mut leaves: Vec<(u64, u32)> = syms.iter().enumerate().map(|(i, &s)| (hist[s] as u64, i as u32)).collect();
    leaves.sort_by_key(|x| x.0);
    // nodes m.. are packages of two items
    let mut kids: Vec<(u32, u32)> = Vec::new();
    let mut cur = leaves.clone();
    for _ in 1..max_bits {
        let mut pk = Vec::with_capacity(cur.len() / 2);
        for p in cur.chunks_exact(2) {
            kids.push((p[0].1, p[1].1));
            pk.push((p[0].0 + p[1].0, (m + kids.len() - 1) as u32));
        }
        let mut merged = Vec::with_capacity(leaves.len() + pk.len());
        let (mut a, mut b) = (0, 0);
        while a < leaves.len() || b < pk.len() {
            if b >= pk.len() || (a < leaves.len() && leaves[a].0 <= pk[b].0) {
                merged.push(leaves[a]);
                a += 1;
            } else {
                merged.push(pk[b]);
                b += 1;
            }
        }
        cur = merged;
    }
    let mut len = [0u8; 256];
    let mut stack: Vec<u32> = Vec::new();
    for item in cur.iter().take(2 * m - 2) {
        stack.push(item.1);
        while let Some(id) = stack.pop() {
            if (id as usize) < m {
                len[syms[id as usize]] += 1;
            } else {
                let (x, y) = kids[id as usize - m];
                stack.push(x);
                stack.push(y);
            }
        }
    }
    len
}

impl Code {
    /// None with fewer than two different symbols
    pub fn build(hist: &[u32; 256]) -> Option<Code> {
        Code::build_max(hist, MAX_BITS)
    }

    /// codes of at most max_bits bits (max_bits >= 8 for 256 symbols)
    pub fn build_max(hist: &[u32; 256], max_bits: u32) -> Option<Code> {
        let syms: Vec<usize> = (0..256).filter(|&s| hist[s] > 0).collect();
        if syms.len() < 2 || syms.len() > 1 << max_bits {
            return None;
        }
        let len = lengths(hist, &syms, max_bits);
        let log = *len.iter().max()? as u32;
        let mut rank = [0u32; 13];
        for &s in &syms {
            rank[(log + 1 - len[s] as u32) as usize] += 1;
        }
        let mut start = [0u32; 13];
        let mut next = 0;
        for wt in 1..=log as usize {
            start[wt] = next;
            next += rank[wt] << (wt - 1);
        }
        let mut c = Code { log, code: [0; 256], nb: [0; 256], max_sym: *syms.last()? };
        for &s in &syms {
            let wt = (log + 1 - len[s] as u32) as usize;
            c.code[s] = (start[wt] >> (wt - 1)) as u16;
            c.nb[s] = len[s];
            start[wt] += 1 << (wt - 1);
        }
        Some(c)
    }

    /// the code of all weights (the implied last one included), as read_table assigns it
    pub fn from_weights(w: &[u8]) -> Option<Code> {
        let mut total = 0u32;
        for &x in w {
            if x as u32 > MAX_BITS {
                return None;
            }
            if x > 0 {
                total += 1 << (x - 1);
            }
        }
        if total == 0 || !total.is_power_of_two() || w.len() > 256 {
            return None;
        }
        let log = highbit(total);
        let mut rank = [0u32; 13];
        for &x in w {
            rank[x as usize] += 1;
        }
        let mut start = [0u32; 13];
        let mut next = 0;
        for wt in 1..=log as usize {
            start[wt] = next;
            next += rank[wt] << (wt - 1);
        }
        let mut c = Code { log, code: [0; 256], nb: [0; 256], max_sym: 0 };
        for (s, &x) in w.iter().enumerate() {
            if x == 0 {
                continue;
            }
            let wt = x as usize;
            c.code[s] = (start[wt] >> (wt - 1)) as u16;
            c.nb[s] = (log + 1 - x as u32) as u8;
            start[wt] += 1 << (wt - 1);
            c.max_sym = s;
        }
        Some(c)
    }

    /// whether every symbol of hist has a code
    pub fn covers(&self, hist: &[u32; 256]) -> bool {
        hist.iter().zip(self.nb.iter()).all(|(&c, &n)| c == 0 || n > 0)
    }

    fn weight(&self, s: usize) -> u8 {
        if self.nb[s] == 0 { 0 } else { (self.log + 1 - self.nb[s] as u32) as u8 }
    }

    /// bits of the data with this code
    pub fn cost(&self, hist: &[u32; 256]) -> u64 {
        hist.iter().zip(self.nb.iter()).map(|(&c, &n)| c as u64 * n as u64).sum()
    }

    /// the tree description (false: it does not fit the format; use raw literals)
    pub fn write_table(&self, out: &mut Vec<u8>) -> bool {
        let w: Vec<u8> = (0..self.max_sym).map(|s| self.weight(s)).collect();
        let n = w.len();
        let mut best: Option<Vec<u8>> = None;
        if n <= 128 {
            let mut d = alloc::vec![(127 + n) as u8];
            for p in w.chunks(2) {
                d.push(p[0] << 4 | p.get(1).copied().unwrap_or(0));
            }
            best = Some(d);
        }
        if n >= 2 {
            if let Some(d) = fse_weights(&w) {
                if best.as_ref().is_none_or(|b| d.len() < b.len()) {
                    best = Some(d);
                }
            }
        }
        match best {
            Some(d) => {
                out.extend_from_slice(&d);
                true
            }
            None => false,
        }
    }

    /// one stream (the decoder reads it backward: the last symbol is written first)
    pub fn encode(&self, data: &[u8]) -> Vec<u8> {
        let mut w = Writer::new();
        for &b in data.iter().rev() {
            w.add(self.code[b as usize] as u64, self.nb[b as usize] as u32);
        }
        w.close()
    }
}

/// weights FSE compressed with two interleaved states; checked by decoding them again (the
/// decoder stops when it reads past the stream, which needs a state with bits to read)
fn fse_weights(w: &[u8]) -> Option<Vec<u8>> {
    let n = w.len();
    let mut hist = [0u32; 13];
    for &x in w {
        hist[x as usize] += 1;
    }
    let top = (0..13).rev().find(|&i| hist[i] > 0)?;
    let log = fse::choose_log(n, top, 6);
    let norm = fse::normalize(&hist[..=top], log);
    let ct = CTable::build(&norm, log)?;
    let mut out = alloc::vec![0u8];
    fse::write_ncount(&mut out, &norm, log);
    let mut bw = Writer::new();
    let mut st = [0u32; 2];
    st[(n - 1) % 2] = ct.init(w[n - 1]);
    st[(n - 2) % 2] = ct.init(w[n - 2]);
    for i in (0..n - 2).rev() {
        st[i % 2] = ct.encode(&mut bw, st[i % 2], w[i]);
    }
    ct.flush(&mut bw, st[1]);
    ct.flush(&mut bw, st[0]);
    out.extend_from_slice(&bw.close());
    let size = out.len() - 1;
    if size >= 128 {
        return None;
    }
    out[0] = size as u8;
    let (back, used) = read_weights(&out)?;
    (used == out.len() && back == w).then_some(out)
}
