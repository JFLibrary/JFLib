// bild_land/haeuser/vorbau -- what stands before a wall on its own feet: columns with a beam and a pediment before a theatre or a museum, an arcade with a
// balcony before a town hall, a cloister's walk round its court.  Where they stand: landstrich::vorbau, the same for the bodies.

use landstrich::kirchenbau::{Oeffnung, Wand};
use landstrich::typen::{merkmal, Fassade, Hausart, Trakt};
use landstrich::vorbau::{self as plan, Laube, Saeulen, Vorbau};

use super::bogen::{self, Kleid};
use super::dach::dachstoff;
use super::farben::{self, Fach};
use super::form::{einheit, Bauplatz, Muster, Rahmen};
use super::stoffe::{BETON, GLATT, PUTZ, WERKSTEIN};
use super::wand::Fluegel;
use super::Stufe;

pub fn bauen(f: &Fluegel, bp: &mut Bauplatz, teile: &[Trakt], i: usize) {
    // (a fire station's tower where the hoses dry, too)
    let blind = f.haus.art == Hausart::Theater && f.t.ab > 2.0 || f.haus.art == Hausart::Feuerwehr && f.t.geschosse as f32 * f.hoch > 6.0;
    if blind && f.t.hat(merkmal::FENSTERLOS) && f.stufe != Stufe::Fern && !f.knapp {
        blenden(f, bp);
    }
    match plan::vorbau(f.haus.art, teile, i) {
        Some(Vorbau::Saeulen(s)) => saeulen(f, bp, &s),
        Some(Vorbau::Laube(l)) => laube(f, bp, &l),
        None => {}
    }
}

fn rahmen(f: &Fluegel, w: &Wand) -> Rahmen {
    let q = (w.m.0 - f.t.x, w.m.1 - f.t.z);
    Rahmen { o: [f.r.o[0] + q.0, 0.0, f.r.o[2] + q.1], u: w.u, v: w.aus, a: w.halb, b: 0.0 }
}

/// what is dressed on it: stone or white plaster
fn kleid(f: &Fluegel) -> (Kleid, Fach) {
    let muster = f.stufe == Stufe::Nah;
    let (s, c) = match f.t.fassade {
        Fassade::Sandstein => (WERKSTEIN, farben::wand(Fassade::Sandstein, f.t.farbe & 15, f.haus.wurf >> 3)),
        Fassade::Putz | Fassade::Fachwerk => (PUTZ, if f.haus.wurf & 0x20 == 0 { farben::WEISS } else { farben::STEIN_HELL }),
        _ => (WERKSTEIN, farben::STEIN_HELL),
    };
    (if muster { (s, Muster::Meter(c)) } else { (GLATT, Muster::Farbe(c)) }, c)
}

/// a column: its foot, a shaft that swells a little, a capital
pub fn saeule(bp: &mut Bauplatz, s: &Rahmen, x: f32, b: f32, y: f32, r: f32, h: f32, c: Fach, nah: bool) {
    let o = s.p(x, y, b);
    let g = Muster::Farbe(c);
    if !nah {
        bp.dreh(GLATT, c, o, &[[r, 0.0], [0.85 * r, h - 0.5 * r]], 7);
        bp.kasten(GLATT, g, o, s.u, s.v, [1.2 * r, 1.2 * r], [h - 0.6 * r, h], true);
        return;
    }
    bp.kasten(GLATT, g, o, s.u, s.v, [1.38 * r, 1.38 * r], [0.0, 0.30 * r], true);
    bp.drehen(GLATT, g, o, &[[1.34 * r, 0.30 * r], [1.40 * r, 0.42 * r], [1.34 * r, 0.56 * r], [1.12 * r, 0.62 * r], [1.12 * r, 0.72 * r], [1.22 * r, 0.82 * r], [1.14 * r, 0.94 * r], [r, 1.06 * r]], 20);
    let k = h - 1.30 * r;
    bp.drehen(GLATT, g, o, &[[r, 1.06 * r], [0.985 * r, 0.36 * h], [0.93 * r, 0.68 * h], [0.84 * r, k - 0.12 * r]], 20);
    bp.drehen(GLATT, g, o, &[[0.84 * r, k - 0.12 * r], [0.95 * r, k - 0.06 * r], [0.86 * r, k], [0.88 * r, k + 0.35 * r], [1.12 * r, k + 0.72 * r], [1.22 * r, k + 0.90 * r]], 20);
    // (its scrolls)
    for d in [-1.0f32, 1.0] {
        let m = |z: f32| s.p(x + d * 1.02 * r, y + k + 0.66 * r, b + z);
        bp.rohr(GLATT, c, m(-0.98 * r), m(0.98 * r), [0.30 * r, 0.30 * r], 9);
        for z in [-1.0f32, 1.0] {
            bp.rohr(GLATT, c, m(z * 0.98 * r), m(z * 1.02 * r), [0.30 * r, 0.05 * r], 9);
        }
    }
    bp.kasten(GLATT, g, o, s.u, s.v, [1.30 * r, 1.22 * r], [k + 0.92 * r, h], true);
}

fn saeulen(f: &Fluegel, bp: &mut Bauplatz, q: &Saeulen) {
    let (nah, fern) = (f.stufe == Stufe::Nah, f.stufe == Stufe::Fern);
    let s = rahmen(f, &q.wand);
    let null = f.null;
    let (k, c) = kleid(f);
    let g = Muster::Farbe(c);
    let tief = q.vor + 1.15 * q.r;
    // ---- steps all round it
    let stufen = if nah { 6 } else { 1 };
    for i in 0..stufen {
        let (d, y) = (0.34 * i as f32 + 0.45, -0.155 * i as f32);
        let y1 = if i + 1 == stufen { f.tief } else { null + y - 0.20 };
        bp.kasten(if nah { BETON } else { GLATT }, if nah { Muster::Meter(farben::STEIN_HELL) } else { Muster::Farbe(farben::STEIN) }, s.p(0.0, 0.0, 0.5 * (tief + d)), s.u, s.v, [q.halb + d, 0.5 * (tief + d)], [y1, null + y], false);
    }
    for x in &q.x {
        if fern {
            bp.stab(GLATT, c, s.p(*x, null, q.vor), s.p(*x, null + q.hoch, q.vor), 1.8 * q.r);
        } else {
            saeule(bp, &s, *x, q.vor, null, q.r, q.hoch, c, nah);
        }
    }
    // ---- the beam: two bands, a frieze, a cornice with its teeth
    let y = null + q.hoch;
    let h = q.balken;
    let balken = |bp: &mut Bauplatz, k: Kleid, mehr: f32, y0: f32, y1: f32| bp.kasten(k.0, k.1, s.p(0.0, 0.0, 0.5 * (tief + mehr)), s.u, s.v, [q.halb + mehr, 0.5 * (tief + mehr)], [y0, y1], true);
    balken(bp, k, -0.04, y, y + 0.24 * h);
    balken(bp, k, 0.0, y + 0.24 * h, y + 0.72 * h);
    if !fern {
        balken(bp, (GLATT, g), 0.07, y + 0.46 * h, y + 0.51 * h);
    }
    balken(bp, (GLATT, g), 0.30, y + 0.82 * h, y + h);
    if nah {
        balken(bp, (GLATT, g), 0.10, y + 0.72 * h, y + 0.82 * h);
        let zahn = 0.11f32;
        let zahl = (2.0 * q.halb / 0.24) as i32;
        for i in 0..=zahl {
            let x = -q.halb + 2.0 * q.halb * i as f32 / zahl as f32;
            bp.kasten(GLATT, g, s.p(x, 0.0, tief + 0.14), s.u, s.v, [0.5 * zahn, 0.07], [y + 0.72 * h, y + 0.82 * h], true);
        }
    }
    // ---- the pediment: its field lies back between the cornices
    let (yg, b, hg) = (y + h, q.halb + 0.30, q.giebel);
    let vorn = tief + 0.30;
    let feld = tief - 0.05;
    bp.wand(k.0, k.1, &[s.p(-b + 0.2, yg, feld), s.p(b - 0.2, yg, feld), s.p(0.0, yg + hg - 0.1, feld)], s.d(0.0, 0.0, 1.0), &[[0.0, 0.0], [2.0 * b - 0.4, 0.0], [b - 0.2, hg - 0.1]]);
    let l = landstrich::math::sqrt(b * b + hg * hg);
    let dick = 0.20 * h.max(1.0);
    let dachk: Kleid = { let c = farben::dach(f.t.dachfarbe, f.haus.wurf >> 5); if nah { (dachstoff(f.t), Muster::Meter(c)) } else { (GLATT, Muster::Farbe(c)) } };
    // (its roof runs back into the building's)
    let hinten = if hg + 0.02 > f.t.dachhoch && f.t.dachhoch > 0.5 { -0.5 * q.halb } else { -(hg / (f.t.dachhoch.max(0.6) / (0.5 * f.t.tief))).clamp(0.5, 0.5 * f.t.tief) };
    for d in [-1.0f32, 1.0] {
        let p = |t: f32, v: f32, o: f32| { let n = [d * hg / l, b / l]; s.p(d * b * (1.0 - t) + n[0] * o, yg + hg * t + n[1] * o, v) };
        bogen::dachflaeche(bp, &[p(0.0, vorn, dick), p(1.0, vorn, dick), p(1.0, hinten, dick), p(0.0, 0.0, dick)], dachk);
        if fern {
            continue;
        }
        let n = einheit(s.d(d * hg, b, 0.0));
        bp.wand(GLATT, g, &[p(0.0, vorn, 0.0), p(1.0, vorn, 0.0), p(1.0, vorn, dick), p(0.0, vorn, dick)], s.d(0.0, 0.0, 1.0), &[[0.0; 2]; 4]);
        bp.wand(GLATT, g, &[p(0.0, vorn, 0.0), p(1.0, vorn, 0.0), p(1.0, feld, 0.0), p(0.0, feld, 0.0)], [-n[0], -n[1], -n[2]], &[[0.0; 2]; 4]);
        if nah {
            let zahl = (l / 0.26) as i32;
            for i in 1..zahl {
                let t = i as f32 / zahl as f32;
                bp.stab(GLATT, c, p(t, vorn - 0.16, -0.05), p(t, feld, -0.05), 0.11);
            }
            // (blocks at its corners)
            bp.kasten(GLATT, g, s.p(d * (b - 0.25), 0.0, vorn - 0.35), s.u, s.v, [0.22, 0.22], [yg, yg + 0.72], true);
        }
    }
    if nah {
        bp.kasten(GLATT, g, s.p(0.0, 0.0, vorn - 0.3), s.u, s.v, [0.24, 0.24], [yg + hg, yg + hg + 0.85], true);
        // (a wreath in its field)
        let r = 0.26 * hg;
        let m = |w: f32| s.p(r * landstrich::math::cos(w), yg + 0.42 * hg + r * landstrich::math::sin(w), feld + 0.04);
        for i in 0..14 {
            let w = core::f32::consts::TAU / 14.0;
            bp.rohr(GLATT, c, m(i as f32 * w), m((i as f32 + 1.1) * w), [0.07, 0.05], 5);
        }
    }
}

fn laube(f: &Fluegel, bp: &mut Bauplatz, l: &Laube) {
    let (nah, fern) = (f.stufe == Stufe::Nah, f.stufe == Stufe::Fern);
    let w = rahmen(f, &l.wand);
    let null = f.null;
    let (stein, c) = kleid(f);
    let g = Muster::Farbe(c);
    let wand = if f.t.fassade == Fassade::Fachwerk || l.balkon { stein } else { f.stoff() };
    let s = Rahmen { o: w.p(0.0, 0.0, l.vor), ..w };
    let je = 2.0 * l.halb / l.felder as f32;
    let fuss = f.tief - null;
    let loecher: alloc::vec::Vec<(Oeffnung, f32)> = (0..l.felder).map(|i| (Oeffnung { x: -l.halb + je * (i as f32 + 0.5), unten: 0.0, ..l.bogen }, 0.0)).collect();
    // ---- the row of arches, its inside, an arch at each end
    let linie = [[-l.halb, l.oben], [l.halb, l.oben]];
    bogen::wand_mit(bp, &s, null, wand, fuss, &linie, &loecher, 0.0, nah);
    let dick = 0.45f32;
    if !fern {
        let innen = Rahmen { o: s.p(0.0, 0.0, -dick), u: (-s.u.0, -s.u.1), v: (-s.v.0, -s.v.1), ..s };
        if nah {
            bogen::wand(bp, &innen, null, (GLATT, Muster::Farbe(bogen::farbe(wand))), 0.0, &linie, &loecher.iter().map(|(o, m)| (Oeffnung { x: -o.x, ..*o }, *m)).collect::<alloc::vec::Vec<_>>(), 0.0);
        }
        for (o, _) in &loecher {
            bogen::gewaende(bp, &s, null, o, &[[0.0, 0.0], [0.0, -dick]], if nah { stein } else { (GLATT, g) }, nah);
            if nah {
                bogen::gewaende(bp, &s, null, &Oeffnung { unten: o.kaempfer, ..*o }, &[[0.20, 0.0], [0.20, 0.05], [0.0, 0.05], [0.0, 0.0]], (GLATT, g), true);
            }
        }
    }
    for d in [-1.0f32, 1.0] {
        let e = Rahmen { o: w.p(d * l.halb, 0.0, 0.5 * l.vor), u: (-d * w.v.0, -d * w.v.1), v: (d * w.u.0, d * w.u.1), a: 0.5 * l.vor, b: 0.0 };
        let o = Oeffnung { x: 0.0, halb: (0.5 * l.vor - 0.45).max(0.4), unten: 0.0, ..l.bogen };
        let o = Oeffnung { kaempfer: l.bogen.scheitel() - o.stich(), ..o };
        let li = [[-e.a, l.oben], [e.a, l.oben]];
        bogen::wand_mit(bp, &e, null, wand, fuss, &li, &[(o, 0.0)], 0.0, nah);
        if !fern {
            bogen::gewaende(bp, &e, null, &o, &[[0.0, 0.0], [0.0, -dick]], if nah { stein } else { (GLATT, g) }, nah);
        }
    }
    // ---- steps up to its middle arch
    if l.balkon && !fern {
        for i in 1..=if nah { 6 } else { 2 } {
            let d = if nah { 0.31 } else { 0.8 } * i as f32;
            let y = null - if nah { 0.155 } else { 0.4 } * i as f32;
            if y < f.tief + 0.1 {
                break;
            }
            bp.kasten(if nah { BETON } else { GLATT }, if nah { Muster::Meter(farben::STEIN_HELL) } else { Muster::Farbe(farben::STEIN) }, s.p(0.0, 0.0, 0.5 * d - 0.05), s.u, s.v, [l.bogen.halb + 0.15 + 0.4 * d, 0.5 * d + 0.05], [f.tief, y], false);
        }
    }
    // ---- its floor, its ceiling
    let platte = |bp: &mut Bauplatz, y: f32, n: f32, k: Kleid| bp.wand(k.0, k.1, &[w.p(-l.halb, y, 0.0), w.p(l.halb, y, 0.0), w.p(l.halb, y, l.vor), w.p(-l.halb, y, l.vor)], [0.0, n, 0.0], &[[0.0, 0.0], [2.0 * l.halb, 0.0], [2.0 * l.halb, l.vor], [0.0, l.vor]]);
    platte(bp, null + 0.01, 1.0, if nah { (BETON, Muster::Meter(farben::STEIN)) } else { (GLATT, Muster::Farbe(farben::STEIN)) });
    if !fern {
        platte(bp, null + l.oben - 0.12, -1.0, (GLATT, Muster::Farbe(farben::WEISS)));
        // (what carries the arches)
        for i in (0..=l.felder).filter(|_| nah) {
            let x = (-l.halb + je * i as f32).max(-l.halb + 0.5 * l.pfeiler).min(l.halb - 0.5 * l.pfeiler);
            let h = l.bogen.kaempfer;
            let p = if i == 0 || i == l.felder { 0.5 * l.pfeiler } else { l.pfeiler };
            for (y, m) in [(h - 0.16, 0.06f32), (0.0, 0.07)] {
                bp.kasten(GLATT, g, s.p(x, 0.0, -0.5 * dick), s.u, s.v, [p + m, 0.5 * dick + m], [null + y, null + y + if y > 0.1 { 0.16 } else { 0.34 }], true);
            }
        }
    }
    let y = null + l.oben;
    if l.balkon {
        // ---- a balcony: its slab, a balustrade
        platte(bp, y + 0.02, 1.0, if nah { (BETON, Muster::Meter(farben::STEIN)) } else { (GLATT, Muster::Farbe(farben::STEIN)) });
        if fern {
            return;
        }
        let ecken = [(w.p(-l.halb, 0.0, 0.0), w.p(-l.halb, 0.0, l.vor)), (w.p(-l.halb, 0.0, l.vor), w.p(l.halb, 0.0, l.vor)), (w.p(l.halb, 0.0, l.vor), w.p(l.halb, 0.0, 0.0))];
        bp.kasten(GLATT, g, w.p(0.0, 0.0, 0.5 * l.vor + 0.06), w.u, w.v, [l.halb + 0.12, 0.5 * l.vor + 0.06], [y - 0.16, y + 0.02], true);
        for (p, q) in ecken {
            let lang = { let (dx, dz) = (q[0] - p[0], q[2] - p[2]); landstrich::math::sqrt(dx * dx + dz * dz) };
            let u = ((q[0] - p[0]) / lang, (q[2] - p[2]) / lang);
            let m = super::form::mitte(p, q, 0.5);
            for (a, e) in [(0.0f32, 0.14f32), (0.86, 1.0)] {
                bp.kasten(GLATT, g, m, u, (-u.1, u.0), [0.5 * lang + 0.09, 0.11], [y + a, y + e], true);
            }
            let zahl = (lang / if nah { 0.24 } else { 0.6 }) as usize;
            for i in 1..zahl {
                let o = super::form::mitte(p, q, i as f32 / zahl as f32);
                if nah {
                    bp.dreh(GLATT, c, [o[0], y + 0.14, o[2]], &[[0.04, 0.0], [0.085, 0.20], [0.035, 0.46], [0.06, 0.72]], 6);
                } else {
                    bp.stab(GLATT, c, [o[0], y + 0.14, o[2]], [o[0], y + 0.86, o[2]], 0.14);
                }
            }
            bp.kasten(GLATT, g, q, u, (-u.1, u.0), [0.15, 0.15], [y, y + 1.08], true);
        }
    } else {
        // ---- a roof that leans on the wall
        let c = farben::dach(f.t.dachfarbe, f.haus.wurf >> 5);
        let k: Kleid = if nah { (dachstoff(f.t), Muster::Meter(c)) } else { (GLATT, Muster::Farbe(c)) };
        let h = (l.dach - l.oben).max(0.4);
        let ue = 0.35f32;
        bogen::dachflaeche(bp, &[w.p(-l.halb - 0.1, y - h * ue / l.vor + 0.06, l.vor + ue), w.p(l.halb + 0.1, y - h * ue / l.vor + 0.06, l.vor + ue), w.p(l.halb + 0.1, y + h, 0.0), w.p(-l.halb - 0.1, y + h, 0.0)], k);
        for d in [-1.0f32, 1.0] {
            bp.wand(wand.0, wand.1, &[w.p(d * l.halb, y, 0.0), w.p(d * l.halb, y, l.vor), w.p(d * l.halb, y + h, 0.0)], w.d(d, 0.0, 0.0), &[[0.0, 0.0], [l.vor, 0.0], [0.0, h]]);
        }
        if nah {
            let yt = y - h * ue / l.vor;
            bp.rohr(GLATT, farben::ZINK, w.p(-l.halb - 0.15, yt, l.vor + ue + 0.05), w.p(l.halb + 0.15, yt, l.vor + ue + 0.05), [0.07, 0.07], 6);
        }
    }
}

/// a tower of a theatre over its stage, a hall without windows: strips up its walls, a cornice, blind arches between them
fn blenden(f: &Fluegel, bp: &mut Bauplatz) {
    let t = f.t;
    let nah = f.stufe == Stufe::Nah;
    let (y0, h) = (f.null + t.ab, t.geschosse as f32 * f.hoch);
    let (k, c) = kleid(f);
    for n in 0..4 {
        let s = f.r.seite(n);
        let zahl = ((2.0 * s.a / 3.4) as usize).max(1);
        if s.a < 1.1 || h < 4.0 {
            continue;
        }
        let je = 2.0 * s.a / zahl as f32;
        for i in 0..=zahl {
            let x = (-s.a + je * i as f32).clamp(-s.a + 0.26, s.a - 0.26);
            bogen::lisene(bp, &s, y0, [x - 0.26, x + 0.26], [0.0, h - 0.6], 0.10, k, false);
        }
        bogen::lisene(bp, &s, y0, [-s.a, s.a], [h - 0.62, h - 0.10], 0.16, (GLATT, Muster::Farbe(c)), true);
        for i in 0..zahl {
            let o = Oeffnung { x: -s.a + je * (i as f32 + 0.5), halb: 0.30 * je, unten: h * 0.42, kaempfer: h - 1.0 - 0.30 * je, form: landstrich::kirchenbau::Form::Rund };
            if o.kaempfer < o.unten + 0.4 {
                continue;
            }
            bogen::fuellung(bp, &s, y0, &o, 0.0, 0.012, (GLATT, Muster::Farbe(farben::STEIN)), nah);
            if nah {
                bogen::gewaende(bp, &s, y0, &o, &[[0.14, 0.0], [0.14, 0.07], [0.0, 0.07], [0.0, 0.012]], (GLATT, Muster::Farbe(c)), true);
            }
        }
    }
}
