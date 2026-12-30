// bild_land/haeuser/technik/park -- what belongs to a car park (trolleys' shelter, barrier, ticket machine, signs, a post that charges), to a filling station
// (islands with their pumps, the pole with the prices), to a pitch (the teams' shelter, the board with the score), to a graveyard (graves)

use landstrich::math::{cos, sin};
use landstrich::typen::Dingart;

use super::super::dinge::{Modell, W};
use super::super::farben::{self, Fach};
use super::super::form::{einheit, wuerfel, V};
use super::super::stoffe::{BETON, BRETT, GLATT, LACK, LAUBWERK, PUTZ};
use super::super::stoffe_anlagen::{Schild, ERDE, JE_HAUFEN, KIES, LACKIERT, S_LADEN, S_ORDNUNG, S_PARKEN, S_PREISE, S_ROLLSTUHL, S_ROTWEISS, S_SPIELSTAND, S_STROM, S_TARIF, S_VERBOTEN, VERZINKT};
use super::{eine, stufen, TAU};

pub fn modell(a: Dingart, v: usize) -> Modell {
    use Dingart as D;
    match a {
        D::Wagenbox => stufen(wagenbox(false), wagenbox(true), 0.0045, 0.060),
        D::Parkschranke => eine(schranke(), 0.008),
        D::Parkautomat => eine(automat(), 0.010),
        D::Tafel => eine(tafel(v), 0.010),
        D::Ladesaeule => eine(laden(), 0.010),
        D::Zapfinsel => stufen(insel(v, false), insel(v, true), 0.0045, 0.055),
        D::Preistafel => stufen(preise(v, false), preise(v, true), 0.0045, 0.090),
        D::Trainerbank => eine(bank(), 0.006),
        D::Spielstand => eine(spielstand(), 0.006),
        _ => eine(grab(v), 0.0085),
    }
}

/// a shelter of glass over rows of trolleys, open to the front
fn wagenbox(fern: bool) -> W {
    let mut w = W::neu();
    let (b, l) = (2.4f32, 5.0f32);
    for s in [-1.0f32, 1.0] {
        for z in [-0.5 * l, 0.0, 0.5 * l] {
            w.quader(VERZINKT, farben::ZINK, [s * 0.5 * b, z], [0.07, 0.07], [-0.1, 2.25]);
        }
        w.quader(GLATT, farben::GLAS_HELL, [s * 0.5 * b, 0.0], [0.02, l - 0.1], [0.35, 1.9]);
        w.quader(VERZINKT, farben::ZINK, [s * 0.5 * b, 0.0], [0.06, l], [1.9, 1.96]);
    }
    w.quader(GLATT, farben::GLAS_HELL, [0.0, -0.5 * l], [b - 0.1, 0.02], [0.35, 1.9]);
    // (the roof: an arch in four flats)
    let n = 6;
    let e = |i: usize| { let a = (i as f32 / n as f32 - 0.5) * 2.0; [a * (0.5 * b + 0.12), 2.62 - 0.38 * a * a] };
    for i in 0..n {
        let (p, q) = (e(i), e(i + 1));
        let c = 0.5 * l + 0.15;
        w.platte_beide(LACK, farben::GLAS_HELL, &[[p[0], p[1], -c], [p[0], p[1], c], [q[0], q[1], c], [q[0], q[1], -c]], [p[1] - q[1], q[0] - p[0], 0.0].map(|v: f32| -v).map(|v| -v));
        if !fern {
            for z in [-c, 0.0, c] {
                w.b.stab(VERZINKT, farben::ZINK, [p[0], p[1], z], [q[0], q[1], z], 0.05);
            }
        }
    }
    for r in 0..2 {
        let x = (r as f32 - 0.5) * 1.05;
        if fern {
            w.quader(VERZINKT, farben::ZINK, [x, -0.3], [0.55, 3.8], [0.45, 0.95]);
            continue;
        }
        w.quader(VERZINKT, farben::ZINK, [x + 0.42, 0.0], [0.04, l - 0.4], [0.05, 0.09]);
        let zahl = [13, 8][r];
        for i in 0..zahl {
            // (one pushed into the other: only the rims and handles are told apart)
            let z = -0.5 * l + 0.55 + 0.27 * i as f32;
            let f = farben::STAHL_HELL;
            for s in [-1.0f32, 1.0] {
                w.b.stab(VERZINKT, f, [x + s * 0.26, 0.93, z - 0.45], [x + s * 0.28, 0.98, z + 0.40], 0.022);
                w.b.stab(VERZINKT, f, [x + s * 0.24, 0.50, z - 0.30], [x + s * 0.28, 0.98, z + 0.40], 0.022);
                w.b.stab(VERZINKT, f, [x + s * 0.25, 0.12, z - 0.35], [x + s * 0.27, 0.55, z + 0.36], 0.026);
            }
            w.b.stab(LACKIERT, farben::ROT, [x - 0.29, 1.01, z + 0.44], [x + 0.29, 1.01, z + 0.44], 0.035);
            w.b.stab(VERZINKT, f, [x - 0.26, 0.93, z - 0.45], [x + 0.26, 0.93, z - 0.45], 0.022);
        }
        for s in [-1.0f32, 1.0] {
            super::super::zaun::blatt(&mut w.b, &[[x + s * 0.27, 0.0, -0.5 * l + 0.2], [x + s * 0.27, 0.0, -0.5 * l + 0.9 + 0.27 * zahl as f32]], 1, 0.45, 0.52, 0.94);
        }
    }
    if !fern {
        w.schild(S_ORDNUNG, [0.0, 1.35, -0.5 * l + 0.03], [0.5, 0.5], 0.0);
    }
    w
}

/// an island with a box, its arm over the lane to the right
fn schranke() -> W {
    let mut w = W::neu();
    w.quader(BETON, farben::BETON, [0.0, 0.0], [0.9, 2.6], [-0.2, 0.14]);
    w.quader(LACKIERT, farben::GELB, [0.0, 0.7], [0.32, 0.38], [0.14, 1.12]);
    w.quader(LACKIERT, farben::STAHL_DUNKEL, [0.0, 0.7], [0.36, 0.42], [1.12, 1.17]);
    // (a tube, red and white)
    for i in 0..7 {
        let (a, b) = (0.18 + 0.46 * i as f32, 0.18 + 0.46 * (i + 1) as f32);
        w.b.rohr(LACKIERT, if i % 2 == 0 { farben::ROT } else { farben::WEISS }, [a, 0.98, 0.7], [b, 0.98, 0.7], [0.04, 0.04], 8);
    }
    w.quader(LACKIERT, farben::STEIN_HELL, [0.0, -0.7], [0.36, 0.42], [0.14, 1.45]);
    w.quader(LACKIERT, farben::BLAU, [0.0, -0.7], [0.42, 0.48], [1.45, 1.52]);
    w.schild(S_TARIF, [0.0, 1.16, -0.47], [0.30, 0.38], 0.0);
    w
}

fn automat() -> W {
    let mut w = W::neu();
    w.quader(BETON, farben::BETON, [0.0, 0.0], [0.6, 0.6], [-0.2, 0.05]);
    w.quader(LACKIERT, farben::STAHL, [0.0, 0.0], [0.36, 0.30], [0.05, 1.55]);
    w.quader(LACKIERT, farben::BLAU, [0.0, 0.0], [0.40, 0.34], [1.55, 1.62]);
    w.quader(GLATT, farben::SCHWARZ, [0.0, 0.155], [0.20, 0.012], [1.18, 1.32]);
    w.quader(GLATT, farben::SCHWARZ, [0.0, 0.155], [0.16, 0.012], [0.72, 0.84]);
    w.quader(LACKIERT, farben::GELB, [0.10, 0.155], [0.05, 0.02], [1.02, 1.08]);
    w.b.rohr(VERZINKT, farben::ZINK, [0.0, 1.6, 0.0], [0.0, 2.5, 0.0], [0.025, 0.025], 6);
    w.schild(S_PARKEN, [0.0, 2.32, 0.03], [0.42, 0.42], 0.0);
    w.schild(S_TARIF, [0.0, 0.98, 0.158], [0.26, 0.20], 0.0);
    w
}

/// a post with a sign: the crate's numbers (technik::T_..)
fn tafel(v: usize) -> W {
    let mut w = W::neu();
    let (s, h, g): (Schild, f32, [f32; 2]) = [(S_PARKEN, 2.3, [0.6, 0.6]), (S_ROLLSTUHL, 2.1, [0.42, 0.42]), (S_TARIF, 1.9, [0.7, 0.9]), (S_STROM, 1.5, [0.32, 0.32]), (S_VERBOTEN, 1.6, [0.42, 0.42]), (S_ORDNUNG, 1.6, [1.2, 0.9]), (S_LADEN, 2.1, [0.42, 0.42]), (S_ROTWEISS, 0.9, [1.6, 0.25])][v];
    let breit = g[0] > 1.0;
    for x in if breit { &[-0.42f32, 0.42][..] } else { &[0.0f32][..] } {
        w.b.rohr(VERZINKT, farben::ZINK, [x * g[0], -0.2, -0.03], [x * g[0], h + 0.5 * g[1], -0.03], [0.03, 0.03], 6);
    }
    w.schild(s, [0.0, h, 0.012], g, 0.0);
    w
}

fn laden() -> W {
    let mut w = W::neu();
    w.quader(BETON, farben::BETON, [0.0, 0.0], [0.7, 0.6], [-0.2, 0.08]);
    w.quader(LACKIERT, farben::WEISS, [0.0, 0.0], [0.42, 0.28], [0.08, 1.75]);
    w.quader(LACKIERT, farben::TUER_GRUEN, [0.0, 0.0], [0.44, 0.30], [1.75, 1.85]);
    w.quader(GLATT, farben::SCHWARZ, [0.0, 0.142], [0.24, 0.01], [1.3, 1.5]);
    w.schild(S_LADEN, [0.0, 1.05, 0.15], [0.24, 0.24], 0.0);
    for s in [-1.0f32, 1.0] {
        w.quader(LACKIERT, farben::STAHL_DUNKEL, [s * 0.24, 0.02], [0.08, 0.12], [0.95, 1.15]);
        let p = |t: f32| [s * (0.27 + 0.06 * sin(t * 3.14)), 0.95 - 0.62 * sin(t * 3.14), 0.06 + 0.16 * t];
        for i in 0..6 {
            w.b.stab(GLATT, farben::SCHWARZ, p(i as f32 / 6.0), p((i + 1) as f32 / 6.0), 0.03);
        }
    }
    for x in [-0.75f32, 0.75] {
        w.rolle(LACKIERT, farben::GELB, [x, -0.1, 0.35], [x, 0.75, 0.35], 0.06, 10);
    }
    w
}

/// a fuel pump: its box, displays on both sides, nozzles in their holsters with hoses
fn zapfe(w: &mut W, z: f32, f: Fach) {
    w.quader(LACKIERT, farben::STEIN_HELL, [0.0, z], [0.50, 1.10], [0.15, 1.25]);
    w.quader(LACKIERT, f, [0.0, z], [0.54, 1.16], [1.25, 1.95]);
    w.quader(LACKIERT, farben::WEISS, [0.0, z], [0.56, 1.18], [1.95, 2.02]);
    for s in [-1.0f32, 1.0] {
        w.quader(GLATT, farben::SCHWARZ, [s * 0.272, z], [0.01, 0.62], [1.42, 1.78]);
        for (i, y) in [1.66f32, 1.50].into_iter().enumerate() {
            w.quader(GLATT, farben::LICHT, [s * 0.279, z + 0.05], [0.004, 0.36 - 0.08 * i as f32], [y - 0.045, y + 0.045]);
        }
        for i in 0..4 {
            let q = z - 0.36 + 0.24 * i as f32;
            let c = [farben::SCHWARZ, farben::GRUEN, farben::GELB, farben::BLAU][i];
            w.quader(LACKIERT, farben::STAHL_DUNKEL, [s * 0.27, q], [0.06, 0.15], [0.86, 1.18]);
            w.quader(LACKIERT, c, [s * 0.32, q], [0.07, 0.05], [0.98, 1.20]);
            w.b.stab(VERZINKT, farben::STAHL_HELL, [s * 0.33, 1.02, q], [s * 0.36, 0.84, q], 0.025);
            let p = |t: f32| [s * (0.30 + 0.13 * sin(t * 3.14)), 1.16 - 0.85 * sin(t * 3.14) + 0.72 * t, q + 0.05 * sin(t * 6.28)];
            for k in 0..7 {
                w.b.stab(GLATT, farben::SCHWARZ, p(k as f32 / 7.0), p((k + 1) as f32 / 7.0), 0.032);
            }
        }
    }
}

fn insel(v: usize, fern: bool) -> W {
    let mut w = W::neu();
    let l = [3.6f32, 6.4][v];
    let f = [farben::BLAU, farben::ROT][v];
    let zs: &[f32] = if v == 0 { &[0.0] } else { &[-1.35, 1.35] };
    if fern {
        w.quader(BETON, farben::BETON, [0.0, 0.0], [1.2, l], [-0.2, 0.15]);
        for z in zs {
            w.quader(LACKIERT, f, [0.0, *z], [0.54, 1.16], [0.15, 2.0]);
        }
        return w;
    }
    // (an island with round ends, its kerb yellow and black no more than a hand high)
    w.quader(BETON, farben::BETON, [0.0, 0.0], [1.2, l - 1.2], [-0.2, 0.15]);
    for s in [-1.0f32, 1.0] {
        w.walze(BETON, farben::BETON, [0.0, 0.0, s * 0.5 * (l - 1.2)], &[[0.6, -0.2], [0.6, 0.15], [0.0, 0.15]], 20);
        let z = s * (0.5 * l - 0.30);
        w.rolle(LACKIERT, farben::GELB, [-0.38, 0.15, z], [-0.38, 0.85, z], 0.05, 10);
        w.rolle(LACKIERT, farben::GELB, [0.38, 0.15, z], [0.38, 0.85, z], 0.05, 10);
        w.rolle(LACKIERT, farben::GELB, [-0.38, 0.85, z], [0.38, 0.85, z], 0.05, 10);
    }
    for z in zs {
        zapfe(&mut w, *z, f);
    }
    // (a bin, a bucket for the panes, a holder with gloves)
    let z = if v == 0 { 1.05 } else { 0.0 };
    w.quader(LACKIERT, farben::STAHL, [0.0, z], [0.36, 0.36], [0.15, 1.0]);
    w.rolle(LACKIERT, farben::ROT, [0.0, 0.62, z - 0.34], [0.0, 0.90, z - 0.34], 0.13, 10);
    w
}

fn preise(v: usize, fern: bool) -> W {
    let mut w = W::neu();
    let (h, b) = ([6.2f32, 3.6][v], [1.7f32, 1.3][v]);
    w.quader(LACKIERT, farben::STAHL_HELL, [0.0, 0.0], [b, 0.32], [0.0, h]);
    w.quader(LACKIERT, [farben::BLAU, farben::ROT][v], [0.0, 0.0], [b + 0.06, 0.38], [h - 0.28 * h, h + 0.06]);
    for s in [0.0f32, 0.5 * TAU] {
        w.schild(S_PREISE, [0.0, 0.45 * h, if s == 0.0 { 0.175 } else { -0.175 }], [0.92 * b, 0.46 * h], s);
    }
    if !fern {
        w.quader(BETON, farben::BETON, [0.0, 0.0], [b + 0.5, 0.9], [-0.3, 0.12]);
        for s in [-1.0f32, 1.0] {
            w.quader(LACK, farben::WEISS, [0.0, s * 0.195], [0.62 * b, 0.01], [h - 0.19 * h, h - 0.09 * h]);
        }
    }
    w
}

/// seats under a curved pane, for the teams beside a pitch
fn bank() -> W {
    let mut w = W::neu();
    let l = 5.0f32;
    w.quader(BETON, farben::BETON, [0.0, -0.2], [l, 1.5], [-0.2, 0.06]);
    let e = |i: usize| { let a = i as f32 / 7.0 * 0.32 * TAU; [-0.75 + 1.35 * (1.0 - cos(a)) * 0.95, 0.10 + 2.0 * sin(a)] };
    for i in 0..7 {
        let (p, q) = (e(i), e(i + 1));
        let c = 0.5 * l;
        w.platte_beide(LACK, farben::GLAS_HELL, &[[-c, p[1], p[0]], [c, p[1], p[0]], [c, q[1], q[0]], [-c, q[1], q[0]]], [0.0, q[0] - p[0], -(q[1] - p[1])]);
        for x in [-c, -c / 3.0, c / 3.0, c] {
            w.b.stab(LACKIERT, farben::STAHL_HELL, [x, p[1], p[0]], [x, q[1], q[0]], 0.05);
        }
    }
    for i in 0..9 {
        let x = -0.5 * l + 0.55 * (i as f32 + 0.55);
        let f = if i % 2 == 0 { farben::ROT } else { farben::WEISS };
        w.quader(LACKIERT, f, [x, -0.2], [0.42, 0.42], [0.42, 0.48]);
        w.quader(LACKIERT, f, [x, -0.42], [0.42, 0.05], [0.48, 0.86]);
        w.quader(LACKIERT, farben::STAHL, [x, -0.25], [0.06, 0.06], [0.06, 0.42]);
    }
    w
}

fn spielstand() -> W {
    let mut w = W::neu();
    for x in [-1.5f32, 1.5] {
        w.quader(LACKIERT, farben::ZINK, [x, -0.1], [0.18, 0.18], [-0.3, 5.2]);
        w.fundament(x, -0.1, 0.8, 0.8);
    }
    w.quader(LACKIERT, farben::STAHL_DUNKEL, [0.0, 0.0], [5.0, 0.24], [2.9, 5.3]);
    w.schild(S_SPIELSTAND, [0.0, 4.1, 0.135], [4.7, 2.2], 0.0);
    w
}

/// a grave: its border, what is planted on it, its stone; the last one a wooden cross on fresh soil
fn grab(v: usize) -> W {
    let mut w = W::neu();
    let doppelt = v == 1 || v == 4;
    let (b, l) = (if doppelt { 1.9f32 } else { 0.95 }, 1.9f32);
    let (a, c) = (0.5 * b, 0.5 * l);
    // (its stone stands at the back; one walks up to its front)
    let stein: Fach = [farben::STEIN, farben::STAHL_DUNKEL, farben::STEIN_HELL, farben::FELS, farben::GRAU, farben::HOLZ][v];
    let salz = 70 + v as u32;
    let tuff = |w: &mut W, x: f32, z: f32, g: f32, h: f32| {
        for i in 0..2 {
            let r = i as f32 * 0.8;
            let (s, k) = (sin(r), cos(r));
            let p = |a: f32, y: f32, b: f32| -> V { [x + a * k + b * s, y, z - a * s + b * k] };
            for q in [-1.0f32, 1.0] {
                w.b.flaeche(LAUBWERK, &[p(-g, 0.08, q * g), p(g, 0.08, q * g), p(0.6 * g, 0.08 + h, q * 0.6 * g), p(-0.6 * g, 0.08 + h, q * 0.6 * g)], einheit([q * s, 0.5, q * k]), &[[0.0, 0.0], [1.6 * g, 0.0], [1.6 * g, h], [0.0, h]]);
                w.b.flaeche(LAUBWERK, &[p(q * g, 0.08, -g), p(q * g, 0.08, g), p(q * 0.6 * g, 0.08 + h, 0.6 * g), p(q * 0.6 * g, 0.08 + h, -0.6 * g)], einheit([q * k, 0.5, -q * s]), &[[0.0, 0.0], [1.6 * g, 0.0], [1.6 * g, h], [0.0, h]]);
            }
            w.b.flaeche(LAUBWERK, &[p(-0.6 * g, 0.08 + h, -0.6 * g), p(0.6 * g, 0.08 + h, -0.6 * g), p(0.6 * g, 0.08 + h, 0.6 * g), p(-0.6 * g, 0.08 + h, 0.6 * g)], [0.0, 1.0, 0.0], &[[0.0, 0.0], [g, 0.0], [g, g], [0.0, g]]);
        }
    };
    if v == 5 {
        w.ebene(ERDE, JE_HAUFEN, &[[-a, 0.10, -c], [a, 0.10, -c], [a, 0.06, c], [-a, 0.06, c]]);
        for s in [-1.0f32, 1.0] {
            w.platte(ERDE, farben::HOLZ, &[[s * a, 0.09, -c], [s * a, 0.05, c], [s * (a + 0.12), -0.05, c], [s * (a + 0.12), -0.05, -c]], [s, 0.6, 0.0]);
        }
        w.quader(BRETT, farben::HOLZ, [0.0, -c + 0.1], [0.10, 0.05], [0.0, 1.05]);
        w.quader(BRETT, farben::HOLZ, [0.0, -c + 0.13], [0.52, 0.03], [0.72, 0.84]);
        for (i, f) in [(0u32, farben::ROT), (1, farben::WEISS), (2, farben::GELB)] {
            let z = -0.3 + 0.45 * i as f32;
            w.b.dreh(LAUBWERK, farben::HECKE, [0.0, 0.10, z], &[[0.30, 0.0], [0.26, 0.10], [0.14, 0.10]], 10);
            for k in 0..8 {
                let q = k as f32 * TAU / 8.0;
                w.b.dreh(GLATT, f, [0.21 * cos(q), 0.19, z + 0.21 * sin(q)], &[[0.035, 0.0], [0.05, 0.03], [0.0, 0.05]], 5);
            }
        }
        return w;
    }
    for (x, z, bb, ll) in [(-a + 0.05, 0.0f32, 0.10f32, l), (a - 0.05, 0.0, 0.10, l), (0.0, c - 0.05, b - 0.2, 0.10)] {
        w.quader(BETON, stein, [x, z], [bb, ll], [-0.15, 0.13]);
    }
    let feld = [[-a + 0.1, 0.07, -c], [a - 0.1, 0.07, -c], [a - 0.1, 0.07, c - 0.1], [-a + 0.1, 0.07, c - 0.1]];
    if v == 4 {
        w.ebene(KIES, JE_HAUFEN, &feld);
        w.quader(LACK, stein, [0.0, 0.25], [0.7, 0.9], [0.05, 0.12]);
    } else {
        w.ebene(ERDE, JE_HAUFEN, &feld);
    }
    // ---- the stone: a slab, a broad one of polished stone, an arch, a rough rock, a stele
    match v {
        0 => { w.quader(PUTZ, stein, [0.0, -c + 0.10], [0.62, 0.16], [0.0, 0.92]); w.quader(PUTZ, stein, [0.0, -c + 0.10], [0.78, 0.26], [-0.1, 0.16]); }
        1 => { w.quader(LACK, stein, [0.0, -c + 0.10], [1.5, 0.15], [0.12, 0.98]); w.quader(LACK, stein, [0.0, -c + 0.10], [1.7, 0.28], [-0.1, 0.13]); }
        2 => {
            w.quader(PUTZ, stein, [0.0, -c + 0.10], [0.60, 0.16], [0.0, 0.76]);
            let p: alloc::vec::Vec<V> = (0..=8).map(|i| { let q = 0.5 * TAU * i as f32 / 8.0; [0.30 * cos(q), 0.76 + 0.26 * sin(q), 0.0] }).collect();
            for (z, s) in [(-c + 0.02, -1.0f32), (-c + 0.18, 1.0)] {
                w.platte(PUTZ, stein, &p.iter().map(|q| [q[0], q[1], z]).collect::<alloc::vec::Vec<V>>(), [0.0, 0.0, s]);
            }
            for k in p.windows(2) {
                w.platte(PUTZ, stein, &[[k[0][0], k[0][1], -c + 0.02], [k[1][0], k[1][1], -c + 0.02], [k[1][0], k[1][1], -c + 0.18], [k[0][0], k[0][1], -c + 0.18]], [k[0][0] + k[1][0], 1.0, 0.0]);
            }
        }
        3 => {
            let e = |i: usize, k: usize| -> V { let q = i as f32 * TAU / 9.0; let r = [0.34f32, 0.36, 0.28, 0.12][k] * (0.85 + 0.3 * wuerfel(salz + (i % 9) as u32, k as u32)); [r * cos(q), [-0.1f32, 0.35, 0.75, 0.95][k] + 0.06 * wuerfel(salz + (i % 9) as u32, 9 + k as u32), -c + 0.16 + 0.42 * r * sin(q)] };
            for i in 0..9 {
                for k in 0..3 {
                    let p = [e(i, k), e(i + 1, k), e(i + 1, k + 1), e(i, k + 1)];
                    let q = (i as f32 + 0.5) * TAU / 9.0;
                    w.platte(PUTZ, stein, &p, [cos(q), 0.3, sin(q)]);
                }
            }
            let p: alloc::vec::Vec<V> = (0..9).map(|i| e(i, 3)).collect();
            w.platte(PUTZ, stein, &p, [0.0, 1.0, 0.0]);
        }
        _ => { w.quader(LACK, stein, [-0.45, -c + 0.12], [0.34, 0.24], [0.0, 1.25]); w.quader(LACK, farben::BRONZE, [-0.45, -c + 0.245], [0.12, 0.012], [0.82, 1.08]); }
    }
    if v != 4 && v != 3 {
        // (the name: lines cut into it)
        for i in 0..3 {
            let y = 0.66 - 0.11 * i as f32;
            w.quader(GLATT, if v == 1 { farben::GOLD } else { farben::SOCKEL }, [0.0, -c + 0.182], [[0.36f32, 0.28, 0.22][i] * if v == 1 { 1.8 } else { 1.0 }, 0.006], [y, y + 0.045]);
        }
    }
    // ---- what grows on it, a lamp, a vase
    let blueten = [farben::ROT, farben::WEINROT, farben::GELB, farben::WEISS, farben::ORANGE][v % 5];
    if v != 4 {
        for i in 0..if doppelt { 9u32 } else { 5 } {
            let (x, z) = ((wuerfel(salz + i, 1) - 0.5) * (b - 0.5), (wuerfel(salz + i, 2) - 0.45) * (l - 0.7));
            tuff(&mut w, x, z, 0.13 + 0.06 * wuerfel(salz + i, 3), 0.10 + 0.12 * wuerfel(salz + i, 4));
        }
        for i in 0..if doppelt { 16u32 } else { 9 } {
            let (x, z) = ((wuerfel(salz + i, 5) - 0.5) * (b - 0.35), 0.15 + 0.5 * wuerfel(salz + i, 6));
            w.b.dreh(GLATT, blueten, [x, 0.13, z], &[[0.03, 0.0], [0.055, 0.04], [0.0, 0.07]], 5);
        }
    }
    w.b.dreh(LACK, farben::ROT, [0.30 * b, 0.07, -0.25], &[[0.045, 0.0], [0.05, 0.13], [0.03, 0.15]], 8);
    w.b.dreh(LACKIERT, farben::BRONZE, [0.30 * b, 0.22, -0.25], &[[0.055, 0.0], [0.0, 0.05]], 8);
    w
}
