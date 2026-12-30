// bild_land/haeuser/technik/haufen -- what is poured: sand, gravel, broken stone, coal, soil, salt, bark, as it lies when it has come to rest (34 degrees),
// its foot spread, a bite where the shovel takes from it; free, or in a box of concrete blocks; scrap, rubble, old timber with what sticks out of them

use alloc::vec::Vec;

use landstrich::math::{cos, sin};
use landstrich::siedlung::technik as t;
use landstrich::typen::Dingart;

use super::super::dinge::{Modell, W};
use super::super::farben;
use super::super::form::{einheit, wuerfel, wurzel, V};
use super::super::stoffe::BETON;
use super::super::stoffe_anlagen::{ALTHOLZ, ERDE, JE_HAUFEN, KIES, KOHLE, LACKIERT, RINDE, ROSTIG, SALZ, SAND, SCHOTTER, SCHROTT, TRUEMMER};
use super::{stufen, TAU};
use crate::bild_land::Stoff;

/// what it is: the crate's numbers (technik::Gut)
const GUT: [Stoff; 7] = [SAND, KIES, SCHOTTER, KOHLE, ERDE, SALZ, RINDE];
/// how steep each comes to rest
const STEIL: [f32; 7] = [0.62, 0.64, 0.74, 0.70, 0.66, 0.60, 0.78];

pub fn modell(a: Dingart, v: usize) -> Modell {
    match a {
        Dingart::Haufen => stufen(haufen(v, false), haufen(v, true), 0.0035, 0.060),
        Dingart::Schuettbox => stufen(kiste(v, false), kiste(v, true), 0.0035, 0.060),
        _ => stufen(schrott(v, false), schrott(v, true), 0.0035, 0.060),
    }
}

/// smooth noise of a place, -1 .. 1
fn wolke(x: f32, z: f32, je: f32, salz: u32) -> f32 {
    landstrich::noise::grad(x / je + 13.7, z / je + 5.3, 0xA500 + salz)
}

/// a height over the ground as a mesh: polar rings about the origin out to where it ends (`ganz`: before anybody took from it)
fn berg(w: &mut W, s: Stoff, [n, k]: [usize; 2], weit: f32, salz: u32, ganz: &dyn Fn(f32, f32) -> f32, h: &dyn Fn(f32, f32) -> f32) {
    let netz = w.b.netz(s);
    let o = netz.0.len() as u32;
    // (how far it reaches that way)
    let ende: Vec<f32> = (0..n).map(|i| {
        let a = i as f32 * TAU / n as f32;
        let mut r = weit;
        while r > 0.3 && ganz(r * cos(a), r * sin(a)) <= 0.0 {
            r -= 0.06;
        }
        r + 0.12
    }).collect();
    let punkt = |i: usize, j: usize| -> V {
        let a = (i % n) as f32 * TAU / n as f32;
        let t = j as f32 / k as f32;
        let r = ende[i % n] * t * (1.25 - 0.25 * t);
        let (x, z) = (r * cos(a), r * sin(a));
        [x, if j == k { -0.12 } else { h(x, z).max(-0.10) }, z]
    };
    for j in 0..=k {
        for i in 0..=n {
            let p = punkt(i, j);
            let e = 0.10;
            let g = |x: f32, z: f32| h(x, z).max(-0.3);
            let nn = einheit([g(p[0] - e, p[2]) - g(p[0] + e, p[2]), 2.0 * e, g(p[0], p[2] - e) - g(p[0], p[2] + e)]);
            netz.0.push(p);
            netz.1.push(nn);
            // (round it: whole repeats, more of them for a large one)
            let um = ((TAU * 0.6 * weit / JE_HAUFEN) as i32).max(1) as f32;
            netz.2.push([i as f32 / n as f32 * um + 0.37 * salz as f32, 1.2 * wurzel(p[0] * p[0] + p[2] * p[2]) / JE_HAUFEN]);
        }
    }
    let e = n as u32 + 1;
    for j in 0..k as u32 {
        for i in 0..n as u32 {
            let a = o + j * e + i;
            netz.3.extend([a, a + 1, a + e, a + 1, a + e + 1, a + e]);
        }
    }
}

/// how high a heap lies: poured along a ridge `grat` long (each side), rounded on top; the bite at its front (+z)
fn hoehe(r: f32, hoch: f32, grat: f32, steil: f32, biss: f32, salz: u32) -> impl Fn(f32, f32) -> f32 {
    move |x: f32, z: f32| {
        let q = (x.abs() - grat).max(0.0);
        let d = wurzel(q * q + z * z);
        // (its foot is uneven: here it slid farther)
        let lappen = 1.0 + 0.10 * wolke(x, z, 0.55 * r, salz) + 0.05 * wolke(x, z, 0.22 * r, salz + 1);
        let c = 0.30 * r * 0.35;
        let d = d / lappen;
        let mut h = hoch - (wurzel(d * d + c * c) - c) * steil;
        // (what trickled down lies flatter at the foot)
        if h < 0.16 * hoch {
            h = h * 0.62 + 0.0605 * hoch;
        }
        h += 0.030 * hoch * wolke(x, z, 0.16 * r, salz + 2) + 0.014 * wolke(x, z, 0.35, salz + 3);
        if biss > 0.0 {
            let (bx, bz) = (x - 0.15 * r, z - 0.92 * r);
            let d = wurzel(bx * bx + bz * bz) + 0.12 * wolke(x, z, 0.8, salz + 4);
            // (cut steeper than it would lie; crumbs before it)
            h = h.min((d - biss) * 1.45 + 0.10 + 0.05 * wolke(x, z, 0.4, salz + 5));
        }
        h
    }
}

fn haufen(v: usize, fern: bool) -> W {
    let (gut, gross) = (v % 7, v / 7);
    let mut w = W::neu();
    let r = t::HAUFEN[gross];
    let steil = STEIL[gut];
    let hoch = 0.80 * r * steil;
    let form = |biss: f32| hoehe(r, hoch, if gross == 1 { 0.25 * r } else { 0.0 }, steil, biss, v as u32 * 11);
    let (ganz, h) = (form(0.0), form(if gross == 1 { 0.42 * r } else { 0.0 }));
    berg(&mut w, GUT[gut], match (fern, gross) { (true, _) => [16, 6], (_, 0) => [56, 18], _ => [96, 34] }, 1.35 * r + 0.3 * r * gross as f32, v as u32, &ganz, &h);
    w
}

/// a small heap of something loose with its middle at the origin: about `r` m round, `hoch` high
pub(in super::super) fn lose(w: &mut W, s: Stoff, r: f32, hoch: f32, salz: u32) {
    let h = hoehe(r, hoch, 0.0, 1.12 * hoch / r, 0.0, salz);
    berg(w, s, [22, 7], 1.35 * r, salz, &h, &h);
}

/// a box of concrete blocks, open to the front; what is in it lies against its back
fn kiste(gut: usize, fern: bool) -> W {
    let [b, l] = t::SCHUETTBOX;
    let hoch = 2.4;
    let mut w = W::neu();
    let (a, c) = (0.5 * b, 0.5 * l);
    // ---- the walls: blocks of 1.6 x 0.8 x 0.4 (half of a wall that two boxes share), each course half a block on
    if fern {
        for s in [-1.0f32, 1.0] {
            w.quader(BETON, farben::BETON, [s * (a - 0.2), 0.0], [0.4, l], [-0.2, hoch]);
        }
        w.quader(BETON, farben::BETON, [0.0, -c + 0.4], [b - 0.8, 0.8], [-0.2, hoch]);
    } else {
        let farbe = |n: u32| [farben::BETON, farben::BETON, farben::STEIN, farben::GRAU][(wuerfel(n, 7) * 4.0) as usize % 4];
        for reihe in 0..3 {
            let y = [0.8 * reihe as f32 + 0.006, 0.8 * (reihe + 1) as f32 - 0.006];
            let ab = if reihe % 2 == 0 { 0.0 } else { 0.8 };
            for s in [-1.0f32, 1.0] {
                let mut z = -c - ab;
                let mut n = 0;
                while z < c - 0.05 {
                    let (z0, z1) = (z.max(-c), (z + 1.6).min(c));
                    // (the wall steps down towards the front)
                    if z1 - z0 > 0.2 && !(reihe == 2 && z0 > 0.35 * l) {
                        w.quader(BETON, farbe(reihe as u32 * 40 + n + if s > 0.0 { 20 } else { 0 }), [s * (a - 0.2), 0.5 * (z0 + z1)], [0.4, z1 - z0 - 0.012], y);
                    }
                    z += 1.6;
                    n += 1;
                }
            }
            let mut x = -a + 0.4 - ab;
            let mut n = 0;
            while x < a - 0.45 {
                let (x0, x1) = (x.max(-a + 0.4), (x + 1.6).min(a - 0.4));
                if x1 - x0 > 0.2 {
                    w.quader(BETON, farbe(reihe as u32 * 40 + n + 140), [0.5 * (x0 + x1), -c + 0.4], [x1 - x0 - 0.012, 0.8], y);
                    if reihe == 2 {
                        for q in [0.27f32, 0.73] {
                            w.quader(BETON, farben::BETON, [x0 + (x1 - x0) * q, -c + 0.4], [0.30, 0.30], [y[1], y[1] + 0.10]);
                        }
                    }
                }
                x += 1.6;
                n += 1;
            }
        }
    }
    // ---- what is in it: a sheet of heights over the box's floor
    let (nx, nz) = if fern { (6usize, 7usize) } else { (20, 26) };
    let (x0, x1, z0, z1) = (-a + 0.38, a - 0.38, -c + 0.78, c + 0.4);
    let steil = STEIL[gut];
    let salz = 200 + gut as u32 * 7;
    let voll = 1.75 + 0.35 * wuerfel(salz, 3);
    let h = |x: f32, z: f32| {
        let q = (x.abs() - 0.45 * a).max(0.0);
        let back = z - z0 - 0.9;
        let d = back.max(0.0) + 0.05 * back.abs();
        let mut y = voll - (wurzel(d * d + 0.8) - 0.9) * steil - 0.42 * q + 0.10 * wolke(x, z, 1.3, salz) + 0.05 * wolke(x, z, 0.5, salz + 1);
        let (bx, bz) = (x + 0.3, z - 0.80 * c);
        let e = wurzel(bx * bx + bz * bz) + 0.15 * wolke(x, z, 0.9, salz + 2);
        y = y.min((e - 1.35) * 1.4 + 0.06);
        if y < 0.12 { y = y * 0.5 + 0.03 }
        y
    };
    let netz = w.b.netz(GUT[gut]);
    let o = netz.0.len() as u32;
    for k in 0..=nz {
        for i in 0..=nx {
            let (x, z) = (x0 + (x1 - x0) * i as f32 / nx as f32, z0 + (z1 - z0) * k as f32 / nz as f32);
            let e = 0.10;
            netz.0.push([x, h(x, z).max(-0.06), z]);
            netz.1.push(einheit([h(x - e, z) - h(x + e, z), 2.0 * e, h(x, z - e) - h(x, z + e)]));
            netz.2.push([x / JE_HAUFEN + 0.21 * gut as f32, 1.2 * z / JE_HAUFEN]);
        }
    }
    let e = nx as u32 + 1;
    for k in 0..nz as u32 {
        for i in 0..nx as u32 {
            let a = o + k * e + i;
            netz.3.extend([a, a + e, a + 1, a + 1, a + e, a + e + 1]);
        }
    }
    w
}

/// scrap, rubble, timber: a rough heap and what sticks out of it
fn schrott(v: usize, fern: bool) -> W {
    let r = t::SCHROTT;
    let mut w = W::neu();
    let salz = 400 + 31 * v as u32;
    let hoch = 2.9;
    let f = hoehe(r, hoch, 0.18 * r, 0.72, 0.0, salz);
    let rauh = move |x: f32, z: f32| { let h = f(x, z); if h > 0.05 { h + 0.22 * wolke(x, z, 0.9, salz + 7) + 0.12 * wolke(x, z, 0.4, salz + 8) } else { h } };
    let stoff = [SCHROTT, TRUEMMER, ALTHOLZ][v];
    berg(&mut w, stoff, if fern { [14, 5] } else { [46, 16] }, 1.5 * r, v as u32, &rauh, &rauh);
    if fern {
        return w;
    }
    for i in 0..[46u32, 30, 44][v] {
        let k = |n: u32| wuerfel(salz + i * 13, n);
        let (a, d) = (k(1) * TAU, r * 0.92 * wurzel(k(2)));
        let (x, z) = (d * cos(a) * 1.1, d * sin(a) * 0.95);
        let y = rauh(x, z).max(0.05);
        let q = k(3) * TAU;
        let hin = einheit([cos(q), 0.9 * k(4) - 0.15, sin(q)]);
        let l = [0.8f32, 0.5, 1.1][v] * (0.5 + 1.4 * k(5));
        let (p, e) = ([x - hin[0] * 0.3 * l, y - hin[1] * 0.3 * l - 0.05, z - hin[2] * 0.3 * l], [x + hin[0] * l, y + hin[1] * l, z + hin[2] * l]);
        match (v, i % 5) {
            (0, 0 | 1) => { let b = 0.05 + 0.10 * k(6); w.b.rohr(if k(7) < 0.7 { ROSTIG } else { LACKIERT }, [farben::ROST, farben::STAHL, farben::BLAU, farben::ROST][(k(8) * 4.0) as usize % 4], p, e, [b, b], 8) }
            (0, 2) => { let q = einheit([hin[2], 0.0, -hin[0]]); w.balken_an(ROSTIG, farben::ROST, p, e, q, [-0.09, 0.09], [-0.02, 0.0]); w.balken_an(ROSTIG, farben::ROST, p, e, q, [-0.01, 0.01], [0.0, 0.16]); }
            (0, _) => {
                // (a bent sheet)
                let q = einheit([hin[2], 0.3 * k(9), -hin[0]]);
                let b = 0.3 + 0.4 * k(6);
                let m = [0.5 * (p[0] + e[0]), 0.5 * (p[1] + e[1]) + 0.16, 0.5 * (p[2] + e[2])];
                let s = |o: V, t: f32| [o[0] + q[0] * t, o[1] + q[1] * t, o[2] + q[2] * t];
                let f = [farben::STAHL_HELL, farben::ROT, farben::WEISS, farben::TUER_GRUEN, farben::GELB][(k(10) * 5.0) as usize % 5];
                w.platte_beide(LACKIERT, f, &[p, m, s(m, b), s(p, b)], super::kreuz(super::minus(m, p), q));
                w.platte_beide(LACKIERT, f, &[m, e, s(e, b), s(m, b)], super::kreuz(super::minus(e, m), q));
            }
            (1, 0) => w.b.stab(ROSTIG, farben::ROST, p, [e[0], e[1] + 0.4, e[2]], 0.03),
            (1, _) => w.quader_an(BETON, [farben::BETON, farben::KAMIN, farben::STEIN][(k(8) * 3.0) as usize % 3], [x, z], [0.3 + 0.7 * k(6), 0.25 + 0.4 * k(7)], [y - 0.2, y + 0.10 + 0.18 * k(9)], q),
            _ => { let q = einheit([hin[2], 0.0, -hin[0]]); let b = 0.04 + 0.08 * k(6); w.balken_an(super::super::stoffe::BRETT, [farben::HOLZ, farben::HOLZ_GRAU, farben::HOLZ_HELL, farben::HOLZ_DUNKEL][(k(8) * 4.0) as usize % 4], p, e, q, [-b, b], [-0.02, 0.03 + 0.06 * k(7)]) }
        }
    }
    w
}
