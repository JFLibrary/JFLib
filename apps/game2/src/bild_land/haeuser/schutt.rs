// bild_land/haeuser/schutt -- rubble as it looks: indoors (truemmer.rs) and out in the streets (schuttnetz.rs) the same
//
//   farbe       the ground of it: mortar dust, broken brick, concrete .. by what fell (auflage::Schuttart)
//   decke       a stretch of it: a surface with lumps, never even, its colours in patches, single things on it; it runs out where it is no higher than nothing
//   brocken     one of those things: a brick, a piece of a wall with its plaster, a slab, a beam, tiles, sheet metal
//   scholle     a broken off piece of a slab or a wall with an uneven rim
//   Haufen      what lies in a broken building: as much as its sheets lost, where it came down
//
// All of it from numbers of the place: the same each time.

use alloc::vec::Vec;

use game2_core::zerstoerung::auflage::Schuttart;
use landstrich::aufbau::{Bauart, Fuell, Rolle};
use landstrich::typen::merkmal;

use super::bruch::Lage as _;
use super::farben::{self, Fach};
use super::form::{einheit, kreuz, mal, minus, plus, punkt, wuerfel, wurzel, Bauplatz, Muster, V};
use super::schnitt::{Blaetter, Feld, P2, RISS, WEG};
use super::stoffe::{self, BALKEN, BETON, GLATT, PUTZ, ZIEGEL};
use crate::bild_land::schuttstoffe as st;
use crate::bild_land::Stoff;
use crate::bild_weite::Netz;

/// a broken off piece of a slab or a wall: o its middle, a and b half its sides, c half its thickness (its outer face looks to c); its rim is uneven
pub fn scholle(bp: &mut Bauplatz, o: V, a: V, b: V, c: V, (stoff, aussen, bruch): (Stoff, Fach, Fach), salz: u32) {
    // (eight places round it)
    let ecke = |i: usize| -> (f32, f32) {
        const E: [(f32, f32); 8] = [(-1.0, -1.0), (-0.1, -1.0), (1.0, -1.0), (1.0, 0.1), (1.0, 1.0), (0.1, 1.0), (-1.0, 1.0), (-1.0, -0.1)];
        let k = 0.74 + 0.30 * wuerfel(salz ^ 0x6B, i as u32);
        (E[i].0 * k, E[i].1 * k)
    };
    let p = |i: usize, s: f32| { let (u, v) = ecke(i % 8); [0, 1, 2].map(|k| o[k] + a[k] * u + b[k] * v + c[k] * s) };
    let (la, lb) = (wurzel(punkt(a, a)), wurzel(punkt(b, b)));
    let q: Vec<P2> = (0..8).map(|i| { let (u, v) = ecke(i); [u * la + 4.0, v * lb + 4.0] }).collect();
    let n = einheit(c);
    for s in [1.0f32, -1.0] {
        let v: Vec<V> = (0..8).map(|i| p(i, s)).collect();
        bp.wand(stoff, Muster::Meter(aussen), &v, mal(n, s), &q);
    }
    let dick = 2.0 * wurzel(punkt(c, c));
    for i in 0..8 {
        let (u, v) = (ecke(i), ecke((i + 1) % 8));
        let m = [0, 1, 2].map(|k| a[k] * (u.0 + v.0) + b[k] * (u.1 + v.1));
        let d = [p(i, 1.0), p(i + 1, 1.0), p(i + 1, -1.0), p(i, -1.0)];
        let l = { let e = minus(d[1], d[0]); wurzel(punkt(e, e)) };
        bp.wand(stoff, Muster::Meter(bruch), &d, einheit(m), &[[0.0, 8.0], [l, 8.0], [l, 8.0 - dick], [0.0, 8.0 - dick]]);
    }
}

/// what the ground of the rubble looks like: `r` 0 .. 1 from patch to patch
pub fn farbe(was: Schuttart, brand: bool, r: f32) -> Fach {
    use Schuttart as A;
    if brand {
        return if r < 0.40 { farben::KIES } else if r < 0.60 { farben::PUTZ_STAUB } else if r < 0.985 { farben::SCHUTT } else { farben::RUSS };
    }
    match was {
        A::Ziegel => if r < 0.40 { farben::PUTZ_STAUB } else if r < 0.72 { farben::SCHUTT } else { farben::ZIEGEL_STAUB },
        A::Stein => if r < 0.6 { farben::STEIN } else { farben::SCHUTT },
        A::Beton => if r < 0.6 { farben::KIES } else { farben::BETON_DUNKEL },
        A::Holz => if r < 0.5 { farben::LEHM } else { farben::SCHUTT },
        A::Blech => farben::GRAU,
        A::Erde => farben::ERDREICH,
    }
}

/// a stretch of rubble
pub struct Decke<'a> {
    /// from, to: whole metres of the region
    pub von: [i32; 2],
    pub bis: [i32; 2],
    /// how far its corners are from each other (m; half a metre near by)
    pub je: f64,
    /// how high it lies at a place (nothing or less: none there), what fell there, the ground under it
    pub hoch: &'a dyn Fn(f64, f64) -> f32,
    pub art: &'a dyn Fn(f64, f64) -> Schuttart,
    pub boden: &'a dyn Fn(f64, f64) -> f64,
    pub brand: bool,
    /// how many things lie on it (1: as near by, 0: none), how many single bricks and lumps on a square metre
    pub viele: f32,
    pub korn: f32,
    pub salz: u32,
}

/// no edge of the rubble right before one is longer (m)
const LANG: f32 = 0.85;

/// how far it goes up and down where it lies `w` high (m)
pub fn unruhe(x: f32, z: f32, w: f32, salz: u32) -> f32 {
    let r = landstrich::aufbau::rauschen(x, z, 0.9, salz) - 0.5 + 0.8 * (landstrich::aufbau::rauschen(x, z, 2.3, salz ^ 0x31) - 0.5);
    r * (0.10 + 0.34 * w).min(0.50)
}

pub fn decke(bp: &mut Bauplatz, d: &Decke) {
    let (x0, z0) = (d.von[0] as f64, d.von[1] as f64);
    let (nx, nz) = ((((d.bis[0] - d.von[0]) as f64 / d.je) as usize + 1), (((d.bis[1] - d.von[1]) as f64 / d.je) as usize + 1));
    let um = bp.um;
    let salz = d.salz;
    // (no rows: each corner a little beside its place, but for the outer ones)
    let ort = |i: usize, k: usize| {
        let (mut a, mut b) = (i as f64, k as f64);
        if i > 0 && k > 0 && i < nx && k < nz {
            let n = (k * (nx + 1) + i) as u32;
            a += 0.56 * (wuerfel(salz ^ 0x3D, n) as f64 - 0.5);
            b += 0.56 * (wuerfel(salz ^ 0x5B, n) as f64 - 0.5);
        }
        (x0 + a * d.je, z0 + b * d.je)
    };
    let mut h = Vec::with_capacity((nx + 1) * (nz + 1));
    for k in 0..=nz {
        for i in 0..=nx {
            let (x, z) = ort(i, k);
            let w = (d.hoch)(x, z);
            // (no even heap: lumps of half a metre, more where it lies high)
            let r = unruhe((x - x0) as f32, (z - z0) as f32, w, salz) + (if d.je < 1.0 { 0.75 } else { 0.30 }) * (wuerfel(salz ^ 0x99, (k * (nx + 1) + i) as u32) - 0.5) * (0.10 + 0.28 * w).min(0.42);
            h.push(if w > 0.02 { (w + r).max(0.02) } else { w.min(0.0) - 0.06 });
        }
    }
    let nr = |i: usize, k: usize| k * (nx + 1) + i;
    let p = |i: usize, k: usize| -> V { let (x, z) = ort(i, k); [(x - um[0]) as f32, (d.boden)(x, z) as f32 + h[nr(i, k)], (z - um[1]) as f32] };
    // (large cells: no chessboard)
    let bunt = if d.je > 2.0 { 0.45 } else { 1.0 };
    // (a corner once for every colour that meets there: between two fields of the picture lie the others)
    let mut nummer: Vec<Vec<(Fach, u32)>> = alloc::vec![Vec::new(); h.len()];
    let mut nah: alloc::collections::BTreeMap<(u8, usize, usize), u32> = Default::default();
    for k in 0..nz {
        for i in 0..nx {
            let q = [(i, k), (i + 1, k), (i + 1, k + 1), (i, k + 1)];
            if q.iter().all(|q| h[nr(q.0, q.1)] <= 0.0) {
                continue;
            }
            let (x, z) = ort(i, k);
            let r = landstrich::aufbau::rauschen((x - x0) as f32, (z - z0) as f32, 2.1, salz ^ 0x17);
            let f = farbe((d.art)(x + 0.5 * d.je, z + 0.5 * d.je), d.brand, ((1.6 * (r - 0.5) + 0.3 * (wuerfel(salz ^ 0x71, nr(i, k) as u32) - 0.5)) * bunt + 0.5).clamp(0.0, 0.99));
            if d.je < 1.0 {
                // ---- near by the same pictures of what lies there as outside (schuttstoffe.rs)
                let hell = 0.5 + 0.8 * (r - 0.5) + 0.6 * (landstrich::aufbau::rauschen((x - x0) as f32, (z - z0) as f32, 0.9, salz ^ 0x18) - 0.5);
                let stoff = st::stoff((d.art)(x + 0.5 * d.je, z + 0.5 * d.je), d.brand, hell);
                let netz = bp.netz(stoff);
                // (steep ones have it from the side: schuttstoffe::seite)
                let mut ecke = |netz: &mut Netz, (a, b): (usize, usize), seite: usize| {
                    let n = nr(a, b);
                    let da = nah.entry((stoff.1, n, seite)).or_insert(u32::MAX);
                    if *da == u32::MAX {
                        *da = netz.0.len() as u32;
                        let g = |a: usize, b: usize| p(a.min(nx), b.min(nz));
                        let nn = einheit(kreuz(minus(g(a, b + 1), g(a, b.saturating_sub(1))), minus(g(a + 1, b), g(a.saturating_sub(1), b))));
                        let o = p(a, b);
                        netz.0.push(o);
                        netz.1.push(if nn[1] < 0.0 { mal(nn, -1.0) } else { nn });
                        netz.2.push(st::lage(o, seite));
                    }
                    *da
                };
                let (a, b) = ((h[nr(i, k)] - h[nr(i + 1, k + 1)]).abs(), (h[nr(i + 1, k)] - h[nr(i, k + 1)]).abs());
                let dreiecke: [[usize; 3]; 2] = if a < b { [[0, 2, 1], [0, 3, 2]] } else { [[0, 3, 1], [1, 3, 2]] };
                for d in dreiecke {
                    let e = d.map(|n| p(q[n].0, q[n].1));
                    let schief = |e: &[V; 3]| kreuz(minus(e[1], e[0]), minus(e[2], e[0]));
                    let seite = |n: V| st::seite(physics::Vec3::new(n[0] as f64, n[1] as f64, n[2] as f64));
                    let laengste = |e: &[V; 3]| {
                        let l = [0, 1, 2].map(|k| { let d = minus(e[(k + 1) % 3], e[k]); punkt(d, d) });
                        let k = if l[0] >= l[1] && l[0] >= l[2] { 0 } else if l[1] >= l[2] { 1 } else { 2 };
                        (k, l[k])
                    };
                    if laengste(&e).1 <= LANG * LANG {
                        let i = d.map(|n| ecke(netz, q[n], seite(schief(&e))));
                        netz.3.extend(i);
                        continue;
                    }
                    // ---- where it goes down steeply, off a floor to the ground: no curtain of long strips, steps of stones.  An edge too long is parted at
                    // one place, whichever of its two sides it is looked at from
                    let mut offen = alloc::vec![e];
                    while let Some(e) = offen.pop() {
                        let (k, l) = laengste(&e);
                        if l > LANG * LANG && offen.len() < 40 {
                            let (a, b, c) = (e[k], e[(k + 1) % 3], e[(k + 2) % 3]);
                            let m = [0, 1, 2].map(|k| 0.5 * (a[k] + b[k]));
                            let zahl = |k: usize, mal: u32| ((m[k] * 200.0) as i32 as u32).wrapping_mul(mal);
                            let neben = |k: u32| wuerfel(salz ^ k, zahl(0, 0x9E37_79B9) ^ zahl(1, 0x85EB_CA6B) ^ zahl(2, 0xC2B2_AE35)) - 0.5;
                            let m = [m[0] + 0.34 * neben(0xA1), m[1] + 0.20 * neben(0xA2), m[2] + 0.34 * neben(0xA3)];
                            offen.push([a, m, c]);
                            offen.push([m, b, c]);
                            continue;
                        }
                        let n = einheit(schief(&e));
                        let n = if n[1] < 0.0 { mal(n, -1.0) } else { n };
                        let da = netz.0.len() as u32;
                        for o in e {
                            netz.0.push(o);
                            netz.1.push(n);
                            netz.2.push(st::lage(o, seite(n)));
                        }
                        netz.3.extend([da, da + 1, da + 2]);
                    }
                }
                continue;
            }
            let netz = bp.netz(stoffe::TRUEMMER);
            let e = q.map(|(a, b)| {
                let n = nr(a, b);
                if let Some(q) = nummer[n].iter().find(|q| q.0 == f) {
                    return q.1;
                }
                let da = netz.0.len() as u32;
                nummer[n].push((f, da));
                let g = |a: usize, b: usize| p(a.min(nx), b.min(nz));
                let (dx, dz) = (minus(g(a + 1, b), g(a.saturating_sub(1), b)), minus(g(a, b + 1), g(a, b.saturating_sub(1))));
                let nn = einheit(kreuz(dz, dx));
                netz.0.push(p(a, b));
                netz.1.push(if nn[1] < 0.0 { mal(nn, -1.0) } else { nn });
                // (its field is 4.5 m broad: turned back and forth)
                let v = (b as f64 * d.je) as f32;
                let v = v - (v / 9.0) as i32 as f32 * 9.0;
                netz.2.push(f.an((a as f64 * d.je) as f32 + 20.0, if v > 4.5 { 9.0 - v } else { v }));
                da
            });
            // (over the shorter diagonal)
            let (a, b) = ((h[nr(i, k)] - h[nr(i + 1, k + 1)]).abs(), (h[nr(i + 1, k)] - h[nr(i, k + 1)]).abs());
            if a < b { netz.3.extend([e[0], e[2], e[1], e[0], e[3], e[2]]) } else { netz.3.extend([e[0], e[3], e[1], e[1], e[3], e[2]]) }
        }
    }
    // ---- what lies on it
    if d.viele <= 0.0 {
        return;
    }
    for k in 0..(d.bis[1] - d.von[1]) {
        for i in 0..(d.bis[0] - d.von[0]) {
            let (x, z) = (x0 + i as f64 + 0.5, z0 + k as f64 + 0.5);
            let w = (d.hoch)(x, z);
            // (beside it single bricks lie on the ground)
            let rand = w < 0.04 && [(1.2, 0.0), (-1.2, 0.0), (0.0, 1.2), (0.0, -1.2)].iter().any(|d2| (d.hoch)(x + d2.0, z + d2.1) > 0.10);
            if w < 0.04 && !rand || w < -0.05 {
                continue;
            }
            let s = salz ^ ((k * 977 + i) as u32).wrapping_mul(0x85EB_CA6B);
            let was = (d.art)(x, z);
            // ---- single bricks, tiles, lumps of mortar: everywhere, a thing of a few corners each
            {
                let zahl = (d.korn * if rand { 0.45 } else { 0.55 + 0.6 * landstrich::aufbau::rauschen(i as f32, k as f32, 2.6, salz ^ 0x2F) } + wuerfel(s ^ 0xB1C4, 5000)) as u32;
                for m in 0..zahl {
                    let r = |q: u32| wuerfel(s ^ 0xB1C4, 12 * m + q);
                    let (px, pz) = (x + 1.2 * r(0) as f64 - 0.6, z + 1.2 * r(1) as f64 - 0.6);
                    let auf = (d.hoch)(px, pz);
                    if auf < -0.05 {
                        continue;
                    }
                    let auf = if auf > 0.02 { (auf + unruhe((px - x0) as f32, (pz - z0) as f32, auf, salz)).max(0.0) } else { 0.0 };
                    korn(bp, [(px - um[0]) as f32, (d.boden)(px, pz) as f32 + auf + 0.03, (pz - um[1]) as f32], was, d.brand, s ^ m.wrapping_mul(0x51ED_270B));
                }
            }
            let viele = (if rand { 1.4 } else { 0.9 + 3.2 * w.min(1.0) } * d.viele + wuerfel(s, 0)) as u32;
            for m in 0..viele {
                let r = |q: u32| wuerfel(s, 20 + 16 * m + q);
                let (px, pz) = (x + r(0) as f64 - 0.5, z + r(1) as f64 - 0.5);
                let auf = (d.hoch)(px, pz);
                let auf = if auf > 0.02 { (auf + unruhe((px - x0) as f32, (pz - z0) as f32, auf, salz)).max(0.0) } else if auf < -0.05 { continue } else { 0.0 };
                brocken(bp, [(px - um[0]) as f32, (d.boden)(px, pz) as f32 + auf, (pz - um[1]) as f32], was, d.brand, s ^ m.wrapping_mul(0x9E37_79B9), w);
            }
        }
    }
}

/// the smallest thing on it: a brick, half of one, a tile, a lump of mortar, a stub of wood; its under side is not there (20 corners)
pub fn korn(bp: &mut Bauplatz, o: V, was: Schuttart, brand: bool, salz: u32) {
    let r = |q: u32| wuerfel(salz, q);
    let (s, c) = landstrich::math::sin_cos(6.3 * r(0));
    let (k, l) = (1.1 * (r(1) - 0.5), 0.8 * (r(2) - 0.5));
    let (u, v) = (einheit([c, k, s]), einheit([-s, l, c]));
    let n = einheit(kreuz(v, u));
    let (g, f) = match was {
        Schuttart::Holz => ([0.10 + 0.22 * r(3), 0.03, 0.02], if brand || r(4) < 0.3 { farben::RUSS } else { farben::HOLZ_DUNKEL }),
        Schuttart::Beton => ([0.05 + 0.09 * r(3), 0.05 + 0.05 * r(5), 0.03 + 0.03 * r(6)], if r(4) < 0.7 { farben::BETON } else { farben::KIES }),
        Schuttart::Stein => ([0.06 + 0.09 * r(3), 0.05 + 0.05 * r(5), 0.03 + 0.04 * r(6)], farben::STEIN),
        Schuttart::Blech => ([0.08 + 0.16 * r(3), 0.05 + 0.08 * r(5), 0.004], if r(4) < 0.5 { farben::ROST } else { farben::GRAU }),
        Schuttart::Erde => ([0.05 + 0.06 * r(3), 0.05, 0.03], farben::ERDREICH),
        // (a brick is 24 x 11.5 x 7 cm)
        Schuttart::Ziegel if r(4) < 0.62 => ([if r(3) < 0.5 { 0.12 } else { 0.065 }, 0.058, 0.035], if brand && r(5) < 0.25 { farben::RUSS } else if r(6) < 0.5 { farben::ZIEGEL_STAUB } else { farben::KAMIN }),
        Schuttart::Ziegel => ([0.04 + 0.08 * r(3), 0.04 + 0.05 * r(5), 0.02 + 0.03 * r(6)], farben::PUTZ_STAUB),
    };
    // (now and then a lump of several)
    let g = if r(7) < 0.16 && !matches!(was, Schuttart::Blech | Schuttart::Holz) { g.map(|v| v * (1.5 + 1.1 * r(8))) } else { g };
    let e = |p: f32, q: f32, h: f32| [0, 1, 2].map(|i| o[i] + u[i] * p * g[0] + v[i] * q * g[1] + n[i] * h * g[2]);
    let uv = [[0.0; 2]; 4];
    let hoch = if n[1] < 0.0 { -1.0f32 } else { 1.0 };
    bp.wand(GLATT, Muster::Farbe(f), &[e(-1.0, -1.0, hoch), e(1.0, -1.0, hoch), e(1.0, 1.0, hoch), e(-1.0, 1.0, hoch)], mal(n, hoch), &uv);
    for d in [1.0f32, -1.0] {
        bp.wand(GLATT, Muster::Farbe(f), &[e(d, -1.0, -1.0), e(d, 1.0, -1.0), e(d, 1.0, 1.0), e(d, -1.0, 1.0)], mal(u, d), &uv);
        bp.wand(GLATT, Muster::Farbe(f), &[e(-1.0, d, -1.0), e(1.0, d, -1.0), e(1.0, d, 1.0), e(-1.0, d, 1.0)], mal(v, d), &uv);
    }
}

/// what lies in a broken building, by square metres
pub struct Haufen<'a> {
    bl: &'a Blaetter<'a>,
    /// where its first value is (the picture's places)
    null: [i32; 2],
    n: [usize; 2],
    /// how high, how much of it by kinds (Schuttart)
    hoch: Vec<f32>,
    art: Vec<Schuttart>,
    /// its corners' distance: it keeps so far from walls that stand
    je: f32,
}

impl<'a> Haufen<'a> {
    /// None: next to nothing fell
    pub fn von(bl: &'a Blaetter<'a>, je: f32) -> Option<Haufen<'a>> {
        let w = bl.w;
        const RAND: i32 = 6;
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for t in w.trakte.iter().filter(|t| t.ab < 0.05) {
            for e in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let q = t.ecke(e.0, e.1);
                let q = [bl.null[0] + q.0, bl.null[2] + q.1];
                (lo, hi) = ([lo[0].min(q[0]), lo[1].min(q[1])], [hi[0].max(q[0]), hi[1].max(q[1])]);
            }
        }
        if lo[0] > hi[0] {
            return None;
        }
        let null = lo.map(|v| ganz(v as f64) - RAND);
        let n = [0, 1].map(|k| (ganz(hi[k] as f64) + RAND - null[k]) as usize + 1);
        let mut menge = alloc::vec![[0.0f32; 6]; n[0] * n[1]];
        let decken: Vec<&super::schnitt::Blatt> = bl.v.iter().filter(|b| b.t.rolle == Rolle::Decke && b.e.n[1].abs() > 0.9).collect();
        let mut summe = 0.0f32;
        for b in &bl.v {
            let dick = b.t.dick[0] + b.t.dick[1];
            let (dick, was) = match (b.t.rolle, b.t.bauart) {
                (Rolle::Dach, Bauart::Beton) | (Rolle::Decke, Bauart::Beton) => (dick.min(0.24), Schuttart::Beton),
                (Rolle::Dach, Bauart::Blech) => (0.03, Schuttart::Blech),
                (Rolle::Dach, _) => (0.10, if b.t.erste & 1 == 0 { Schuttart::Ziegel } else { Schuttart::Holz }),
                (Rolle::Decke, _) => (0.10, Schuttart::Holz),
                (_, Bauart::Beton) => (dick, Schuttart::Beton),
                (_, Bauart::Stein) => (dick, Schuttart::Stein),
                (_, Bauart::Holz) => (0.5 * dick, Schuttart::Holz),
                (_, Bauart::Blech | Bauart::Glasbau) => (0.03, Schuttart::Blech),
                _ => (dick, Schuttart::Ziegel),
            };
            let (lx, ly) = (w.a.linien_x(&b.t), w.a.linien_y(&b.t));
            for j in 0..b.t.nv() {
                for i in 0..b.t.nu() {
                    let k = b.t.nr(i, j);
                    if w.a.fuell[k] != Fuell::Stoff || w.stand[k] < WEG {
                        continue;
                    }
                    let m = w.a.mitte(&b.t, i, j);
                    let p = b.e.p(m[0], m[1], -0.5 * dick);
                    // (it lies on the next floor that still is there)
                    if decken.iter().any(|q| {
                        let d = minus(p, q.e.o);
                        let (x, y) = (punkt(d, q.e.u), punkt(d, q.e.v));
                        q.e.o[1] < p[1] - 0.3 && x > 0.0 && y > 0.0 && x < q.l[0] && y < q.l[1] && !q.kern.weg(x, y)
                    }) {
                        continue;
                    }
                    // (loose it takes a third more room; a third of it lands before the walls)
                    let v = (lx[i + 1] - lx[i]) * (ly[j + 1] - ly[j]) * dick * 1.35 * 0.67;
                    summe += v;
                    let r = (1.2 + 0.13 * (p[1] - bl.null[1])).clamp(1.3, 2.6);
                    let (gx, gz) = (p[0] - null[0] as f32, p[2] - null[1] as f32);
                    let mut felder = [(0usize, 0.0f32); 49];
                    let (mut zahl, mut gewicht) = (0usize, 0.0f32);
                    let (i0, i1) = (((gx - r).max(0.0) as usize).min(n[0] - 1), ((gx + r) as usize).min(n[0] - 1));
                    let (k0, k1) = (((gz - r).max(0.0) as usize).min(n[1] - 1), ((gz + r) as usize).min(n[1] - 1));
                    for z in k0..=k1 {
                        for x in i0..=i1 {
                            let (dx, dz) = (x as f32 - gx, z as f32 - gz);
                            let g = 1.0 - (dx * dx + dz * dz) / (r * r);
                            if g > 0.0 && zahl < 49 {
                                felder[zahl] = (z * n[0] + x, g);
                                (zahl, gewicht) = (zahl + 1, gewicht + g);
                            }
                        }
                    }
                    for f in &felder[..zahl] {
                        menge[f.0][was as usize] += v * f.1 / gewicht;
                    }
                }
            }
        }
        if summe < 0.15 {
            return None;
        }
        const ALLE: [Schuttart; 6] = [Schuttart::Erde, Schuttart::Ziegel, Schuttart::Stein, Schuttart::Beton, Schuttart::Holz, Schuttart::Blech];
        let art = menge.iter().map(|m| ALLE[(0..6).max_by(|a, b| m[*a].total_cmp(&m[*b])).unwrap_or(1)]).collect();
        // ---- it slides: no heap is steeper than it can be (zerstoerung/schutt.rs has the same slope), and where a wall is gone it comes out into the street
        let mut h = Haufen { bl, null, n, hoch: menge.iter().map(|m| m.iter().sum::<f32>()).collect(), art, je };
        let ort = |x: usize, z: usize| ((null[0] + x as i32) as f32, (null[1] + z as i32) as f32);
        let drin: Vec<bool> = (0..n[0] * n[1]).map(|k| { let p = ort(k % n[0], k / n[0]); h.aussen(p.0, p.1) < 0.0 }).collect();
        let mut wege: Vec<(usize, usize)> = Vec::new();
        for z in 0..n[1] {
            for x in 0..n[0] {
                let k = z * n[0] + x;
                let p = ort(x, z);
                for (nk, q, da) in [(k + 1, (p.0 + 0.5, p.1), x + 1 < n[0]), (k + n[0], (p.0, p.1 + 0.5), z + 1 < n[1])] {
                    if da && (drin[k] == drin[nk] || h.frei(q.0, q.1, 0.55)) {
                        wege.push((k, nk));
                    }
                }
            }
        }
        const STEIL: f32 = 0.60;
        for _ in 0..80 {
            let mut ruhig = true;
            for (a, b) in &wege {
                let d = h.hoch[*a] - h.hoch[*b];
                if d.abs() > STEIL + 0.02 {
                    let m = 0.35 * (d - STEIL * d.signum());
                    h.hoch[*a] -= m;
                    h.hoch[*b] += m;
                    ruhig = false;
                }
            }
            if ruhig {
                break;
            }
        }
        // (what it is there: of what came from beside it)
        for _ in 0..4 {
            for (a, b) in &wege {
                for (a, b) in [(*a, *b), (*b, *a)] {
                    if menge[a].iter().sum::<f32>() < 0.01 && h.hoch[a] > 0.02 && menge[b].iter().sum::<f32>() >= 0.01 {
                        h.art[a] = h.art[b];
                        menge[a] = menge[b];
                    }
                }
            }
        }
        Some(h)
    }

    /// how far outside of the building a place is (below 0: inside)
    fn aussen(&self, x: f32, z: f32) -> f32 {
        let (dx, dz) = (x - self.bl.null[0], z - self.bl.null[2]);
        let mut aussen = f32::MAX;
        for t in self.bl.w.trakte.iter().filter(|t| t.ab < 0.05 && t.geschosse > 0) {
            let (u, v) = t.innen(dx, dz);
            let d = if t.hat(merkmal::RUND) { wurzel(u * u + v * v) - 0.5 * t.breit.min(t.tief) } else { (u.abs() - 0.5 * t.breit).max(v.abs() - 0.5 * t.tief) };
            aussen = aussen.min(d);
        }
        aussen
    }

    /// is there no wall that stands at a place, or up to `nah` beside it
    fn frei(&self, x: f32, z: f32, nah: f32) -> bool {
        let p = [x, self.bl.null[1] + 0.35, z];
        let mut frei = true;
        for b in self.bl.v.iter().filter(|b| b.t.rolle == Rolle::Aussen && b.e.n[1].abs() < 0.3) {
            let d = minus(p, b.e.o);
            let (q, y, h) = (punkt(d, b.e.u), punkt(d, b.e.v), punkt(d, b.e.n));
            let dick = b.t.dick[0] + b.t.dick[1];
            if q < -0.3 || q > b.l[0] + 0.3 || y > b.l[1] || h < -dick - 2.0 * nah || h > 2.0 {
                continue;
            }
            let q = q.clamp(0.05, b.l[0] - 0.05);
            // (a stump lower than the heap is buried in it; a wall that never was there holds nothing)
            let steht = |x: f32, y: f32| {
                let (i, j) = b.kern.kachel(x, y);
                let k = b.t.nr(i, j);
                match self.bl.w.a.fuell[k] { Fuell::Stoff => b.kern.feld[j * b.kern.nu + i] == Feld::Da, Fuell::Leer => false, _ => self.bl.w.stand[k] < RISS }
            };
            frei &= !(steht(q, y.max(0.05)) || steht(q, y.max(0.05) + 0.6));
        }
        frei
    }

    fn wert(&self, x: f32, z: f32) -> f32 {
        let (gx, gz) = ((x - self.null[0] as f32).max(0.0), (z - self.null[1] as f32).max(0.0));
        let (i, k) = ((gx as usize).min(self.n[0] - 2), (gz as usize).min(self.n[1] - 2));
        let (a, b) = ((gx - i as f32).min(1.0), (gz - k as f32).min(1.0));
        let h = |i: usize, k: usize| self.hoch[k * self.n[0] + i];
        (h(i, k) * (1.0 - a) + h(i + 1, k) * a) * (1.0 - b) + (h(i, k + 1) * (1.0 - a) + h(i + 1, k + 1) * a) * b
    }

    /// how high it lies at a place of the picture: over the floor inside, over the ground outside; nothing where a wall stands
    pub fn an(&self, x: f32, z: f32) -> f32 {
        // (a corner inside, the next one outside: between them it goes down in the wall)
        let nah = 0.5 * self.je;
        let w = self.wert(x, z);
        let aussen = self.aussen(x, z);
        if aussen < -nah {
            return w;
        }
        if aussen < 2.2 && !self.frei(x, z, nah) {
            return -0.3 - self.je;
        }
        // (its foot is not even)
        if aussen > 0.0 { w - 0.06 - 0.20 * landstrich::aufbau::rauschen(x, z, 0.8, self.bl.w.nr.1) * aussen.min(1.5) } else { w }
    }

    /// all of it into the picture.  `grund`: the ground at a place of the region; `viele`, `korn`: how many things lie on it (Decke)
    pub fn bauen(&self, bp: &mut Bauplatz, grund: &dyn Fn(f64, f64) -> f64, brand: bool, viele: f32, korn: f32) {
        let um = bp.um;
        let hier = |x: f64, z: f64| ((x - um[0]) as f32, (z - um[1]) as f32);
        let (null, n) = (self.null, self.n);
        let boden = self.bl.null[1] as f64;
        let (x0, z0) = (ganz(um[0] + null[0] as f64), ganz(um[1] + null[1] as f64));
        decke(bp, &Decke {
            von: [x0, z0],
            bis: [x0 + n[0] as i32 + 1, z0 + n[1] as i32 + 1],
            je: self.je as f64,
            hoch: &|x, z| { let (a, b) = hier(x, z); self.an(a, b) },
            art: &|x, z| { let (a, b) = hier(x, z); let (i, k) = ((a - null[0] as f32 + 0.5).max(0.0) as usize, (b - null[1] as f32 + 0.5).max(0.0) as usize); self.art[k.min(n[1] - 1) * n[0] + i.min(n[0] - 1)] },
            boden: &|x, z| {
                let (a, b) = hier(x, z);
                let (dx, dz) = (a - self.bl.null[0], b - self.bl.null[2]);
                let drin = self.bl.w.trakte.iter().any(|t| t.ab < 0.05 && t.geschosse > 0 && { let (u, v) = t.innen(dx, dz); u.abs() < 0.5 * t.breit + 0.05 && v.abs() < 0.5 * t.tief + 0.05 });
                if drin { boden + 0.012 } else { grund(x, z).min(boden) }
            },
            brand,
            viele,
            korn,
            salz: self.bl.w.nr.1.wrapping_mul(0x9E37_79B9) ^ self.bl.w.nr.0 as u32,
        });
    }

    /// (from farther off) the larger pieces on it: slabs, pieces of walls, beams, a dozen or two
    pub fn stuecke(&self, bp: &mut Bauplatz, brand: bool) {
        let salz = self.bl.w.nr.1.wrapping_mul(0x9E37_79B9) ^ 0x5C4;
        for k in 0..self.n[1] {
            for i in 0..self.n[0] {
                let s = salz ^ ((k * 131 + i) as u32).wrapping_mul(0x85EB_CA6B);
                let r = |q: u32| wuerfel(s, q);
                let (x, z) = (self.null[0] as f32 + i as f32 + r(0) - 0.5, self.null[1] as f32 + k as f32 + r(1) - 0.5);
                if r(2) > 0.16 {
                    continue;
                }
                let h = self.an(x, z);
                if h < 0.18 {
                    continue;
                }
                let o = [x, self.bl.null[1] + h + 0.05, z];
                let (sn, c) = landstrich::math::sin_cos(6.3 * r(3));
                let kipp = 0.8 * (r(4) - 0.5);
                let (u, v) = ([c, kipp, sn], [-sn, 0.4 * kipp, c]);
                match self.art[k * self.n[0] + i] {
                    Schuttart::Holz => bp.stab(GLATT, if brand { farben::RUSS } else { farben::HOLZ_DUNKEL }, minus(o, mal(u, 1.4)), plus(o, mal(u, 1.4)), 0.18),
                    was => {
                        let g = 0.35 + 0.55 * r(5);
                        let f = match was { Schuttart::Beton => farben::BETON, Schuttart::Stein => farben::STEIN, Schuttart::Blech => farben::ROST, _ if r(6) < 0.45 => farben::PUTZ_STAUB, _ => farben::ZIEGEL_STAUB };
                        bp.kasten_schraeg(GLATT, f, o, mal(u, g), mal(v, 0.6 * g), mal(einheit(kreuz(v, u)), 0.13));
                    }
                }
            }
        }
    }

    /// how much ground it covers (m²)
    pub fn flaeche(&self) -> f32 {
        self.hoch.iter().filter(|h| **h > 0.05).count() as f32
    }

    /// how much lies in it (m³)
    pub fn menge(&self) -> f32 {
        self.hoch.iter().sum()
    }
}

fn ganz(v: f64) -> i32 {
    let i = v as i32;
    if (i as f64) > v { i - 1 } else { i }
}

/// one thing that lies on rubble: o its place on the ground, `dicht` how high the rubble lies there
pub fn brocken(bp: &mut Bauplatz, o: V, was: Schuttart, brand: bool, salz: u32, dicht: f32) {
    use Schuttart as A;
    let r = |q: u32| wuerfel(salz, q);
    let (s, c) = landstrich::math::sin_cos(r(0) * core::f32::consts::TAU);
    let kipp = 0.9 * (r(1) - 0.35);
    let (sk, ck) = landstrich::math::sin_cos(kipp);
    let u = [c * ck, sk, s * ck];
    let v = [-s, 0.0, c];
    let n = kreuz(v, u);
    let n = if n[1] < 0.0 { mal(n, -1.0) } else { n };
    let holz = if brand { farben::RUSS } else if r(12) < 0.4 { farben::HOLZ_DUNKEL } else if r(12) < 0.75 { farben::TUER_BRAUN } else { farben::HOLZ_GRAU };
    let art = r(2);
    let q = |bp: &mut Bauplatz, a: f32, b: f32, h: f32, k: (Stoff, Fach, Fach), auf: f32| scholle(bp, plus(o, [0.0, auf, 0.0]), mal(u, a), mal(v, b), mal(n, h), k, salz);
    match was {
        _ if art < 0.07 && dicht > 0.25 => {
            // (a beam, a rafter: one end in the heap)
            let l = 0.7 + 1.5 * r(3);
            bp.stab(BALKEN, holz, plus(o, mal(u, -l)), plus(o, plus(mal(u, l), [0.0, 0.25 * r(4), 0.0])), 0.10 + 0.07 * r(5));
        }
        A::Ziegel if art < 0.17 => {
            // (what the roof was covered with)
            bp.kasten_schraeg(GLATT, if r(9) < 0.5 { farben::ZIEGEL_STAUB } else { farben::KAMIN }, plus(o, [0.0, 0.03, 0.0]), mal(u, 0.10 + 0.10 * r(6)), mal(v, 0.07 + 0.05 * r(7)), mal(n, 0.008));
        }
        A::Ziegel | A::Stein if art < 0.70 => {
            let staub = if r(9) < 0.65 { farben::ZIEGEL_STAUB } else { farben::KAMIN };
            let k = if was == A::Stein { (stoffe::BRUCH, farben::STEIN, farben::STEIN) } else { (ZIEGEL, staub, staub) };
            // (a brick by itself)
            bp.kasten_schraeg(k.0, k.1, plus(o, [0.0, 0.03, 0.0]), mal(u, 0.12), mal(v, 0.057), mal(n, 0.036));
        }
        A::Ziegel | A::Stein | A::Beton if art < 0.90 || dicht < 0.4 => {
            let g = 0.13 + 0.25 * r(6) * r(7);
            let k = match was { A::Beton => (BETON, farben::BETON, farben::BETON_DUNKEL), A::Stein => (stoffe::BRUCH, farben::STEIN, farben::STEIN), _ => (ZIEGEL, farben::ZIEGEL_STAUB, farben::ZIEGEL_STAUB) };
            q(bp, g, g * (0.6 + 0.4 * r(8)), 0.5 * g, k, 0.3 * g);
        }
        A::Ziegel | A::Stein | A::Beton => {
            // (a piece of a wall with its plaster, of a slab)
            let g = 0.35 + 0.65 * r(6);
            let k = if was == A::Beton { (BETON, farben::BETON, farben::BETON_DUNKEL) } else { (PUTZ, farben::PUTZ_STAUB, farben::ZIEGEL_STAUB) };
            q(bp, g, g * (0.5 + 0.4 * r(8)), if was == A::Beton { 0.09 } else { 0.12 }, k, 0.12);
        }
        A::Holz => {
            let l = 0.3 + 0.8 * r(3);
            bp.stab(if r(5) < 0.4 { BALKEN } else { GLATT }, if r(4) < 0.5 { holz } else if brand { farben::RUSS } else { farben::HOLZ_GRAU }, plus(o, mal(u, -l)), plus(o, mal(u, l)), 0.04 + 0.08 * r(5));
        }
        A::Blech => {
            let g = 0.3 + 0.6 * r(6);
            q(bp, g, 0.6 * g, 0.012, (stoffe::WELLE, farben::STAHL_HELL, farben::ROST), 0.06);
        }
        A::Erde => {
            let g = 0.06 + 0.12 * r(6);
            q(bp, g, 0.8 * g, 0.6 * g, (stoffe::BRUCH, farben::ERDREICH, farben::ERDREICH), 0.02);
        }
    }
}
