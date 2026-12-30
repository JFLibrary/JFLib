// bild_land/haeuser/baugeraet -- what stands on a building site and is no vehicle: the slewing crane, the small mixer
//
// The crane is a top slewing one: hook at 31 m, 30 m reach.  Its measures are those of cranes of its size (tower sections of 3 m with bolted joints, a ladder with
// a landing every second section, a jib with three chords, a trolley, four falls of rope, slabs of ballast), it is nobody's in particular.

use alloc::vec::Vec;

use super::dinge::W;
use super::farben::{self, Fach};
use super::form::V;
use super::stoffe::LACK;
use crate::bild_land::Stoff;
use crate::bild_weite::Netz;

/// where its tower ends, its jib runs
const TURM: f32 = 30.0;
const AUSLEGER: f32 = 33.0;
const WEITE: f32 = 30.0;
/// half a tower section
const T: f32 = 0.62;

fn quer(w: &mut W, f: Fach, a: V, b: V, d: f32) {
    w.stab(f, a, b, d);
}

/// a railing round a rectangle [x0, z0, x1, z1] on a floor at y; which of its sides (-z, +x, +z, -x)
fn gelaender(w: &mut W, f: Fach, [x0, z0, x1, z1]: [f32; 4], y: f32, seiten: [bool; 4]) {
    let e = [[x0, z0], [x1, z0], [x1, z1], [x0, z1]];
    for (i, _) in seiten.iter().enumerate().filter(|s| *s.1) {
        let (a, b) = (e[i], e[(i + 1) % 4]);
        let lang = (b[0] - a[0]).abs() + (b[1] - a[1]).abs();
        let n = ((lang / 1.4) as usize).max(1);
        for h in [0.55f32, 1.05] {
            quer(w, f, [a[0], y + h, a[1]], [b[0], y + h, b[1]], 0.035);
        }
        quer(w, f, [a[0], y + 0.06, a[1]], [b[0], y + 0.06, b[1]], 0.05);
        for k in 0..=n {
            let t = k as f32 / n as f32;
            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            quer(w, f, [p[0], y, p[1]], [p[0], y + 1.05, p[1]], 0.04);
        }
    }
}

/// the crane -> what one sees of it from afar
pub(super) fn kran(w: &mut W) -> Vec<(Stoff, Netz)> {
    let (f, dunkel, stahl) = (farben::GELB, farben::STAHL_DUNKEL, farben::STAHL);
    // ---- its foundation: a slab with a chamfer, four feet with their nuts, the box with its switches, its cable
    w.kiste(farben::BETON, [0.0, 0.0], [4.6, 4.6], [-0.4, 0.36]);
    w.kiste(farben::BETON, [0.0, 0.0], [4.36, 4.36], [0.36, 0.48]);
    for (x, z) in [(-T, -T), (T, -T), (T, T), (-T, T)] {
        w.kiste(dunkel, [x, z], [0.46, 0.46], [0.48, 0.53]);
        w.kiste(f, [x, z], [0.24, 0.24], [0.53, 0.95]);
        for (p, q) in [(-0.16f32, -0.16f32), (0.16, -0.16), (0.16, 0.16), (-0.16, 0.16)] {
            w.rohr(stahl, [x + p, 0.53, z + q], [x + p, 0.62, z + q], 0.03, 6);
        }
    }
    w.kiste(farben::STAHL_HELL, [1.72, -1.5], [0.42, 0.8], [0.62, 1.72]);
    w.kiste(dunkel, [1.72, -1.5], [0.46, 0.86], [1.72, 1.77]);
    w.kiste(farben::GELB, [1.49, -1.5], [0.02, 0.18], [1.28, 1.46]);
    for z in [-1.8f32, -1.2] {
        w.kiste(dunkel, [1.72, z], [0.34, 0.06], [0.48, 0.62]);
    }
    w.stab(dunkel, [1.6, 0.52, -1.3], [T, 0.55, -0.3], 0.05);
    w.stab(dunkel, [T - 0.1, 0.55, -0.3], [T - 0.1, TURM, -0.3], 0.045);
    // ---- its tower: sections of 3 m
    let n = 10;
    let h = (TURM - 0.5) / n as f32;
    let ecke = |i: usize| [(-T, -T), (T, -T), (T, T), (-T, T)][i % 4];
    for i in 0..4 {
        let (x, z) = ecke(i);
        w.stab(f, [x, 0.5, z], [x, TURM, z], 0.15);
        for k in 0..n {
            let (y0, y1) = (0.5 + h * k as f32, 0.5 + h * (k + 1) as f32);
            let ((a, b), (c, d)) = (ecke(i), ecke(i + 1));
            // (a rung at each joint and half way, two diagonals between them)
            let m = 0.5 * (y0 + y1);
            quer(w, f, [a, y1 - 0.12, b], [c, y1 - 0.12, d], 0.09);
            quer(w, f, [a, m, b], [c, m, d], 0.06);
            quer(w, f, [a, y0 + 0.1, b], [c, m, d], 0.065);
            quer(w, f, [c, m, d], [a, y1 - 0.12, b], 0.065);
            // (the bolted joint)
            w.kiste(dunkel, [x, z], [0.21, 0.21], [y1 - 0.13, y1 + 0.13]);
        }
    }
    // ---- its ladder inside, a landing at every second joint, the ladder on the other side from there
    for k in 0..5 {
        let (y0, y1) = (0.5 + 2.0 * h * k as f32, 0.5 + 2.0 * h * (k + 1) as f32);
        let s = if k % 2 == 0 { 1.0f32 } else { -1.0 };
        for x in [-0.2f32, 0.2] {
            w.stab(stahl, [s * 0.14 + x, y0, s * 0.42], [s * 0.14 + x, y1 + 0.9, s * 0.42], 0.035);
        }
        for i in 0..18 {
            let y = y0 + 0.15 + i as f32 * (y1 - y0) / 18.0;
            w.stab(stahl, [s * 0.14 - 0.2, y, s * 0.42], [s * 0.14 + 0.2, y, s * 0.42], 0.025);
        }
        if k < 4 {
            w.kiste(stahl, [0.0, -s * 0.24], [1.12, 0.62], [y1 - 0.05, y1]);
        }
    }
    // ---- where it turns: a collar, the ring with its teeth and its motor, the frame over it with its landing
    w.kiste(f, [0.0, 0.0], [1.62, 1.62], [TURM, TURM + 0.34]);
    w.dreh(dunkel, [0.0, TURM + 0.34, 0.0], &[[0.80, 0.0], [0.86, 0.04], [0.86, 0.22], [0.80, 0.26]], 20);
    w.rohr(stahl, [0.0, TURM + 0.60, 0.0], [0.0, TURM + 0.68, 0.0], 0.78, 20);
    w.kiste(f, [0.0, 0.0], [1.5, 1.5], [TURM + 0.68, TURM + 1.0]);
    w.rohr(dunkel, [0.55, TURM + 0.45, 0.98], [0.55, TURM + 1.1, 0.98], 0.13, 8);
    w.kiste(stahl, [0.0, -0.1], [2.3, 2.6], [TURM + 1.0, TURM + 1.05]);
    gelaender(w, stahl, [-1.13, -1.38, 1.13, 1.18], TURM + 1.05, [true, false, false, true]);
    for (x, z) in [(-0.6f32, -0.6f32), (0.6, -0.6), (0.6, 0.6), (-0.6, 0.6)] {
        w.stab(f, [x, TURM + 1.05, z], [x, AUSLEGER + 0.1, z], 0.15);
    }
    // ---- its cab beside the jib: a frame, panes all round and down to the feet, a seat with its levers, a lamp under the roof
    let (kx, kz, ky) = (1.62f32, 1.3f32, TURM + 0.72);
    let (kb, kl, kh) = (0.56f32, 0.86f32, 2.06f32);
    w.kiste_aus(LACK, f, [kx, kz], [2.0 * kb, 2.0 * kl], [ky, ky + 0.12]);
    w.kiste_aus(LACK, f, [kx, kz - 0.42], [2.0 * kb, 2.0 * kl - 0.84], [ky + 0.12, ky + 0.92]);
    w.kiste_aus(LACK, farben::WEISS, [kx, kz], [2.0 * kb + 0.14, 2.0 * kl + 0.2], [ky + kh, ky + kh + 0.10]);
    w.kiste(farben::GLAS, [kx, kz], [2.0 * kb - 0.05, 2.0 * kl - 0.05], [ky + 0.12, ky + kh]);
    for (x, z) in [(-kb, -kl), (kb, -kl), (kb, kl), (-kb, kl), (kb, 0.0), (-kb, 0.0)] {
        w.stab(f, [kx + x, ky + 0.1, kz + z], [kx + x, ky + kh, kz + z], 0.07);
    }
    for y in [ky + 0.94, ky + kh - 0.03] {
        for (a, b) in [((-kb, kl), (kb, kl)), ((-kb, -kl), (-kb, kl)), ((kb, -kl), (kb, kl)), ((-kb, -kl), (kb, -kl))] {
            w.stab(f, [kx + a.0, y, kz + a.1], [kx + b.0, y, kz + b.1], 0.06);
        }
    }
    w.stab(dunkel, [kx - 0.3, ky + 1.0, kz + kl + 0.03], [kx + 0.25, ky + 1.7, kz + kl + 0.03], 0.03);
    w.stab(f, [0.6, ky + kh + 0.05, kz - 0.4], [kx, ky + kh + 0.05, kz - 0.4], 0.12);
    w.stab(f, [0.6, ky + 0.06, kz - 0.7], [kx, ky + 0.06, kz - 0.7], 0.12);
    // ---- its jib: two chords below, one above, posts and diagonals in the three planes, a grating to walk on, the rails of the trolley
    let (uy, oy, hb) = (AUSLEGER, AUSLEGER + 1.15, 0.56f32);
    let felder = 20;
    let z = |k: usize| 0.7 + (WEITE - 0.7) * k as f32 / felder as f32;
    for x in [-hb, hb] {
        w.stab(f, [x, uy, 0.6], [x, uy, WEITE], 0.12);
        w.stab(dunkel, [x * 0.86, uy - 0.07, 1.4], [x * 0.86, uy - 0.07, WEITE - 0.3], 0.035);
    }
    w.stab(f, [0.0, oy, 0.6], [0.0, oy, WEITE - 0.7], 0.12);
    for k in 0..felder {
        let (a, b) = (z(k), z(k + 1));
        let m = 0.5 * (a + b);
        for x in [-hb, hb] {
            w.stab(f, [x, uy, a], [0.0, oy, m.min(WEITE - 0.7)], 0.055);
            w.stab(f, [0.0, oy, m.min(WEITE - 0.7)], [x, uy, b], 0.055);
        }
        w.stab(f, [-hb, uy, a], [hb, uy, a], 0.055);
        let s = if k % 2 == 0 { hb } else { -hb };
        w.stab(f, [-s, uy, a], [s, uy, b], 0.045);
    }
    w.stab(f, [-hb, uy, WEITE], [hb, uy, WEITE], 0.12);
    w.kiste(stahl, [0.0, 0.5 * WEITE], [0.34, WEITE - 2.0], [uy + 0.05, uy + 0.08]);
    w.stab(dunkel, [0.16, uy + 0.75, 0.8], [0.16, uy + 0.75, WEITE - 2.5], 0.02);
    // ---- the trolley, four falls of rope, the block with its hook
    let (lz, haken) = (19.0f32, 14.0f32);
    w.kiste(dunkel, [0.0, lz], [1.0, 1.1], [uy - 0.26, uy - 0.16]);
    for (x, q) in [(-0.48f32, -0.42f32), (0.48, -0.42), (-0.48, 0.42), (0.48, 0.42)] {
        w.rohr(stahl, [x - 0.05, uy - 0.12, lz + q], [x + 0.05, uy - 0.12, lz + q], 0.10, 8);
    }
    for (x, q) in [(-0.16f32, -0.2f32), (0.16, -0.2), (-0.16, 0.2), (0.16, 0.2)] {
        w.stab(dunkel, [x, uy - 0.2, lz + q], [x, haken + 0.65, lz + q * 0.7], 0.022);
    }
    w.kiste(farben::GELB, [0.0, lz], [0.10, 0.56], [haken, haken + 0.72]);
    w.kiste(farben::GELB, [0.18, lz], [0.05, 0.56], [haken, haken + 0.72]);
    w.kiste(farben::GELB, [-0.18, lz], [0.05, 0.56], [haken, haken + 0.72]);
    w.rohr(dunkel, [-0.16, haken + 0.45, lz], [0.16, haken + 0.45, lz], 0.22, 12);
    w.rohr(dunkel, [0.0, haken - 0.24, lz], [0.0, haken, lz], 0.05, 6);
    let bogen: Vec<V> = (0..8).map(|i| { let a = 1.5 - i as f32 * 0.62; [0.0, haken - 0.40 + 0.16 * physics::math::sin(a as f64) as f32, lz + 0.16 * physics::math::cos(a as f64) as f32] }).collect();
    for p in bogen.windows(2) {
        w.stab(dunkel, p[0], p[1], 0.06);
    }
    // ---- behind: the shorter arm with its floor and railing, the winch, a cabinet, slabs of ballast that hang in it
    let hinten = -10.2f32;
    for x in [-0.6f32, 0.6] {
        w.stab(f, [x, uy, -0.6], [x, uy, hinten], 0.16);
    }
    for k in 0..8 {
        let a = -0.6 - k as f32 * 1.2;
        w.stab(f, [-0.6, uy, a], [0.6, uy, a], 0.08);
        let s = if k % 2 == 0 { 0.6f32 } else { -0.6 };
        w.stab(f, [-s, uy, a], [s, uy, a - 1.2], 0.06);
    }
    w.kiste(stahl, [0.0, -3.9], [1.1, 6.4], [uy + 0.08, uy + 0.12]);
    gelaender(w, stahl, [-0.64, -7.0, 0.64, -0.8], uy + 0.12, [false, true, false, true]);
    w.rohr(stahl, [-0.36, uy + 0.52, -5.6], [0.36, uy + 0.52, -5.6], 0.30, 14);
    for x in [-0.40f32, 0.36] {
        w.rohr(f, [x, uy + 0.52, -5.6], [x + 0.04, uy + 0.52, -5.6], 0.40, 14);
    }
    w.rohr(dunkel, [-0.2, uy + 0.36, -6.35], [0.42, uy + 0.36, -6.35], 0.19, 10);
    w.kiste(dunkel, [0.0, -6.0], [1.0, 1.4], [uy + 0.12, uy + 0.20]);
    w.kiste_aus(LACK, farben::STAHL_HELL, [0.0, -3.4], [0.62, 1.1], [uy + 0.12, uy + 1.34]);
    w.kiste(dunkel, [0.0, -3.4], [0.66, 1.14], [uy + 1.34, uy + 1.38]);
    for k in 0..5 {
        let m = -7.55 - 0.52 * k as f32;
        w.kiste(farben::BETON, [0.0, m], [1.0, 0.44], [uy - 1.85, uy + 0.30]);
        w.kiste(farben::BETON, [0.0, m], [1.44, 0.40], [uy + 0.12, uy + 0.36]);
        w.stab(dunkel, [-0.3, uy + 0.34, m], [-0.3, uy + 0.46, m], 0.05);
        w.stab(dunkel, [0.3, uy + 0.34, m], [0.3, uy + 0.46, m], 0.05);
    }
    // ---- its head, the bars that hold both arms, their eyes; a red lamp, the wheel that measures the wind, two floodlights at the tower
    let kopf = AUSLEGER + 5.0;
    for (x, q) in [(-0.6f32, -0.6f32), (0.6, -0.6), (0.6, 0.6), (-0.6, 0.6)] {
        w.stab(f, [x, AUSLEGER, q], [0.16 * x, kopf, 0.16 * q - 0.1], 0.13);
    }
    for t in [0.3f32, 0.62] {
        let (y, r) = (AUSLEGER + 5.0 * t, 0.6 * (1.0 - 0.84 * t));
        for i in 0..4 {
            let e = |i: usize| { let (a, b) = [(-r, -r), (r, -r), (r, r), (-r, r)][i % 4]; [a, y, b - 0.1 * t] };
            w.stab(f, e(i), e(i + 1), 0.07);
        }
    }
    w.kiste(f, [0.0, -0.1], [0.34, 0.5], [kopf - 0.08, kopf + 0.18]);
    for (q, y, d) in [(12.6f32, oy, 0.075f32), (24.0, oy, 0.075)] {
        w.stab(stahl, [0.0, kopf + 0.05, 0.05], [0.0, y + 0.08, q], d);
        w.kiste(dunkel, [0.0, q], [0.10, 0.34], [y - 0.02, y + 0.20]);
    }
    for x in [-0.6f32, 0.6] {
        w.stab(stahl, [0.14 * x, kopf + 0.05, -0.2], [x, uy + 0.12, -9.0], 0.07);
        w.kiste(dunkel, [x, -9.0], [0.10, 0.34], [uy, uy + 0.22]);
    }
    w.stab(dunkel, [0.0, kopf + 0.18, -0.1], [0.0, kopf + 0.9, -0.1], 0.04);
    w.dreh(farben::ROT, [0.0, kopf + 0.9, -0.1], &[[0.07, 0.0], [0.08, 0.12], [0.05, 0.19], [0.0, 0.21]], 8);
    for (x, q) in [(-T - 0.16, 0.0f32), (0.0, -T - 0.16)] {
        w.kiste(dunkel, [x, q], [0.34, 0.34], [21.2, 21.5]);
        w.kiste(farben::WEISS, [x, q], [0.28, 0.28], [21.17, 21.2]);
    }
    // ---- from afar: four posts instead of a box one cannot see through
    let mut g = W::neu();
    g.kiste(farben::BETON, [0.0, 0.0], [4.6, 4.6], [-0.4, 0.48]);
    for i in 0..4 {
        let (x, z) = ecke(i);
        g.stab(f, [x, 0.4, z], [x, AUSLEGER, z], 0.16);
        for k in 0..n {
            let ((a, b), (c, d)) = (ecke(i + k), ecke(i + k + 1));
            g.stab(f, [a, 0.5 + h * k as f32, b], [c, 0.5 + h * (k + 1) as f32, d], 0.09);
        }
    }
    g.kiste(f, [0.0, 0.0], [1.5, 1.5], [TURM, TURM + 1.0]);
    g.kiste(farben::GLAS, [kx, kz], [2.0 * kb, 2.0 * kl], [ky, ky + kh]);
    for x in [-hb, hb] {
        g.stab(f, [x, uy, hinten], [x, uy, WEITE], 0.15);
    }
    g.stab(f, [0.0, oy, 0.6], [0.0, oy, WEITE - 0.7], 0.14);
    for k in 0..felder / 2 {
        let (a, b) = (z(2 * k), z(2 * k + 2));
        g.stab(f, [-hb, uy, a], [0.0, oy, 0.5 * (a + b)], 0.09);
        g.stab(f, [0.0, oy, 0.5 * (a + b)], [hb, uy, b], 0.09);
    }
    g.kiste(farben::BETON, [0.0, -8.6], [1.1, 2.5], [uy - 1.85, uy + 0.36]);
    g.kiste(farben::STAHL_HELL, [0.0, -4.4], [0.8, 3.2], [uy + 0.1, uy + 0.9]);
    g.stab(f, [0.0, AUSLEGER, 0.0], [0.0, kopf, 0.0], 0.32);
    for q in [-9.0f32, 12.6, 24.0] {
        g.stab(stahl, [0.0, kopf, 0.0], [0.0, if q < 0.0 { uy } else { oy }, q], 0.09);
    }
    g.stab(dunkel, [0.0, uy, lz], [0.0, haken + 0.5, lz], 0.08);
    g.kiste(farben::GELB, [0.0, lz], [0.4, 0.56], [haken, haken + 0.72]);
    g.fertig()
}

/// a small mixer on two wheels: its frame, the drum with its toothed ring and its mouth, the hand wheel that tips it, its motor's hood
pub(super) fn mischer(w: &mut W, [x, z]: [f32; 2]) {
    let (f, dunkel) = (farben::ORANGE, farben::STAHL_DUNKEL);
    let q = |a: f32, y: f32, b: f32| [x + a, y, z + b];
    for s in [-1.0f32, 1.0] {
        w.stab(f, q(s * 0.42, 0.05, 0.40), q(s * 0.40, 0.86, 0.0), 0.05);
        w.stab(f, q(s * 0.42, 0.20, -0.46), q(s * 0.40, 0.86, 0.0), 0.05);
        w.stab(f, q(s * 0.42, 0.20, -0.46), q(s * 0.42, 0.12, 0.38), 0.04);
        w.rad(x + s * 0.46, 0.20, z - 0.46, 0.20, 0.09, 12);
        w.kiste(dunkel, [x + s * 0.42, z + 0.42], [0.12, 0.12], [0.0, 0.05]);
    }
    w.stab(f, q(-0.42, 0.14, 0.36), q(0.42, 0.14, 0.36), 0.045);
    w.stab(dunkel, q(-0.42, 0.20, -0.46), q(0.42, 0.20, -0.46), 0.04);
    // (the drum: wide in the middle, a rim at its mouth, crusts of mortar inside)
    w.dreh(f, q(0.0, 0.50, 0.0), &[[0.0, 0.0], [0.20, 0.02], [0.31, 0.16], [0.345, 0.34], [0.345, 0.46], [0.27, 0.66], [0.215, 0.80], [0.235, 0.82]], 18);
    w.dreh(farben::BETON, q(0.0, 0.92, 0.0), &[[0.0, 0.0], [0.24, 0.03], [0.25, 0.10]], 14);
    w.dreh(dunkel, q(0.0, 0.86, 0.0), &[[0.345, 0.0], [0.385, 0.01], [0.385, 0.06], [0.345, 0.07]], 24);
    w.stab(f, q(-0.42, 0.86, 0.0), q(-0.34, 0.86, 0.0), 0.09);
    w.stab(f, q(0.34, 0.86, 0.0), q(0.42, 0.86, 0.0), 0.09);
    w.kiste_aus(LACK, f, [x + 0.52, z], [0.24, 0.42], [0.62, 1.06]);
    for i in 0..4 {
        w.kiste(dunkel, [x + 0.645, z], [0.01, 0.30], [0.70 + 0.07 * i as f32, 0.735 + 0.07 * i as f32]);
    }
    let rad: Vec<V> = (0..=12).map(|i| { let a = i as f64 * core::f64::consts::TAU / 12.0; q(-0.56, 0.86 + 0.26 * physics::math::sin(a) as f32, 0.26 * physics::math::cos(a) as f32) }).collect();
    for p in rad.windows(2) {
        w.stab(dunkel, p[0], p[1], 0.028);
    }
    for i in [0usize, 4, 8] {
        w.stab(dunkel, q(-0.56, 0.86, 0.0), rad[i], 0.022);
    }
    w.stab(dunkel, q(-0.56, 0.86, 0.0), q(-0.42, 0.86, 0.0), 0.04);
    // (a shovel leans on it, a bucket beside it)
    w.stab(farben::HOLZ_HELL, q(-0.60, 0.25, 0.46), q(-0.42, 1.28, 0.10), 0.032);
    w.blatt(farben::STAHL, &[q(-0.74, 0.03, 0.50), q(-0.52, 0.03, 0.54), q(-0.50, 0.29, 0.45), q(-0.72, 0.29, 0.41)], [0.0, 0.3, 1.0]);
    w.dreh(farben::SCHWARZ, q(0.16, 0.0, 0.78), &[[0.0, 0.0], [0.11, 0.0], [0.15, 0.27], [0.165, 0.28]], 12);
    w.dreh(farben::BETON, q(0.16, 0.18, 0.78), &[[0.0, 0.02], [0.136, 0.0]], 12);
}
