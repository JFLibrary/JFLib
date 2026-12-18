// platte -- (L1 performance research, 2026-12-18) modeltool --platte: what lies on disk and how it is read, measured, and the prototypes of
// a compact mesh format (docs/ENGINE_LEISTUNG.md "Auf der Platte"; the textures: platte_tex.rs)
//
//   modeltool --platte zeit LISTE [--runden 3]
//        LISTE: lines "ART<TAB>PFAD" (ktx2, fertig, glb, glb_bilder, zelle, pack, roh); each file read whole (plat::read_file) and decoded as
//        the game does, on one thread, the files in their order, the rounds one after the other; per kind the bytes, the reading and the
//        decoding (median of the rounds, milliseconds)
//   modeltool --platte netz ORDNER.. [--bild DIR]
//        each model folder's fertig.bin (game2's vehicles: groups, their meshes per material with levels of detail as f32): today's bytes
//        against Zstandard alone, the cell format v2 (lib/game QMSH) and the prototype: positions in 16 bits on the model's grid,
//        normals octahedral in 8 or 12 bits, uv in 16 bits, the triangles for a vertex cache, the codecs of EXT_meshopt_compression
//        (platte_codec.rs), the levels of detail as triangles over the full mesh's vertices, Zstandard over it; sizes, decoding back
//        to today's f32 meshes, the largest errors.  --bild: the first model drawn from both, side by side (platte_*.png)

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::geodatei::{arg, write_whole};
use crate::out;
use crate::platte_codec as pc;

pub fn now() -> u64 {
    plat::time_us()
}

fn median(mut v: Vec<f64>) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
    v[v.len() / 2]
}

// ---------------------------------------------------------------- fertig.bin as game2 reads it (apps/game2/src/fuhrpark.rs)

#[derive(Clone, Default)]
pub struct Roh {
    pub stoff: u32,
    pub p: Vec<[f32; 3]>,
    pub n: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    pub ix: Vec<u32>,
}

pub struct Teil {
    pub voll: Roh,
    pub stufen: Vec<(Roh, f32)>,
}

pub type Gruppen = Vec<(String, Vec<Teil>)>;

struct Leser<'a>(&'a [u8]);

impl Leser<'_> {
    fn nimm(&mut self, n: usize) -> Option<&[u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn u(&mut self) -> Option<u32> {
        self.nimm(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn f<const N: usize>(&mut self, n: usize) -> Option<Vec<[f32; N]>> {
        let b = self.nimm(n.checked_mul(4 * N)?)?;
        Some(b.chunks_exact(4 * N).map(|c| core::array::from_fn(|i| f32::from_le_bytes([c[4 * i], c[4 * i + 1], c[4 * i + 2], c[4 * i + 3]]))).collect())
    }
    fn roh(&mut self) -> Option<Roh> {
        let (stoff, n, m) = (self.u()?, self.u()? as usize, self.u()? as usize);
        let (p, q, uv) = (self.f::<3>(n)?, self.f::<3>(n)?, self.f::<2>(n)?);
        let ix: Vec<u32> = self.nimm(m.checked_mul(4)?)?.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        ix.iter().all(|&i| (i as usize) < n).then_some(Roh { stoff, p, n: q, uv, ix })
    }
}

/// fertig.bin's bytes -> its groups (None: not such a file)
pub fn fertig_lesen(b: &[u8]) -> Option<Gruppen> {
    let mut l = Leser(b);
    if l.nimm(8)? != b"JFFERT01" {
        return None;
    }
    let mut gruppen = Vec::new();
    for _ in 0..l.u()? {
        let n = l.u()? as usize;
        let name = String::from(core::str::from_utf8(l.nimm(n)?).ok()?);
        let mut teile = Vec::new();
        for _ in 0..l.u()? {
            let voll = l.roh()?;
            let mut stufen = Vec::new();
            for _ in 0..l.u()? {
                let unter = f32::from_bits(l.u()?);
                stufen.push((l.roh()?, unter));
            }
            teile.push(Teil { voll, stufen });
        }
        gruppen.push((name, teile));
    }
    Some(gruppen)
}

// ---------------------------------------------------------------- zeit

fn zeit(liste: &str, args: &[String]) -> Result<(), String> {
    let text = plat::read_file(liste).ok_or_else(|| format!("kann {liste} nicht lesen"))?;
    let text = String::from_utf8_lossy(&text).into_owned();
    let dateien: Vec<(String, String)> = text.lines().filter_map(|z| z.split_once('\t')).map(|(a, b)| (String::from(a), String::from(b))).collect();
    let runden = arg(args, "--runden").and_then(|v| v.parse::<usize>().ok()).unwrap_or(3).clamp(1, 20);
    // per kind and round: bytes, reading us, decoding us
    let mut je: BTreeMap<String, Vec<(u64, u64, u64)>> = BTreeMap::new();
    for r in 0..runden {
        for (art, pfad) in &dateien {
            let t0 = now();
            let Some(b) = plat::read_file(pfad) else { return Err(format!("kann {pfad} nicht lesen")) };
            let t1 = now();
            let ok = match art.as_str() {
                "ktx2" => render3d::ktx2::Ktx2::read(&b).is_ok(),
                "fertig" => fertig_lesen(&b).is_some(),
                "glb" => gltf::load_without_images(&b, &mut |_| None, &gltf::Limits::DEFAULT).is_ok(),
                "glb_bilder" => gltf::load(&b, &mut |_| None, &gltf::Limits::DEFAULT).is_ok(),
                "zelle" => game::cellfile::CellData::decode_with_trees(&b).is_ok(),
                "pack" => game::cellfile::Pack::decode(&b).is_ok(),
                _ => true,
            };
            let t2 = now();
            if !ok {
                return Err(format!("{pfad}: lässt sich nicht als {art} lesen"));
            }
            let e = je.entry(art.clone()).or_default();
            if e.len() <= r {
                e.push((0, 0, 0));
            }
            let x = &mut e[r];
            *x = (x.0 + b.len() as u64, x.1 + (t1 - t0), x.2 + (t2 - t1));
        }
    }
    out(&format!("platte zeit: {} Dateien, {runden} Runden (warm), ein Thread\n", dateien.len()));
    out("art\tdateien\tMB\tlesen_ms\tdekodieren_ms\tlesen_MB_s\n");
    for (art, v) in &je {
        let n = dateien.iter().filter(|d| &d.0 == art).count();
        let lesen = median(v.iter().map(|x| x.1 as f64 / 1000.0).collect());
        let dek = median(v.iter().map(|x| x.2 as f64 / 1000.0).collect());
        let mb = v[0].0 as f64 / 1e6;
        out(&format!("{art}\t{n}\t{mb:.1}\t{lesen:.0}\t{dek:.0}\t{:.0}\n", mb / (lesen / 1000.0).max(1e-9)));
    }
    Ok(())
}

// ---------------------------------------------------------------- netz: the prototype's container

/// how the prototype writes a model
#[derive(Clone, Copy)]
pub struct Art {
    /// the normals' bits in the octahedral filter: 8 (4 bytes a vertex) or 12 (in 16-bit numbers, 8 bytes)
    pub normal_bits: u32,
    /// levels of detail as triangles over the full mesh's vertices (else each with vertices of its own)
    pub geteilt: bool,
    /// the codecs of EXT_meshopt_compression (else the quantized streams as they are, for the compressor alone)
    pub codec: bool,
    /// the triangles ordered for a vertex cache first (else as they are, only the vertices in the order of first use)
    pub cache: bool,
    /// a grid of its own for each part (a cell's meshes: each in its own frame), else one for the model (no cracks between its parts)
    pub raster_je_teil: bool,
}

/// bytes of the streams (before the compressor) of the last kodieren: positions, normals, uv, triangles, levels' triangles
static STROM: [core::sync::atomic::AtomicU64; 5] = [const { core::sync::atomic::AtomicU64::new(0) }; 5];

fn zaehle(k: usize, n: usize) {
    STROM[k].fetch_add(n as u64, core::sync::atomic::Ordering::Relaxed);
}

fn put_u32(o: &mut Vec<u8>, v: u32) {
    o.extend_from_slice(&v.to_le_bytes());
}

fn put_f32(o: &mut Vec<u8>, v: f32) {
    o.extend_from_slice(&v.to_le_bytes());
}

fn stream(o: &mut Vec<u8>, b: &[u8]) {
    put_u32(o, b.len() as u32);
    o.extend_from_slice(b);
}

/// the grid of these parts: their corner and one step for all three axes (16 bits over the largest extent)
fn raster<'a>(teile: impl Iterator<Item = &'a Teil>) -> ([f32; 3], f32) {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for t in teile {
        for p in &t.voll.p {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
    }
    if lo[0] > hi[0] {
        return ([0.0; 3], 1.0);
    }
    let ext = (0..3).map(|k| hi[k] - lo[k]).fold(0.0f32, f32::max).max(1e-6);
    (lo, ext / 65535.0)
}

/// a mesh's vertices quantized and coded: positions, normals, uv -> bytes into `o`
fn ecken(o: &mut Vec<u8>, r: &Roh, order: &[u32], grid: ([f32; 3], f32), a: &Art) {
    let n = order.len();
    let (lo, s) = grid;
    let mut pos = Vec::with_capacity(n * 8);
    for &v in order {
        let p = r.p[v as usize];
        for k in 0..3 {
            let q = pc::roundf((p[k] - lo[k]) / s).clamp(0.0, 65535.0) as u16;
            pos.extend_from_slice(&q.to_le_bytes());
        }
        pos.extend_from_slice(&[0, 0]);
    }
    let mut nrm = Vec::with_capacity(n * 8);
    for &v in order {
        let (x, y, one) = pc::oct_encode(r.n[v as usize], a.normal_bits);
        if a.normal_bits <= 8 {
            nrm.extend_from_slice(&[x as i8 as u8, y as i8 as u8, one as i8 as u8, 0]);
        } else {
            for c in [x, y, one, 0] {
                nrm.extend_from_slice(&(c as i16).to_le_bytes());
            }
        }
    }
    // uv: 16 bits over the mesh's range
    let (mut ul, mut uh) = ([f32::MAX; 2], [f32::MIN; 2]);
    for &v in order {
        let u = r.uv[v as usize];
        for k in 0..2 {
            ul[k] = ul[k].min(u[k]);
            uh[k] = uh[k].max(u[k]);
        }
    }
    if n == 0 {
        ul = [0.0; 2];
        uh = [0.0; 2];
    }
    let mut us = [((uh[0] - ul[0]) / 65535.0).max(1e-12), ((uh[1] - ul[1]) / 65535.0).max(1e-12)];
    // (as the cell format v2: 16 bits only where a step is at most 2^-11, a quarter texel of 1024 texels a unit; else f32 as it is)
    let fein = us[0].max(us[1]) <= 1.0 / 2048.0;
    let mut uv = Vec::with_capacity(n * 8);
    for &v in order {
        let u = r.uv[v as usize];
        for k in 0..2 {
            if fein {
                let q = pc::roundf((u[k] - ul[k]) / us[k]).clamp(0.0, 65535.0) as u16;
                uv.extend_from_slice(&q.to_le_bytes());
            } else {
                uv.extend_from_slice(&u[k].to_le_bytes());
            }
        }
    }
    if !fein {
        us = [-1.0, -1.0];
    }
    let uvs = if fein { 4 } else { 8 };
    for v in [ul[0], ul[1], us[0], us[1]] {
        put_f32(o, v);
    }
    let ns = if a.normal_bits <= 8 { 4 } else { 8 };
    if a.codec {
        for (k, x) in [pc::encode_vertices(&pos, n, 8), pc::encode_vertices(&nrm, n, ns), pc::encode_vertices(&uv, n, uvs)].iter().enumerate() {
            zaehle(k, x.len());
            stream(o, x);
        }
    } else {
        stream(o, &pos);
        stream(o, &nrm);
        stream(o, &uv);
    }
}

fn dreiecke(o: &mut Vec<u8>, ix: &[u32], a: &Art) {
    if a.codec {
        stream(o, &pc::encode_triangles(ix));
    } else {
        let mut b = Vec::with_capacity(ix.len() * 4);
        for &i in ix {
            b.extend_from_slice(&i.to_le_bytes());
        }
        stream(o, &b);
    }
}

/// what the prototype keeps of a mesh to compare: the order of its vertices (old index of each new one)
pub struct Kodiert {
    pub bytes: Vec<u8>,
    /// per part: the full mesh's order; per level whether it went over the full mesh's vertices
    pub ordnungen: Vec<Vec<u32>>,
    pub geteilt: usize,
    pub eigen: usize,
}

/// a model's groups -> the prototype's bytes (before the compressor)
pub fn kodieren(g: &Gruppen, a: &Art) -> Kodiert {
    let modell = raster(g.iter().flat_map(|g| &g.1));
    let mut o = Vec::new();
    o.extend_from_slice(b"JFPLAT01");
    put_u32(&mut o, a.normal_bits);
    put_u32(&mut o, g.iter().map(|x| x.1.len()).sum::<usize>() as u32);
    let (mut ordnungen, mut geteilt, mut eigen) = (Vec::new(), 0, 0);
    for t in g.iter().flat_map(|g| &g.1) {
        let grid = if a.raster_je_teil { raster(core::iter::once(t)) } else { modell };
        put_f32(&mut o, grid.0[0]);
        put_f32(&mut o, grid.0[1]);
        put_f32(&mut o, grid.0[2]);
        put_f32(&mut o, grid.1);
        let r = &t.voll;
        let ix = if a.cache { pc::optimize_cache(&r.ix, r.p.len()) } else { r.ix.clone() };
        let (ix, order) = pc::optimize_fetch(&ix, r.p.len());
        put_u32(&mut o, r.stoff);
        put_u32(&mut o, order.len() as u32);
        put_u32(&mut o, ix.len() as u32);
        ecken(&mut o, r, &order, grid, a);
        let vor = o.len();
        dreiecke(&mut o, &ix, a);
        zaehle(3, o.len() - vor);
        // the full mesh's vertices by their bits (new index)
        let key = |r: &Roh, v: usize| -> [u32; 8] {
            let (p, n, u) = (r.p[v], r.n[v], r.uv[v]);
            [p[0].to_bits(), p[1].to_bits(), p[2].to_bits(), n[0].to_bits(), n[1].to_bits(), n[2].to_bits(), u[0].to_bits(), u[1].to_bits()]
        };
        let mut wo: BTreeMap<[u32; 8], u32> = BTreeMap::new();
        if a.geteilt {
            for (k, &v) in order.iter().enumerate() {
                wo.entry(key(r, v as usize)).or_insert(k as u32);
            }
        }
        put_u32(&mut o, t.stufen.len() as u32);
        for (s, unter) in &t.stufen {
            put_f32(&mut o, *unter);
            let map: Option<Vec<u32>> = if a.geteilt { (0..s.p.len()).map(|v| wo.get(&key(s, v)).copied()).collect() } else { None };
            match map {
                Some(m) => {
                    geteilt += 1;
                    o.push(1);
                    let ix: Vec<u32> = s.ix.iter().map(|&i| m[i as usize]).collect();
                    let ix = if a.cache { pc::optimize_cache(&ix, order.len()) } else { ix };
                    put_u32(&mut o, ix.len() as u32);
                    let vor = o.len();
                    dreiecke(&mut o, &ix, a);
                    zaehle(4, o.len() - vor);
                }
                None => {
                    eigen += 1;
                    o.push(0);
                    let ix = if a.cache { pc::optimize_cache(&s.ix, s.p.len()) } else { s.ix.clone() };
                    let (ix, so) = pc::optimize_fetch(&ix, s.p.len());
                    put_u32(&mut o, so.len() as u32);
                    put_u32(&mut o, ix.len() as u32);
                    ecken(&mut o, s, &so, grid, a);
                    dreiecke(&mut o, &ix, a);
                }
            }
        }
        ordnungen.push(order);
    }
    Kodiert { bytes: o, ordnungen, geteilt, eigen }
}

struct Lese<'a> {
    b: &'a [u8],
    p: usize,
}

impl<'a> Lese<'a> {
    fn n(&mut self, k: usize) -> Option<&'a [u8]> {
        let s = self.b.get(self.p..self.p.checked_add(k)?)?;
        self.p += k;
        Some(s)
    }
    fn u(&mut self) -> Option<u32> {
        self.n(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn f(&mut self) -> Option<f32> {
        self.u().map(f32::from_bits)
    }
    fn s(&mut self) -> Option<&'a [u8]> {
        let k = self.u()? as usize;
        self.n(k)
    }
}

fn ecken_lesen(l: &mut Lese, n: usize, grid: ([f32; 3], f32), nb: u32, codec: bool, nur_quant: bool) -> Option<Roh> {
    let (ul0, ul1, us0, us1) = (l.f()?, l.f()?, l.f()?, l.f()?);
    let ns = if nb <= 8 { 4 } else { 8 };
    let uvn = if us0 < 0.0 { 8 } else { 4 };
    let (ps, nsb, uvs) = (l.s()?, l.s()?, l.s()?);
    let (pos, nrm, uv) = if codec {
        (pc::decode_vertices(ps, n, 8)?, pc::decode_vertices(nsb, n, ns)?, pc::decode_vertices(uvs, n, uvn)?)
    } else {
        (ps.to_vec(), nsb.to_vec(), uvs.to_vec())
    };
    if pos.len() != n * 8 || nrm.len() != n * ns || uv.len() != n * uvn {
        return None;
    }
    let mut r = Roh::default();
    if nur_quant {
        // (what a GPU format of quantized vertices would take: nothing more to do)
        return Some(r);
    }
    let (lo, s) = grid;
    r.p = pos.chunks_exact(8).map(|c| core::array::from_fn(|k| lo[k] + u16::from_le_bytes([c[2 * k], c[2 * k + 1]]) as f32 * s)).collect();
    r.n = if ns == 4 {
        nrm.chunks_exact(4).map(|c| pc::oct_decode(c[0] as i8 as i32, c[1] as i8 as i32, c[2] as i8 as i32)).collect()
    } else {
        nrm.chunks_exact(8).map(|c| pc::oct_decode(i16::from_le_bytes([c[0], c[1]]) as i32, i16::from_le_bytes([c[2], c[3]]) as i32, i16::from_le_bytes([c[4], c[5]]) as i32)).collect()
    };
    r.uv = if uvn == 8 {
        uv.chunks_exact(8).map(|c| [f32::from_le_bytes([c[0], c[1], c[2], c[3]]), f32::from_le_bytes([c[4], c[5], c[6], c[7]])]).collect()
    } else {
        uv.chunks_exact(4).map(|c| [ul0 + u16::from_le_bytes([c[0], c[1]]) as f32 * us0, ul1 + u16::from_le_bytes([c[2], c[3]]) as f32 * us1]).collect()
    };
    Some(r)
}

fn dreiecke_lesen(l: &mut Lese, count: usize, nv: u32, codec: bool) -> Option<Vec<u32>> {
    let s = l.s()?;
    if codec {
        pc::decode_triangles(s, count, nv)
    } else {
        let v: Vec<u32> = s.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        (v.len() == count && v.iter().all(|&i| i < nv)).then_some(v)
    }
}

/// the prototype's bytes -> per part the full mesh and its levels, as today's f32 meshes (nur_quant: the streams decoded only)
pub fn dekodieren(b: &[u8], codec: bool, nur_quant: bool) -> Option<Vec<Teil>> {
    let mut l = Lese { b, p: 0 };
    if l.n(8)? != b"JFPLAT01" {
        return None;
    }
    let nb = l.u()?;
    let teile = l.u()?;
    let mut out = Vec::new();
    for _ in 0..teile {
        let grid = ([l.f()?, l.f()?, l.f()?], l.f()?);
        let stoff = l.u()?;
        let (nv, ni) = (l.u()? as usize, l.u()? as usize);
        let mut voll = ecken_lesen(&mut l, nv, grid, nb, codec, nur_quant)?;
        voll.stoff = stoff;
        voll.ix = dreiecke_lesen(&mut l, ni, nv as u32, codec)?;
        let mut stufen = Vec::new();
        for _ in 0..l.u()? {
            let unter = l.f()?;
            let art = l.n(1)?[0];
            if art == 1 {
                let ni = l.u()? as usize;
                let ix = dreiecke_lesen(&mut l, ni, nv as u32, codec)?;
                // (today's renderer takes a level as a mesh of its own: its vertices gathered from the full mesh's)
                let mut r = Roh { stoff, ..Roh::default() };
                if !nur_quant {
                    let mut neu = vec![u32::MAX; nv];
                    for &i in &ix {
                        let m = &mut neu[i as usize];
                        if *m == u32::MAX {
                            *m = r.p.len() as u32;
                            r.p.push(voll.p[i as usize]);
                            r.n.push(voll.n[i as usize]);
                            r.uv.push(voll.uv[i as usize]);
                        }
                        r.ix.push(*m);
                    }
                } else {
                    r.ix = ix;
                }
                stufen.push((r, unter));
            } else {
                let (sv, si) = (l.u()? as usize, l.u()? as usize);
                let mut r = ecken_lesen(&mut l, sv, grid, nb, codec, nur_quant)?;
                r.stoff = stoff;
                r.ix = dreiecke_lesen(&mut l, si, sv as u32, codec)?;
                stufen.push((r, unter));
            }
        }
        out.push(Teil { voll, stufen });
    }
    (l.p == b.len()).then_some(out)
}

/// the largest errors of the full meshes: position (mm), normal (degrees), uv (texels of 1024)
fn fehler(g: &Gruppen, k: &Kodiert, d: &[Teil]) -> (f64, f64, f64) {
    let (mut ep, mut en, mut eu) = (0.0f64, 1.0f64, 0.0f64);
    for ((t, order), dt) in g.iter().flat_map(|g| &g.1).zip(&k.ordnungen).zip(d) {
        for (k2, &v) in order.iter().enumerate() {
            let (a, b) = (t.voll.p[v as usize], dt.voll.p[k2]);
            for c in 0..3 {
                ep = ep.max(((a[c] - b[c]) as f64).abs() * 1000.0);
            }
            let (a, b) = (t.voll.n[v as usize], dt.voll.n[k2]);
            let la = pc::sqrtf(a[0] * a[0] + a[1] * a[1] + a[2] * a[2]);
            if la > 0.5 {
                en = en.min(((a[0] * b[0] + a[1] * b[1] + a[2] * b[2]) / la) as f64);
            }
            let (a, b) = (t.voll.uv[v as usize], dt.voll.uv[k2]);
            for c in 0..2 {
                eu = eu.max(((a[c] - b[c]) as f64).abs() * 1024.0);
            }
        }
    }
    // the angle from its cosine: acos near 1 as sqrt(2 (1 - c)) (radians), enough for small angles
    let winkel = geom::math::sqrt((2.0 * (1.0 - en.min(1.0))).max(0.0)) * 180.0 / core::f64::consts::PI;
    (ep, winkel, eu)
}

/// a cell's meshes (version 1 or 2) as parts without levels: what the prototype takes of it
fn zelle_gruppen(b: &[u8]) -> Option<Gruppen> {
    let c = game::cellfile::CellData::decode(b).ok()?;
    let teile = c.meshes.into_iter().map(|m| Teil { voll: Roh { stoff: 0, p: m.positions, n: m.normals, uv: m.uvs, ix: m.indices }, stufen: Vec::new() }).collect();
    Some(vec![(String::from("zelle"), teile)])
}

/// the levels' triangles over their full mesh's vertices, as the cell format v2 writes indices (zigzag differences in LEB128), packed with
/// Zstandard 3 -> bytes (None: a level with a vertex of its own)
fn stufen_v2(g: &Gruppen) -> Option<usize> {
    let mut o = Vec::new();
    for t in g.iter().flat_map(|g| &g.1) {
        let key = |r: &Roh, v: usize| -> [u32; 8] {
            let (p, n, u) = (r.p[v], r.n[v], r.uv[v]);
            [p[0].to_bits(), p[1].to_bits(), p[2].to_bits(), n[0].to_bits(), n[1].to_bits(), n[2].to_bits(), u[0].to_bits(), u[1].to_bits()]
        };
        let mut wo: BTreeMap<[u32; 8], u32> = BTreeMap::new();
        for v in 0..t.voll.p.len() {
            wo.entry(key(&t.voll, v)).or_insert(v as u32);
        }
        for (s, _) in &t.stufen {
            let m: Vec<u32> = (0..s.p.len()).map(|v| wo.get(&key(s, v)).copied()).collect::<Option<Vec<u32>>>()?;
            let mut last = 0i64;
            for &i in &s.ix {
                let v = m[i as usize] as i64;
                let d = v - last;
                last = v;
                let mut z = ((d << 1) ^ (d >> 63)) as u64;
                while z >= 0x80 {
                    o.push((z as u8) | 0x80);
                    z >>= 7;
                }
                o.push(z as u8);
            }
        }
    }
    Some(zstd(&o, 3).len())
}

/// a model's meshes as one cell of version 2 (lib/game QMSH): every full mesh and level a mesh of its own (`stufen` false: the full
/// meshes alone)
fn als_zelle(g: &Gruppen, stufen: bool) -> game::cellfile::CellData {
    let mut c = game::cellfile::CellData::new(game::cells::CellId::new(0, 0), 128.0);
    for t in g.iter().flat_map(|g| &g.1) {
        for r in core::iter::once(&t.voll).chain(t.stufen.iter().filter(|_| stufen).map(|s| &s.0)) {
            c.meshes.push(game::cellfile::CellMesh { positions: r.p.clone(), normals: r.n.clone(), uvs: r.uv.clone(), indices: r.ix.clone() });
        }
    }
    c
}

fn zstd(b: &[u8], level: i32) -> Vec<u8> {
    compress::Codec::Zstd.pack(b, level)
}

fn unzstd(b: &[u8], max: usize) -> Option<Vec<u8>> {
    compress::Codec::Zstd.unpack(b, max)
}

/// time of f in microseconds, the best of `n` runs (warm, one thread)
fn bestzeit<T>(n: usize, mut f: impl FnMut() -> T) -> (u64, T) {
    let mut best = u64::MAX;
    let mut last = None;
    for _ in 0..n {
        let t0 = now();
        let r = f();
        best = best.min(now() - t0);
        last = Some(r);
    }
    (best, last.expect("n >= 1"))
}

fn netz(ordner: &[&str], args: &[String]) -> Result<(), String> {
    let bad = pc::selftest();
    if !bad.is_empty() {
        return Err(format!("die Codecs: {bad:?}"));
    }
    let runs = arg(args, "--runden").and_then(|v| v.parse::<usize>().ok()).unwrap_or(3).clamp(1, 20);
    let arten = [
        ("mo8", Art { normal_bits: 8, geteilt: true, codec: true, cache: true, raster_je_teil: false }),
        ("mo12", Art { normal_bits: 12, geteilt: true, codec: true, cache: true, raster_je_teil: false }),
        ("mo8_eigen", Art { normal_bits: 8, geteilt: false, codec: true, cache: true, raster_je_teil: false }),
        ("mo8_ohne_cache", Art { normal_bits: 8, geteilt: true, codec: true, cache: false, raster_je_teil: false }),
        ("q8_ohne_codec", Art { normal_bits: 8, geteilt: true, codec: false, cache: true, raster_je_teil: false }),
    ];
    out("modell\tecken\tdreiecke\tstufen_ecken\theute_MB\theute_lesen_ms\tzstd3_MB\tzstd3_ms\tzstd19_MB\tzelle2_MB\tzelle2_ms\tzelle2_geteilt_MB");
    for (n, _) in &arten {
        out(&format!("\t{n}_MB\t{n}_z19_MB\t{n}_ms\t{n}_quant_ms"));
    }
    out("\tfehler_mm\tfehler_grad\tfehler_texel\tfehler12_grad\tstufen_geteilt\tstufen_eigen\n");
    let mut summe: Vec<f64> = Vec::new();
    for (k, o) in ordner.iter().enumerate() {
        let zelle_ein = o.ends_with(".cell");
        let pfad = if zelle_ein { String::from(*o) } else { format!("{}/fertig.bin", o.trim_end_matches(['/', '\\'])) };
        let b = plat::read_file(&pfad).ok_or_else(|| format!("kann {pfad} nicht lesen"))?;
        let (t_heute, g) = if zelle_ein { bestzeit(runs, || zelle_gruppen(&b)) } else { bestzeit(runs, || fertig_lesen(&b)) };
        let g = g.ok_or_else(|| format!("{pfad}: weder fertig.bin noch eine Zelle"))?;
        let name = o.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(o);
        let teile = || g.iter().flat_map(|g| &g.1);
        let ecken: usize = teile().map(|t| t.voll.p.len()).sum();
        let dreieck: usize = teile().map(|t| t.voll.ix.len() / 3).sum();
        let stufen_ecken: usize = teile().flat_map(|t| &t.stufen).map(|s| s.0.p.len()).sum();
        // (a cell: today's file is version 2 already; zstd over it says little)
        let z3 = zstd(&b, 3);
        let (t_z3, _) = bestzeit(runs, || unzstd(&z3, b.len()));
        let z19 = zstd(&b, 19);
        let zelle = als_zelle(&g, true).encode_compact(&game::cellfile::CompactOptions::default());
        let v2_geteilt = als_zelle(&g, false).encode_compact(&game::cellfile::CompactOptions::default()).len() + stufen_v2(&g).unwrap_or(usize::MAX / 4);
        let (t_zelle, zd) = bestzeit(runs, || game::cellfile::CellData::decode(&zelle));
        zd.map_err(|e| format!("{name}: Zelle v2: {e:?}"))?;
        let mut zeile = vec![b.len() as f64 / 1e6, t_heute as f64 / 1e3, z3.len() as f64 / 1e6, t_z3 as f64 / 1e3, z19.len() as f64 / 1e6, zelle.len() as f64 / 1e6, t_zelle as f64 / 1e3, v2_geteilt as f64 / 1e6];
        let mut f8 = (0.0, 0.0, 0.0);
        let mut f12 = 0.0;
        let (mut gt, mut eg) = (0, 0);
        for (an, a) in &arten {
            let a = &Art { raster_je_teil: zelle_ein, ..*a };
            for x in &STROM {
                x.store(0, core::sync::atomic::Ordering::Relaxed);
            }
            let kod = kodieren(&g, a);
            if *an == "mo8" || *an == "mo8_ohne_cache" {
                let v: Vec<u64> = STROM.iter().map(|x| x.load(core::sync::atomic::Ordering::Relaxed)).collect();
                out(&format!("# {name} {an}: Ströme vor Zstandard (Bytes): Positionen {} Normalen {} uv {} Dreiecke {} Stufen {}\n", v[0], v[1], v[2], v[3], v[4]));
            }
            let z = zstd(&kod.bytes, 3);
            let z19 = zstd(&kod.bytes, 19);
            let max = kod.bytes.len();
            let (t, d) = bestzeit(runs, || unzstd(&z, max).and_then(|u| dekodieren(&u, a.codec, false)));
            let d = d.ok_or_else(|| format!("{name}: {an} lässt sich nicht dekodieren"))?;
            let (tq, _) = bestzeit(runs, || unzstd(&z, max).and_then(|u| dekodieren(&u, a.codec, true)));
            let fe = fehler(&g, &kod, &d);
            if *an == "mo8" {
                f8 = fe;
                gt = kod.geteilt;
                eg = kod.eigen;
                if k == 0 {
                    if let Some(dir) = arg(args, "--bild") {
                        bild(&g, &d, &kod, &format!("{dir}/platte_{name}.png"))?;
                    }
                }
            }
            if *an == "mo12" {
                f12 = fe.1;
            }
            zeile.extend_from_slice(&[z.len() as f64 / 1e6, z19.len() as f64 / 1e6, t as f64 / 1e3, tq as f64 / 1e3]);
        }
        out(&format!("{name}\t{ecken}\t{dreieck}\t{stufen_ecken}"));
        for v in &zeile {
            out(&format!("\t{v:.3}"));
        }
        out(&format!("\t{:.3}\t{:.3}\t{:.3}\t{:.4}\t{gt}\t{eg}\n", f8.0, f8.1, f8.2, f12));
        if summe.is_empty() {
            summe = vec![0.0; zeile.len()];
        }
        for (s, v) in summe.iter_mut().zip(&zeile) {
            *s += v;
        }
    }
    out("SUMME\t\t\t");
    for v in &summe {
        out(&format!("\t{v:.3}"));
    }
    out("\n");
    Ok(())
}

// ---------------------------------------------------------------- a picture of both, drawn on the CPU

/// the full meshes drawn from the front left above, lit by one light: original, decoded, their difference x8 -> PNG
fn bild(g: &Gruppen, d: &[Teil], k: &Kodiert, pfad: &str) -> Result<(), String> {
    let (w, h) = (900usize, 700usize);
    let mut tafeln: Vec<Vec<u8>> = Vec::new();
    // the view: turned 35 degrees about y, 25 down
    let (cy, sy, cx, sx) = (0.8191f32, 0.5736f32, 0.9063f32, 0.4226f32);
    let dreh = |p: [f32; 3]| -> [f32; 3] {
        let (x, z) = (cy * p[0] + sy * p[2], -sy * p[0] + cy * p[2]);
        let (y, z) = (cx * p[1] - sx * z, sx * p[1] + cx * z);
        [x, y, z]
    };
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for t in g.iter().flat_map(|g| &g.1) {
        for &p in &t.voll.p {
            let q = dreh(p);
            for c in 0..2 {
                lo[c] = lo[c].min(q[c]);
                hi[c] = hi[c].max(q[c]);
            }
        }
    }
    let s = ((w as f32 - 20.0) / (hi[0] - lo[0])).min((h as f32 - 20.0) / (hi[1] - lo[1]));
    let licht = {
        let l = [0.4f32, 0.8, 0.45];
        let n = pc::sqrtf(l[0] * l[0] + l[1] * l[1] + l[2] * l[2]);
        [l[0] / n, l[1] / n, l[2] / n]
    };
    let meshes: [Vec<(&[[f32; 3]], &[[f32; 3]], Vec<u32>)>; 2] = [
        g.iter().flat_map(|g| &g.1).zip(&k.ordnungen).map(|(t, _)| (&t.voll.p[..], &t.voll.n[..], t.voll.ix.clone())).collect(),
        d.iter().map(|t| (&t.voll.p[..], &t.voll.n[..], t.voll.ix.clone())).collect(),
    ];
    for m in &meshes {
        let mut z = vec![f32::MIN; w * h];
        let mut px = vec![30u8; w * h * 4];
        for (p, n, ix) in m {
            for tri in ix.chunks_exact(3) {
                let v: [[f32; 3]; 3] = core::array::from_fn(|i| {
                    let q = dreh(p[tri[i] as usize]);
                    [(q[0] - lo[0]) * s + 10.0, h as f32 - ((q[1] - lo[1]) * s + 10.0), q[2]]
                });
                let nn: [[f32; 3]; 3] = core::array::from_fn(|i| n[tri[i] as usize]);
                let area = (v[1][0] - v[0][0]) * (v[2][1] - v[0][1]) - (v[2][0] - v[0][0]) * (v[1][1] - v[0][1]);
                if area.abs() < 1e-9 {
                    continue;
                }
                let x0 = v.iter().map(|q| q[0]).fold(f32::MAX, f32::min).max(0.0) as usize;
                let x1 = (v.iter().map(|q| q[0]).fold(f32::MIN, f32::max) as usize + 1).min(w - 1);
                let y0 = v.iter().map(|q| q[1]).fold(f32::MAX, f32::min).max(0.0) as usize;
                let y1 = (v.iter().map(|q| q[1]).fold(f32::MIN, f32::max) as usize + 1).min(h - 1);
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                        let b0 = ((v[1][0] - fx) * (v[2][1] - fy) - (v[2][0] - fx) * (v[1][1] - fy)) / area;
                        let b1 = ((v[2][0] - fx) * (v[0][1] - fy) - (v[0][0] - fx) * (v[2][1] - fy)) / area;
                        let b2 = 1.0 - b0 - b1;
                        if b0 < 0.0 || b1 < 0.0 || b2 < 0.0 {
                            continue;
                        }
                        let zz = b0 * v[0][2] + b1 * v[1][2] + b2 * v[2][2];
                        // (the camera looks along -z of the turned frame: nearer is larger z)
                        if zz <= z[y * w + x] {
                            continue;
                        }
                        z[y * w + x] = zz;
                        let nv: [f32; 3] = core::array::from_fn(|c| b0 * nn[0][c] + b1 * nn[1][c] + b2 * nn[2][c]);
                        let l = pc::sqrtf(nv[0] * nv[0] + nv[1] * nv[1] + nv[2] * nv[2]).max(1e-6);
                        let dl = ((nv[0] * licht[0] + nv[1] * licht[1] + nv[2] * licht[2]) / l).abs();
                        let c = (40.0 + 215.0 * dl) as u8;
                        px[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&[c, c, c, 255]);
                    }
                }
            }
        }
        tafeln.push(px);
    }
    let diff: Vec<u8> = tafeln[0].chunks_exact(4).zip(tafeln[1].chunks_exact(4)).flat_map(|(a, b)| {
        let d = ((a[0] as i32 - b[0] as i32).unsigned_abs() * 8).min(255) as u8;
        [d, d / 2, 0, 255]
    }).collect();
    tafeln.push(diff);
    let ww = w * 3;
    let mut all = vec![0u8; ww * h * 4];
    for (i, t) in tafeln.iter().enumerate() {
        for y in 0..h {
            all[(y * ww + i * w) * 4..(y * ww + i * w + w) * 4].copy_from_slice(&t[y * w * 4..(y + 1) * w * 4]);
        }
    }
    write_whole(pfad, &crate::bild::png(&all, ww as u32, h as u32))
}

/// modeltool --platte MODE ...: 0, 2 what is wrong
pub fn command(args: &[String]) -> i32 {
    let mode = arg(args, "--platte").unwrap_or("");
    let rest: Vec<&str> = args.iter().skip_while(|a| *a != "--platte").skip(2).take_while(|a| !a.starts_with("--")).map(|s| s.as_str()).collect();
    let r = match mode {
        "zeit" => rest.first().ok_or_else(|| String::from("--platte zeit LISTE")).and_then(|l| zeit(l, args)),
        "netz" => netz(&rest, args),
        "tex" => crate::platte_tex::tex(&rest, args),
        "uni" => crate::platte_tex::uni(&rest, args),
        _ => Err(String::from("--platte zeit|netz|tex|uni")),
    };
    match r {
        Ok(()) => 0,
        Err(e) => {
            out(&format!("modeltool: {e}\n"));
            2
        }
    }
}
