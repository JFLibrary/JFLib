// bild_land/haeuser/sonder -- buildings that are no box with a roof: cooling towers, chimneys, gasholders, winding towers, cranes, masts, mills,
// wind turbines, glasshouses, platform roofs, stands, car parks

use landstrich::math::{cos, sin};
use landstrich::typen::{merkmal, Dachform, Fassade, Hausart};

use super::farben::{self, Fach};
use super::form::{einheit, minus, mitte, plus, Bauplatz, Muster, Rahmen, V};
use super::bogen::{self, Kleid};
use super::stoffe::{BALKEN, BETON, BRETT, FALZ, GLASDACH, GLATT, PLATTENBLECH, SCHALUNG, SCHINDEL, WELLE, WERKSTEIN, ZIEGEL};
use super::wand::Fluegel;
use super::Stufe;

/// `nr`: which wing of its house it is.  -> it is drawn
pub fn sonder(f: &Fluegel, bp: &mut Bauplatz, nr: usize) -> bool {
    let t = f.t;
    let (y0, h) = (f.null + t.ab, t.geschosse as f32 * f.hoch);
    let r = f.r.a.min(f.r.b);
    let o = |y: f32| f.r.p(0.0, y, 0.0);
    let (fern, nah) = (f.stufe == Stufe::Fern, f.stufe == Stufe::Nah);
    let n = match f.stufe { Stufe::Nah => 28, Stufe::Mittel | Stufe::Weit => 18, Stufe::Fern => 10 };
    // (what has a pattern near by and in the middle distance; from afar its colour)
    let muster = nah || f.stufe == Stufe::Mittel && !f.knapp;
    let k = |s, c: Fach| -> Kleid { if muster { (s, Muster::Meter(c)) } else { (GLATT, Muster::Farbe(c)) } };
    match f.haus.art {
        // (the roof over the pumps stands on posts, the pumps between them)
        Hausart::Tankstelle if t.ab > 0.5 => {
            let y = f.null + t.ab;
            for i in 0..3 {
                let x = (i as f32 - 1.0) * 0.66 * f.r.a;
                for z in [-0.45f32, 0.45] {
                    bp.rohr(GLATT, farben::STAHL_HELL, f.r.p(x, f.tief, z * f.r.b), f.r.p(x, y + 0.1, z * f.r.b), [0.14, 0.14], if nah { 8 } else { 4 });
                }
                if !fern {
                    let q = f.r.p(x, 0.0, 0.0);
                    bp.kasten(GLATT, Muster::Farbe(farben::BETON), q, f.r.u, f.r.v, [0.55, 0.62 * f.r.b], [f.tief, f.null + 0.02], false);
                    for z in [-0.22f32, 0.22] {
                        bp.kasten(GLATT, Muster::Farbe(farben::WEISS), f.r.p(x, 0.0, z * f.r.b), f.r.u, f.r.v, [0.28, 0.42], [f.null, f.null + 1.75], false);
                        bp.kasten(GLATT, Muster::Farbe(farben::ROT), f.r.p(x, 0.0, z * f.r.b), f.r.u, f.r.v, [0.29, 0.43], [f.null + 1.35, f.null + 1.6], false);
                    }
                }
            }
            let blech = k(PLATTENBLECH, farben::WEISS);
            bp.kasten(blech.0, blech.1, f.r.p(0.0, y, 0.0), f.r.u, f.r.v, [f.r.a, f.r.b], [0.0, 0.9], true);
            if nah {
                // (lamps in its ceiling, gravel in its tray)
                for i in 0..6 {
                    for z in [-0.5f32, 0.0, 0.5] {
                        bp.kasten(GLATT, Muster::Farbe(farben::LICHT), f.r.p((i as f32 - 2.5) / 3.0 * 0.86 * f.r.a, y, z * f.r.b), f.r.u, f.r.v, [0.55, 0.30], [-0.03, 0.02], true);
                    }
                }
            }
            // (gravel in its tray: from every height)
            let (r, kies, rand) = (f.r, k(super::stoffe::KIESDACH, farben::KIES), if fern { 0.0 } else { 0.4 });
            let auf = y + if nah { 0.905 } else { 0.95 };
            bp.wand(kies.0, kies.1, &[r.p(rand - r.a, auf, rand - r.b), r.p(r.a - rand, auf, rand - r.b), r.p(r.a - rand, auf, r.b - rand), r.p(rand - r.a, auf, r.b - rand)], [0.0, 1.0, 0.0], &[[0.0, 0.0], [2.0 * r.a, 0.0], [2.0 * r.a, 2.0 * r.b], [0.0, 2.0 * r.b]]);
            // (its band: sheets of 1,5 m with a joint between them, a white line over it, an edge the rain runs from)
            let bunt = [farben::ROT, farben::BLAU, farben::GELB, farben::GRUEN][(f.haus.wurf >> 4) as usize & 3];
            let band = k(PLATTENBLECH, bunt);
            bp.kasten(band.0, band.1, f.r.p(0.0, y, 0.0), f.r.u, f.r.v, [f.r.a + 0.03, f.r.b + 0.03], [0.24, 0.64], false);
            if nah {
                bp.kasten(GLATT, Muster::Farbe(farben::ZINK), f.r.p(0.0, y, 0.0), f.r.u, f.r.v, [f.r.a + 0.06, f.r.b + 0.06], [0.86, 0.94], true);
                bp.kasten(GLATT, Muster::Farbe(farben::STAHL_DUNKEL), f.r.p(0.0, y, 0.0), f.r.u, f.r.v, [f.r.a + 0.035, f.r.b + 0.035], [-0.02, 0.05], false);
                bp.kasten(GLATT, Muster::Farbe(bunt), f.r.p(0.0, y, 0.0), f.r.u, f.r.v, [f.r.a + 0.032, f.r.b + 0.032], [0.70, 0.745], false);
                for n in 0..4 {
                    let s = f.r.seite(n);
                    let zahl = ((2.0 * s.a / 1.5) as usize).max(2);
                    let je = 2.0 * s.a / zahl as f32;
                    for i in 0..zahl {
                        let x = -s.a + je * i as f32;
                        if i > 0 {
                            bp.wand(GLATT, Muster::Farbe(farben::STAHL_DUNKEL), &[s.p(x - 0.008, y + 0.05, 0.034), s.p(x + 0.008, y + 0.05, 0.034), s.p(x + 0.008, y + 0.86, 0.034), s.p(x - 0.008, y + 0.86, 0.034)], s.d(0.0, 0.0, 1.0), &[[0.0; 2]; 4]);
                        }
                        super::zierde::laeufer(bp, &s, [x + 0.02, x + je - 0.02], [y + 0.06, y + 0.85], 0.038, f.wurf ^ (n * 64 + i) as u32);
                    }
                }
            }
            true
        }
        Hausart::Kuehlturm => {
            // ---- a waist at four fifths, a skirt of slanting posts below; rings of the formwork, ribs against the wind
            let holz = t.fassade == Fassade::Holz;
            let farbe = if holz { farben::HOLZ_GRAU } else { farben::BETON };
            let kleid = k(if holz { BRETT } else { SCHALUNG }, farbe);
            let teile = if nah { 14 } else if fern { 5 } else { 8 };
            let form = |q: f32| -> [f32; 2] { let w = (q - 0.78) / 0.78; [r * (0.60 + 0.40 * w * w), y0 + h * (0.07 + 0.93 * q)] };
            let p: alloc::vec::Vec<[f32; 2]> = (0..=teile).map(|i| form(i as f32 / teile as f32)).collect();
            let n = if nah { 44 } else if fern { 12 } else { 24 };
            bp.drehen(kleid.0, kleid.1, o(0.0), &p, n);
            // (its throat from inside, dark and wet below)
            let i: alloc::vec::Vec<[f32; 2]> = [1.0f32, 0.86, 0.72, 0.55].iter().map(|q| { let p = form(*q); [p[0] - 0.4, p[1]] }).chain([[0.0, form(0.5)[1]]]).collect();
            bp.drehen(GLATT, Muster::Farbe(farben::BETON_DUNKEL), o(0.0), &i, n);
            bp.dreh(GLATT, farben::BETON_DUNKEL, o(0.0), &[[r * 0.90, f.tief], [r * 0.90, y0 + 0.08 * h]], n);
            if fern {
                return true;
            }
            let c = o(0.0);
            let um = |w: f32, a: f32, y: f32| [c[0] + a * cos(w), y, c[2] + a * sin(w)];
            let posten = 40;
            for i in 0..posten {
                let je = core::f32::consts::TAU / posten as f32;
                let (a, b) = (i as f32 * je, (i as f32 + if i & 1 == 0 { 0.9 } else { -0.9 }) * je);
                bp.stab(if nah { BETON } else { GLATT }, farbe, um(a, r * 1.06, f.tief), um(b, p[0][0] - 0.10, p[0][1] - 0.36), 0.56);
            }
            // (a ring beam at its foot that takes the posts' heads, a lip at its rim, a walk with a rail up there, the basin round its foot)
            bp.drehen(GLATT, Muster::Farbe(farbe), o(0.0), &[[p[0][0] - 0.80, p[0][1] + 0.4], [p[0][0] - 0.80, p[0][1] - 0.85], [p[0][0] + 0.62, p[0][1] - 0.85], [p[0][0] + 0.62, p[0][1] + 1.0], [p[0][0] - 0.06, p[0][1] + 1.7]], n);
            let rand = form(1.0);
            bp.dreh(GLATT, farbe, o(0.0), &[[rand[0], rand[1] - 0.9], [rand[0] + 0.9, rand[1] - 0.5], [rand[0] + 0.9, rand[1]], [rand[0] - 0.4, rand[1]]], n);
            let becken = r * 1.10;
            bp.drehen(kleid.0, kleid.1, o(0.0), &[[becken, f.tief], [becken, f.null + 0.9], [becken - 0.35, f.null + 0.9], [becken - 0.35, f.null + 0.2]], n);
            if nah {
                bp.dreh(GLATT, farben::STAHL_HELL, o(0.0), &[[rand[0] + 0.84, rand[1] + 1.05], [rand[0] + 0.86, rand[1] + 1.12]], n);
                for i in 0..n {
                    let w = i as f32 * core::f32::consts::TAU / n as f32;
                    bp.stab(GLATT, farben::STAHL_HELL, um(w, rand[0] + 0.85, rand[1]), um(w, rand[0] + 0.85, rand[1] + 1.1), 0.05);
                    // (a rib to each second field)
                    for e in p.windows(2) {
                        bp.stab(GLATT, farbe, um(w, e[0][0] + 0.02, e[0][1]), um(w, e[1][0] + 0.02, e[1][1]), 0.14);
                    }
                }
                // (the ladder in its cage, straight up its side)
                let w0 = 0.7f32;
                for e in p.windows(2) {
                    for d in [-0.24f32, 0.24] {
                        bp.stab(GLATT, farben::STAHL, um(w0 + d / e[0][0], e[0][0] + 0.30, e[0][1]), um(w0 + d / e[1][0], e[1][0] + 0.30, e[1][1]), 0.06);
                    }
                    bp.stab(GLATT, farben::STAHL_DUNKEL, um(w0, e[0][0] + 0.95, e[0][1]), um(w0, e[1][0] + 0.95, e[1][1]), 0.05);
                }
            }
            true
        }
        Hausart::Schlot => {
            let stein = t.fassade == Fassade::Backstein;
            let farbe = if stein { farben::KAMIN } else { farben::BETON };
            let kleid = k(if stein { ZIEGEL } else { SCHALUNG }, farbe);
            let oben = if h > 90.0 { 0.72 } else { 0.66 };
            let n = if nah { 26 } else if fern { 6 } else { 12 };
            let an = |q: f32| r * (1.0 - (1.0 - oben) * q);
            // ---- a base with a plinth and a cornice, square under a brick one
            let fuss = if h > 24.0 { (0.11 * h).min(7.0) } else { 0.0 };
            if fuss > 0.0 && !fern {
                let a = 1.12 * r;
                if stein {
                    bp.kasten(kleid.0, kleid.1, o(0.0), f.r.u, f.r.v, [a, a], [f.tief, y0 + fuss], true);
                    for (m, u, v) in [(0.14f32, f.tief, y0 + 0.8), (0.10, y0 + fuss - 0.75, y0 + fuss - 0.5), (0.22, y0 + fuss - 0.5, y0 + fuss - 0.15), (0.12, y0 + fuss - 0.15, y0 + fuss + 0.05)] {
                        bp.kasten(if nah && m == 0.14 { WERKSTEIN } else { kleid.0 }, if m == 0.14 { if nah { Muster::Meter(farben::STEIN) } else { Muster::Farbe(farben::STEIN) } } else { kleid.1 }, o(0.0), f.r.u, f.r.v, [a + m, a + m], [u, v], true);
                    }
                } else {
                    bp.drehen(kleid.0, kleid.1, o(0.0), &[[a, f.tief], [a, y0 + fuss - 0.3], [r, y0 + fuss]], n);
                }
                // (the door to its flue)
                let s = f.r.seite(0);
                let v = a - f.r.b + 0.03;
                bp.wand(GLATT, Muster::Farbe(farben::STAHL_DUNKEL), &[s.p(-0.5, f.null, v), s.p(0.5, f.null, v), s.p(0.5, f.null + 1.7, v), s.p(-0.5, f.null + 1.7, v)], s.d(0.0, 0.0, 1.0), &[[0.0; 2]; 4]);
            }
            let teil = |a: f32, b: f32, c: Kleid, bp: &mut Bauplatz| bp.drehen(c.0, c.1, o(0.0), &[[an(a), y0 + h * a], [an(b), y0 + h * b]], n);
            bp.drehen(kleid.0, kleid.1, o(0.0), &[[r, f.tief], [r, y0]], n);
            if h > 50.0 && !stein {
                // (red and white for those that fly)
                teil(0.0, 0.62, kleid, bp);
                for i in 0..4 {
                    teil(0.62 + 0.095 * i as f32, 0.715 + 0.095 * i as f32, k(SCHALUNG, if i & 1 == 0 { farben::ROT } else { farben::WEISS }), bp);
                }
            } else {
                teil(0.0, 1.0, kleid, bp);
                // (its head: courses that stand out more and more, a ring of stone on them)
                let a = r * oben;
                bp.drehen(kleid.0, kleid.1, o(y0 + h), &[[a, -2.3], [a + 0.12, -2.2], [a + 0.12, -1.7], [a + 0.24, -1.6], [a + 0.24, -1.1], [a + 0.40, -0.9], [a + 0.40, -0.3]], n);
                bp.dreh(GLATT, farben::STEIN, o(y0 + h), &[[a + 0.40, -0.3], [a + 0.48, -0.25], [a + 0.48, 0.0], [a - 0.2, 0.05]], n);
            }
            bp.dreh(GLATT, farben::RUSS, o(0.0), &[[r * oben, y0 + h], [r * oben - 0.45, y0 + h], [r * oben - 0.5, y0 + h - 3.0], [0.0, y0 + h - 3.0]], n.min(20));
            if !fern {
                let q = f.r.d(0.0, 0.0, 1.0);
                let quer = f.r.d(1.0, 0.0, 0.0);
                let a = |y: f32, k: f32, s: f32| plus(o(y0 + h * y), [q[0] * (an(y) + k) + quer[0] * s, 0.0, q[2] * (an(y) + k) + quer[2] * s]);
                // (soot down from its mouth, bands of iron, a ladder with its hoops)
                if stein && !f.knapp {
                    let zahl = (h / 4.5) as usize;
                    for i in 2..zahl {
                        let y = i as f32 / zahl as f32;
                        bp.dreh(GLATT, farben::STAHL_DUNKEL, o(y0 + h * y), &[[an(y) + 0.025, -0.05], [an(y) + 0.025, 0.05]], n);
                    }
                }
                let v = if fuss > 0.0 { fuss / h } else { 0.03 };
                if nah {
                    for s in [-0.21f32, 0.21] {
                        bp.stab(GLATT, farben::STAHL_DUNKEL, a(v, 0.22, s), a(1.0, 0.45, s), 0.05);
                    }
                    let zahl = (h * (1.0 - v) / 0.6) as usize;
                    for i in 0..zahl {
                        let y = v + (1.0 - v) * i as f32 / zahl as f32;
                        bp.stab(GLATT, farben::STAHL_DUNKEL, a(y, 0.22 + 0.23 * (y - v) / (1.0 - v), -0.21), a(y, 0.22 + 0.23 * (y - v) / (1.0 - v), 0.21), 0.035);
                    }
                } else {
                    bp.stab(GLATT, farben::STAHL_DUNKEL, a(v, 0.2, 0.0), a(1.0, 0.4, 0.0), 0.22);
                }
                if h > 60.0 {
                    for y in [0.62, 0.90] {
                        let q = an(y);
                        bp.dreh(GLATT, farben::STAHL, o(y0 + h * y), &[[q, 0.0], [q + 1.1, 0.0], [q + 1.1, 0.12], [q, 0.12]], 16);
                        if nah {
                            for z in [0.55f32, 1.05] {
                                bp.dreh(GLATT, farben::STAHL_DUNKEL, o(y0 + h * y), &[[q + 1.06, z], [q + 1.08, z + 0.06]], 16);
                            }
                            for i in 0..16 {
                                let w = i as f32 * core::f32::consts::TAU / 16.0;
                                let c = o(y0 + h * y);
                                bp.stab(GLATT, farben::STAHL_DUNKEL, [c[0] + (q + 1.07) * cos(w), c[1], c[2] + (q + 1.07) * sin(w)], [c[0] + (q + 1.07) * cos(w), c[1] + 1.1, c[2] + (q + 1.07) * sin(w)], 0.05);
                            }
                        }
                    }
                }
            }
            true
        }
        Hausart::Gasometer => {
            let farbe = [farben::STAHL, farben::KUPFER, farben::STAHL_HELL][(f.haus.wurf % 3) as usize];
            let voll = 0.45 + 0.5 * super::form::wuerfel(f.haus.wurf, 3);
            let hh = h * voll;
            let blech = k(PLATTENBLECH, farbe);
            bp.drehen(blech.0, blech.1, o(0.0), &[[r * 0.94, f.tief], [r * 0.94, y0 + 0.5 * hh]], n);
            bp.drehen(blech.0, blech.1, o(0.0), &[[r * 0.94, y0 + 0.5 * hh], [r * 0.92, y0 + 0.5 * hh], [r * 0.92, y0 + hh], [r * 0.60, y0 + hh + 0.10 * r], [0.0, y0 + hh + 0.15 * r]], n);
            if !fern {
                // (the cups that seal it, a rail on its top)
                for (a, y) in [(0.94f32, 0.5 * hh), (0.92, hh)] {
                    bp.dreh(GLATT, farben::STAHL_DUNKEL, o(y0 + y), &[[a * r, -0.45], [a * r + 0.22, -0.40], [a * r + 0.22, 0.05], [a * r - 0.1, 0.10]], n);
                }
            }
            let pfosten = if fern { 10 } else { 20 };
            let e = |i: usize, y: f32| { let w = i as f32 * core::f32::consts::TAU / pfosten as f32; let c = o(0.0); [c[0] + r * cos(w), y, c[2] + r * sin(w)] };
            for i in 0..pfosten {
                bp.stab(GLATT, farben::STAHL_DUNKEL, e(i, f.tief), e(i, y0 + h), 0.45);
                for k in 1..=if fern { 1 } else { 4 } {
                    let y = y0 + h * k as f32 / if fern { 1.0 } else { 4.0 };
                    bp.stab(GLATT, farben::STAHL_DUNKEL, e(i, y), e(i + 1, y), 0.3);
                    if nah {
                        bp.stab(GLATT, farben::STAHL_DUNKEL, e(i, y), e(i + 1, y - h / 4.0), 0.10);
                    }
                }
            }
            true
        }
        Hausart::Foerderturm => {
            // ---- a trestle of steel: four legs and two that lean, wheels on top
            let (a, b) = (0.30 * f.r.a, 0.55 * f.r.b);
            let farbe = if f.haus.wurf & 1 == 0 { farben::ROST } else { farben::STAHL };
            let oben = y0 + h * 0.86;
            let bein = |x: f32, z: f32, y: f32| { let q = 1.0 - 0.35 * (y - y0) / h; f.r.p(x * a * q * 2.0, y, z * b * q) };
            for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                bp.stab(GLATT, farbe, bein(x, z, f.tief), bein(x, z, oben), 0.7);
            }
            for x in [-1.0f32, 1.0] {
                bp.stab(GLATT, farbe, f.r.p(x * 2.4 * a, f.tief, h * 0.5), f.r.p(x * 1.2 * a, oben - 2.0, b * 0.6), 0.8);
            }
            let stufen = if fern { 0 } else { 6 };
            for k in 0..stufen {
                let (u, v) = (y0 + (oben - y0) * k as f32 / stufen as f32, y0 + (oben - y0) * (k + 1) as f32 / stufen as f32);
                for ((x, z), (p, q)) in [((-1.0f32, -1.0f32), (1.0f32, -1.0f32)), ((1.0, -1.0), (1.0, 1.0)), ((1.0, 1.0), (-1.0, 1.0)), ((-1.0, 1.0), (-1.0, -1.0))] {
                    bp.stab(GLATT, farbe, bein(x, z, v), bein(p, q, v), 0.35);
                    bp.stab(GLATT, farbe, if k & 1 == 0 { bein(x, z, u) } else { bein(p, q, u) }, if k & 1 == 0 { bein(p, q, v) } else { bein(x, z, v) }, 0.28);
                }
            }
            bp.kasten(GLATT, Muster::Farbe(farbe), f.r.p(0.0, oben, 0.0), f.r.u, f.r.v, [1.8 * a, 0.8 * b], [0.0, 0.7], true);
            // (the wheels, one behind the other)
            for x in [-0.45f32, 0.45] {
                rad(bp, farben::STAHL_DUNKEL, f.r.p(x * 2.2 * a, oben + 3.2, 0.0), f.r.u, 3.0, if fern { 8 } else { 18 }, !fern);
            }
            bp.kasten(GLATT, Muster::Farbe(farben::STAHL), f.r.p(0.0, oben + 6.4, 0.0), f.r.u, f.r.v, [2.0 * a, 1.1 * b], [0.0, 0.4], true);
            for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                bp.stab(GLATT, farbe, f.r.p(x * 1.7 * a, oben, z * 0.8 * b), f.r.p(x * 1.7 * a, oben + 6.4, z * 0.8 * b), 0.3);
            }
            bp.kasten(if nah { WELLE } else { GLATT }, if nah { Muster::Meter(f.fach()) } else { Muster::Farbe(f.fach()) }, f.r.p(0.0, 0.0, 0.0), f.r.u, f.r.v, [f.r.a, f.r.b], [f.tief, y0 + 7.0], false);
            // ---- the shaft's hall: a foot of concrete, its doors and louvres, panes under the edge of its roof
            if !fern && !f.knapp {
                for n in 0..4 {
                    let s = f.r.seite(n);
                    bogen::lisene(bp, &s, f.null, [-s.a, s.a], [f.tief - f.null, 0.55], 0.10, k(SCHALUNG, farben::BETON), true);
                    f.technik(bp, &s, n, [y0 + 0.55, y0 + 7.0]);
                    f.leiste(bp, &s, [-s.a - 0.12, s.a + 0.12], [y0 + 6.80, y0 + 7.12], 0.12, farben::STAHL);
                }
            }
            true
        }
        Hausart::Kran => {
            if nr > 0 {
                return true;
            }
            // ---- a portal on rails, a cabin that turns, its jib over the water
            let farbe = [farben::GELB, farben::BLAU, farben::STAHL, farben::ROT][(f.haus.wurf >> 4) as usize & 3];
            let ph = 9.0;
            for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                bp.stab(GLATT, farbe, f.r.p(x * 3.2, f.tief, z * 3.2), f.r.p(x * 1.9, y0 + ph, z * 1.9), 0.6);
            }
            bp.kasten(GLATT, Muster::Farbe(farbe), f.r.p(0.0, y0 + ph, 0.0), f.r.u, f.r.v, [2.4, 2.4], [0.0, 0.9], true);
            let d = (super::form::wuerfel(f.haus.wurf, 5) - 0.5) * 1.6;
            let (s, c) = (sin(d), cos(d));
            let hin = einheit(f.r.d(s, 0.0, c));
            let quer = (hin[2], -hin[0]);
            let m = |v: f32, y: f32, q: f32| { let p = o(y0 + ph + y); [p[0] + hin[0] * v + quer.0 * q, p[1], p[2] + hin[2] * v + quer.1 * q] };
            bp.kasten(GLATT, Muster::Farbe(if nah { farben::STAHL_HELL } else { farben::STAHL_HELL }), m(-1.6, 0.9, 0.0), quer, (hin[0], hin[2]), [1.6, 3.0], [0.0, 3.2], true);
            bp.kasten(GLATT, Muster::Farbe(farben::GLAS), m(1.5, 1.0, 1.0), quer, (hin[0], hin[2]), [0.65, 0.7], [0.0, 2.0], true);
            let spitze = m(21.0, 14.0, 0.0);
            for q in [-0.8f32, 0.8] {
                bp.stab(GLATT, farbe, m(1.0, 2.5, q), spitze, 0.32);
                bp.stab(GLATT, farbe, m(-0.5, 4.0, q), m(-1.0, 12.0, 0.0), 0.30);
            }
            bp.stab(GLATT, farben::STAHL_DUNKEL, m(-1.0, 12.0, 0.0), spitze, 0.12);
            bp.stab(GLATT, farben::STAHL_DUNKEL, m(-1.0, 12.0, 0.0), m(-5.0, 3.5, 0.0), 0.12);
            if !fern {
                for i in 1..9 {
                    let k = i as f32 / 9.0;
                    let (a, b) = (mitte(m(1.0, 2.5, -0.8), spitze, k), mitte(m(1.0, 2.5, 0.8), spitze, k));
                    bp.stab(GLATT, farbe, a, b, 0.12);
                    bp.stab(GLATT, farbe, a, mitte(m(1.0, 2.5, 0.8), spitze, k + 1.0 / 9.0), 0.10);
                }
            }
            bp.stab(GLATT, farben::STAHL_DUNKEL, spitze, [spitze[0], y0 + 6.0, spitze[2]], 0.07);
            bp.kasten(GLATT, Muster::Farbe(farben::STAHL_DUNKEL), [spitze[0], y0 + 5.2, spitze[2]], f.r.u, f.r.v, [0.3, 0.3], [0.0, 0.8], true);
            true
        }
        Hausart::Windrad => {
            if nr > 0 {
                return true;
            }
            bp.dreh(GLATT, farben::WEISS, o(0.0), &[[r, f.tief], [0.86 * r, y0 + 0.4 * h], [0.55 * r, y0 + h]], n.min(16));
            // (the house on it, three blades)
            let v = f.r.v;
            bp.kasten(GLATT, Muster::Farbe(farben::WEISS), f.r.p(0.0, y0 + h, -1.2), f.r.u, v, [1.8, 5.2], [0.0, 3.7], true);
            let nabe = f.r.p(0.0, y0 + h + 1.9, 5.0);
            bp.rohr(GLATT, farben::WEISS, f.r.p(0.0, y0 + h + 1.9, 3.8), nabe, [1.5, 1.0], 10);
            let lang = 0.56 * h;
            for i in 0..3 {
                let w = 0.5 + f.haus.wurf as f32 * 1e-8 + i as f32 * core::f32::consts::TAU / 3.0;
                let d = f.r.d(cos(w), 0.0, 0.0);
                let d = [d[0], sin(w), d[2]];
                let q = f.r.d(-sin(w), 0.0, 0.0);
                let q = [q[0], cos(w), q[2]];
                let p = |s: f32, k: f32, b: f32| [nabe[0] + d[0] * s + q[0] * k + f.r.v.0 * b, nabe[1] + d[1] * s + q[1] * k, nabe[2] + d[2] * s + q[2] * k + f.r.v.1 * b];
                let m = Muster::Farbe(farben::WEISS);
                let nn = f.r.d(0.0, 0.0, 1.0);
                for (s0, s1, b0, b1) in [(0.8f32, 0.14 * lang, 0.7f32, 2.0f32), (0.14 * lang, 0.86 * lang, 2.0, 0.75), (0.86 * lang, lang, 0.75, 0.12)] {
                    for z in [1.0f32, -1.0] {
                        bp.wand(GLATT, m, &[p(s0, -0.35 * b0, 0.12 * z), p(s1, -0.35 * b1, 0.06 * z), p(s1, 0.65 * b1, 0.06 * z), p(s0, 0.65 * b0, 0.12 * z)], [nn[0] * z, 0.0, nn[2] * z], &[[0.0; 2]; 4]);
                    }
                }
            }
            true
        }
        Hausart::Windmuehle => {
            let farbe = f.stoff();
            let nn = if fern { 8 } else if nah { 24 } else { 12 };
            bp.drehen(farbe.0, farbe.1, o(0.0), &[[r, f.tief], [0.66 * r, y0 + h]], nn);
            let kappe = k(SCHINDEL, farben::HOLZ_GRAU);
            bp.drehen(kappe.0, kappe.1, o(y0 + h), &[[0.74 * r, -0.12], [0.72 * r, 0.8], [0.60 * r, 1.7], [0.36 * r, 2.5], [0.0, 2.9]], nn);
            if !fern && !f.knapp {
                // ---- its door, windows up its stair, a white band under the cap
                let an = |y: f32| r * (1.0 - 0.34 * y / h);
                let holz: Kleid = if nah { (BRETT, Muster::Meter(farben::TUER_GRUEN)) } else { (GLATT, Muster::Farbe(farben::TUER_GRUEN)) };
                let vor = |i: usize, y: f32| { let w = i as f32 * core::f32::consts::FRAC_PI_4; let v = f.r.d(sin(w), 0.0, cos(w)); let c = o(0.0); let a = an(y) * 0.985; Rahmen { o: [c[0] + v[0] * a, 0.0, c[2] + v[2] * a], u: (v[2], -v[0]), v: (v[0], v[2]), a, b: a } };
                let loch = |bp: &mut Bauplatz, s: &Rahmen, halb: f32, y: [f32; 2], fuell: Kleid| {
                    let o = landstrich::kirchenbau::Oeffnung { x: 0.0, halb, unten: y[0], kaempfer: y[1], form: landstrich::kirchenbau::Form::Flach(0.3) };
                    bogen::fuellung(bp, s, y0, &o, 0.0, 0.07, fuell, nah);
                    if nah {
                        bogen::gewaende(bp, s, y0, &o, &[[0.13, -0.15], [0.13, 0.14], [0.0, 0.14], [0.0, 0.07]], (GLATT, Muster::Farbe(farben::WEISS)), true);
                        bp.stab(GLATT, farben::WEISS, s.p(0.0, y0 + y[0], 0.085), s.p(0.0, y0 + y[1] + 0.1, 0.085), 0.05);
                    }
                };
                loch(bp, &vor(0, 1.2), 0.52, [0.0, 1.95], holz);
                for (i, y) in [(2usize, 1.0f32), (6, 1.0), (1, 0.34 * h + 1.0), (5, 0.34 * h + 1.0), (4, 0.62 * h), (0, 0.70 * h)] {
                    if y + 1.2 < h - 0.5 {
                        loch(bp, &vor(i, y + 0.5), 0.36, [y, y + 0.95], (GLATT, Muster::Farbe(farben::GLAS)));
                    }
                }
                bp.dreh(GLATT, farben::WEISS, o(y0 + h), &[[0.675 * r, -0.62], [0.735 * r, -0.50], [0.735 * r, -0.12]], nn);
                // (the pole that turns the cap, its struts, down to the gallery)
                let fuss = f.r.p(0.0, y0 + 0.34 * h + 0.9, -1.42 * r);
                for x in [-0.9f32, 0.0, 0.9] {
                    bp.stab(GLATT, farben::HOLZ_DUNKEL, f.r.p(x * 0.6 * r, y0 + h + 0.5, -0.45 * r), fuss, if x == 0.0 { 0.20 } else { 0.13 });
                }
            }
            if !fern {
                bp.dreh(GLATT, farben::HOLZ_DUNKEL, o(y0 + 0.34 * h), &[[0.88 * r, 0.0], [1.35 * r, 0.0], [1.35 * r, 0.15], [0.88 * r, 0.15]], nn);
                bp.dreh(GLATT, farben::HOLZ_DUNKEL, o(y0 + 0.34 * h), &[[1.33 * r, 0.95], [1.35 * r, 1.05]], nn);
                if nah {
                    let c = o(0.0);
                    for i in 0..nn {
                        let w = i as f32 * core::f32::consts::TAU / nn as f32;
                        let p = |a: f32, y: f32| [c[0] + a * r * cos(w), y0 + 0.34 * h + y, c[2] + a * r * sin(w)];
                        bp.stab(GLATT, farben::HOLZ_DUNKEL, p(1.33, 0.1), p(1.33, 1.0), 0.07);
                        if i % 2 == 0 {
                            bp.stab(GLATT, farben::HOLZ_DUNKEL, p(0.93, -1.1), p(1.28, 0.0), 0.12);
                        }
                    }
                }
            }
            // ---- four sails: a stock, bars across it, laths along them, cloth over it; two of them reefed to the half
            let nabe = f.r.p(0.0, y0 + h + 1.0, 0.86 * r);
            bp.stab(GLATT, farben::HOLZ_DUNKEL, f.r.p(0.0, y0 + h + 0.9, 0.0), nabe, 0.5);
            let lang = (0.82 * h).min(12.0);
            for i in 0..4 {
                let w = 0.5 + i as f32 * core::f32::consts::FRAC_PI_2;
                // (along the sail, across it, before it; it stands a little aslant to the wind, less so at its tip)
                let p = |s: f32, k: f32, v: f32| {
                    let vor = v + k * (0.26 - 0.16 * s / lang);
                    let q = f.r.d(cos(w) * s - sin(w) * k, 0.0, vor);
                    [nabe[0] + q[0], nabe[1] + sin(w) * s + cos(w) * k, nabe[2] + q[2]]
                };
                bp.stab(if nah { BALKEN } else { GLATT }, farben::HOLZ_DUNKEL, nabe, p(lang, 0.0, 0.0), 0.26);
                let v = f.r.d(0.0, 0.0, 1.0);
                let (von, breit) = (1.5, 1.75);
                let bis = if i & 1 == 0 { lang - 0.1 } else { von + 0.52 * (lang - von) };
                let sprossen = if nah { ((lang - von) / 0.42) as usize } else if fern { 0 } else { 6 };
                let ort = |k: usize| von + (lang - 0.05 - von) * k as f32 / sprossen.max(1) as f32;
                if nah {
                    // ---- the cloth: between two bars it bellies, over each it lies on; a hem along its edge
                    let felder = ((bis - von) / 0.84) as usize;
                    for k in 0..felder {
                        let (s0, s2) = (von + (bis - von) * k as f32 / felder as f32, von + (bis - von) * (k + 1) as f32 / felder as f32);
                        let s1 = 0.5 * (s0 + s2);
                        for (s0, s1, v0, v1) in [(s0, s1, 0.045f32, 0.12f32), (s1, s2, 0.12, 0.045)] {
                            for (k0, k1, b0, b1) in [(0.10f32, 0.92f32, 0.0f32, 0.05f32), (0.92, breit, 0.05, 0.0)] {
                                let e = [p(s0, k0, v0 + b0), p(s1, k0, v1 + b0), p(s1, k1, v1 + b1), p(s0, k1, v0 + b1)];
                                let n = einheit(super::form::kreuz(minus(e[1], e[0]), minus(e[3], e[0])));
                                let z = if super::form::punkt(n, v) < 0.0 { -1.0 } else { 1.0 };
                                for d in [z, -z] {
                                    bp.wand(super::stoffe::PUTZ, Muster::Meter(farben::SEGELTUCH), &e.map(|q| [q[0] + v[0] * 0.004 * d * z, q[1], q[2] + v[2] * 0.004 * d * z]), [n[0] * d, n[1] * d, n[2] * d], &[[s0, k0], [s1, k0], [s1, k1], [s0, k1]]);
                                }
                            }
                        }
                    }
                    if i & 1 == 1 {
                        // (what is reefed hangs in a roll)
                        bp.rohr(super::stoffe::PUTZ, farben::SEGELTUCH, p(bis, 0.05, 0.10), p(bis + 0.1, breit, 0.06), [0.12, 0.09], 6);
                    }
                } else {
                    for z in [1.0f32, -1.0] {
                        bp.wand(GLATT, Muster::Farbe(farben::SEGELTUCH), &[p(von, 0.1, 0.05), p(bis, 0.1, 0.05), p(bis, breit, 0.05), p(von, breit, 0.05)], [v[0] * z, 0.0, v[2] * z], &[[0.0; 2]; 4]);
                    }
                }
                for k in 0..=sprossen {
                    if sprossen > 0 {
                        bp.stab(GLATT, if k & 3 == 0 { farben::HOLZ_DUNKEL } else { farben::HOLZ_GRAU }, p(ort(k), if nah { -0.30 } else { 0.0 }, 0.0), p(ort(k), breit + 0.03, 0.0), if nah { 0.055 } else { 0.09 });
                    }
                }
                for k in if nah { &[-0.28f32, 0.60, 1.18, 1.76][..] } else if fern || f.knapp { &[][..] } else { &[1.76][..] } {
                    bp.stab(GLATT, farben::HOLZ_GRAU, p(von, *k, 0.0), p(lang, *k, 0.0), if nah { 0.05 } else { 0.09 });
                }
            }
            true
        }
        Hausart::Sendemast if !t.hat(merkmal::RUND) => {
            // ---- a mast of lattice, painted red and white
            let teile = ((h / 6.0) as usize).max(2);
            let schmal = if nr == 0 { 0.62 } else { 0.55 };
            for k in 0..teile {
                let (u, v) = (k as f32 / teile as f32, (k + 1) as f32 / teile as f32);
                let farbe = if (k + nr) & 1 == 0 { farben::ROT } else { farben::WEISS };
                let e = |i: usize, q: f32| { let s = r * (1.0 - (1.0 - schmal) * q); let (x, z) = [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)][i & 3]; f.r.p(x * s, if q == 0.0 && nr == 0 { f.tief } else { y0 + h * q }, z * s) };
                for i in 0..4 {
                    bp.stab(GLATT, farbe, e(i, u), e(i, v), 0.22);
                    if !fern {
                        bp.stab(GLATT, farbe, e(i, v), e(i + 1, v), 0.10);
                        bp.stab(GLATT, farbe, e(i, u), e(i + 1, v), 0.09);
                    }
                }
            }
            if nr > 0 {
                bp.stab(GLATT, farben::ROT, o(y0 + h), o(y0 + h + 7.0), 0.18);
                for k in 0..if fern { 0 } else { 3 } {
                    let w = k as f32 * 2.1;
                    let q = f.r.p(cos(w) * r * 1.2, y0 + 0.35 * h * k as f32, sin(w) * r * 1.2);
                    bp.dreh(GLATT, farben::WEISS, q, &[[0.0, -0.8], [0.8, -0.4], [0.8, 0.4], [0.0, 0.8]], 10);
                }
            }
            true
        }
        Hausart::Aussichtsturm if nr == 0 && matches!(t.fassade, Fassade::Holz | Fassade::Blech) => {
            // ---- an open tower: posts that lean, braces, stairs
            let farbe = if t.fassade == Fassade::Holz { farben::HOLZ } else { farben::STAHL };
            let e = |i: usize, y: f32| { let s = r * (1.35 - 0.35 * (y - y0) / h); let (x, z) = [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)][i & 3]; f.r.p(x * s, y, z * s) };
            let etagen = ((h / 3.0) as usize).max(1);
            for i in 0..4 {
                bp.stab(if nah && t.fassade == Fassade::Holz { BALKEN } else { GLATT }, farbe, e(i, f.tief), e(i, y0 + h), 0.34);
            }
            for k in 0..etagen {
                let (u, v) = (y0 + h * k as f32 / etagen as f32, y0 + h * (k + 1) as f32 / etagen as f32);
                for i in 0..4 {
                    bp.stab(GLATT, farbe, e(i, v), e(i + 1, v), 0.20);
                    if !fern && k + 1 < etagen {
                        bp.stab(GLATT, farbe, e(i, u), e(i + 1, v), 0.14);
                    }
                }
                if !fern {
                    // ---- a flight to and fro: two cheeks, treads, a rail; a landing at its end
                    let s = if k & 1 == 0 { 1.0f32 } else { -1.0 };
                    let q = |a: f32, y: f32, b: f32| f.r.p(a * 0.62 * r, y, b);
                    let z = if k & 1 == 0 { -0.48 } else { 0.48 };
                    let holz = if t.fassade == Fassade::Holz { farben::HOLZ } else { farben::STAHL_DUNKEL };
                    if nah {
                        for d in [-0.42f32, 0.42] {
                            bp.stab(GLATT, holz, q(-s, u + 0.02, z + d), q(s, v - 0.02, z + d), 0.09);
                        }
                        let stufen = ((v - u) / 0.24) as usize;
                        for i in 0..stufen {
                            let p = (i as f32 + 0.7) / stufen as f32;
                            bp.kasten(BRETT, Muster::Meter(farben::HOLZ_GRAU), q(s * (2.0 * p - 1.0), u + (v - u) * p, z), f.r.u, f.r.v, [0.13, 0.42], [-0.04, 0.0], true);
                        }
                        let innen = z - 0.44 * z.signum();
                        bp.stab(GLATT, holz, q(-s, u + 1.0, innen), q(s, v + 1.0, innen), 0.06);
                        for i in 0..4 {
                            let p = (i as f32 + 0.3) / 3.6;
                            bp.stab(GLATT, holz, q(s * (2.0 * p - 1.0), u + (v - u) * p, innen), q(s * (2.0 * p - 1.0), u + (v - u) * p + 1.0, innen), 0.05);
                        }
                    } else {
                        let n = f.r.d(-s * 0.6, 0.8, 0.0);
                        for d in [1.0f32, -1.0] {
                            bp.wand(GLATT, Muster::Farbe(farben::HOLZ_GRAU), &[q(-s, u, z - 0.42), q(-s, u, z + 0.42), q(s, v, z + 0.42), q(s, v, z - 0.42)], [n[0] * d, n[1] * d, n[2] * d], &[[0.0; 2]; 4]);
                        }
                    }
                    // (from the frame's edge as far as the flight)
                    let b = 0.5 * (r * 1.2 - 0.62 * r);
                    bp.kasten(if nah { BRETT } else { GLATT }, if nah { Muster::Meter(farben::HOLZ_GRAU) } else { Muster::Farbe(farben::HOLZ_GRAU) }, f.r.p(s * (0.62 * r + b), v, 0.0), f.r.u, f.r.v, [b, 0.95], [-0.10, 0.0], true);
                }
            }
            if t.dach != Dachform::Ohne {
                let m = Muster::Farbe(farben::dach(t.dachfarbe, 1));
                let q = r + 1.4;
                for n in 0..4 {
                    let w = Rahmen { a: q, b: q, ..f.r }.seite(n);
                    bp.wand(GLATT, m, &[w.p(-w.a, y0 + h, 0.0), w.p(w.a, y0 + h, 0.0), w.p(0.0, y0 + h + t.dachhoch, -q)], w.d(0.0, 0.8, 0.6), &[[0.0; 2]; 3]);
                }
            }
            true
        }
        Hausart::Tank | Hausart::Silo | Hausart::Biogas => {
            let biogas = f.haus.art == Hausart::Biogas;
            // (a silo: ribbed sheet, or slabs of concrete with hoops; a tank: plates welded together, white or grey)
            let beton = biogas || f.haus.art == Hausart::Silo && f.haus.wurf & 0x80 != 0 || t.fassade == Fassade::Beton;
            let farbe = if beton { farben::BETON } else { [farben::WEISS, farben::STAHL_HELL, farben::SILBER, farben::ZINK][(f.haus.wurf >> 6) as usize & 3] };
            let kleid = k(if beton { SCHALUNG } else if f.haus.art == Hausart::Silo { WELLE } else { PLATTENBLECH }, farbe);
            let n = if nah { if r > 4.0 { 36 } else { 24 } } else if fern { 8 } else { 16 };
            bp.drehen(kleid.0, kleid.1, o(0.0), &[[r, f.tief], [r, y0 + h]], n);
            let kuppel = t.dach == Dachform::Kuppel;
            let yh = t.dachhoch;
            if biogas {
                // ---- a skin that the gas holds up: straps over it, a seam where it meets the wall
                let p: alloc::vec::Vec<[f32; 2]> = (0..=if fern { 3 } else { 7 }).map(|i| { let q = i as f32 / if fern { 3.0 } else { 7.0 }; let w = q * core::f32::consts::FRAC_PI_2; [(r + 0.08) * cos(w).max(0.0), yh.max(0.3 * r) * sin(w)] }).collect();
                bp.drehen(if nah { FALZ } else { GLATT }, if nah { Muster::Meter(farben::TUER_GRUEN) } else { Muster::Farbe(farben::TUER_GRUEN) }, o(y0 + h), &p, n);
                if nah {
                    let c = o(y0 + h);
                    for i in 0..18 {
                        let w = i as f32 * core::f32::consts::TAU / 18.0;
                        for e in p.windows(2) {
                            let q = |e: [f32; 2]| [c[0] + (e[0] + 0.02) * cos(w), c[1] + e[1] + 0.02, c[2] + (e[0] + 0.02) * sin(w)];
                            bp.stab(GLATT, farben::GRUEN, q(e[0]), q(e[1]), 0.05);
                        }
                    }
                }
                if !fern {
                    bp.dreh(GLATT, farben::STAHL, o(y0 + h), &[[r, -0.22], [r + 0.14, -0.20], [r + 0.14, 0.06], [r, 0.12]], n);
                    // (a stirrer's motor, pipes down its side, a window to look in)
                    let s = f.r.seite(1);
                    bp.rohr(GLATT, farben::GELB, s.p(0.4, y0 + 0.72 * h, -0.3), s.p(0.4, y0 + 0.62 * h, 0.9), [0.16, 0.16], 8);
                    bp.kasten(GLATT, Muster::Farbe(farben::BLAU), s.p(0.4, y0 + 0.58 * h, 1.05), s.u, s.v, [0.22, 0.30], [0.0, 0.46], true);
                    for x in [-0.8f32, -1.1] {
                        bp.rohr(GLATT, farben::SILBER, s.p(x, f.tief, 0.28), s.p(x, y0 + h - 0.1, 0.28), [0.09, 0.09], 7);
                        bp.rohr(GLATT, farben::SILBER, s.p(x, y0 + h - 0.1, 0.28), s.p(x, y0 + h - 0.1, -0.2), [0.09, 0.09], 7);
                    }
                }
            } else if kuppel {
                bp.drehen(kleid.0, kleid.1, o(y0 + h), &[[r + 0.05, 0.0], [0.92 * r, 0.38 * yh], [0.70 * r, 0.71 * yh], [0.38 * r, 0.92 * yh], [0.0, yh]], n);
            } else {
                bp.drehen(kleid.0, kleid.1, o(y0 + h), &[[r + 0.06, -0.12], [r + 0.06, 0.04], [0.0, 0.08 * r]], n);
            }
            if fern {
                return true;
            }
            let c = o(0.0);
            let q = |w: f32, y: f32, k: f32| [c[0] + (r + k) * cos(w), y, c[2] + (r + k) * sin(w)];
            if !biogas {
                // (hoops: near by all of them)
                let je = if beton { 0.75 } else { 2.4 };
                let ringe = if nah { (h / je) as usize } else if f.knapp { 0 } else { (h / 4.8) as usize };
                for i in 1..ringe {
                    bp.dreh(GLATT, if beton { farben::STAHL_DUNKEL } else { farben::STAHL }, o(y0 + i as f32 * h / ringe as f32), &[[r + 0.005, -0.035], [r + 0.035, -0.03], [r + 0.035, 0.03], [r + 0.005, 0.035]], n);
                }
                bp.dreh(GLATT, farben::BETON, o(0.0), &[[r + 0.30, f.tief], [r + 0.30, f.null + 0.12], [r, f.null + 0.14]], n);
            }
            if f.knapp {
                return true;
            }
            if r > 4.0 {
                // ---- a stair that winds up it: treads, a rail
                let stufen = if nah { (h / 0.22) as usize } else { 9 };
                let bogen_ = (1.35 * h / r).min(5.0);
                for i in 0..stufen {
                    let (a, b) = (i as f32 / stufen as f32, (i + 1) as f32 / stufen as f32);
                    if nah {
                        bp.stab(GLATT, farben::STAHL, q(bogen_ * a, y0 + h * a, 0.03), q(bogen_ * a, y0 + h * a, 0.80), 0.12);
                    }
                    if !nah || i % 4 == 0 {
                        let b = if nah { (b + 3.0 / stufen as f32).min(1.0) } else { b };
                        for (k, y, d) in [(0.80f32, -0.05f32, 0.14f32), (0.80, 1.05, 0.05), (0.03, -0.05, 0.12)] {
                            if nah || k > 0.5 && y < 0.0 {
                                bp.stab(GLATT, if y > 0.0 { farben::GELB } else { farben::STAHL }, q(bogen_ * a, y0 + h * a + y, k), q(bogen_ * b, y0 + h * b + y, k), if nah { d } else { 0.45 });
                            }
                        }
                        if nah {
                            bp.stab(GLATT, farben::GELB, q(bogen_ * a, y0 + h * a, 0.80), q(bogen_ * a, y0 + h * a + 1.05, 0.80), 0.05);
                        }
                    }
                }
            } else if nah {
                // ---- a ladder in its cage
                let d = 0.21 / r;
                for s in [-d, d] {
                    bp.stab(GLATT, farben::STAHL, q(0.7 + s, y0, 0.18), q(0.7 + s, y0 + h + 0.95, 0.18), 0.05);
                }
                for i in 0..(h / 0.3) as usize {
                    let y = y0 + 0.2 + 0.3 * i as f32;
                    bp.stab(GLATT, farben::STAHL, q(0.7 - d, y, 0.18), q(0.7 + d, y, 0.18), 0.028);
                }
                for i in 0..((h - 2.2) / 0.9).max(0.0) as usize {
                    let y = y0 + 2.3 + 0.9 * i as f32;
                    let e = [(-0.32f32, 0.18f32), (-0.36, 0.62), (0.0, 0.90), (0.36, 0.62), (0.32, 0.18)].map(|p| q(0.7 + p.0 / r, y, p.1));
                    for w in e.windows(2) {
                        bp.stab(GLATT, farben::GELB, w[0], w[1], 0.045);
                    }
                }
            } else {
                bp.stab(GLATT, farben::STAHL_DUNKEL, q(0.7, y0, 0.25), q(0.7, y0 + h + 0.8, 0.25), 0.3);
            }
            if nah && !biogas {
                // ---- a rail round its top, a hatch, a pipe down its side with a valve at its foot
                let ry = y0 + h + 0.05;
                let zahl = ((core::f32::consts::TAU * r / 1.4) as usize).max(6);
                for i in 0..zahl {
                    let (a, b) = (i as f32 * core::f32::consts::TAU / zahl as f32, (i + 1) as f32 * core::f32::consts::TAU / zahl as f32);
                    bp.stab(GLATT, farben::STAHL_HELL, q(a, ry, -0.06), q(a, ry + 1.05, -0.06), 0.045);
                    for y in [0.55f32, 1.05] {
                        bp.stab(GLATT, farben::STAHL_HELL, q(a, ry + y, -0.06), q(b, ry + y, -0.06), 0.04);
                    }
                }
                let e = q(3.6, 0.0, 0.0);
                let g = |k: f32, y: f32| { let p = q(3.6, y, k); [p[0], y, p[2]] };
                let _ = e;
                bp.rohr(GLATT, farben::SILBER, g(0.28, f.null + 0.5), g(0.28, y0 + h + 0.35), [0.11, 0.11], 9);
                bp.rohr(GLATT, farben::SILBER, g(0.28, y0 + h + 0.35), g(-0.5, y0 + h + 0.35), [0.11, 0.11], 9);
                bp.rohr(GLATT, farben::SILBER, g(0.28, f.null + 0.5), g(1.3, f.null + 0.5), [0.11, 0.11], 9);
                bp.rohr(GLATT, farben::ROT, g(0.8, f.null + 0.5), g(0.8, f.null + 0.95), [0.03, 0.03], 5);
                bp.dreh(GLATT, farben::ROT, g(0.8, f.null + 0.93), &[[0.18, 0.0], [0.18, 0.05], [0.0, 0.05]], 10);
                bp.dreh(GLATT, farben::STAHL, plus(o(y0 + h + if kuppel { 0.9 * yh } else { 0.05 * r }), [0.35 * r, 0.0, 0.0]), &[[0.32, -0.3], [0.32, 0.30], [0.38, 0.30], [0.38, 0.36], [0.0, 0.42]], 14);
            }
            true
        }
        Hausart::Gewaechshaus if t.fassade == Fassade::Glas && t.dach == Dachform::Sattel => {
            glashaus(f, bp, y0, h, k(GLASDACH, farben::GLAS_HELL), k(BETON, farben::BETON), nah, fern);
            true
        }
        Hausart::Bahnsteigdach => {
            // ---- wings of sheet on a row of posts
            let (a, b) = (f.r.a, f.r.b);
            let y = f.null + 3.7;
            let fuss = f.null + 0.3;
            for s in [1.0f32, -1.0] {
                let e = [f.r.p(-a, y, 0.0), f.r.p(a, y, 0.0), f.r.p(a, y + 0.45, s * b), f.r.p(-a, y + 0.45, s * b)];
                let blech = k(FALZ, farben::STAHL);
                bp.wand(blech.0, blech.1, &e, f.r.d(0.0, 1.0, -0.1 * s), &[[0.0, 0.0], [2.0 * a, 0.0], [2.0 * a, b], [0.0, b]]);
                if !fern {
                    let u = e.map(|p| [p[0], p[1] - 0.12, p[2]]);
                    let unten: Kleid = if nah { (BRETT, Muster::Meter(farben::WEISS)) } else { (GLATT, Muster::Farbe(farben::STAHL_HELL)) };
                    bp.wand(unten.0, unten.1, &u, f.r.d(0.0, -1.0, 0.1 * s), &[[0.0, 0.0], [0.0, 2.0 * a], [b, 2.0 * a], [b, 0.0]]);
                    bp.wand(GLATT, Muster::Farbe(farben::STAHL_DUNKEL), &[u[3], u[2], e[2], e[3]], f.r.d(0.0, 0.0, s), &[[0.0, 0.0], [2.0 * a, 0.0], [2.0 * a, 0.0], [0.0, 0.0]]);
                }
            }
            if nah {
                // (gutters at both edges, one beam along the posts, lamps)
                bp.kasten(GLATT, Muster::Farbe(farben::STAHL_DUNKEL), f.r.p(0.0, 0.0, 0.0), f.r.u, f.r.v, [a, 0.07], [y - 0.26, y - 0.04], true);
                for i in 0..6 {
                    bp.kasten(GLATT, Muster::Farbe(farben::LICHT), f.r.p((i as f32 - 2.5) / 3.0 * 0.92 * a, 0.0, 0.0), f.r.u, f.r.v, [0.6, 0.06], [y - 0.36, y - 0.28], true);
                }
            }
            for i in 0..if fern { 0 } else { 3 } {
                let x = (i as f32 - 1.0) * 0.66 * a;
                if nah {
                    bp.dreh(GLATT, farben::STAHL_DUNKEL, f.r.p(x, fuss, 0.0), &[[0.26, -0.2], [0.26, 0.10], [0.18, 0.22], [0.18, 0.95], [0.22, 1.0], [0.13, 1.08]], 12);
                }
                bp.rohr(GLATT, farben::STAHL_DUNKEL, f.r.p(x, fuss - 0.5, 0.0), f.r.p(x, y, 0.0), [0.13, 0.11], if nah { 12 } else { 6 });
                if nah {
                    for s in [1.0f32, -1.0] {
                        // (a bracket that bends out, a ring in its corner)
                        let q = |i: f32| { let w = i * core::f32::consts::FRAC_PI_2; f.r.p(x, y - 1.15 + 1.25 * sin(w), s * 0.72 * b * (1.0 - cos(w)) + s * 0.05) };
                        for i in 0..5 {
                            bp.stab(GLATT, farben::STAHL_DUNKEL, q(i as f32 / 5.0), q((i + 1) as f32 / 5.0), 0.08);
                        }
                        for i in 0..8 {
                            let e = |i: usize| { let w = i as f32 * core::f32::consts::FRAC_PI_4; f.r.p(x, y - 0.22 + 0.17 * sin(w), s * (0.27 + 0.17 * cos(w))) };
                            bp.stab(GLATT, farben::STAHL_DUNKEL, e(i), e(i + 1), 0.035);
                        }
                        bp.stab(GLATT, farben::STAHL_DUNKEL, f.r.p(x, y - 0.03, 0.0), f.r.p(x, y + 0.34, s * 0.95 * b), 0.10);
                    }
                }
            }
            true
        }
        Hausart::Stadion => {
            super::tribuene::tribuene(f, bp);
            true
        }
        Hausart::Parkhaus if !t.hat(merkmal::RUND) => {
            // ---- open floors behind parapets
            let (a, b) = (f.r.a, f.r.b);
            let g = t.geschosse as usize;
            for g_ in 0..=g {
                let y = y0 + g_ as f32 * f.hoch;
                if g_ > 0 {
                    let decke = k(BETON, farben::BETON);
                    bp.kasten(decke.0, decke.1, f.r.p(0.0, y - 0.35, 0.0), f.r.u, f.r.v, [a, b], [0.0, 0.35], false);
                    if !fern {
                        // (from below: soot, little light)
                        let unten = k(SCHALUNG, farben::BETON_DUNKEL);
                        bp.wand(unten.0, unten.1, &[f.r.p(-a, y - 0.35, -b), f.r.p(a, y - 0.35, -b), f.r.p(a, y - 0.35, b), f.r.p(-a, y - 0.35, b)], [0.0, -1.0, 0.0], &[[0.0, 0.0], [2.0 * a, 0.0], [2.0 * a, 2.0 * b], [0.0, 2.0 * b]]);
                    }
                }
                if g_ == 0 && !fern {
                    continue;
                }
                for n in 0..4 {
                    let s = f.r.seite(n);
                    let bunt = if g_ == g { farben::BETON } else { [farben::BETON, farben::STAHL_HELL, farben::BEIGE, farben::GRAU][(f.haus.wurf >> 4) as usize & 3] };
                    let farbe = k(if f.haus.wurf >> 4 & 3 == 1 { WELLE } else { SCHALUNG }, bunt);
                    for z in [1.0f32, -1.0] {
                        let nn = s.d(0.0, 0.0, z);
                        bp.wand(farbe.0, farbe.1, &[s.p(-s.a, y - 0.4, 0.02 * z), s.p(s.a, y - 0.4, 0.02 * z), s.p(s.a, y + 0.95, 0.02 * z), s.p(-s.a, y + 0.95, 0.02 * z)], nn, &[[0.0, 0.0], [2.0 * s.a, 0.0], [2.0 * s.a, 1.35], [0.0, 1.35]]);
                    }
                }
            }
            // ---- inside: columns, far in a wall of concrete that the light hardly reaches, lamps under the ceilings
            let d = if nah { 6.5f32.min(0.4 * a.min(b)) } else { 1.2 };
            for n in 0..4 {
                let s = Rahmen { a: a - d, b: b - d, ..f.r }.seite(n);
                let wand = if nah { k(SCHALUNG, farben::BETON_DUNKEL) } else { (GLATT, Muster::Farbe(farben::STAHL_DUNKEL)) };
                bp.wand(wand.0, wand.1, &[s.p(-s.a, f.tief, 0.0), s.p(s.a, f.tief, 0.0), s.p(s.a, y0 + h - 0.3, 0.0), s.p(-s.a, y0 + h - 0.3, 0.0)], s.d(0.0, 0.0, 1.0), &[[0.0, 0.0], [2.0 * s.a, 0.0], [2.0 * s.a, y0 + h - 0.3 - f.tief], [0.0, y0 + h - 0.3 - f.tief]]);
                let aussen = f.r.seite(n);
                let zahl = if fern { 0 } else { (2.0 * aussen.a / 5.4) as usize };
                for i in 0..=zahl {
                    if zahl == 0 {
                        break;
                    }
                    let x = (i as f32 / zahl as f32 - 0.5) * 2.0 * (aussen.a - 0.22);
                    bp.stab(if nah { SCHALUNG } else { GLATT }, farben::BETON, aussen.p(x, f.tief, -0.22), aussen.p(x, y0 + h, -0.22), 0.4);
                    if nah && i < zahl {
                        let x = x + (aussen.a - 0.22) / zahl as f32;
                        for g_ in 1..=g {
                            let y = y0 + g_ as f32 * f.hoch - 0.36;
                            bp.kasten(GLATT, Muster::Farbe(farben::WEISS), aussen.p(x, y, -0.55 * d), s.u, s.v, [0.62, 0.05], [-0.07, 0.0], true);
                        }
                    }
                }
            }
            true
        }
        Hausart::Wassermuehle if nr > 1 => {
            // ---- the wheel in the water: on the side it was planned
            let m = f.r.p(0.0, y0 + 0.5 * h, 0.0);
            rad(bp, farben::HOLZ_DUNKEL, m, f.r.v, 0.5 * h + 0.4, if fern { 10 } else { 20 }, true);
            if !fern {
                for i in 0..16 {
                    let w = i as f32 * core::f32::consts::TAU / 16.0;
                    let q = f.r.d(cos(w), 0.0, 0.0);
                    let d = [q[0], sin(w), q[2]];
                    let c = plus(m, [d[0] * 0.5 * h, d[1] * 0.5 * h, d[2] * 0.5 * h]);
                    let v = f.r.d(0.0, 0.0, 0.6);
                    let e: [V; 4] = [minus(c, v), plus(c, v), plus(plus(c, v), [d[0] * 0.5, d[1] * 0.5, d[2] * 0.5]), plus(minus(c, v), [d[0] * 0.5, d[1] * 0.5, d[2] * 0.5])];
                    let nn = f.r.d(-sin(w), 0.0, 0.0);
                    for z in [1.0f32, -1.0] {
                        bp.wand(GLATT, Muster::Farbe(farben::HOLZ_GRAU), &e, [nn[0] * z, cos(w) * z, nn[2] * z], &[[0.0; 2]; 4]);
                    }
                }
            }
            true
        }
        _ => false,
    }
}

/// a wheel about `m`, its axle along `achse`: a rim, spokes
fn rad(bp: &mut Bauplatz, f: Fach, m: V, achse: (f32, f32), r: f32, n: usize, speichen: bool) {
    let u = (-achse.1, achse.0);
    let p = |w: f32, k: f32| [m[0] + u.0 * k * cos(w), m[1] + k * sin(w), m[2] + u.1 * k * cos(w)];
    for i in 0..n {
        let (a, b) = (i as f32 * core::f32::consts::TAU / n as f32, (i + 1) as f32 * core::f32::consts::TAU / n as f32);
        bp.stab(GLATT, f, p(a, r), p(b, r), 0.24);
        if speichen && i % 3 == 0 {
            bp.stab(GLATT, f, m, p(a, r), 0.13);
        }
    }
}

/// a glasshouse: a low wall, panes between white bars, flaps along the ridge, a sliding door
#[allow(clippy::too_many_arguments)]
fn glashaus(f: &Fluegel, bp: &mut Bauplatz, y0: f32, h: f32, glas: Kleid, fuss: Kleid, nah: bool, fern: bool) {
    let t = f.t;
    let r = f.r.laengs(t.laengs);
    let (yt, dh) = (y0 + h, t.dachhoch);
    let u = y0 + 0.45;
    for n in 0..4 {
        let s = Rahmen { a: r.a, b: r.b, ..r }.seite(n);
        bp.wand(fuss.0, fuss.1, &[s.p(-s.a, f.tief, 0.04), s.p(s.a, f.tief, 0.04), s.p(s.a, u, 0.04), s.p(-s.a, u, 0.04)], s.d(0.0, 0.0, 1.0), &[[0.0, 0.0], [2.0 * s.a, 0.0], [2.0 * s.a, u - f.tief], [0.0, u - f.tief]]);
        let q = |x: f32, y: f32| [x + s.a, y - u];
        bp.wand(glas.0, glas.1, &[s.p(-s.a, u, 0.0), s.p(s.a, u, 0.0), s.p(s.a, yt, 0.0), s.p(-s.a, yt, 0.0)], s.d(0.0, 0.0, 1.0), &[q(-s.a, u), q(s.a, u), q(s.a, yt), q(-s.a, yt)]);
        if n & 1 == 1 {
            bp.wand(glas.0, glas.1, &[s.p(-s.a, yt, 0.0), s.p(s.a, yt, 0.0), s.p(0.0, yt + dh, 0.0)], s.d(0.0, 0.0, 1.0), &[q(-s.a, yt), q(s.a, yt), q(0.0, yt + dh)]);
        }
        if fern {
            continue;
        }
        let stab = |bp: &mut Bauplatz, a: V, b: V, d: f32| bp.stab(GLATT, farben::WEISS, a, b, d);
        stab(bp, s.p(-s.a, f.null, 0.0), s.p(-s.a, yt, 0.0), 0.10);
        stab(bp, s.p(-s.a, yt, 0.0), s.p(s.a, yt, 0.0), 0.12);
        stab(bp, s.p(-s.a, u, 0.05), s.p(s.a, u, 0.05), 0.08);
        if nah {
            let zahl = (2.0 * s.a / 2.4) as usize + 1;
            for i in 1..zahl {
                let x = -s.a + 2.0 * s.a * i as f32 / zahl as f32;
                stab(bp, s.p(x, u, 0.02), s.p(x, yt + if n & 1 == 1 { dh * (1.0 - x.abs() / s.a) } else { 0.0 }, 0.02), 0.06);
            }
        }
        if n & 1 == 1 {
            for d in [-1.0f32, 1.0] {
                stab(bp, s.p(d * s.a, yt, 0.0), s.p(0.0, yt + dh, 0.0), 0.10);
            }
            if n == 1 {
                // (its door runs on a rail)
                let b = (0.30 * s.a).clamp(0.55, 1.4);
                bp.wand(glas.0, glas.1, &[s.p(-b, f.null + 0.05, 0.08), s.p(b, f.null + 0.05, 0.08), s.p(b, f.null + 2.25, 0.08), s.p(-b, f.null + 2.25, 0.08)], s.d(0.0, 0.0, 1.0), &[[0.0, 0.0], [2.0 * b, 0.0], [2.0 * b, 2.2], [0.0, 2.2]]);
                for x in [-b, 0.0, b] {
                    stab(bp, s.p(x, f.null, 0.10), s.p(x, f.null + 2.28, 0.10), 0.07);
                }
                stab(bp, s.p(-b, f.null + 2.28, 0.10), s.p(2.2 * b, f.null + 2.28, 0.10), 0.09);
            }
        }
    }
    let l = landstrich::math::sqrt(r.b * r.b + dh * dh);
    for d in [-1.0f32, 1.0] {
        let p = |a: f32, q: f32, o: f32| { let n = [d * dh / l, r.b / l]; r.p(a, yt + dh * q + n[1] * o, d * r.b * (1.0 - q) + n[0] * o) };
        bogen::dachflaeche(bp, &[p(-r.a, 0.0, 0.0), p(r.a, 0.0, 0.0), p(r.a, 1.0, 0.0), p(-r.a, 1.0, 0.0)], glas);
        if fern {
            continue;
        }
        if nah {
            let zahl = (2.0 * r.a / 2.4) as usize + 1;
            for i in 0..=zahl {
                let a = -r.a + 2.0 * r.a * i as f32 / zahl as f32;
                bp.stab(GLATT, farben::WEISS, p(a, 0.0, 0.03), p(a, 1.0, 0.03), 0.06);
            }
            // (some of its flaps stand open)
            let zahl = (r.a / 2.4) as usize;
            for i in 0..zahl {
                if super::form::wuerfel(f.haus.wurf, 40 + i as u32) < 0.6 {
                    let a = -r.a + 2.4 + 4.8 * i as f32;
                    let q = |a: f32, t: f32, o: f32| p(a, t, o);
                    let e = [q(a, 0.70, 0.42), q(a + 2.2, 0.70, 0.42), q(a + 2.2, 0.98, 0.05), q(a, 0.98, 0.05)];
                    bogen::dachflaeche(bp, &e, glas);
                    for i in 0..4 {
                        bp.stab(GLATT, farben::WEISS, e[i], e[(i + 1) & 3], 0.05);
                    }
                    bp.stab(GLATT, farben::STAHL_HELL, q(a + 1.1, 0.72, 0.0), q(a + 1.1, 0.72, 0.42), 0.03);
                }
            }
        }
        bp.rohr(GLATT, farben::ZINK, p(-r.a, -0.02, -0.02), p(r.a, -0.02, -0.02), [0.07, 0.07], if nah { 6 } else { 3 });
    }
    if !fern {
        bp.stab(GLATT, farben::WEISS, r.p(-r.a, yt + dh, 0.0), r.p(r.a, yt + dh, 0.0), 0.13);
    }
}
