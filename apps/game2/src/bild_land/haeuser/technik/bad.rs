// bild_land/haeuser/technik/bad -- an open-air bath: pools with their rim, their water, lanes on the bottom, ropes, blocks to start from; a tower to dive
// from, a slide, a place to wash one's feet; loungers.  A works' pond for fire water.  A pool's rim stands a hand over the ground, its bottom lies on it

use landstrich::math::{cos, sin};
use landstrich::siedlung::technik as t;
use landstrich::typen::Dingart;

use super::super::dinge::{Modell, W};
use super::super::farben;
use super::super::form::V;
use super::super::stoffe::{BETON, BRETT, GLATT, LACK};
use super::super::stoffe_anlagen::{BADEWASSER, JE_WASSER, KACHEL, KACHEL_BLAU, KLAR, LACKIERT, VERZINKT};
use super::{eine, stufen, TAU};

/// the pool's rim over the ground, its water, its bottom
const RAND: f32 = t::BECKENRAND;
const NASS: f32 = t::BECKENRAND - 0.05;
const GRUND: f32 = 0.05;

pub fn modell(a: Dingart, v: usize) -> Modell {
    match a {
        Dingart::Schwimmbecken => stufen(becken(v, false), becken(v, true), 0.0025, 0.035),
        Dingart::Planschbecken => stufen(plansch(false), plansch(true), 0.0035, 0.045),
        Dingart::Sprungturm => stufen(turm(false), turm(true), 0.0030, 0.060),
        Dingart::Wasserrutsche => stufen(rutsche(false), rutsche(true), 0.0030, 0.060),
        Dingart::Loeschteich => stufen(teich(false), teich(true), 0.0030, 0.045),
        Dingart::Fussbecken => eine(fuss(), 0.008),
        _ => eine(liegen(v), 0.009),
    }
}

/// a band of slabs round a box [half, half], from in to out, at y
fn umgang(w: &mut W, [a, c]: [f32; 2], breit: f32, y: f32) {
    let f = farben::STEIN_HELL;
    for s in [-1.0f32, 1.0] {
        w.quader(BETON, f, [s * (a + 0.5 * breit), 0.0], [breit, 2.0 * c + 2.0 * breit], [-2.2, y]);
        w.quader(BETON, f, [0.0, s * (c + 0.5 * breit)], [2.0 * a, breit], [-2.2, y]);
    }
}

fn becken(v: usize, fern: bool) -> W {
    let [b, l] = t::BECKEN[v];
    let (a, c) = (0.5 * b, 0.5 * l);
    let mut w = W::neu();
    // ---- the rim: a channel under a white grating, the tiles inside
    let r = 0.55;
    umgang(&mut w, [a, c], r, RAND);
    for s in [-1.0f32, 1.0] {
        w.b.flaeche(KACHEL, &[[s * a, GRUND, -c], [s * a, GRUND, c], [s * a, RAND, c], [s * a, RAND, -c]], [-s, 0.0, 0.0], &[[0.0, 0.0], [l / JE_WASSER, 0.0], [l / JE_WASSER, 0.06], [0.0, 0.06]]);
        w.b.flaeche(KACHEL, &[[-a, GRUND, s * c], [a, GRUND, s * c], [a, RAND, s * c], [-a, RAND, s * c]], [0.0, 0.0, -s], &[[0.0, 0.0], [b / JE_WASSER, 0.0], [b / JE_WASSER, 0.06], [0.0, 0.06]]);
    }
    w.ebene(KACHEL, JE_WASSER, &[[-a, GRUND, -c], [a, GRUND, -c], [a, GRUND, c], [-a, GRUND, c]]);
    if !fern {
        let y = RAND + 0.004;
        for s in [-1.0f32, 1.0] {
            w.platte(LACKIERT, farben::WEISS, &[[s * (a + 0.08), y, -c], [s * (a + 0.08), y, c], [s * (a + 0.34), y, c], [s * (a + 0.34), y, -c]], [0.0, 1.0, 0.0]);
            w.platte(LACKIERT, farben::WEISS, &[[-a, y, s * (c + 0.08)], [a, y, s * (c + 0.08)], [a, y, s * (c + 0.34)], [-a, y, s * (c + 0.34)]], [0.0, 1.0, 0.0]);
        }
    }
    let bahnen = match v { 0 => 8, 1 => 5, _ => 0 };
    let je = b / bahnen.max(1) as f32;
    let y = GRUND + 0.006;
    for i in 0..bahnen {
        // (a dark line down the middle of each lane, a cross at its end)
        let x = (i as f32 + 0.5) * je - a;
        w.ebene(KACHEL_BLAU, JE_WASSER, &[[x - 0.14, y, -c + 2.0], [x + 0.14, y, -c + 2.0], [x + 0.14, y, c - 2.0], [x - 0.14, y, c - 2.0]]);
        for s in [-1.0f32, 1.0] {
            w.ebene(KACHEL_BLAU, JE_WASSER, &[[x - 0.5, y, s * (c - 2.0) - 0.14], [x + 0.5, y, s * (c - 2.0) - 0.14], [x + 0.5, y, s * (c - 2.0) + 0.14], [x - 0.5, y, s * (c - 2.0) + 0.14]]);
        }
    }
    if v == 2 {
        // (steps along one side, deeper water beyond a rope)
        for i in 0..3 {
            let d = 0.35 * (i + 1) as f32;
            w.b.flaeche(KACHEL, &[[-a, RAND - 0.10 - 0.07 * i as f32, -c + d - 0.35], [a, RAND - 0.10 - 0.07 * i as f32, -c + d - 0.35], [a, RAND - 0.10 - 0.07 * i as f32, -c + d], [-a, RAND - 0.10 - 0.07 * i as f32, -c + d]], [0.0, 1.0, 0.0], &[[0.0, 0.0], [b / JE_WASSER, 0.0], [b / JE_WASSER, 0.06], [0.0, 0.06]]);
        }
        w.ebene(KACHEL_BLAU, JE_WASSER, &[[-a, y, 0.22 * l - 0.12], [a, y, 0.22 * l - 0.12], [a, y, 0.22 * l + 0.12], [-a, y, 0.22 * l + 0.12]]);
    }
    w.ebene(BADEWASSER, JE_WASSER * 0.7, &[[-a, NASS, -c], [a, NASS, -c], [a, NASS, c], [-a, NASS, c]]);
    if fern {
        return w;
    }
    // ---- ropes between the lanes: floats, white and red
    let leine = |w: &mut W, p: V, q: V| {
        let lang = (q[2] - p[2]).abs().max((q[0] - p[0]).abs());
        let n = (lang / 2.5) as usize + 1;
        for i in 0..n {
            let e = |t: f32| [p[0] + (q[0] - p[0]) * t, p[1], p[2] + (q[2] - p[2]) * t];
            let (s, t) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
            w.b.rohr(LACK, if i % 2 == 0 { farben::ROT } else { farben::WEISS }, e(s), e(t), [0.055, 0.055], 5);
        }
    };
    for i in 1..bahnen {
        let x = i as f32 * je - a;
        leine(&mut w, [x, NASS + 0.01, -c + 0.1], [x, NASS + 0.01, c - 0.1]);
    }
    if v == 2 {
        leine(&mut w, [-a + 0.1, NASS + 0.01, 0.22 * l], [a - 0.1, NASS + 0.01, 0.22 * l]);
        // (a mushroom from which water falls)
        w.b.rohr(LACKIERT, farben::STAHL_HELL, [-0.2 * a, GRUND, -0.25 * l], [-0.2 * a, 2.3, -0.25 * l], [0.10, 0.10], 10);
        w.walze(LACKIERT, farben::GELB, [-0.2 * a, 2.2, -0.25 * l], &[[0.12, 0.0], [1.3, 0.10], [1.25, 0.22], [0.5, 0.50], [0.0, 0.58]], 20);
    }
    // ---- blocks to start from, their numbers' plates
    if bahnen > 0 {
        for i in 0..bahnen {
            let x = (i as f32 + 0.5) * je - a;
            for s in if v == 0 { &[-1.0f32, 1.0][..] } else { &[-1.0f32][..] } {
                let z = s * (c + 0.30);
                w.quader(LACKIERT, farben::STAHL_HELL, [x, z], [0.36, 0.30], [RAND, RAND + 0.42]);
                let (z0, z1) = (z - s * 0.34, z + s * 0.32);
                w.platte(LACKIERT, farben::WEISS, &[[x - 0.27, RAND + 0.46, z0], [x + 0.27, RAND + 0.46, z0], [x + 0.27, RAND + 0.55, z1], [x - 0.27, RAND + 0.55, z1]], [0.0, 1.0, 0.0]);
                w.platte(LACKIERT, farben::STAHL, &[[x - 0.27, RAND + 0.42, z0], [x + 0.27, RAND + 0.42, z0], [x + 0.27, RAND + 0.51, z1], [x - 0.27, RAND + 0.51, z1]], [0.0, -1.0, 0.0]);
                w.platte(LACKIERT, farben::BLAU, &[[x - 0.27, RAND + 0.42, z0], [x + 0.27, RAND + 0.42, z0], [x + 0.27, RAND + 0.46, z0], [x - 0.27, RAND + 0.46, z0]], [0.0, 0.0, -*s]);
                for q in [-0.27f32, 0.27] {
                    w.platte(LACKIERT, farben::BLAU, &[[x + q, RAND + 0.42, z0], [x + q, RAND + 0.51, z1], [x + q, RAND + 0.55, z1], [x + q, RAND + 0.46, z0]], [q, 0.0, 0.0]);
                }
            }
        }
    }
    // ---- ladders of bright tube at the corners
    for (x, z) in [(-1.0f32, -0.72f32), (1.0, -0.72), (-1.0, 0.72), (1.0, 0.72)] {
        for d in [-0.25f32, 0.25] {
            let z = z * c + d;
            let p = |u: f32, y: f32| [x * (a + u), y, z];
            let punkte = [p(0.30, RAND), p(0.30, RAND + 0.72), p(0.12, RAND + 0.86), p(-0.08, RAND + 0.72), p(-0.10, GRUND)];
            for k in punkte.windows(2) {
                w.b.rohr(VERZINKT, farben::STAHL_HELL, k[0], k[1], [0.022, 0.022], 6);
            }
        }
        for h in [0.08f32, 0.20] {
            w.quader(VERZINKT, farben::STAHL_HELL, [x * (a - 0.10), z * c], [0.10, 0.5], [GRUND + h, GRUND + h + 0.02]);
        }
    }
    w
}

/// a shallow round one for the smallest, a figure in it that spouts, an awning over half of it
fn plansch(fern: bool) -> W {
    let r = t::PLANSCH;
    let mut w = W::neu();
    let n = if fern { 14 } else { 30 };
    w.ring(BETON, farben::STEIN_HELL, [0.0; 2], &[[r + 0.5, -0.4], [r + 0.5, 0.22], [r, 0.22], [r, 0.04]], n, [0.0, TAU]);
    w.scheibe(KACHEL, JE_WASSER, [0.0, 0.05, 0.0], r, n);
    w.scheibe(BADEWASSER, 4.0, [0.0, 0.17, 0.0], r, n);
    // (an elephant: body, head, trunk)
    let e = |x: f32, y: f32, z: f32| [x - 0.8, y, z - 0.6];
    w.b.dreh(LACK, farben::STAHL, e(0.0, 0.05, 0.0), &[[0.30, 0.0], [0.55, 0.35], [0.58, 0.62], [0.40, 0.95], [0.0, 1.05]], if fern { 6 } else { 14 });
    w.b.dreh(LACK, farben::STAHL, e(0.62, 0.72, 0.0), &[[0.0, 0.0], [0.26, 0.10], [0.32, 0.30], [0.22, 0.52], [0.0, 0.58]], if fern { 6 } else { 12 });
    if !fern {
        for k in [(e(0.86, 0.95, 0.0), e(1.10, 0.72, 0.0)), (e(1.10, 0.72, 0.0), e(1.26, 0.86, 0.0)), (e(1.26, 0.86, 0.0), e(1.34, 1.12, 0.0))] {
            w.b.rohr(LACK, farben::STAHL, k.0, k.1, [0.09, 0.075], 8);
        }
        for i in 0..4 {
            let q = |t: f32| [e(1.34, 1.12, 0.0)[0] + 0.55 * t, 1.12 + 0.9 * t - 1.5 * t * t, -0.6 + 0.10 * (i as f32 - 1.5) * t];
            for k in 0..5 {
                w.b.stab(GLATT, farben::WEISS, q(k as f32 * 0.24), q((k + 1) as f32 * 0.24), 0.014);
            }
        }
        for s in [-1.0f32, 1.0] {
            w.platte_beide(LACK, farben::STAHL, &[e(0.66, 0.92, s * 0.24), e(0.50, 0.80, s * 0.62), e(0.62, 1.30, s * 0.58), e(0.68, 1.26, s * 0.26)], [1.0, 0.2, 0.3 * s]);
        }
    }
    // ---- the awning: posts, cloth in three fields
    for (x, z) in [(-r - 0.3, 1.2f32), (0.0, r + 0.3), (-0.75 * r, 0.75 * r)] {
        w.b.rohr(VERZINKT, farben::STAHL_HELL, [x, 0.0, z], [x, 3.0, z], [0.05, 0.05], 8);
    }
    w.b.rohr(VERZINKT, farben::STAHL_HELL, [-0.1 * r, 0.05, 0.05 * r], [-0.1 * r, 3.5, 0.05 * r], [0.05, 0.05], 8);
    w.platte_beide(LACK, farben::STOFF_HELL, &[[-r - 0.3, 2.95, 1.2], [-0.75 * r, 2.95, 0.75 * r], [-0.1 * r, 3.45, 0.05 * r]], [0.3, 1.0, -0.3]);
    w.platte_beide(LACK, farben::BLAU, &[[-0.75 * r, 2.95, 0.75 * r], [0.0, 2.95, r + 0.3], [-0.1 * r, 3.45, 0.05 * r]], [0.3, 1.0, -0.3]);
    w
}

/// boards at 1 m and 3 m, a platform at 5 m: concrete and bright tube; its front looks over the water
fn turm(fern: bool) -> W {
    let mut w = W::neu();
    let f = farben::BETON;
    // (two walls of concrete lean towards the water; platforms between them)
    for s in [-1.0f32, 1.0] {
        let x = s * 0.95;
        for d in [-0.11f32, 0.11] {
            w.platte(BETON, f, &[[x + d, -0.3, -2.1], [x + d, -0.3, -0.5], [x + d, 5.0, 1.0], [x + d, 5.0, 0.0]], [d, 0.0, 0.0]);
        }
        w.platte(BETON, f, &[[x - 0.11, -0.3, -0.5], [x + 0.11, -0.3, -0.5], [x + 0.11, 5.0, 1.0], [x - 0.11, 5.0, 1.0]], [0.0, -0.2, 1.0]);
        w.platte(BETON, f, &[[x - 0.11, -0.3, -2.1], [x + 0.11, -0.3, -2.1], [x + 0.11, 5.0, 0.0], [x - 0.11, 5.0, 0.0]], [0.0, 0.2, -1.0]);
    }
    w.quader(BETON, f, [0.0, 0.7], [2.6, 5.4], [4.82, 5.0]);
    w.quader(BETON, f, [0.0, -1.1], [1.7, 3.0], [2.84, 3.0]);
    // ---- the boards: at 3 m through the tower, at 1 m on a stand of its own beside it
    for (x, y, z0) in [(0.0f32, 3.12f32, -1.0f32), (3.4, 1.0, -1.6)] {
        w.quader(LACKIERT, farben::BLAU, [x, z0 + 2.4], [0.50, 4.8], [y - 0.05, y]);
        w.quader(LACKIERT, farben::STAHL_HELL, [x, z0 + 1.7], [0.56, 0.24], [y - 0.17, y - 0.05]);
        w.quader(LACKIERT, farben::STAHL, [x, z0 + 0.1], [0.56, 0.3], [y - 0.12, y - 0.05]);
    }
    w.quader(BETON, f, [3.4, -0.6], [0.8, 2.9], [-0.3, 0.80]);
    if fern {
        w.quader(VERZINKT, farben::ZINK, [0.0, -3.2], [0.8, 0.8], [0.0, 5.0]);
        return w;
    }
    // ---- the way up: ladders with a landing, railings on every level
    w.leiter(0.0, -2.75, 0.0, [0.0, 3.9]);
    w.gelaender(&[[-0.8, 3.0, -2.55], [-0.8, 3.0, 0.2]], 1.05, 1.4, false);
    w.gelaender(&[[0.8, 3.0, -2.55], [0.8, 3.0, 0.2]], 1.05, 1.4, false);
    w.leiter(0.55, -1.9, 0.0, [3.0, 5.9]);
    w.gelaender(&[[-1.25, 5.0, 2.2], [-1.25, 5.0, -1.95], [0.1, 5.0, -1.95]], 1.1, 1.4, false);
    w.gelaender(&[[1.25, 5.0, 2.2], [1.25, 5.0, -1.95], [1.0, 5.0, -1.95]], 1.1, 1.4, false);
    w.leiter(3.4, -2.35, 0.0, [0.0, 1.7]);
    w.gelaender(&[[3.08, 1.0, -1.9], [3.08, 1.0, 0.7]], 0.9, 1.3, false);
    w.gelaender(&[[3.72, 1.0, -1.9], [3.72, 1.0, 0.7]], 0.9, 1.3, false);
    w.quader(LACKIERT, farben::ROT, [0.0, 3.36], [2.6, 0.08], [5.0, 5.012]);
    w
}

/// a slide that winds down from its stair: a half pipe on posts; it ends at the front, over the water
fn rutsche(fern: bool) -> W {
    let mut w = W::neu();
    // (its way: from the platform at 4.4 m a turn and a half down to the water)
    let weg = |t: f32| -> V {
        let q = 1.35 * TAU * t.min(0.86) / 0.86;
        let gerade = (t - 0.86).max(0.0) / 0.14;
        let r = 3.3 + 0.5 * t;
        let y = 4.3 - 3.75 * t.min(0.93) / 0.93;
        let m = [r * sin(q), y, -4.6 - r * cos(q) + r];
        let (tx, tz) = (cos(q), sin(q));
        [m[0] + tx * 2.4 * gerade, y, m[2] + tz * 2.4 * gerade]
    };
    let n = if fern { 26 } else { 64 };
    let teile = if fern { 4 } else { 8 };
    let r = 0.48;
    let ende = weg(1.0);
    // (moved so that its end lies at the front)
    let o = |p: V| [p[0] - ende[0], p[1], p[2] - ende[2]];
    let e = |i: usize, k: usize, r: f32| -> V {
        let t = i as f32 / n as f32;
        let (a, b) = (weg((t - 0.004).max(0.0)), weg((t + 0.004).min(1.0)));
        let d = super::einheit([b[0] - a[0], 0.0, b[2] - a[2]]);
        let q = [d[2], 0.0, -d[0]];
        let m = weg(t);
        // (from its left edge under it to its right one)
        let w = (k as f32 / teile as f32 - 0.5) * 3.5;
        o([m[0] + q[0] * r * sin(w), m[1] + r * (1.0 - cos(w)), m[2] + q[2] * r * sin(w)])
    };
    for i in 0..n {
        for k in 0..teile {
            let p = [e(i, k, r), e(i + 1, k, r), e(i + 1, k + 1, r), e(i, k + 1, r)];
            let nn = super::kreuz(super::minus(p[1], p[0]), super::minus(p[3], p[0]));
            // (inwards: to where the middle of the pipe is)
            let innen = super::minus(o(weg((i as f32 + 0.5) / n as f32)), p[0]);
            let innen = [innen[0], innen[1] + r, innen[2]];
            let nn = if super::punkt(nn, innen) < 0.0 { [-nn[0], -nn[1], -nn[2]] } else { nn };
            w.platte(LACKIERT, farben::BLAU, &p, nn);
            w.platte(LACKIERT, farben::GELB, &p, [-nn[0], -nn[1], -nn[2]]);
        }
    }
    let schritte = if fern { 5 } else { 9 };
    for i in 0..schritte {
        let p = o(weg((i as f32 + 0.5) / schritte as f32 * 0.9));
        w.b.rohr(VERZINKT, farben::ZINK, [p[0], -0.2, p[2]], [p[0], p[1] - 0.05, p[2]], [0.08, 0.08], if fern { 5 } else { 10 });
    }
    // ---- the platform and its stair
    let a = o(weg(0.0));
    w.quader(VERZINKT, farben::ZINK, [a[0] - 0.9, a[2]], [1.8, 1.5], [4.22, 4.32]);
    for (x, z) in [(-1.7f32, -0.65f32), (-1.7, 0.65), (-0.1, -0.65), (-0.1, 0.65)] {
        w.b.stab(VERZINKT, farben::ZINK, [a[0] + x, -0.2, a[2] + z], [a[0] + x, 5.4, a[2] + z], 0.10);
    }
    if fern {
        w.quader(VERZINKT, farben::ZINK, [a[0] - 1.2, a[2] + 2.8], [1.0, 4.2], [1.9, 2.1]);
        return w;
    }
    w.gelaender(&[[a[0] - 1.7, 4.32, a[2] + 0.65], [a[0] - 1.7, 4.32, a[2] - 0.65], [a[0] - 0.1, 4.32, a[2] - 0.65]], 1.1, 1.6, false);
    w.treppe(a[0] - 0.9, a[2] + 5.0, 0.5 * TAU, 1.0, 4.32, 4.35);
    w
}

/// a shower over a shallow basin one goes through, rails on both sides
fn fuss() -> W {
    let mut w = W::neu();
    w.quader(BETON, farben::STEIN_HELL, [0.0, 0.0], [2.8, 2.6], [-0.3, 0.06]);
    for s in [-1.0f32, 1.0] {
        w.quader(BETON, farben::STEIN_HELL, [s * 1.3, 0.0], [0.2, 2.6], [0.0, 0.24]);
        w.quader(BETON, farben::STEIN_HELL, [0.0, s * 1.2], [2.4, 0.2], [0.0, 0.14]);
        w.gelaender(&[[s * 1.3, 0.24, -1.2], [s * 1.3, 0.24, 1.2]], 0.9, 1.2, false);
    }
    w.ebene(KACHEL, JE_WASSER, &[[-1.2, 0.07, -1.1], [1.2, 0.07, -1.1], [1.2, 0.07, 1.1], [-1.2, 0.07, 1.1]]);
    w.ebene(BADEWASSER, 4.0, &[[-1.2, 0.12, -1.1], [1.2, 0.12, -1.1], [1.2, 0.12, 1.1], [-1.2, 0.12, 1.1]]);
    w.b.rohr(VERZINKT, farben::STAHL_HELL, [1.05, 0.0, 0.0], [1.05, 2.35, 0.0], [0.04, 0.04], 8);
    w.b.rohr(VERZINKT, farben::STAHL_HELL, [1.05, 2.35, 0.0], [0.35, 2.45, 0.0], [0.03, 0.03], 8);
    w.b.rohr(VERZINKT, farben::STAHL_HELL, [0.35, 2.45, 0.0], [0.35, 2.36, 0.0], [0.04, 0.13], 10);
    w.b.dreh(LACK, farben::BLAU, [1.05, 1.15, 0.05], &[[0.05, 0.0], [0.05, 0.06], [0.0, 0.06]], 8);
    w
}

/// loungers of slats in a row; towels lie on some
fn liegen(v: usize) -> W {
    let mut w = W::neu();
    let f = [farben::HOLZ_HELL, farben::WEISS][v];
    for i in 0..3 {
        let x = (i as f32 - 1.0) * 1.35;
        for k in 0..13 {
            let z = -0.55 + 0.105 * k as f32;
            w.quader(BRETT, f, [x, z], [0.62, 0.075], [0.31, 0.335]);
        }
        for k in 0..6 {
            let (y, z) = (0.36 + 0.075 * k as f32, -0.64 - 0.07 * k as f32);
            w.quader(BRETT, f, [x, z], [0.62, 0.05], [y, y + 0.05]);
        }
        for (a, b) in [(-0.28f32, 0.68f32), (0.28, 0.68), (-0.28, -0.45), (0.28, -0.45)] {
            w.quader(BRETT, f, [x + a, b], [0.05, 0.05], [0.0, 0.31]);
        }
        if i != 1 {
            let t = [farben::ROT, farben::TUER_BLAU, farben::GELB, farben::STOFF_HELL][(v * 2 + i) % 4];
            w.platte(LACK, t, &[[x - 0.27, 0.345, -0.5], [x + 0.27, 0.345, -0.5], [x + 0.27, 0.345, 0.72], [x - 0.27, 0.345, 0.72]], [0.0, 1.0, 0.0]);
        }
    }
    w
}

/// a pond for the fire brigade in a works: a basin of slabs that slopes, dark water, a fence round it
fn teich(fern: bool) -> W {
    let [b, l] = t::LOESCHTEICH;
    let (a, c) = (0.5 * b, 0.5 * l);
    let mut w = W::neu();
    let (h, y) = (0.42, 0.24);
    let i = 0.8;
    umgang(&mut w, [a - 0.5, c - 0.5], 0.5, h);
    for s in [-1.0f32, 1.0] {
        w.platte(BETON, farben::BETON_DUNKEL, &[[s * (a - 0.5), h, -c + 0.5], [s * (a - 0.5), h, c - 0.5], [s * (a - 0.5 - i), 0.02, c - 0.5 - i], [s * (a - 0.5 - i), 0.02, -c + 0.5 + i]], [-s, 1.0, 0.0]);
        w.platte(BETON, farben::BETON_DUNKEL, &[[-a + 0.5, h, s * (c - 0.5)], [a - 0.5, h, s * (c - 0.5)], [a - 0.5 - i, 0.02, s * (c - 0.5 - i)], [-a + 0.5 + i, 0.02, s * (c - 0.5 - i)]], [0.0, 1.0, -s]);
    }
    let q = 0.5 + i * (h - y) / h;
    w.ebene(KLAR, JE_WASSER, &[[-a + q, y, -c + q], [a - q, y, -c + q], [a - q, y, c - q], [-a + q, y, c - q]]);
    if !fern {
        let m = 0.12;
        w.gelaender(&[[-a + m, h, -c + m], [a - m, h, -c + m], [a - m, h, c - m], [-a + m, h, c - m]], 1.1, 2.2, true);
        w.leitung(LACKIERT, farben::ROT, &[[a - 0.8, h - 0.1, 0.0], [a - 0.8, h + 0.7, 0.0], [a + 0.5, h + 0.7, 0.0]], 0.07, 8, true);
    }
    w
}
