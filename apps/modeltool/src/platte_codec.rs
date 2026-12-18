// platte_codec -- (L1 performance research, 2026-12-18; docs/ENGINE_LEISTUNG.md "Auf der Platte") the mesh codecs of the prototype,
// written after the specification of EXT_meshopt_compression (KhronosGroup/glTF, extensions/2.0/Vendor/EXT_meshopt_compression),
// without its reference code: a measurement, not yet a conforming reader (no files of other tools were decoded with it)
//
//   encode_vertices / decode_vertices   mode 0 "ATTRIBUTES": elements of a fixed stride (a multiple of 4, at most 256) in blocks of up
//                                       to 256, each byte lane on its own as zigzag differences to the element before, in groups
//                                       of 16 of 0, 2, 4 or 8 bits (the escape of the 2 and 4 bit forms: the byte after the group)
//   encode_triangles / decode_triangles mode 1 "TRIANGLES": a code byte per triangle over a FIFO of 16 edges and one of 16
//                                       vertices, the next new vertex, the last explicit index +- 1, explicit ones as zigzag LEB128
//   oct_encode / oct_decode             the filter OCTAHEDRAL: a unit normal in two K-bit signed numbers and the third as "one"
//   optimize_cache / optimize_fetch     the order that makes the codecs small: triangles for a vertex cache (Forsyth's linear-speed
//                                       method, a cache of 32), vertices in the order the triangles first use them
//
// Decoders never panic: every read is checked against what is left, every index against the count given.

use alloc::vec;
use alloc::vec::Vec;

// ---------------------------------------------------------------- mode 0: attributes

const VERTEX_HEADER: u8 = 0xa0;
const TAIL_MIN: usize = 32;

fn zig8(v: u8) -> u8 {
    if v & 0x80 != 0 { !(v << 1) } else { v << 1 }
}

fn unzig8(v: u8) -> u8 {
    if v & 1 != 0 { !(v >> 1) } else { v >> 1 }
}

/// elements in an attribute block for this stride
pub fn block_elements(stride: usize) -> usize {
    ((8192 / stride) & !15).min(256)
}

/// a group of 16 values in `bits` (0, 2, 4, 8) -> bytes, None when 0 bits do not hold it
fn group_encode(v: &[u8; 16], bits: u32, out: &mut Vec<u8>) {
    match bits {
        0 => {}
        8 => out.extend_from_slice(v),
        _ => {
            let sentinel = (1u8 << bits) - 1;
            let per = 8 / bits as usize;
            for k in 0..16 / per {
                let mut b = 0u8;
                for j in 0..per {
                    let x = v[k * per + j].min(sentinel);
                    b |= x << (8 - bits as usize * (j + 1));
                }
                out.push(b);
            }
            for &x in v {
                if x >= sentinel {
                    out.push(x);
                }
            }
        }
    }
}

fn group_size(v: &[u8; 16], bits: u32) -> usize {
    match bits {
        0 => {
            if v.iter().all(|&x| x == 0) {
                0
            } else {
                usize::MAX
            }
        }
        8 => 16,
        _ => {
            let sentinel = (1u8 << bits) - 1;
            2 * bits as usize + v.iter().filter(|&&x| x >= sentinel).count()
        }
    }
}

/// `data`: `count` elements of `stride` bytes -> the stream of mode 0
pub fn encode_vertices(data: &[u8], count: usize, stride: usize) -> Vec<u8> {
    assert!(stride % 4 == 0 && stride <= 256 && data.len() == count * stride);
    let mut out = vec![VERTEX_HEADER];
    let first: Vec<u8> = if count > 0 { data[..stride].to_vec() } else { vec![0; stride] };
    let mut last = first.clone();
    let be = block_elements(stride);
    let mut at = 0;
    while at < count {
        let n = be.min(count - at);
        let groups = n.div_ceil(16);
        for lane in 0..stride {
            // deltas of this lane
            let mut d = vec![0u8; groups * 16];
            let mut prev = last[lane];
            for i in 0..n {
                let x = data[(at + i) * stride + lane];
                d[i] = zig8(x.wrapping_sub(prev));
                prev = x;
            }
            let mut head = vec![0u8; groups.div_ceil(4)];
            let mut body = Vec::new();
            for g in 0..groups {
                let v: [u8; 16] = d[g * 16..g * 16 + 16].try_into().unwrap_or([0; 16]);
                let (mut best, mut mode) = (usize::MAX, 3u8);
                for (m, bits) in [(0u8, 0u32), (1, 2), (2, 4), (3, 8)] {
                    let s = group_size(&v, bits);
                    if s < best {
                        best = s;
                        mode = m;
                    }
                }
                head[g / 4] |= mode << ((g % 4) * 2);
                group_encode(&v, [0, 2, 4, 8][mode as usize], &mut body);
            }
            out.extend_from_slice(&head);
            out.extend_from_slice(&body);
        }
        for lane in 0..stride {
            last[lane] = data[(at + n - 1) * stride + lane];
        }
        at += n;
    }
    // the tail: the first element, zero padded in front to at least 32 bytes
    let tail = stride.max(TAIL_MIN);
    out.extend(core::iter::repeat_n(0u8, tail - stride));
    out.extend_from_slice(&first);
    out
}

/// the stream of mode 0 -> `count` elements of `stride` bytes (None: not such a stream)
pub fn decode_vertices(src: &[u8], count: usize, stride: usize) -> Option<Vec<u8>> {
    if stride % 4 != 0 || stride > 256 || src.first() != Some(&VERTEX_HEADER) {
        return None;
    }
    let tail = stride.max(TAIL_MIN);
    if src.len() < 1 + tail {
        return None;
    }
    let body_end = src.len() - tail;
    let mut last: Vec<u8> = src[src.len() - stride..].to_vec();
    let mut out = vec![0u8; count.checked_mul(stride)?];
    let be = block_elements(stride);
    let mut p = 1usize;
    let mut at = 0;
    let mut d = [0u8; 256];
    while at < count {
        let n = be.min(count - at);
        let groups = n.div_ceil(16);
        for lane in 0..stride {
            let hl = groups.div_ceil(4);
            if p + hl > body_end {
                return None;
            }
            let head = &src[p..p + hl];
            p += hl;
            for g in 0..groups {
                let mode = (head[g / 4] >> ((g % 4) * 2)) & 3;
                let v = &mut d[g * 16..g * 16 + 16];
                match mode {
                    0 => v.fill(0),
                    3 => {
                        if p + 16 > body_end {
                            return None;
                        }
                        v.copy_from_slice(&src[p..p + 16]);
                        p += 16;
                    }
                    _ => {
                        let bits = if mode == 1 { 2usize } else { 4 };
                        let nb = 2 * bits;
                        if p + nb > body_end {
                            return None;
                        }
                        let sentinel = ((1u16 << bits) - 1) as u8;
                        let per = 8 / bits;
                        let packed = &src[p..p + nb];
                        let mut q = p + nb;
                        for (i, x) in v.iter_mut().enumerate() {
                            let b = packed[i / per];
                            let mut y = (b >> (8 - bits * (i % per + 1))) & sentinel;
                            if y == sentinel {
                                if q >= body_end {
                                    return None;
                                }
                                y = src[q];
                                q += 1;
                            }
                            *x = y;
                        }
                        p = q;
                    }
                }
            }
            let mut prev = last[lane];
            for i in 0..n {
                prev = prev.wrapping_add(unzig8(d[i]));
                out[(at + i) * stride + lane] = prev;
            }
            last[lane] = prev;
        }
        at += n;
    }
    (p == body_end || src[p..body_end].iter().all(|&b| b == 0)).then_some(out)
}

// ---------------------------------------------------------------- mode 1: triangles

const INDEX_HEADER: u8 = 0xe1;
/// the code auxiliary table this encoder writes (the stream carries it: the last 16 bytes)
const CODEAUX: [u8; 16] = [0x00, 0x76, 0x87, 0x56, 0x67, 0x78, 0xa9, 0x86, 0x65, 0x89, 0x68, 0x98, 0x01, 0x69, 0x00, 0x00];

fn put_var(out: &mut Vec<u8>, mut v: u32) {
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn get_var(src: &[u8], p: &mut usize, end: usize) -> Option<u32> {
    let mut v = 0u32;
    for k in 0..5 {
        if *p >= end {
            return None;
        }
        let b = src[*p];
        *p += 1;
        v |= ((b & 0x7f) as u32) << (7 * k);
        if b & 0x80 == 0 {
            return Some(v);
        }
    }
    None
}

fn put_index(out: &mut Vec<u8>, v: u32, last: u32) {
    let d = v.wrapping_sub(last) as i32;
    put_var(out, ((d << 1) ^ (d >> 31)) as u32);
}

fn get_index(src: &[u8], p: &mut usize, end: usize, last: u32) -> Option<u32> {
    let z = get_var(src, p, end)?;
    let d = ((z >> 1) as i32) ^ -((z & 1) as i32);
    Some(last.wrapping_add(d as u32))
}

struct Fifo {
    edges: [[u32; 2]; 16],
    eo: usize,
    verts: [u32; 16],
    vo: usize,
}

impl Fifo {
    fn new() -> Fifo {
        Fifo { edges: [[u32::MAX; 2]; 16], eo: 0, verts: [u32::MAX; 16], vo: 0 }
    }
    fn push_edge(&mut self, a: u32, b: u32) {
        self.edges[self.eo & 15] = [a, b];
        self.eo += 1;
    }
    fn push_vert(&mut self, v: u32) {
        self.verts[self.vo & 15] = v;
        self.vo += 1;
    }
    /// the edge (i << 2 | rotation) a triangle shares, newest first
    fn find_edge(&self, a: u32, b: u32, c: u32) -> Option<(usize, usize)> {
        for i in 0..16 {
            let e = self.edges[(self.eo.wrapping_sub(1 + i)) & 15];
            if e == [a, b] {
                return Some((i, 0));
            }
            if e == [b, c] {
                return Some((i, 1));
            }
            if e == [c, a] {
                return Some((i, 2));
            }
        }
        None
    }
    fn find_vert(&self, v: u32) -> Option<usize> {
        (0..16).find(|&i| self.verts[(self.vo.wrapping_sub(1 + i)) & 15] == v)
    }
    fn edge(&self, i: usize) -> [u32; 2] {
        self.edges[(self.eo.wrapping_sub(1 + i)) & 15]
    }
    fn vert(&self, i: usize) -> u32 {
        self.verts[(self.vo.wrapping_sub(1 + i)) & 15]
    }
}

/// triangles (a multiple of 3 indices) -> the stream of mode 1
pub fn encode_triangles(ix: &[u32]) -> Vec<u8> {
    let tris = ix.len() / 3;
    let mut codes = Vec::with_capacity(tris);
    let mut data = Vec::new();
    let mut f = Fifo::new();
    let (mut next, mut last) = (0u32, 0u32);
    for t in 0..tris {
        let (a0, b0, c0) = (ix[3 * t], ix[3 * t + 1], ix[3 * t + 2]);
        match f.find_edge(a0, b0, c0).filter(|e| e.0 < 15) {
            Some((fe, rot)) => {
                let (a, b, c) = match rot {
                    0 => (a0, b0, c0),
                    1 => (b0, c0, a0),
                    _ => (c0, a0, b0),
                };
                let fc = f.find_vert(c);
                let mut fec = match fc {
                    Some(i) if (1..13).contains(&i) => i as u8,
                    _ if c == next => {
                        next += 1;
                        0
                    }
                    _ => 15,
                };
                if fec == 15 {
                    if c.wrapping_add(1) == last {
                        fec = 13;
                        last = c;
                    } else if c == last.wrapping_add(1) {
                        fec = 14;
                        last = c;
                    }
                }
                codes.push(((fe as u8) << 4) | fec);
                if fec == 15 {
                    put_index(&mut data, c, last);
                    last = c;
                }
                if fec == 0 || fec >= 13 {
                    f.push_vert(c);
                }
                f.push_edge(c, b);
                f.push_edge(a, c);
            }
            None => {
                // the vertex that is next first
                let (a, b, c) = if b0 == next {
                    (b0, c0, a0)
                } else if c0 == next {
                    (c0, a0, b0)
                } else {
                    (a0, b0, c0)
                };
                let (fb, fc) = (f.find_vert(b), f.find_vert(c));
                let fea: u8 = if a == next {
                    next += 1;
                    0
                } else {
                    15
                };
                let feb: u8 = match fb {
                    Some(i) if i < 14 => i as u8 + 1,
                    _ if b == next => {
                        next += 1;
                        0
                    }
                    _ => 15,
                };
                let fec: u8 = match fc {
                    Some(i) if i < 14 => i as u8 + 1,
                    _ if c == next => {
                        next += 1;
                        0
                    }
                    _ => 15,
                };
                // (a full byte of 0 after 0xff would reset `next`: b explicit instead)
                if fea == 15 && feb == 0 && fec == 0 {
                    // (all three explicit, `next` as it was)
                    next -= 2;
                    codes.push(0xff);
                    data.push(0xff);
                    for v in [a, b, c] {
                        put_index(&mut data, v, last);
                        last = v;
                    }
                    f.push_vert(a);
                    f.push_vert(b);
                    f.push_vert(c);
                    f.push_edge(b, a);
                    f.push_edge(c, b);
                    f.push_edge(a, c);
                    continue;
                }
                let aux = (feb << 4) | fec;
                let k = CODEAUX[..14].iter().position(|&x| x == aux);
                match k {
                    Some(k) if fea == 0 => codes.push(0xf0 | k as u8),
                    _ => {
                        codes.push(0xf0 | 14 | (fea != 0) as u8);
                        data.push(aux);
                    }
                }
                if fea == 15 {
                    put_index(&mut data, a, last);
                    last = a;
                }
                if feb == 15 {
                    put_index(&mut data, b, last);
                    last = b;
                }
                if fec == 15 {
                    put_index(&mut data, c, last);
                    last = c;
                }
                f.push_vert(a);
                if feb == 0 || feb == 15 {
                    f.push_vert(b);
                }
                if fec == 0 || fec == 15 {
                    f.push_vert(c);
                }
                f.push_edge(b, a);
                f.push_edge(c, b);
                f.push_edge(a, c);
            }
        }
    }
    let mut out = Vec::with_capacity(1 + codes.len() + data.len() + 16);
    out.push(INDEX_HEADER);
    out.extend_from_slice(&codes);
    out.extend_from_slice(&data);
    out.extend_from_slice(&CODEAUX);
    out
}

/// the stream of mode 1 -> `count` indices, each below `vertices` (None: not such a stream)
pub fn decode_triangles(src: &[u8], count: usize, vertices: u32) -> Option<Vec<u32>> {
    if count % 3 != 0 || src.len() < 1 + count / 3 + 16 || src[0] != INDEX_HEADER {
        return None;
    }
    let tris = count / 3;
    let aux_at = src.len() - 16;
    let aux = &src[aux_at..];
    let codes = &src[1..1 + tris];
    let mut p = 1 + tris;
    let end = aux_at;
    let mut out = Vec::with_capacity(count);
    let mut f = Fifo::new();
    let (mut next, mut last) = (0u32, 0u32);
    for &code in codes {
        let (a, b, c);
        if code < 0xf0 {
            let fe = (code >> 4) as usize;
            let e = f.edge(fe);
            (a, b) = (e[0], e[1]);
            let fec = code & 15;
            if fec < 13 {
                if fec == 0 {
                    c = next;
                    next += 1;
                    f.push_vert(c);
                } else {
                    c = f.vert(fec as usize);
                }
            } else {
                c = match fec {
                    13 => last.wrapping_sub(1),
                    14 => last.wrapping_add(1),
                    _ => get_index(src, &mut p, end, last)?,
                };
                last = c;
                f.push_vert(c);
            }
            f.push_edge(c, b);
            f.push_edge(a, c);
        } else {
            let (fea, codeaux) = if code < 0xfe {
                (0u8, aux[(code & 15) as usize])
            } else {
                if p >= end {
                    return None;
                }
                let x = src[p];
                p += 1;
                (if code == 0xfe { 0 } else { 15 }, x)
            };
            if code >= 0xfe && codeaux == 0 {
                next = 0;
            }
            let (feb, fec) = (codeaux >> 4, codeaux & 15);
            let a0 = if fea == 0 {
                next += 1;
                next - 1
            } else {
                0
            };
            let b0 = if feb == 0 {
                next += 1;
                next - 1
            } else if feb < 15 {
                f.vert(feb as usize - 1)
            } else {
                0
            };
            let c0 = if fec == 0 {
                next += 1;
                next - 1
            } else if fec < 15 {
                f.vert(fec as usize - 1)
            } else {
                0
            };
            let mut abc = [a0, b0, c0];
            for (k, fe) in [fea, feb, fec].into_iter().enumerate() {
                if fe == 15 {
                    last = get_index(src, &mut p, end, last)?;
                    abc[k] = last;
                }
            }
            (a, b, c) = (abc[0], abc[1], abc[2]);
            f.push_vert(a);
            if feb == 0 || feb == 15 {
                f.push_vert(b);
            }
            if fec == 0 || fec == 15 {
                f.push_vert(c);
            }
            f.push_edge(b, a);
            f.push_edge(c, b);
            f.push_edge(a, c);
        }
        if a >= vertices || b >= vertices || c >= vertices {
            return None;
        }
        out.extend_from_slice(&[a, b, c]);
    }
    (p == end).then_some(out)
}

// ---------------------------------------------------------------- the octahedral filter

/// a unit normal -> (x, y) in K-bit signed numbers (K = bits), "one" = 2^(K-1) - 1
pub fn oct_encode(n: [f32; 3], bits: u32) -> (i32, i32, i32) {
    let one = (1i32 << (bits - 1)) - 1;
    let l = n[0].abs() + n[1].abs() + n[2].abs();
    let (mut x, mut y, z) = if l > 0.0 { (n[0] / l, n[1] / l, n[2] / l) } else { (0.0, 0.0, 1.0) };
    if z < 0.0 {
        let (ox, oy) = (x, y);
        x = (1.0 - oy.abs()) * if ox >= 0.0 { 1.0 } else { -1.0 };
        y = (1.0 - ox.abs()) * if oy >= 0.0 { 1.0 } else { -1.0 };
    }
    let q = |v: f32| roundf(v * one as f32) as i32;
    // the best of the four neighbouring cells (the rounding of each axis alone is not the nearest direction)
    let (bx, by) = (q(x), q(y));
    let mut best = (bx, by, -2.0f32);
    for dx in [0, 1, -1] {
        for dy in [0, 1, -1] {
            let (cx, cy) = (bx + dx, by + dy);
            if cx.abs() > one || cy.abs() > one {
                continue;
            }
            let d = oct_decode(cx, cy, one);
            let dot = d[0] * n[0] + d[1] * n[1] + d[2] * n[2];
            if dot > best.2 {
                best = (cx, cy, dot);
            }
        }
    }
    (best.0, best.1, one)
}

/// the filter's decoding
pub fn oct_decode(qx: i32, qy: i32, one: i32) -> [f32; 3] {
    let (mut x, mut y) = (qx as f32, qy as f32);
    let z = one as f32 - x.abs() - y.abs();
    let t = (-z).max(0.0);
    x -= if x >= 0.0 { t } else { -t };
    y -= if y >= 0.0 { t } else { -t };
    let l = sqrtf(x * x + y * y + z * z);
    if l > 0.0 { [x / l, y / l, z / l] } else { [0.0, 0.0, 1.0] }
}

// ---------------------------------------------------------------- orders

/// the triangles reordered for a vertex cache of 32 (Forsyth, "Linear-Speed Vertex Cache Optimisation", 2006)
pub fn optimize_cache(ix: &[u32], vertices: usize) -> Vec<u32> {
    const CACHE: usize = 32;
    let tris = ix.len() / 3;
    if tris == 0 {
        return Vec::new();
    }
    // the triangles of each vertex
    let mut start = vec![0u32; vertices + 1];
    for &v in ix {
        start[v as usize + 1] += 1;
    }
    for i in 0..vertices {
        start[i + 1] += start[i];
    }
    let mut fill = start.clone();
    let mut adj = vec![0u32; ix.len()];
    for (t, tri) in ix.chunks_exact(3).enumerate() {
        for &v in tri {
            adj[fill[v as usize] as usize] = t as u32;
            fill[v as usize] += 1;
        }
    }
    let mut live: Vec<u32> = (0..vertices).map(|v| start[v + 1] - start[v]).collect();
    let mut cache_pos = vec![-1i32; vertices];
    let score = |pos: i32, live: u32| -> f32 {
        if live == 0 {
            return -1.0;
        }
        let mut s = 0.0f32;
        if pos >= 0 {
            s = if pos < 3 { 0.75 } else { libm_pow(1.0 - (pos - 3) as f32 / (CACHE - 3) as f32, 1.5) };
        }
        s + 2.0 / libm_sqrt(live as f32)
    };
    let mut vs: Vec<f32> = (0..vertices).map(|v| score(-1, live[v])).collect();
    let mut ts: Vec<f32> = ix.chunks_exact(3).map(|t| vs[t[0] as usize] + vs[t[1] as usize] + vs[t[2] as usize]).collect();
    let mut done = vec![false; tris];
    let mut cache: Vec<u32> = Vec::with_capacity(CACHE + 3);
    let mut out = Vec::with_capacity(ix.len());
    let mut scan = 0usize;
    let mut best: Option<usize> = None;
    for _ in 0..tris {
        let t = match best {
            Some(t) => t,
            None => {
                while done[scan] {
                    scan += 1;
                }
                // the best of the next few not yet emitted
                let mut b = scan;
                for k in scan..(scan + 64).min(tris) {
                    if !done[k] && ts[k] > ts[b] {
                        b = k;
                    }
                }
                b
            }
        };
        done[t] = true;
        let tri = [ix[3 * t], ix[3 * t + 1], ix[3 * t + 2]];
        out.extend_from_slice(&tri);
        for &v in &tri {
            live[v as usize] -= 1;
            if let Some(k) = cache.iter().position(|&c| c == v) {
                cache.remove(k);
            }
            cache.insert(0, v);
        }
        let dropped: Vec<u32> = if cache.len() > CACHE { cache.split_off(CACHE) } else { Vec::new() };
        for &v in &dropped {
            cache_pos[v as usize] = -1;
        }
        for (k, &v) in cache.iter().enumerate() {
            cache_pos[v as usize] = k as i32;
        }
        // new scores of the vertices touched and their triangles; the best among those
        best = None;
        let mut bs = -1.0f32;
        for &v in cache.iter().chain(dropped.iter()) {
            vs[v as usize] = score(cache_pos[v as usize], live[v as usize]);
        }
        for &v in cache.iter().chain(dropped.iter()) {
            for &tt in &adj[start[v as usize] as usize..start[v as usize + 1] as usize] {
                let tt = tt as usize;
                if done[tt] {
                    continue;
                }
                let s = vs[ix[3 * tt] as usize] + vs[ix[3 * tt + 1] as usize] + vs[ix[3 * tt + 2] as usize];
                ts[tt] = s;
                if s > bs {
                    bs = s;
                    best = Some(tt);
                }
            }
        }
    }
    out
}

fn libm_sqrt(x: f32) -> f32 {
    sqrtf(x)
}

fn libm_pow(x: f32, e: f32) -> f32 {
    // (x >= 0; without std: x^1.5 = x sqrt(x))
    if e == 1.5 { x * sqrtf(x) } else { x }
}

/// the square root (no_std: through geom's)
pub fn sqrtf(x: f32) -> f32 {
    geom::math::sqrt(x as f64) as f32
}

/// to the nearest whole number, halves away from zero
pub fn roundf(x: f32) -> f32 {
    if x >= 0.0 { geom::math::floor(x as f64 + 0.5) as f32 } else { -(geom::math::floor(-x as f64 + 0.5) as f32) }
}

/// log10 for the measurements' decibels (no_std): the exponent and a series of the mantissa
pub fn log10(x: f64) -> f64 {
    if x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let b = x.to_bits();
    let e = ((b >> 52) & 0x7ff) as i64 - 1023;
    let m = f64::from_bits((b & ((1u64 << 52) - 1)) | (1023u64 << 52));
    // ln(m), m in [1, 2): 2 atanh((m - 1) / (m + 1))
    let t = (m - 1.0) / (m + 1.0);
    let (t2, mut term, mut sum) = (t * t, t, 0.0);
    for k in 0..30 {
        sum += term / (2 * k + 1) as f64;
        term *= t2;
    }
    (2.0 * sum + e as f64 * core::f64::consts::LN_2) / core::f64::consts::LN_10
}

/// vertices renumbered in the order the triangles first use them -> (the new indices, old index of each new vertex)
pub fn optimize_fetch(ix: &[u32], vertices: usize) -> (Vec<u32>, Vec<u32>) {
    let mut map = vec![u32::MAX; vertices];
    let mut order = Vec::with_capacity(vertices);
    let mut out = Vec::with_capacity(ix.len());
    for &v in ix {
        let m = &mut map[v as usize];
        if *m == u32::MAX {
            *m = order.len() as u32;
            order.push(v);
        }
        out.push(*m);
    }
    (out, order)
}

/// triangles turned so that each begins with its smallest index (the codec keeps the winding, not the first vertex)
pub fn gedreht(ix: &[u32]) -> Vec<u32> {
    ix.chunks_exact(3)
        .flat_map(|t| [[t[0], t[1], t[2]], [t[1], t[2], t[0]], [t[2], t[0], t[1]]].into_iter().min().unwrap_or([0; 3]))
        .collect()
}

/// the codecs back and forth on a small strip and a random soup -> what failed (empty: all well)
pub fn selftest() -> Vec<&'static str> {
    let mut bad = Vec::new();
    // a grid of 20 x 20 quads
    let mut ix = Vec::new();
    for y in 0..20u32 {
        for x in 0..20u32 {
            let a = y * 21 + x;
            ix.extend_from_slice(&[a, a + 1, a + 21, a + 1, a + 22, a + 21]);
        }
    }
    let o = optimize_cache(&ix, 441);
    let (o, _) = optimize_fetch(&o, 441);
    let e = encode_triangles(&o);
    if decode_triangles(&e, o.len(), 441).map(|d| gedreht(&d)) != Some(gedreht(&o)) {
        bad.push("triangles: grid");
    }
    let mut s = 12345u32;
    let mut rnd = || {
        s = s.wrapping_mul(1664525).wrapping_add(1013904223);
        s >> 8
    };
    let soup: Vec<u32> = (0..3000).map(|_| rnd() % 700).collect();
    let e = encode_triangles(&soup);
    if decode_triangles(&e, soup.len(), 700).map(|d| gedreht(&d)) != Some(gedreht(&soup)) {
        bad.push("triangles: soup");
    }
    for stride in [4usize, 8, 12, 16] {
        let n = 1000;
        let data: Vec<u8> = (0..n * stride).map(|i| if i % 3 == 0 { (rnd() & 255) as u8 } else { (i / stride) as u8 }).collect();
        let e = encode_vertices(&data, n, stride);
        if decode_vertices(&e, n, stride).as_deref() != Some(&data[..]) {
            bad.push("vertices");
        }
    }
    bad
}
