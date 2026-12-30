//! All roads and streets as one net: what the region laid (netz.rs) and what each place planned (siedlung), cut into edges at every junction.
//! Whoever draws a road, drives on it, puts something beside it or paints it on a map asks here, so that all of them mean the same.
//!
//!   Kante    from one junction to the next: its middle, its cross-section, its surface; where its own strip begins and ends (`ab`)
//!   Knoten   where edges meet: a crossing, a mouth, an end where one turns
//!   form     a junction as surfaces: one closed carriageway with round corners, the pavement or the verge round it
//!   bauen    how the net is put together from both
//!   sohle    the streets' heights; the ground that fits them
//!   route    the way from one place to another, the line one drives
//!   huelle   does the largest vehicle get along every street and round every junction
//!   kurven   what a long lorry that keeps to its lane would brush in a bend steps back
//!   fusswege no footpath ends in the middle of a lawn
//!   raeumen  what would stand in a way is taken out of it: walls and fences, trees, things; the tracks between the fields end at roads
//!   pruefen  what must hold
//!
//! Points are about `um` (a place's middle; the region's own ways: 0), so that f32 stays fine enough everywhere.  "Right" is innen of the way the
//! points run (x east, z south: to the right as one goes).

pub mod anbindung;
pub mod bauen;
pub mod form;
pub mod fusswege;
pub mod pruefen;
pub mod geraet;
pub mod kurven;
pub mod huelle;
pub mod raeumen;
pub mod schilder;
pub mod schlepp;
mod route;
mod sohle;

use crate::noise::sqrt_fast;
use crate::siedlung::geo::*;
use crate::typen::{Gassenart, Klasse, P};
use crate::Verzeichnis;
use alloc::vec::Vec;

pub use form::Form;

/// so far a surface that lies on the ground lies over it; so high a kerb is over its carriageway (m)
pub const HUB: f32 = crate::bruecken::GASSENHUB;
pub const BORD: f32 = 0.12;
/// so high where one drives or walks over it
pub const TIEF: f32 = 0.025;
pub const KEINER: u32 = u32::MAX;

/// what a way is made of
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[repr(u8)]
pub enum Art {
    Autobahn,
    Haupt,
    Neben,
    Rampe,
    Weg,
    Feldweg,
    Waldweg,
    /// streets: asphalt with lines painted on it, without; stones, cobbles, slabs, gravel, earth
    Strich,
    Asphalt,
    Pflaster,
    Kopfstein,
    Platten,
    Kies,
    Erde,
}

impl Art {
    /// of stones that somebody has laid
    pub fn gepflastert(self) -> bool {
        matches!(self, Art::Pflaster | Art::Kopfstein | Art::Platten)
    }

    /// nothing but what lies there
    pub fn lose(self) -> bool {
        matches!(self, Art::Feldweg | Art::Waldweg | Art::Kies | Art::Erde)
    }
}

/// how a way is cut across: from its middle to each side
/// a lane for those who turn left is so long (m)
pub const SPUR: f32 = 44.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Profil {
    /// half its carriageway, with what stands at its kerbs
    pub halb: f32,
    /// a pavement (`bord`: behind a kerb), else a verge
    pub seite: f32,
    pub bord: bool,
    /// of the pavement a strip of green at the kerb; half a strip of green in its middle
    pub gruen: f32,
    pub mitte: f32,
    /// strips for parked cars inside of the carriageway: right, left
    pub parken: [f32; 2],
}

#[derive(Clone, Debug)]
pub struct Kante {
    pub um: P,
    pub punkte: Vec<P>,
    /// its surface at each point; empty: it lies on the ground (HUB over it); NAN: there it does
    pub y: Vec<f32>,
    /// how far along it each point is
    pub s: Vec<f32>,
    pub profil: Profil,
    pub art: Art,
    /// of the region's; of a place's streets
    pub klasse: Option<Klasse>,
    pub gasse: Option<Gassenart>,
    /// who goes first where two meet: the smaller
    pub rang: u8,
    /// of which place (KEINER: the region's), which of its Bestand::gassen or of Netz::strassen, how far along that it begins
    pub ort: u32,
    pub nr: u32,
    pub anfang: f32,
    /// the junctions at its two ends (KEINER: none)
    pub knoten: [u32; 2],
    /// its own surface begins so far from its first, ends so far before its last point: there the junctions' lie
    pub ab: [f32; 2],
    /// where it goes on in another one: half as wide, its sides so wide there; which way across
    pub ende: [Option<[f32; 2]>; 2],
    pub quer: [Option<P>; 2],
    /// it begins, it ends as a wedge so long, edge to edge with a motorway
    pub keil: [f32; 2],
    /// from .. to on a bridge or in a tunnel
    pub hoch: Vec<[f32; 2]>,
    /// that of it in tunnels: there is a hill over it
    pub unter: Vec<[f32; 2]>,
    /// drives and paths that meet it
    pub quert: Vec<Quert>,
    /// where its right, its left side has neither verge nor pavement: a slip road lies there, edge to edge
    pub offen: [Vec<[f32; 2]>; 2],
    /// where those on foot cross on a painted way (from .. to)
    pub zebra: Vec<[f32; 2]>,
    /// before the junction at its beginning, at its end the green in its middle gives way to a lane for those who turn left
    pub spur: [bool; 2],
    /// so far beside it the ground follows it (m; a street that climbs to its bridge farther than others: sohle.rs)
    pub weit: f32,
    /// where it crosses rails on one level
    pub bahn: Vec<Bahnstelle>,
    /// a bridge on it was blown up: nobody gets over
    pub gesperrt: bool,
    /// (a place's street) it carries a road of the region of that class through the place, or to its middle
    pub durch: Option<Klasse>,
}

/// Where a way crosses the railway on one level.  From `von` to `bis` its own surface, its kerbs, its paint are not there: what lies in their place is the
/// crossing's own, slabs beside and between the rails and the way's surface cut straight along them
#[derive(Clone, Copy, Debug)]
pub struct Bahnstelle {
    pub s: f32,
    pub von: f32,
    pub bis: f32,
    /// which way the rails run
    pub gleis: P,
    /// how high the surface lies: flush with the rails' heads
    pub y: f32,
    /// so much the rails climb there with each metre along `gleis`
    pub steigt: f32,
    /// two tracks: how far each may lie beside the line's middle (0: one)
    pub neben: f32,
    /// it goes with another beside it, or it is a yard's: no barrier of its own
    pub folgt: bool,
    /// so much farther out lies the last of the tracks that go with it, before it and behind it along the way: line and barrier stand before that one
    pub vor: [f32; 2],
}

/// from a track's middle to the edge of the slabs beside it
pub const PLATTENRAND: f32 = 1.55;

impl Wegenetz {
    /// how far a place is from the side of the nearest of the places' bridges (looked for near by; f32::MAX: none)
    pub fn brueckenrand(&self, p: P) -> f32 {
        self.bruecken.iter().filter(|b| { let (a, e) = (b.linie[0].0, b.linie[b.linie.len() - 1].0); let r = abstand(a, e) + b.halb + 8.0; abstand(p, a) < r && abstand(p, e) < r }).map(|b| {
            let l: Vec<P> = b.linie.iter().map(|q| q.0).collect();
            an_linie(&l, p).0 - b.halb
        }).fold(f32::MAX, f32::min)
    }
}

impl Bahnstelle {
    /// the sine of the angle between way and rails; how far along the way the rails' line runs for each metre to its right
    pub fn schraeg(&self, hin: P) -> (f32, f32) {
        let s = (hin.0 * self.gleis.1 - hin.1 * self.gleis.0).abs().max(0.5);
        let c = hin.0 * self.gleis.0 + hin.1 * self.gleis.1;
        // (its right hand)
        let q = -hin.1 * self.gleis.0 + hin.0 * self.gleis.1;
        (s, if q.abs() < 0.1 { 0.0 } else { (c / q).clamp(-1.7, 1.7) })
    }

    /// how far before the rails' middle the barrier of a way so wide (half) stands: its boom keeps clear of a train
    pub fn schranke(&self, hin: P, halb: f32) -> f32 {
        let (s, _) = self.schraeg(hin);
        (self.neben + 3.2 + (halb + 0.9) * crate::math::sqrt((1.0 - s * s).max(0.0))) / s
    }
}

/// a drive or a path meets a street that goes on
#[derive(Clone, Copy, Debug)]
pub struct Quert {
    pub s: f32,
    pub halb: f32,
    pub rechts: bool,
    pub kante: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Knotenart {
    /// two ways of different kinds go on in each other
    Uebergang,
    /// one ends on another; more meet
    Einmuendung,
    Kreuzung,
    Kreisverkehr,
    /// a drive or a path comes to a street that goes on (Knoten::auf)
    Ueberweg,
    /// a street ends: there one can turn
    Wende,
    /// a drive, a path, a track ends
    Ende,
}

/// an edge as it leaves a junction
#[derive(Clone, Copy, Debug)]
pub struct Arm {
    pub kante: u32,
    /// it is the edge's last point that lies here
    pub hinten: bool,
    /// it is part of the junction's carriageway (a drive or a path that comes to a street ends at its edge)
    pub mit: bool,
}

#[derive(Clone, Debug)]
pub struct Knoten {
    pub um: P,
    pub p: P,
    /// NAN: on the ground
    pub y: f32,
    pub art: Knotenart,
    /// the edge it lies on, whose own surface goes on over it (KEINER: none)
    pub auf: u32,
    /// a roundabout's island: half as wide (0: none)
    pub insel: f32,
    /// lights rule who goes
    pub ampel: bool,
    /// clockwise as one sees them on the map (their angles grow)
    pub arme: Vec<Arm>,
    /// all of it lies within so many metres
    pub r: f32,
    /// its corners: from which of Wegenetz::punkte on, how many (form.rs)
    erster: u32,
    zahl: u16,
    /// its carriageway's triangles: from which of Wegenetz::drei on, how many (none: it is level, or on the ground)
    drei: (u32, u16),
}

crate::ablage::ablegbar!(Knoten { um, p, y, art, auf, insel, ampel, arme, r, erster, zahl, drei });

#[derive(Clone, Debug, Default)]
pub struct Wegenetz {
    pub kanten: Vec<Kante>,
    pub knoten: Vec<Knoten>,
    /// the junctions' outlines: for each corner how many points along the kerb, that many behind the pavement
    punkte: Vec<[f32; 3]>,
    ecken: Vec<u16>,
    /// the edges' pieces (edge, its end's point) and where they lie; the junctions
    pub stuecke: Vec<(u32, u32)>,
    pub korb: Verzeichnis,
    pub knotenkorb: Verzeichnis,
    /// between a motorway and a slip road that parts from it: paved ground, from edge to edge (region's coordinates, heights)
    pub zwickel: Vec<Vec<[(P, f32); 2]>>,
    /// the bridges of the places' streets with their heights
    pub bruecken: Vec<crate::typen::Bruecke>,
    drei: Vec<[[f32; 3]; 3]>,
    /// the pieces of streets the ground is made to fit, where they lie
    sohlen: Vec<(u32, u32)>,
    sohlenkorb: Verzeichnis,
}

crate::ablage::ablegbar!(Wegenetz { kanten, knoten, punkte, ecken, stuecke, korb, knotenkorb, zwickel, bruecken, drei, sohlen, sohlenkorb });

/// what a place of the net's surfaces is
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Streifen {
    Fahrbahn,
    /// a strip for parked cars
    Parken,
    /// green between two carriageways, at a kerb
    Mittelgruen,
    Gruen,
    Gehweg,
    /// a country road's verge
    Bankett,
}

#[derive(Clone, Copy, Debug)]
pub struct Stelle {
    pub was: Streifen,
    pub art: Art,
    /// of Wegenetz::kanten (KEINER: a junction's), of Wegenetz::knoten
    pub kante: u32,
    pub knoten: u32,
    /// the surface there; NAN: `hoch` over the ground
    pub y: f32,
    pub hoch: f32,
    /// how far the carriageway's edge is (> 0: outside of it)
    pub rand: f32,
}

impl Kante {
    pub fn lang(&self) -> f32 {
        self.s[self.s.len() - 1]
    }

    /// the piece a length lies on (its end's number), the share of it
    pub fn stelle(&self, s: f32) -> (usize, f32) {
        let i = self.s.partition_point(|v| *v < s).clamp(1, self.s.len() - 1);
        let l = self.s[i] - self.s[i - 1];
        (i, if l > 1e-6 { ((s - self.s[i - 1]) / l).clamp(0.0, 1.0) } else { 0.0 })
    }

    /// to its right at a point, so long that a strip keeps its width in a bend
    pub fn rechts(&self, i: usize) -> P {
        let p = &self.punkte;
        let n = p.len();
        if i == 0 && let Some(q) = self.quer[0] {
            return q;
        }
        if i == n - 1 && let Some(q) = self.quer[1] {
            return q;
        }
        let a = if i > 0 { einheit(minus(p[i], p[i - 1])) } else { einheit(minus(p[1], p[0])) };
        let b = if i + 1 < n { einheit(minus(p[i + 1], p[i])) } else { a };
        let m = einheit(plus(a, b));
        mal(innen(m), 1.0 / skalar(m, a).clamp(0.6, 1.0))
    }

    /// a place on it, `ab` m to the right of its middle (about `um`)
    pub fn ort(&self, s: f32, ab: f32) -> P {
        let (i, t) = self.stelle(s);
        self.ort_in(i, t, ab)
    }

    pub fn ort_in(&self, i: usize, t: f32, ab: f32) -> P {
        let m = mi(self.punkte[i - 1], self.punkte[i], t);
        if ab == 0.0 { m } else { hin(m, mi(self.rechts(i - 1), self.rechts(i), t), ab) }
    }

    pub fn hoehe(&self, s: f32) -> f32 {
        if self.y.is_empty() {
            return f32::NAN;
        }
        let (i, t) = self.stelle(s);
        self.y[i - 1] + (self.y[i] - self.y[i - 1]) * t
    }

    /// how high its surface lies at a place, `ab` to the right of its middle: across a railway that climbs it climbs with the rails, from edge to edge
    pub fn flaeche(&self, s: f32, ab: f32) -> f32 {
        if self.bahn.is_empty() { self.hoehe(s) } else { self.auf_bahn(s, ab).unwrap_or(self.hoehe(s)) }
    }

    /// that on and beside a railway's slabs (None: elsewhere): right before a bridge the street itself may lie lower than they do
    fn auf_bahn(&self, s: f32, ab: f32) -> Option<f32> {
        let mut neben = None;
        for b in self.bahn.iter().filter(|b| (s - b.s).abs() < 60.0) {
            let hin = self.richtung(b.s);
            let (sinus, cot) = b.schraeg(hin);
            let rechts = (-hin.1, hin.0);
            let auf = |s: f32| b.y + b.steigt * ((s - b.s) * skalar(hin, b.gleis) + ab * skalar(rechts, b.gleis));
            let (d, rand) = (s - b.s - ab * cot, (b.neben + PLATTENRAND) / sinus);
            // (its slabs lie there even where another railway's crossing begins in the way's middle)
            if d.abs() <= rand {
                return Some(auf(s));
            }
            if s > b.von && s < b.bis {
                // (from the way's own height at the crossing's end to the slabs' edge)
                let (y, (ende, platte)) = (self.hoehe(s), if d < 0.0 { (b.von, b.s + ab * cot - rand) } else { (b.bis, b.s + ab * cot + rand) });
                let t = if (platte - ende).abs() < 0.05 { 1.0 } else { ((s - ende) / (platte - ende)).clamp(0.0, 1.0) };
                neben = Some(if y.is_nan() { auf(s) } else { y + (auf(platte) - y) * t });
            }
        }
        neben
    }

    pub fn richtung(&self, s: f32) -> P {
        let (i, _) = self.stelle(s);
        einheit(minus(self.punkte[i], self.punkte[i - 1]))
    }

    /// half its carriageway and a side there: towards an end where it goes on in another it becomes as wide as that one
    pub fn breite(&self, s: f32) -> [f32; 2] {
        let mut b = [self.profil.halb, self.profil.seite];
        let lang = self.lang();
        for (e, k, d) in [(self.ende[0], self.keil[0], s), (self.ende[1], self.keil[1], lang - s)] {
            let d = d.max(0.0);
            let ueber = 22.0f32.min(0.5 * lang);
            if let Some(e) = e && d < ueber {
                let t = d / ueber;
                b = [e[0] + (b[0] - e[0]) * t, e[1] + (b[1] - e[1]) * t];
            }
            if d < k {
                b[0] = b[0].min(self.profil.halb * d / k);
            }
        }
        b
    }

    /// from its middle to behind its side, where it is widest
    pub fn breit(&self) -> f32 {
        let e = |e: Option<[f32; 2]>| e.map_or(0.0, |e| e[0] + e[1]);
        (self.profil.halb + self.profil.seite).max(e(self.ende[0])).max(e(self.ende[1]))
    }

    /// how high the kerb is over the carriageway at s on a side: low where a drive, a path or a painted way comes
    pub fn bord_hoch(&self, s: f32, rechts: bool) -> f32 {
        if !self.profil.bord {
            return 0.0;
        }
        let mut h = BORD;
        for q in &self.quert {
            if q.rechts == rechts {
                h = h.min(TIEF + (BORD - TIEF) * (((s - q.s).abs() - q.halb - 0.3) / 0.9).clamp(0.0, 1.0));
            }
        }
        for b in &self.bahn {
            h = h.min(BORD * ((b.von - s).max(s - b.bis) / 0.9).clamp(0.0, 1.0));
        }
        for z in &self.zebra {
            h = h.min(TIEF + (BORD - TIEF) * ((z[0] - s).max(s - z[1]) / 0.9).clamp(0.0, 1.0));
        }
        h
    }

    /// from where to where cars may be parked in its lanes for them: none right at a junction, where those on foot cross, at rails, on a bridge and before it (who
    /// comes to its head round a bend needs the whole breadth)
    pub fn parkstreifen(&self) -> Vec<[f32; 2]> {
        const FREI: f32 = 5.0;
        const KOPF: f32 = 16.0;
        if self.profil.parken[0].max(self.profil.parken[1]) < 0.1 {
            return Vec::new();
        }
        let mut zu: Vec<[f32; 2]> = self.zebra.iter().map(|z| [z[0] - 1.2, z[1] + 1.2]).chain(self.bahn.iter().map(|b| [b.von - FREI, b.bis + FREI])).chain(self.hoch.iter().map(|h| [h[0] - KOPF, h[1] + KOPF])).collect();
        zu.push([self.lang() - self.ab[1] - FREI, f32::MAX]);
        zu.sort_unstable_by(|a, b| a[0].total_cmp(&b[0]));
        let (mut s, mut v) = (self.ab[0] + FREI, Vec::new());
        for z in zu {
            if z[0] - s > 6.0 {
                v.push([s, z[0]]);
            }
            s = s.max(z[1]);
        }
        v
    }

    /// from where to where green stands in its middle
    pub fn gruen(&self) -> [f32; 2] {
        let vor = |e: usize| self.ab[e] + if self.spur[e] { SPUR } else { 5.0 };
        [vor(0), self.lang() - vor(1)]
    }

    pub fn oben(&self, s: f32) -> bool {
        self.hoch.iter().any(|h| s > h[0] && s < h[1])
    }

    /// a street for wheels (no drive, no path)
    pub fn strasse(&self) -> bool {
        self.gasse.is_none_or(|g| g <= Gassenart::Gasse)
    }

    /// what lies `ab` m to the right of its middle at s: only where its own surface is
    pub fn quer_was(&self, s: f32, ab: f32) -> Option<(Streifen, f32)> {
        let b = self.breite(s);
        let (a, seite) = (ab.abs(), usize::from(ab < 0.0));
        if a > b[0] + b[1] {
            return None;
        }
        let bord = self.bord_hoch(s, seite == 0);
        let innen_s = { let g = self.gruen(); s > g[0] && s < g[1] };
        Some(if a <= b[0] {
            if a < self.profil.mitte && innen_s {
                (Streifen::Mittelgruen, BORD)
            } else if a > b[0] - self.profil.parken[seite] && self.parkstreifen().iter().any(|p| s > p[0] && s < p[1]) {
                (Streifen::Parken, 0.0)
            } else {
                (Streifen::Fahrbahn, 0.0)
            }
        } else if self.profil.bord {
            (if a < b[0] + self.profil.gruen { Streifen::Gruen } else { Streifen::Gehweg }, bord)
        } else {
            if self.offen[seite].iter().any(|o| s > o[0] && s < o[1]) {
                return None;
            }
            (Streifen::Bankett, 0.0)
        })
    }
}

impl Wegenetz {
    /// an edge as an arm of a junction: how long
    pub fn arm(&self, a: &Arm) -> form::Blick<'_> {
        form::Blick { k: &self.kanten[a.kante as usize], hinten: a.hinten }
    }

    /// a junction's surfaces
    pub fn form(&self, k: usize) -> Form<'_> {
        let kn = &self.knoten[k];
        Form { kn, ecken: &self.ecken[kn.erster as usize..kn.erster as usize + kn.zahl as usize], punkte: &self.punkte[self.punkt_ab(k)..], drei: &self.drei[kn.drei.0 as usize..kn.drei.0 as usize + kn.drei.1 as usize] }
    }

    fn punkt_ab(&self, k: usize) -> usize {
        // (each junction's corners begin with the number of its first point, in two halves)
        let e = self.knoten[k].erster as usize;
        if self.knoten[k].zahl == 0 { 0 } else { (self.ecken[e - 2] as usize) << 16 | self.ecken[e - 1] as usize }
    }

    /// who goes through a junction: two of its arms (of the best kind, the straightest); nobody through a roundabout
    pub fn durch(&self, k: usize) -> Option<(usize, usize)> {
        let kn = &self.knoten[k];
        if kn.insel > 0.0 {
            return None;
        }
        let mut best = (f32::MAX, None);
        for i in 0..kn.arme.len() {
            for j in i + 1..kn.arme.len() {
                if !kn.arme[i].mit || !kn.arme[j].mit {
                    continue;
                }
                let (a, b) = (self.arm(&kn.arme[i]), self.arm(&kn.arme[j]));
                let c = skalar(a.weg(), b.weg());
                if c > -0.5 {
                    continue;
                }
                let w = 10.0 * a.k.rang.max(b.k.rang) as f32 + 6.0 * c - 0.4 * (a.k.profil.halb + b.k.profil.halb);
                if w < best.0 {
                    best = (w, Some((i, j)));
                }
            }
        }
        best.1
    }

    /// what a junction is paved with: as the street that goes through; where two meet that differ as the best of them (asphalt before stones, stones before
    /// earth)
    pub fn belag(&self, k: usize) -> Art {
        let kn = &self.knoten[k];
        let durch = self.durch(k).map(|(i, j)| (self.arm(&kn.arme[i]).k.art, self.arm(&kn.arme[j]).k.art)).filter(|a| a.0.gepflastert() == a.1.gepflastert() && !a.0.lose() && !a.1.lose()).map(|a| a.0.min(a.1));
        durch.unwrap_or_else(|| kn.arme.iter().filter(|a| a.mit).map(|a| &self.kanten[a.kante as usize]).min_by_key(|k| (k.rang, k.art)).map_or(Art::Asphalt, |k| k.art))
    }

    /// the net's surfaces over a square of n x n places, je m apart, the first at (x, z): for each its height (NAN: on the ground) and so high over
    /// that or the ground (NAN: no road there)
    pub fn feld(&self, x: f32, z: f32, je: f32, n: usize) -> Vec<(f32, f32)> {
        let mut out = alloc::vec![(f32::NAN, f32::NAN); n * n];
        let mut rang = alloc::vec![(u8::MAX, f32::MAX); n * n];
        let weit = je * (n - 1) as f32;
        let k = [x, z, x + weit, z + weit];
        let von_bis = |a: f32, b: f32, o: f32| (((a - o) / je).max(0.0) as usize, (((b - o) / je).max(-1.0) + 1.0) as usize);
        for nr in self.knotenkorb.kasten(k) {
            let kn = &self.knoten[nr as usize];
            let m = (kn.um.0 + kn.p.0, kn.um.1 + kn.p.1);
            if kn.zahl == 0 || m.0 + kn.r < k[0] || m.0 - kn.r > k[2] || m.1 + kn.r < k[1] || m.1 - kn.r > k[3] {
                continue;
            }
            let f = self.form(nr as usize);
            let (x0, x1) = von_bis(m.0 - kn.r, m.0 + kn.r, x);
            let (z0, z1) = von_bis(m.1 - kn.r, m.1 + kn.r, z);
            for b in z0..z1.min(n - 1) + 1 {
                for a in x0..x1.min(n - 1) + 1 {
                    if let Some((was, y, hoch, rand)) = f.an((x + a as f32 * je - m.0, z + b as f32 * je - m.1)) && (was as u8, rand) < rang[b * n + a] {
                        rang[b * n + a] = (was as u8, rand);
                        out[b * n + a] = (y, hoch);
                    }
                }
            }
        }
        // (of an edge's pieces the nearest counts: edge by edge)
        let mut stuecke: Vec<(u32, u32)> = self.korb.kasten(k).into_iter().map(|t| self.stuecke[t as usize]).collect();
        stuecke.sort_unstable();
        let mut nah: Vec<(f32, f32, f32)> = alloc::vec![(f32::MAX, 0.0, 0.0); n * n];
        let mut i = 0;
        while i < stuecke.len() {
            let kante = stuecke[i].0;
            let e = &self.kanten[kante as usize];
            let r = e.breit();
            let mut punkte: Vec<usize> = Vec::new();
            while i < stuecke.len() && stuecke[i].0 == kante {
                let q = stuecke[i].1 as usize;
                i += 1;
                let (a, b) = (plus(e.punkte[q - 1], e.um), plus(e.punkte[q], e.um));
                let (x0, x1) = von_bis(a.0.min(b.0) - r, a.0.max(b.0) + r, x);
                let (z0, z1) = von_bis(a.1.min(b.1) - r, a.1.max(b.1) + r, z);
                if a.0.max(b.0) + r < k[0] || a.1.max(b.1) + r < k[1] {
                    continue;
                }
                for v in z0..z1.min(n - 1) + 1 {
                    for u in x0..x1.min(n - 1) + 1 {
                        let p = (x + u as f32 * je, z + v as f32 * je);
                        let (d, t) = lot(p, a, b);
                        let o = v * n + u;
                        if d < nah[o].0 && d < r * r {
                            if nah[o].0 == f32::MAX {
                                punkte.push(o);
                            }
                            let ab = sqrt_fast(d) * if kreuz(minus(b, a), minus(p, a)) > 0.0 { 1.0 } else { -1.0 };
                            nah[o] = (d, e.s[q - 1] + (e.s[q] - e.s[q - 1]) * t, ab);
                        }
                    }
                }
            }
            for o in punkte {
                let (_, s, ab) = core::mem::replace(&mut nah[o], (f32::MAX, 0.0, 0.0));
                if s < e.ab[0] || s > e.lang() - e.ab[1] || e.oben(s) {
                    continue;
                }
                let Some((was, hoch)) = e.quer_was(s, ab) else { continue };
                let rand = ab.abs() - e.breite(s)[0];
                if (was as u8, rand) < rang[o] {
                    rang[o] = (was as u8, rand);
                    out[o] = (e.flaeche(s, ab), hoch);
                }
            }
        }
        out
    }

    /// what of the net lies at a place of the region
    pub fn an(&self, x: f32, z: f32) -> Option<Stelle> {
        let mut best: Option<Stelle> = None;
        let mut besser = |n: Stelle| if best.is_none_or(|b| (n.was, n.rand) < (b.was, b.rand)) { best = Some(n) };
        for &n in self.knotenkorb.an(x, z) {
            let kn = &self.knoten[n as usize];
            let q = (x - kn.um.0 - kn.p.0, z - kn.um.1 - kn.p.1);
            if kn.zahl == 0 || q.0 * q.0 + q.1 * q.1 > kn.r * kn.r {
                continue;
            }
            if let Some((was, y, hoch, rand)) = self.form(n as usize).an(q) {
                let art = kn.arme.iter().map(|a| self.kanten[a.kante as usize].art).min().unwrap_or(Art::Asphalt);
                besser(Stelle { was, art, kante: KEINER, knoten: n, y, hoch, rand });
            }
        }
        // (of each edge the piece that is nearest)
        let mut nah: Vec<(u32, u32, f32, f32)> = Vec::new();
        for &t in self.korb.an(x, z) {
            let (n, i) = self.stuecke[t as usize];
            let k = &self.kanten[n as usize];
            let (d, t) = lot((x - k.um.0, z - k.um.1), k.punkte[i as usize - 1], k.punkte[i as usize]);
            match nah.iter_mut().find(|e| e.0 == n) {
                Some(e) => if d < e.2 { *e = (n, i, d, t) },
                None => nah.push((n, i, d, t)),
            }
        }
        for (n, i, d, t) in nah {
            let k = &self.kanten[n as usize];
            let i = i as usize;
            let q = (x - k.um.0, z - k.um.1);
            let (a, b) = (k.punkte[i - 1], k.punkte[i]);
            if d > 400.0 {
                continue;
            }
            let s = k.s[i - 1] + (k.s[i] - k.s[i - 1]) * t;
            if s < k.ab[0] || s > k.lang() - k.ab[1] || k.oben(s) {
                continue;
            }
            // (beyond its very ends lies nothing of it)
            if (t <= 0.0 && i == 1 && k.ende[0].is_none() || t >= 1.0 && i + 1 == k.punkte.len() && k.ende[1].is_none()) && skalar(minus(q, if i == 1 && t <= 0.0 { a } else { b }), einheit(minus(b, a))).abs() > 0.05 {
                continue;
            }
            let ab = sqrt_fast(d) * if kreuz(minus(b, a), minus(q, a)) > 0.0 { 1.0 } else { -1.0 };
            if let Some((was, hoch)) = k.quer_was(s, ab) {
                let y = if k.y.is_empty() { f32::NAN } else { k.flaeche(s, ab) };
                besser(Stelle { was, art: k.art, kante: n, knoten: KEINER, y, hoch, rand: ab.abs() - k.breite(s)[0] });
            }
        }
        best
    }

    /// so high the ground may be at a place at most (f32::MAX: no road there): under every surface that lies there, and so far beside its edge too that none
    /// of the ground's triangles, which are a metre and a half long at most, comes up through it
    pub fn deckel(&self, x: f32, z: f32) -> f32 {
        const NEBEN: f32 = 1.45;
        const TIEFER: f32 = 0.05;
        let mut best = f32::MAX;
        for &t in self.korb.an(x, z) {
            let (n, i) = self.stuecke[t as usize];
            let k = &self.kanten[n as usize];
            let i = i as usize;
            if k.y.is_empty() || k.y[i].is_nan() || k.y[i - 1].is_nan() {
                continue;
            }
            let (d, t) = lot((x - k.um.0, z - k.um.1), k.punkte[i - 1], k.punkte[i]);
            let weit = k.breit() + 4.0;
            if d > weit * weit {
                continue;
            }
            let s = k.s[i - 1] + (k.s[i] - k.s[i - 1]) * t;
            // (the piece right before or behind a tunnel, a bridge: its round end does not reach back into it)
            if t <= 0.0 && k.hoch.iter().any(|h| s >= h[1] - 0.05 && s < h[1] + 12.0) || t >= 1.0 && k.hoch.iter().any(|h| s <= h[0] + 0.05 && s > h[0] - 12.0) {
                continue;
            }
            if s < k.ab[0] - NEBEN || s > k.lang() - k.ab[1] + NEBEN || k.hoch.iter().any(|h| s > h[0] - 0.05 && s < h[1] + 0.05) {
                continue;
            }
            let b = k.breite(s);
            let quer = sqrt_fast(d);
            let d = quer - b[0] - if k.profil.bord { b[1] } else { 0.0 };
            if d < 3.5 && !k.bahn.is_empty() {
                // (slabs that climb with the rails: no ground through their lower end)
                let halb = quer - d.max(0.0);
                let ab = if kreuz(minus(k.punkte[i], k.punkte[i - 1]), minus((x - k.um.0, z - k.um.1), k.punkte[i - 1])) > 0.0 { halb } else { -halb };
                if let Some(y) = k.auf_bahn(s, ab) {
                    best = best.min(y - TIEFER - 0.06 + 3.0 * (d - NEBEN).max(0.0));
                }
            }
            if d < 3.5 {
                best = best.min(k.y[i - 1] + (k.y[i] - k.y[i - 1]) * t - TIEFER + 3.0 * (d - NEBEN).max(0.0));
            }
        }
        for &n in self.knotenkorb.an(x, z) {
            let kn = &self.knoten[n as usize];
            let q = (x - kn.um.0 - kn.p.0, z - kn.um.1 - kn.p.1);
            let d = sqrt_fast(q.0 * q.0 + q.1 * q.1);
            if kn.zahl == 0 || kn.y.is_nan() || d > kn.r + NEBEN {
                continue;
            }
            let f = self.form(n as usize);
            // (at its edge: what lies a step nearer to its middle.  Where it has creases, the lowest of what lies within a step: a triangle of the ground goes
            // straight from one side of a crease to the other)
            let rand = mal(q, (d - NEBEN).max(0.0) / d.max(0.01));
            let schritte: &[P] = if kn.drei.1 == 0 { &[(0.0, 0.0)] } else { &[(0.0, 0.0), (0.9, 0.0), (-0.9, 0.0), (0.0, 0.9), (0.0, -0.9)] };
            for &s in schritte {
                let da = f.an(plus(q, s)).or_else(|| if s == (0.0, 0.0) { f.an(rand) } else { None });
                if let Some((_, y, _, _)) = da && !y.is_nan() {
                    best = best.min(y - TIEFER);
                }
            }
        }
        best
    }

    /// how far a place lies outside of the nearest way with its pavement or verge, whatever lies there (< 0: on it; f32::MAX: none within some 8 m)
    pub fn nah(&self, x: f32, z: f32) -> f32 {
        let mut best = f32::MAX;
        for &t in self.korb.an(x, z) {
            let (n, i) = self.stuecke[t as usize];
            let k = &self.kanten[n as usize];
            let i = i as usize;
            let (d, t) = lot((x - k.um.0, z - k.um.1), k.punkte[i - 1], k.punkte[i]);
            let s = k.s[i - 1] + (k.s[i] - k.s[i - 1]) * t;
            if k.unter.iter().any(|u| s > u[0] - 0.01 && s < u[1] + 0.01) {
                continue;
            }
            let b = k.breite(s);
            best = best.min(sqrt_fast(d) - b[0] - if k.profil.bord { b[1] } else { 0.4 * b[1] });
        }
        for &n in self.knotenkorb.an(x, z) {
            let kn = &self.knoten[n as usize];
            let q = (x - kn.um.0 - kn.p.0, z - kn.um.1 - kn.p.1);
            if kn.zahl > 0 && q.0 * q.0 + q.1 * q.1 < kn.r * kn.r && self.form(n as usize).an(q).is_some() {
                best = best.min(-0.05);
            }
        }
        best
    }
}
