// bild_land/haeuser/baudinge -- what stands about where something is built: the builders' wagon, a cabin, bricks on pallets, iron, planks, heaps of sand
// and earth, the sign at the gate.  As dinge.rs has them: the foot at the origin, the front to +z

use alloc::vec::Vec;

use landstrich::typen::Dingart;

use super::dinge::{Modell, U, W, Z};
use super::farben::{self, Fach};
use super::form::{wuerfel, Muster};
use super::ruine;
use super::stoffe::{BALKEN, BRETT, GLATT, HOHLZIEGEL, KIESDACH, PUTZ, TRUEMMER, WELLE};

/// variants of a kind (None: the others know it)
pub fn zahl(a: Dingart) -> Option<usize> {
    use Dingart as D;
    Some(match a {
        D::Steinpalette => 4,
        D::Bauwagen | D::Toilettenhaus | D::Sandhaufen | D::Schalholz => 2,
        D::Baustahl | D::Erdhaufen | D::Bauschild => 1,
        _ => return None,
    })
}

/// (it comes with the town's middle stage)
pub fn gross(a: Dingart) -> bool {
    use Dingart as D;
    matches!(a, D::Bauwagen | D::Toilettenhaus | D::Sandhaufen | D::Erdhaufen | D::Schalholz | D::Steinpalette)
}

/// a pallet of wood: 1.2 x 0.8 m, its middle; -> the height of its boards
fn palette(w: &mut W, x: f32, z: f32) -> f32 {
    let m = Muster::Meter(farben::HOLZ_GRAU);
    for q in [-0.34f32, 0.0, 0.34] {
        w.b.kasten(BRETT, m, [x, 0.0, z + q], U, Z, [0.60, 0.05], [0.0, 0.11], false);
    }
    for i in 0..6 {
        w.b.kasten(BRETT, m, [x - 0.53 + 0.212 * i as f32, 0.0, z], U, Z, [0.065, 0.40], [0.11, 0.135], false);
    }
    0.135
}

pub fn modell(a: Dingart, v: usize) -> Option<Modell> {
    use Dingart as D;
    zahl(a)?;
    let mut w = W::neu();
    let mut fern = Vec::new();
    let (mut weg, mut wechsel) = (0.007f32, 0.0f32);
    let z = |k: u32| wuerfel(0x8A0 ^ (v as u32) << 6, k);
    match a {
        D::Bauwagen => {
            let f = [farben::BLAU, farben::TUER_GRUEN][v];
            let blech = |f: Fach| Muster::Meter(f);
            // ---- the box of ribbed sheet, a round roof that hangs over, its frame, two axles
            w.b.kasten(WELLE, blech(f), [0.0, 0.0, 0.0], U, Z, [1.15, 2.30], [0.78, 2.75], true);
            let bogen: Vec<[f32; 2]> = (0..=6).map(|i| { let t = i as f32 / 3.0 - 1.0; [1.24 * t, 2.74 + 0.30 * (1.0 - t * t)] }).collect();
            for p in bogen.windows(2) {
                let n = [p[0][1] - p[1][1], p[1][0] - p[0][0], 0.0];
                w.flaeche(GLATT, farben::STAHL_HELL, &[[p[0][0], p[0][1], -2.42], [p[1][0], p[1][1], -2.42], [p[1][0], p[1][1], 2.42], [p[0][0], p[0][1], 2.42]], n);
                w.flaeche(GLATT, farben::STAHL, &[[p[0][0], p[0][1] - 0.03, -2.42], [p[1][0], p[1][1] - 0.03, -2.42], [p[1][0], p[1][1] - 0.03, 2.42], [p[0][0], p[0][1] - 0.03, 2.42]], [-n[0], -n[1], 0.0]);
                for s in [-1.0f32, 1.0] {
                    w.flaeche(GLATT, f, &[[p[0][0], 2.72, s * 2.31], [p[1][0], 2.72, s * 2.31], [p[1][0], p[1][1], s * 2.31], [p[0][0], p[0][1], s * 2.31]], [0.0, 0.0, s]);
                }
            }
            for s in [-1.0f32, 1.0] {
                w.kiste(farben::STAHL_DUNKEL, [s * 0.95, 0.0], [0.12, 4.6], [0.62, 0.78]);
                for k in [-1.35f32, 1.35] {
                    w.rad(s * 1.0, 0.40, k, 0.40, 0.18, 14);
                }
                // (windows with a shutter each)
                for (k, da) in [(-1.3f32, true), (0.1, s > 0.0)] {
                    if da {
                        w.kiste(farben::WEISS, [s * 1.155, k], [0.05, 0.86], [1.58, 2.34]);
                        w.kiste(farben::GLAS, [s * 1.175, k], [0.03, 0.72], [1.65, 2.27]);
                        w.kiste(f, [s * 1.19, k + 0.68], [0.04, 0.44], [1.56, 2.36]);
                        w.kiste(farben::WEISS, [s * 1.18, k], [0.04, 0.04], [1.65, 2.27]);
                    }
                }
            }
            // (the door in its long side, steps to it, a pipe, the drawbar)
            w.kiste(farben::WEISS, [-1.155, 1.35], [0.05, 0.92], [0.82, 2.60]);
            w.kiste(farben::HOLZ_GRAU, [-1.175, 1.35], [0.04, 0.80], [0.86, 2.54]);
            w.kiste(farben::STAHL_HELL, [-1.21, 1.68], [0.04, 0.10], [1.62, 1.66]);
            for i in 0..3 {
                w.kiste(farben::HOLZ, [-1.35 - 0.22 * i as f32, 1.35], [0.24, 0.80], [0.56 - 0.22 * i as f32, 0.60 - 0.22 * i as f32]);
            }
            for s in [-0.36f32, 0.36] {
                w.stab(farben::HOLZ, [-1.2, 0.72, 1.35 + s], [-1.95, 0.02, 1.35 + s], 0.05);
            }
            w.b.rohr(GLATT, farben::STAHL_DUNKEL, [0.55, 2.8, -1.7], [0.55, 3.45, -1.7], [0.06, 0.06], 8);
            w.b.dreh(GLATT, farben::STAHL_DUNKEL, [0.55, 3.46, -1.7], &[[0.13, 0.0], [0.0, 0.09]], 8);
            for s in [-0.5f32, 0.5] {
                w.stab(farben::STAHL_DUNKEL, [s, 0.68, 2.3], [0.0, 0.62, 3.5], 0.08);
            }
            w.stab(farben::STAHL, [0.0, 0.0, 3.3], [0.0, 0.75, 3.3], 0.06);
            let mut q = W::neu();
            q.kiste(f, [0.0, 0.0], [2.3, 4.6], [0.7, 2.75]);
            q.kiste(farben::STAHL_HELL, [0.0, 0.0], [1.9, 4.8], [2.75, 3.0]);
            fern = q.fertig();
            (weg, wechsel) = (0.004, 0.05);
        }
        D::Toilettenhaus => {
            let f = [farben::BLAU, farben::TUER_GRUEN][v];
            palette(&mut w, 0.0, 0.0);
            let (b, h0, h1) = (0.55f32, 0.14f32, 2.12f32);
            w.kiste(farben::STAHL_DUNKEL, [0.0, 0.0], [1.12, 1.12], [0.05, 0.16]);
            w.kiste(f, [0.0, 0.0], [2.0 * b, 2.0 * b], [h0, h1]);
            // (posts at its corners, ribs in its walls, a white roof that lets the light in)
            for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                w.kiste(f, [x * b, z * b], [0.09, 0.09], [h0, h1 + 0.02]);
            }
            for i in 0..4 {
                let k = -0.36 + 0.24 * i as f32;
                for s in [-1.0f32, 1.0] {
                    w.kiste(f, [s * (b + 0.012), k], [0.03, 0.07], [h0 + 0.1, h1 - 0.25]);
                }
                w.kiste(f, [k, -b - 0.012], [0.07, 0.03], [h0 + 0.1, h1 - 0.25]);
            }
            w.flaeche(GLATT, farben::WEISS, &[[-0.60, h1, 0.60], [0.60, h1, 0.60], [0.36, h1 + 0.22, 0.36], [-0.36, h1 + 0.22, 0.36]], [0.0, 0.8, 0.6]);
            w.flaeche(GLATT, farben::WEISS, &[[-0.60, h1, -0.60], [0.60, h1, -0.60], [0.36, h1 + 0.22, -0.36], [-0.36, h1 + 0.22, -0.36]], [0.0, 0.8, -0.6]);
            w.flaeche(GLATT, farben::WEISS, &[[0.60, h1, -0.60], [0.60, h1, 0.60], [0.36, h1 + 0.22, 0.36], [0.36, h1 + 0.22, -0.36]], [0.6, 0.8, 0.0]);
            w.flaeche(GLATT, farben::WEISS, &[[-0.60, h1, -0.60], [-0.60, h1, 0.60], [-0.36, h1 + 0.22, 0.36], [-0.36, h1 + 0.22, -0.36]], [-0.6, 0.8, 0.0]);
            w.flaeche(GLATT, farben::WEISS, &[[-0.36, h1 + 0.22, -0.36], [0.36, h1 + 0.22, -0.36], [0.36, h1 + 0.22, 0.36], [-0.36, h1 + 0.22, 0.36]], [0.0, 1.0, 0.0]);
            // (its door, the bolt, slots for air)
            w.kiste(farben::STAHL_HELL, [0.0, b + 0.012], [0.84, 0.03], [h0 + 0.04, h1 - 0.10]);
            w.kiste(f, [0.0, b + 0.022], [0.76, 0.03], [h0 + 0.08, h1 - 0.14]);
            w.kiste(farben::WEISS, [0.30, b + 0.045], [0.10, 0.03], [1.10, 1.18]);
            for i in 0..3 {
                w.kiste(farben::SCHWARZ, [0.0, b + 0.040], [0.42, 0.005], [1.78 + 0.05 * i as f32, 1.80 + 0.05 * i as f32]);
            }
            w.b.rohr(GLATT, farben::SCHWARZ, [0.38, 1.9, -0.42], [0.38, 2.55, -0.42], [0.05, 0.05], 7);
            weg = 0.005;
        }
        D::Steinpalette => {
            // (full; half taken; under foil; two, one on the other)
            let ton = Muster::Meter(farben::TON);
            let y = palette(&mut w, 0.0, 0.0);
            let lagen = [4usize, 2, 4, 4][v];
            for l in 0..lagen {
                let h = y + 0.25 * l as f32;
                // (the top one lacks some)
                let voll = v == 2 || l + 1 < lagen;
                for i in 0..5 {
                    if voll || z(20 + i) < 0.7 {
                        let x = -0.48 + 0.24 * i as f32;
                        w.b.kasten(HOHLZIEGEL, ton, [x + 0.006 * (z(40 + i + 9 * l as u32) - 0.5), 0.0, 0.0], U, Z, [0.117, 0.385], [h, h + 0.243], false);
                    }
                }
            }
            let oben = y + 0.25 * lagen as f32;
            for x in [-0.32f32, 0.32] {
                // (bands of steel round them)
                if v != 1 {
                    w.stab(farben::STAHL_DUNKEL, [x, y, 0.392], [x, oben + 0.004, 0.392], 0.018);
                    w.stab(farben::STAHL_DUNKEL, [x, oben + 0.004, -0.392], [x, oben + 0.004, 0.392], 0.018);
                }
            }
            if v == 2 {
                w.b.kasten(GLATT, Muster::Farbe(farben::SILBER), [0.0, 0.0, 0.0], U, Z, [0.625, 0.41], [oben - 0.32, oben + 0.012], false);
            }
            for i in 0..if v == 1 { 5 } else { 2 } {
                // (some beside it)
                let (a, b) = (z(60 + i) * 6.283, 0.72 + 0.22 * z(70 + i));
                let (s, c) = landstrich::math::sin_cos(a);
                w.b.kasten(HOHLZIEGEL, ton, [b * c * 1.2, 0.0, b * s], (c, s), (-s, c), [0.117, 0.24], [0.0, 0.235], false);
            }
            let mut q = W::neu();
            q.kiste(farben::TON, [0.0, 0.0], [1.2, 0.8], [0.0, oben]);
            fern = q.fertig();
            (weg, wechsel) = (0.005, 0.03);
        }
        D::Baustahl => {
            // (mats on battens, on them a bundle of rods)
            for k in [-1.9f32, 0.0, 1.9] {
                w.b.kasten(BALKEN, Muster::Meter(farben::HOLZ_GRAU), [0.0, 0.0, k], U, Z, [1.15, 0.06], [0.0, 0.11], false);
            }
            for l in 0..5 {
                let (y, d) = (0.125 + 0.022 * l as f32, 0.05 * (z(l) - 0.5));
                for i in 0..13 {
                    w.b.rohr(GLATT, farben::ROST, [-1.08 + 0.18 * i as f32 + d, y, -2.45], [-1.08 + 0.18 * i as f32 + d, y, 2.45], [0.0055, 0.0055], 3);
                }
                if l == 4 {
                    for i in 0..25 {
                        w.b.rohr(GLATT, farben::ROST, [-1.1 + d, y + 0.010, -2.4 + 0.2 * i as f32], [1.1 + d, y + 0.010, -2.4 + 0.2 * i as f32], [0.0055, 0.0055], 3);
                    }
                }
            }
            for i in 0..14 {
                let (x, y) = (0.45 + 0.15 * (z(100 + i) - 0.5), 0.27 + 0.10 * z(120 + i));
                w.b.rohr(GLATT, farben::ROST, [x, y, -2.5 + 0.2 * z(140 + i)], [x + 0.05 * (z(160 + i) - 0.5), y, 2.4 + 0.2 * z(180 + i)], [0.010, 0.010], 4);
            }
            for k in [-1.5f32, 0.2, 1.7] {
                w.b.rohr(GLATT, farben::STAHL_DUNKEL, [0.35, 0.25, k], [0.58, 0.40, k], [0.012, 0.012], 4);
            }
            weg = 0.008;
        }
        D::Schalholz => {
            for k in [-1.4f32, 1.4] {
                w.b.kasten(BALKEN, Muster::Meter(farben::HOLZ_GRAU), [0.0, 0.0, k], U, Z, [0.70, 0.06], [0.0, 0.11], false);
            }
            if v == 0 {
                // (planks in layers, battens between them, no end flush with the next)
                for l in 0..5 {
                    let y = 0.11 + 0.075 * l as f32;
                    for i in 0..if l == 4 { 3 } else { 5 } {
                        let d = 0.16 * (z(10 * l + i) - 0.5);
                        w.b.kasten(BRETT, Muster::Meter(if z(60 + 10 * l + i) < 0.35 { farben::HOLZ_GRAU } else { farben::HOLZ_HELL }), [-0.52 + 0.26 * i as f32, 0.0, d], U, Z, [0.12, 2.0], [y, y + 0.045], true);
                    }
                    if l < 4 {
                        for k in [-1.4f32, 1.4] {
                            w.b.kasten(BRETT, Muster::Meter(farben::HOLZ_GRAU), [0.0, 0.0, k], U, Z, [0.64, 0.025], [y + 0.045, y + 0.075], false);
                        }
                    }
                }
            } else {
                // (yellow panels, beams with flanges on them)
                for l in 0..7 {
                    let y = 0.11 + 0.030 * l as f32;
                    w.b.kasten(BRETT, Muster::Meter(farben::GELB), [0.02 * (z(l) - 0.5), 0.0, 0.05 * (z(l + 9) - 0.5)], U, Z, [0.62, 1.9], [y, y + 0.027], true);
                }
                for i in 0..5 {
                    let (x, y, d) = (-0.40 + 0.20 * i as f32, 0.32, 0.2 * (z(30 + i) - 0.5));
                    for (b, h) in [(0.04f32, [0.0f32, 0.04f32]), (0.014, [0.04, 0.16]), (0.04, [0.16, 0.20])] {
                        w.b.kasten(BALKEN, Muster::Meter(farben::GELB), [x, y, d], U, Z, [b, 1.95], h, true);
                    }
                }
            }
            weg = 0.005;
        }
        D::Sandhaufen => {
            let k = [(PUTZ, Muster::Meter(farben::SAND_SACK)), (KIESDACH, Muster::Meter(farben::KIES))][v];
            ruine::haufen(&mut w.b, [0.0; 3], U, [1.7, 1.5], 1.05, k, 0x51 + v as u32, true);
            // (a shovel stuck in it; round it what slid off)
            w.b.rohr(GLATT, farben::HOLZ, [0.5, 0.62, 0.35], [0.82, 1.75, 0.55], [0.019, 0.019], 6);
            w.stab(farben::HOLZ, [0.75, 1.76, 0.50], [0.90, 1.76, 0.60], 0.04);
            weg = 0.005;
        }
        D::Erdhaufen => {
            ruine::haufen(&mut w.b, [0.0; 3], U, [2.9, 2.2], 1.45, (TRUEMMER, Muster::Meter(farben::ERDREICH)), 0x77, true);
            ruine::haufen(&mut w.b, [1.9, 0.0, 0.5], U, [1.9, 1.6], 0.85, (TRUEMMER, Muster::Meter(farben::ERDREICH)), 0x79, true);
            weg = 0.005;
        }
        D::Bauschild => {
            for x in [-1.05f32, 1.05] {
                w.b.kasten(BALKEN, Muster::Meter(farben::HOLZ), [x, 0.0, -0.05], U, Z, [0.05, 0.05], [-0.3, 2.75], true);
                w.stab(farben::HOLZ, [x, 1.3, -0.08], [x, 0.0, -0.95], 0.07);
            }
            w.kiste(farben::WEISS, [0.0, 0.02], [2.4, 0.04], [0.95, 2.65]);
            // ---- a house as an architect draws it, lines as if of writing: nothing to read
            let mut feld = |f: Fach, x: [f32; 2], y: [f32; 2]| w.flaeche(GLATT, f, &[[x[0], y[0], 0.043], [x[1], y[0], 0.043], [x[1], y[1], 0.043], [x[0], y[1], 0.043]], [0.0, 0.0, 1.0]);
            feld(farben::STAHL_HELL, [-1.12, -0.02], [1.55, 2.55]);
            feld(farben::GRUEN, [-1.12, -0.02], [1.55, 1.68]);
            feld(farben::BLAU, [0.10, 1.12], [2.30, 2.55]);
            for (i, l) in [0.86f32, 0.60, 0.74, 0.42, 0.80, 0.55].into_iter().enumerate() {
                feld(farben::GRAU, [0.10, 0.10 + l], [2.10 - 0.17 * i as f32, 2.17 - 0.17 * i as f32]);
            }
            for i in 0..4 {
                feld([farben::ROT, farben::GELB, farben::BLAU, farben::GRUEN][i], [-1.12, -0.92], [1.36 - 0.11 * i as f32, 1.43 - 0.11 * i as f32]);
                feld(farben::GRAU, [-0.82, -0.10 - 0.2 * z(i as u32)], [1.37 - 0.11 * i as f32, 1.42 - 0.11 * i as f32]);
            }
            let p = |x: f32, y: f32| [x, y, 0.046];
            w.flaeche(GLATT, farben::WEISS, &[p(-0.92, 1.66), p(-0.24, 1.66), p(-0.24, 2.06), p(-0.92, 2.06)], [0.0, 0.0, 1.0]);
            w.flaeche(GLATT, farben::MARKISE, &[p(-1.0, 2.06), p(-0.16, 2.06), p(-0.58, 2.42)], [0.0, 0.0, 1.0]);
            for x in [-0.80f32, -0.48] {
                w.flaeche(GLATT, farben::GLAS, &[[x, 1.80, 0.049], [x + 0.14, 1.80, 0.049], [x + 0.14, 1.97, 0.049], [x, 1.97, 0.049]], [0.0, 0.0, 1.0]);
            }
            weg = 0.006;
        }
        _ => {}
    }
    Some(Modell { nah: w.fertig(), fern, weg, wechsel })
}
