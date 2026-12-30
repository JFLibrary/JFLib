// bild_land/haeuser/flachdach -- what stands on a flat roof: domes that let the light in, rows of panels for the sun, fans and cooling machines, the head of
// a lift's shaft.
//
//   kuppel       a dome of clear plastic on its curb
//   solar        rows of panels, parallel to the roof's edges, tilted to that side which looks most to the south
//   geraet       a machine in its housing: slots at its sides, a fan on top

use super::bogen;
use super::farben::{self, Fach};
use super::form::{einheit, wuerfel, Bauplatz, Muster, Rahmen, V};
use super::stoffe::{GLASDACH, GLATT, WELLE};

/// round `o`, half its sides
pub fn kuppel(bp: &mut Bauplatz, r: &Rahmen, o: V, [a, b]: [f32; 2], nah: bool) {
    let q = |s: f32, t: f32, h: f32| [o[0] + r.u.0 * s * a + r.v.0 * t * b, o[1] + h, o[2] + r.u.1 * s * a + r.v.1 * t * b];
    let glas = Muster::Farbe(farben::GLAS_HELL);
    if !nah {
        bp.wand(GLATT, glas, &[q(-1.0, -1.0, 0.42), q(1.0, -1.0, 0.42), q(1.0, 1.0, 0.42), q(-1.0, 1.0, 0.42)], [0.0, 1.0, 0.0], &[[0.0; 2]; 4]);
        return;
    }
    bp.kasten(GLATT, Muster::Farbe(farben::BITUMEN), o, r.u, r.v, [a + 0.14, b + 0.14], [0.0, 0.12], false);
    bp.kasten(GLATT, Muster::Farbe(farben::STAHL_HELL), o, r.u, r.v, [a + 0.06, b + 0.06], [0.0, 0.32], false);
    const S: [(f32, f32); 4] = [(1.0, 0.32), (0.93, 0.47), (0.70, 0.60), (0.36, 0.67)];
    let ecke = [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    for w in S.windows(2) {
        for i in 0..4 {
            let (e, f) = (ecke[i], ecke[(i + 1) & 3]);
            let (k, l) = (w[0], w[1]);
            let n = [0.5 * (e.0 + f.0), 0.5 * (e.1 + f.1)];
            let steil = (l.1 - k.1) / ((k.0 - l.0) * 0.5 * (a + b)).max(0.01);
            let nn = einheit(r.d(n[0] * steil, 1.0, n[1] * steil));
            bp.wand(GLATT, glas, &[q(e.0 * k.0, e.1 * k.0, k.1), q(f.0 * k.0, f.1 * k.0, k.1), q(f.0 * l.0, f.1 * l.0, l.1), q(e.0 * l.0, e.1 * l.0, l.1)], nn, &[[0.0; 2]; 4]);
        }
    }
    let k = S[3];
    bp.wand(GLATT, glas, &[q(-k.0, -k.0, k.1), q(k.0, -k.0, k.1), q(k.0, k.0, k.1), q(-k.0, k.0, k.1)], [0.0, 1.0, 0.0], &[[0.0; 2]; 4]);
}

/// on a roof of half sides a, b
pub fn solar(bp: &mut Bauplatz, r: &Rahmen, y: f32, [a, b]: [f32; 2], nah: bool) {
    let r = Rahmen { a: a * 0.80, b: b * 0.86, ..*r };
    let n = (0..4).max_by(|a, b| r.seite(*a).v.1.total_cmp(&r.seite(*b).v.1)).unwrap_or(0);
    let s = r.seite(n);
    let tief = if n & 1 == 0 { r.b } else { r.a };
    // (before the frame s: 0 the edge, -2 tief the far one)
    let reihen = (2.0 * tief / 2.5) as i32;
    let felder = ((2.0 * s.a / 12.0) as i32).max(1);
    let lang = (((2.0 * s.a / felder as f32 - 0.8) / 1.2) as i32) as f32 * 1.2;
    if lang < 2.0 {
        return;
    }
    for i in 0..reihen.min(22) {
        let v = -1.0 - 2.5 * i as f32;
        for j in 0..felder {
            let x = ((j as f32 + 0.5) / felder as f32 - 0.5) * 2.0 * s.a;
            let q = |a: f32, h: f32, b: f32| s.p(x + a * 0.5 * lang, y + h, v + b);
            bp.als_koerper([0.0, 1.0, 0.0], |bp| {
                let e = [q(-1.0, 0.14, 0.80), q(1.0, 0.14, 0.80), q(1.0, 0.62, -0.72), q(-1.0, 0.62, -0.72)];
                let nn = einheit(s.d(0.0, 1.52, 0.48));
                bp.wand(GLASDACH, Muster::Meter(farben::SOLAR), &e, nn, &[[0.0, 0.0], [lang, 0.0], [lang, 1.6], [0.0, 1.6]]);
                if !nah {
                    return;
                }
                bp.wand(GLATT, Muster::Farbe(farben::STAHL_HELL), &[e[3], e[2], q(1.0, 0.02, -0.80), q(-1.0, 0.02, -0.80)], einheit(s.d(0.0, 0.1, -1.0)), &[[0.0; 2]; 4]);
                for d in [-1.0f32, 1.0] {
                    bp.wand(GLATT, Muster::Farbe(farben::STAHL), &[q(d, 0.02, 0.80), q(d, 0.14, 0.80), q(d, 0.62, -0.72), q(d, 0.02, -0.72)], s.d(d, 0.0, 0.0), &[[0.0; 2]; 4]);
                }
                // (its frame's edges, blocks that hold it down)
                for w in [(e[0], e[1]), (e[3], e[2])] {
                    bp.stab(GLATT, farben::SILBER, w.0, w.1, 0.04);
                }
                for k in [-0.7f32, 0.0, 0.7] {
                    bp.kasten(GLATT, Muster::Farbe(farben::BETON), q(k, 0.0, 0.95), s.u, s.v, [0.25, 0.10], [0.0, 0.09], false);
                }
            });
        }
    }
}

/// a machine at `o`: half its sides, its height
pub fn geraet(bp: &mut Bauplatz, r: &Rahmen, o: V, [a, b]: [f32; 2], h: f32, f: Fach, salz: u32, nah: bool) {
    if !nah {
        bp.kasten(GLATT, Muster::Farbe(f), o, r.u, r.v, [a, b], [0.0, h], false);
        return;
    }
    let q = Rahmen { o, a, b, ..*r };
    for x in [-0.7f32, 0.7] {
        bp.kasten(GLATT, Muster::Farbe(farben::BETON), q.p(x * a, o[1], 0.0), r.u, r.v, [0.10, b + 0.12], [0.0, 0.12], false);
    }
    bp.kasten(GLATT, Muster::Farbe(f), o, r.u, r.v, [a, b], [0.12, h], true);
    bp.kasten(GLATT, Muster::Farbe(farben::STAHL_HELL), o, r.u, r.v, [a + 0.03, b + 0.03], [h - 0.05, h + 0.02], true);
    // (slots at two sides, a door in one)
    for n in 0..4 {
        let s = q.seite(n);
        let ganz = (h - 0.35).max(0.15);
        let p = |x: f32, y: f32, v: f32| s.p(x, o[1] + y, v);
        if n & 1 == (salz as usize & 1) {
            bp.wand(WELLE, Muster::Meter(farben::STAHL_DUNKEL), &[p(-s.a + 0.10, 0.22, 0.012), p(s.a - 0.10, 0.22, 0.012), p(s.a - 0.10, 0.22 + ganz, 0.012), p(-s.a + 0.10, 0.22 + ganz, 0.012)], s.d(0.0, 0.0, 1.0), &[[0.0, 0.0], [0.0, 2.0 * s.a - 0.2], [ganz, 2.0 * s.a - 0.2], [ganz, 0.0]]);
        } else {
            for x in [-0.33f32, 0.33] {
                bp.stab(GLATT, farben::STAHL_DUNKEL, p(x * s.a, 0.2, 0.004), p(x * s.a, h - 0.12, 0.004), 0.018);
            }
        }
    }
    // ---- fans on top, a duct that bends down into the roof
    let zahl = if a > 1.0 { 2 } else { 1 };
    for i in 0..zahl {
        let m = q.p((i as f32 - 0.5 * (zahl - 1) as f32) * a, o[1] + h + 0.02, 0.0);
        let k = (0.62 * b).min(0.5 * a).max(0.16);
        bp.dreh(GLATT, farben::STAHL_DUNKEL, m, &[[k, 0.0], [k, 0.12], [k - 0.05, 0.12], [k - 0.05, 0.02], [0.0, 0.03]], 12);
        for w in 0..3 {
            let w = w as f32 * core::f32::consts::FRAC_PI_3 + wuerfel(salz, i as u32);
            let d = (k * landstrich::math::cos(w), k * landstrich::math::sin(w));
            bp.stab(GLATT, farben::SCHWARZ, [m[0] - d.0, m[1] + 0.10, m[2] - d.1], [m[0] + d.0, m[1] + 0.10, m[2] + d.1], 0.05);
        }
    }
    if wuerfel(salz, 9) < 0.6 {
        let (k, y) = (0.17f32, o[1] + 0.55 * h);
        let (p, e) = (q.p(a, y, 0.0), q.p(a + 0.75, y, 0.0));
        bp.rohr(GLATT, farben::SILBER, p, e, [k, k], 10);
        bp.rohr(GLATT, farben::SILBER, [e[0], y + 0.8 * k, e[2]], [e[0], o[1], e[2]], [k, k], 10);
    }
}

/// where the lift ends: a small house of its own with a door
pub fn aufzug(bp: &mut Bauplatz, r: &Rahmen, o: V, wand: bogen::Kleid, nah: bool) {
    let q = Rahmen { o, a: 1.7, b: 2.1, ..*r };
    bp.kasten(wand.0, wand.1, o, r.u, r.v, [1.7, 2.1], [0.0, 2.55], false);
    bp.kasten(GLATT, Muster::Farbe(farben::ZINK), o, r.u, r.v, [1.8, 2.2], [2.55, 2.68], true);
    if nah {
        let s = q.seite(1);
        let p = |x: f32, y: f32| s.p(x, o[1] + y, 0.02);
        bp.wand(GLATT, Muster::Farbe(farben::STAHL), &[p(-0.45, 0.1), p(0.45, 0.1), p(0.45, 2.1), p(-0.45, 2.1)], s.d(0.0, 0.0, 1.0), &[[0.0; 2]; 4]);
        bp.kasten(GLATT, Muster::Farbe(farben::BETON), s.p(0.0, o[1], 0.4), s.u, s.v, [0.7, 0.4], [0.0, 0.08], false);
    }
}
