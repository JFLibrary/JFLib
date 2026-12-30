// panzer_ki -- (Munster) the tanks' own crews: they look for the other side in the town's streets, lay the gun and fire
//
//   Strassen   the town's roads for something as wide as a tank: the middles of the streets between the junctions (netz.rs), a way from
//              one place to another
//   Ki         a crew: whom it fights, what it has seen of it, its way, its patience
//   Lagebild   what it can see of the world in a tick
//
// A crew sees what its commander could: a tank whose hull or turret is not behind the town.  It knows by radio about where the others are,
// drives there along the streets, stops when it sees one, turns its front to it and its gun after it, and fires once the gun rests on the
// place it has chosen: one its shell goes through, if it finds one.  The first shot is the worst; the longer it sees its target the
// better it aims.  It waits for people and cars in its way; where it is stuck it goes back and takes another street.  What is
// broken holds it: without a track it fights where it stands, without a gun it backs away.
//
// A helicopter's crew (luft) flies over the town, stops some hundred metres before whom it has chosen, its nose on him, fires and then goes
// to another side of him before it fires again.

use alloc::collections::BinaryHeap;
use alloc::vec::Vec;

use physics::math::{atan2, clamp, sincos, sqrt};
use physics::{Filter, Simulation, Vec3};
use base::rng::Pcg32;

use crate::bauart::{Antrieb, Gruppe};
use crate::beschuss::{beschuss, strahl, Anflug, Ausgang, Ziel};
use crate::gefecht::weite;
use crate::panzer::{im_rumpf, turm_iso, Auftrag, Panzer, FANG};
use crate::spiel::{gier_von_iso, DT};
use crate::uhren::{messe, zaehle, Uhr};
use crate::umfeld::{Art as Hinderart, Hindernis};
use crate::waffen::{Flug, Munition};
use crate::welt::{EBENE_TUER, EBENE_WELT};

/// a scout car's crew
#[path = "spaeher.rs"]
pub mod spaeher;

/// a street between two junctions: its middle
#[derive(Clone, Debug)]
struct Kante {
    von: usize,
    nach: usize,
    p: Vec<[f64; 2]>,
    lang: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Strassen {
    knoten: Vec<[f64; 2]>,
    kanten: Vec<Kante>,
    /// the streets at each junction one after the other, by their number; where those of junction i begin (its last: i + 1)
    an: Vec<u32>,
    ab: Vec<u32>,
    /// what a street costs besides its length (m): how slow it is, what lies on it (feuerauftrag.rs; empty: nothing)
    zuschlag: Vec<f64>,
}

/// a junction a way may go through next: the cheapest first, of equal ones the one with the lower number
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Naechster(core::cmp::Reverse<(u64, u32)>);

impl Naechster {
    fn neu(kosten: f64, knoten: usize) -> Naechster {
        // (no cost is below 0: their bits stand in the order of their values; + 0.0: a zero has one form)
        Naechster(core::cmp::Reverse(((kosten + 0.0).to_bits(), knoten as u32)))
    }
}

fn d2(a: [f64; 2], b: [f64; 2]) -> f64 {
    let (x, z) = (a[0] - b[0], a[1] - b[1]);
    sqrt(x * x + z * z)
}

impl Strassen {
    /// the ways over open land: junctions and which two are joined (munster.rs)
    pub fn offen((knoten, paare): (Vec<[f64; 2]>, Vec<(usize, usize)>)) -> Strassen {
        let kanten = paare
            .into_iter()
            .map(|(von, nach)| {
                let (a, b) = (knoten[von], knoten[nach]);
                let p = (0..=3).map(|k| { let t = k as f64 / 3.0; [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t] }).collect();
                Kante { von, nach, p, lang: d2(a, b) }
            })
            .collect();
        Strassen::neu(knoten, kanten)
    }

    fn neu(knoten: Vec<[f64; 2]>, kanten: Vec<Kante>) -> Strassen {
        let mut ab = alloc::vec![0u32; knoten.len() + 1];
        let enden = |k: &Kante| [Some(k.von), Some(k.nach).filter(|&n| n != k.von)];
        for n in kanten.iter().flat_map(enden).flatten() {
            ab[n + 1] += 1;
        }
        for i in 0..knoten.len() {
            ab[i + 1] += ab[i];
        }
        let mut frei = ab.clone();
        let mut an = alloc::vec![0u32; ab[knoten.len()] as usize];
        for (i, k) in kanten.iter().enumerate() {
            for n in enden(k).into_iter().flatten() {
                an[frei[n] as usize] = i as u32;
                frei[n] += 1;
            }
        }
        Strassen { knoten, kanten, an, ab, zuschlag: Vec::new() }
    }

    /// the ways of a net whose streets have bends: junctions, the streets' two ends and their points
    pub fn mit_linien(knoten: Vec<[f64; 2]>, linien: Vec<(usize, usize, Vec<[f64; 2]>)>) -> Strassen {
        let kanten = linien.into_iter().map(|(von, nach, p)| { let lang = p.windows(2).map(|w| d2(w[0], w[1])).sum(); Kante { von, nach, p, lang } }).collect();
        Strassen::neu(knoten, kanten)
    }

    /// what a street costs besides its length from now on (m)
    pub fn verteuern(&mut self, strasse: usize, um: f64) {
        self.zuschlag.resize(self.kanten.len(), 0.0);
        self.zuschlag[strasse] = um;
    }

    pub fn zuschlag(&self, strasse: usize) -> f64 {
        self.zuschlag.get(strasse).copied().unwrap_or(0.0)
    }

    /// a street: its points, how long it is
    pub fn strasse(&self, i: usize) -> (&[[f64; 2]], f64) {
        (&self.kanten[i].p, self.kanten[i].lang)
    }

    /// how many streets there are
    pub fn zahl(&self) -> usize {
        self.kanten.len()
    }

    /// the junctions; the streets: between which two, their points, how long (for the checks)
    pub fn netz(&self) -> (&[[f64; 2]], impl Iterator<Item = (usize, usize, &[[f64; 2]], f64)>) {
        (&self.knoten, self.kanten.iter().map(|k| (k.von, k.nach, k.p.as_slice(), k.lang)))
    }

    /// the nearest place on the streets: the street, its point there, how far
    pub fn naechste(&self, q: [f64; 2]) -> Option<(usize, usize, f64)> {
        let mut best: Option<(usize, usize, f64)> = None;
        // (a root is the smaller only where its square is: the roots of the others are not needed)
        let mut quadrat = f64::INFINITY;
        for (i, k) in self.kanten.iter().enumerate() {
            for (j, p) in k.p.iter().enumerate() {
                let (x, z) = (p[0] - q[0], p[1] - q[1]);
                let r = x * x + z * z;
                if best.is_some() && r >= quadrat {
                    continue;
                }
                let d = sqrt(r);
                if best.is_none_or(|b| d < b.2) {
                    (best, quadrat) = (Some((i, j, d)), r);
                }
            }
        }
        best
    }

    /// the way along the streets from one place to another; `meiden`: streets it would rather not take
    pub fn weg(&self, von: [f64; 2], nach: [f64; 2], meiden: &[usize]) -> Vec<[f64; 2]> {
        let _zeit = messe(Uhr::Weg);
        let (Some((ka, ja, _)), Some((kb, jb, _))) = (self.naechste(von), self.naechste(nach)) else { return alloc::vec![nach] };
        let mut aus: Vec<[f64; 2]> = Vec::new();
        let (a, b) = (&self.kanten[ka], &self.kanten[kb]);
        if ka == kb && !meiden.contains(&ka) {
            // along the one street
            if ja <= jb {
                aus.extend(&a.p[ja..=jb]);
            } else {
                aus.extend(a.p[jb..=ja].iter().rev());
            }
            aus.push(nach);
            return aus;
        }
        let (u, ziel, kette) = self.suchen((ka, ja), (kb, jb), meiden);
        if u == a.von {
            aus.extend(a.p[0..=ja].iter().rev());
        } else {
            aus.extend(&a.p[ja..]);
        }
        aus.push(self.knoten[u]);
        for &(i, bis) in kette.iter().rev() {
            let k = &self.kanten[i];
            if k.nach == bis {
                aus.extend(&k.p);
            } else {
                aus.extend(k.p.iter().rev());
            }
            aus.push(self.knoten[bis]);
        }
        if ziel == b.von {
            aus.extend(&b.p[0..=jb]);
        } else {
            aus.extend(b.p[jb..].iter().rev());
        }
        aus.push(nach);
        aus
    }

    /// from one place on a street to another on another one -> the junction it leaves the first by, the one it comes into the last by, the streets between
    /// (the last first, with the junction each leads to)
    fn suchen(&self, (ka, ja): (usize, usize), (kb, jb): (usize, usize), meiden: &[usize]) -> (usize, usize, Vec<(usize, usize)>) {
        let (a, b) = (&self.kanten[ka], &self.kanten[kb]);
        // the shortest way between the junctions (Munster has thousands of them: a heap, and an end as soon as both of the goal's are settled)
        let n = self.knoten.len();
        let mut kosten = alloc::vec![f64::INFINITY; n];
        let mut durch: Vec<Option<usize>> = alloc::vec![None; n];
        let mut fertig = alloc::vec![false; n];
        let teil = |k: &Kante, a: usize, b: usize| -> f64 { k.p[a.min(b)..=a.max(b)].windows(2).map(|w| d2(w[0], w[1])).sum() };
        kosten[a.von] = teil(a, 0, ja);
        kosten[a.nach] = teil(a, ja, a.p.len() - 1);
        let mut offen: BinaryHeap<Naechster> = [a.von, a.nach].into_iter().filter(|&i| kosten[i].is_finite()).map(|i| Naechster::neu(kosten[i], i)).collect();
        while let Some(Naechster(core::cmp::Reverse((_, u)))) = offen.pop() {
            let u = u as usize;
            // (a junction stands in it once for every time it became cheaper: the first counts)
            if core::mem::replace(&mut fertig[u], true) {
                continue;
            }
            if fertig[b.von] && fertig[b.nach] {
                break;
            }
            for &i in &self.an[self.ab[u] as usize..self.ab[u + 1] as usize] {
                let i = i as usize;
                let k = &self.kanten[i];
                let w = if k.von == u { k.nach } else { k.von };
                let c = kosten[u] + k.lang * if meiden.contains(&i) { 6.0 } else { 1.0 } + 8.0 + self.zuschlag(i);
                if c < kosten[w] {
                    (kosten[w], durch[w]) = (c, Some(i));
                    offen.push(Naechster::neu(c, w));
                }
            }
        }
        let (c0, c1) = (kosten[b.von] + teil(b, 0, jb), kosten[b.nach] + teil(b, jb, b.p.len() - 1));
        let ziel = if c0 <= c1 { b.von } else { b.nach };
        // back from the goal to the first junction
        let mut kette: Vec<(usize, usize)> = Vec::new();
        let mut u = ziel;
        while let Some(i) = durch[u] {
            kette.push((i, u));
            let k = &self.kanten[i];
            u = if k.von == u { k.nach } else { k.von };
            if kette.len() > n {
                break;
            }
        }
        (u, ziel, kette)
    }

    /// the same as streets: which ones, along their points or against them, the one it begins on and the one it ends on with them (empty: there is no way)
    pub fn kette(&self, von: (usize, usize), nach: (usize, usize), meiden: &[usize]) -> Vec<(usize, bool)> {
        let _zeit = messe(Uhr::Weg);
        if von.0 == nach.0 {
            return alloc::vec![(von.0, von.1 <= nach.1)];
        }
        let (u, ziel, kette) = self.suchen(von, nach, meiden);
        let (a, b) = (&self.kanten[von.0], &self.kanten[nach.0]);
        if u != a.von && u != a.nach || kette.is_empty() && ziel != u {
            return Vec::new();
        }
        let mut aus = alloc::vec![(von.0, u == a.nach)];
        aus.extend(kette.iter().rev().map(|&(i, bis)| (i, self.kanten[i].nach == bis)));
        aus.push((nach.0, ziel == b.von));
        aus
    }
}

/// what a crew can know in a tick
pub struct Lagebild<'a> {
    pub sim: &'a Simulation,
    pub ziele: &'a [Ziel],
    pub panzer: &'a [Panzer],
    pub hindernisse: &'a [Hindernis],
    pub strassen: &'a Strassen,
    /// the clouds of smoke
    pub wolken: &'a crate::nebel::Nebelbild,
    pub uhr: u64,
    /// what the Pegasus found for this crew's side: whose vehicle, where it probably is (none without it: aufklaerung.rs)
    pub hinweise: &'a [(usize, Vec3)],
    /// the small drones in the air (drohnenflug.rs)
    pub drohnen: &'a [crate::gefecht::Luftziel],
}

impl Lagebild<'_> {
    /// one place can be seen from another
    fn frei(&self, a: Vec3, b: Vec3, luft: f64) -> bool {
        !self.wolken.verdeckt(a, b) && Ki::frei(self.sim, a, b, luft)
    }
}

/// how far a crew sees a tank, how near it goes to one it sees
const SICHT: f64 = 650.0;
/// lower than this nobody sees a helicopter from afar (m above the ground)
pub const TIEF: f64 = 20.0;
const NAH: f64 = 170.0;
/// so long it looks before its first shot (s; and up to as much again)
const REAKTION: f64 = 1.9;
/// how far beside its place it aims at first (rad: 6.5 mils)
const FEHLER: f64 = 0.0065;
/// what cannot turn standing (Werte::kreis) drives round at this speed where another turns on the spot (m/s)
const KRIECHEN: f64 = 2.0;

/// it turns standing: not a car, its wheels only turn it as they roll (fahrwerk.rs; its `kreis` says nothing)
fn dreht_im_stand(p: &Panzer) -> bool {
    p.bau.antrieb != Antrieb::Rad && p.bau.w.kreis == 0.0
}

/// what a crew is doing
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tun {
    Steht,
    Kaempft,
    /// it looks where the other went
    Schaut,
    Faehrt,
    /// for somebody in its way
    Wartet,
    Zurueck,
    Fliegt,
}

/// the weapon a crew takes against this one at this distance: what goes through it, what reaches it, what still has rounds
pub fn waffenwahl(p: &Panzer, z: &Ziel, weit: f64) -> usize {
    let haut = z.bau.haut;
    let mut best = (f64::MIN, p.wahl);
    for (k, (s, w)) in p.waffen.iter().zip(p.bau.w.waffen).enumerate() {
        if s.alle() == 0 || w.rohrwaffe() && !p.kanone_ganz() {
            continue;
        }
        let pen = w.durchschlag - w.abfall * weit * 0.001;
        let wert = match (w.flug, w.munition) {
            (Flug::Lenk, _) => if z.luft { 3.0 } else if haut > 12.0 && weit > 70.0 { 12.0 } else { 2.0 },
            (Flug::Rakete, _) => if z.luft { 0.0 } else if haut < 25.0 { 7.0 } else { 3.0 },
            (_, Munition::Spreng) if w.tempo == 0.0 => if z.luft { 0.0 } else if haut < 14.0 { 6.5 } else { 1.0 },
            // (a gun: how well it goes through; fast ones against what flies)
            _ => (4.0 * pen / haut.max(4.0)).min(9.0) + if z.luft && w.tempo > 0.0 { 8.0 } else { 0.0 } - if z.luft && w.tempo == 0.0 { 4.0 } else { 0.0 },
        };
        // (it does not change for nothing)
        let wert = wert + if k == p.wahl { 0.8 } else { 0.0 } - if s.drin == 0 && s.laedt > 4.0 { 5.0 } else { 0.0 };
        if wert > best.0 {
            best = (wert, k);
        }
    }
    best.1
}

#[derive(Clone, Debug)]
pub struct Ki {
    nr: usize,
    pub tun: Tun,
    /// what holds it up (the tests read it)
    pub wer: Option<(Hinderart, u32)>,
    /// whom it sees, for how long, whom it saw last and where
    pub ziel: Option<usize>,
    gesehen: f64,
    weg_seit: f64,
    zuletzt: Option<Vec3>,
    /// where on the target it aims: in its group's frame; the way of its error
    punkt: (Gruppe, Vec3),
    fehler: [f64; 2],
    durch: bool,
    /// its way, the next point of it, the goal it was made for, when it is made anew (s)
    pub weg: Vec<[f64; 2]>,
    am: usize,
    neu: f64,
    meiden: Vec<usize>,
    /// it wants to go and does not: for how long; it goes back for so long, turning so; it waits for somebody
    klemmt: f64,
    zurueck: f64,
    dreht: f64,
    wartet: f64,
    /// a blow came from there
    blick: Option<(Vec3, f64)>,
    schuesse: u32,
    wurf: u32,
    /// the weapon it thinks best now; a helicopter: from which side of its target it attacks (radians), how long it has been there
    wahl: usize,
    radar: bool,
    /// how much of it was left a moment ago: a heavy blow calls for smoke
    heil: f64,
    winkel: f64,
    dort: f64,
    /// how long it has been in this fight (a helicopter waits behind the others at first)
    dabei: f64,
    /// (a scout car's) where it looks from
    pub spaeht: spaeher::Spaeher,
    /// the small drone it shoots at, for how long (s)
    pub drohne: Option<(u32, f64)>,
}

/// a fight of so many is the tanks' for this long (s)
const WARTEN: f64 = 85.0;
const VIELE: usize = 8;

impl Ki {
    pub fn neu(nr: usize) -> Ki {
        Ki {
            nr,
            tun: Tun::Steht,
            wer: None,
            ziel: None,
            gesehen: 0.0,
            weg_seit: 1.0e6,
            zuletzt: None,
            punkt: (Gruppe::Wanne, Vec3::new(0.0, 1.2, 0.0)),
            fehler: [0.6, 0.4],
            durch: false,
            weg: Vec::new(),
            am: 0,
            neu: 0.0,
            meiden: Vec::new(),
            klemmt: 0.0,
            zurueck: 0.0,
            dreht: 0.0,
            wartet: 0.0,
            blick: None,
            schuesse: 0,
            wurf: 0,
            wahl: 0,
            radar: false,
            heil: 1.0,
            winkel: nr as f64 * 2.4,
            dabei: 0.0,
            drohne: None,
            dort: 0.0,
            spaeht: spaeher::Spaeher::default(),
        }
    }

    /// a shell hit it, coming from that direction
    pub fn getroffen(&mut self, von: Vec3) {
        self.blick = Some((von, 5.0));
        // (its gunner is thrown off for a moment)
        self.gesehen = (self.gesehen - 0.8).max(0.0);
    }

    fn wuerfel(&mut self, uhr: u64) -> Pcg32 {
        self.wurf += 1;
        Pcg32::derive(0x6B69_0000 + self.nr as u64, uhr.wrapping_mul(64) + self.wurf as u64)
    }

    /// can a place be seen from another (the town only)
    fn frei(sim: &Simulation, a: Vec3, b: Vec3, luft: f64) -> bool {
        let w = b - a;
        let l = w.length();
        if l < luft + 0.5 {
            return true;
        }
        zaehle(Uhr::StrahlSicht, 1);
        sim.world().ray_cast(a, w * (1.0 / l), l - luft, &Filter::mask(EBENE_WELT | EBENE_TUER)).is_none()
    }

    /// the nearest find of the Pegasus within so many metres (aufklaerung.rs); `luft`: of those that the E-3A's radar sees in the air
    /// (their height is known: awacs.rs)
    fn hinweis(&self, b: &Lagebild, hier: Vec3, weit: f64, luft: bool) -> Option<Vec3> {
        b.hinweise.iter().map(|h| h.1).filter(|q| (q.y > 0.0) == luft && weite(*q, hier) < weit).min_by(|x, y| weite(*x, hier).total_cmp(&weite(*y, hier)))
    }

    /// whom it sees best: the one it already fights, else the nearest
    fn suchen(&self, b: &Lagebild, auge: Vec3, seite: u8) -> Option<usize> {
        let _zeit = messe(Uhr::Suchen);
        let mut best: Option<(f64, usize)> = None;
        for (i, z) in b.ziele.iter().enumerate() {
            if z.wrack || z.geparkt || z.seite == seite {
                continue;
            }
            let d = weite(z.lage.pos, auge);
            // (what flies is seen from farther, with a radar from farther still)
            let sicht = match (z.luft, self.radar) {
                // (who flies low is lost among the trees and the hills, for a radar too)
                (true, _) if z.ueber < TIEF => 620.0,
                (true, true) => 1400.0,
                (true, false) => 900.0,
                _ => SICHT,
            };
            if d > sicht {
                continue;
            }
            // (what a flak is there for first)
            let d = if z.luft && self.radar { 0.3 * d } else { d };
            if best.is_some_and(|x| d * if Some(i) == self.ziel { 0.6 } else { 1.0 } >= x.0) {
                continue;
            }
            if b.frei(auge, z.turm_mitte(), 1.2) || b.frei(auge, z.wanne_mitte() + Vec3::new(0.0, 0.3, 0.0), 1.8) {
                best = Some((d * if Some(i) == self.ziel { 0.6 } else { 1.0 }, i));
            }
        }
        best.map(|x| x.1)
    }

    /// the place to aim at: one the shell goes through and the town leaves free, the more it breaks there the better
    fn zielpunkt(&mut self, b: &Lagebild, p: &Panzer, z: &Ziel, m: Vec3) {
        let _zeit = messe(Uhr::Zielpunkt);
        let w = p.waffe();
        let (wm, wh, tm, th) = (z.bau.mitte, z.bau.halb, z.bau.turm_mitte, z.bau.turm_halb);
        let punkte = [
            (Gruppe::Turm, tm),
            (Gruppe::Wanne, wm),
            (Gruppe::Wanne, wm + Vec3::new(0.0, -0.45 * wh.y, 0.0)),
            (Gruppe::Turm, tm + Vec3::new(0.5 * th.x, -0.4 * th.y, 0.0)),
            (Gruppe::Turm, tm + Vec3::new(-0.5 * th.x, -0.4 * th.y, 0.0)),
            (Gruppe::Wanne, wm + Vec3::new(0.0, 0.0, 0.55 * wh.z)),
            (Gruppe::Wanne, wm + Vec3::new(0.0, 0.0, -0.55 * wh.z)),
            (Gruppe::Wanne, wm + Vec3::new(0.5 * wh.x, 0.1, 0.0)),
            (Gruppe::Wanne, wm + Vec3::new(-0.5 * wh.x, 0.1, 0.0)),
        ];
        let mut best: Option<(f64, (Gruppe, Vec3), bool)> = None;
        for (k, (g, q)) in punkte.into_iter().enumerate() {
            let o = z.iso(g).transform_point(q);
            let d = (o - m).normalize_or_zero();
            let weit = (o - m).length();
            if !b.frei(m, o, 1.5) {
                continue;
            }
            let a = Anflug { von: m, richtung: d, kaliber: w.kaliber, pfeil: w.pfeil(), durchschlag: w.durchschlag - w.abfall * weit * 0.001, splitter: w.splitter, wirkung: w.wirkung, nr: 1000 + k as u32 };
            let Some(e) = beschuss(z, &a) else { continue };
            let durch = e.ausgang == Ausgang::Durchschlagen;
            let wert = if durch { 10.0 + 4.0 * e.struktur + e.teile.iter().map(|t| t.1).sum::<f64>() } else if e.kette.is_some() { 3.0 } else { 1.0 - 0.001 * e.wirksam } - 0.05 * k as f64;
            if best.is_none_or(|x| wert > x.0) {
                best = Some((wert, (g, q), durch));
            }
        }
        if let Some((_, q, durch)) = best {
            (self.punkt, self.durch) = (q, durch);
        }
    }

    /// what the crew does in this tick
    pub fn tick(&mut self, b: &Lagebild) -> Auftrag {
        let p = &b.panzer[self.nr];
        let l = p.lage(b.sim);
        let turm = turm_iso(&p.bau, &l, p.turm);
        let auge = turm.transform_point(Vec3::new(0.0, p.bau.turm_mitte.y + p.bau.turm_halb.y + 0.25, 0.0));
        let seite = p.seite;
        let mut a = Auftrag::default();
        self.radar = p.bau.w.radar;
        // (smoke after a heavy blow)
        let nebel = p.schaden.struktur < self.heil - 0.12 && p.nebel > 0;
        self.heil = p.schaden.struktur;
        if p.flug.is_some() && p.traegt() {
            return self.luft(b, p, &l);
        }
        if p.bau.w.haubitze {
            return self.haubitze(b, p, &l, nebel);
        }
        // ---- look (a fifth of a second between two looks, each crew in its own tick)
        if (b.uhr + 3 * self.nr as u64).is_multiple_of(12) {
            let neu = self.suchen(b, auge, seite);
            if neu != self.ziel {
                if neu.is_some() {
                    let mut w = self.wuerfel(b.uhr);
                    // (whom the Pegasus had announced it expects)
                    let erwartet = neu.is_some_and(|n| b.hinweise.iter().any(|h| h.0 == n));
                    self.gesehen = -w.f64() * REAKTION * if erwartet { 0.3 } else { 1.0 };
                    self.fehler = [w.f64() * 2.0 - 1.0, w.f64() * 2.0 - 1.0];
                    self.punkt = (Gruppe::Wanne, b.ziele[neu.unwrap_or(0)].bau.mitte);
                } else {
                    self.weg_seit = 0.0;
                }
                self.ziel = neu;
            }
        }
        if let Some((_, t)) = self.blick.as_mut() {
            *t -= DT;
            if *t <= 0.0 {
                self.blick = None;
            }
        }
        // ---- the gun
        let muendung = p.bohrung(b.sim).0;
        if let Some(i) = self.ziel {
            let z = &b.ziele[i];
            self.gesehen += DT;
            self.weg_seit = 0.0;
            self.zuletzt = Some(z.lage.pos);
            if (b.uhr + 3 * self.nr as u64).is_multiple_of(40) {
                self.wahl = waffenwahl(p, z, weite(z.lage.pos, l.pos));
                self.zielpunkt(b, p, z, muendung);
            }
            a = self.schiessen(b, p, z, &l, i);
            self.drohne = None;
        } else if let Some(auf) = self.drohne(b, p, &l, auge, muendung) {
            self.weg_seit += DT;
            a = auf;
        } else {
            self.weg_seit += DT;
            a.richten = match (self.blick, self.zuletzt) {
                (Some((d, _)), _) => Some([im_rumpf(&l, d)[0], 0.0]),
                // (it keeps the place in its sight for a while)
                (None, Some(q)) if self.weg_seit < 6.0 => Some([im_rumpf(&l, q - l.pos)[0], 0.01]),
                // (the gun waits where the Pegasus heard one of them)
                _ => match self.hinweis(b, l.pos, 2400.0, true).filter(|_| p.bau.w.radar).or(self.hinweis(b, l.pos, 900.0, false)) {
                    Some(q) => Some([im_rumpf(&l, q - l.pos)[0], 0.01]),
                    None => Some([0.0, 0.02]),
                },
            };
        }
        a.nebel = nebel;
        // ---- the way (who works rather than fights stays where he is)
        if p.mast.is_some() && p.kopf_ganz() && p.faehrt() {
            self.spaehen(b, p, &l, &mut a);
        } else if p.faehrt() && !p.bau.art.dienst() {
            self.fahren(b, p, &l, &mut a);
        } else {
            (a.bremse, self.klemmt) = (true, 0.0);
            self.tun = if self.ziel.is_some() { Tun::Kaempft } else { Tun::Steht };
        }
        a
    }

    /// nobody else is there: a small drone of the other side near by.  It is heard only from close, a flak finds it from farther; then the machine
    /// gun or an automatic cannon at it, wide at first
    fn drohne(&mut self, b: &Lagebild, p: &Panzer, l: &physics::Iso, auge: Vec3, muendung: Vec3) -> Option<Auftrag> {
        if b.drohnen.is_empty() {
            self.drohne = None;
            return None;
        }
        let mal = if self.radar { 3.0 } else { 1.0 };
        let z = b.drohnen.iter().filter(|z| z.seite != p.seite && (z.ort - auge).length() < z.laut * mal && b.frei(auge, z.ort, z.halb + 0.3))
            .min_by(|x, y| (x.ort - auge).length().total_cmp(&(y.ort - auge).length()))?;
        let seit = self.drohne.filter(|d| d.0 == z.nr).map_or(0.0, |d| d.1) + DT;
        self.drohne = Some((z.nr, seit));
        // (which of its weapons is for that: the first that fires fast and straight, else the machine gun beside the gun)
        let kanone = p.bau.w.waffen.iter().position(|w| w.tempo > 0.0 && w.flug == Flug::Geschoss && w.kaliber < 60.0);
        let v0 = kanone.map_or(900.0, |k| p.bau.w.waffen[k].v0);
        let weit = (z.ort - muendung).length();
        let t = weit / v0;
        let (s, c) = sincos(0.9 * seit + self.nr as f64);
        let um = (0.55 + 0.010 * weit) * if self.radar { 0.4 } else { 1.0 } / (1.0 + 0.12 * seit);
        let ziel = z.ort + z.v * t + Vec3::new(c * um, 0.5 * 9.81 * t * t + s * um, 0.0);
        let soll = im_rumpf(l, ziel - muendung);
        let mut a = Auftrag { richten: Some(soll), waffe: kanone.map(|k| k as u8), ..Auftrag::default() };
        let liegt = game::camera::wrap_angle(soll[0] - p.turm).abs() < 0.012 && (soll[1] - p.rohr).abs() < 0.012;
        if liegt && seit > REAKTION && (b.uhr + 11 * self.nr as u64) % 100 < 55 {
            match kanone {
                Some(_) => a.feuer = p.geladen() >= 1.0 && p.granaten() > 0 && p.kanone_ganz(),
                None => a.mg = true,
            }
        }
        Some(a)
    }

    /// the gun on the target: ahead of where it is, above it for the drop; the shot when it rests there
    fn schiessen(&mut self, b: &Lagebild, p: &Panzer, z: &Ziel, l: &physics::Iso, nr: usize) -> Auftrag {
        let _zeit = messe(Uhr::Richten);
        let (w, rechner) = (p.waffe(), p.bau.w.rechner);
        let zapfen = turm_iso(&p.bau, l, p.turm).transform_point(Vec3::new(0.0, p.bau.zapfen[0], p.bau.zapfen[1]));
        let punkt = z.iso(self.punkt.0).transform_point(self.punkt.1);
        let weit = (punkt - zapfen).length();
        let t = weit / w.v0;
        // (the longer it looks the better; a computer helps, a broken sight does not)
        let v = z.tempo.length();
        let ruhe = 1.0 / (1.0 + 0.45 * self.gesehen.max(0.0) + 0.35 * self.schuesse as f64);
        let um = weit * FEHLER * ruhe * if rechner { 0.45 } else { 1.0 } * if p.optik_ganz() { 1.0 } else { 3.0 } + 0.10 * v * ruhe;
        // (a tank's gun is not made for what flies)
        let um = um + match z.luft {
                true if !self.radar => (0.012 * weit + 0.06 * v) * if w.tempo > 0.0 { 0.35 } else { 1.0 },
                // (a radar's crew fires itself in: wide at first, dead on after some seconds)
                true => 0.030 * weit * (1.0 - self.gesehen / 8.0).max(0.0),
                false => 0.0,
            };
        let quer = Vec3::new(punkt.z - zapfen.z, 0.0, -(punkt.x - zapfen.x)).normalize_or_zero();
        let ziel = punkt + z.tempo * t + Vec3::new(0.0, 0.5 * 9.81 * t * t + self.fehler[1] * um * 0.7, 0.0) + quer * (self.fehler[0] * um);
        let soll = im_rumpf(l, ziel - zapfen);
        let mut a = Auftrag { richten: Some(soll), waffe: Some(self.wahl as u8), ..Auftrag::default() };
        // (a missile flies there by itself once it has seen its target for a moment)
        if w.flug == Flug::Lenk {
            a.richten = Some(im_rumpf(l, punkt - zapfen));
            a.feuer = p.fang.is_some_and(|f| f.0 == nr && f.1 >= FANG) && p.geladen() >= 1.0 && self.gesehen > 3.0 && (b.uhr + 47 * self.nr as u64).is_multiple_of(if p.flug.is_some() { 600 } else { 280 });
            return a;
        }
        let dt = game::camera::wrap_angle(soll[0] - p.turm).abs();
        let dr = (soll[1] - p.rohr).abs();
        // (an automatic cannon fires bursts: it may begin a little beside)
        let schnell = w.tempo > 0.0;
        let genau = (if schnell { 1.1 } else { 0.35 } / weit.max(5.0)).max(if schnell { 0.004 } else { 0.0015 });
        let ruhig = if rechner { 12.0 } else { 1.2 };
        if dt < genau && dr < genau && self.gesehen > REAKTION && p.geladen() >= 1.0 && p.granaten() > 0 && p.kanone_ganz() && p.tempo(b.sim).abs() < ruhig {
            // (nothing of the town, nobody of its own and no ambulance in the way)
            let (m, r) = p.bohrung(b.sim);
            let frei = match strahl(b.sim, b.ziele, Some(p.nr), m, r, weit + 30.0) {
                None => true,
                Some(x) => x.panzer == Some(nr) || x.panzer.is_some_and(|k| b.ziele[k].seite != p.seite && b.ziele[k].bau.sanitaet.is_none()) || x.t > weit - 2.5 && x.panzer.is_none(),
            };
            if frei {
                // (bursts of a second, a breath between them)
                a.feuer = !schnell || (b.uhr + 11 * self.nr as u64) % 100 < 62;
                if !schnell || (b.uhr + 11 * self.nr as u64).is_multiple_of(33) {
                    self.schuesse += 1;
                    let mut w = self.wuerfel(b.uhr);
                    self.fehler = [w.f64() * 2.0 - 1.0, w.f64() * 2.0 - 1.0];
                }
            }
        }
        a
    }

    /// a howitzer's crew: it stays where it is and fires over everything at whom the others report, a shell a few metres off each time
    fn haubitze(&mut self, b: &Lagebild, p: &Panzer, l: &physics::Iso, nebel: bool) -> Auftrag {
        let mut a = Auftrag { bremse: true, nebel, ..Auftrag::default() };
        self.tun = Tun::Steht;
        let neu = b.ziele.iter().enumerate().filter(|(_, z)| !z.wrack && !z.geparkt && !z.luft && z.seite != p.seite && weite(z.lage.pos, l.pos) > 120.0).min_by(|x, y| weite(x.1.lage.pos, l.pos).total_cmp(&weite(y.1.lage.pos, l.pos))).map(|x| x.0);
        if neu != self.ziel || self.schuesse as u64 != p.schuss.map_or(0, |s| s.nr as u64) {
            // (another place for every shell)
            self.ziel = neu;
            self.schuesse = p.schuss.map_or(0, |s| s.nr);
            let mut w = self.wuerfel(b.uhr);
            self.fehler = [w.f64() * 2.0 - 1.0, w.f64() * 2.0 - 1.0];
        }
        let Some(i) = self.ziel else { return a };
        self.tun = Tun::Kaempft;
        let z = &b.ziele[i];
        let (_, _, t) = p.bogen(l, z.lage.pos);
        // (where he will be, if he drives on as he does)
        // (nearer where the Pegasus reported him)
        let streut = if b.hinweise.iter().any(|h| h.0 == i) { 8.0 } else { 17.0 };
        let ort = z.lage.pos + z.tempo * (0.7 * t) + Vec3::new(self.fehler[0] * streut, 0.0, self.fehler[1] * streut);
        a.bogen = Some(ort);
        let (q, _, _) = p.bogen(l, ort);
        a.feuer = p.geladen() >= 1.0 && game::camera::wrap_angle(q[0] - p.turm).abs() < 0.006 && (q[1] - p.rohr).abs() < 0.006;
        a
    }

    /// a helicopter's crew: above the town to its place beside the target, the nose on him, then the weapons
    fn luft(&mut self, b: &Lagebild, p: &Panzer, l: &physics::Iso) -> Auftrag {
        let mut a = Auftrag::default();
        let Some(f) = p.flug.as_ref() else { return a };
        self.tun = Tun::Fliegt;
        // whom: the nearest of the others, those in the air last
        if (b.uhr + 3 * self.nr as u64).is_multiple_of(30) || self.ziel.is_some_and(|i| b.ziele[i].wrack) {
            let wert = |z: &Ziel| weite(z.lage.pos, l.pos) + if z.luft { 400.0 } else { 0.0 };
            let neu = b.ziele.iter().enumerate().filter(|(_, z)| !z.wrack && !z.geparkt && z.seite != p.seite).min_by(|x, y| wert(x.1).total_cmp(&wert(y.1))).map(|x| x.0);
            if neu != self.ziel {
                (self.ziel, self.gesehen, self.dort) = (neu, 0.0, 0.0);
                self.punkt = neu.map_or(self.punkt, |i| (Gruppe::Wanne, b.ziele[i].bau.mitte));
            }
        }
        let boden = l.pos.y - f.ueber;
        // ---- among many the tanks begin: it hangs low where it is, until its time has come or somebody has hit it
        self.dabei += DT;
        if b.ziele.len() >= VIELE && self.dabei < WARTEN + 9.0 * (self.nr % 4) as f64 && self.blick.is_none() && p.schaden.struktur >= 1.0 {
            a.hoch = if f.ueber < 9.0 { 1 } else if f.ueber > 14.0 { -1 } else { 0 };
            return a;
        }
        let Some(i) = self.ziel else {
            // (nobody left: it stays up there)
            a.hoch = i8::from(f.ueber < 40.0);
            return a;
        };
        let z = &b.ziele[i];
        // ---- the place it attacks from: some hundred metres off, another side after every few shots, or when it was hit
        let fern = if p.waffen.iter().zip(p.bau.w.waffen).any(|(s, w)| w.flug == Flug::Lenk && s.alle() > 0) { 560.0 } else { 260.0 };
        let (si, co) = sincos(self.winkel);
        let ort = Vec3::new(z.lage.pos.x + fern * si, 0.0, z.lage.pos.z + fern * co);
        let hin = Vec3::new(ort.x - l.pos.x, 0.0, ort.z - l.pos.z);
        let weit = hin.length();
        self.dort = if weit < 90.0 { self.dort + DT } else { 0.0 };
        if self.blick.take().is_some() || self.dort > 13.0 || self.schuesse > 24 {
            let mut w = self.wuerfel(b.uhr);
            self.winkel += (0.9 + 0.9 * w.f64()) * if w.f64() < 0.5 { -1.0 } else { 1.0 };
            (self.dort, self.schuesse) = (0.0, 0);
        }
        // ---- up: over what stands before it
        let v = b.sim.velocity(p.koerper).map_or(Vec3::ZERO, |v| v.0);
        let voraus = Vec3::new(v.x, 0.0, v.z);
        let frei = voraus.length() < 4.0 || b.sim.world().ray_cast(l.pos + Vec3::new(0.0, 1.0, 0.0), voraus.normalize_or_zero(), 40.0 + 3.2 * voraus.length(), &Filter::mask(EBENE_WELT)).is_none();
        let soll = boden.max(z.lage.pos.y) + 35.0 + 6.0 * (self.nr % 3) as f64;
        a.hoch = if !f.luft || !frei || l.pos.y < soll - 4.0 { 1 } else if l.pos.y > soll + 14.0 && weit < 200.0 { -1 } else { 0 };
        // ---- there, then the nose on the target
        let zu = z.wanne_mitte() - l.pos;
        let sieht = b.frei(l.transform_point(p.bau.optik), z.wanne_mitte(), 3.0);
        let reist = weit > 90.0;
        let kurs = im_rumpf(l, if reist { hin } else { zu })[0];
        a.seite = -clamp(1.6 * kurs, -1.0, 1.0);
        a.vor = if reist && f.ueber > 18.0 { clamp(weit / 260.0, 0.2, 0.85) * clamp(1.3 - 1.2 * kurs.abs(), 0.0, 1.0) } else { 0.0 } * if frei { 1.0 } else { 0.0 };
        if !sieht || zu.length() > 900.0 {
            self.gesehen = 0.0;
            return a;
        }
        self.gesehen += DT;
        if (b.uhr + 3 * self.nr as u64).is_multiple_of(40) {
            self.wahl = waffenwahl(p, z, zu.length());
        }
        let nase = im_rumpf(l, zu)[0].abs();
        let s = self.schiessen(b, p, z, l, i);
        a.richten = s.richten;
        a.waffe = s.waffe;
        let w = p.waffe();
        a.feuer = match w.flug {
            Flug::Lenk => s.feuer,
            // (a salvo when the nose is on him)
            Flug::Rakete => nase < 0.06 && zu.length() < 480.0 && (b.uhr + 11 * self.nr as u64) % 260 < 70,
            Flug::Geschoss => f.folgt && zu.length() < 700.0 && (b.uhr + 11 * self.nr as u64) % 130 < 60,
        };
        if a.feuer && b.uhr.is_multiple_of(30) {
            self.schuesse += 1;
        }
        a
    }

    /// where it goes, how it steers there
    fn fahren(&mut self, b: &Lagebild, p: &Panzer, l: &physics::Iso, a: &mut Auftrag) {
        let _zeit = messe(Uhr::Fahren);
        let hier = [l.pos.x, l.pos.z];
        let v = p.tempo(b.sim);
        let seite = p.seite;
        // ---- back out of where it is stuck
        self.tun = Tun::Steht;
        self.wer = None;
        if self.zurueck > 0.0 {
            self.tun = Tun::Zurueck;
            self.zurueck -= DT;
            (a.vor, a.seite) = (-0.8, self.dreht);
            if self.zurueck <= 0.0 {
                self.neu = 0.0;
            }
            return;
        }
        // ---- a target in sight: it stands and shows it its front; from afar, or where its shells do nothing, it goes on nearer
        // (schwimmen.rs: who swims goes on to the other bank first)
        if let Some(i) = self.ziel.filter(|_| !p.quert()) {
            let z = &b.ziele[i];
            let d = weite(z.lage.pos, l.pos);
            let naeher = d > NAH * 1.6 || !self.durch && d > 45.0 && self.gesehen > 6.0;
            if !naeher || p.geladen() >= 1.0 && self.gesehen < 12.0 {
                let w = im_rumpf(l, z.lage.pos - l.pos)[0];
                a.bremse = v.abs() > 0.3;
                self.tun = Tun::Kaempft;
                // (turning it would only take its gun off the target while that is laid; what cannot turn standing keeps still and
                // leaves it to its turret)
                let dreht = dreht_im_stand(p) || p.bau.w.schwenk < core::f64::consts::PI;
                if dreht && w.abs() > 0.35 && (p.geladen() < 0.6 || w.abs() > 1.4) {
                    a.bremse = false;
                    a.seite = -clamp(1.5 * w, -0.7, 0.7);
                    if !dreht_im_stand(p) {
                        a.vor = KRIECHEN / p.bau.w.vor;
                    }
                }
                (self.klemmt, self.neu) = (0.0, 0.0);
                return;
            }
        }
        // (it looks a moment at where the other went)
        if self.weg_seit < 2.5 && self.zuletzt.is_some() && self.ziel.is_none() {
            self.tun = Tun::Schaut;
            a.bremse = true;
            return;
        }
        // ---- the way to the nearest of the others
        self.neu -= DT;
        if self.neu <= 0.0 {
            self.neu = 9.0;
            let ziel = b.ziele.iter().filter(|z| !z.wrack && !z.geparkt && z.seite != seite).min_by(|x, y| weite(x.lage.pos, l.pos).total_cmp(&weite(y.lage.pos, l.pos)));
            // (a find of the Pegasus not too far off goes before)
            let ziel = self.hinweis(b, l.pos, 1400.0, false).or(ziel.map(|z| z.lage.pos));
            match ziel {
                Some(z) => {
                    self.weg = b.strassen.weg(hier, [z.x, z.z], &self.meiden);
                    self.am = 0;
                }
                None => self.weg.clear(),
            }
        }
        if self.weg.is_empty() {
            a.bremse = true;
            return;
        }
        // the first point of the way it has not reached, a little ahead
        while self.am + 1 < self.weg.len() && (d2(self.weg[self.am], hier) < 5.5 || d2(self.weg[self.am + 1], hier) < d2(self.weg[self.am], self.weg[self.am + 1])) {
            self.am += 1;
        }
        let ende = self.am + 1 >= self.weg.len();
        let q = self.weg[self.am];
        let w = im_rumpf(l, Vec3::new(q[0], l.pos.y, q[1]) - l.pos)[0];
        if ende && d2(q, hier) < 9.0 {
            a.bremse = true;
            return;
        }
        a.seite = -clamp(1.9 * w, -1.0, 1.0);
        self.tun = Tun::Faehrt;
        // how fast: by the bends that come, by how straight it stands to its way
        let mut biegt = 0.0f64;
        let mut vorher = [q[0] - hier[0], q[1] - hier[1]];
        let mut lang = 0.0;
        for k in self.am..(self.am + 5).min(self.weg.len() - 1) {
            let s = [self.weg[k + 1][0] - self.weg[k][0], self.weg[k + 1][1] - self.weg[k][1]];
            let wi = game::camera::wrap_angle(atan2(s[1], s[0]) - atan2(vorher[1], vorher[0])).abs();
            lang += d2(self.weg[k], self.weg[k + 1]);
            if s[0].abs() + s[1].abs() > 0.5 && lang < 22.0 {
                biegt = biegt.max(wi);
                vorher = s;
            }
        }
        // (a scout car is there and gone before the others)
        let reise = (0.62 * p.bau.w.vor).min(if p.mast.is_some() { 14.0 } else { 9.5 });
        let tempo = (reise / (1.0 + 2.6 * biegt)).max(2.4) * clamp(1.25 - 1.3 * w.abs(), 0.0, 1.0);
        // (what cannot turn standing drives round instead)
        let steht = dreht_im_stand(p);
        let tempo = if steht { tempo } else { tempo.max(KRIECHEN) };
        let mut vor = if w.abs() > 0.95 && steht { 0.0 } else { tempo / p.bau.w.vor };
        if v > tempo + 1.5 {
            vor = 0.0;
        }
        // ---- somebody in the way
        let (hx, hz) = (p.bau.halb.x + 0.45, p.bau.halb.z);
        let brems = 2.5 + v * v / 5.0;
        let gier = gier_von_iso(l) + core::f64::consts::PI;
        let (s, c) = sincos(gier);
        // [to its right, to its front]
        let lokal = |q: Vec3| {
            let d = q - l.pos;
            [d.x * c - d.z * s, -d.x * s - d.z * c]
        };
        let mut halt = false;
        let mut fest = false;
        for h in b.hindernisse {
            if h.art == Hinderart::Wagen && h.nr >= 1 {
                continue;
            }
            let r = h.halb[0].max(h.halb[1]);
            let q = lokal(h.ort);
            if q[0].abs() < hx + r && q[1] > 0.0 && q[1] < hz + r + brems {
                halt = true;
                self.wer = Some((h.art, h.nr));
                fest |= h.tempo.length() < 0.2 && h.art != Hinderart::Passant;
            }
        }
        for (i, z) in b.ziele.iter().enumerate() {
            if i == self.nr {
                continue;
            }
            let q = lokal(z.lage.pos);
            if q[0].abs() < hx + 2.0 && q[1] > 0.0 && q[1] < hz + 3.6 + brems {
                halt = true;
                fest |= z.tempo.length() < 0.2;
            }
        }
        if halt && vor > 0.0 {
            vor = 0.0;
            self.tun = Tun::Wartet;
            a.bremse = v > 0.4;
            self.wartet += DT;
            // (what stands there for good: round it, or another street)
            if self.wartet > if fest { 5.0 } else { 14.0 } {
                self.stecken(b, hier);
            }
        } else {
            self.wartet = 0.0;
        }
        a.vor = vor;
        // ---- stuck on something (also what only creeps round: a fast one does that with less of its throttle than others start with)
        if !halt && vor > (0.8 * KRIECHEN / p.bau.w.vor).min(0.12) && v < 0.35 && !p.wartet_am_ufer() {
            self.klemmt += DT;
            if self.klemmt > 2.2 {
                self.stecken(b, hier);
            }
        } else {
            self.klemmt = (self.klemmt - 2.0 * DT).max(0.0);
        }
    }

    /// back a little, and the next time another street
    fn stecken(&mut self, b: &Lagebild, hier: [f64; 2]) {
        (self.klemmt, self.wartet) = (0.0, 0.0);
        let mut w = self.wuerfel(b.uhr);
        self.zurueck = 1.8 + 1.6 * w.f64();
        self.dreht = if w.f64() < 0.5 { 0.8 } else { -0.8 };
        if let Some((k, _, _)) = b.strassen.naechste(self.weg.get(self.am).copied().unwrap_or(hier)) {
            if self.meiden.len() >= 4 {
                self.meiden.remove(0);
            }
            self.meiden.push(k);
        }
    }
}
