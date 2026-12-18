// platte_tex -- (L1 performance research, 2026-12-18) modeltool --platte tex / uni: the textures of the baked worlds measured, and the
// prototypes of other formats (docs/ENGINE_LEISTUNG.md "Auf der Platte")
//
//   modeltool --platte tex LISTE [--z19] [--einzeln]
//        LISTE: lines "ROLLE<TAB>PFAD" (farbe, normal, orm; KTX2 files of BC7): per file a line: its bytes, Zstandard over its levels (KTX2
//        supercompression scheme 2) at level 3 (and 19) and LZ4, the times to unpack (--einzeln: one file at a time, else four), how flat
//        it is per channel, how much its largest level adds to the next (PSNR of the largest against the next drawn up bilinearly), and by
//        its role: a colour in BC1 (PSNR against the BC7), a normal map in BC5 (the angle against the BC7's), the channels of roughness,
//        metal and occlusion that vary
//   modeltool --platte uni PNG.. [--bild DIR]
//        original pictures (PNG, a square of a multiple of 4) through the formats a phone or a browser could take: BC7 and BC1 as today's
//        desktop, ETC1S blocks (one base colour of 5:5:5 and one intensity table per 4 x 4 block, the block format of Basis Universal's
//        ETC1S, without its codebooks), the ETC1S blocks transcoded by tables to BC7 mode 5, BC1 and ASTC 4 x 4, ASTC 4 x 4 encoded
//        directly (one partition, RGB endpoints of 8 bits, weights of 3 bits) and from the BC7 (what a phone would do with today's files);
//        PSNR, sizes, milliseconds; --bild: a strip of the same corner in each (uni_*.png)
//
// The ASTC blocks written here are read by a decoder of the same subset written here (no other decoder was at hand): the subset follows
// the specification (block mode, CEM 8, ISE of plain bits, the weights from the top of the block, blue contraction), but no GPU or
// reference decoder has checked these bits.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use crate::geodatei::{arg, write_whole};
use crate::out;
use crate::platte::now;
use crate::platte_codec::{log10, sqrtf};
use crate::umgebung::auf_allen_kernen;

// ---------------------------------------------------------------- helpers

fn surface(rgba: &[u8], n: u32) -> gfx::Surface {
    let mut sf = gfx::Surface::new(n as i32, n as i32, gfx::FMT_ARGB);
    let stride = sf.stride as usize;
    for y in 0..n as usize {
        for x in 0..n as usize {
            let s = &rgba[(y * n as usize + x) * 4..];
            sf.px[y * stride + x * 4..y * stride + x * 4 + 4].copy_from_slice(&[s[2], s[1], s[0], s[3]]);
        }
    }
    sf
}

fn bc_enc(rgba: &[u8], n: u32, fmt: u32, q: u32) -> Option<Vec<u8>> {
    img_dds::bc_encode(&surface(rgba, n), fmt, q).ok()
}

fn bc_dec(b: &[u8], n: u32, fmt: u32) -> Option<Vec<u8>> {
    let mut px = vec![0u8; n as usize * n as usize * 4];
    if img_dds::decode_to(b, fmt, &mut px, n as usize * 4, n, n, None) != 0 {
        return None;
    }
    for p in px.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    Some(px)
}

/// mean squared error over the channels `ch` (0 r, 1 g, 2 b, 3 a)
fn mse(a: &[u8], b: &[u8], ch: &[usize]) -> f64 {
    let mut s = 0u64;
    for (p, q) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
        for &c in ch {
            let d = p[c] as i64 - q[c] as i64;
            s += (d * d) as u64;
        }
    }
    s as f64 / (a.len() / 4 * ch.len()).max(1) as f64
}

fn psnr(m: f64) -> f64 {
    if m <= 0.0 { 99.0 } else { 10.0 * log10(255.0 * 255.0 / m) }
}

/// normals of rgb texels: the mean and the 99th percentile of the angles (degrees); `xy`: b is rebuilt from r and g
fn winkel(a: &[u8], b: &[u8], xy: bool) -> (f64, f64) {
    let n = |p: &[u8], rebuild: bool| -> [f32; 3] {
        let x = p[0] as f32 / 127.5 - 1.0;
        let y = p[1] as f32 / 127.5 - 1.0;
        let z = if rebuild { sqrtf((1.0 - x * x - y * y).max(0.0)) } else { p[2] as f32 / 127.5 - 1.0 };
        let l = sqrtf(x * x + y * y + z * z).max(1e-6);
        [x / l, y / l, z / l]
    };
    let mut v: Vec<f32> = a
        .chunks_exact(4)
        .zip(b.chunks_exact(4))
        .map(|(p, q)| {
            let (u, w) = (n(p, false), n(q, xy));
            let c = (u[0] * w[0] + u[1] * w[1] + u[2] * w[2]).clamp(-1.0, 1.0);
            // (small angles: sqrt(2 (1 - c)) radians)
            sqrtf(2.0 * (1.0 - c)) * 57.29578
        })
        .collect();
    let mean = v.iter().map(|&x| x as f64).sum::<f64>() / v.len().max(1) as f64;
    v.sort_by(|x, y| x.partial_cmp(y).unwrap_or(core::cmp::Ordering::Equal));
    (mean, v.get(v.len() * 99 / 100).copied().unwrap_or(0.0) as f64)
}

/// a level drawn up to twice its size, bilinear (texel centres)
fn hoch(p: &[u8], n: usize) -> Vec<u8> {
    let m = 2 * n;
    let mut o = vec![0u8; m * m * 4];
    for y in 0..m {
        for x in 0..m {
            let fx = ((x as f32 + 0.5) / 2.0 - 0.5).clamp(0.0, (n - 1) as f32);
            let fy = ((y as f32 + 0.5) / 2.0 - 0.5).clamp(0.0, (n - 1) as f32);
            let (x0, y0) = (fx as usize, fy as usize);
            let (x1, y1) = ((x0 + 1).min(n - 1), (y0 + 1).min(n - 1));
            let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
            for c in 0..4 {
                let g = |xx: usize, yy: usize| p[(yy * n + xx) * 4 + c] as f32;
                let v = g(x0, y0) * (1.0 - tx) * (1.0 - ty) + g(x1, y0) * tx * (1.0 - ty) + g(x0, y1) * (1.0 - tx) * ty + g(x1, y1) * tx * ty;
                o[(y * m + x) * 4 + c] = (v + 0.5) as u8;
            }
        }
    }
    o
}

// ---------------------------------------------------------------- tex: today's files

fn tex_eine(rolle: &str, pfad: &str, z19: bool) -> Result<String, String> {
    let b = plat::read_file(pfad).ok_or_else(|| format!("kann {pfad} nicht lesen"))?;
    let k = render3d::ktx2::Ktx2::read(&b).map_err(|e| format!("{pfad}: {e}"))?;
    if k.format != render3d::TexelFormat::Bc7 {
        return Err(format!("{pfad}: kein BC7"));
    }
    let alle: Vec<u8> = k.levels.iter().flatten().copied().collect();
    let z3 = compress::Codec::Zstd.pack(&alle, 3);
    let t0 = now();
    let back = compress::Codec::Zstd.unpack(&z3, alle.len());
    let t_unz = now() - t0;
    if back.as_deref() != Some(&alle[..]) {
        return Err(format!("{pfad}: Zstandard kommt nicht zurück"));
    }
    let z19n = if z19 { compress::Codec::Zstd.pack(&alle, 19).len() } else { 0 };
    // (LZ4 for comparison: larger, how much faster to unpack)
    let l4 = compress::Codec::Lz4.pack(&alle, 0);
    let t0 = now();
    let back = compress::Codec::Lz4.unpack(&l4, alle.len());
    let t_unl4 = now() - t0;
    if back.as_deref() != Some(&alle[..]) {
        return Err(format!("{pfad}: LZ4 kommt nicht zurück"));
    }
    let n = k.size;
    let t0 = now();
    let top = render3d::bc7_to_rgba(&k.levels[0], n).ok_or("BC7?")?;
    let t_bc7dec = now() - t0;
    let next = render3d::bc7_to_rgba(&k.levels[1], n / 2).ok_or("BC7?")?;
    let up = hoch(&next, n as usize / 2);
    let detail = psnr(mse(&top, &up, &[0, 1, 2]));
    // per channel: range and standard deviation
    let mut lo = [255u8; 4];
    let mut hi = [0u8; 4];
    let mut sum = [0f64; 4];
    let mut sq = [0f64; 4];
    for p in top.chunks_exact(4) {
        for c in 0..4 {
            lo[c] = lo[c].min(p[c]);
            hi[c] = hi[c].max(p[c]);
            sum[c] += p[c] as f64;
            sq[c] += (p[c] as f64) * (p[c] as f64);
        }
    }
    let cnt = (top.len() / 4) as f64;
    let sd: Vec<f64> = (0..4).map(|c| geom::math::sqrt((sq[c] / cnt - (sum[c] / cnt) * (sum[c] / cnt)).max(0.0))).collect();
    let alpha = if lo[3] == 255 {
        "voll"
    } else if top.chunks_exact(4).all(|p| p[3] == 0 || p[3] == 255) {
        "binaer"
    } else {
        "weich"
    };
    // by role
    let bc1_psnr = || -> Result<f64, String> {
        let e = bc_enc(&top, n, img_dds::BCF_BC1, img_dds::BCQ_NORMAL).ok_or("BC1?")?;
        let d = bc_dec(&e, n, img_dds::BCF_BC1).ok_or("BC1?")?;
        Ok(psnr(mse(&top, &d, &[0, 1, 2])))
    };
    let (q_bc1, q_bc5m, q_bc5p) = match rolle {
        "normal" => {
            let e = bc_enc(&top, n, img_dds::BCF_BC5, img_dds::BCQ_NORMAL).ok_or("BC5?")?;
            let d = bc_dec(&e, n, img_dds::BCF_BC5).ok_or("BC5?")?;
            let (m, p) = winkel(&top, &d, true);
            // and BC1 for comparison: its mean angle
            let e = bc_enc(&top, n, img_dds::BCF_BC1, img_dds::BCQ_NORMAL).ok_or("BC1?")?;
            let d = bc_dec(&e, n, img_dds::BCF_BC1).ok_or("BC1?")?;
            (winkel(&top, &d, false).0, m, p)
        }
        _ => (bc1_psnr()?, 0.0, 0.0),
    };
    Ok(format!(
        "{rolle}\t{pfad}\t{n}\t{}\t{}\t{z19n}\t{}\t{:.2}\t{:.2}\t{:.2}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{alpha}\t{detail:.2}\t{q_bc1:.2}\t{q_bc5m:.3}\t{q_bc5p:.3}\n",
        b.len(),
        z3.len(),
        l4.len(),
        t_unz as f64 / 1e3,
        t_unl4 as f64 / 1e3,
        t_bc7dec as f64 / 1e3,
        lo[0],
        hi[0],
        lo[1],
        hi[1],
        lo[2],
        hi[2],
        lo[3],
        hi[3],
        sd[0],
        sd[1],
        sd[2],
        sd[3]
    ))
}

pub fn tex(rest: &[&str], args: &[String]) -> Result<(), String> {
    let liste = rest.first().ok_or("--platte tex LISTE")?;
    let text = plat::read_file(liste).ok_or_else(|| format!("kann {liste} nicht lesen"))?;
    let text = String::from_utf8_lossy(&text).into_owned();
    let dateien: Vec<(String, String)> = text.lines().filter_map(|z| z.split_once('\t')).map(|(a, b)| (String::from(a), String::from(b))).collect();
    let z19 = args.iter().any(|a| a == "--z19");
    // --einzeln: one file after the other (clean times for unpacking; else four at once)
    let zugleich = if args.iter().any(|a| a == "--einzeln") { 1 } else { 4 };
    out("rolle\tpfad\tgroesse\tbytes\tzstd3\tzstd19\tlz4\tunzstd_ms\tunlz4_ms\tbc7dec_ms\tr_lo\tr_hi\tg_lo\tg_hi\tb_lo\tb_hi\ta_lo\ta_hi\tr_sd\tg_sd\tb_sd\ta_sd\talpha\tdetail_db\tbc1\tbc5_mittel\tbc5_p99\n");
    let d = Arc::new(dateien);
    let n = d.len();
    let d2 = d.clone();
    // (img_dds encodes on all cores itself: four files at once is enough)
    let mut k = 0;
    while k < n {
        let m = (n - k).min(zugleich);
        let base = k;
        let dd = d2.clone();
        let zeilen = auf_allen_kernen(m, move |i| tex_eine(&dd[base + i].0, &dd[base + i].1, z19));
        for z in zeilen {
            match z {
                Ok(s) => out(&s),
                Err(e) => out(&format!("# {e}\n")),
            }
        }
        k += m;
    }
    Ok(())
}

// ---------------------------------------------------------------- ETC1S blocks

/// ETC1's intensity tables (the small and the large modifier)
const TABLES: [[i32; 2]; 8] = [[2, 8], [5, 17], [9, 29], [13, 42], [18, 60], [24, 80], [33, 106], [47, 183]];

fn modifier(t: usize, s: usize) -> i32 {
    let [b, a] = TABLES[t];
    [-a, -b, b, a][s]
}

fn expand5(c: u32) -> i32 {
    ((c << 3) | (c >> 2)) as i32
}

/// an ETC1S block: base colour 5:5:5, table, selector per texel (0 = -a .. 3 = +a), texels in rows
#[derive(Clone, Copy, Default)]
pub struct Etc1s {
    pub c: [u8; 3],
    pub t: u8,
    pub sel: u32,
}

impl Etc1s {
    fn palette(&self) -> [[u8; 3]; 4] {
        core::array::from_fn(|s| core::array::from_fn(|ch| (expand5(self.c[ch] as u32) + modifier(self.t as usize, s)).clamp(0, 255) as u8))
    }
    fn texel(&self, i: usize) -> usize {
        ((self.sel >> (2 * i)) & 3) as usize
    }
}

fn block_px(rgba: &[u8], n: usize, bx: usize, by: usize) -> [[u8; 4]; 16] {
    core::array::from_fn(|i| {
        let (x, y) = (bx * 4 + i % 4, by * 4 + i / 4);
        let o = (y * n + x) * 4;
        [rgba[o], rgba[o + 1], rgba[o + 2], rgba[o + 3]]
    })
}

fn etc1s_try(px: &[[u8; 4]; 16], c: [u8; 3], t: usize) -> (u32, u32) {
    let e = Etc1s { c, t: t as u8, sel: 0 };
    let pal = e.palette();
    let (mut err, mut sel) = (0u32, 0u32);
    for (i, p) in px.iter().enumerate() {
        let (mut be, mut bs) = (u32::MAX, 0);
        for (s, q) in pal.iter().enumerate() {
            let d: u32 = (0..3).map(|ch| { let x = p[ch] as i32 - q[ch] as i32; (x * x) as u32 }).sum();
            if d < be {
                be = d;
                bs = s;
            }
        }
        err += be;
        sel |= (bs as u32) << (2 * i);
    }
    (err, sel)
}

fn etc1s_block(px: &[[u8; 4]; 16]) -> Etc1s {
    let mean: [i32; 3] = core::array::from_fn(|ch| (px.iter().map(|p| p[ch] as i32).sum::<i32>() + 8) / 16);
    let q5 = |v: i32| ((v.clamp(0, 255) * 31 + 127) / 255) as u8;
    let mut best = (u32::MAX, Etc1s::default());
    for t in 0..8 {
        let base = [q5(mean[0]), q5(mean[1]), q5(mean[2])];
        let mut cands: Vec<[u8; 3]> = Vec::new();
        for d in -1i32..=1 {
            cands.push(core::array::from_fn(|ch| (base[ch] as i32 + d).clamp(0, 31) as u8));
        }
        for c in cands {
            let (mut err, mut sel) = etc1s_try(px, c, t);
            let mut cc = c;
            // refine: the base that fits these selectors, again
            for _ in 0..2 {
                let opt: [u8; 3] = core::array::from_fn(|ch| {
                    let s: i32 = px.iter().enumerate().map(|(i, p)| p[ch] as i32 - modifier(t, ((sel >> (2 * i)) & 3) as usize)).sum();
                    q5((s + 8) / 16)
                });
                if opt == cc {
                    break;
                }
                let (e2, s2) = etc1s_try(px, opt, t);
                if e2 < err {
                    (err, sel, cc) = (e2, s2, opt);
                } else {
                    break;
                }
            }
            if err < best.0 {
                best = (err, Etc1s { c: cc, t: t as u8, sel });
            }
        }
    }
    best.1
}

fn etc1s_encode(rgba: &[u8], n: usize) -> Vec<Etc1s> {
    let bn = n / 4;
    let rows = auf_allen_kernen(bn, {
        let rgba: Arc<Vec<u8>> = Arc::new(rgba.to_vec());
        move |by| (0..bn).map(|bx| etc1s_block(&block_px(&rgba, n, bx, by))).collect::<Vec<_>>()
    });
    rows.into_iter().flatten().collect()
}

fn etc1s_decode(b: &[Etc1s], n: usize) -> Vec<u8> {
    let bn = n / 4;
    let mut o = vec![255u8; n * n * 4];
    for (k, e) in b.iter().enumerate() {
        let pal = e.palette();
        let (bx, by) = (k % bn, k / bn);
        for i in 0..16 {
            let (x, y) = (bx * 4 + i % 4, by * 4 + i / 4);
            o[(y * n + x) * 4..(y * n + x) * 4 + 3].copy_from_slice(&pal[e.texel(i)]);
        }
    }
    o
}

/// the blocks as the store would keep them before a codebook: base colours and tables as one plane, the selectors as another
fn etc1s_bytes(b: &[Etc1s]) -> Vec<u8> {
    let mut o = Vec::with_capacity(b.len() * 7);
    for e in b {
        let v = e.c[0] as u32 | (e.c[1] as u32) << 5 | (e.c[2] as u32) << 10 | (e.t as u32) << 15;
        o.extend_from_slice(&v.to_le_bytes()[..3]);
    }
    for e in b {
        o.extend_from_slice(&e.sel.to_le_bytes());
    }
    o
}

// ---------------------------------------------------------------- transcoding tables (per channel: base, table, selectors used)

/// endpoints (lo, hi) of `bits` per channel for weights `w` (of 64) per selector: the least error over the selectors in `used`
struct Tafel {
    lohi: Vec<(u8, u8)>,
}

impl Tafel {
    fn index(base5: usize, t: usize, used: usize) -> usize {
        (base5 * 8 + t) * 16 + used
    }

    /// expand: an endpoint's value of `bits` -> 8 bits
    fn new(bits: u32, w: &dyn Fn(usize) -> [u32; 4], expand: &dyn Fn(u32) -> i32, interp: &dyn Fn(i32, i32, u32) -> i32) -> Tafel {
        let mut lohi = vec![(0u8, 0u8); 32 * 8 * 16];
        let top = (1u32 << bits) - 1;
        for base5 in 0..32 {
            for t in 0..8 {
                let pal: [i32; 4] = core::array::from_fn(|s| (expand5(base5 as u32) + modifier(t, s)).clamp(0, 255));
                let ws = w(t);
                for used in 1..16usize {
                    let mut best = (i64::MAX, 0u32, 0u32);
                    // around the palette's ends
                    let want_lo = pal.iter().enumerate().filter(|(s, _)| used >> s & 1 != 0).map(|x| *x.1).min().unwrap_or(0);
                    let want_hi = pal.iter().enumerate().filter(|(s, _)| used >> s & 1 != 0).map(|x| *x.1).max().unwrap_or(0);
                    let to = |v: i32| ((v * top as i32 + 127) / 255) as i64;
                    let (l0, h0) = (to(want_lo), to(want_hi));
                    for lo in (l0 - 6).max(0)..=(l0 + 6).min(top as i64) {
                        for hi in (h0 - 6).max(0)..=(h0 + 6).min(top as i64) {
                            let (el, eh) = (expand(lo as u32), expand(hi as u32));
                            let mut err = 0i64;
                            for s in 0..4 {
                                if used >> s & 1 != 0 {
                                    let d = (interp(el, eh, ws[s]) - pal[s]) as i64;
                                    err += d * d;
                                }
                            }
                            if err < best.0 {
                                best = (err, lo as u32, hi as u32);
                            }
                        }
                    }
                    lohi[Tafel::index(base5, t, used)] = (best.1 as u8, best.2 as u8);
                }
            }
        }
        Tafel { lohi }
    }

    fn get(&self, base5: u8, t: u8, used: usize) -> (u8, u8) {
        self.lohi[Tafel::index(base5 as usize, t as usize, used.max(1))]
    }
}

fn used(e: &Etc1s) -> usize {
    (0..16).fold(0, |m, i| m | 1 << e.texel(i))
}

/// BC7 mode 5: 6 bits mode, 2 rotation, R0 R1 G0 G1 B0 B1 of 7 bits, A0 A1 of 8, colour indices 2 bits (the first 1), alpha the same
fn bc7_mode5(lo: [u8; 3], hi: [u8; 3], idx: [u8; 16]) -> [u8; 16] {
    let (mut lo, mut hi, mut idx) = (lo, hi, idx);
    if idx[0] >= 2 {
        core::mem::swap(&mut lo, &mut hi);
        for i in idx.iter_mut() {
            *i = 3 - *i;
        }
    }
    let mut bits: u128 = 1 << 5;
    let mut at = 8;
    let mut put = |v: u128, n: u32, at: &mut u32| {
        bits |= v << *at;
        *at += n;
    };
    for ch in 0..3 {
        put(lo[ch] as u128, 7, &mut at);
        put(hi[ch] as u128, 7, &mut at);
    }
    put(255, 8, &mut at);
    put(255, 8, &mut at);
    for (i, &x) in idx.iter().enumerate() {
        put(x as u128, if i == 0 { 1 } else { 2 }, &mut at);
    }
    // alpha indices: all 0 (31 bits)
    bits.to_le_bytes()
}

/// BC1 in four colours: c0 > c1 (565); codes 0 c0, 1 c1, 2 2/3 c0 + 1/3 c1, 3 1/3 c0 + 2/3 c1
fn bc1_block(lo: [u8; 3], hi: [u8; 3], wi: [u8; 16]) -> [u8; 8] {
    let pack = |c: [u8; 3]| (c[0] as u16) << 11 | (c[1] as u16) << 5 | c[2] as u16;
    let (l, h) = (pack(lo), pack(hi));
    // weight index 0 (lo) .. 3 (hi)
    let (c0, c1, map) = if h > l { (h, l, [1u32, 3, 2, 0]) } else if h < l { (l, h, [0, 2, 3, 1]) } else { (h, l, [0, 0, 0, 0]) };
    let mut ix = 0u32;
    for (i, &w) in wi.iter().enumerate() {
        ix |= map[w as usize] << (2 * i);
    }
    let mut o = [0u8; 8];
    o[0..2].copy_from_slice(&c0.to_le_bytes());
    o[2..4].copy_from_slice(&c1.to_le_bytes());
    o[4..8].copy_from_slice(&ix.to_le_bytes());
    o
}

/// ASTC 4 x 4, one partition, CEM 8 (RGB direct), endpoints of 8 bits, weights of 3 bits (QUANT_8)
const ASTC_MODE_W3: u32 = 0x053;
const ASTC_W8: [u32; 8] = [0, 9, 18, 27, 37, 46, 55, 64];

fn astc_block(lo: [u8; 3], hi: [u8; 3], w: [u8; 16]) -> [u8; 16] {
    let (mut lo, mut hi, mut w) = (lo, hi, w);
    // (v1 + v3 + v5 >= v0 + v2 + v4, else the decoder contracts blue)
    let s0: u32 = lo.iter().map(|&x| x as u32).sum();
    let s1: u32 = hi.iter().map(|&x| x as u32).sum();
    if s1 < s0 {
        core::mem::swap(&mut lo, &mut hi);
        for x in w.iter_mut() {
            *x = 7 - *x;
        }
    }
    let mut bits: u128 = ASTC_MODE_W3 as u128;
    // partitions - 1 = 0 (bits 11, 12); CEM 8 at 13..17
    bits |= 8u128 << 13;
    let mut at = 17;
    for ch in 0..3 {
        bits |= (lo[ch] as u128) << at;
        bits |= (hi[ch] as u128) << (at + 8);
        at += 16;
    }
    // weights from the top, each bit mirrored
    for (i, &x) in w.iter().enumerate() {
        for j in 0..3 {
            if x >> j & 1 != 0 {
                bits |= 1u128 << (127 - (3 * i + j));
            }
        }
    }
    bits.to_le_bytes()
}

/// the subset's decoder: a block -> 16 texels (None: not this subset)
fn astc_decode_block(b: &[u8; 16]) -> Option<[[u8; 3]; 16]> {
    let bits = u128::from_le_bytes(*b);
    if (bits & 0x7ff) as u32 != ASTC_MODE_W3 || (bits >> 11) & 3 != 0 || (bits >> 13) & 15 != 8 {
        return None;
    }
    let v: [u32; 6] = core::array::from_fn(|k| ((bits >> (17 + 8 * k)) & 255) as u32);
    let (r0, r1, g0, g1, b0, b1) = (v[0], v[1], v[2], v[3], v[4], v[5]);
    let (e0, e1) = if r1 + g1 + b1 >= r0 + g0 + b0 {
        ([r0, g0, b0], [r1, g1, b1])
    } else {
        ([(r1 + b1) >> 1, (g1 + b1) >> 1, b1], [(r0 + b0) >> 1, (g0 + b0) >> 1, b0])
    };
    Some(core::array::from_fn(|i| {
        let mut x = 0usize;
        for j in 0..3 {
            if (bits >> (127 - (3 * i + j))) & 1 != 0 {
                x |= 1 << j;
            }
        }
        let w = ASTC_W8[x];
        core::array::from_fn(|c| {
            let (a, bb) = ((e0[c] << 8) | e0[c], (e1[c] << 8) | e1[c]);
            (((a * (64 - w) + bb * w + 32) >> 6) >> 8) as u8
        })
    }))
}

/// an ASTC block of the subset -> BC7 mode 6 (one subset, endpoints of 7 bits and a p-bit, indices of 4 bits): the endpoints to the
/// nearest odd value (p-bit 1: alpha 255), the eight weights onto the sixteen (0 9 18 27 37 46 55 64 -> 0 9 17 26 38 47 55 64)
fn astc_to_bc7(b: &[u8; 16]) -> Option<[u8; 16]> {
    let bits = u128::from_le_bytes(*b);
    if (bits & 0x7ff) as u32 != ASTC_MODE_W3 || (bits >> 11) & 3 != 0 || (bits >> 13) & 15 != 8 {
        return None;
    }
    let v: [u32; 6] = core::array::from_fn(|k| ((bits >> (17 + 8 * k)) & 255) as u32);
    let (r0, r1, g0, g1, b0, b1) = (v[0], v[1], v[2], v[3], v[4], v[5]);
    let (mut e0, mut e1) = if r1 + g1 + b1 >= r0 + g0 + b0 {
        ([r0, g0, b0], [r1, g1, b1])
    } else {
        ([(r1 + b1) >> 1, (g1 + b1) >> 1, b1], [(r0 + b0) >> 1, (g0 + b0) >> 1, b0])
    };
    const MAP: [u32; 8] = [0, 2, 4, 6, 9, 11, 13, 15];
    let mut idx: [u32; 16] = core::array::from_fn(|i| {
        let mut x = 0usize;
        for j in 0..3 {
            if (bits >> (127 - (3 * i + j))) & 1 != 0 {
                x |= 1 << j;
            }
        }
        MAP[x]
    });
    if idx[0] >= 8 {
        core::mem::swap(&mut e0, &mut e1);
        for i in idx.iter_mut() {
            *i = 15 - *i;
        }
    }
    // (c << 1) | 1, the odd value nearest v
    let seven = |v: u32| (v / 2).min(127);
    let mut o: u128 = 1 << 6;
    let mut at = 7;
    for c in 0..3 {
        o |= (seven(e0[c]) as u128) << at;
        o |= (seven(e1[c]) as u128) << (at + 7);
        at += 14;
    }
    o |= 127u128 << at;
    o |= 127u128 << (at + 7);
    at += 14;
    o |= 1u128 << at;
    o |= 1u128 << (at + 1);
    at += 2;
    for (i, &x) in idx.iter().enumerate() {
        o |= (x as u128) << at;
        at += if i == 0 { 3 } else { 4 };
    }
    Some(o.to_le_bytes())
}

fn astc_decode(blocks: &[[u8; 16]], n: usize) -> Option<Vec<u8>> {
    let bn = n / 4;
    let mut o = vec![255u8; n * n * 4];
    for (k, b) in blocks.iter().enumerate() {
        let t = astc_decode_block(b)?;
        let (bx, by) = (k % bn, k / bn);
        for (i, c) in t.iter().enumerate() {
            let (x, y) = (bx * 4 + i % 4, by * 4 + i / 4);
            o[(y * n + x) * 4..(y * n + x) * 4 + 3].copy_from_slice(c);
        }
    }
    Some(o)
}

/// ASTC directly from texels: the block's main axis, endpoints at its ends, weights by projection, the endpoints fitted once more.
/// `ungerade`: every endpoint value odd, so that BC7 mode 6 (7 bits and a p-bit of 1) holds it exactly (the transcoding then loses only
/// the weights' 1/64)
fn astc_encode_block(px: &[[u8; 4]; 16], ungerade: bool) -> [u8; 16] {
    let mean: [f32; 3] = core::array::from_fn(|c| px.iter().map(|p| p[c] as f32).sum::<f32>() / 16.0);
    let mut cov = [[0f32; 3]; 3];
    for p in px {
        let d: [f32; 3] = core::array::from_fn(|c| p[c] as f32 - mean[c]);
        for i in 0..3 {
            for j in 0..3 {
                cov[i][j] += d[i] * d[j];
            }
        }
    }
    let mut ax = [1.0f32, 1.0, 1.0];
    for _ in 0..8 {
        let v: [f32; 3] = core::array::from_fn(|i| cov[i][0] * ax[0] + cov[i][1] * ax[1] + cov[i][2] * ax[2]);
        let l = sqrtf(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
        if l < 1e-6 {
            break;
        }
        ax = [v[0] / l, v[1] / l, v[2] / l];
    }
    let t: Vec<f32> = px.iter().map(|p| (0..3).map(|c| (p[c] as f32 - mean[c]) * ax[c]).sum()).collect();
    let (tmin, tmax) = (t.iter().copied().fold(f32::MAX, f32::min), t.iter().copied().fold(f32::MIN, f32::max));
    let q = |v: f32| {
        let x = v.clamp(0.0, 255.0) as u8;
        if ungerade { x | 1 } else { x }
    };
    let mut lo: [u8; 3] = core::array::from_fn(|c| q(mean[c] + ax[c] * tmin + 0.5));
    let mut hi: [u8; 3] = core::array::from_fn(|c| q(mean[c] + ax[c] * tmax + 0.5));
    let mut w = [0u8; 16];
    for round in 0..2 {
        // weights: the nearest of the eight points between the endpoints
        for (i, p) in px.iter().enumerate() {
            let mut best = (u32::MAX, 0);
            for (k, &ww) in ASTC_W8.iter().enumerate() {
                let d: u32 = (0..3)
                    .map(|c| {
                        let v = ((lo[c] as u32 * (64 - ww) + hi[c] as u32 * ww + 32) >> 6) as i32 - p[c] as i32;
                        (v * v) as u32
                    })
                    .sum();
                if d < best.0 {
                    best = (d, k);
                }
            }
            w[i] = best.1 as u8;
        }
        if round == 1 {
            break;
        }
        // endpoints by least squares for these weights
        let (mut a00, mut a01, mut a11) = (0f32, 0f32, 0f32);
        let mut b0 = [0f32; 3];
        let mut b1 = [0f32; 3];
        for (i, p) in px.iter().enumerate() {
            let f = ASTC_W8[w[i] as usize] as f32 / 64.0;
            let g = 1.0 - f;
            a00 += g * g;
            a01 += g * f;
            a11 += f * f;
            for c in 0..3 {
                b0[c] += g * p[c] as f32;
                b1[c] += f * p[c] as f32;
            }
        }
        let det = a00 * a11 - a01 * a01;
        if det.abs() > 1e-6 {
            lo = core::array::from_fn(|c| q((a11 * b0[c] - a01 * b1[c]) / det + 0.5));
            hi = core::array::from_fn(|c| q((a00 * b1[c] - a01 * b0[c]) / det + 0.5));
        }
    }
    astc_block(lo, hi, w)
}

fn astc_encode(rgba: &[u8], n: usize, ungerade: bool) -> Vec<[u8; 16]> {
    let bn = n / 4;
    let src: Arc<Vec<u8>> = Arc::new(rgba.to_vec());
    auf_allen_kernen(bn, move |by| (0..bn).map(|bx| astc_encode_block(&block_px(&src, n, bx, by), ungerade)).collect::<Vec<_>>()).into_iter().flatten().collect()
}

struct Transcoder {
    bc7: Tafel,
    bc1_5: Tafel,
    bc1_6: Tafel,
    astc: Tafel,
    /// per table: the ASTC weight (index of 8) of each selector
    astc_w: [[u8; 4]; 8],
}

impl Transcoder {
    fn new() -> Transcoder {
        let w2 = |_t: usize| [0u32, 21, 43, 64];
        let mut astc_w = [[0u8; 4]; 8];
        for t in 0..8 {
            let [b, a] = TABLES[t];
            for s in 0..4 {
                let m = [-a, -b, b, a][s];
                let f = (m + a) as f32 / (2 * a) as f32 * 64.0;
                let k = (0..8).min_by(|&x, &y| (ASTC_W8[x] as f32 - f).abs().partial_cmp(&(ASTC_W8[y] as f32 - f).abs()).unwrap_or(core::cmp::Ordering::Equal)).unwrap_or(0);
                astc_w[t][s] = k as u8;
            }
        }
        let aw = astc_w;
        let w3 = move |t: usize| core::array::from_fn(|s| ASTC_W8[aw[t][s] as usize]);
        let lin = |a: i32, b: i32, w: u32| (a * (64 - w as i32) + b * w as i32 + 32) >> 6;
        let bc1 = |a: i32, b: i32, w: u32| match w {
            0 => a,
            64 => b,
            21 => (2 * a + b) / 3,
            _ => (a + 2 * b) / 3,
        };
        let astc_i = |a: i32, b: i32, w: u32| ((((a << 8) | a) * (64 - w as i32) + ((b << 8) | b) * w as i32 + 32) >> 6) >> 8;
        Transcoder {
            bc7: Tafel::new(7, &w2, &|c| ((c << 1) | (c >> 6)) as i32, &lin),
            bc1_5: Tafel::new(5, &w2, &|c| ((c << 3) | (c >> 2)) as i32, &bc1),
            bc1_6: Tafel::new(6, &w2, &|c| ((c << 2) | (c >> 4)) as i32, &bc1),
            astc: Tafel::new(8, &w3, &|c| c as i32, &astc_i),
            astc_w,
        }
    }

    fn to_bc7(&self, e: &Etc1s) -> [u8; 16] {
        let u = used(e);
        let (mut lo, mut hi) = ([0u8; 3], [0u8; 3]);
        for c in 0..3 {
            (lo[c], hi[c]) = self.bc7.get(e.c[c], e.t, u);
        }
        bc7_mode5(lo, hi, core::array::from_fn(|i| e.texel(i) as u8))
    }

    fn to_bc1(&self, e: &Etc1s) -> [u8; 8] {
        let u = used(e);
        let (r, g, b) = (self.bc1_5.get(e.c[0], e.t, u), self.bc1_6.get(e.c[1], e.t, u), self.bc1_5.get(e.c[2], e.t, u));
        bc1_block([r.0, g.0, b.0], [r.1, g.1, b.1], core::array::from_fn(|i| e.texel(i) as u8))
    }

    fn to_astc(&self, e: &Etc1s) -> [u8; 16] {
        let u = used(e);
        let (mut lo, mut hi) = ([0u8; 3], [0u8; 3]);
        for c in 0..3 {
            (lo[c], hi[c]) = self.astc.get(e.c[c], e.t, u);
        }
        astc_block(lo, hi, core::array::from_fn(|i| self.astc_w[e.t as usize][e.texel(i)]))
    }
}

// ---------------------------------------------------------------- uni

fn png_rgba(pfad: &str) -> Result<(Vec<u8>, usize), String> {
    let b = plat::read_file(pfad).ok_or_else(|| format!("kann {pfad} nicht lesen"))?;
    let mut sf = gfx::Surface::new(1, 1, gfx::FMT_ARGB);
    if img_png::decode_fl(&b, &mut sf, 0) != 0 {
        return Err(format!("{pfad}: kein PNG"));
    }
    let (w, h) = (sf.w as usize, sf.h as usize);
    if w != h || w % 4 != 0 {
        return Err(format!("{pfad}: {w} x {h}"));
    }
    let stride = sf.stride as usize;
    let mut o = vec![0u8; w * h * 4];
    let bpp = if stride >= w * 4 { 4 } else { 1 };
    for y in 0..h {
        for x in 0..w {
            let s = &sf.px[y * stride + x * bpp..];
            let px = if bpp == 4 { [s[2], s[1], s[0], if sf.fmt == gfx::FMT_ARGB { s[3] } else { 255 }] } else { [s[0], s[0], s[0], 255] };
            o[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&px);
        }
    }
    Ok((o, w))
}

pub fn uni(rest: &[&str], args: &[String]) -> Result<(), String> {
    let t0 = now();
    let tc = Transcoder::new();
    out(&format!("# Tabellen der Transcoder: {:.0} ms (einmal)\n", (now() - t0) as f64 / 1e3));
    out("bild\tgroesse\tmass\tbc7\tbc1\tetc1s\tetc1s_bc7\tetc1s_bc1\tetc1s_astc\tastc\tbc7_astc\tbc5_mittel\tbc5_p99\tetc1s_zstd_bpp\tbc7_zstd_bpp\tms_bc7\tms_bc1\tms_etc1s\tms_tc_bc7\tms_tc_bc1\tms_tc_astc\tms_astc\tms_bc7dec_astc\tastc_bc7\tms_tc_astc_bc7\tastc_ungerade\tastc_ungerade_bc7\tms_tc_ungerade_bc7\tastc_ungerade_zstd_bpp\n");
    for pfad in rest {
        let (px, n) = png_rgba(pfad)?;
        let name = pfad.rsplit(['/', '\\']).next().unwrap_or(pfad);
        let normal = name.contains("normal");
        let nn = n as u32;
        let zeit = |f: &mut dyn FnMut()| {
            let t = now();
            f();
            (now() - t) as f64 / 1e3
        };
        let (mut bc7, mut bc1) = (Vec::new(), Vec::new());
        let ms_bc7 = zeit(&mut || bc7 = bc_enc(&px, nn, img_dds::BCF_BC7, img_dds::BCQ_NORMAL).unwrap_or_default());
        let ms_bc1 = zeit(&mut || bc1 = bc_enc(&px, nn, img_dds::BCF_BC1, img_dds::BCQ_NORMAL).unwrap_or_default());
        let d_bc7 = bc_dec(&bc7, nn, img_dds::BCF_BC7).ok_or("BC7?")?;
        let d_bc1 = bc_dec(&bc1, nn, img_dds::BCF_BC1).ok_or("BC1?")?;
        let mut e = Vec::new();
        let ms_etc = zeit(&mut || e = etc1s_encode(&px, n));
        let d_etc = etc1s_decode(&e, n);
        let (mut b7, mut b1, mut ba) = (Vec::new(), Vec::new(), Vec::new());
        let ms_tc7 = zeit(&mut || b7 = e.iter().flat_map(|x| tc.to_bc7(x)).collect::<Vec<u8>>());
        let ms_tc1 = zeit(&mut || b1 = e.iter().flat_map(|x| tc.to_bc1(x)).collect::<Vec<u8>>());
        let ms_tca = zeit(&mut || ba = e.iter().map(|x| tc.to_astc(x)).collect::<Vec<[u8; 16]>>());
        let d_tc7 = bc_dec(&b7, nn, img_dds::BCF_BC7).ok_or("BC7 (transcodiert)?")?;
        let d_tc1 = bc_dec(&b1, nn, img_dds::BCF_BC1).ok_or("BC1 (transcodiert)?")?;
        let d_tca = astc_decode(&ba, n).ok_or("ASTC (transcodiert)?")?;
        let mut a = Vec::new();
        let ms_astc = zeit(&mut || a = astc_encode(&px, n, false));
        let d_astc = astc_decode(&a, n).ok_or("ASTC?")?;
        let mut ab7: Option<Vec<u8>> = None;
        let ms_a2b7 = zeit(&mut || ab7 = a.iter().map(astc_to_bc7).collect::<Option<Vec<[u8; 16]>>>().map(|v| v.concat()));
        let d_a2b7 = bc_dec(&ab7.ok_or("ASTC -> BC7?")?, nn, img_dds::BCF_BC7).ok_or("BC7 (aus ASTC)?")?;
        let mut a2 = Vec::new();
        let ms_b2a = zeit(&mut || a2 = astc_encode(&d_bc7, n, false));
        let d_b2a = astc_decode(&a2, n).ok_or("ASTC?")?;
        // the variant for BC7: odd endpoints
        let au = astc_encode(&px, n, true);
        let d_au = astc_decode(&au, n).ok_or("ASTC?")?;
        let mut aub: Option<Vec<u8>> = None;
        let ms_aub = zeit(&mut || aub = au.iter().map(astc_to_bc7).collect::<Option<Vec<[u8; 16]>>>().map(|v| v.concat()));
        let d_aub = bc_dec(&aub.ok_or("ASTC -> BC7?")?, nn, img_dds::BCF_BC7).ok_or("BC7 (aus ASTC)?")?;
        let astc_z = compress::Codec::Zstd.pack(&au.concat(), 19).len() as f64 * 8.0 / (n * n) as f64;
        let bits = (n * n) as f64;
        let etc_z = compress::Codec::Zstd.pack(&etc1s_bytes(&e), 19).len() as f64 * 8.0 / bits;
        let bc7_z = compress::Codec::Zstd.pack(&bc7, 19).len() as f64 * 8.0 / bits;
        let ch: &[usize] = if normal { &[0, 1] } else { &[0, 1, 2] };
        let q = |d: &[u8]| psnr(mse(&px, d, ch));
        let (b5m, b5p) = if normal {
            let b5 = bc_enc(&px, nn, img_dds::BCF_BC5, img_dds::BCQ_NORMAL).ok_or("BC5?")?;
            winkel(&px, &bc_dec(&b5, nn, img_dds::BCF_BC5).ok_or("BC5?")?, true)
        } else {
            (0.0, 0.0)
        };
        let mass = if normal { "psnr_xy" } else { "psnr_rgb" };
        out(&format!(
            "{name}\t{n}\t{mass}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{b5m:.3}\t{b5p:.3}\t{etc_z:.2}\t{bc7_z:.2}\t{ms_bc7:.0}\t{ms_bc1:.0}\t{ms_etc:.0}\t{ms_tc7:.1}\t{ms_tc1:.1}\t{ms_tca:.1}\t{ms_astc:.0}\t{ms_b2a:.0}\t{:.2}\t{ms_a2b7:.1}\t{:.2}\t{:.2}\t{ms_aub:.1}\t{astc_z:.2}\n",
            q(&d_bc7),
            q(&d_bc1),
            q(&d_etc),
            q(&d_tc7),
            q(&d_tc1),
            q(&d_tca),
            q(&d_astc),
            q(&d_b2a),
            q(&d_a2b7),
            q(&d_au),
            q(&d_aub)
        ));
        if normal {
            let (m1, p1) = winkel(&px, &d_bc7, false);
            let (m2, p2) = winkel(&px, &d_etc, false);
            let (m3, p3) = winkel(&px, &d_astc, false);
            out(&format!("# {name} Winkel (Mittel/p99 Grad): bc7 {m1:.2}/{p1:.2} etc1s {m2:.2}/{p2:.2} astc {m3:.2}/{p3:.2} bc5 {b5m:.2}/{b5p:.2}\n"));
        }
        if let Some(dir) = arg(args, "--bild") {
            // a corner of 160 texels, each drawn 2 x 2, from left: original, BC7, BC1, ETC1S, ETC1S -> BC7, ETC1S -> ASTC, ASTC, BC7 -> ASTC,
            // ASTC with odd endpoints -> BC7
            let (c, z) = (160usize, 2usize);
            let (x0, y0) = (n / 3, n / 3);
            let tafeln: [&[u8]; 9] = [&px, &d_bc7, &d_bc1, &d_etc, &d_tc7, &d_tca, &d_astc, &d_b2a, &d_aub];
            let ww = c * z * tafeln.len() + 4 * (tafeln.len() - 1);
            let hh = c * z;
            let mut img = vec![255u8; ww * hh * 4];
            for (k, t) in tafeln.iter().enumerate() {
                for y in 0..hh {
                    for x in 0..c * z {
                        let (sx, sy) = (x0 + x / z, y0 + y / z);
                        let s = &t[(sy * n + sx) * 4..(sy * n + sx) * 4 + 3];
                        let o = (y * ww + k * (c * z + 4) + x) * 4;
                        img[o..o + 3].copy_from_slice(s);
                    }
                }
            }
            write_whole(&format!("{dir}/uni_{}.png", name.trim_end_matches(".png")), &crate::bild::png(&img, ww as u32, hh as u32))?;
        }
    }
    Ok(())
}
