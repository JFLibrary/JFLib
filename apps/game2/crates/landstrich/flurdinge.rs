//! What stands in the fields and at the woods' edges: high seats, bales on stubble, round pastures fences with a gate, troughs and racks on them, heaps of
//! the stones a field gave, hives by what flowers, a scarecrow.  Whoever draws it (the game's wald/kleines.rs) and whatever drives into it (land_boden.rs)
//! ask here.

use crate::geo;
use crate::math::{cos, sin, sqrt};
use crate::noise::{hash2, unit};
use crate::typen::{Decke, Frucht, P};
use crate::{Landstrich, OST};

/// so near an airfield's middle its own ground has no fields (m; game2_core flugplatz::FLUR_AB)
const PLATZ: f32 = 1690.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flurart {
    Hochsitz,
    Rundballen,
    Tor,
    Traenke,
    Raufe,
    Lesehaufen,
    Bienen,
    Scheuche,
    /// a piece of a pasture's fence, some three metres
    Zaun,
}

#[derive(Clone, Copy, Debug)]
pub struct Flurding {
    pub art: Flurart,
    pub x: f32,
    pub z: f32,
    /// the way of its length (a fence, a gate), where its front looks (a high seat), else a turn
    pub hin: P,
    /// how large (a heap of stones), how long against 3 m (a fence, a gate)
    pub gross: f32,
}

impl Flurding {
    /// half its length along `hin`, half its breadth (m)
    pub fn halb(&self) -> P {
        match self.art {
            Flurart::Zaun => (1.5 * self.gross, 0.1),
            Flurart::Tor => (4.5 * self.gross, 0.1),
            Flurart::Bienen => (2.2, 0.4),
            Flurart::Raufe | Flurart::Traenke => (1.0, 0.5),
            Flurart::Hochsitz => (0.8, 0.8),
            Flurart::Rundballen | Flurart::Lesehaufen => (0.6, 0.6),
            Flurart::Scheuche => (0.3, 0.1),
        }
    }
}

fn am_platz(x: f32, z: f32) -> bool {
    let u = if x > 0.5 * OST { x - OST } else { x };
    u.abs().max(z.abs()) < PLATZ
}

fn frei(l: &Landstrich, x: f32, z: f32, r: f32) -> bool {
    l.netz.nah(x, z, 0.0) > r && l.fluren.pfad(x, z) > r && !l.wasser.nass(x, z, r) && l.fluren.decke(x, z) != Decke::Ort
}

/// the side of a pasture its gate is in: where a way or a road runs along it
fn tor(l: &Landstrich, e: &[P]) -> usize {
    let mut best = (f32::MAX, 0);
    for j in 0..e.len() {
        let (a, b) = (e[j], e[(j + 1) % e.len()]);
        if (a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1) < 18.0 * 18.0 {
            continue;
        }
        let m = (0.5 * (a.0 + b.0), 0.5 * (a.1 + b.1));
        let d = l.fluren.pfad(m.0, m.1).min(l.netz.nah(m.0, m.1, 0.0));
        if d < best.0 {
            best = (d, j);
        }
    }
    best.1
}

/// what stands high enough on fields, pastures and at the wood's edge to be seen from afar, in a square of `seite` m (`nr`: its number, for the high seats)
pub fn hohe(l: &Landstrich, ecke: P, seite: f32, nr: (i32, i32), f: &mut dyn FnMut(Flurding)) {
    let (x0, z0) = ecke;
    let kasten = [x0, z0, x0 + seite, z0 + seite];
    let innen = |x: f32, z: f32| x >= kasten[0] && x < kasten[2] && z >= kasten[1] && z < kasten[3];
    let frei = |x: f32, z: f32, r: f32| frei(l, x, z, r) && !am_platz(x, z);
    let mut hin = |art: Flurart, x: f32, z: f32, hin: P, gross: f32| f(Flurding { art, x, z, hin, gross });
    // ---- high seats at the edges of the woods, the wood behind them
    let je = 0.25 * seite;
    for a in 0..4 {
        for b in 0..4 {
            let h = hash2(4 * nr.0 + a, 4 * nr.1 + b, l.salz ^ 0x6E1);
            if unit(h, 0) > 0.42 {
                continue;
            }
            let (x, z) = (x0 + (a as f32 + unit(h, 1)) * je, z0 + (b as f32 + unit(h, 2)) * je);
            let offen = |x: f32, z: f32| matches!(l.fluren.decke(x, z), Decke::Feld | Decke::Wiese | Decke::Heide);
            if !offen(x, z) {
                continue;
            }
            // (which way the wood is, some steps off)
            let wald = (0..8).map(|q| { let w = q as f32 * 0.7854; (cos(w), sin(w)) }).find(|d| l.fluren.decke(x + 7.0 * d.0, z + 7.0 * d.1).wald() && l.fluren.decke(x + 16.0 * d.0, z + 16.0 * d.1).wald());
            let Some(d) = wald else { continue };
            if (1..12).all(|q| offen(x - 7.0 * q as f32 * d.0, z - 7.0 * q as f32 * d.1)) && frei(x, z, 5.0) && l.feld.neigung(x, z, 6.0) < 0.25 {
                hin(Flurart::Hochsitz, x, z, (-d.0, -d.1), 1.0);
            }
        }
    }
    for n in l.fluren.korb.kasten([kasten[0] - 5.0, kasten[1] - 5.0, kasten[2] + 5.0, kasten[3] + 5.0]) {
        let f = &l.fluren.felder[n as usize];
        let e = l.fluren.ecken(f);
        if e.len() < 3 {
            continue;
        }
        let g = geo::kasten(e);
        if g[0] > kasten[2] || g[2] < kasten[0] || g[1] > kasten[3] || g[3] < kasten[1] {
            continue;
        }
        let wurf = hash2(n as i32, 17, 0x6D1);
        let m = geo::schwerpunkt(e);
        // ---- bales on stubble, where the press let them go: along its ways
        if f.frucht == Frucht::Stoppel && unit(wurf, 0) < 0.65 {
            let (r, q) = (f.reihe, (-f.reihe.1, f.reihe.0));
            // (a dozen a hectare)
            let (je, breit) = (38.0f32, 21.0f32);
            let (u, v) = ((0.5 * (kasten[0] + kasten[2]) - m.0, 0.5 * (kasten[1] + kasten[3]) - m.1), 0.75 * seite);
            let (u, v) = ((u.0 * r.0 + u.1 * r.1, v), (u.0 * q.0 + u.1 * q.1, v));
            let von = |t: (f32, f32), je: f32| (((t.0 - t.1) / je) as i32 - 2, ((t.0 + t.1) / je) as i32 + 2);
            let ((a0, a1), (b0, b1)) = (von(u, je), von(v, breit));
            for a in a0..a1 {
                for b in b0..b1 {
                    let h = hash2(a, b, wurf);
                    let (p, s) = (a as f32 * je + 22.0 * unit(h, 0), b as f32 * breit + 1.5 * unit(h, 1));
                    let (x, z) = (m.0 + p * r.0 + s * q.0, m.1 + p * r.1 + s * q.1);
                    if innen(x, z) && crate::umriss::innen(e, x, z) && unit(h, 2) > 0.25 && frei(x, z, 2.5) {
                        let w = 6.28 * unit(h, 3);
                        hin(Flurart::Rundballen, x, z, (cos(w), sin(w)), 1.0);
                    }
                }
            }
        }
        // (between a corner and the middle, so far from the corner)
        let an_ecke = |j: usize, weit: f32| { let p = e[j % e.len()]; let (dx, dz) = (m.0 - p.0, m.1 - p.1); let l = sqrt(dx * dx + dz * dz).max(1.0); (p.0 + dx / l * weit, p.1 + dz / l * weit) };
        if f.frucht == Frucht::Weide {
            // ---- the pasture's gate, a trough by it, a rack with hay
            let j = tor(l, e);
            let (a, b) = (e[j], e[(j + 1) % e.len()]);
            let lang = sqrt((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1));
            let zahl = (lang / 3.0 + 0.5) as i32;
            if zahl > 5 {
                let r = ((b.0 - a.0) / lang, (b.1 - a.1) / lang);
                let t = ((zahl / 2) as f32 + 0.5) / zahl as f32;
                let (x, z) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                if innen(x, z) && frei(x, z, 0.6) {
                    hin(Flurart::Tor, x, z, r, lang / zahl as f32 / 3.0);
                }
            }
            let da = |x: f32, z: f32| innen(x, z) && crate::umriss::innen(e, x, z) && frei(x, z, 2.5);
            let p = an_ecke(1, 9.0);
            if unit(wurf, 2) < 0.55 && da(p.0, p.1) {
                hin(Flurart::Traenke, p.0, p.1, f.reihe, 1.0);
            }
            let w = 6.28 * unit(wurf, 4);
            let p = (m.0 + 9.0 * cos(w), m.1 + 9.0 * sin(w));
            if unit(wurf, 3) < 0.45 && da(p.0, p.1) {
                hin(Flurart::Raufe, p.0, p.1, (cos(w + 1.0), sin(w + 1.0)), 1.0);
            }
        }
    }
}

/// what lies low, and what stands in the fields: a scarecrow here and there, heaps of stones at a field's corner, hives by what flowers, fences round pastures
pub fn niedrige(l: &Landstrich, ecke: P, seite: f32, f: &mut dyn FnMut(Flurding)) {
    let (x0, z0) = ecke;
    let kasten = [x0, z0, x0 + seite, z0 + seite];
    let innen = |x: f32, z: f32| x >= kasten[0] && x < kasten[2] && z >= kasten[1] && z < kasten[3];
    let mut hin = |art: Flurart, x: f32, z: f32, hin: P, gross: f32| f(Flurding { art, x, z, hin, gross });
    for n in l.fluren.korb.kasten([kasten[0] - 3.0, kasten[1] - 3.0, kasten[2] + 3.0, kasten[3] + 3.0]) {
        let f = &l.fluren.felder[n as usize];
        let e = l.fluren.ecken(f);
        let g = geo::kasten(e);
        if g[0] > kasten[2] || g[2] < kasten[0] || g[1] > kasten[3] || g[3] < kasten[1] || am_platz(g[0], g[1]) {
            continue;
        }
        let wurf = hash2(n as i32, 17, 0x6D1);
        // (stones lie in poor, steep fields)
        if !matches!(f.frucht, Frucht::Wiese | Frucht::Weide | Frucht::Heide | Frucht::Moor) && !e.is_empty() && unit(wurf, 5) < 0.30 * (1.2 - l.landschaft.boden(e[0].0, e[0].1).guete).clamp(0.0, 1.0) {
            let (p, m) = (e[(wurf >> 9) as usize % e.len()], geo::schwerpunkt(e));
            let (dx, dz) = (m.0 - p.0, m.1 - p.1);
            let weit = 1.6 / sqrt(dx * dx + dz * dz).max(1.0);
            let (x, z) = (p.0 + dx * weit, p.1 + dz * weit);
            if innen(x, z) && frei(l, x, z, 1.8) && !l.fluren.decke(x, z).wald() {
                hin(Flurart::Lesehaufen, x, z, f.reihe, 0.7 + 0.6 * unit(wurf, 6));
            }
        }
        if matches!(f.frucht, Frucht::Raps | Frucht::Sonnenblumen | Frucht::Lavendel | Frucht::Obstwiese | Frucht::Klee) && e.len() > 2 && unit(wurf, 7) < 0.22 {
            // (beside the field, their fronts to it)
            let j = (wurf >> 5) as usize % e.len();
            let (a, b) = (e[j], e[(j + 1) % e.len()]);
            let (dx, dz) = (b.0 - a.0, b.1 - a.1);
            let lang = sqrt(dx * dx + dz * dz).max(1.0);
            let (mut nx, mut nz) = (-dz / lang, dx / lang);
            if geo::flaeche(e) > 0.0 {
                (nx, nz) = (-nx, -nz);
            }
            let (x, z) = (a.0 + 0.3 * dx + 0.9 * nx, a.1 + 0.3 * dz + 0.9 * nz);
            // (not in the neighbour's corn)
            let gras = l.fluren.feld(x, z).is_none_or(|q| q.zahl == 0 || matches!(q.frucht, Frucht::Wiese | Frucht::Weide | Frucht::Klee | Frucht::Brache | Frucht::Obstwiese));
            if lang > 20.0 && gras && innen(x, z) && frei(l, x, z, 1.5) && !l.fluren.decke(x, z).wald() {
                // (their fronts look along +z of the model: against the way out)
                hin(Flurart::Bienen, x, z, (-nz, nx), 1.0);
            }
        }
        if matches!(f.frucht, Frucht::Weizen | Frucht::Mais | Frucht::Kohl | Frucht::Kartoffeln | Frucht::Gerste) && unit(wurf, 1) < 0.05 {
            let m = geo::schwerpunkt(e);
            if innen(m.0, m.1) && frei(l, m.0, m.1, 4.0) {
                hin(Flurart::Scheuche, m.0, m.1, f.reihe, 1.12);
            }
        }
        if f.frucht == Frucht::Weide {
            let vorn = tor(l, e);
            for j in 0..e.len() {
                let (a, b) = (e[j], e[(j + 1) % e.len()]);
                let lang = sqrt((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1));
                let zahl = (lang / 3.0 + 0.5) as i32;
                let r = ((b.0 - a.0) / lang.max(0.1), (b.1 - a.1) / lang.max(0.1));
                for q in 0..zahl {
                    let t = (q as f32 + 0.5) / zahl as f32;
                    let (x, z) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                    // (a gap for the gate)
                    if innen(x, z) && !(j == vorn && (q - zahl / 2).abs() < 2) && frei(l, x, z, 0.6) {
                        hin(Flurart::Zaun, x, z, r, lang / zahl as f32 / 3.0);
                    }
                }
            }
        }
    }
}
