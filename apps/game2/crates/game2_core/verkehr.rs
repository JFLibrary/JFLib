// verkehr -- (wave 5) the traffic on the roads: a few cars, more carriages and carts, on the lanes of the plan (netz.rs)
//
//   Sorte        what a vehicle is: its measures, how it pulls away, brakes, how fast it goes
//   Fahrzeug     a vehicle on its route (the pieces of the net it has gone over, is on and goes to next), its place, speed, how far it
//                has swung out to the left to pass something that stands in its lane, whether it may drive onto the junction ahead
//   Verkehr      all of them.  They come at the edges of the built town, wander along the streets (main streets more often) and go at
//                an edge again, never within SICHT of the focus.  Bodies in the Simulation only within VOLL of it
//
// How a vehicle decides its speed in a tick, the least of: the street's, its own kind's and the bend's; what lets it stand behind the
// vehicle ahead on its route (its lane, its way, the next lane); the stop line until it may drive onto the junction; everything of
// Umfeld in its corridor (a person, the uncle's car, the tram), where it is and where it will be in a moment; behind a tram that
// stands at a stop it waits.
//
// A junction belongs to who has the permission for a way through it: given when no way that crosses it is given away, the lane behind
// it has room for the whole vehicle (nobody stands on a junction), the tram is neither on the rails there nor about to come, and no
// one with the right of way comes near; who has waited for GEDULD takes his turn all the same.  So nobody waits for one that waits
// for him: a permission is only held by who can go through.
//
// The people: where a vehicle is about to go it shows (umfeld.rs, Absicht: its way ahead as far as it may go if nobody were in it), and
// the town's people leave that strip or do not step into it.  It brakes for whoever is in it, and goes on when they are out: so
// nobody waits for one who waits for him.  Whom they keep standing for long waves them over for a while (umfeld.rs, winkt).  It does
// not stop on one of their crossings nor on the rails: before one it has no room behind (a vehicle ahead, a junction it may not
// drive onto yet) it stops, and leaves it free.
//
// Over a square, where a way is a hundred metres long, one may set off while another is still on a way that crosses its own, if that
// one will be past where they meet; it waits before that place if not (vor_frueheren: who had the permission first goes first).
//
// Something that stands in the lane is passed on the left in an even curve that begins at the vehicle's front, when the road is wide
// enough, nothing comes the other way and no tram is near: a parked car at once, a person who does not move after a moment.  Until it
// can, the vehicle stands so far before it that the curve still has its length; a person who steps in close before it has to go himself.
//
// A tick is a pure function of the state and Umfeld; the wandering comes from a seeded generator in the state.

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game::save::{Reader, SaveError, Writer};
use game::story::Story;
use physics::math::{atan2, clamp, sincos, sqrt};
use physics::{BodyId, Iso, Quat, RigidBody, Shape, Vec3};

use crate::ablauf::Summe;
use crate::bahn::Linie;
use crate::leben::{Hand, Teil};
use crate::netz::{KnotenArt, Netz, Richtung, Stueck};
use crate::orte::Orte;
use crate::spiel::{DT, TAKTE};
use crate::umfeld::{winkt, Absicht, Art, DauerArt, Dauerlaut, Hindernis, Laut, LautArt, Umfeld, VOLL};
use crate::passanten::AUF_DEM_GEHWEG;
use crate::wege::{self, LEIB};
use crate::welt::EBENE_AUTO;

/// the road's height
pub const FAHRBAHN: f64 = -0.15;
/// what a slope pulls with (m/s2 for a metre a metre)
const G: f64 = 9.81;
/// half the distance between a vehicle's wheels on one axle
const SPUR: f64 = 0.7;

/// where the straight line from p to q meets the one from a to b: how far along the first (0 .. 1)
fn schnitt(p: [f64; 2], q: [f64; 2], a: [f64; 2], b: [f64; 2]) -> Option<f64> {
    let (rx, rz, sx, sz) = (q[0] - p[0], q[1] - p[1], b[0] - a[0], b[1] - a[1]);
    let d = rx * sz - rz * sx;
    if d.abs() < 1e-12 {
        return None;
    }
    let (ex, ez) = (a[0] - p[0], a[1] - p[1]);
    let (t, u) = ((ex * sz - ez * sx) / d, (ex * rz - ez * rx) / d);
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some(t)
}

/// what a vehicle is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sorte {
    /// an open touring car (the uncle's body in other colours)
    Tourer,
    /// a delivery van on the same chassis
    Lieferwagen,
    /// a cab: four wheels, one horse at a trot
    Droschke,
    /// a two-wheeled cart, one horse at a walk
    Karren,
}

/// a kind's measures (m) and how it drives
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Werte {
    /// from the middle (between the axles; a cart's axle) to its front (the horse's nose) and its rear
    pub vorn: f64,
    pub hinten: f64,
    pub halb: f64,
    /// half the wheel base (0: one axle)
    pub achse: f64,
    /// the middle of the horse ahead of the vehicle's middle (0: no horse)
    pub pferd: f64,
    pub tempo: f64,
    pub anzug: f64,
    pub bremse: f64,
    /// the brake when it must
    pub not: f64,
    /// sideways in a bend (m/s2)
    pub quer: f64,
}

impl Sorte {
    pub fn werte(self) -> Werte {
        match self {
            Sorte::Tourer => Werte { vorn: 2.10, hinten: 2.15, halb: 0.89, achse: 1.45, pferd: 0.0, tempo: 7.0, anzug: 0.9, bremse: 1.5, not: 4.5, quer: 1.3 },
            Sorte::Lieferwagen => Werte { vorn: 2.10, hinten: 2.15, halb: 0.89, achse: 1.45, pferd: 0.0, tempo: 5.8, anzug: 0.7, bremse: 1.4, not: 4.0, quer: 1.1 },
            Sorte::Droschke => Werte { vorn: 4.15, hinten: 1.35, halb: 0.80, achse: 0.80, pferd: 2.75, tempo: 3.3, anzug: 0.5, bremse: 0.9, not: 2.6, quer: 0.9 },
            Sorte::Karren => Werte { vorn: 3.45, hinten: 1.45, halb: 0.80, achse: 0.0, pferd: 2.05, tempo: 1.55, anzug: 0.4, bremse: 0.8, not: 2.2, quer: 0.8 },
        }
    }

    pub fn pferd(self) -> bool {
        matches!(self, Sorte::Droschke | Sorte::Karren)
    }

    /// behind a horse: how far the front of the vehicle itself is before its middle
    fn kasten_vorn(self) -> Option<f64> {
        match self {
            Sorte::Droschke => Some(1.55),
            Sorte::Karren => Some(1.25),
            _ => None,
        }
    }

    pub const ALLE: [Sorte; 4] = [Sorte::Tourer, Sorte::Lieferwagen, Sorte::Droschke, Sorte::Karren];

    fn nr(self) -> u8 {
        Sorte::ALLE.iter().position(|s| *s == self).unwrap_or(0) as u8
    }
}

/// a small generator (splitmix64): the traffic's dice, part of the state
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Zufall(pub u64);

impl Zufall {
    pub fn zahl(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// 0 .. n - 1
    pub fn bis(&mut self, n: u64) -> u64 {
        (self.zahl() >> 32) * n >> 32
    }
}

/// the vehicles at once in the morning and in the evening (unless the window says otherwise: Verkehr::mit_zahl).  (g2fix, 18 Dec) 30
/// and 14 instead of 18 and 8: the player saw 0.4 of them within 60 m of the market by day, none in the evening
pub const MORGENS: usize = 30;
pub const ABENDS: usize = 14;
/// nobody comes or goes nearer to the focus than this (m)
pub const SICHT: f64 = 130.0;
/// so long does one wait at a junction for those with the right of way (ticks)
const GEDULD: u32 = 14 * TAKTE;
/// the route is known at least this far ahead (m)
const VORAUS: f64 = 60.0;
/// between two vehicles that stand
const LUECKE: f64 = 1.3;
/// beside a vehicle there is this much air to what it passes (m)
const SEITLICH: f64 = 0.28;
/// ... to one of the town's people, who keep more to it themselves (passanten.rs)
const NEBEN_LEUTEN: f64 = 0.15;
/// so far before the rails it waits: people get through between it and the tram
const VOR_GLEIS: f64 = 1.3;
/// how fast it goes back (m/s)
const ZURUECK: f64 = 0.4;
/// the swing to the side: metres ahead per metre aside, and at least so many
const AUSSCHEREN: f64 = 5.0;
const SCHWUNG_MIN: f64 = 4.0;

/// a vehicle (see the module header)
#[derive(Clone, Debug, PartialEq)]
pub struct Fahrzeug {
    pub nr: u32,
    pub sorte: Sorte,
    /// its colour (the window's palettes)
    pub farbe: u8,
    /// the pieces behind it, the one its middle is on (index `i`), those ahead
    pub route: Vec<Stueck>,
    pub i: usize,
    /// its middle along that piece
    pub s: f64,
    pub v: f64,
    pub a: f64,
    /// to the left of its lane: its middle now; the swing from one offset to another, where it begins (on the way `weg`)
    pub quer: f64,
    pub quer_von: f64,
    pub quer_ziel: f64,
    pub quer_ab: f64,
    /// the way onto which it may drive (its index on the route): given and not yet behind it
    pub darf: Option<usize>,
    /// the how manieth permission that was: who has an earlier one goes first where two ways meet
    pub darf_nr: u32,
    /// how far its front may go until it has to stop for something else than people (what Absicht shows)
    pub will: f64,
    /// ticks it has stood; ticks before it sounds its horn again
    pub gewartet: u32,
    pub pause: u32,
    /// the way it has gone in all (the wheels, the horse's gait)
    pub weg: f64,
    /// its middle's place in the tick before (s, quer as they were), for the motion of its bodies and the pictures
    vor: Lage,
    koerper: [Option<BodyId>; 2],
}

/// where a vehicle's parts are: the body (its frame: +z ahead, y = 0 on the road), the front axle's turn against it, the horse
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lage {
    pub wagen: Iso,
    pub lenkung: f64,
    pub pferd: Iso,
}

/// a part on the roadway: `stand` its wheels ahead of the place, behind it, to both sides (Gelaende::aufgesetzt)
fn auf_strasse(n: &Netz, p: [f64; 2], gier: f64, stand: [f64; 3]) -> Iso {
    let l = n.gelaende.aufgesetzt(p, gier, stand, FAHRBAHN);
    Iso::new(l.pos, l.rot.mul(Quat::from_axis_angle(Vec3::Y, core::f64::consts::PI)))
}

/// how soon a tram at v can have gone so far: it pulls up to its highest speed (and stops nowhere)
fn bahn_zeit(weg: f64, v: f64) -> f64 {
    let (a, hoch) = (0.85, 7.0);
    let v = v.min(hoch);
    let bis_hoch = (hoch * hoch - v * v) / (2.0 * a);
    if weg < bis_hoch { (sqrt(v * v + 2.0 * a * weg) - v) / a } else { (hoch - v) / a + (weg - bis_hoch) / hoch }
}

/// how long a swing is that goes so far aside
fn schwung(quer: f64) -> f64 {
    (AUSSCHEREN * quer.abs()).max(SCHWUNG_MIN)
}

fn gier_von(a: [f64; 2], b: [f64; 2]) -> f64 {
    atan2(-(b[0] - a[0]), -(b[1] - a[1]))
}

impl Fahrzeug {
    /// the piece and the length on it `ds` ahead of the middle (behind it: negative); beyond the known route the last piece goes on
    fn stelle(&self, n: &Netz, ds: f64) -> (usize, f64) {
        let (mut k, mut s) = (self.i, self.s + ds);
        while s < 0.0 && k > 0 {
            k -= 1;
            s += n.laenge(self.route[k]);
        }
        while k + 1 < self.route.len() && s > n.laenge(self.route[k]) {
            s -= n.laenge(self.route[k]);
            k += 1;
        }
        (k, s)
    }

    /// how far to the left it is `ds` ahead of its middle
    fn quer_bei(&self, ds: f64) -> f64 {
        if self.quer_von == self.quer_ziel {
            return self.quer_ziel;
        }
        let u = clamp((self.weg + ds - self.quer_ab) / schwung(self.quer_ziel - self.quer_von), 0.0, 1.0);
        self.quer_von + (self.quer_ziel - self.quer_von) * u * u * (3.0 - 2.0 * u)
    }

    /// the swing begins at its front
    fn schwenken(&mut self, ziel: f64) {
        self.quer_von = self.quer_ziel;
        self.quer_ziel = ziel;
        self.quer_ab = self.weg + self.sorte.werte().vorn;
    }

    /// is a part of it out of its lane
    fn aus(&self) -> bool {
        self.quer > 0.3 || self.quer_bei(self.sorte.werte().vorn) > 0.3
    }

    /// the place `ds` ahead of its middle
    pub fn punkt(&self, n: &Netz, ds: f64) -> [f64; 2] {
        let (k, s) = self.stelle(n, ds);
        let (p, d) = n.weg(self.route[k]).bei(s);
        let q = self.quer_bei(ds);
        // (left of [dx, dz] is [dz, -dx])
        [p[0] + d[1] * q, p[1] - d[0] * q]
    }

    /// its parts now
    pub fn lage(&self, n: &Netz) -> Lage {
        let w = self.sorte.werte();
        if !self.sorte.pferd() {
            let (v, h) = (self.punkt(n, w.achse), self.punkt(n, -w.achse));
            let gier = gier_von(h, v);
            let lenk = game::camera::wrap_angle(gier_von(v, self.punkt(n, w.achse + 0.8)) - gier);
            let wagen = auf_strasse(n, [0.5 * (v[0] + h[0]), 0.5 * (v[1] + h[1])], gier, [w.achse, w.achse, SPUR]);
            return Lage { wagen, lenkung: lenk, pferd: wagen };
        }
        // the horse goes ahead, its body along the way under it; the shafts run from it to the front axle (a cart's only one)
        let (pv, ph) = (self.punkt(n, w.pferd + 0.65), self.punkt(n, w.pferd - 0.65));
        let mitte = [0.5 * (pv[0] + ph[0]), 0.5 * (pv[1] + ph[1])];
        let pferd = auf_strasse(n, mitte, gier_von(ph, pv), [0.65, 0.65, 0.25]);
        if w.achse > 0.0 {
            let (v, h) = (self.punkt(n, w.achse), self.punkt(n, -w.achse));
            let gier = gier_von(h, v);
            let lenk = game::camera::wrap_angle(gier_von(v, ph) - gier);
            Lage { wagen: auf_strasse(n, [0.5 * (v[0] + h[0]), 0.5 * (v[1] + h[1])], gier, [w.achse, w.achse, SPUR]), lenkung: lenk, pferd }
        } else {
            let a = self.punkt(n, 0.0);
            // (a cart on one axle: the horse holds its shafts)
            Lage { wagen: auf_strasse(n, a, gier_von(a, ph), [w.pferd, 0.0, SPUR]), lenkung: 0.0, pferd }
        }
    }

    /// what it can on the slope ahead of it: uphill it pulls away more slowly, downhill the brake does less (so it brakes earlier)
    fn am_hang(&self, n: &Netz) -> Werte {
        const VORAUS: f64 = 12.0;
        let mut w = self.sorte.werte();
        let h = |ds: f64| {
            let p = self.punkt(n, ds);
            n.gelaende.hoehe(p[0], p[1])
        };
        let auf = (h(w.vorn + VORAUS) - h(w.vorn)) / VORAUS;
        let (ab, auf) = (G * (-auf).max(0.0), G * auf.max(0.0));
        w.anzug = (w.anzug - 0.5 * auf).max(0.4 * w.anzug);
        w.bremse = (w.bremse - 0.5 * ab).max(0.5 * w.bremse);
        w.not -= ab;
        w
    }

    /// as the last tick found it (what is shown and carries: see the tram)
    pub fn lage_vor(&self) -> Lage {
        self.vor
    }

    pub fn ort(&self) -> Vec3 {
        self.vor.wagen.pos
    }

    /// its boxes on the ground: the vehicle, the horse
    fn kisten(&self, l: &Lage) -> [Option<(Iso, Vec3)>; 2] {
        let w = self.sorte.werte();
        // (half sizes; the boxes' middles in their frames)
        let kiste = |i: &Iso, z: f64, halb: Vec3, y: f64| (i.mul(&Iso::at(Vec3::new(0.0, y, z))), halb);
        match self.sorte {
            Sorte::Tourer | Sorte::Lieferwagen => [Some(kiste(&l.wagen, 0.5 * (w.vorn - w.hinten), Vec3::new(w.halb, 0.60, 0.5 * (w.vorn + w.hinten)), 0.92)), None],
            Sorte::Droschke => [Some(kiste(&l.wagen, 0.10, Vec3::new(w.halb, 0.60, 1.45), 0.92)), Some(kiste(&l.pferd, 0.12, Vec3::new(0.30, 0.65, 1.25), 1.05))],
            Sorte::Karren => [Some(kiste(&l.wagen, -0.10, Vec3::new(w.halb, 0.55, 1.35), 0.95)), Some(kiste(&l.pferd, 0.12, Vec3::new(0.30, 0.65, 1.25), 1.05))],
        }
    }
}

/// the traffic (see the module header)
#[derive(Clone, Debug)]
pub struct Verkehr {
    pub netz: Arc<Netz>,
    linie: Arc<Linie>,
    /// where the people cross: per lane, then per way over a junction, the pieces of its length [from, to]
    uebergaenge: Arc<Vec<Vec<[f64; 2]>>>,
    pub wagen: Vec<Fahrzeug>,
    pub zufall: Zufall,
    naechste_nr: u32,
    /// the permissions given so far
    darf_nr: u32,
    /// ticks until another may come
    kommt: u32,
    /// fewer in the evening (the window's time of day)
    pub abend: bool,
    /// how many at once by day and in the evening
    pub morgens: usize,
    pub abends: usize,
    /// the kinds on the roads (the window's models)
    pub sorten: [bool; 4],
    /// (the tests) how many came and went, the longest one has stood (ticks)
    pub gekommen: u32,
    pub gegangen: u32,
    pub laengstes_warten: u32,
}

/// the tram as Umfeld shows it: along its line, its speed, its half length, its direction
#[derive(Clone, Copy)]
struct BahnOrt {
    s: f64,
    v: f64,
    halb: f64,
    r: f64,
    /// it starts in so many seconds at the earliest
    ab: f64,
}

/// half a crossing's width and a step beside it: what a vehicle leaves free
const UEBERGANG: f64 = 1.7;

impl Verkehr {
    /// where the people's ways lead over the roadways of the lanes (Leben::neu: the two nets do not change)
    pub fn uebergaenge_setzen(&mut self, leute: &wege::Netz) {
        let n = self.netz.clone();
        let fuss: Vec<([f64; 2], [f64; 2])> = leute
            .kanten
            .iter()
            .flat_map(|k| k.von as usize..k.bis as usize - 1)
            .filter(|&i| leute.punkte[i].marken & wege::AUF_FAHRBAHN != 0)
            .map(|i| ([leute.punkte[i].ort.x, leute.punkte[i].ort.z], [leute.punkte[i + 1].ort.x, leute.punkte[i + 1].ort.z]))
            .collect();
        let linien = n.spuren.iter().map(|s| &s.weg).chain(n.wege.iter().map(|w| &w.weg));
        self.uebergaenge = Arc::new(
            linien
                .map(|w| {
                    let mut z: Vec<[f64; 2]> = Vec::new();
                    for (i, q) in w.p.windows(2).enumerate() {
                        for (a, b) in &fuss {
                            if a[0].max(b[0]) < q[0][0].min(q[1][0]) || a[0].min(b[0]) > q[0][0].max(q[1][0]) || a[1].max(b[1]) < q[0][1].min(q[1][1]) || a[1].min(b[1]) > q[0][1].max(q[1][1]) {
                                continue;
                            }
                            if let Some(t) = schnitt(q[0], q[1], *a, *b) {
                                let s = w.s[i] + (w.s[i + 1] - w.s[i]) * t;
                                z.push([s - UEBERGANG, s + UEBERGANG]);
                            }
                        }
                    }
                    z.sort_by(|a, b| a[0].total_cmp(&b[0]));
                    // (what overlaps is one)
                    let mut aus: Vec<[f64; 2]> = Vec::new();
                    for e in z {
                        match aus.last_mut() {
                            Some(l) if e[0] < l[1] + 0.5 => l[1] = l[1].max(e[1]),
                            _ => aus.push(e),
                        }
                    }
                    aus
                })
                .collect(),
        );
    }

    /// the people's crossings on a piece
    pub fn uebergaenge_auf(&self, p: Stueck) -> &[[f64; 2]] {
        let i = match p {
            Stueck::Spur(i) => i as usize,
            Stueck::Weg(i) => self.netz.spuren.len() + i as usize,
        };
        self.uebergaenge.get(i).map_or(&[], |v| &v[..])
    }

    /// is a point of the ground where vehicles drive over or past it
    pub fn auf_der_fahrt(&self, p: Vec3) -> bool {
        let n = &self.netz;
        n.spuren.iter().map(|s| &s.weg).chain(n.wege.iter().map(|w| &w.weg)).any(|w| w.naechster([p.x, p.z]).abstand < 0.89 + 0.65)
    }

    fn bahn_ort(&self, u: &Umfeld<'_>) -> Option<BahnOrt> {
        let h = u.hindernisse.iter().find(|h| h.art == Art::Bahn)?;
        let n = self.linie.weg.naechster([h.ort.x, h.ort.z]);
        let (_, d) = self.linie.weg.bei(n.s);
        let (s, c) = sincos(h.gier);
        let r = if -s * d[0] - c * d[1] >= 0.0 { 1.0 } else { -1.0 };
        let ab = u.absichten.iter().find(|a| a.art == Art::Bahn).map_or(0.0, |a| a.verzug);
        Some(BahnOrt { s: n.s, v: h.tempo.length(), halb: h.halb[1], r, ab })
    }

    /// the ways on from a lane and how often they are taken
    fn waehlen(&mut self, spur: u16) -> Option<u16> {
        let n = self.netz.clone();
        let sp = &n.spuren[spur as usize];
        let gewicht = |&w: &u16| -> u64 {
            let k = &n.wege[w as usize];
            let z = &n.spuren[k.nach as usize];
            let ende = n.knoten[z.nach].art;
            let mut g = if z.haupt { 10 } else { 3 };
            if ende == KnotenArt::Ende {
                g = 1;
            }
            // (out of the town a little more often than its one road of three or four: they come and go)
            if ende == KnotenArt::Rand {
                g = 4;
            }
            if k.art == Richtung::Gerade { g * 3 / 2 } else if k.art == Richtung::Wende { 1 } else { g }
        };
        let summe: u64 = sp.weiter.iter().map(gewicht).sum();
        if summe == 0 {
            return None;
        }
        let mut z = self.zufall.bis(summe);
        for w in &sp.weiter {
            let g = gewicht(w);
            if z < g {
                return Some(*w);
            }
            z -= g;
        }
        sp.weiter.last().copied()
    }

    /// the route made longer until it reaches VORAUS ahead (or the town's edge); what lies far behind goes
    fn route_weiter(&mut self, k: usize) {
        let n = self.netz.clone();
        loop {
            let f = &self.wagen[k];
            let mut l = -f.s;
            for p in &f.route[f.i..] {
                l += n.laenge(*p);
            }
            let Some(&Stueck::Spur(letzte)) = f.route.last() else { break };
            if l > VORAUS {
                break;
            }
            let Some(w) = self.waehlen(letzte) else { break };
            let nach = n.wege[w as usize].nach;
            let f = &mut self.wagen[k];
            f.route.push(Stueck::Weg(w));
            f.route.push(Stueck::Spur(nach));
        }
        let f = &mut self.wagen[k];
        let hinten = f.sorte.werte().hinten + 1.0;
        while f.i > 0 {
            // (a piece goes once the rear is past the one after it)
            let mut l = f.s;
            for p in &f.route[1..f.i] {
                l += n.laenge(*p);
            }
            if l < hinten {
                break;
            }
            f.route.remove(0);
            f.i -= 1;
            f.darf = f.darf.map(|d| d.saturating_sub(1));
        }
    }

    /// a new vehicle on a lane
    fn neues(&mut self, sorte: Sorte, spur: u16, s: f64) {
        let nr = self.naechste_nr;
        self.naechste_nr += 1;
        let farbe = self.zufall.bis(4) as u8;
        let mut f = Fahrzeug {
            nr,
            sorte,
            farbe,
            route: alloc::vec![Stueck::Spur(spur)],
            i: 0,
            s,
            v: 0.0,
            a: 0.0,
            quer: 0.0,
            quer_von: 0.0,
            quer_ziel: 0.0,
            quer_ab: 0.0,
            darf: None,
            darf_nr: 0,
            will: 0.0,
            gewartet: 0,
            pause: 0,
            weg: 0.0,
            vor: Lage { wagen: Iso::IDENTITY, lenkung: 0.0, pferd: Iso::IDENTITY },
            koerper: [None, None],
        };
        f.vor = f.lage(&self.netz);
        self.wagen.push(f);
        self.gekommen += 1;
        let k = self.wagen.len() - 1;
        self.route_weiter(k);
        let l = self.wagen[k].lage(&self.netz);
        self.wagen[k].vor = l;
    }

    /// a kind by the dice: of ten two cars, one van, three cabs, four carts
    fn sorte(&mut self) -> Option<Sorte> {
        if !self.sorten.iter().any(|s| *s) {
            return None;
        }
        loop {
            let s = match self.zufall.bis(10) {
                0 | 1 => Sorte::Tourer,
                2 => Sorte::Lieferwagen,
                3..=5 => Sorte::Droschke,
                _ => Sorte::Karren,
            };
            if self.sorten[s.nr() as usize] {
                return Some(s);
            }
        }
    }

    fn soll(&self) -> usize {
        let n = if self.abend { self.abends } else { self.morgens };
        // (without horses only as many cars as there would be: a town of 1912 has few)
        if self.sorten[2] || self.sorten[3] { n } else { n / 3 }
    }

    /// the evening (fewer drive) or the day, from the start of a game: as many as then are out.  Later only `abend` is to be set: the
    /// ones too many drive out of the town
    pub fn tageszeit(&mut self, abend: bool) {
        self.abend = abend;
        let n = self.soll();
        self.wagen.truncate(n);
    }

    /// nobody on the roads, and nobody comes (the tests of the tram)
    pub fn keiner(&mut self) {
        self.wagen.clear();
        self.sorten = [false; 4];
    }

    /// one vehicle alone on a lane, nobody else comes (the tests)
    pub fn nur_einer(&mut self, sorte: Sorte, spur: u16, s: f64) {
        self.keiner();
        self.neues(sorte, spur, s);
    }

    /// is a stretch of a lane free of vehicles
    fn frei(&self, spur: u16, von: f64, bis: f64) -> bool {
        self.wagen.iter().all(|f| {
            let w = f.sorte.werte();
            let (kv, sv) = f.stelle(&self.netz, w.vorn);
            let (kh, sh) = f.stelle(&self.netz, -w.hinten);
            let auf = |k: usize, s: f64| f.route[k] == Stueck::Spur(spur) && s > von && s < bis;
            !(auf(kv, sv) || auf(kh, sh) || auf(f.i, f.s))
        })
    }

    /// the town's first vehicles, somewhere on its lanes
    fn anfang(&mut self) {
        let n = self.netz.clone();
        let mut versuche = 0;
        while self.wagen.len() < self.soll() && versuche < 400 {
            versuche += 1;
            let spur = self.zufall.bis(n.stadt as u64) as u16;
            let sp = &n.spuren[spur as usize];
            let l = sp.weg.laenge();
            if l < 24.0 {
                continue;
            }
            let s = 8.0 + (l - 16.0) * self.zufall.bis(1000) as f64 / 1000.0;
            let (p, _) = sp.weg.bei(s);
            if p[0] < n.gebaut[0] || p[0] > n.gebaut[2] || p[1] < n.gebaut[1] || p[1] > n.gebaut[3] || !self.frei(spur, s - 12.0, s + 12.0) {
                continue;
            }
            let Some(sorte) = self.sorte() else { return };
            self.neues(sorte, spur, s);
        }
    }

    /// they come and go at the town's edges, out of sight of the focus
    fn kommen_und_gehen(&mut self, u: &Umfeld<'_>, h: &mut Hand<'_>) {
        let n = self.netz.clone();
        let fern = |p: [f64; 2]| {
            let (dx, dz) = (p[0] - u.fokus.x, p[1] - u.fokus.z);
            dx * dx + dz * dz > SICHT * SICHT
        };
        let mut k = 0;
        while k < self.wagen.len() {
            let f = &self.wagen[k];
            let w = f.sorte.werte();
            let am_ende = f.i + 1 == f.route.len() && f.s + w.vorn + 1.5 > n.laenge(f.route[f.i]);
            if am_ende && fern([f.vor.wagen.pos.x, f.vor.wagen.pos.z]) {
                let f = self.wagen.remove(k);
                for b in f.koerper.into_iter().flatten() {
                    h.sim.remove(b);
                }
                self.gegangen += 1;
            } else {
                // (wave 5, part 2: somebody looks on: it drives on into the country, turns in the village, comes back)
                if let (true, Some((spur, weg))) = (am_ende, n.ueber_land) {
                    if self.wagen[k].route.last() == Some(&Stueck::Spur(spur)) {
                        self.wagen[k].route.extend([Stueck::Weg(weg), Stueck::Spur(n.wege[weg as usize].nach)]);
                    }
                }
                k += 1;
            }
        }
        self.kommt = self.kommt.saturating_sub(1);
        if self.kommt == 0 && self.wagen.len() < self.soll() {
            // (the next one in 5 to 25 seconds, whether this one finds its place or not)
            self.kommt = 5 * TAKTE + self.zufall.bis(20 * TAKTE as u64) as u32;
            let rand: Vec<u16> = (0..n.spuren.len()).filter(|&i| n.knoten[n.spuren[i].von].art == KnotenArt::Rand && fern(n.spuren[i].weg.p[0])).map(|i| i as u16).collect();
            if !rand.is_empty() {
                let spur = rand[self.zufall.bis(rand.len() as u64) as usize];
                if self.frei(spur, 0.0, 22.0) {
                    if let Some(sorte) = self.sorte() {
                        self.neues(sorte, spur, 3.0);
                    }
                }
            }
        }
    }

    /// how far ahead the next vehicle on the route is: the gap between its rear and this one's front, its speed
    fn vordermann(&self, k: usize) -> Option<(f64, f64)> {
        let n = &*self.netz;
        let f = &self.wagen[k];
        let w = f.sorte.werte();
        let mut best: Option<(f64, f64)> = None;
        for (j, g) in self.wagen.iter().enumerate() {
            if j == k {
                continue;
            }
            let gw = g.sorte.werte();
            let d = g.vor.wagen.pos - f.vor.wagen.pos;
            if d.x * d.x + d.z * d.z > 70.0 * 70.0 {
                continue;
            }
            // its rear, its middle and its front, wherever they lie on this one's route ahead
            for (ds, zurueck) in [(-gw.hinten, 0.0), (0.0, gw.hinten), (gw.vorn, gw.vorn + gw.hinten)] {
                let (gk, gs) = g.stelle(n, ds);
                let st = g.route[gk];
                let mut l = -f.s;
                for (q, p) in f.route.iter().enumerate().skip(f.i) {
                    if *p == st {
                        let weit = l + gs - zurueck;
                        // (ahead of this one's middle; two side by side on one way cannot be)
                        if l + gs > 0.0 && (q > f.i || gs > f.s || (gs == f.s && g.nr < f.nr)) {
                            let luecke = weit - w.vorn;
                            if best.is_none_or(|b| luecke < b.0) {
                                best = Some((luecke, g.v));
                            }
                        }
                        break;
                    }
                    l += n.laenge(*p);
                }
            }
        }
        best
    }

    /// the next way ahead it may not drive onto yet: (its index on the route, how far its front is from the stop line)
    fn naechste_kreuzung(&self, k: usize) -> Option<(usize, f64)> {
        let n = &*self.netz;
        let f = &self.wagen[k];
        let w = f.sorte.werte();
        let mut l = -f.s;
        for (q, p) in f.route.iter().enumerate().skip(f.i) {
            if q > f.i && matches!(p, Stueck::Weg(_)) && f.darf.is_none_or(|d| d < q) {
                return Some((q, l - w.vorn - 0.4));
            }
            l += n.laenge(*p);
        }
        None
    }

    /// how long until vehicle k, its front `weit` before the line, has its rear `lang` behind it (s)
    fn dauer(&self, k: usize, weit: f64, lang: f64) -> f64 {
        let f = &self.wagen[k];
        let w = f.sorte.werte();
        (weit.max(0.0) + lang + w.vorn + w.hinten) / (0.7 * w.tempo.min(4.0)).max(0.8) + (1.0 - f.v / w.tempo).max(0.0) * 1.2
    }

    /// (for the tests' reports) what vehicle k waits for, as far as it can be told from outside a tick
    pub fn steht_weil(&self, k: usize, hindernisse: &[Hindernis]) -> String {
        let u = Umfeld { takt: 0, fokus: Vec3::ZERO, figur: None, hindernisse, absichten: &[] };
        let bahn = self.bahn_ort(&u);
        let mut out = Vec::new();
        if let Some((l, v)) = self.vordermann(k).filter(|x| x.0 < 4.0) {
            out.push(alloc::format!("{l:.1} m hinter einem mit {v:.1} m/s"));
        }
        for (l, i) in [false, true].iter().flat_map(|&p| self.im_weg(k, &u, 15.0, p)).flatten() {
            let h = &hindernisse[i];
            out.push(alloc::format!("{l:.1} m vor {:?} {} bei ({:.1}, {:.1}) mit {:.1} m/s", h.art, h.nr, h.ort.x, h.ort.z, h.tempo.length()));
        }
        if let Some((q, weit)) = self.naechste_kreuzung(k).filter(|x| x.1 < 6.0) {
            let f = &self.wagen[k];
            if let Stueck::Weg(wi) = f.route[q] {
                let darf = self.darf(k, q, weit, bahn);
                let bereit = self.bereit(k, wi, weit, bahn);
                let ohne_bahn = self.bereit(k, wi, weit, None);
                let vergeben: Vec<String> = self.wagen.iter().enumerate().filter(|(j, g)| *j != k && g.darf.is_some_and(|d| matches!(g.route.get(d), Some(Stueck::Weg(gi)) if self.netz.wege[wi as usize].kreuzt.iter().any(|x| x.0 == *gi)))).map(|(_, g)| alloc::format!("{:?} {} wartet {}", g.sorte, g.nr, g.gewartet)).collect();
                out.push(alloc::format!("{weit:.1} m vor Weg {wi}: darf {darf}, bereit {bereit}, ohne die Bahn {ohne_bahn}, vergeben an {vergeben:?}"));
            }
        }
        // (no room behind the people's crossing ahead: it stays before it; first the room up to the vehicle ahead, then up to the rails)
        if let Some((l, v)) = self.vordermann(k).filter(|x| x.0 >= 4.0 && self.vor_uebergang(k, x.0 - LUECKE) < 0.5) {
            out.push(alloc::format!("lässt einen Übergang frei, dahinter {l:.1} m bis zu einem mit {v:.1} m/s"));
        }
        if let Some(g) = bahn.and_then(|b| self.vor_gleis(k, b)).filter(|g| self.vor_uebergang(k, *g) < 0.5 && *g > 0.5) {
            out.push(alloc::format!("lässt einen Übergang frei, dahinter {g:.1} m bis zum Gleis, die Bahn kommt"));
        }
        out.push(alloc::format!("will {:.1}, Vordermann {:?}, Übergang {:.1}, vor früheren {:?}, Gleis {:?}", self.wagen[k].will, self.vordermann(k), self.vor_uebergang(k, 50.0), self.vor_frueheren(k), bahn.and_then(|b| self.vor_gleis(k, b))));
        out.join("; ")
    }

    /// vehicle k may go so far (its front): where it stops then, not with its nose or its body on one of the people's crossings nor
    /// on the rails
    fn vor_uebergang(&self, k: usize, will: f64) -> f64 {
        let n = &*self.netz;
        let f = &self.wagen[k];
        let w = f.sorte.werte();
        let lang = w.vorn + w.hinten + 0.6;
        let mut zonen: [[f64; 2]; 8] = [[0.0; 2]; 8];
        let mut zahl = 0;
        let mut l = -f.s - w.vorn;
        for p in &f.route[f.i..] {
            let gleise = if let Stueck::Weg(i) = p { &n.wege[*i as usize].gleis[..] } else { &[] };
            for z in self.uebergaenge_auf(*p).iter().copied().chain(gleise.iter().map(|g| [g[0] - VOR_GLEIS + 0.3, g[1]])) {
                if l + z[0] > -0.4 && zahl < 8 {
                    zonen[zahl] = [l + z[0], l + z[1]];
                    zahl += 1;
                }
            }
            l += n.laenge(*p);
            if l > will || zahl == 8 {
                break;
            }
        }
        zonen[..zahl].sort_unstable_by(|a, b| a[0].total_cmp(&b[0]));
        let mut will = will;
        for z in zonen[..zahl].iter().rev() {
            if will < z[1] + lang && will > z[0] - 0.3 {
                will = z[0] - 0.3;
            }
        }
        will
    }

    /// vehicle k comes to rails while the tram is on them or will be before it is over: how far its front is from them.  It has asked
    /// before it drove onto the junction (bereit), but people may have held it up since: without this it stood with its nose at the
    /// tram's side, and the tram before its nose, for good
    fn vor_gleis(&self, k: usize, bahn: BahnOrt) -> Option<f64> {
        let n = &*self.netz;
        let f = &self.wagen[k];
        let mut l = -f.s - f.sorte.werte().vorn;
        for p in &f.route[f.i..] {
            if let Stueck::Weg(wi) = p {
                for g in &n.wege[*wi as usize].gleis {
                    let vor = l + g[0];
                    if !(-0.3..25.0).contains(&vor) {
                        continue;
                    }
                    let (a, e) = (g[2] - bahn.halb - 1.2, g[3] + bahn.halb + 1.2);
                    let bis = if bahn.r > 0.0 { a - bahn.s } else { bahn.s - e };
                    if bahn.s > a && bahn.s < e || bis > 0.0 && bahn.ab + bahn_zeit(bis, bahn.v) < self.dauer(k, vor, g[1] - g[0]) + 0.8 {
                        return Some((vor - VOR_GLEIS).max(0.0));
                    }
                }
            }
            l += n.laenge(*p);
            if l > 25.0 {
                break;
            }
        }
        None
    }

    /// how far the rear of vehicle j is along the way at `d` of its route (before it: negative)
    fn hinten_auf(&self, j: usize, d: usize) -> f64 {
        let n = &*self.netz;
        let g = &self.wagen[j];
        let (davor, danach) = (&g.route[g.i.min(d)..d], &g.route[d.min(g.i)..g.i]);
        g.s - g.sorte.werte().hinten + danach.iter().map(|p| n.laenge(*p)).sum::<f64>() - davor.iter().map(|p| n.laenge(*p)).sum::<f64>()
    }

    /// vehicle k is on its way over a square, and another one that had its permission before is not yet past where their ways meet:
    /// how far its front is from there
    fn vor_frueheren(&self, k: usize) -> Option<f64> {
        let n = &*self.netz;
        let f = &self.wagen[k];
        let d = f.darf.filter(|d| f.i <= *d)?;
        let Stueck::Weg(wi) = f.route[d] else { return None };
        let anfang = f.route[f.i..d].iter().map(|p| n.laenge(*p)).sum::<f64>() - f.s - f.sorte.werte().vorn;
        let mut best: Option<f64> = None;
        for (j, g) in self.wagen.iter().enumerate().filter(|(j, g)| *j != k && g.darf_nr < f.darf_nr) {
            let Some((e, Stueck::Weg(gi))) = g.darf.and_then(|e| g.route.get(e).map(|p| (e, *p))) else { continue };
            let Some(&(_, frei, ab)) = n.wege[wi as usize].kreuzt.iter().find(|x| x.0 == gi) else { continue };
            let vor = anfang + ab - 1.0;
            if vor > -0.5 && self.hinten_auf(j, e) < frei {
                best = Some(best.map_or(vor, |b| b.min(vor)));
            }
        }
        best
    }

    /// vehicle k stands with its front over rails, and nobody and nothing is right behind it
    fn kann_zurueck(&self, k: usize, u: &Umfeld<'_>) -> bool {
        let n = &*self.netz;
        let f = &self.wagen[k];
        let w = f.sorte.werte();
        let Stueck::Weg(wi) = f.route[f.i] else { return false };
        let front = f.s + w.vorn;
        if f.s < w.hinten + 1.5 || !n.wege[wi as usize].gleis.iter().any(|g| front > g[0] - 0.2 && f.s - w.hinten < g[1]) {
            return false;
        }
        let hinten = [f.punkt(n, -w.hinten - 0.5), f.punkt(n, -w.hinten - 1.3)];
        let frei = |h: &Hindernis| h.art == Art::Verkehr && h.nr == f.nr || hinten.iter().all(|p| h.abstand(Vec3::new(p[0], h.ort.y, p[1])) > w.halb + 0.3);
        u.hindernisse.iter().all(frei)
    }

    /// is there room for vehicle k behind the way `wi`, and no tram on its rails nor about to come before it is over them
    fn bereit(&self, k: usize, wi: u16, weit: f64, bahn: Option<BahnOrt>) -> bool {
        let n = &*self.netz;
        let w = self.wagen[k].sorte.werte();
        let weg = &n.wege[wi as usize];
        let fahrt = self.dauer(k, weit, weg.weg.laenge());
        let mut platz = n.spuren[weg.nach as usize].weg.laenge();
        for (j, g) in self.wagen.iter().enumerate() {
            if j == k {
                continue;
            }
            let gw = g.sorte.werte();
            let dorthin = g.darf.is_some_and(|d| g.route.get(d + 1) == Some(&Stueck::Spur(weg.nach)) && g.i <= d);
            if dorthin {
                platz -= gw.vorn + gw.hinten + LUECKE;
                continue;
            }
            let (gk, gs) = g.stelle(n, -gw.hinten);
            if g.route[g.i] == Stueck::Spur(weg.nach) {
                let hinten = if g.route[gk] == Stueck::Spur(weg.nach) { gs } else { 0.0 };
                // (one that drives on makes room meanwhile)
                platz = platz.min(hinten + (g.v * 0.5 * fahrt).min(8.0));
            }
        }
        // (behind the people's crossing at the mouth, not on it)
        let lang = w.vorn + w.hinten + LUECKE;
        let ende = weg.weg.laenge();
        let mut braucht = lang;
        for z in self.uebergaenge_auf(Stueck::Weg(wi)) {
            if z[1] > ende - lang {
                braucht = braucht.max(z[1] - ende + lang);
            }
        }
        for z in self.uebergaenge_auf(Stueck::Spur(weg.nach)) {
            if z[0] < braucht {
                braucht = braucht.max(z[1] + lang);
            }
        }
        if platz < braucht.min(n.spuren[weg.nach as usize].weg.laenge()) {
            return false;
        }
        if let Some(b) = bahn {
            // (over a square there is room to wait before the rails: there it looks again, vor_gleis)
            for g in weg.gleis.iter().filter(|g| g[0] < lang + 4.0) {
                let (a, e) = (g[2] - b.halb - 1.2, g[3] + b.halb + 1.2);
                if b.s > a && b.s < e {
                    return false;
                }
                let bis = if b.r > 0.0 { a - b.s } else { b.s - e };
                if bis > 0.0 {
                    // (it may speed up all the way: one that has just left its stop comes much sooner than its speed says now)
                    if b.ab + bahn_zeit(bis, b.v) < self.dauer(k, weit, g[1]) + 3.0 {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// may vehicle k drive onto the way `q` of its route, its front `weit` before the line
    fn darf(&self, k: usize, q: usize, weit: f64, bahn: Option<BahnOrt>) -> bool {
        let n = &*self.netz;
        let f = &self.wagen[k];
        let Stueck::Weg(wi) = f.route[q] else { return true };
        let weg = &n.wege[wi as usize];
        // (one junction after the other; and nobody between it and the line: he goes first)
        if f.darf.is_some() || self.wagen.iter().enumerate().any(|(j, g)| j != k && g.route[g.i] == Stueck::Spur(weg.von) && (g.s > f.s || f.route[f.i] != Stueck::Spur(weg.von))) {
            return false;
        }
        let w = f.sorte.werte();
        let ungeduldig = f.gewartet > GEDULD;
        let fahrt = self.dauer(k, weit, weg.weg.laenge());
        for (j, g) in self.wagen.iter().enumerate() {
            if j == k {
                continue;
            }
            let gw = g.sorte.werte();
            // a way that crosses this one or leads into the same lane, or turns off from the same lane, given away and not yet free
            if let Some((d, Stueck::Weg(gi))) = g.darf.and_then(|d| g.route.get(d).map(|p| (d, *p))) {
                if let Some(&(_, frei, ab)) = weg.kreuzt.iter().find(|x| x.0 == gi) {
                    let l = self.hinten_auf(j, d);
                    if l < frei {
                        // (over a square: it is under way and past where the two ways meet about when this one gets there.  This one
                        // sets off too, and waits there if the other takes longer, vor_frueheren)
                        let (er, ich) = ((frei - l) / (0.8 * gw.tempo.min(4.0)), (weit.max(0.0) + ab) / (0.8 * w.tempo.min(4.0)));
                        if ab < w.vorn + w.hinten + 4.0 || g.i < d || g.gewartet > 4 * TAKTE || er > ich + 8.0 {
                            return false;
                        }
                    }
                }
            }
        }
        if !self.bereit(k, wi, weit, bahn) {
            return false;
        }
        // one that has waited long and longer than this one goes first, if only the others on the junction keep it (its room and
        // the rails are free): the ways given away come to an end, so it gets its turn, and nobody waits for one that cannot go.
        // (after very long also when the tram is what keeps it just now: it will have passed, the others' ways over a square take a
        // minute and would keep it for the next tram)
        for (j, g) in self.wagen.iter().enumerate() {
            if j == k || g.gewartet <= 2 * GEDULD || g.gewartet <= f.gewartet {
                continue;
            }
            let Some((gq, gweit)) = self.naechste_kreuzung(j) else { continue };
            let Stueck::Weg(gi) = g.route[gq] else { continue };
            if gweit < 9.0 && g.v < 0.1 && n.wege[gi as usize].von != weg.von && weg.kreuzt.iter().any(|x| x.0 == gi) && self.bereit(j, gi, gweit, if g.gewartet > 3 * GEDULD { None } else { bahn }) {
                return false;
            }
        }
        if ungeduldig {
            return true;
        }
        // those with the right of way that come near
        for (j, g) in self.wagen.iter().enumerate() {
            if j == k {
                continue;
            }
            let Some((gq, gweit)) = self.naechste_kreuzung(j) else { continue };
            let Stueck::Weg(gi) = g.route[gq] else { continue };
            if n.wege[gi as usize].von == weg.von || !weg.kreuzt.iter().any(|x| x.0 == gi) || g.gewartet > 2 * GEDULD {
                continue;
            }
            let gr = n.wege[gi as usize].rang;
            let gzeit = gweit.max(0.0) / g.v.max(1.0);
            let meine = weit.max(0.0) / f.v.max(1.0);
            let vor = gr > weg.rang && gzeit < fahrt + 1.0 || gr == weg.rang && (gzeit < meine - 0.2 && gzeit < fahrt || g.gewartet > f.gewartet + 60 && gweit < 9.0);
            // (one that itself stands without being able to go does not hold up the others)
            if vor && !(g.v < 0.1 && g.gewartet > 5 * TAKTE) {
                return false;
            }
        }
        true
    }

    /// what stands or walks in its corridor: the gap before it, what it is
    /// (`leute`: the town's people, else everything but them: the player's car by itself, then the nearest of the rest.  Another vehicle
    /// that swings out round the car stands before it: did only the nearest count, the next one would follow that one up to the car,
    /// too near to swing out itself, and stand there as long as the car does)
    fn im_weg(&self, k: usize, u: &Umfeld<'_>, weit: f64, leute: bool) -> [Option<(f64, usize)>; 2] {
        let n = &*self.netz;
        let f = &self.wagen[k];
        let w = f.sorte.werte();
        let mitte = f.vor.wagen.pos;
        let mut beide = [None; 2];
        let reich = w.vorn + weit + 3.0;
        for (i, h) in u.hindernisse.iter().enumerate() {
            if (h.art == Art::Passant) != leute {
                continue;
            }
            let best: &mut Option<(f64, usize)> = &mut beide[usize::from(h.art != Art::Wagen)];
            let verkehr = h.art == Art::Verkehr;
            // (the other vehicles: the one ahead and the junctions do it; only one that has swung out into this lane counts here)
            if verkehr && (h.nr == f.nr || !self.wagen.iter().any(|g| g.nr == h.nr && g.aus())) {
                continue;
            }
            let d = h.ort - mitte;
            let r = reich + h.halb[1];
            if d.x * d.x + d.z * d.z > r * r {
                continue;
            }
            // (the ground only under those that are near: there are five hundred of them for every vehicle)
            let ueber = n.gelaende.ueber(h.ort);
            if ueber > 2.0 + FAHRBAHN {
                continue;
            }
            // (the player goes where he likes; the town's people see where this one goes and stay out of it)
            let person = h.art == Art::Figur;
            // (a tram that stands close at its side while it is on the junction: it has the permission, and after a while it goes on
            // past it with less air; where there is none at all it goes back, kann_zurueck)
            let breit = if h.art == Art::Bahn && f.gewartet > 6 * TAKTE && matches!(f.route[f.i], Stueck::Weg(_)) { w.halb + 0.04 } else if leute { w.halb + if ueber > AUF_DEM_GEHWEG { 0.04 } else { NEBEN_LEUTEN } } else { w.halb + SEITLICH };
            // along its way ahead, from its nose on; a person also where it will be in a moment
            // (not the tram: who has the permission over the rails goes on over them)
            for t in if person { &[0.0, 0.7, 1.4][..] } else if leute || h.art == Art::Bahn { &[0.0][..] } else { &[0.0, 0.8][..] } {
                let g = Hindernis { ort: h.ort + h.tempo * *t, ..*h };
                let mut s = w.vorn - 0.4;
                while s < w.vorn + weit {
                    // (the town's people are round: as they measure it themselves, passanten.rs, whichever way they look)
                    let nah = |s: f64| {
                        let p = f.punkt(n, s);
                        if leute {
                            let (dx, dz) = (p[0] - h.ort.x, p[1] - h.ort.z);
                            dx * dx + dz * dz < (breit + LEIB) * (breit + LEIB)
                        } else {
                            g.abstand(Vec3::new(p[0], h.ort.y, p[1])) < breit
                        }
                    };
                    if nah(s) {
                        // (where exactly between this step and the last one)
                        let (mut a, mut b) = (s - 0.6, s);
                        for _ in 0..5 {
                            let m = 0.5 * (a + b);
                            if nah(m) { b = m } else { a = m }
                        }
                        let luecke = b - w.vorn;
                        // (what will be there in a moment: it need not stand before it already, only go slowly)
                        let luecke = if *t > 0.0 { luecke.max(1.2) } else { luecke };
                        if best.is_none_or(|b| luecke < b.0) {
                            *best = Some((luecke, i));
                        }
                        break;
                    }
                    s += 0.6;
                }
            }
            // somebody beside the horse, before the wheels of what it draws: the gap up to those (a metre is kept of it)
            if let Some(vorn) = f.sorte.kasten_vorn().filter(|_| person || leute) {
                let mut s = vorn;
                while s < w.vorn - 0.4 {
                    let p = f.punkt(n, s);
                    if (Vec3::new(p[0], h.ort.y, p[1]) - h.ort).length() < w.halb + LEIB + 0.04 {
                        let luecke = s - vorn + 0.6;
                        if best.is_none_or(|b| luecke < b.0) {
                            *best = Some((luecke, i));
                        }
                        break;
                    }
                    s += 0.3;
                }
            }
            // a tram at a stop in the lane's direction beside it: its people cross the lane
            if h.art == Art::Bahn && h.tempo.length() < 0.3 {
                let (sg, cg) = sincos(h.gier);
                let (a, b) = (f.punkt(n, w.vorn), f.punkt(n, w.vorn + 1.0));
                let gleich = (b[0] - a[0]) * -sg + (b[1] - a[1]) * -cg;
                let q = h.lokal(Vec3::new(a[0], h.ort.y, a[1]));
                // (its nose behind the tram's rear end, the lane to the right of it)
                if gleich > 0.8 && q[0] > 0.0 && q[0] < 5.0 && q[1] < -h.halb[1] + 0.3 {
                    let luecke = -h.halb[1] - q[1];
                    if luecke < weit && best.is_none_or(|b| luecke < b.0) {
                        *best = Some((luecke.max(0.0), i));
                    }
                }
            }
        }
        beide
    }

    /// round something that stands, on the left: how far aside and how long the swing is, if the road has the room (else it cannot be
    /// passed), and whether nothing comes the other way now
    fn vorbei(&self, k: usize, h: &Hindernis, bahn: Option<BahnOrt>) -> Option<(f64, f64, bool)> {
        let n = &*self.netz;
        let f = &self.wagen[k];
        let w = f.sorte.werte();
        let Stueck::Spur(si) = f.route[f.i] else { return None };
        let sp = &n.spuren[si as usize];
        // how far it reaches to the left of the lane's middle, and where it ends along it
        let (sg, cg) = sincos(h.gier);
        let (mut links, mut ende) = (f64::NEG_INFINITY, 0.0f64);
        for (a, b) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            let (x, y) = (a * h.halb[0], b * h.halb[1]);
            let q = [h.ort.x + x * cg - y * sg, h.ort.z - x * sg - y * cg];
            let e = sp.weg.naechster_in(q, f.s.min(sp.weg.laenge()), sp.weg.laenge());
            links = links.max(-e.rechts);
            ende = ende.max(e.s);
        }
        let quer = links + w.halb + SEITLICH + 0.12;
        if quer <= 0.1 {
            return None;
        }
        // the road's left edge (0.35 m from the kerb), the end of the lane (its front back in it before the junction)
        let lang = schwung(quer);
        if quer + w.halb > sp.quer + 0.5 * sp.breite - 0.35 || ende + w.hinten + w.vorn + lang + 0.8 > sp.weg.laenge() {
            return None;
        }
        // nothing comes: every other vehicle whose way meets the corridor beside this lane within the time it takes
        let strecke = ende - f.s + w.hinten + lang;
        let zeit = strecke / (0.6 * w.tempo.min(3.5));
        for (j, g) in self.wagen.iter().enumerate() {
            if j == k {
                continue;
            }
            let e = sp.weg.naechster([g.vor.wagen.pos.x, g.vor.wagen.pos.z]);
            let dort = e.s - f.s;
            if e.abstand < 0.5 * sp.breite + 1.0 && dort > -2.0 && dort < strecke + 6.0 + g.v.max(1.5) * zeit && -e.rechts > 0.8 {
                return Some((quer, lang, false));
            }
        }
        if sp.bahn && quer + w.halb > sp.quer - 1.35 {
            if let Some(b) = bahn {
                let l = self.linie.weg.naechster([h.ort.x, h.ort.z]);
                if (b.s - l.s).abs() < 25.0 + 7.0 * zeit {
                    return Some((quer, lang, false));
                }
            }
        }
        Some((quer, lang, true))
    }

    /// vehicle k drives for a tick
    fn fahren(&mut self, k: usize, u: &Umfeld<'_>, bahn: Option<BahnOrt>, laute: &mut Vec<Laut>) {
        self.route_weiter(k);
        let n = self.netz.clone();
        let w = self.wagen[k].am_hang(&n);
        let (v, s, i) = (self.wagen[k].v, self.wagen[k].s, self.wagen[k].i);
        // how far it must see: to brake gently, and a little
        let weit = v * v / (2.0 * w.bremse) + 1.5 * v + 7.0;
        let mut soll = f64::INFINITY;
        // (the brake it needs to stand or slow down in time)
        let mut muss = 0.0f64;
        let mut halten = |luecke: f64, dann: f64, soll: &mut f64| {
            let d = luecke.max(0.0);
            *soll = soll.min(sqrt(dann * dann + 2.0 * w.bremse * d));
            if v > dann {
                let b = (v * v - dann * dann) / (2.0 * d.max(0.15));
                if b > 0.8 * w.bremse {
                    muss = muss.max(b);
                }
            }
        };
        // the street, the kind, the bends ahead
        {
            let f = &self.wagen[k];
            let mut ds = -w.achse;
            while ds < weit {
                let (q, l) = f.stelle(&n, ds);
                let p = f.route[q];
                let str_ = match p {
                    Stueck::Spur(x) => n.spuren[x as usize].tempo,
                    Stueck::Weg(x) => n.spuren[n.wege[x as usize].nach as usize].tempo,
                };
                let g = str_.min(w.tempo).min(n.bogen(p, l) * sqrt(w.quer)).max(1.0);
                if ds <= 0.6 {
                    soll = soll.min(g);
                } else {
                    halten(ds - 0.6, g, &mut soll);
                }
                ds += 2.0;
            }
        }
        // (how far its front may go until it stops for anything but people)
        let mut will = f64::INFINITY;
        // the vehicle ahead
        if let Some((luecke, gv)) = self.vordermann(k) {
            // (one that drives on makes room meanwhile)
            will = will.min(luecke - LUECKE + if gv > 0.8 { (gv * 4.0).min(14.0) } else { 0.0 });
            // (behind a faster one no closer than half a second)
            halten(luecke - LUECKE - 0.35 * v, gv.min(v), &mut soll);
            if luecke < LUECKE {
                soll = 0.0;
            }
        }
        // the town's edge: the end of the route
        {
            let f = &self.wagen[k];
            let mut l = -f.s;
            for p in &f.route[f.i..] {
                l += n.laenge(*p);
            }
            will = will.min(l - w.vorn - 0.5);
            if l < weit + w.vorn {
                halten(l - w.vorn - 0.5, 0.0, &mut soll);
            }
        }
        // the junctions ahead
        while let Some((q, l)) = self.naechste_kreuzung(k) {
            // (where it stops without the permission: before the line, or before the people's crossing in front of it)
            let halt = self.vor_uebergang(k, l).min(l);
            if halt <= weit + 4.0 && self.darf(k, q, l, bahn) {
                self.darf_nr += 1;
                (self.wagen[k].darf, self.wagen[k].darf_nr) = (Some(q), self.darf_nr);
                continue;
            }
            will = will.min(l);
            if l <= weit + 4.0 {
                halten(l, 0.0, &mut soll);
                if l < 0.15 {
                    soll = 0.0;
                }
            }
            break;
        }
        // what is in the way
        let mut steht_vor = None;
        // (standing too it sees as far as the longest swing begins before something)
        for leute in [false, true] {
            let da = self.im_weg(k, u, weit.max(15.0), leute);
            for (luecke, i) in da.into_iter().flatten() {
                let h = u.hindernisse[i];
                let mut platz = 1.0;
                if h.tempo.length() < 0.1 && steht_vor.is_none_or(|s: (Hindernis, f64)| luecke < s.1) {
                    steht_vor = Some((h, luecke));
                    // round something that stands there: from where the swing has its length up to it
                    let f = &self.wagen[k];
                    if f.quer_ziel == 0.0 && f.quer_bei(-w.hinten) == 0.0 && matches!(h.art, Art::Wagen | Art::Figur | Art::Passant) {
                        if let Some((quer, lang, frei)) = self.vorbei(k, &h, bahn) {
                            let braucht = lang - 0.9;
                            if luecke > braucht {
                                platz = braucht + 1.2;
                                // (not while something else stands or drives before the car)
                                let naeher = da.iter().flatten().any(|x| x.0 < luecke);
                                if frei && !naeher && luecke < braucht + 4.0 && (h.art == Art::Wagen || f.gewartet > 3 * TAKTE) {
                                    self.wagen[k].schwenken(quer);
                                }
                            }
                        }
                    }
                }
                halten(luecke - platz, 0.0, &mut soll);
                if luecke < platz + 0.1 {
                    soll = 0.0;
                }
                if !leute {
                    will = will.min(luecke - platz);
                } else if luecke < 2.5 && winkt(self.wagen[k].gewartet) {
                    will = 0.0;
                }
            }
        }
        // over a square behind another one
        if let Some(l) = self.vor_frueheren(k) {
            will = will.min(l);
            halten(l, 0.0, &mut soll);
            if l < 0.1 {
                soll = 0.0;
            }
        }
        // the rails, when the tram comes after all
        if let Some(l) = bahn.and_then(|b| self.vor_gleis(k, b)) {
            will = will.min(l);
            halten(l, 0.0, &mut soll);
            if l < 0.1 {
                soll = 0.0;
            }
        }
        // the people's crossings and the rails: not onto them without room behind them
        {
            let vor = self.vor_uebergang(k, will);
            if vor < will {
                will = vor;
                halten(will, 0.0, &mut soll);
                if will < 0.1 {
                    soll = 0.0;
                }
            }
            self.wagen[k].will = will.clamp(-1e3, 1e6);
        }
        // in the swing as slowly as its bend wants it, beside what it passes not fast either
        {
            let f = &self.wagen[k];
            let (dq, lang) = (f.quer_ziel - f.quer_von, schwung(f.quer_ziel - f.quer_von));
            if dq != 0.0 && f.weg - w.hinten < f.quer_ab + lang {
                soll = soll.min(sqrt(w.quer * lang * lang / (6.0 * dq.abs())).max(1.2));
            } else if f.quer_ziel != 0.0 {
                soll = soll.min(4.0);
            }
        }
        // back into its lane
        {
            let f = &self.wagen[k];
            if f.quer_ziel != 0.0 && f.quer_bei(w.vorn) == f.quer_ziel {
                // back when nothing is beside it any more
                let spur = match f.route[f.i] {
                    Stueck::Spur(i) => Some(&n.spuren[i as usize].weg),
                    Stueck::Weg(_) => None,
                };
                let frei = u.hindernisse.iter().all(|h| {
                    if h.art == Art::Verkehr || h.art == Art::Bahn {
                        return true;
                    }
                    let Some(spur) = spur else { return true };
                    if (h.ort - f.vor.wagen.pos).length() > 30.0 {
                        return true;
                    }
                    // (its corners along the lane from the vehicle's middle, and to the left of the lane's)
                    let (sg, cg) = sincos(h.gier);
                    let (mut x, mut z) = ((f64::INFINITY, f64::NEG_INFINITY), (f64::INFINITY, f64::NEG_INFINITY));
                    for (a, b) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                        let (u, v) = (a * h.halb[0], b * h.halb[1]);
                        let e = spur.naechster([h.ort.x + u * cg - v * sg, h.ort.z - u * sg - v * cg]);
                        x = (x.0.min(-e.rechts), x.1.max(-e.rechts));
                        z = (z.0.min(e.s - f.s), z.1.max(e.s - f.s));
                    }
                    // (not while it is in the lane beside it, or a little ahead)
                    let halb = w.halb + SEITLICH;
                    !(x.1 > -halb && x.0 < halb && z.1 > -w.hinten - 0.4 && z.0 < w.vorn + 12.0)
                });
                if frei {
                    self.wagen[k].schwenken(0.0);
                }
            }
        }
        // the speed: up by what it can, down as it likes or as it must
        // (the tram stands right before it on the rails it has begun to cross, and cannot get by itself: the player drove it there.
        // It goes back step by step until it is off them, then the tram goes on)
        let zurueck = v == 0.0 && self.wagen[k].gewartet > 10 * TAKTE && steht_vor.is_some_and(|(h, l)| h.art == Art::Bahn && l < 2.0) && self.kann_zurueck(k, u);
        let f = &mut self.wagen[k];
        let dv = soll - v;
        let a = if muss > 0.0 {
            -muss.min(w.not)
        } else if dv >= 0.0 {
            (dv / 0.5).min(w.anzug)
        } else {
            (dv / 0.35).max(-w.bremse * 1.3)
        };
        // (a horse does not jerk)
        let ruck = if a < f.a { 14.0 } else { 2.5 } * DT;
        f.a += clamp(a - f.a, -ruck, ruck);
        let neu = (v + f.a * DT).max(0.0);
        f.v = if soll == 0.0 && neu < 0.05 { 0.0 } else { neu };
        if f.v == 0.0 {
            f.a = f.a.max(0.0);
        }
        let ds = if zurueck && f.v == 0.0 { -ZURUECK * DT } else { 0.5 * (v + f.v) * DT };
        f.weg += ds;
        f.s = s + ds;
        let _ = i;
        // the swing to the side goes with the way
        f.quer = f.quer_bei(0.0);
        while f.i + 1 < f.route.len() && f.s > n.laenge(f.route[f.i]) {
            f.s -= n.laenge(f.route[f.i]);
            f.i += 1;
        }
        // the permission ends when its rear has left the way
        if let Some(d) = f.darf {
            if f.i > d {
                let mut l = f.s;
                for p in &f.route[d + 1..f.i] {
                    l += n.laenge(*p);
                }
                if l > w.hinten + 0.3 {
                    f.darf = None;
                }
            }
        }
        // how long it stands, and what it says to it
        f.pause = f.pause.saturating_sub(1);
        if f.v < 0.05 {
            f.gewartet = f.gewartet.saturating_add(1);
        } else if f.v > 0.5 {
            f.gewartet = 0;
        }
        if let Some((h, luecke)) = steht_vor {
            if matches!(h.art, Art::Wagen | Art::Figur | Art::Passant) && luecke < 12.0 && f.pause == 0 && f.gewartet > 2 * TAKTE {
                let art = if f.sorte.pferd() { if f.gewartet > 8 * TAKTE { LautArt::Wiehern } else { LautArt::Peitsche } } else { LautArt::Hupe };
                laute.push(Laut { art, ort: f.vor.wagen.pos + Vec3::new(0.0, 1.0, 0.0) });
                f.pause = 6 * TAKTE;
            }
        }
    }

    /// the bodies within VOLL of the focus
    fn koerper_setzen(&mut self, fokus: Vec3, h: &mut Hand<'_>) {
        let n = self.netz.clone();
        for f in &mut self.wagen {
            let nach = f.lage(&n);
            let d = nach.wagen.pos - fokus;
            let r = if f.koerper[0].is_some() { VOLL + 8.0 } else { VOLL };
            let da = d.x * d.x + d.z * d.z < r * r;
            let (von, ziel) = (f.kisten(&f.vor), f.kisten(&nach));
            for k in 0..2 {
                let Some(((i0, halb), (i1, _))) = von[k].zip(ziel[k]) else { continue };
                if !da {
                    if let Some(b) = f.koerper[k].take() {
                        h.sim.remove(b);
                    }
                    continue;
                }
                if f.koerper[k].is_none() {
                    f.koerper[k] = h.sim.add(RigidBody::kinematic(Shape::cuboid(halb), i0).with_layers(EBENE_AUTO, u32::MAX)).ok();
                }
                if let Some(b) = f.koerper[k] {
                    h.sim.move_kinematic(b, i1, DT);
                }
            }
        }
    }
}

/// what a save holds of the traffic
#[derive(Clone, Debug, PartialEq)]
pub struct Stand {
    wagen: Vec<(Fahrzeug, [f64; 2])>,
    zufall: u64,
    naechste_nr: u32,
    darf_nr: u32,
    kommt: u32,
    abend: bool,
    /// from before the terrain: the places lie on the flat town
    flach: bool,
}

fn schreib_stueck(w: &mut Writer, s: Stueck) {
    match s {
        Stueck::Spur(i) => {
            w.u8(0);
            w.u16(i);
        }
        Stueck::Weg(i) => {
            w.u8(1);
            w.u16(i);
        }
    }
}

fn schreib_iso(w: &mut Writer, i: &Iso) {
    w.vec3(i.pos);
    for q in [i.rot.x, i.rot.y, i.rot.z, i.rot.w] {
        w.f64(q);
    }
}

fn lies_iso(r: &mut Reader<'_>) -> Result<Iso, SaveError> {
    let p = r.vec3()?;
    let q = Quat::new(r.finite()?, r.finite()?, r.finite()?, r.finite()?);
    Ok(Iso::new(p, q))
}

impl Verkehr {
    /// (g2fix) the traffic with so many vehicles at once by day and in the evening (Teil::neu: MORGENS, ABENDS)
    pub fn mit_zahl(orte: &Orte, morgens: usize, abends: usize) -> Verkehr {
        let netz = Arc::new(Netz::eingebaut(&orte.gelaende).unwrap_or_else(|e| panic!("{e}")));
        let linie = Arc::new(Linie::eingebaut(&orte.gelaende).unwrap_or_else(|e| panic!("{e}")));
        let mut v = Verkehr {
            netz,
            linie,
            uebergaenge: Arc::new(Vec::new()),
            wagen: Vec::new(),
            zufall: Zufall(0x1912_0614),
            naechste_nr: 0,
            darf_nr: 0,
            kommt: 10 * TAKTE,
            abend: false,
            morgens,
            abends,
            sorten: SORTEN,
            gekommen: 0,
            gegangen: 0,
            laengstes_warten: 0,
        };
        v.anfang();
        v
    }
}

impl Teil for Verkehr {
    const PREFIX: &'static str = "verkehr:";
    const TAG: [u8; 4] = *b"VERK";
    /// (3: the terrain wave: the places have their height)
    const VERSION: u16 = 3;
    type Stand = Option<Stand>;

    fn neu(orte: &Orte, _h: &mut Hand<'_>) -> Verkehr {
        Verkehr::mit_zahl(orte, MORGENS, ABENDS)
    }

    fn tick(&mut self, u: &Umfeld<'_>, h: &mut Hand<'_>) {
        let n = self.netz.clone();
        // (where each was when the tick began: what its bodies and the pictures start from)
        for f in &mut self.wagen {
            f.vor = f.lage(&n);
        }
        self.kommen_und_gehen(u, h);
        let bahn = self.bahn_ort(u);
        for k in 0..self.wagen.len() {
            self.fahren(k, u, bahn, h.laute);
            self.laengstes_warten = self.laengstes_warten.max(self.wagen[k].gewartet);
        }
        self.koerper_setzen(u.fokus, h);
    }

    fn hindernisse(&self, out: &mut Vec<Hindernis>) {
        for f in &self.wagen {
            let l = f.lage(&self.netz);
            for (i, halb) in f.kisten(&l).into_iter().flatten() {
                let vorn = i.rot.rotate(Vec3::Z);
                out.push(Hindernis { art: Art::Verkehr, nr: f.nr, ort: self.netz.gelaende.welt(Vec3::new(i.pos.x, FAHRBAHN, i.pos.z)), gier: atan2(-vorn.x, -vorn.z), halb: [halb.x, halb.z], tempo: vorn * f.v });
            }
        }
    }

    fn absichten(&self, out: &mut Vec<Absicht>) {
        let n = &*self.netz;
        for f in &self.wagen {
            let w = f.sorte.werte();
            let hoch = match f.route[f.i] {
                Stueck::Spur(x) => n.spuren[x as usize].tempo,
                Stueck::Weg(x) => n.spuren[n.wege[x as usize].nach as usize].tempo,
            }
            .min(w.tempo);
            out.push(Absicht::neu(Art::Verkehr, f.nr, w.halb, w.vorn + w.hinten, f.v, w.anzug, hoch, f.will.max(0.0), 0.0, |d| f.punkt(n, w.vorn + d)));
        }
    }

    fn dauerlaute(&self, out: &mut Vec<Dauerlaut>) {
        for f in &self.wagen {
            let vorn = f.vor.wagen.rot.rotate(Vec3::Z);
            let art = if f.sorte.pferd() {
                DauerArt::Gespann { tempo: f.v }
            } else {
                // (three gears: the revolutions rise in each and fall with the next)
                let gang = if f.v < 2.2 { 2.2 } else if f.v < 4.4 { 4.4 } else { 7.5 };
                DauerArt::Motor { drehzahl: 520.0 + 900.0 * f.v / gang, gas: clamp(0.15 + f.a / 0.9, 0.05, 1.0) }
            };
            out.push(Dauerlaut { id: (Art::Verkehr as u64) << 32 | f.nr as u64, art, ort: f.vor.wagen.pos + Vec3::new(0.0, 0.6, 0.0), tempo: vorn * f.v });
        }
    }

    fn benutzen(&mut self, _aktion: &str, _story: &mut Story) -> Option<String> {
        None
    }

    fn schreiben(&self, w: &mut Writer) {
        w.u64(self.zufall.0);
        w.u32(self.naechste_nr);
        w.u32(self.darf_nr);
        w.u32(self.kommt);
        w.bool(self.abend);
        w.u32(self.wagen.len() as u32);
        for f in &self.wagen {
            w.u32(f.nr);
            w.u8(f.sorte.nr());
            w.u8(f.farbe);
            w.u32(f.route.len() as u32);
            for s in &f.route {
                schreib_stueck(w, *s);
            }
            w.u32(f.i as u32);
            for x in [f.s, f.v, f.a, f.quer, f.quer_von, f.quer_ziel, f.quer_ab, f.weg, f.will] {
                w.f64(x);
            }
            w.bool(f.darf.is_some());
            w.u32(f.darf.unwrap_or(0) as u32);
            w.u32(f.darf_nr);
            w.u32(f.gewartet);
            w.u32(f.pause);
            schreib_iso(w, &f.vor.wagen);
            schreib_iso(w, &f.vor.pferd);
            w.f64(f.vor.lenkung);
        }
    }

    fn lesen(r: &mut Reader<'_>, version: u16) -> Result<Option<Stand>, SaveError> {
        // (a save of the wave's base: the traffic runs on as it is)
        if r.left() == 0 {
            return Ok(None);
        }
        let zufall = r.u64()?;
        let naechste_nr = r.u32()?;
        // (version 1 had no numbers of the permissions, and no `will`: the next tick finds it)
        let darf_nr = if version < 2 { 0 } else { r.u32()? };
        let kommt = r.u32()?;
        let abend = r.bool()?;
        let n = r.count(60)?;
        let mut wagen = Vec::with_capacity(n);
        for _ in 0..n {
            let nr = r.u32()?;
            let sorte = *Sorte::ALLE.get(r.u8()? as usize).ok_or_else(|| r.malformed("sorte"))?;
            let farbe = r.u8()?;
            let m = r.count(3)?;
            let mut route = Vec::with_capacity(m);
            for _ in 0..m {
                let k = r.u8()?;
                let i = r.u16()?;
                route.push(match k {
                    0 => Stueck::Spur(i),
                    1 => Stueck::Weg(i),
                    _ => return Err(r.malformed("route")),
                });
            }
            let i = r.u32()? as usize;
            if i >= route.len() {
                return Err(r.malformed("route"));
            }
            let mut x = [0.0; 9];
            for y in x.iter_mut().take(if version < 2 { 8 } else { 9 }) {
                *y = r.finite()?;
            }
            if !(0.0..30.0).contains(&x[1]) {
                return Err(r.malformed("tempo"));
            }
            let hat = r.bool()?;
            let d = r.u32()? as usize;
            let nr_darf = if version < 2 { 0 } else { r.u32()? };
            let (gewartet, pause) = (r.u32()?, r.u32()?);
            let vor = Lage { wagen: lies_iso(r)?, pferd: lies_iso(r)?, lenkung: r.finite()? };
            wagen.push((
                Fahrzeug {
                    nr,
                    sorte,
                    farbe,
                    route,
                    i,
                    s: x[0],
                    v: x[1],
                    a: x[2],
                    quer: x[3],
                    quer_von: x[4],
                    quer_ziel: x[5],
                    quer_ab: x[6],
                    darf: hat.then_some(d),
                    darf_nr: nr_darf,
                    will: x[8],
                    gewartet,
                    pause,
                    weg: x[7],
                    vor,
                    koerper: [None, None],
                },
                [0.0; 2],
            ));
        }
        Ok(Some(Stand { wagen, zufall, naechste_nr, darf_nr, kommt, abend, flach: version < 3 }))
    }

    fn uebernehmen(&mut self, st: Option<Stand>, h: &mut Hand<'_>) {
        let Some(st) = st else { return };
        for f in self.wagen.drain(..) {
            for b in f.koerper.into_iter().flatten() {
                h.sim.remove(b);
            }
        }
        let n = self.netz.clone();
        // (a vehicle whose route this town's net does not have stays out: the net is made from the plan)
        self.wagen = st.wagen.into_iter().map(|w| w.0).filter(|f| f.route.iter().all(|s| n.gibt(*s)) && f.route.windows(2).all(|p| n.folgt(p[0], p[1])) && f.darf.is_none_or(|d| d < f.route.len())).collect();
        self.zufall = Zufall(st.zufall);
        self.naechste_nr = st.naechste_nr;
        self.darf_nr = st.darf_nr;
        self.kommt = st.kommt;
        self.abend = st.abend;
        // their bodies where the save left them, with the motion of its last tick
        for f in &mut self.wagen {
            if st.flach {
                f.vor = f.lage(&n);
            }
            let (von, nach) = (f.kisten(&f.vor), f.kisten(&f.lage(&n)));
            for k in 0..2 {
                let Some(((i0, halb), (i1, _))) = von[k].zip(nach[k]) else { continue };
                f.koerper[k] = h.sim.add(RigidBody::kinematic(Shape::cuboid(halb), i1).with_layers(EBENE_AUTO, u32::MAX)).ok();
                if let Some(b) = f.koerper[k] {
                    h.sim.set_moved(b, i0, i1);
                }
            }
        }
    }

    fn summe(&self, s: &mut Summe) {
        s.u(self.zufall.0);
        s.u(self.wagen.len() as u64);
        for f in &self.wagen {
            s.u(f.nr as u64);
            s.f(f.s);
            s.f(f.v);
            s.f(f.quer);
            s.v(f.vor.wagen.pos);
            s.u(f.gewartet as u64);
        }
    }
}

/// the kinds the game has models for (content/modelle.txt): tourer, van, cab, cart
pub const SORTEN: [bool; 4] = [true, true, true, true];
