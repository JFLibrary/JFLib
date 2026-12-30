// bild_land/haeuser/technik/strom -- a switchyard for 110 kV: a transformer on its pan between walls against fire; bays FELD m broad that stand side by side,
// so that their busbars run on from one to the next.  Front (+z): where the line leaves; a transformer stands behind the bay that feeds it, its bushings
// towards it

use landstrich::siedlung::technik as t;
use landstrich::typen::Dingart;

use super::super::dinge::{Modell, W};
use super::super::farben::{self, Fach};
use super::super::form::V;
use super::super::stoffe::{BETON, GLATT};
use super::super::stoffe_anlagen::{JE_HAUFEN, KIES, LACKIERT, S_STROM, VERZINKT};
use super::stufen;

const SEIL: Fach = farben::ZINK;
/// the three phases across a bay
const PHASEN: [f32; 3] = [-2.5, 0.0, 2.5];
/// the busbars: where, how high
const SCHIENEN: [f32; 3] = [-7.6, -10.0, -12.4];
const HOCH: f32 = 5.7;

pub fn modell(a: Dingart, v: usize) -> Modell {
    match a {
        Dingart::Umspanner => stufen(umspanner(v, false), umspanner(v, true), 0.0030, 0.055),
        _ => stufen(feld(v, false), feld(v, true), 0.0035, 0.055),
    }
}

fn umspanner(v: usize, fern: bool) -> W {
    let mut w = W::neu();
    let g = [1.0f32, 0.72][v];
    // ---- the pan that catches its oil: a rim, gravel in it; the walls between two of them
    let [b, l] = t::WANNE;
    for (x, z, bb, ll) in [(0.0f32, 0.5 * l - 0.12, b, 0.24f32), (0.0, -0.5 * l + 0.12, b, 0.24), (0.5 * b - 0.12, 0.0, 0.24, l - 0.48), (-0.5 * b + 0.12, 0.0, 0.24, l - 0.48)] {
        w.quader(BETON, farben::BETON, [x, z], [bb, ll], [-0.9, 0.42]);
    }
    let (p, q) = (0.5 * b - 0.24, 0.5 * l - 0.24);
    w.ebene(KIES, JE_HAUFEN, &[[-p, 0.24, -q], [p, 0.24, -q], [p, 0.24, q], [-p, 0.24, q]]);
    if v == 0 {
        for s in [-1.0f32, 1.0] {
            w.quader(BETON, farben::BETON, [s * (0.5 * b + 0.2), 0.0], [0.34, l + 0.6], [-0.9, 6.4]);
        }
    }
    // ---- the tank on its rails, ribs down its sides, the lid with its bolts' flange
    let (tb, tl, y0, y1) = (5.4 * g, 2.3 * g, 0.75, 0.75 + 2.9 * g);
    let f = [farben::GRAU, farben::TUER_GRUEN][v];
    for z in [-0.6f32, 0.6] {
        w.quader(LACKIERT, farben::STAHL_DUNKEL, [0.0, z * g], [b - 1.0, 0.16], [0.24, 0.60]);
        for x in [-0.38f32, 0.38] {
            w.b.rohr(LACKIERT, farben::STAHL_DUNKEL, [x * tb, 0.70, z * g - 0.09], [x * tb, 0.70, z * g + 0.09], [0.17, 0.17], 12);
        }
    }
    w.quader(LACKIERT, f, [0.0, 0.0], [tb, tl], [y0, y1]);
    w.quader(LACKIERT, f, [0.0, 0.0], [tb + 0.24, tl + 0.24], [y1, y1 + 0.09]);
    // ---- radiators: rows of thin plates in front of both long sides
    let platten = if fern { 0 } else { 13 };
    for s in [-1.0f32, 1.0] {
        let z = s * (0.5 * tl + 0.62);
        if fern {
            w.quader(LACKIERT, f, [0.0, z], [0.86 * tb, 0.9], [y0 + 0.15, y1 - 0.1]);
        }
        for i in 0..platten {
            let x = (i as f32 / 12.0 - 0.5) * 0.84 * tb;
            w.quader(LACKIERT, f, [x, z], [0.055, 0.86], [y0 + 0.15, y1 - 0.12]);
        }
        if !fern {
            for y in [y0 + 0.32, y1 - 0.30] {
                w.b.rohr(LACKIERT, f, [-0.44 * tb, y, s * (0.5 * tl + 0.22)], [0.44 * tb, y, s * (0.5 * tl + 0.22)], [0.09, 0.09], 10);
                for x in [-0.3f32, 0.3] {
                    w.b.rohr(LACKIERT, f, [x * tb, y, s * 0.5 * tl], [x * tb, y, s * (0.5 * tl + 0.22)], [0.10, 0.10], 10);
                }
            }
            for x in [-0.27f32, 0.0, 0.27] {
                // (fans under them)
                w.b.rohr(LACKIERT, farben::STAHL_DUNKEL, [x * tb, y0 - 0.02, z], [x * tb, y0 + 0.12, z], [0.36, 0.36], 14);
            }
            for i in 0..6 {
                let x = (i as f32 / 5.0 - 0.5) * 0.96 * tb;
                w.quader(LACKIERT, f, [x, s * (0.5 * tl + 0.05)], [0.08, 0.10], [y0, y1]);
            }
        }
    }
    // ---- the drum that takes up the oil as it warms, on its frame
    let (h, r) = (y1 + 1.05 * g, 0.42 * g);
    w.b.rohr(LACKIERT, f, [-0.46 * tb, h, -0.55 * tl], [0.22 * tb, h, -0.55 * tl], [r, r], if fern { 8 } else { 16 });
    if !fern {
        for (x, s) in [(-0.46 * tb, -1.0f32), (0.22 * tb, 1.0)] {
            w.b.rohr(LACKIERT, f, [x, h, -0.55 * tl], [x + s * 0.09, h, -0.55 * tl], [r, 0.55 * r], 16);
            w.b.rohr(LACKIERT, f, [x + s * 0.09, h, -0.55 * tl], [x + s * 0.11, h, -0.55 * tl], [0.55 * r, 0.02], 16);
        }
        for x in [-0.36f32, 0.12] {
            w.quader(LACKIERT, f, [x * tb, -0.55 * tl], [0.10, 0.5], [y1 + 0.08, h - 0.7 * r]);
        }
        w.leitung(LACKIERT, f, &[[-0.1 * tb, h - r, -0.55 * tl], [-0.1 * tb, y1 + 0.45, -0.2 * tl], [-0.1 * tb, y1 + 0.08, -0.2 * tl]], 0.06, 8, false);
        w.quader(LACKIERT, farben::STEIN_HELL, [0.5 * tb + 0.24, 0.1 * tl], [0.36, 0.9], [y0 + 0.4, y0 + 1.9]);
        w.schild(S_STROM, [0.5 * tb + 0.44, y0 + 1.5, 0.1 * tl], [0.32, 0.32], 0.25 * super::TAU);
        w.leiter(-0.5 * tb - 0.10, 0.2 * tl, -0.25 * super::TAU, [y0, y1 + 0.2]);
    }
    // ---- bushings: three tall ones aslant for the high voltage, small ones for the low
    for (i, x) in [-0.30f32, 0.0, 0.30].into_iter().enumerate() {
        let a = [x * tb, y1 + 0.08, -0.12 * tl];
        let e = [x * tb * 1.12, y1 + 0.08 + 1.75 * g, -0.12 * tl - 0.55 * g];
        w.b.dreh(LACKIERT, f, a, &[[0.26 * g, 0.0], [0.24 * g, 0.22]], 10);
        if fern {
            w.b.rohr(super::LACK, farben::TUER_BRAUN, a, e, [0.15 * g, 0.10 * g], 6);
        } else {
            w.isolator([a[0], a[1] + 0.2, a[2]], e, 0.20 * g, 11);
            w.b.rohr(VERZINKT, SEIL, e, [e[0] * 1.01, e[1] + 0.22, e[2] - 0.05], [0.05, 0.05], 8);
        }
        let a = [(x + 0.06) * tb * 0.8, y1 + 0.08, 0.28 * tl];
        let e = [a[0], a[1] + 0.62 * g, a[2] + 0.1];
        if !fern {
            w.isolator(a, e, 0.12 * g, 4);
            // (bars to the cables' heads beside it)
            let k = 1.7 + 0.35 * i as f32;
            w.b.stab(GLATT, farben::ZINK, e, [e[0], e[1] + 0.05, 0.5 * tl + k], 0.05);
            w.b.stab(GLATT, farben::ZINK, [e[0], e[1] + 0.05, 0.5 * tl + k], [e[0], 0.5, 0.5 * tl + k], 0.05);
        }
    }
    w
}

/// a frame of steel across the bay: two legs on their blocks, a beam at `y`
fn bock(w: &mut W, z: f32, y: f32, halb: f32, fern: bool) {
    for x in [-0.72 * halb, 0.72 * halb] {
        if fern {
            w.b.stab(VERZINKT, farben::ZINK, [x, 0.0, z], [x, y, z], 0.18);
        } else {
            w.fundament(x, z, 0.7, 0.7);
            w.gitter(VERZINKT, farben::ZINK, [x, 0.1, z], [x, y - 0.1, z], [0.36, 0.30], 4, 0.055);
        }
    }
    w.quader(VERZINKT, farben::ZINK, [0.0, z], [2.0 * halb, 0.24], [y - 0.16, y]);
}

fn feld(v: usize, fern: bool) -> W {
    let mut w = W::neu();
    let halb = 0.5 * t::FELD;
    let iso = |w: &mut W, a: V, b: V, r: f32, n: usize| if fern { w.b.rohr(super::LACK, farben::TUER_BRAUN, a, b, [0.8 * r, 0.7 * r], 5) } else { w.isolator(a, b, r, n) };
    // ---- the busbars: tubes on post insulators, from edge to edge
    for z in SCHIENEN {
        w.b.rohr(VERZINKT, farben::STAHL_HELL, [-halb, HOCH, z], [halb, HOCH, z], [0.075, 0.075], if fern { 5 } else { 10 });
        iso(&mut w, [-0.5 * halb, 4.35, z], [-0.5 * halb, HOCH - 0.10, z], 0.15, 8);
    }
    for x in [-0.5 * halb] {
        // (one frame along carries the three)
        for z in [SCHIENEN[0] + 0.3, SCHIENEN[2] - 0.3] {
            if fern { w.b.stab(VERZINKT, farben::ZINK, [x, 0.0, z], [x, 4.3, z], 0.22) } else { w.fundament(x, z, 0.8, 0.8); w.gitter(VERZINKT, farben::ZINK, [x, 0.1, z], [x, 4.2, z], [0.42, 0.34], 6, 0.06); }
        }
        w.quader(VERZINKT, farben::ZINK, [x, SCHIENEN[1]], [0.24, SCHIENEN[0] - SCHIENEN[2] + 1.2], [4.18, 4.35]);
    }
    // ---- a disconnector: two posts for each phase, the arm that turns between them
    let trenner = |w: &mut W, z: f32, offen: bool| {
        bock(w, z - 0.75, 2.5, 3.3, fern);
        bock(w, z + 0.75, 2.5, 3.3, fern);
        for (i, x) in PHASEN.into_iter().enumerate() {
            for d in [-0.75f32, 0.75] {
                iso(w, [x, 2.5, z + d], [x, 3.75, z + d], 0.13, 7);
            }
            if offen && i == 1 && !fern {
                w.b.rohr(VERZINKT, farben::STAHL_HELL, [x, 3.82, z - 0.75], [x + 0.62, 3.82, z - 0.45], [0.03, 0.03], 6);
                w.b.rohr(VERZINKT, farben::STAHL_HELL, [x, 3.82, z + 0.75], [x - 0.62, 3.82, z + 0.45], [0.03, 0.03], 6);
            } else {
                w.b.rohr(VERZINKT, farben::STAHL_HELL, [x, 3.82, z - 0.95], [x, 3.82, z + 0.95], [0.035, 0.035], 6);
            }
        }
        if !fern {
            // (the rod its drive turns)
            w.b.rohr(LACKIERT, farben::ZINK, [-3.2, 2.62, z - 0.75], [3.2, 2.62, z - 0.75], [0.025, 0.025], 6);
            w.quader(LACKIERT, farben::STEIN_HELL, [2.4, z - 1.05], [0.42, 0.30], [1.0, 1.65]);
            w.b.rohr(LACKIERT, farben::ZINK, [2.4, 1.6, z - 0.9], [2.4, 2.6, z - 0.75], [0.02, 0.02], 6);
        }
    };
    trenner(&mut w, -4.2, false);
    // ---- the breaker: a pillar for each phase, its chamber on top, the cubicle with its drive
    let z = 0.0f32;
    for x in PHASEN {
        if fern {
            w.b.stab(VERZINKT, farben::ZINK, [x, 0.0, z], [x, 2.3, z], 0.24);
        } else {
            w.fundament(x, z, 0.9, 0.9);
            w.quader(VERZINKT, farben::ZINK, [x, z], [0.32, 0.32], [0.16, 2.25]);
            w.quader(VERZINKT, farben::ZINK, [x, z], [0.5, 0.5], [2.20, 2.28]);
        }
        iso(&mut w, [x, 2.28, z], [x, 3.55, z], 0.15, 8);
        iso(&mut w, [x, 3.68, z], [x, 5.05, z], 0.19, 9);
        w.b.rohr(LACKIERT, farben::GRAU, [x, 3.53, z], [x, 3.70, z], [0.20, 0.20], 8);
        w.b.rohr(LACKIERT, farben::GRAU, [x, 5.05, z], [x, 5.22, z], [0.17, 0.13], 8);
    }
    w.quader(LACKIERT, farben::STEIN_HELL, [0.0, z + 0.62], [0.8, 0.5], [0.3, 1.75]);
    if !fern {
        w.quader(LACKIERT, farben::STEIN_HELL, [0.0, z + 0.62], [0.88, 0.58], [1.75, 1.80]);
        w.b.rohr(LACKIERT, farben::ZINK, [PHASEN[0], 1.95, z + 0.25], [PHASEN[2], 1.95, z + 0.25], [0.035, 0.035], 6);
        w.schild(S_STROM, [0.0, 1.35, z + 0.89], [0.30, 0.30], 0.0);
    }
    // ---- the measuring transformers: a pot, a pillar, a head
    if v != 2 {
        for x in PHASEN {
            let z = 3.6;
            if fern { w.b.stab(VERZINKT, farben::ZINK, [x, 0.0, z], [x, 2.3, z], 0.22) } else { w.fundament(x, z, 0.8, 0.8); w.gitter(VERZINKT, farben::ZINK, [x, 0.1, z], [x, 2.2, z], [0.40, 0.40], 3, 0.055); }
            w.quader(LACKIERT, farben::GRAU, [x, z], [0.56, 0.56], [2.2, 2.75]);
            iso(&mut w, [x, 2.75, z], [x, 4.35, z], 0.20, 9);
            w.b.dreh(LACKIERT, farben::GRAU, [x, 4.33, z], &[[0.20, 0.0], [0.30, 0.10], [0.30, 0.42], [0.18, 0.56], [0.0, 0.58]], if fern { 6 } else { 14 });
        }
        trenner(&mut w, 7.2, v == 0);
    }
    // ---- the ropes between them
    let dick = 0.032;
    for (i, x) in PHASEN.into_iter().enumerate() {
        let s = SCHIENEN[i];
        w.seil(SEIL, [x, HOCH, s], [x, 3.85, -5.1], 0.12, dick);
        w.seil(SEIL, [x, 3.85, -3.3], [x, 3.62, -0.15], 0.10, dick);
        if v == 2 {
            w.seil(SEIL, [x, 5.2, 0.1], [x, 3.2, 1.4], 0.05, dick);
            continue;
        }
        w.seil(SEIL, [x, 5.20, 0.1], [x, 4.9, 3.5], 0.12, dick);
        w.seil(SEIL, [x, 4.7, 3.8], [x, 3.85, 6.3], 0.10, dick);
        if v == 0 {
            // (up to the portal, strings of insulators on both of its sides, the line that leaves)
            w.seil(SEIL, [x, 3.85, 8.1], [x, 9.0, 11.3], -0.25, dick);
            iso(&mut w, [x, 9.05, 11.35], [x, 10.0, 12.35], 0.13, 8);
            iso(&mut w, [x, 10.0, 12.75], [x, 9.55, 14.05], 0.13, 8);
            w.seil(SEIL, [x, 9.0, 11.3], [x, 9.55, 14.05], 1.0, dick);
        } else {
            // (posts, over to the transformer)
            if fern { w.b.stab(VERZINKT, farben::ZINK, [x, 0.0, 11.0], [x, 3.4, 11.0], 0.18) } else { w.fundament(x, 11.0, 0.7, 0.7); w.gitter(VERZINKT, farben::ZINK, [x, 0.1, 11.0], [x, 3.4, 11.0], [0.34, 0.28], 5, 0.05); }
            iso(&mut w, [x, 3.4, 11.0], [x, 4.7, 11.0], 0.14, 8);
            w.seil(SEIL, [x, 3.85, 8.1], [x, 4.75, 11.0], 0.12, dick);
            w.seil(SEIL, [x, 4.75, 11.0], [[-1.82f32, 0.0, 1.82][i], 5.72, t::UMSPANNER_AB - 0.85], 0.20, dick);
        }
    }
    if v == 2 {
        bock(&mut w, 1.4, 2.4, 3.3, fern);
        for x in PHASEN {
            iso(&mut w, [x, 2.4, 1.4], [x, 3.2, 1.4], 0.12, 5);
        }
    }
    if v == 0 {
        for s in [-1.0f32, 1.0] {
            let x = s * (halb - 0.55);
            if fern {
                w.b.stab(VERZINKT, farben::ZINK, [x, 0.0, 12.55], [x, 12.4, 12.55], 0.42);
            } else {
                w.fundament(x, 12.55, 1.5, 1.5);
                w.gitter(VERZINKT, farben::ZINK, [x, 0.1, 12.55], [x, 10.4, 12.55], [0.95, 0.48], 11, 0.085);
                // (a point against lightning)
                w.b.rohr(VERZINKT, farben::ZINK, [x, 10.4, 12.55], [x, 13.2, 12.55], [0.05, 0.02], 6);
            }
        }
        if fern { w.quader(VERZINKT, farben::ZINK, [0.0, 12.55], [t::FELD - 1.0, 0.4], [9.9, 10.3]) } else { w.gitter(VERZINKT, farben::ZINK, [-halb + 0.4, 10.15, 12.55], [halb - 0.4, 10.15, 12.55], [0.5, 0.5], 12, 0.07) }
    }
    w
}
