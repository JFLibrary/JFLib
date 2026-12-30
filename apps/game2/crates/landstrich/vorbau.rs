// vorbau -- what stands before a building or between its towers: the arch of a town gate, columns under a pediment, an arcade.  The picture draws it, the
// bodies stand where it says; both ask here.
//
//   torbogen     the wall with the passage between a gate's two towers
//   vorbau       columns or an arcade before a wing's wall
//   Klotz        a box of their bodies: over the house's floor

use alloc::vec::Vec;

use crate::kirchenbau::{bedeckt, wand, Form, Oeffnung, Wand};
use crate::math::sqrt;
use crate::typen::{merkmal, Dachform, Hausart, Trakt, P};

/// a box: its middle, along it, half its sides (along, across), from .. to
#[derive(Clone, Copy, Debug)]
pub struct Klotz {
    pub m: P,
    pub u: P,
    pub halb: [f32; 2],
    pub y: [f32; 2],
}

/// the wall between two towers with a passage through it
#[derive(Clone, Copy, Debug)]
pub struct Torbogen {
    /// its outer face: the middle, along it, out of the town
    pub wand: Wand,
    pub dick: f32,
    pub weg: Oeffnung,
    /// the walk on it
    pub oben: f32,
}

/// a town gate: two towers beside each other
pub fn torbogen(art: Hausart, t: &[Trakt]) -> Option<Torbogen> {
    if art != Hausart::Stadttor || t.len() < 2 || t.iter().any(|t| t.hat(merkmal::ZERSTOERT) || t.ab > 0.05) {
        return None;
    }
    let (a, b) = (&t[0], &t[1]);
    let d = (b.x - a.x, b.z - a.z);
    let l = sqrt(d.0 * d.0 + d.1 * d.1);
    let frei = 0.5 * (l - 0.5 * (a.breit + b.breit));
    if !(1.6..11.5).contains(&frei) {
        return None;
    }
    let dick = (0.52 * a.breit).min(3.2);
    let aus = a.hin;
    // (to the right as one stands before it)
    let mut u = (d.0 / l, d.1 / l);
    if u.0 * -aus.1 + u.1 * aus.0 > 0.0 {
        u = (-u.0, -u.1);
    }
    // (into a round tower's side)
    let halb = frei + if a.hat(merkmal::RUND) { 0.5 * a.breit - sqrt((0.25 * a.breit * a.breit - 0.25 * dick * dick).max(0.0)) + 0.25 } else { 0.05 };
    let weg = frei - 0.35;
    // (a flat arch over a broad street: as high as the towers leave it)
    let hoch = a.traufe().min(b.traufe());
    let k = ((hoch - 1.7 - 4.4) / weg).min(0.42);
    if weg >= 3.0 && k < 0.12 {
        return None;
    }
    let form = if weg < 3.0 { Form::Rund } else { Form::Flach(k) };
    let o = Oeffnung { x: 0.0, halb: weg, unten: 0.0, kaempfer: 4.4, form };
    let oben = o.scheitel() + 1.35;
    if oben > hoch - 0.3 {
        return None;
    }
    let m = (0.5 * (a.x + b.x) + 0.5 * dick * aus.0, 0.5 * (a.z + b.z) + 0.5 * dick * aus.1);
    Some(Torbogen { wand: Wand { m, u, aus, halb }, dick, weg: o, oben })
}

impl Torbogen {
    /// its two feet, the arch in steps, the wall over it: one drives through under it
    pub fn kloetze(&self) -> Vec<Klotz> {
        let w = &self.wand;
        let o = &self.weg;
        let mut v = Vec::new();
        let mut an = |x0: f32, x1: f32, y0: f32, y1: f32| v.push(Klotz { m: w.ort(0.5 * (x0 + x1), -0.5 * self.dick), u: w.u, halb: [0.5 * (x1 - x0), 0.5 * self.dick], y: [y0, y1] });
        an(-w.halb, -o.halb, -1.5, self.oben);
        an(o.halb, w.halb, -1.5, self.oben);
        an(-o.halb, o.halb, o.scheitel(), self.oben);
        // (the arch's shoulders)
        for s in [-1.0f32, 1.0] {
            let (a, b) = (0.72 * o.halb, o.halb);
            an((s * a).min(s * b), (s * a).max(s * b), o.kaempfer + 0.70 * o.stich(), o.scheitel());
        }
        v
    }
}

/// columns before a wall, a beam and a pediment on them
#[derive(Clone, Debug)]
pub struct Saeulen {
    pub wand: Wand,
    /// their axes along the wall
    pub x: Vec<f32>,
    /// how far before it they stand, their radius
    pub vor: f32,
    pub r: f32,
    /// their height, the beam's, the pediment's; half the beam's length
    pub hoch: f32,
    pub balken: f32,
    pub giebel: f32,
    pub halb: f32,
}

/// pillars and arches before a wall
#[derive(Clone, Copy, Debug)]
pub struct Laube {
    pub wand: Wand,
    pub felder: usize,
    /// half its length, how far its front stands out, half a pillar
    pub halb: f32,
    pub vor: f32,
    pub pfeiler: f32,
    pub bogen: Oeffnung,
    /// its floor above; a balcony (else a roof that leans on the wall, so high there)
    pub oben: f32,
    pub balkon: bool,
    pub dach: f32,
}

#[derive(Clone, Debug)]
pub enum Vorbau {
    Saeulen(Saeulen),
    Laube(Laube),
}

/// what a wing with merkmal::ARKADE has before it
pub fn vorbau(art: Hausart, t: &[Trakt], i: usize) -> Option<Vorbau> {
    let x = &t[i];
    if !x.hat(merkmal::ARKADE) || x.hat(merkmal::ZERSTOERT) || x.ab > 0.05 || x.hat(merkmal::RUND) {
        return None;
    }
    let hoch = x.traufe();
    let frei = |w: &Wand, d: f32| [-0.45f32, 0.0, 0.45].iter().all(|k| bedeckt(t, i, w.ort(2.0 * k * w.halb, d)) < 0.5);
    if matches!(art, Hausart::Museum | Hausart::Theater) {
        let w = wand(x, 0);
        if !frei(&w, 1.0) || hoch < 4.2 || x.breit < 8.0 {
            return None;
        }
        // (a gable to the front: its whole breadth; else the middle of it)
        let ganz = x.dach == Dachform::Sattel && !x.laengs && x.breit < 22.0;
        let halb = if ganz { w.halb + 0.12 } else { (0.26 * x.breit).clamp(4.0, 9.0) };
        let balken = (0.13 * hoch).clamp(0.6, 1.35);
        let r = (hoch - balken) / 18.5;
        let zahl = ((2.0 * (halb - 1.3 * r) / (6.4 * r)) as usize).clamp(3, 9) / 2 * 2 + 1;
        let weit = 2.0 * (halb - 1.35 * r);
        let achsen = (0..=zahl).map(|k| -0.5 * weit + weit * k as f32 / zahl as f32).collect();
        let giebel = if ganz { x.dachhoch * (halb + 0.35) / (w.halb + 0.35) } else { 0.36 * halb };
        return Some(Vorbau::Saeulen(Saeulen { wand: w, x: achsen, vor: 5.2 * r, r, hoch: hoch - balken, balken, giebel, halb }));
    }
    // ---- an arcade: a town hall's before its door, a cloister's round its court
    let hof = matches!(art, Hausart::Kloster | Hausart::Universitaet | Hausart::Schule | Hausart::Hotel);
    let (n, w) = if hof {
        // (towards the others)
        let zahl = t.iter().filter(|q| q.ab < 0.05).count().max(1) as f32;
        let m = t.iter().filter(|q| q.ab < 0.05).fold((0.0f32, 0.0f32), |s, q| (s.0 + q.x / zahl, s.1 + q.z / zahl));
        let zu = |w: &Wand| (m.0 - w.m.0) * w.aus.0 + (m.1 - w.m.1) * w.aus.1;
        (0..4).map(|n| (n, wand(x, n))).filter(|q| q.1.halb > 3.0).max_by(|a, b| zu(&a.1).total_cmp(&zu(&b.1)))?
    } else {
        (0, wand(x, 0))
    };
    let _ = n;
    if x.geschosse < 2 && hoch < 3.6 {
        return None;
    }
    let vor = if hof { 2.6 } else { 2.3 };
    // (as much of the wall as stands free)
    let mut halb = w.halb - 0.05;
    if hof {
        while halb > 3.0 && [-1.0f32, 1.0].iter().any(|s| bedeckt(t, i, w.ort(s * halb, 0.5 * vor)) > 0.5) {
            halb -= 0.5;
        }
    } else {
        halb = halb.min(9.0);
    }
    if halb < 2.4 || !frei(&Wand { halb: 0.9 * halb, ..w }, 0.8) {
        return None;
    }
    let stock = if x.geschosse > 1 { x.hoch } else { hoch };
    let felder = ((2.0 * halb / 3.3) as usize).max(1) | (!hof) as usize;
    let je = 2.0 * halb / felder as f32;
    let pfeiler = 0.30f32;
    let bh = 0.5 * je - pfeiler;
    let scheitel = (stock - 0.55).min(3.6);
    let form = if bh > scheitel - 1.9 { Form::Flach(((scheitel - 1.9) / bh).max(0.15)) } else { Form::Rund };
    let o = Oeffnung { x: 0.0, halb: bh, unten: 0.0, kaempfer: 0.0, form };
    let o = Oeffnung { kaempfer: scheitel - o.stich(), ..o };
    Some(Vorbau::Laube(Laube { wand: w, felder, halb, vor, pfeiler, bogen: o, oben: scheitel + 0.40, balkon: !hof, dach: (scheitel + 1.45).min(stock + 0.75) }))
}

impl Vorbau {
    pub fn kloetze(&self) -> Vec<Klotz> {
        let mut v = Vec::new();
        match self {
            Vorbau::Saeulen(s) => {
                let w = &s.wand;
                let tief = s.vor + 1.5 * s.r;
                v.push(Klotz { m: w.ort(0.0, 0.5 * tief), u: w.u, halb: [s.halb + 0.2, 0.5 * tief + 0.1], y: [-1.5, 0.0] });
                v.extend(s.x.iter().map(|x| Klotz { m: w.ort(*x, s.vor), u: w.u, halb: [0.9 * s.r, 0.9 * s.r], y: [0.0, s.hoch] }));
                v.push(Klotz { m: w.ort(0.0, 0.5 * tief), u: w.u, halb: [s.halb, 0.5 * tief], y: [s.hoch, s.hoch + s.balken] });
            }
            Vorbau::Laube(l) => {
                let w = &l.wand;
                let je = 2.0 * l.halb / l.felder as f32;
                v.extend((0..=l.felder).map(|i| {
                    let x = (-l.halb + je * i as f32).max(-l.halb + 0.5 * l.pfeiler).min(l.halb - 0.5 * l.pfeiler);
                    Klotz { m: w.ort(x, l.vor - 0.25), u: w.u, halb: [l.pfeiler, 0.25], y: [-1.5, l.oben] }
                }));
                v.push(Klotz { m: w.ort(0.0, 0.5 * l.vor), u: w.u, halb: [l.halb, 0.5 * l.vor], y: [l.oben - 0.3, l.oben] });
                v.push(Klotz { m: w.ort(0.0, 0.5 * l.vor), u: w.u, halb: [l.halb, 0.5 * l.vor], y: [-1.5, 0.0] });
                // (steps up to its middle)
                if l.balkon {
                    v.push(Klotz { m: w.ort(0.0, l.vor + 0.25), u: w.u, halb: [l.bogen.halb + 0.3, 0.45], y: [-1.5, -0.28] });
                }
            }
        }
        v
    }
}
