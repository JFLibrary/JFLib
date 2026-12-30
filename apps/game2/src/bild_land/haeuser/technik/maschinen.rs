// bild_land/haeuser/technik/maschinen -- what works in yards: a tractor, a trailer that tips, an excavator on tracks, a forklift.  Their front to +z, the
// foot between the wheels

use alloc::vec::Vec;

use landstrich::math::{cos, sin};
use landstrich::typen::Dingart;

use super::super::dinge::{Modell, W};
use super::super::farben::{self, Fach};
use super::super::form::{einheit, V};
use super::super::stoffe::{BRETT, GLATT, LACK, WELLE};
use super::super::stoffe_anlagen::{ERDE, JE_HAUFEN, KIES, LACKIERT, ROSTIG, VERZINKT};
use super::{stufen, TAU};
use crate::bild_land::Stoff;

/// variants
pub fn zahl(a: Dingart) -> Option<usize> {
    match a {
        Dingart::Traktor | Dingart::Anhaenger => Some(3),
        Dingart::Bagger | Dingart::Gabelstapler => Some(1),
        _ => None,
    }
}

pub fn modell(a: Dingart, v: usize) -> Option<Modell> {
    Some(match a {
        Dingart::Traktor => stufen(traktor(v, false), traktor(v, true), 0.0036, 0.055),
        Dingart::Anhaenger => stufen(anhaenger(v, false), anhaenger(v, true), 0.0036, 0.055),
        Dingart::Bagger => stufen(bagger(false), bagger(true), 0.0036, 0.06),
        Dingart::Gabelstapler => stufen(stapler(false), stapler(true), 0.0036, 0.06),
        _ => return None,
    })
}

impl W {
    /// an outline [z, y] (convex, in turn) drawn out from x[0] to x[1]
    fn zug(&mut self, s: Stoff, f: Fach, x: [f32; 2], p: &[[f32; 2]]) {
        let n = p.len();
        let m = p.iter().fold([0.0f32; 2], |m, q| [m[0] + q[0] / n as f32, m[1] + q[1] / n as f32]);
        for (x, s_) in [(x[0], -1.0f32), (x[1], 1.0)] {
            let e: Vec<V> = p.iter().map(|q| [x, q[1], q[0]]).collect();
            if n <= 8 { self.platte(s, f, &e, [s_, 0.0, 0.0]) } else {
                for i in 1..n - 1 {
                    self.platte(s, f, &[e[0], e[i], e[i + 1]], [s_, 0.0, 0.0]);
                }
            }
        }
        for i in 0..n {
            let (a, b) = (p[i], p[(i + 1) % n]);
            let (dz, dy) = (b[0] - a[0], b[1] - a[1]);
            let q = [0.5 * (a[0] + b[0]) - m[0], 0.5 * (a[1] + b[1]) - m[1]];
            let k = if dy * q[0] - dz * q[1] < 0.0 { -1.0 } else { 1.0 };
            self.platte(s, f, &[[x[0], a[1], a[0]], [x[1], a[1], a[0]], [x[1], b[1], b[0]], [x[0], b[1], b[0]]], [0.0, -dz * k, dy * k]);
        }
    }

    /// a wheel, its axle along x: a tyre with shoulders (`stollen`: with lugs across), its rim in a colour, a hub
    fn reifen(&mut self, [x, y, z]: V, r: f32, b: f32, f: Fach, stollen: bool, fern: bool) {
        let h = 0.5 * b;
        let n = if fern { 9 } else { 20 };
        let (a, e) = ([x - h, y, z], [x + h, y, z]);
        self.achse(GLATT, farben::REIFEN, a, e, &[[0.02, 0.55 * r], [0.0, 0.80 * r], [0.12 * b, 0.95 * r], [0.24 * b, r], [0.76 * b, r], [0.88 * b, 0.95 * r], [b, 0.80 * r], [b - 0.02, 0.55 * r]], n);
        for s in [-1.0f32, 1.0] {
            let o = |t: f32| [x + s * t, y, z];
            self.achse(LACKIERT, f, o(0.12 * b), o(h), &if s > 0.0 { [[0.0, 0.30 * r], [0.06, 0.50 * r], [h - 0.12 * b - 0.01, 0.57 * r]] } else { [[0.0, 0.30 * r], [0.06, 0.50 * r], [h - 0.12 * b - 0.01, 0.57 * r]] }, if fern { 7 } else { 14 });
            self.rolle(LACKIERT, f, o(0.0), o(0.14 * b), 0.31 * r, if fern { 6 } else { 12 });
            if !fern {
                self.rolle(LACKIERT, farben::STAHL_DUNKEL, o(0.0), o(0.32 * b), 0.13 * r, 8);
            }
        }
        if stollen && !fern {
            for i in 0..18 {
                let w = i as f32 * TAU / 18.0;
                let s = if i % 2 == 0 { 1.0f32 } else { -1.0 };
                let p = |w: f32, r: f32, x_: f32| [x + x_, y + r * sin(w), z + r * cos(w)];
                self.b.stab(GLATT, farben::REIFEN, p(w, 0.995 * r, 0.05 * s), p(w + 0.22, 0.965 * r, 0.92 * h * s), 0.055);
            }
        }
    }
}

fn traktor(v: usize, fern: bool) -> W {
    let mut w = W::neu();
    let f = [farben::GRUEN, farben::ROT, farben::BLAU][v];
    let felge = [farben::GELB, farben::WEISS, farben::GRAU][v];
    let dunkel = farben::STAHL_DUNKEL;
    // ---- the bonnet falls to the front, its grille, lamps; engine and gearbox under it
    w.zug(LACKIERT, f, [-0.33, 0.33], &[[0.22, 0.98], [1.78, 0.98], [1.88, 1.10], [1.86, 1.34], [1.70, 1.46], [0.22, 1.60]]);
    w.zug(LACKIERT, dunkel, [-0.24, 0.24], &[[-1.15, 0.60], [1.70, 0.60], [1.78, 0.98], [-1.15, 1.0]]);
    w.quader(LACKIERT, dunkel, [0.0, 1.35], [1.25, 0.16], [0.42, 0.56]);
    w.quader(LACKIERT, dunkel, [0.0, -0.65], [1.2, 0.26], [0.68, 0.94]);
    // ---- wheels, the wings over the rear ones
    for q in [-1.0f32, 1.0] {
        w.reifen([q * 0.88, 0.82, -0.65], 0.82, 0.42, felge, true, fern);
        w.reifen([q * 0.76, 0.52, 1.35], 0.52, 0.28, felge, true, fern);
        let n = if fern { 3 } else { 6 };
        let p = |i: usize, r: f32| { let a = 0.30 + 2.3 * i as f32 / n as f32; [0.82 + r * sin(a), -0.65 + r * cos(a)] };
        let (x0, x1) = (q * 0.62, q * 1.10);
        for i in 0..n {
            let (a, b) = (p(i, 0.92), p(i + 1, 0.92));
            let m = einheit([0.0, a[0] + b[0] - 1.64, a[1] + b[1] + 1.30]);
            w.platte_beide(LACKIERT, f, &[[x0, a[0], a[1]], [x1, a[0], a[1]], [x1, b[0], b[1]], [x0, b[0], b[1]]], m);
        }
    }
    // ---- the cab: glass between posts, a roof with a rim
    w.zug(LACK, farben::GLAS, [-0.60, 0.60], &[[-1.18, 1.10], [0.16, 1.10], [0.10, 2.34], [-1.10, 2.34]]);
    for q in [-1.0f32, 1.0] {
        for (a, b) in [([-1.20f32, 1.05f32], [-1.12f32, 2.36f32]), ([0.18, 1.05], [0.12, 2.36]), ([-0.42, 1.10], [-0.42, 2.36])] {
            w.b.stab(LACKIERT, f, [q * 0.61, a[1], a[0]], [q * 0.61, b[1], b[0]], 0.075);
        }
        if !fern {
            w.b.stab(LACKIERT, dunkel, [q * 0.62, 1.62, -0.36], [q * 0.62, 1.62, 0.08], 0.03);
            // (steps, a mirror on its arm)
            for i in 0..3 {
                w.quader(LACKIERT, dunkel, [q * (0.66 - 0.02 * i as f32), 0.28], [0.26, 0.24], [0.42 + 0.26 * i as f32, 0.45 + 0.26 * i as f32]);
            }
            w.b.stab(LACKIERT, dunkel, [q * 0.62, 2.10, 0.13], [q * 0.98, 2.16, 0.24], 0.025);
            w.quader(LACKIERT, dunkel, [q * 1.02, 0.24], [0.17, 0.05], [1.92, 2.22]);
            // (lamps in front, behind, on the roof)
            w.rolle(GLATT, farben::LICHT, [q * 0.20, 1.24, 1.84], [q * 0.20, 1.24, 1.895], 0.075, 10);
            w.quader(GLATT, farben::ROT, [q * 0.98, -1.50], [0.14, 0.05], [1.18, 1.28]);
            w.quader(GLATT, farben::LICHT, [q * 0.50, 0.24], [0.16, 0.05], [2.42, 2.50]);
        }
    }
    w.zug(LACKIERT, if v == 1 { farben::WEISS } else { f }, [-0.70, 0.70], &[[-1.28, 2.36], [0.26, 2.36], [0.26, 2.44], [0.16, 2.54], [-1.16, 2.54], [-1.28, 2.44]]);
    w.b.rohr(ROSTIG, farben::ROST, [0.40, 1.35, 0.75], [0.40, 2.45, 0.75], [0.045, 0.045], if fern { 4 } else { 8 });
    if !fern {
        for i in 0..6 {
            w.quader(LACKIERT, dunkel, [0.0, 1.875], [0.50, 0.012], [1.00 + 0.055 * i as f32, 1.03 + 0.055 * i as f32]);
            for q in [-1.0f32, 1.0] {
                w.quader(GLATT, farben::SCHWARZ, [q * 0.332, 0.95 + 0.11 * i as f32], [0.008, 0.07], [1.12, 1.34]);
            }
        }
        // ---- weights in front; the arms behind that lift, the hook
        for i in 0..5 {
            w.quader(LACKIERT, dunkel, [-0.24 + 0.12 * i as f32, 1.94], [0.10, 0.22], [0.62, 0.92]);
        }
        for q in [-1.0f32, 1.0] {
            w.b.stab(LACKIERT, dunkel, [q * 0.26, 0.62, -1.10], [q * 0.38, 0.52, -1.95], 0.06);
            w.b.stab(LACKIERT, dunkel, [q * 0.30, 1.14, -1.15], [q * 0.35, 0.55, -1.65], 0.04);
        }
        w.b.stab(LACKIERT, dunkel, [0.0, 1.05, -1.14], [0.0, 0.92, -1.80], 0.05);
        w.quader(LACKIERT, dunkel, [0.0, -1.35], [0.22, 0.40], [0.46, 0.54]);
    }
    w
}

/// a trailer that tips: steel sides with ribs on a frame; empty, with earth, with gravel
fn anhaenger(v: usize, fern: bool) -> W {
    let mut w = W::neu();
    let f = [farben::TUER_GRUEN, farben::ROT, farben::BLAU][v];
    let dunkel = farben::STAHL_DUNKEL;
    let (b, z0, z1, u, o) = (1.17f32, -2.62f32, 2.02f32, 0.98f32, 1.68f32);
    w.quader(BRETT, farben::HOLZ_DUNKEL, [0.0, -0.3], [2.3, 4.6], [u - 0.06, u]);
    for s in [-1.0f32, 1.0] {
        w.quader(LACKIERT, f, [s * b, -0.3], [0.05, z1 - z0], [u, o]);
        w.quader(LACKIERT, f, [0.0, if s > 0.0 { z1 } else { z0 }], [2.0 * b, 0.05], [u, o]);
        w.quader(LACKIERT, dunkel, [s * 0.42, -0.3], [0.09, 4.5], [0.74, u - 0.06]);
        for z in [-1.62f32, 1.02] {
            w.reifen([s * 0.94, 0.46, z], 0.46, 0.26, farben::WEISS, false, fern);
        }
        if !fern {
            for i in 0..=6 {
                w.quader(LACKIERT, f, [s * (b + 0.045), z0 + 0.05 + (z1 - z0 - 0.1) * i as f32 / 6.0], [0.05, 0.09], [u - 0.05, o]);
            }
            w.quader(LACKIERT, f, [s * (b + 0.03), -0.3], [0.09, z1 - z0 + 0.06], [o - 0.03, o + 0.05]);
            w.quader(GLATT, farben::ROT, [s * 0.95, z0 - 0.04], [0.20, 0.04], [0.80, 0.90]);
        }
    }
    for z in [-1.62f32, 1.02] {
        w.quader(LACKIERT, dunkel, [0.0, z], [1.7, 0.11], [0.40, 0.52]);
        w.quader(LACKIERT, dunkel, [0.0, z], [0.95, 0.5], [0.52, 0.74]);
    }
    for s in [-1.0f32, 1.0] {
        w.b.stab(LACKIERT, dunkel, [s * 0.42, 0.62, 1.25], [0.0, 0.52, 3.30], 0.09);
    }
    w.b.stab(LACKIERT, dunkel, [0.0, 0.52, 3.25], [0.0, 0.50, 3.62], 0.08);
    if !fern {
        // (what tips it, a leg to stand on)
        w.b.rohr(VERZINKT, farben::STAHL_HELL, [0.0, 0.55, -0.3], [0.0, 0.95, -0.1], [0.08, 0.07], 8);
        w.b.stab(LACKIERT, dunkel, [0.10, 0.0, 2.75], [0.10, 0.62, 2.75], 0.06);
    }
    if v > 0 {
        // ---- its load: a ridge that falls to all sides
        let s = if v == 1 { ERDE } else { KIES };
        let n = if fern { 4 } else { 10 };
        let hoch = |i: usize, k: usize| {
            let (a, c) = (i as f32 / n as f32 * 2.0 - 1.0, k as f32 / 4.0 * 2.0 - 1.0);
            let d = 1.0 - a.abs().max(0.9 * c.abs());
            u + 0.46 + 0.62 * d.min(0.55) + 0.05 * sin(i as f32 * 2.1 + k as f32 * 1.3)
        };
        let p = |i: usize, k: usize| [(k as f32 / 4.0 * 2.0 - 1.0) * (b - 0.02), hoch(i, k), z0 + (z1 - z0) * i as f32 / n as f32];
        for i in 0..n {
            for k in 0..4 {
                let e = [p(i, k), p(i, k + 1), p(i + 1, k + 1), p(i + 1, k)];
                let q = super::super::form::kreuz(super::super::form::minus(e[2], e[0]), super::super::form::minus(e[1], e[3]));
                let q = if q[1] < 0.0 { [-q[0], -q[1], -q[2]] } else { q };
                w.b.flaeche(s, &e, einheit(q), &e.map(|q| [q[0] / JE_HAUFEN, q[2] / JE_HAUFEN]));
            }
        }
    }
    w
}

fn bagger(fern: bool) -> W {
    let mut w = W::neu();
    let (f, dunkel) = (farben::GELB, farben::STAHL_DUNKEL);
    // ---- tracks: round at both ends, their shoes, rollers
    for q in [-1.0f32, 1.0] {
        let x = [q * 1.0 - 0.27, q * 1.0 + 0.27];
        let n = if fern { 3 } else { 6 };
        let mut p: Vec<[f32; 2]> = Vec::new();
        for i in 0..=n {
            let a = -0.25 * TAU + 0.5 * TAU * i as f32 / n as f32;
            p.push([1.38 + 0.42 * cos(a), 0.42 + 0.42 * sin(a)]);
        }
        for i in 0..=n {
            let a = 0.25 * TAU + 0.5 * TAU * i as f32 / n as f32;
            p.push([-1.38 + 0.42 * cos(a), 0.42 + 0.42 * sin(a)]);
        }
        w.zug(LACKIERT, dunkel, x, &p);
        if !fern {
            for i in 0..17 {
                let z = -1.44 + 0.18 * i as f32;
                for y in [0.0f32, 0.84] {
                    w.quader(ROSTIG, farben::ROST, [q, z], [0.60, 0.13], [y - 0.02, y + 0.025]);
                }
            }
            for i in 0..5 {
                let z = -1.38 + 0.69 * i as f32;
                let r = if i % 4 == 0 { 0.30 } else { 0.13 };
                let y = if i % 4 == 0 { 0.42 } else { 0.20 };
                w.rolle(LACKIERT, f, [q * 1.0 + q * 0.26, y, z], [q * 1.0 + q * 0.31, y, z], r, 12);
            }
        }
    }
    w.quader(LACKIERT, dunkel, [0.0, 0.0], [1.7, 1.5], [0.35, 0.82]);
    w.b.dreh(LACKIERT, dunkel, [0.0, 0.80, 0.0], &[[0.70, 0.0], [0.70, 0.22]], if fern { 8 } else { 18 });
    // ---- the house that turns: a weight behind, the engine's flaps, a rail
    w.zug(LACKIERT, f, [-1.18, 1.18], &[[-1.55, 1.02], [1.10, 1.02], [1.10, 1.42], [0.30, 1.92], [-1.30, 1.92]]);
    w.zug(LACKIERT, dunkel, [-1.20, 1.20], &[[-2.0, 1.12], [-1.50, 1.02], [-1.28, 1.96], [-1.72, 1.96], [-2.0, 1.72]]);
    // (its cab)
    w.zug(LACK, farben::GLAS, [-1.12, -0.24], &[[0.12, 1.10], [1.34, 1.10], [1.44, 1.75], [1.20, 2.86], [0.12, 2.86]]);
    w.zug(LACKIERT, f, [-1.16, -0.20], &[[0.08, 1.04], [1.36, 1.04], [1.44, 1.62], [0.08, 1.62]]);
    w.zug(LACKIERT, f, [-1.18, -0.18], &[[0.04, 2.84], [1.26, 2.84], [1.18, 2.96], [0.10, 2.96]]);
    for x in [-1.14f32, -0.22] {
        w.b.stab(LACKIERT, f, [x, 1.6, 0.12], [x, 2.86, 0.12], 0.08);
        w.b.stab(LACKIERT, f, [x, 1.6, 1.42], [x, 2.86, 1.20], 0.07);
        if !fern {
            w.b.stab(LACKIERT, f, [x, 1.6, 0.66], [x, 2.86, 0.66], 0.05);
        }
    }
    // ---- the arm: a boom with a knee, the stick, the bucket with its teeth, the rams that move them
    let x = [0.12f32, 0.48f32];
    w.zug(LACKIERT, f, x, &[[0.75, 1.30], [1.10, 1.30], [2.75, 3.55], [2.55, 3.95]]);
    w.zug(LACKIERT, f, x, &[[2.55, 3.95], [2.75, 3.55], [4.55, 3.86], [4.55, 4.10]]);
    w.zug(LACKIERT, f, [0.17, 0.43], &[[4.20, 4.45], [4.62, 4.50], [5.42, 1.75], [5.22, 1.68]]);
    w.zug(ROSTIG, farben::ROST, [-0.18, 0.78], &[[5.00, 1.70], [5.52, 1.78], [5.60, 1.30], [5.30, 0.86], [4.80, 0.84], [4.52, 1.12]]);
    if !fern {
        for i in 0..5 {
            w.b.stab(LACKIERT, dunkel, [-0.10 + 0.20 * i as f32, 1.16, 4.56], [-0.10 + 0.20 * i as f32, 1.26, 4.32], 0.07);
        }
        for x in [0.04f32, 0.56] {
            w.b.rohr(LACKIERT, dunkel, [x, 1.30, 1.25], [x, 2.35, 1.95], [0.09, 0.09], 10);
            w.b.rohr(VERZINKT, farben::STAHL_HELL, [x, 2.35, 1.95], [x, 3.30, 2.55], [0.05, 0.05], 8);
        }
        w.b.rohr(LACKIERT, dunkel, [0.30, 4.12, 2.85], [0.30, 4.48, 3.75], [0.085, 0.085], 10);
        w.b.rohr(VERZINKT, farben::STAHL_HELL, [0.30, 4.48, 3.75], [0.30, 4.62, 4.32], [0.045, 0.045], 8);
        w.b.rohr(LACKIERT, dunkel, [0.30, 3.90, 4.86], [0.30, 2.95, 5.20], [0.075, 0.075], 10);
        w.b.rohr(VERZINKT, farben::STAHL_HELL, [0.30, 2.95, 5.20], [0.30, 1.95, 5.60], [0.04, 0.04], 8);
        // (flaps with slits, a rail, the exhaust, hoses)
        for i in 0..7 {
            w.quader(GLATT, farben::SCHWARZ, [1.182, -1.05 + 0.14 * i as f32], [0.01, 0.08], [1.25, 1.70]);
        }
        w.gelaender(&[[1.10, 1.92, 0.25], [1.10, 1.92, -1.20], [-1.10, 1.92, -1.20], [-1.10, 1.92, -0.15]], 0.75, 1.3, false);
        w.b.rohr(ROSTIG, farben::ROST, [0.75, 1.9, -0.9], [0.75, 2.35, -0.9], [0.05, 0.05], 8);
        w.b.stab(GLATT, farben::SCHWARZ, [0.22, 3.98, 2.62], [0.22, 4.14, 4.40], 0.05);
        w.b.stab(GLATT, farben::SCHWARZ, [0.38, 3.98, 2.62], [0.38, 4.14, 4.40], 0.05);
        w.quader(GLATT, farben::ORANGE, [-0.70, 0.35], [0.12, 0.12], [2.96, 3.08]);
    }
    w
}

fn stapler(fern: bool) -> W {
    let mut w = W::neu();
    let (f, dunkel) = (farben::ORANGE, farben::STAHL_DUNKEL);
    w.zug(LACKIERT, f, [-0.52, 0.52], &[[-1.02, 0.28], [0.42, 0.22], [0.42, 0.52], [-0.05, 0.60], [-0.12, 1.02], [-0.92, 1.06], [-1.18, 0.86], [-1.20, 0.42]]);
    w.zug(LACKIERT, dunkel, [-0.50, 0.50], &[[0.20, 0.52], [0.44, 0.52], [0.40, 1.12], [0.28, 1.12]]);
    for q in [-1.0f32, 1.0] {
        w.reifen([q * 0.46, 0.30, 0.30], 0.30, 0.22, farben::WEISS, false, fern);
        w.reifen([q * 0.42, 0.24, -0.88], 0.24, 0.20, farben::WEISS, false, fern);
        // (the guard over one's head)
        w.b.stab(LACKIERT, dunkel, [q * 0.46, 1.0, 0.40], [q * 0.44, 2.10, 0.12], 0.06);
        w.b.stab(LACKIERT, dunkel, [q * 0.46, 1.0, -0.86], [q * 0.44, 2.10, -0.74], 0.06);
        w.b.stab(LACKIERT, dunkel, [q * 0.44, 2.10, 0.14], [q * 0.44, 2.10, -0.76], 0.06);
        // (the mast, a fork)
        w.quader(LACKIERT, dunkel, [q * 0.32, 0.62], [0.09, 0.15], [0.08, 2.16]);
        w.quader(VERZINKT, farben::STAHL, [q * 0.30, 0.78], [0.13, 0.05], [0.08, 0.62]);
        w.zug(VERZINKT, farben::STAHL, [q * 0.30 - 0.065, q * 0.30 + 0.065], &[[0.76, 0.06], [1.86, 0.06], [1.86, 0.075], [0.80, 0.115], [0.76, 0.115]]);
    }
    for y in [0.30f32, 0.58] {
        w.quader(LACKIERT, dunkel, [0.0, 0.73], [0.94, 0.05], [y, y + 0.09]);
    }
    w.quader(LACKIERT, dunkel, [0.0, 0.62], [0.60, 0.08], [2.06, 2.16]);
    if fern {
        w.quader(LACKIERT, dunkel, [0.0, -0.31], [0.9, 0.9], [2.08, 2.12]);
        return w;
    }
    for i in 0..7 {
        w.b.stab(LACKIERT, dunkel, [-0.44, 2.11, 0.08 - 0.13 * i as f32], [0.44, 2.11, 0.08 - 0.13 * i as f32], 0.035);
    }
    // ---- the seat, the wheel, the ram that lifts, a grate for the load to lean on, a lamp that flashes
    w.zug(GLATT, farben::SCHWARZ, [-0.24, 0.24], &[[-0.62, 1.04], [-0.14, 1.04], [-0.14, 1.14], [-0.50, 1.16], [-0.60, 1.62], [-0.70, 1.62]]);
    w.b.stab(LACKIERT, dunkel, [0.0, 1.08, 0.32], [0.0, 1.30, 0.12], 0.05);
    w.rolle(GLATT, farben::SCHWARZ, [0.0, 1.29, 0.13], [0.0, 1.315, 0.105], 0.17, 14);
    w.b.rohr(VERZINKT, farben::STAHL_HELL, [0.0, 0.2, 0.60], [0.0, 2.05, 0.60], [0.045, 0.045], 8);
    for i in 0..5 {
        w.b.stab(LACKIERT, dunkel, [-0.40 + 0.20 * i as f32, 0.62, 0.74], [-0.40 + 0.20 * i as f32, 1.10, 0.74], 0.03);
    }
    w.b.stab(LACKIERT, dunkel, [-0.42, 1.10, 0.74], [0.42, 1.10, 0.74], 0.035);
    w.b.dreh(GLATT, farben::ORANGE, [0.30, 2.12, -0.68], &[[0.05, 0.0], [0.05, 0.10], [0.0, 0.13]], 8);
    w.quader(WELLE, f, [0.0, -1.0], [0.60, 0.10], [0.58, 0.80]);
    w
}
