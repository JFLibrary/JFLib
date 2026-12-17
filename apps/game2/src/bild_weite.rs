// bild_weite -- (Munster) the land beyond the training area as one sees it from a jet: woods, fields, meadows, lakes and villages to the horizon
// (game2_core flugplatz.rs says what lies where; here only how it looks)
//
//   neu        the textures of each kind of parcel, the parcels cut out of their raster in squares of 2 km (each square a mesh per kind, so that
//              what is behind the camera costs nothing), far out a coarse ring, the houses of the villages
//
// The parcels are the cells of the nearest middle (Voronoi): the same the game asks when something flies into them.  A wood stands KRONEN
// high with a wall where it ends; a field lies on the ground.  All of it is made on every core while the map loads.  Nobody stands on it: near the
// map's edge its own ground and trees cover where it begins.

use alloc::vec;
use alloc::vec::Vec;

use game2_core::flugplatz::{art, dunst, feld, land, stelle, Flur, DOERFER, FLUR_AB, KRONEN};
use game2_core::munster::{hoehe_fern, rausch, stufe, wurf};
use physics::math::{clamp, sincos, sqrt};
use physics::Vec3;
use render3d::{Instance, Material, MaterialId, MeshData, Renderer, Sampling, Scene, TextureData, TextureRef, Transform};
use rt::sync::SpinLock;

/// a square of the parcels, how many of them to each side of the middle; beyond them the coarse ring
const QUADRAT: f64 = 2000.0;
const SEITEN: i64 = 9;
const RING: [f64; 2] = [16_500.0, 36_000.0];
/// texels a side of a parcel's texture
const N: usize = 256;
/// the colour of the distance, its bands
const FERNE: [f32; 3] = [0.56, 0.66, 0.77];
const BAND: [f32; 4] = [0.0, 0.30, 0.60, 0.90];

type Netz = (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>);
/// an outline: each corner with who lies behind the edge that begins there
type Umriss = Vec<([f64; 2], u32)>;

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

/// one texel of a kind's texture (sRGB 0 .. 1), u along the rows
fn texel(a: Flur, u: f64, v: f64) -> [f64; 3] {
    let grob = kachel(u, v, 6, 11) - 0.5;
    let fein = kachel(u, v, 64, 12) - 0.5;
    let korn = kachel(u, v, 128, 13) - 0.5;
    let reihen = |n: f64| 0.5 + 0.5 * sincos(v * n * core::f64::consts::TAU).1;
    let mal = |c: [f64; 3], k: f64| [c[0] * k, c[1] * k, c[2] * k];
    let misch = |a: [f64; 3], b: [f64; 3], k: f64| [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
    match a {
        Flur::Kiefern => {
            let (h, w) = kronen(u, v, 15, 21);
            mal(misch([0.155, 0.205, 0.140], [0.245, 0.315, 0.185], 0.75 * h + 0.25 * w), 0.70 + 0.42 * h + 0.12 * grob + 0.16 * korn)
        }
        Flur::Laubwald => {
            let (h, w) = kronen(u, v, 11, 31);
            mal(misch([0.200, 0.270, 0.125], [0.350, 0.410, 0.190], 0.6 * h + 0.4 * w), 0.66 + 0.44 * h + 0.14 * grob + 0.18 * korn)
        }
        Flur::Stoppel => mal([0.765, 0.680, 0.470], 0.94 + 0.10 * grob + 0.08 * fein + 0.07 * korn - 0.06 * reihen(12.0)),
        Flur::Acker => mal([0.430, 0.345, 0.265], 0.94 + 0.20 * grob + 0.10 * fein + 0.10 * korn - 0.08 * reihen(16.0)),
        Flur::Saat => mal([0.360, 0.480, 0.215], 0.94 + 0.16 * grob + 0.08 * fein + 0.08 * korn - 0.10 * stufe(0.86, 0.96, reihen(2.0))),
        Flur::Mais => mal([0.300, 0.395, 0.170], 0.92 + 0.10 * grob + 0.20 * korn - 0.22 * reihen(32.0)),
        Flur::Wiese => mal(misch([0.400, 0.500, 0.245], [0.520, 0.540, 0.300], 0.5 + grob), 0.96 + 0.10 * fein + 0.08 * korn),
        Flur::Heide => mal(misch([0.455, 0.400, 0.300], [0.500, 0.330, 0.420], stufe(-0.12, 0.12, grob + 0.5 * fein)), 0.94 + 0.14 * korn),
        Flur::See => [0.115, 0.165, 0.185],
        Flur::Dorf => mal(misch([0.395, 0.470, 0.265], [0.560, 0.540, 0.480], stufe(0.02, 0.20, grob)), 0.95 + 0.14 * fein + 0.08 * korn),
    }
}

fn textur(a: Flur) -> Vec<u8> {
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
fn umriss(i: i64, k: i64, nachbarn: &mut Vec<(i64, i64)>) -> Umriss {
    let s = stelle(i, k);
    let w = 900.0;
    let mut p = vec![([s[0] - w, s[1] - w], NIEMAND), ([s[0] + w, s[1] - w], NIEMAND), ([s[0] + w, s[1] + w], NIEMAND), ([s[0] - w, s[1] + w], NIEMAND)];
    nachbarn.clear();
    for dk in -2..=2 {
        for di in -2..=2 {
            if (di, dk) == (0, 0) {
                continue;
            }
            let q = stelle(i + di, k + dk);
            let d = 0.5 * (q[0] * q[0] + q[1] * q[1] - s[0] * s[0] - s[1] * s[1]);
            nachbarn.push((i + di, k + dk));
            p = schneiden(&p, [q[0] - s[0], q[1] - s[1]], d, nachbarn.len() as u32 - 1);
        }
    }
    p
}

/// what of an outline lies outside the map's square: up to four pieces
fn draussen(p: Umriss) -> Vec<Umriss> {
    let r = FLUR_AB;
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

/// the height of a parcel's surface
fn hoehe(a: Flur, x: f64, z: f64) -> f64 {
    let h = hoehe_fern(x, z);
    if a.wald() {
        // (the crowns: no smooth roof)
        h + KRONEN + 4.5 * (rausch(x, z, 95.0, 91) - 0.5) + 3.0 * (rausch(x, z, 37.0, 92) - 0.5)
    } else {
        h
    }
}

/// a parcel into a mesh: its surface in small faces that follow the land, a wood's wall where its neighbour is none
fn stueck(m: &mut Netz, a: Flur, p: &Umriss, quer: bool, mitte: [f64; 2], nachbarn: &[(i64, i64)]) {
    const FEIN: usize = 3;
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
        let v = Vec3::new(hoehe(a, x - d, z) - hoehe(a, x + d, z), 2.0 * d, hoehe(a, x, z - d) - hoehe(a, x, z + d)).normalize_or_zero();
        [v.x as f32, v.y as f32, v.z as f32]
    };
    for i in 0..p.len() {
        let (p0, p1) = (p[i].0, p[(i + 1) % p.len()].0);
        // the triangle from the middle to this edge, in rows
        let mut reihen: Vec<Vec<u32>> = Vec::with_capacity(FEIN + 1);
        for j in 0..=FEIN {
            let t = j as f64 / FEIN as f64;
            let (a0, a1) = ([c[0] + (p0[0] - c[0]) * t, c[1] + (p0[1] - c[1]) * t], [c[0] + (p1[0] - c[0]) * t, c[1] + (p1[1] - c[1]) * t]);
            let mut r = Vec::with_capacity(j + 1);
            for e in 0..=j {
                let s = if j == 0 { 0.0 } else { e as f64 / j as f64 };
                let (x, z) = (a0[0] + (a1[0] - a0[0]) * s, a0[1] + (a1[1] - a0[1]) * s);
                r.push(punkt(m, x, hoehe(a, x, z), z, normale(x, z), uv(x, z)));
            }
            reihen.push(r);
        }
        for j in 0..FEIN {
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
        let wand = a.wald() && k != NIEMAND && (k == RAND || nachbarn.get(k as usize).is_none_or(|n| !art(n.0, n.1).wald()));
        if !wand {
            continue;
        }
        let (dx, dz) = (p1[0] - p0[0], p1[1] - p0[1]);
        let l = sqrt(dx * dx + dz * dz).max(1e-6);
        // (looking out of the parcel, a little up: the light on leaves)
        let aus = if (c[0] - p0[0]) * dz - (c[1] - p0[1]) * dx > 0.0 { -1.0 } else { 1.0 };
        let n = [(aus * dz / l * 0.9) as f32, 0.45, (-aus * dx / l * 0.9) as f32];
        for e in 0..FEIN {
            let s = [e as f64 / FEIN as f64, (e + 1) as f64 / FEIN as f64];
            let q = s.map(|s| [p0[0] + dx * s, p0[1] + dz * s]);
            let t = s.map(|s| (l * s / w) as f32);
            let hoch = (KRONEN / w) as f32;
            let u = [
                punkt(m, q[0][0], hoehe(a, q[0][0], q[0][1]), q[0][1], n, [t[0], 0.0]),
                punkt(m, q[1][0], hoehe(a, q[1][0], q[1][1]), q[1][1], n, [t[1], 0.0]),
                punkt(m, q[0][0], hoehe_fern(q[0][0], q[0][1]) - 2.0, q[0][1], n, [t[0], hoch]),
                punkt(m, q[1][0], hoehe_fern(q[1][0], q[1][1]) - 2.0, q[1][1], n, [t[1], hoch]),
            ];
            m.3.extend([u[0], u[1], u[2], u[1], u[3], u[2]]);
        }
    }
}

/// the faces turned so that they look the way their normals do
fn richten(m: &mut Netz) {
    for t in m.3.chunks_exact_mut(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(m.0[i as usize]));
        if (b - a).cross(c - a).dot(Vec3::from(m.1[t[0] as usize])) < 0.0 {
            t.swap(1, 2);
        }
    }
}

fn flaeche(m: &mut Netz, e: [[f32; 3]; 4], n: [f32; 3]) {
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

fn nummer(a: Flur) -> usize {
    Flur::ALLE.iter().position(|x| *x == a).unwrap_or(0)
}

fn band(x: f64, z: f64) -> usize {
    match dunst(x, z) {
        d if d < 0.12 => 0,
        d if d < 0.42 => 1,
        d if d < 0.75 => 2,
        _ => 3,
    }
}

/// the parcels whose middle lies in a square of 2 km, a mesh for each kind
fn quadrat(qx: i64, qz: i64) -> ([f64; 2], Vec<Netz>) {
    let (x0, z0) = (qx as f64 * QUADRAT, qz as f64 * QUADRAT);
    let mitte = [x0 + 0.5 * QUADRAT, z0 + 0.5 * QUADRAT];
    let mut netze: Vec<Netz> = (0..Flur::ALLE.len()).map(|_| Netz::default()).collect();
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
            let u = umriss(i, k, &mut nachbarn);
            for p in draussen(u) {
                if p.iter().any(|q| q.0[0].abs().max(q.0[1].abs()) > FLUR_AB + 0.01) {
                    stueck(&mut netze[nummer(a)], a, &p, wurf(i, k, 97) < 0.35, mitte, &nachbarn);
                }
            }
        }
    }
    for m in netze.iter_mut() {
        richten(m);
    }
    (mitte, netze)
}

/// beyond the parcels: coarse pieces to the horizon, by kind and band
fn ring() -> Vec<Netz> {
    const RUND: usize = 168;
    const REIHEN: usize = 15;
    let mut netze: Vec<Netz> = (0..Flur::ALLE.len() * 4).map(|_| Netz::default()).collect();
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
            let n = &mut netze[nummer(a) * 4 + band(m[0], m[1])];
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

fn hin(r: &mut Renderer, s: &mut Scene, m: &Netz, material: MaterialId, ort: [f64; 2]) -> gpu::Result<usize> {
    if m.3.is_empty() {
        return Ok(0);
    }
    let mesh = r.add_mesh(&MeshData { positions: &m.0, normals: &m.1, uvs: &m.2, indices: &m.3 })?;
    s.add(Instance { mesh, material, transform: Transform::at([ort[0], 0.0, ort[1]]) })?;
    Ok(m.3.len() / 3)
}

/// -> its triangles
pub fn neu(r: &mut Renderer, s: &mut Scene) -> gpu::Result<usize> {
    // ---- the textures and, in four bands of distance, the materials; the parcels, square by square: on every core
    let (bilder, fertig) = (SpinLock::new(Vec::new()), SpinLock::new(Vec::new()));
    let arten = Flur::ALLE.len();
    let seiten = 2 * SEITEN as usize;
    let _ = plat::parallel_for(arten + seiten * seiten, &|n, _| {
        if n < arten {
            let t = textur(Flur::ALLE[n]);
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
        for d in BAND {
            let mut m = Material::textured(TextureRef { texture: t, sampling: Sampling::LINEAR });
            let k = 1.0 - d;
            (m.base_color, m.roughness) = ([k, k, k, 1.0], if Flur::ALLE[*n] == Flur::See { 0.16 } else { 1.0 });
            m.emissive = FERNE.map(|c| 0.80 * c * d);
            stoffe.push(r.add_material(&m)?);
        }
    }
    let mut fertig = core::mem::take(&mut *fertig.lock());
    fertig.sort_unstable_by_key(|x| x.0);
    let mut dreiecke = 0;
    for (_, (mitte, netze)) in &fertig {
        for (a, m) in netze.iter().enumerate() {
            dreiecke += hin(r, s, m, stoffe[a * 4 + band(mitte[0], mitte[1])], *mitte)?;
        }
    }
    for (k, mut m) in ring().into_iter().enumerate() {
        richten(&mut m);
        dreiecke += hin(r, s, &m, stoffe[k], [0.0; 2])?;
    }
    // ---- the villages
    let (wand, dach) = (r.add_material(&Material { roughness: 0.95, ..Material::color(0.62, 0.56, 0.46) })?, r.add_material(&Material { roughness: 0.9, ..Material::color(0.34, 0.115, 0.07) })?);
    for (nr, d) in DOERFER.iter().enumerate() {
        let (a, b) = dorf(nr, d);
        dreiecke += hin(r, s, &a, wand, [d[0], d[1]])? + hin(r, s, &b, dach, [d[0], d[1]])?;
    }
    Ok(dreiecke)
}
