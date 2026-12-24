// bild_land/haeuser/sonder -- buildings that are no box with a roof: cooling towers, chimneys, gasholders, winding towers, cranes, masts, mills,
// wind turbines, glasshouses, platform roofs, stands, car parks

use landstrich::math::{cos, sin};
use landstrich::typen::{merkmal, Dachform, Fassade, Hausart};

use super::farben::{self, Fach};
use super::form::{einheit, minus, mitte, plus, Bauplatz, Muster, Rahmen, V};
use super::stoffe::{GLATT, WELLE};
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
            bp.kasten(GLATT, Muster::Farbe(farben::WEISS), f.r.p(0.0, y, 0.0), f.r.u, f.r.v, [f.r.a, f.r.b], [0.0, 0.9], true);
            bp.kasten(GLATT, Muster::Farbe([farben::ROT, farben::BLAU, farben::GELB, farben::GRUEN][(f.haus.wurf >> 4) as usize & 3]), f.r.p(0.0, y, 0.0), f.r.u, f.r.v, [f.r.a + 0.03, f.r.b + 0.03], [0.28, 0.72], false);
            true
        }
        Hausart::Kuehlturm => {
            // (a waist at four fifths; a skirt of slanting posts below)
            let holz = t.fassade == Fassade::Holz;
            let farbe = if holz { farben::HOLZ_GRAU } else { farben::BETON };
            let p: [[f32; 2]; 9] = core::array::from_fn(|i| { let q = i as f32 / 8.0; let w = (q - 0.78) / 0.78; [r * (0.60 + 0.40 * w * w), y0 + h * (0.07 + 0.93 * q)] });
            bp.dreh(GLATT, farbe, o(0.0), &p, n);
            // (its throat from inside)
            let i: [[f32; 2]; 4] = [[p[8][0] - 0.4, p[8][1]], [p[7][0] - 0.4, p[7][1]], [p[6][0] - 0.4, p[6][1]], [0.0, p[5][1]]];
            bp.dreh(GLATT, farben::BETON_DUNKEL, o(0.0), &i, n);
            bp.dreh(GLATT, farben::BETON_DUNKEL, o(0.0), &[[r * 0.93, f.tief], [r * 0.93, y0 + 0.08 * h]], n);
            if !fern {
                for i in 0..36 {
                    let (a, b) = (i as f32 * 0.17453, (i as f32 + if i & 1 == 0 { 0.9 } else { -0.9 }) * 0.17453);
                    let c = o(0.0);
                    bp.stab(GLATT, farbe, [c[0] + r * 1.06 * cos(a), f.tief, c[2] + r * 1.06 * sin(a)], [c[0] + p[0][0] * cos(b), p[0][1] + 0.2, c[2] + p[0][0] * sin(b)], 0.7);
                }
            }
            true
        }
        Hausart::Schlot => {
            let stein = t.fassade == Fassade::Backstein;
            let farbe = if stein { farben::KAMIN } else { farben::BETON };
            let oben = if h > 90.0 { 0.72 } else { 0.66 };
            let teil = |a: f32, b: f32, c: Fach, bp: &mut Bauplatz| bp.dreh(GLATT, c, o(0.0), &[[r * (1.0 - (1.0 - oben) * a), y0 + h * a], [r * (1.0 - (1.0 - oben) * b), y0 + h * b]], n.min(20));
            bp.dreh(GLATT, farbe, o(0.0), &[[r, f.tief], [r, y0]], n.min(20));
            if h > 50.0 && !stein {
                // (red and white for those that fly)
                teil(0.0, 0.62, farbe, bp);
                for i in 0..4 {
                    teil(0.62 + 0.095 * i as f32, 0.715 + 0.095 * i as f32, if i & 1 == 0 { farben::ROT } else { farben::WEISS }, bp);
                }
            } else {
                teil(0.0, 1.0, farbe, bp);
                bp.dreh(GLATT, farbe, o(0.0), &[[r * oben, y0 + h - 1.6], [r * oben + 0.35, y0 + h - 1.0], [r * oben + 0.35, y0 + h], [r * oben - 0.2, y0 + h]], n.min(20));
            }
            bp.dreh(GLATT, farben::RUSS, o(0.0), &[[r * oben, y0 + h], [r * oben - 0.45, y0 + h], [r * oben - 0.5, y0 + h - 3.0], [0.0, y0 + h - 3.0]], n.min(20));
            if !fern {
                // (a ladder, rings)
                let q = f.r.d(0.0, 0.0, 1.0);
                let a = |y: f32, k: f32| plus(o(y0 + h * y), [q[0] * (r * (1.0 - (1.0 - oben) * y) + k), 0.0, q[2] * (r * (1.0 - (1.0 - oben) * y) + k)]);
                bp.stab(GLATT, farben::STAHL_DUNKEL, a(0.02, 0.2), a(1.0, 0.2), if nah { 0.35 } else { 0.25 });
                if h > 60.0 {
                    for y in [0.62, 0.90] {
                        let q = r * (1.0 - (1.0 - oben) * y);
                        bp.dreh(GLATT, farben::STAHL, o(y0 + h * y), &[[q, 0.0], [q + 1.1, 0.0], [q + 1.1, 0.12], [q, 0.12]], 16);
                        if nah {
                            bp.dreh(GLATT, farben::STAHL_DUNKEL, o(y0 + h * y), &[[q + 1.08, 1.0], [q + 1.12, 1.06]], 16);
                        }
                    }
                }
            }
            true
        }
        Hausart::Gasometer => {
            let farbe = [farben::STAHL, farben::GRUEN, farben::STAHL_HELL][(f.haus.wurf % 3) as usize];
            let voll = 0.45 + 0.5 * super::form::wuerfel(f.haus.wurf, 3);
            let hh = h * voll;
            bp.dreh(GLATT, farbe, o(0.0), &[[r * 0.94, f.tief], [r * 0.94, y0 + 0.5 * hh], [r * 0.92, y0 + 0.5 * hh], [r * 0.92, y0 + hh], [r * 0.60, y0 + hh + 0.10 * r], [0.0, y0 + hh + 0.15 * r]], n);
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
            let nn = if fern { 8 } else { 12 };
            bp.dreh(GLATT, f.fach(), o(0.0), &[[r, f.tief], [0.66 * r, y0 + h]], nn);
            let _ = farbe;
            bp.dreh(GLATT, farben::HOLZ_GRAU, o(y0 + h), &[[0.72 * r, -0.1], [0.70 * r, 0.8], [0.45 * r, 2.2], [0.0, 2.9]], nn);
            if !fern {
                bp.dreh(GLATT, farben::HOLZ_DUNKEL, o(y0 + 0.34 * h), &[[0.88 * r, 0.0], [1.35 * r, 0.0], [1.35 * r, 0.15], [0.88 * r, 0.15]], nn);
                bp.dreh(GLATT, farben::HOLZ_DUNKEL, o(y0 + 0.34 * h), &[[1.33 * r, 0.95], [1.35 * r, 1.05]], nn);
            }
            // (four sails)
            let nabe = f.r.p(0.0, y0 + h + 1.0, 0.86 * r);
            bp.stab(GLATT, farben::HOLZ_DUNKEL, f.r.p(0.0, y0 + h + 0.9, 0.0), nabe, 0.5);
            let lang = (0.82 * h).min(12.0);
            for i in 0..4 {
                let w = 0.5 + i as f32 * core::f32::consts::FRAC_PI_2;
                let p = |s: f32, k: f32| { let q = f.r.d(cos(w) * s - sin(w) * k, 0.0, 0.0); [nabe[0] + q[0], nabe[1] + sin(w) * s + cos(w) * k, nabe[2] + q[2]] };
                bp.stab(GLATT, farben::HOLZ_DUNKEL, nabe, p(lang, 0.0), 0.28);
                let v = f.r.d(0.0, 0.0, 1.0);
                for z in [1.0f32, -1.0] {
                    bp.wand(GLATT, Muster::Farbe(farben::STOFF_HELL), &[p(1.6, 0.1), p(lang, 0.1), p(lang, 1.7), p(1.6, 1.7)], [v[0] * z, 0.0, v[2] * z], &[[0.0; 2]; 4]);
                }
                if nah {
                    for k in 0..10 {
                        let s = 1.6 + (lang - 1.6) * k as f32 / 9.0;
                        bp.stab(GLATT, farben::HOLZ_DUNKEL, p(s, 0.0), p(s, 1.75), 0.07);
                    }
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
                bp.stab(GLATT, farbe, e(i, f.tief), e(i, y0 + h), 0.34);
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
                    // (a flight to and fro)
                    let s = if k & 1 == 0 { 1.0f32 } else { -1.0 };
                    let q = |a: f32, y: f32, b: f32| f.r.p(a * 0.8 * r, y, b);
                    let m = Muster::Farbe(farben::HOLZ_GRAU);
                    let z = if k & 1 == 0 { -0.5 } else { 0.5 };
                    let n = f.r.d(-s * 0.6, 0.8, 0.0);
                    for d in [1.0f32, -1.0] {
                        bp.wand(GLATT, m, &[q(-s, u, z - 0.45), q(-s, u, z + 0.45), q(s, v, z + 0.45), q(s, v, z - 0.45)], [n[0] * d, n[1] * d, n[2] * d], &[[0.0; 2]; 4]);
                    }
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
        Hausart::Wasserturm => {
            // ---- a shaft, a tank that stands out over it
            bp.dreh(GLATT, f.fach(), o(0.0), &[[0.74 * r, f.tief], [0.66 * r, y0 + 0.64 * h], [r, y0 + 0.72 * h], [r, y0 + h]], n);
            bp.dreh(GLATT, farben::STEIN_HELL, o(y0 + 0.72 * h), &[[r + 0.1, -0.2], [r + 0.1, 0.2]], n);
            bp.dreh(GLATT, farben::dach(t.dachfarbe, 0), o(y0 + h), &[[r + 0.3, -0.1], [0.62 * r, 0.6 * t.dachhoch], [0.0, t.dachhoch]], n);
            if !fern {
                bp.dreh(GLATT, farben::STAHL_DUNKEL, o(y0 + h + t.dachhoch - 0.2), &[[0.4, 0.0], [0.4, 0.8], [0.0, 1.4]], 8);
                for i in 0..12 {
                    let w = i as f32 * core::f32::consts::TAU / 12.0;
                    let c = o(0.0);
                    let q = [c[0] + (r + 0.02) * cos(w), 0.0, c[2] + (r + 0.02) * sin(w)];
                    bp.kasten(GLATT, Muster::Farbe(farben::GLAS), q, (-sin(w), cos(w)), (cos(w), sin(w)), [0.35, 0.05], [y0 + 0.80 * h, y0 + 0.92 * h], false);
                }
            }
            true
        }
        Hausart::Tank | Hausart::Silo | Hausart::Biogas => {
            let biogas = f.haus.art == Hausart::Biogas;
            let farbe = if biogas { farben::BETON } else { [farben::WEISS, farben::STAHL_HELL, farben::SILBER, farben::BEIGE][(f.haus.wurf >> 6) as usize & 3] };
            bp.dreh(GLATT, farbe, o(0.0), &[[r, f.tief], [r, y0 + h]], n);
            let kuppel = t.dach == Dachform::Kuppel;
            let deckel = if biogas { farben::TUER_GRUEN } else { farbe };
            if kuppel {
                bp.dreh(GLATT, deckel, o(y0 + h), &[[r + 0.05, 0.0], [0.92 * r, 0.38 * t.dachhoch], [0.70 * r, 0.71 * t.dachhoch], [0.38 * r, 0.92 * t.dachhoch], [0.0, t.dachhoch]], n);
            } else {
                bp.dreh(GLATT, deckel, o(y0 + h), &[[r + 0.05, -0.2], [r + 0.05, 0.05], [0.0, 0.08 * r]], n);
            }
            if !fern {
                // (seams, a stair that winds round a large one, a ladder at a small one)
                let ringe = (h / 2.4) as usize;
                for i in 1..ringe {
                    bp.dreh(GLATT, farben::STAHL, o(y0 + i as f32 * h / ringe as f32), &[[r + 0.02, -0.03], [r + 0.02, 0.03]], n);
                }
                let c = o(0.0);
                let q = |w: f32, y: f32, k: f32| [c[0] + (r + k) * cos(w), y, c[2] + (r + k) * sin(w)];
                if r > 4.0 {
                    let stufen = if nah { 28 } else { 9 };
                    for i in 0..stufen {
                        let (a, b) = (i as f32 / stufen as f32, (i + 1) as f32 / stufen as f32);
                        bp.stab(GLATT, farben::STAHL, q(3.2 * a, y0 + h * a, 0.5), q(3.2 * b, y0 + h * b, 0.5), if nah { 0.5 } else { 0.45 });
                        if nah {
                            bp.stab(GLATT, farben::STAHL_DUNKEL, q(3.2 * a, y0 + h * a + 1.1, 0.8), q(3.2 * b, y0 + h * b + 1.1, 0.8), 0.05);
                        }
                    }
                } else {
                    bp.stab(GLATT, farben::STAHL_DUNKEL, q(0.7, y0, 0.25), q(0.7, y0 + h + 0.8, 0.25), 0.3);
                }
            }
            true
        }
        Hausart::Bahnsteigdach => {
            // ---- wings of sheet on a row of posts
            let (a, b) = (f.r.a, f.r.b);
            let y = f.null + 3.7;
            let fuss = f.null + 0.3;
            for s in [1.0f32, -1.0] {
                let e = [f.r.p(-a, y, 0.0), f.r.p(a, y, 0.0), f.r.p(a, y + 0.45, s * b), f.r.p(-a, y + 0.45, s * b)];
                bp.wand(GLATT, Muster::Farbe(farben::STAHL), &e, f.r.d(0.0, 1.0, -0.1 * s), &[[0.0, 0.0], [2.0 * a, 0.0], [2.0 * a, 0.0], [0.0, 0.0]]);
                if !fern {
                    let u = e.map(|p| [p[0], p[1] - 0.12, p[2]]);
                    bp.wand(GLATT, Muster::Farbe(farben::STAHL_HELL), &u, f.r.d(0.0, -1.0, 0.1 * s), &[[0.0, 0.0], [2.0 * a, 0.0], [2.0 * a, 0.0], [0.0, 0.0]]);
                    bp.wand(GLATT, Muster::Farbe(farben::STAHL_DUNKEL), &[u[3], u[2], e[2], e[3]], f.r.d(0.0, 0.0, s), &[[0.0, 0.0], [2.0 * a, 0.0], [2.0 * a, 0.0], [0.0, 0.0]]);
                }
            }
            for i in 0..if fern { 0 } else { 3 } {
                let x = (i as f32 - 1.0) * 0.66 * a;
                bp.rohr(GLATT, farben::STAHL_DUNKEL, f.r.p(x, fuss - 0.5, 0.0), f.r.p(x, y, 0.0), [0.13, 0.11], 6);
                if nah {
                    for s in [1.0f32, -1.0] {
                        bp.stab(GLATT, farben::STAHL_DUNKEL, f.r.p(x, y - 0.9, 0.0), f.r.p(x, y + 0.2, s * 0.6 * b), 0.09);
                    }
                }
            }
            true
        }
        Hausart::Stadion => {
            // ---- a stand: steps up from the pitch (its front), a roof over the upper rows
            let (a, b) = (f.r.a, f.r.b);
            let stufen = if fern { 1 } else if nah { 16 } else { 7 };
            let (u, v) = (f.null + 1.0, f.null + h - 1.6);
            let bunt = [farben::BLAU, farben::ROT, farben::GRUEN, farben::GRAU][(f.haus.wurf >> 3) as usize & 3];
            for i in 0..stufen {
                let (q, p) = (i as f32 / stufen as f32, (i + 1) as f32 / stufen as f32);
                let (z0, z1) = (b - 2.0 * b * 0.86 * q, b - 2.0 * b * 0.86 * p);
                let (y, yy) = (u + (v - u) * q, if fern { u + (v - u) * p } else { u + (v - u) * q });
                bp.wand(GLATT, Muster::Farbe(if i % 4 == 3 { farben::BETON } else { bunt }), &[f.r.p(-a, y, z0), f.r.p(a, y, z0), f.r.p(a, yy, z1), f.r.p(-a, yy, z1)], if fern { f.r.d(0.0, 0.8, 0.5) } else { [0.0, 1.0, 0.0] }, &[[0.0, 0.0], [2.0 * a, 0.0], [2.0 * a, 0.0], [0.0, 0.0]]);
                if !fern {
                    let y1 = u + (v - u) * p;
                    bp.wand(GLATT, Muster::Farbe(farben::BETON), &[f.r.p(-a, y, z1), f.r.p(a, y, z1), f.r.p(a, y1, z1), f.r.p(-a, y1, z1)], f.r.d(0.0, 0.0, 1.0), &[[0.0, 0.0], [2.0 * a, 0.0], [2.0 * a, 0.0], [0.0, 0.0]]);
                }
            }
            let m = f.stoff();
            for n in 0..4 {
                let s = f.r.seite(n);
                let oben = if n == 0 { [u, u] } else if n == 2 { [f.null + h, f.null + h] } else if n == 1 { [f.null + h, u] } else { [u, f.null + h] };
                bp.wand(m.0, m.1, &[s.p(-s.a, f.tief, 0.0), s.p(s.a, f.tief, 0.0), s.p(s.a, oben[1], 0.0), s.p(-s.a, oben[0], 0.0)], s.d(0.0, 0.0, 1.0), &[[0.0, 0.0], [2.0 * s.a, 0.0], [2.0 * s.a, oben[1] - f.tief], [0.0, oben[0] - f.tief]]);
            }
            // (the roof leans out from behind)
            let e = [f.r.p(-a, f.null + h + 3.4, -b), f.r.p(a, f.null + h + 3.4, -b), f.r.p(a, f.null + h + 5.0, 0.55 * b), f.r.p(-a, f.null + h + 5.0, 0.55 * b)];
            for z in [1.0f32, -1.0] {
                bp.wand(GLATT, Muster::Farbe(farben::STAHL_HELL), &e.map(|p| [p[0], p[1] + 0.1 * z, p[2]]), f.r.d(0.0, z, -0.1 * z), &[[0.0, 0.0], [2.0 * a, 0.0], [2.0 * a, 0.0], [0.0, 0.0]]);
            }
            for i in 0..if fern { 0 } else { ((2.0 * a / 9.0) as usize).max(2) + 1 } {
                let zahl = ((2.0 * a / 9.0) as usize).max(2);
                let x = (i as f32 / zahl as f32 - 0.5) * 1.98 * a;
                bp.stab(GLATT, farben::STAHL, f.r.p(x, f.null + h - 1.0, -0.9 * b), f.r.p(x, f.null + h + 3.6, -0.9 * b), 0.3);
                bp.stab(GLATT, farben::STAHL, f.r.p(x, f.null + h - 1.0, -0.6 * b), f.r.p(x, f.null + h + 4.6, 0.2 * b), 0.2);
            }
            true
        }
        Hausart::Parkhaus if !t.hat(merkmal::RUND) => {
            // ---- open floors behind parapets
            let (a, b) = (f.r.a, f.r.b);
            let g = t.geschosse as usize;
            for k in 0..=g {
                let y = y0 + k as f32 * f.hoch;
                if k > 0 {
                    bp.kasten(GLATT, Muster::Farbe(farben::BETON), f.r.p(0.0, y - 0.35, 0.0), f.r.u, f.r.v, [a, b], [0.0, 0.35], !fern);
                }
                if k == 0 && !fern {
                    continue;
                }
                for n in 0..4 {
                    let s = f.r.seite(n);
                    let farbe = Muster::Farbe(if k == g { farben::BETON } else { [farben::BETON, farben::STAHL_HELL, farben::BEIGE, farben::GRAU][(f.haus.wurf >> 4) as usize & 3] });
                    for z in [1.0f32, -1.0] {
                        let nn = s.d(0.0, 0.0, z);
                        bp.wand(GLATT, farbe, &[s.p(-s.a, y - 0.4, 0.02 * z), s.p(s.a, y - 0.4, 0.02 * z), s.p(s.a, y + 0.95, 0.02 * z), s.p(-s.a, y + 0.95, 0.02 * z)], nn, &[[0.0, 0.0], [2.0 * s.a, 0.0], [2.0 * s.a, 0.0], [0.0, 0.0]]);
                    }
                }
            }
            // (dark between the floors)
            let d = 1.2;
            for n in 0..4 {
                let s = Rahmen { a: a - d, b: b - d, ..f.r }.seite(n);
                bp.wand(GLATT, Muster::Farbe(farben::STAHL_DUNKEL), &[s.p(-s.a, f.tief, 0.0), s.p(s.a, f.tief, 0.0), s.p(s.a, y0 + h - 0.3, 0.0), s.p(-s.a, y0 + h - 0.3, 0.0)], s.d(0.0, 0.0, 1.0), &[[0.0, 0.0], [2.0 * s.a, 0.0], [2.0 * s.a, 0.0], [0.0, 0.0]]);
                let zahl = if fern { 0 } else { (2.0 * s.a / 5.4) as usize };
                for i in 0..=zahl {
                    if zahl > 0 {
                        bp.stab(GLATT, farben::BETON, s.p((i as f32 / zahl as f32 - 0.5) * 2.0 * s.a, f.tief, 1.0), s.p((i as f32 / zahl as f32 - 0.5) * 2.0 * s.a, y0 + h, 1.0), 0.4);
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
