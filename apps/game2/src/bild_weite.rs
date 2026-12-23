// bild_weite -- (Munster) the land beyond the training area as one sees it from a jet: woods, fields, meadows, lakes and villages to the horizon
// (game2_core flugplatz.rs says what lies where; here only how it looks)
//
//   neu        the textures of each kind of parcel, the parcels cut out of their raster in squares of 2 km (each square a mesh per kind, so that
//              what is behind the camera costs nothing), far out a coarse ring, the lakes, the roads, the houses of the villages
//   setzen     over the map's own woods a roof of crowns, seen only from above: there the brown ground between the trees would show
//
// The parcels are the cells of the nearest middle (Voronoi): the same the game asks when something flies into them.  A wood stands KRONEN
// high with a wall where it ends; a field lies on the ground, sown in strips, a track round it, at some of its edges a row of trees.  All of it is
// made on every core while the map loads.  Nobody stands on it: near the map's edge its own ground and trees cover where it begins.

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use game2_core::flugplatz::{art, feld, land, stelle, Flur, DOERFER, FLUR_AB, KRONEN, SEEN};
use game2_core::fluss;
use game2_core::munster::{self, hoehe_fern, rausch, stufe, wurf, Gelaende};
use physics::math::{clamp, sincos, sqrt};
use physics::Vec3;
use render3d::{Instance, InstanceId, Material, MaterialId, MeshData, Renderer, Sampling, Scene, TextureData, TextureRef, Transform};
use rt::sync::SpinLock;

/// a square of the parcels, how many of them to each side of the middle; beyond them the coarse ring
const QUADRAT: f64 = 2000.0;
const SEITEN: i64 = 9;
const RING: [f64; 2] = [16_500.0, 36_000.0];
/// texels a side of a parcel's texture
pub(crate) const N: usize = 256;

/// what has a texture: the kinds of parcels, then younger pines, younger broadleaves, the tracks between the fields
pub(crate) const KIEFERN_JUNG: usize = 10;
pub(crate) const LAUB_JUNG: usize = 11;
pub(crate) const WEG: usize = 12;
pub(crate) const BILDER: usize = 13;

pub(crate) type Netz = (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>);
/// an outline: each corner with who lies behind the edge that begins there
pub(crate) type Umriss = Vec<([f64; 2], u32)>;

/// whose parcels they are: the training area's own surroundings, or a region's (bild_landstrich.rs)
pub(crate) trait Boden {
    fn hoehe(&self, x: f64, z: f64) -> f64;
    fn stelle(&self, i: i64, k: i64) -> [f64; 2];
    fn art(&self, i: i64, k: i64) -> Flur;
}

struct Umland;

impl Boden for Umland {
    fn hoehe(&self, x: f64, z: f64) -> f64 {
        hoehe_fern(x, z)
    }

    fn stelle(&self, i: i64, k: i64) -> [f64; 2] {
        stelle(i, k)
    }

    fn art(&self, i: i64, k: i64) -> Flur {
        art(i, k)
    }
}

/// noise that comes back after `p` squares
fn kachel(u: f64, v: f64, p: i64, samen: u64) -> f64 {
    let (x, y) = (u * p as f64, v * p as f64);
    let (i, k) = (x as i64, y as i64);
    let w = |t: f64| t * t * (3.0 - 2.0 * t);
    let (a, b) = (w(x - i as f64), w(y - k as f64));
    let q = |di: i64, dk: i64| wurf((i + di) % p, (k + dk) % p, samen);
    let o = q(0, 0) + (q(1, 0) - q(0, 0)) * a;
    let t = q(0, 1) + (q(1, 1) - q(0, 1)) * a;
    o + (t - o) * b
}

/// how near a place is to the middle of a crown: 1 its top .. 0 the dark between them; which crown
fn kronen(u: f64, v: f64, p: i64, samen: u64) -> (f64, f64) {
    let (x, y) = (u * p as f64, v * p as f64);
    let (i, k) = (x as i64, y as i64);
    let (mut best, mut wer) = (9.0f64, 0.0);
    for dk in -1..=1 {
        for di in -1..=1 {
            let (a, b) = ((i + di).rem_euclid(p), (k + dk).rem_euclid(p));
            let (cx, cy) = ((i + di) as f64 + 0.2 + 0.6 * wurf(a, b, samen), (k + dk) as f64 + 0.2 + 0.6 * wurf(a, b, samen + 1));
            let r = 0.75 + 0.5 * wurf(a, b, samen + 2);
            let d = ((x - cx) * (x - cx) + (y - cy) * (y - cy)) / (r * r);
            if d < best {
                (best, wer) = (d, wurf(a, b, samen + 3));
            }
        }
    }
    (1.0 - sqrt(best).min(1.0), wer)
}

/// the metres a texture covers
fn weite(a: Flur) -> f64 {
    match a {
        Flur::Kiefern => 64.0,
        Flur::Laubwald => 80.0,
        Flur::See => 200.0,
        _ => 48.0,
    }
}

/// one texel of a texture (sRGB 0 .. 1), u along the rows
fn texel(nr: usize, u: f64, v: f64) -> [f64; 3] {
    let grob = kachel(u, v, 6, 11) - 0.5;
    let fein = kachel(u, v, 64, 12) - 0.5;
    let korn = kachel(u, v, 128, 13) - 0.5;
    let reihen = |n: f64| 0.5 + 0.5 * sincos(v * n * core::f64::consts::TAU).1;
    let mal = |c: [f64; 3], k: f64| [c[0] * k, c[1] * k, c[2] * k];
    let misch = |a: [f64; 3], b: [f64; 3], k: f64| [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
    let wald = |p: i64, samen: u64, dunkel: [f64; 3], hell: [f64; 3]| {
        let (h, w) = kronen(u, v, p, samen);
        mal(misch(dunkel, hell, 0.62 * h + 0.38 * w), 0.74 + 0.36 * h + 0.14 * grob + 0.14 * korn)
    };
    let Some(a) = Flur::ALLE.get(nr) else {
        return match nr {
            KIEFERN_JUNG => wald(19, 24, [0.265, 0.335, 0.235], [0.385, 0.460, 0.310]),
            LAUB_JUNG => wald(14, 34, [0.330, 0.400, 0.235], [0.480, 0.530, 0.320]),
            // (sand in two ruts, grass between and beside them)
            _ => mal(misch([0.590, 0.555, 0.440], [0.470, 0.500, 0.330], stufe(-0.10, 0.16, grob + 0.4 * fein)), 0.96 + 0.10 * korn),
        };
    };
    match a {
        Flur::Kiefern => wald(15, 21, [0.215, 0.280, 0.215], [0.330, 0.405, 0.290]),
        Flur::Laubwald => wald(11, 31, [0.275, 0.350, 0.205], [0.430, 0.490, 0.290]),
        Flur::Stoppel => mal([0.710, 0.660, 0.505], 0.94 + 0.10 * grob + 0.08 * fein + 0.07 * korn - 0.06 * reihen(12.0)),
        Flur::Acker => mal([0.540, 0.480, 0.405], 0.94 + 0.16 * grob + 0.08 * fein + 0.08 * korn - 0.06 * reihen(16.0)),
        Flur::Saat => mal([0.445, 0.520, 0.335], 0.94 + 0.14 * grob + 0.08 * fein + 0.08 * korn - 0.08 * stufe(0.86, 0.96, reihen(2.0))),
        Flur::Mais => mal([0.400, 0.465, 0.300], 0.92 + 0.10 * grob + 0.16 * korn - 0.18 * reihen(32.0)),
        Flur::Wiese => mal(misch([0.470, 0.540, 0.355], [0.560, 0.580, 0.400], 0.5 + grob), 0.96 + 0.10 * fein + 0.08 * korn),
        Flur::Heide => mal(misch([0.500, 0.470, 0.365], [0.520, 0.415, 0.455], stufe(-0.16, 0.16, grob + 0.5 * fein)), 0.94 + 0.14 * korn),
        Flur::See => [0.160, 0.215, 0.235],
        Flur::Dorf => mal(misch([0.450, 0.520, 0.340], [0.590, 0.575, 0.520], stufe(0.02, 0.20, grob)), 0.95 + 0.14 * fein + 0.08 * korn),
    }
}

pub(crate) fn textur(a: usize) -> Vec<u8> {
    let mut p = vec![255u8; N * N * 4];
    for y in 0..N {
        for x in 0..N {
            let c = texel(a, (x as f64 + 0.5) / N as f64, (y as f64 + 0.5) / N as f64);
            for k in 0..3 {
                p[(y * N + x) * 4 + k] = (clamp(c[k], 0.0, 1.0) * 255.0 + 0.5) as u8;
            }
        }
    }
    p
}

/// the part of a convex outline where n . p <= d; the cut's edge gets `wer`
fn schneiden(p: &Umriss, n: [f64; 2], d: f64, wer: u32) -> Umriss {
    let mut out = Vec::with_capacity(p.len() + 1);
    for i in 0..p.len() {
        let ((a, ka), (b, _)) = (p[i], p[(i + 1) % p.len()]);
        let (da, db) = (n[0] * a[0] + n[1] * a[1] - d, n[0] * b[0] + n[1] * b[1] - d);
        if da <= 0.0 {
            out.push((a, ka));
        }
        if (da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0) {
            let t = da / (da - db);
            // (going out: the cut begins there; coming in: the old edge goes on)
            out.push(([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t], if da < 0.0 { wer } else { ka }));
        }
    }
    out
}

const NIEMAND: u32 = u32::MAX;
/// the cut along the map's edge
const RAND: u32 = u32::MAX - 1;

/// a parcel's outline, its edges with the number of the neighbour in `nachbarn`
pub(crate) fn umriss(b: &dyn Boden, i: i64, k: i64, nachbarn: &mut Vec<(i64, i64)>) -> Umriss {
    let s = b.stelle(i, k);
    let w = 900.0;
    let mut p = vec![([s[0] - w, s[1] - w], NIEMAND), ([s[0] + w, s[1] - w], NIEMAND), ([s[0] + w, s[1] + w], NIEMAND), ([s[0] - w, s[1] + w], NIEMAND)];
    nachbarn.clear();
    for dk in -2..=2 {
        for di in -2..=2 {
            if (di, dk) == (0, 0) {
                continue;
            }
            let q = b.stelle(i + di, k + dk);
            let d = 0.5 * (q[0] * q[0] + q[1] * q[1] - s[0] * s[0] - s[1] * s[1]);
            nachbarn.push((i + di, k + dk));
            p = schneiden(&p, [q[0] - s[0], q[1] - s[1]], d, nachbarn.len() as u32 - 1);
        }
    }
    p
}

/// what of an outline lies outside the map's square: up to four pieces
pub(crate) fn draussen(p: Umriss, ost: f64) -> Vec<Umriss> {
    let r = FLUR_AB;
    if ost != 0.0 {
        let hin = |p: Umriss, d: f64| -> Umriss { p.into_iter().map(|(q, k)| ([q[0] + d, q[1]], k)).collect() };
        return draussen(hin(p, -ost), 0.0).into_iter().map(|p| hin(p, ost)).collect();
    }
    let alle = |f: &dyn Fn(&[f64; 2]) -> bool| p.iter().all(|q| f(&q.0));
    if alle(&|q| q[0] >= r) || alle(&|q| q[0] <= -r) || alle(&|q| q[1] >= r) || alle(&|q| q[1] <= -r) {
        return vec![p];
    }
    let rechts = schneiden(&p, [-1.0, 0.0], -r, RAND);
    let links = schneiden(&p, [1.0, 0.0], -r, RAND);
    let mitte = schneiden(&schneiden(&p, [1.0, 0.0], r, NIEMAND), [-1.0, 0.0], r, NIEMAND);
    let unten = schneiden(&mitte, [0.0, -1.0], -r, RAND);
    let oben = schneiden(&mitte, [0.0, 1.0], -r, RAND);
    [rechts, links, unten, oben].into_iter().filter(|p| p.len() > 2).collect()
}

/// (water) the river's meadow cut out of an outline: what is left of it, whether it was cut
fn ohne_fluss(p: Umriss) -> (Vec<Umriss>, bool) {
    let (mut x, mut z) = ([f64::MAX, f64::MIN], [f64::MAX, f64::MIN]);
    for (q, _) in &p {
        (x, z) = ([x[0].min(q[0]), x[1].max(q[0])], [z[0].min(q[1]), z[1].max(q[1])]);
    }
    let (mut teile, mut da) = (vec![p], false);
    for w in fluss::NORD.windows(2).chain(fluss::SUED.windows(2)) {
        let (a, b, r) = (w[0], w[1], fluss::AUE);
        if a[0].min(b[0]) - r > x[1] || a[0].max(b[0]) + r < x[0] || a[1].min(b[1]) - r > z[1] || a[1].max(b[1]) + r < z[0] {
            continue;
        }
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let l = sqrt(dx * dx + dz * dz).max(1e-6);
        let (e, q) = ([dx / l, dz / l], [dz / l, -dx / l]);
        let lage = |n: [f64; 2], p: &[f64; 3]| n[0] * p[0] + n[1] * p[1];
        // (its two long sides, then before and behind it: a little longer than the piece is, for the bends)
        let kanten = [(q, lage(q, &a) + r), ([-q[0], -q[1]], r - lage(q, &a)), (e, lage(e, &b) + 9.0), ([-e[0], -e[1]], 9.0 - lage(e, &a))];
        let mut neu = Vec::with_capacity(teile.len() + 3);
        for t in teile {
            if kanten.iter().any(|(n, d)| t.iter().all(|c| n[0] * c.0[0] + n[1] * c.0[1] >= *d)) {
                neu.push(t);
                continue;
            }
            da = true;
            let mut rest = t;
            for (n, d) in kanten {
                let aussen = schneiden(&rest, [-n[0], -n[1]], -d, RAND);
                if aussen.len() > 2 && inhalt(&aussen) > 6.0 {
                    neu.push(aussen);
                }
                rest = schneiden(&rest, n, d, RAND);
                if rest.len() < 3 {
                    break;
                }
            }
        }
        teile = neu;
    }
    (teile, da)
}

/// how large an outline is (m²)
fn inhalt(p: &Umriss) -> f64 {
    let mut s = 0.0;
    for i in 0..p.len() {
        let (a, b) = (p[i].0, p[(i + 1) % p.len()].0);
        s += a[0] * b[1] - a[1] * b[0];
    }
    0.5 * s.abs()
}

/// (water) the river beyond the map's own ground: its meadow, its banks, its water; the bushes along it
fn strom(linie: &[[f64; 3]], samen: i64) -> [Netz; 4] {
    let mut netze: [Netz; 4] = core::array::from_fn(|_| Netz::default());
    // (from where the parcels begin; each piece in two)
    let mut p: Vec<[f64; 3]> = Vec::new();
    for w in linie.windows(2) {
        for t in [0.0, 0.5] {
            let q: [f64; 3] = core::array::from_fn(|k| w[0][k] + (w[1][k] - w[0][k]) * t);
            let v: [f64; 3] = core::array::from_fn(|k| w[0][k] + (w[1][k] - w[0][k]) * (t + 0.5));
            if q[1].abs() >= FLUR_AB {
                p.push(q);
            } else if v[1].abs() > FLUR_AB {
                // (ten metres on it is as high as it stays: before that it lies under the map's own water, bild_wasser.rs)
                for mehr in [0.0, 10.0] {
                    let t = (FLUR_AB + mehr - q[1].abs()) / (v[1].abs() - q[1].abs());
                    p.push(core::array::from_fn(|k| q[k] + (v[k] - q[k]) * t));
                }
            }
        }
    }
    let quer = |s: usize| {
        let (a, b) = (p[s.saturating_sub(1)], p[(s + 1).min(p.len() - 1)]);
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let l = sqrt(dx * dx + dz * dz).max(1e-6);
        [dz / l, -dx / l]
    };
    const W: f64 = fluss::SPIEGEL;
    for s in 0..p.len() {
        let (n, b) = (quer(s), 0.5 * p[s][2]);
        let b = b + 2.5 * (wurf(s as i64, samen, 151) - 0.5);
        let u = if s == 0 { 2.5 } else { 0.0 };
        // meadow, bank, water: so far from the middle, so high (the meadow's edge goes under the parcels')
        let streifen: [(usize, &[(f64, f64)]); 4] = [
            (0, &[(-fluss::AUE - 9.0, W - 0.6), (-fluss::AUE + 1.0, W + 1.15), (-b - 6.0, W + 1.1), (-b - 5.0, W + 0.9)]),
            (0, &[(b + 5.0, W + 0.9), (b + 6.0, W + 1.1), (fluss::AUE - 1.0, W + 1.15), (fluss::AUE + 9.0, W - 0.6)]),
            (1, &[(-b - 5.0, W + 0.9), (-b + 1.5, W - 0.5 - u), (b - 1.5, W - 0.5 - u), (b + 5.0, W + 0.9)]),
            (2, &[(-b - 2.0, W - u), (b + 2.0, W - u)]),
        ];
        for (welches, punkte) in streifen {
            let m = &mut netze[welches];
            // (the meadow has two strips: this one's points begin after the other's)
            for &(q, y) in punkte {
                let (x, z) = (p[s][0] + n[0] * q, p[s][1] + n[1] * q);
                m.0.push([x as f32, y as f32, z as f32]);
                m.1.push([0.0, 1.0, 0.0]);
                m.2.push([(x / 48.0) as f32, (z / 48.0) as f32]);
            }
        }
    }
    for (welches, je, luecke) in [(0, 8u32, 3), (1, 4, 9), (2, 2, 9)] {
        for s in 0..p.len().max(1) as u32 - 1 {
            for e in (0..je - 1).filter(|e| *e != luecke) {
                let i = je * s + e;
                netze[welches].3.extend([i, i + 1, i + je, i + 1, i + je + 1, i + je]);
            }
        }
    }
    // the bushes and trees on its banks, here and there
    for s in 0..p.len().max(1) - 1 {
        for (j, seite) in [-1.0, 1.0].into_iter().enumerate() {
            if wurf(s as i64 / 3, samen + j as i64, 152) < 0.55 {
                let ort = |s: usize| { let (n, d) = (quer(s), seite * (0.5 * p[s][2] + 9.0)); [p[s][0] + n[0] * d, p[s][1] + n[1] * d] };
                baumreihe(&Umland, &mut netze[3], [ort(s), ort(s + 1)], [0.0; 2], samen * 977 + 2 * s as i64 + j as i64);
            }
        }
    }
    for m in &mut netze {
        richten(m);
    }
    netze
}

/// the height of a parcel's surface
fn hoehe(b: &dyn Boden, a: Flur, x: f64, z: f64) -> f64 {
    let h = b.hoehe(x, z);
    if a.wald() {
        // (the crowns: no smooth roof)
        h + KRONEN + 4.5 * (rausch(x, z, 95.0, 91) - 0.5) + 3.0 * (rausch(x, z, 37.0, 92) - 0.5)
    } else {
        h
    }
}

/// a parcel into a mesh: its surface in small faces that follow the land, a wood's wall where its neighbour is none
pub(crate) fn stueck(b: &dyn Boden, m: &mut Netz, a: Flur, p: &Umriss, quer: bool, mitte: [f64; 2], nachbarn: &[(i64, i64)]) {
    let fein: usize = if a.wald() { 4 } else { 2 };
    let c = p.iter().fold([0.0, 0.0], |s, q| [s[0] + q.0[0] / p.len() as f64, s[1] + q.0[1] / p.len() as f64]);
    let w = weite(a);
    let uv = |x: f64, z: f64| {
        // (the rows run along the raster, some across it)
        let (u, v) = (0.951_056_5 * x + 0.309_017 * z, 0.951_056_5 * z - 0.309_017 * x);
        let (u, v) = if quer { (v, -u) } else { (u, v) };
        [(u / w) as f32, (v / w) as f32]
    };
    let punkt = |m: &mut Netz, x: f64, y: f64, z: f64, n: [f32; 3], t: [f32; 2]| -> u32 {
        m.0.push([(x - mitte[0]) as f32, y as f32, (z - mitte[1]) as f32]);
        m.1.push(n);
        m.2.push(t);
        m.0.len() as u32 - 1
    };
    let normale = |x: f64, z: f64| {
        let d = if a.wald() { 14.0 } else { 30.0 };
        let v = Vec3::new(hoehe(b, a, x - d, z) - hoehe(b, a, x + d, z), 2.0 * d, hoehe(b, a, x, z - d) - hoehe(b, a, x, z + d)).normalize_or_zero();
        [v.x as f32, v.y as f32, v.z as f32]
    };
    for i in 0..p.len() {
        let (p0, p1) = (p[i].0, p[(i + 1) % p.len()].0);
        // the triangle from the middle to this edge, in rows
        let mut reihen: Vec<Vec<u32>> = Vec::with_capacity(fein + 1);
        for j in 0..=fein {
            let t = j as f64 / fein as f64;
            let (a0, a1) = ([c[0] + (p0[0] - c[0]) * t, c[1] + (p0[1] - c[1]) * t], [c[0] + (p1[0] - c[0]) * t, c[1] + (p1[1] - c[1]) * t]);
            let mut r = Vec::with_capacity(j + 1);
            for e in 0..=j {
                let s = if j == 0 { 0.0 } else { e as f64 / j as f64 };
                let (x, z) = (a0[0] + (a1[0] - a0[0]) * s, a0[1] + (a1[1] - a0[1]) * s);
                r.push(punkt(m, x, hoehe(b, a, x, z), z, normale(x, z), uv(x, z)));
            }
            reihen.push(r);
        }
        for j in 0..fein {
            let (o, u) = (&reihen[j], &reihen[j + 1]);
            for e in 0..=j {
                m.3.extend([o[e], u[e + 1], u[e]]);
                if e < j {
                    m.3.extend([o[e], o[e + 1], u[e + 1]]);
                }
            }
        }
        // ---- the wood's edge
        let k = p[i].1;
        let wand = a.wald() && k != NIEMAND && (k == RAND || nachbarn.get(k as usize).is_none_or(|n| !b.art(n.0, n.1).wald()));
        if !wand {
            continue;
        }
        let (dx, dz) = (p1[0] - p0[0], p1[1] - p0[1]);
        let l = sqrt(dx * dx + dz * dz).max(1e-6);
        // (looking out of the parcel, a little up: the light on leaves)
        let aus = if (c[0] - p0[0]) * dz - (c[1] - p0[1]) * dx > 0.0 { -1.0 } else { 1.0 };
        // (towards the map's own woods it is no edge)
        let n = if k == RAND { [0.0, 1.0, 0.0] } else { [(aus * dz / l * 0.66) as f32, 0.75, (-aus * dx / l * 0.66) as f32] };
        for e in 0..fein {
            let s = [e as f64 / fein as f64, (e + 1) as f64 / fein as f64];
            let q = s.map(|s| [p0[0] + dx * s, p0[1] + dz * s]);
            let t = s.map(|s| (l * s / w) as f32);
            let hoch = (KRONEN / w) as f32;
            let u = [
                punkt(m, q[0][0], hoehe(b, a, q[0][0], q[0][1]), q[0][1], n, [t[0], 0.0]),
                punkt(m, q[1][0], hoehe(b, a, q[1][0], q[1][1]), q[1][1], n, [t[1], 0.0]),
                punkt(m, q[0][0], b.hoehe(q[0][0], q[0][1]) - 2.0, q[0][1], n, [t[0], hoch]),
                punkt(m, q[1][0], b.hoehe(q[1][0], q[1][1]) - 2.0, q[1][1], n, [t[1], hoch]),
            ];
            m.3.extend([u[0], u[1], u[2], u[1], u[3], u[2]]);
        }
    }
}

/// a narrow flat piece: a fan over its outline
fn platt(b: &dyn Boden, m: &mut Netz, p: &Umriss, mitte: [f64; 2]) {
    let o = m.0.len() as u32;
    for (q, _) in p {
        m.0.push([(q[0] - mitte[0]) as f32, b.hoehe(q[0], q[1]) as f32, (q[1] - mitte[1]) as f32]);
        m.1.push([0.0, 1.0, 0.0]);
        m.2.push([(q[0] / 48.0) as f32, (q[1] / 48.0) as f32]);
    }
    for k in 1..p.len() as u32 - 1 {
        m.3.extend([o, o + k, o + k + 1]);
    }
}

/// open land: the track along its edges, then the strips it is sown in
pub(crate) fn acker(b: &dyn Boden, netze: &mut [Netz], a: Flur, p: &Umriss, quer: bool, mitte: [f64; 2], [i, k]: [i64; 2]) {
    const RAIN: f64 = 2.8;
    let c = p.iter().fold([0.0, 0.0], |s, q| [s[0] + q.0[0] / p.len() as f64, s[1] + q.0[1] / p.len() as f64]);
    let mut rest = p.clone();
    for e in 0..p.len() {
        let ((o, wer), (q, _)) = (p[e], p[(e + 1) % p.len()]);
        let (dx, dz) = (q[0] - o[0], q[1] - o[1]);
        let l = sqrt(dx * dx + dz * dz);
        if l < 1.0 || wer == RAND || rest.len() < 3 {
            continue;
        }
        let mut n = [dz / l, -dx / l];
        if n[0] * (c[0] - o[0]) + n[1] * (c[1] - o[1]) > 0.0 {
            n = [-n[0], -n[1]];
        }
        let d = n[0] * o[0] + n[1] * o[1] - RAIN;
        let rand = schneiden(&rest, [-n[0], -n[1]], -d, NIEMAND);
        rest = schneiden(&rest, n, d, NIEMAND);
        if rand.len() > 2 {
            platt(b, &mut netze[WEG], &rand, mitte);
        }
    }
    if rest.len() < 3 {
        return;
    }
    // (the strips run along the rows)
    let w = if quer { [0.951_056_5, 0.309_017] } else { [-0.309_017, 0.951_056_5] };
    let (lo, hi) = rest.iter().map(|q| q.0[0] * w[0] + q.0[1] * w[1]).fold((f64::MAX, f64::MIN), |s, v| (s.0.min(v), s.1.max(v)));
    let n = (((hi - lo) / (62.0 + 110.0 * wurf(i, k, 101)) + 0.5) as i64).clamp(1, 5);
    let haupt = (wurf(i, k, 102) * n as f64) as i64;
    let (mut von, mut vorher) = (lo - 1.0, a);
    for j in 0..n {
        let bis = if j + 1 == n { hi + 1.0 } else { lo + (hi - lo) * (j as f64 + 0.78 + 0.44 * wurf(i * 7 + j, k, 103)) / n as f64 };
        let s = schneiden(&schneiden(&rest, w, bis, NIEMAND), [-w[0], -w[1]], -von, NIEMAND);
        von = bis;
        const FELDER: [Flur; 6] = [Flur::Stoppel, Flur::Wiese, Flur::Acker, Flur::Mais, Flur::Saat, Flur::Stoppel];
        let mut x = if j == haupt { a } else { FELDER[((wurf(i * 7 + j, k, 104) * 6.0) as usize).min(5)] };
        if x == vorher && j > 0 && j != haupt {
            x = if x == Flur::Wiese { Flur::Stoppel } else { Flur::Wiese };
        }
        vorher = x;
        if s.len() > 2 {
            stueck(b, &mut netze[nummer(x)], x, &s, quer, mitte, &[]);
        }
    }
}

/// a row of trees along an edge
pub(crate) fn baumreihe(boden: &dyn Boden, m: &mut Netz, [a, b]: [[f64; 2]; 2], mitte: [f64; 2], samen: i64) {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let l = sqrt(dx * dx + dz * dz);
    if l < 50.0 {
        return;
    }
    let (q, n) = ([dz / l, -dx / l], (l / 19.0) as usize);
    let o = m.0.len() as u32;
    for s in 0..=n {
        let w = |x: u64| wurf(samen, s as i64, 110 + x);
        let t = (s as f64 + if s == 0 || s == n { 0.0 } else { 0.5 * (w(0) - 0.5) }) / n as f64;
        let luecke = s == 0 || s == n || w(1) < 0.16;
        let (br, ho) = if luecke { (1.2, 1.5) } else { (2.8 + 2.4 * w(2), 6.0 + 6.5 * w(3)) };
        let weg = 1.6 * (w(4) - 0.5);
        let (x, z) = (a[0] + dx * t + q[0] * weg, a[1] + dz * t + q[1] * weg);
        let y = boden.hoehe(x, z);
        for (u, v, nu, ny) in [(-1.0, -1.0, -0.8, 0.5), (-1.0, 0.62 * ho, -0.6, 0.8), (0.0, ho, 0.0, 1.0), (1.0, 0.62 * ho, 0.6, 0.8), (1.0, -1.0, 0.8, 0.5)] {
            m.0.push([(x + q[0] * u * br - mitte[0]) as f32, (y + v) as f32, (z + q[1] * u * br - mitte[1]) as f32]);
            m.1.push([(q[0] * nu) as f32, ny as f32, (q[1] * nu) as f32]);
            m.2.push([(l * t / 46.0) as f32, ((u * br + v) / 46.0) as f32]);
        }
    }
    for s in 0..n as u32 {
        for e in 0..4 {
            let i = o + 5 * s + e;
            m.3.extend([i, i + 1, i + 5, i + 1, i + 6, i + 5]);
        }
    }
}

/// the lakes: a level face that reaches under the shore, which rises slowly all round
fn see(d: &[f64; 3]) -> Netz {
    const N: usize = 56;
    let mut m = Netz::default();
    let y = land(d[0], d[1]) + 0.6;
    m.0.push([0.0, y as f32, 0.0]);
    for i in 0..N {
        let (s, c) = sincos(i as f64 * core::f64::consts::TAU / N as f64);
        let r = d[2] + 300.0 + 40.0 * (wurf(i as i64, 5, 120) - 0.5);
        m.0.push([(r * c) as f32, y as f32, (r * s) as f32]);
        m.3.extend([0, 1 + i as u32, 1 + (i as u32 + 1) % N as u32]);
    }
    m.1.resize(N + 1, [0.0, 1.0, 0.0]);
    m.2.extend(m.0.iter().map(|p| [p[0] / 200.0, p[2] / 200.0]));
    richten(&mut m);
    m
}

/// the roads from village to village; woods close over them
fn strassen() -> Netz {
    let mut m = Netz::default();
    let weit = |a: &[f64; 3], b: &[f64; 3]| sqrt((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1]));
    let mut paare: Vec<(usize, usize)> = Vec::new();
    for (i, d) in DOERFER.iter().enumerate() {
        let mut nah: Vec<usize> = (0..DOERFER.len()).filter(|k| *k != i).collect();
        nah.sort_by(|a, b| weit(d, &DOERFER[*a]).total_cmp(&weit(d, &DOERFER[*b])));
        for &k in nah.iter().take(3) {
            let p = (i.min(k), i.max(k));
            if !paare.contains(&p) {
                paare.push(p);
            }
        }
    }
    // (each village one that leaves the land we see)
    for (nr, (i, k)) in paare.iter().copied().chain((0..DOERFER.len()).map(|i| (i, i))).enumerate() {
        let a = DOERFER[i];
        let b = if i == k { [a[0] * 2.6, a[1] * 2.6, 0.0] } else { DOERFER[k] };
        let w = |n: u64| wurf(nr as i64, 1, 130 + n) - 0.5;
        let l = weit(&a, &b);
        let mut c = [0.5 * (a[0] + b[0]) + 0.35 * l * w(0), 0.5 * (a[1] + b[1]) + 0.35 * l * w(1)];
        // (round the training area, not through it)
        let r = c[0].abs().max(c[1].abs());
        if r < 4200.0 {
            c = [c[0] * 4200.0 / r.max(1.0), c[1] * 4200.0 / r.max(1.0)];
        }
        let n = (l / 36.0) as usize + 2;
        let ort = |t: f64| {
            let u = 1.0 - t;
            let (x, z) = (u * u * a[0] + 2.0 * u * t * c[0] + t * t * b[0], u * u * a[1] + 2.0 * u * t * c[1] + t * t * b[1]);
            [x + 26.0 * (rausch(x, z, 420.0, 133) - 0.5), z + 26.0 * (rausch(x, z, 420.0, 134) - 0.5)]
        };
        let punkte: Vec<[f64; 2]> = (0..=n).map(|s| ort(s as f64 / n as f64)).take_while(|p| p[0] * p[0] + p[1] * p[1] < RING[0] * RING[0]).collect();
        if punkte.iter().any(|p| p[0].abs().max(p[1].abs()) < 1900.0 || SEEN.iter().any(|s| weit(&[p[0], p[1], 0.0], s) < s[2] + 170.0)) {
            continue;
        }
        let o = m.0.len() as u32;
        for s in 0..punkte.len() {
            let (p, q) = (punkte[s.saturating_sub(1)], punkte[(s + 1).min(punkte.len() - 1)]);
            let (dx, dz) = (q[0] - p[0], q[1] - p[1]);
            let d = sqrt(dx * dx + dz * dz).max(1e-6);
            for u in [-4.0, 4.0] {
                let (x, z) = (punkte[s][0] + dz / d * u, punkte[s][1] - dx / d * u);
                // (over the river: a bridge)
                let am = fluss::draussen(x, z).is_some_and(|u| u.d < 12.0);
                let y = if am { hoehe_fern(x, z).max(fluss::SPIEGEL + 1.2) } else { hoehe_fern(x, z) };
                m.0.push([x as f32, (y + 0.55) as f32, z as f32]);
                m.1.push([0.0, 1.0, 0.0]);
                m.2.push([0.0; 2]);
            }
        }
        for s in 0..punkte.len().saturating_sub(1) as u32 {
            let i = o + 2 * s;
            m.3.extend([i, i + 1, i + 2, i + 1, i + 3, i + 2]);
        }
    }
    richten(&mut m);
    m
}

/// the roof of crowns over the map's own woods
pub(crate) fn kronendach(g: &Gelaende) -> Netz {
    const SCHRITT: f64 = 20.0;
    let n = (FLUR_AB / SCHRITT) as i64 + 1;
    let wald = |i: i64, k: i64| {
        let (x, z) = ((i as f64 * SCHRITT).clamp(-FLUR_AB, FLUR_AB), (k as f64 * SCHRITT).clamp(-FLUR_AB, FLUR_AB));
        ([x, z], munster::wald(x, z) - 0.5)
    };
    let punkt = |m: &mut Netz, p: [f64; 2]| {
        let h = |x: f64, z: f64| g.hoehe(x, z) + DACH + 2.6 * (rausch(x, z, 60.0, 141) - 0.5) + 2.2 * (rausch(x, z, 26.0, 142) - 0.5);
        let v = Vec3::new(h(p[0] - 9.0, p[1]) - h(p[0] + 9.0, p[1]), 18.0, h(p[0], p[1] - 9.0) - h(p[0], p[1] + 9.0)).normalize_or_zero();
        m.0.push([p[0] as f32, h(p[0], p[1]) as f32, p[1] as f32]);
        m.1.push([v.x as f32, v.y as f32, v.z as f32]);
        m.2.push([((0.951_056_5 * p[0] + 0.309_017 * p[1]) / 64.0) as f32, ((0.951_056_5 * p[1] - 0.309_017 * p[0]) / 64.0) as f32]);
        m.0.len() as u32 - 1
    };
    let mut m = Netz::default();
    // (the corners inside are shared, those where a square is cut are its own)
    let mut ecken = alloc::collections::BTreeMap::new();
    for k in -n..n {
        for i in -n..n {
            let e = [(i, k), (i + 1, k), (i + 1, k + 1), (i, k + 1)].map(|(a, b)| (wald(a, b), (a, b)));
            if e.iter().all(|x| x.0.1 <= 0.0) {
                continue;
            }
            let mut p: Vec<u32> = Vec::with_capacity(6);
            for j in 0..4 {
                let (((a, wa), nr), ((b, wb), _)) = (e[j], e[(j + 1) % 4]);
                if wa > 0.0 {
                    p.push(*ecken.entry(nr).or_insert_with(|| punkt(&mut m, a)));
                }
                if (wa > 0.0) != (wb > 0.0) {
                    let t = wa / (wa - wb);
                    p.push(punkt(&mut m, [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]));
                }
            }
            for j in 1..p.len().max(1) - 1 {
                m.3.extend([p[0], p[j], p[j + 1]]);
            }
        }
    }
    richten(&mut m);
    m
}

/// the faces turned so that they look the way their normals do
pub(crate) fn richten(m: &mut Netz) {
    for t in m.3.chunks_exact_mut(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(m.0[i as usize]));
        if (b - a).cross(c - a).dot(Vec3::from(m.1[t[0] as usize])) < 0.0 {
            t.swap(1, 2);
        }
    }
}

pub(crate) fn flaeche(m: &mut Netz, e: [[f32; 3]; 4], n: [f32; 3]) {
    let k = m.0.len() as u32;
    m.0.extend(e);
    m.1.extend([n; 4]);
    m.2.extend([[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
    m.3.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
}

/// a house with a gable roof into the walls' mesh and the roofs': its middle, its turn, its width and length, the eaves, the ridge
fn haus(wand: &mut Netz, dach: &mut Netz, um: [f64; 2], ort: [f64; 2], gier: f64, [b, l, h, first]: [f64; 4]) {
    let (s, c) = sincos(gier);
    let y = land(ort[0], ort[1]) - 0.6;
    let o = |u: f64, v: f64, w: f64| [(ort[0] + u * c + v * s - um[0]) as f32, (y + w) as f32, (ort[1] - u * s + v * c - um[1]) as f32];
    let n = |u: f64, v: f64, w: f64| [(u * c + v * s) as f32, w as f32, (-u * s + v * c) as f32];
    let (b, l) = (0.5 * b, 0.5 * l);
    for u in [1.0, -1.0] {
        flaeche(wand, [o(u * b, -l, 0.0), o(u * b, l, 0.0), o(u * b, l, h), o(u * b, -l, h)], n(u, 0.0, 0.0));
        flaeche(dach, [o(u * (b + 0.5), -l - 0.4, h - 0.3), o(u * (b + 0.5), l + 0.4, h - 0.3), o(0.0, l + 0.4, first), o(0.0, -l - 0.4, first)], n(u * 0.62, 0.0, 0.78));
        flaeche(wand, [o(-b, u * l, 0.0), o(b, u * l, 0.0), o(0.0, u * l, first - 0.1), o(-b, u * l, h)], n(0.0, u, 0.0));
        flaeche(wand, [o(b, u * l, 0.0), o(b, u * l, h), o(0.0, u * l, first - 0.1), o(0.0, u * l, first - 0.1)], n(0.0, u, 0.0));
    }
}

/// a village: houses along two streets that cross, a church: walls, roofs
fn dorf(nr: usize, d: &[f64; 3]) -> (Netz, Netz) {
    let (mut wand, mut dach) = (Netz::default(), Netz::default());
    let richtung = wurf(nr as i64, 3, 95) * 3.0;
    let (sw, cw) = sincos(richtung);
    let um = [d[0], d[1]];
    for i in 0..(d[2] / 6.0) as i64 {
        let w = |n: u64| wurf(i, nr as i64, 96 + n);
        // along the main street, along the cross street, some farther off
        let (lang, quer) = match i % 5 {
            0 | 1 => ((w(1) * 2.0 - 1.0) * d[2] * 0.86, if i % 2 == 0 { 14.0 } else { -14.0 } + 5.0 * (w(2) - 0.5)),
            2 => (if w(3) < 0.5 { 15.0 } else { -15.0 }, (w(1) * 2.0 - 1.0) * d[2] * 0.66),
            _ => ((w(1) * 2.0 - 1.0) * d[2] * 0.62, (w(2) * 2.0 - 1.0) * d[2] * 0.42),
        };
        let ort = [d[0] + lang * cw - quer * sw, d[1] + lang * sw + quer * cw];
        let gier = if i % 5 == 2 { 0.0 } else { core::f64::consts::FRAC_PI_2 } - richtung + 0.2 * (w(4) - 0.5);
        let masse = if w(5) > 0.86 { [14.0, 30.0 + 14.0 * w(6), 5.0] } else { [8.5 + 2.5 * w(6), 10.0 + 5.0 * w(7), 3.6 + 2.0 * w(8)] };
        haus(&mut wand, &mut dach, um, ort, gier, [masse[0], masse[1], masse[2], masse[2] + 0.42 * masse[0]]);
    }
    // the church in the middle: the nave, the tower
    let (x, z) = (d[0] - 26.0 * sw, d[1] + 26.0 * cw);
    haus(&mut wand, &mut dach, um, [x, z], 0.0, [11.0, 24.0, 9.0, 17.0]);
    haus(&mut wand, &mut dach, um, [x, z - 15.0], 0.0, [7.0, 7.0, 24.0, 41.0]);
    richten(&mut wand);
    richten(&mut dach);
    (wand, dach)
}

pub(crate) fn nummer(a: Flur) -> usize {
    Flur::ALLE.iter().position(|x| *x == a).unwrap_or(0)
}

/// the parcels whose middle lies in a square of 2 km, a mesh for each kind
fn quadrat(qx: i64, qz: i64) -> ([f64; 2], Vec<Netz>) {
    let (x0, z0) = (qx as f64 * QUADRAT, qz as f64 * QUADRAT);
    let mitte = [x0 + 0.5 * QUADRAT, z0 + 0.5 * QUADRAT];
    let mut netze: Vec<Netz> = (0..BILDER).map(|_| Netz::default()).collect();
    if sqrt(mitte[0] * mitte[0] + mitte[1] * mitte[1]) > RING[0] + 0.6 * QUADRAT {
        return (mitte, netze);
    }
    // (the raster's squares the four corners lie in)
    let ecken = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].map(|(a, b)| feld(x0 + a * QUADRAT, z0 + b * QUADRAT));
    let von = |f: &dyn Fn(&(i64, i64)) -> i64| (ecken.iter().map(f).min().unwrap_or(0) - 1, ecken.iter().map(f).max().unwrap_or(0) + 1);
    let ((i0, i1), (k0, k1)) = (von(&|e| e.0), von(&|e| e.1));
    let mut nachbarn = Vec::new();
    for k in k0..=k1 {
        for i in i0..=i1 {
            let o = stelle(i, k);
            if o[0] < x0 || o[0] >= x0 + QUADRAT || o[1] < z0 || o[1] >= z0 + QUADRAT || o[0].abs().max(o[1].abs()) < FLUR_AB - 700.0 {
                continue;
            }
            let a = art(i, k);
            // (a lake is one face of its own)
            if a == Flur::See {
                continue;
            }
            let u = umriss(&Umland, i, k, &mut nachbarn);
            let offen = matches!(a, Flur::Stoppel | Flur::Acker | Flur::Saat | Flur::Mais | Flur::Wiese);
            let jung = rausch(o[0], o[1], 620.0, 99) + 0.5 * wurf(i, k, 98) > 0.92;
            if offen && o[0] * o[0] + o[1] * o[1] < 9_000.0 * 9_000.0 {
                for e in 0..u.len() {
                    let Some(&(ni, nk)) = nachbarn.get(u[e].1 as usize) else { continue };
                    if (i, k) < (ni, nk) && wurf(i * 31 + ni, k * 31 + nk, 100) < 0.30 && !art(ni, nk).wald() && art(ni, nk) != Flur::See {
                        baumreihe(&Umland, &mut netze[if wurf(i, nk, 105) < 0.5 { LAUB_JUNG } else { nummer(Flur::Laubwald) }], [u[e].0, u[(e + 1) % u.len()].0], mitte, i * 1013 + k * 7 + ni);
                    }
                }
            }
            for p in draussen(u, 0.0) {
                let (teile, am_fluss) = ohne_fluss(p);
                for p in teile.into_iter().filter(|p| p.iter().any(|q| q.0[0].abs().max(q.0[1].abs()) > FLUR_AB + 0.01)) {
                    let quer = wurf(i, k, 97) < 0.35;
                    if offen && am_fluss {
                        // (at the river meadows)
                        stueck(&Umland, &mut netze[nummer(Flur::Wiese)], Flur::Wiese, &p, quer, mitte, &nachbarn);
                    } else if offen {
                        acker(&Umland, &mut netze, a, &p, quer, mitte, [i, k]);
                    } else {
                        let nr = match a {
                            Flur::Kiefern if jung => KIEFERN_JUNG,
                            Flur::Laubwald if jung => LAUB_JUNG,
                            _ => nummer(a),
                        };
                        stueck(&Umland, &mut netze[nr], a, &p, quer, mitte, &nachbarn);
                    }
                }
            }
        }
    }
    for m in netze.iter_mut() {
        richten(m);
    }
    (mitte, netze)
}

/// beyond the parcels: coarse pieces to the horizon, by kind
fn ring() -> Vec<Netz> {
    const RUND: usize = 168;
    const REIHEN: usize = 15;
    let mut netze: Vec<Netz> = (0..Flur::ALLE.len()).map(|_| Netz::default()).collect();
    let ort = |i: usize, j: usize| {
        let u = j as f64 / REIHEN as f64;
        let weit = RING[0] - 900.0 + (RING[1] - RING[0] + 900.0) * u * (0.45 + 0.55 * u);
        let (sn, cs) = sincos((i % RUND) as f64 * core::f64::consts::TAU / RUND as f64);
        [weit * cs, weit * sn]
    };
    for j in 0..REIHEN {
        for i in 0..RUND {
            let e = [ort(i, j), ort(i + 1, j), ort(i + 1, j + 1), ort(i, j + 1)];
            let m = [0.25 * (e[0][0] + e[1][0] + e[2][0] + e[3][0]), 0.25 * (e[0][1] + e[1][1] + e[2][1] + e[3][1])];
            let (a, b) = feld(m[0], m[1]);
            let a = art(a, b);
            let n = &mut netze[nummer(a)];
            let o = n.0.len() as u32;
            for q in e {
                n.0.push([q[0] as f32, (land(q[0], q[1]) - 3.0 + if a.wald() { 6.0 } else { 0.0 }) as f32, q[1] as f32]);
                n.1.push([0.0, 1.0, 0.0]);
                n.2.push([(q[0] / 300.0) as f32, (q[1] / 300.0) as f32]);
            }
            n.3.extend([o, o + 1, o + 2, o, o + 2, o + 3]);
        }
    }
    netze
}

pub(crate) fn hin(r: &mut Renderer, s: &mut Scene, m: &Netz, material: MaterialId, ort: [f64; 2]) -> gpu::Result<usize> {
    if m.3.is_empty() {
        return Ok(0);
    }
    let mesh = r.add_mesh(&MeshData { positions: &m.0, normals: &m.1, uvs: &m.2, indices: &m.3 })?;
    s.add(Instance { mesh, material, transform: Transform::at([ort[0], 0.0, ort[1]]) })?;
    Ok(m.3.len() / 3)
}

/// how high over the ground the roof of crowns lies: the trees' own tops stand out of it
pub(crate) const DACH: f64 = 10.5;
/// from which height of the eye it begins to rise out of the ground, where it has its place
pub(crate) const DACH_AB: [f64; 2] = [70.0, 170.0];

pub struct Weite {
    dach: InstanceId,
    /// where it is now: 0 under the ground .. 1
    da: f64,
}

impl Weite {
    pub fn setzen(&mut self, s: &mut Scene, auge: Vec3) -> gpu::Result<()> {
        let da = clamp((auge.y - DACH_AB[0]) / (DACH_AB[1] - DACH_AB[0]), 0.0, 1.0);
        if (da - self.da).abs() > 0.004 || (da != self.da && (da == 0.0 || da == 1.0)) {
            self.da = da;
            s.set_transform(self.dach, &Transform::at([0.0, if da > 0.0 { (da - 1.0) * (DACH + 2.0) } else { -900.0 }, 0.0]))?;
        }
        Ok(())
    }
}

pub fn neu(r: &mut Renderer, s: &mut Scene, g: &Gelaende) -> gpu::Result<Weite> {
    // ---- the textures and the materials; the parcels, square by square: on every core
    let (bilder, fertig) = (SpinLock::new(Vec::new()), SpinLock::new(Vec::new()));
    let arten = BILDER;
    let seiten = 2 * SEITEN as usize;
    let _ = plat::parallel_for(arten + seiten * seiten, &|n, _| {
        if n < arten {
            let t = textur(n);
            bilder.lock().push((n, t));
        } else {
            let n = n - arten;
            let q = quadrat((n % seiten) as i64 - SEITEN, (n / seiten) as i64 - SEITEN);
            fertig.lock().push((n, q));
        }
    });
    let mut bilder = core::mem::take(&mut *bilder.lock());
    bilder.sort_unstable_by_key(|b| b.0);
    let mut stoffe: Vec<MaterialId> = Vec::new();
    for (n, rgba) in &bilder {
        let t = r.add_texture(&TextureData { width: N as u32, height: N as u32, rgba, srgb: true, nearest: false })?;
        let mut m = Material::textured(TextureRef { texture: t, sampling: Sampling::LINEAR });
        m.roughness = if *n == nummer(Flur::See) { 0.16 } else { 1.0 };
        stoffe.push(r.add_material(&m)?);
    }
    let mut fertig = core::mem::take(&mut *fertig.lock());
    fertig.sort_unstable_by_key(|x| x.0);
    let (mut dreiecke, mut netze_da) = (0, 0);
    for (_, (mitte, netze)) in &fertig {
        for (a, m) in netze.iter().enumerate() {
            dreiecke += hin(r, s, m, stoffe[a], *mitte)?;
            netze_da += usize::from(!m.3.is_empty());
        }
    }
    for (k, mut m) in ring().into_iter().enumerate() {
        richten(&mut m);
        dreiecke += hin(r, s, &m, stoffe[k], [0.0; 2])?;
    }
    for d in &SEEN {
        dreiecke += hin(r, s, &see(d), stoffe[nummer(Flur::See)], [d[0], d[1]])?;
    }
    // (as the map's own water looks from high up, waves and all: bild_wasser.rs)
    let wasser = r.add_material(&Material { roughness: 0.30, ..Material::color(0.092, 0.098, 0.070) })?;
    for (nr, l) in [&fluss::NORD, &fluss::SUED].into_iter().enumerate() {
        for (m, stoff) in strom(l, 7 + nr as i64).iter().zip([stoffe[nummer(Flur::Wiese)], stoffe[WEG], wasser, stoffe[LAUB_JUNG]]) {
            dreiecke += hin(r, s, m, stoff, [0.0; 2])?;
        }
    }
    let asphalt = r.add_material(&Material { roughness: 0.95, ..Material::color(0.125, 0.12, 0.112) })?;
    dreiecke += hin(r, s, &strassen(), asphalt, [0.0; 2])?;
    // ---- the villages
    let (wand, dach) = (r.add_material(&Material { roughness: 0.95, ..Material::color(0.62, 0.56, 0.46) })?, r.add_material(&Material { roughness: 0.9, ..Material::color(0.34, 0.115, 0.07) })?);
    for (nr, d) in DOERFER.iter().enumerate() {
        let (a, b) = dorf(nr, d);
        dreiecke += hin(r, s, &a, wand, [d[0], d[1]])? + hin(r, s, &b, dach, [d[0], d[1]])?;
    }
    // ---- the map's own woods from above
    let m = kronendach(g);
    let mesh = r.add_mesh(&MeshData { positions: &m.0, normals: &m.1, uvs: &m.2, indices: &m.3 })?;
    let dach = s.add(Instance { mesh, material: stoffe[0], transform: Transform::at([0.0, -900.0, 0.0]) })?;
    crate::out(&format!("  das weite Land: {} Dreiecke in {netze_da} Netzen\n", dreiecke + m.3.len() / 3));
    Ok(Weite { dach, da: 0.0 })
}
