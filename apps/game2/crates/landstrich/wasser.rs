//! The water: the great rivers with their islands, side arms and deltas, the streams the relief gathered, lakes, the sea, ditches; the beds they lie in, how
//! they run, what their banks are.  Everything that runs is a band (a middle line with a half width and a level at every point), everything that
//! stands a ring of points with one level.

use crate::baeche::{self, Wohin};
use crate::flusslauf::{gleich, misch, richtung, runden, wandern, weit, P};
use crate::form::{Feld, Roh, Strom};
use crate::landschaft::{Gestein, Plan};
use crate::math::{cos, powf, sin, sqrt};
use crate::noise::{grad, rand01, smooth, sqrt_fast};
use crate::seen::{richten, sichel, ufer_ziehen, See, Seeart, Seekarte, Weiherkarte};
use crate::stroeme::{Fluss, Muendung};
use crate::umriss::Korb;
use crate::{lot, vom_platz, Verzeichnis, Werk};
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// a stream from its head down to what it runs into (all bands but the great rivers, as older parts ask for them)
#[derive(Clone, Debug)]
pub struct Bach {
    pub punkte: Vec<P>,
    pub spiegel: Vec<f32>,
    pub halb: Vec<f32>,
}

/// what a band is
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Gewaesser {
    /// a great river of the plan (half wider than 11 m somewhere)
    Strom,
    /// a stream so large that it has a name and bridges
    Fluss,
    Bach,
    /// an arm round an island, a delta's arm
    Nebenarm,
    /// for ships: straight, level from lock to lock
    Kanal,
    /// a ditch in a bog or in the marsh, its water stands
    Graben,
}

/// something that runs, downstream
#[derive(Clone, Debug)]
pub struct Band {
    pub art: Gewaesser,
    /// empty: it has none
    pub name: String,
    pub punkte: Vec<P>,
    /// half as wide, at every point
    pub halb: Vec<f32>,
    /// the water's surface, at every point (it never rises downstream; a canal is level from lock to lock and may)
    pub spiegel: Vec<f32>,
    pub nach: Wohin,
    /// it comes out of that lake
    pub aus: Option<u32>,
}

/// a piece of a river or stream
#[derive(Clone, Copy, Debug)]
pub struct Lauf {
    pub a: P,
    pub b: P,
    pub y: [f32; 2],
    pub halb: [f32; 2],
}

/// more about such a piece
#[derive(Clone, Copy, Debug)]
pub struct Laufart {
    /// its band
    pub band: u32,
    /// how it bends: > 0: the outer bank is on the right (looking downstream), 1: sharply
    pub bogen: f32,
    /// how fast it runs in its middle (m/s), how much it foams (0 .. 1)
    pub tempo: f32,
    pub schaum: f32,
    /// how steep its banks stand
    pub hang: f32,
    /// a river of the mountains' foot: gravel lies bare far beside it, between its arms
    pub kiesbett: bool,
    /// its banks, left and right
    pub ufer: [Ufer; 2],
}

/// what a shore is made of
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Ufer {
    /// a bank of earth with grass and bushes
    Boeschung,
    Sand,
    Kies,
    Schilf,
    Fels,
    Mauer,
}

/// a place in the water, for those who draw it (lib/render3d WaterCell)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wasserzelle {
    /// the surface
    pub y: f32,
    /// m/s, x and z
    pub stroemung: [f32; 2],
    /// how much it foams by itself (0 .. 1)
    pub schaum: f32,
    /// how deep it is (m)
    pub tief: f32,
}

/// a bank men heaped up: a dyke, a dam across a valley
#[derive(Clone, Debug)]
pub struct Wall {
    pub art: Wallart,
    pub punkte: Vec<P>,
    /// its crest, at every point
    pub krone: Vec<f32>,
    /// half as wide on top
    pub halb: f32,
    /// how steep its sides are
    pub steil: f32,
    /// the lake it holds back (its number in seen)
    pub see: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Wallart {
    Deich,
    /// of earth, with grass
    Erddamm,
    /// of stone or concrete
    Staumauer,
}

/// a lock of a canal
#[derive(Clone, Copy, Debug)]
pub struct Schleuse {
    pub x: f32,
    pub z: f32,
    /// to its lower side (a unit)
    pub hin: P,
    /// the levels above and below it, half the canal's width
    pub oben: f32,
    pub unten: f32,
    pub halb: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Wasser {
    pub stroeme: Vec<Strom>,
    pub baeche: Vec<Bach>,
    pub seen: Vec<See>,
    pub laeufe: Vec<Lauf>,
    pub korb: Verzeichnis,
    /// every running water: first the plan's rivers in the order of `stroeme`, then arms, streams, ditches
    pub baender: Vec<Band>,
    /// for each piece in `laeufe`
    pub laufarten: Vec<Laufart>,
    pub waelle: Vec<Wall>,
    pub schleusen: Vec<Schleuse>,
    seekarte: Seekarte,
    /// the ponds of the places, the last of `seen` (weiher.rs)
    weiher: Weiherkarte,
    fein: Korb,
    wallstuecke: Vec<(u32, u32)>,
    wallkorb: Korb,
}

crate::ablage::ablegbar!(Wasser { stroeme, baeche, seen, laeufe, korb, baender, laufarten, waelle, schleusen, seekarte, weiher, fein, wallstuecke, wallkorb });

/// so far from the bank the running water is known (m)
pub const WEIT: f32 = 64.0;
/// half as wide a river or an arm is at least where boats go (m)
pub const BOOTSBREIT: f32 = 4.5;

impl Wasser {
    pub fn neu(roh: &mut Roh, plan: &Plan, werk: &Werk) -> Wasser {
        let salz = plan.salz;
        baeche::stauen(roh, plan, salz);
        // ---- the lakes' shores
        let mut seen: Vec<See> = {
            let r = &*roh;
            werk.alle(r.seen.len(), &|n| {
                let s = &r.seen[n];
                let (rand, inseln) = ufer_ziehen(&r.feld, &r.see_an, n as u16 + 1, s.y, s.kasten, s.wall, salz ^ n as u32).unwrap_or_default();
                let mut see = See { x: s.ort.0, z: s.ort.1, r: 0.0, y: s.y, salz: salz ^ n as u32, art: s.art, name: String::new(), rand, inseln, flaeche: 0.0, tief: s.tief, kasten: [0.0; 4] };
                if !see.rand.is_empty() {
                    see.ring_setzen();
                    richten(&mut see);
                }
                see
            })
        };
        let laeufe = baeche::ziehen(roh, werk, salz);
        let mut out = Wasser::default();
        // ---- the great rivers, their arms
        let fluesse = core::mem::take(&mut roh.fluesse);
        for f in &fluesse {
            let nach = match f.nach {
                Muendung::Rand => Wohin::Rand,
                Muendung::Meer => Wohin::See(0),
                Muendung::Fluss(n, _) => Wohin::Band(n as u32),
            };
            out.baender.push(Band { art: if f.kanal { Gewaesser::Kanal } else { Gewaesser::Strom }, name: String::new(), punkte: f.punkte.clone(), halb: f.halb.clone(), spiegel: f.spiegel.clone(), nach, aus: None });
        }
        for (i, f) in fluesse.iter().enumerate().filter(|f| !f.1.kanal) {
            arme(&mut out.baender, i, f, salz);
        }
        if plan.meer.is_some() {
            muenden(&mut out, &fluesse, roh, plan);
        }
        // ---- the arms the rivers left: the largest of them, no more than a few on one river; the rest have silted up
        let mut alte: Vec<(f32, usize, usize)> = Vec::new();
        for (n, f) in fluesse.iter().enumerate() {
            for (i, a) in f.altarme.iter().enumerate() {
                let lang: f32 = a.punkte.windows(2).map(|w| weit(w[0], w[1])).sum();
                let m = a.punkte[a.punkte.len() / 2];
                if a.halb > 7.0 && lang * a.halb > 6500.0 && !crate::jenseits(m.0) {
                    alte.push((lang * a.halb, n, i));
                }
            }
        }
        alte.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut je = vec![0; fluesse.len()];
        alte.retain(|a| { je[a.1] += 1; je[a.1] <= 7 });
        alte.truncate(16);
        for (n, f) in fluesse.iter().enumerate() {
            for (i, a) in f.altarme.iter().enumerate() {
                if !alte.iter().any(|q| q.1 == n && q.2 == i) {
                    continue;
                }
                let m = a.punkte[a.punkte.len() / 2];
                let q = (0..f.punkte.len()).min_by(|&x, &y| weit(f.punkte[x], m).total_cmp(&weit(f.punkte[y], m))).unwrap_or(0);
                let rand = sichel(&a.punkte, a.halb, salz ^ q as u32);
                let mut s = See { x: m.0, z: m.1, r: 0.0, y: f.spiegel[q] + 0.05, salz: salz ^ q as u32, art: Seeart::Altarm, name: String::new(), rand, inseln: Vec::new(), flaeche: 0.0, tief: 1.7, kasten: [0.0; 4] };
                s.ring_setzen();
                richten(&mut s);
                seen.push(s);
            }
        }
        // ---- the streams
        let erster = out.baender.len() as u32;
        for b in laeufe {
            let gross = b.halb.iter().copied().fold(0.0, f32::max);
            let nach = match b.nach {
                Wohin::Band(n) if n > u32::MAX - 1000 => Wohin::Band(u32::MAX - n),
                Wohin::Band(n) => Wohin::Band(n + erster),
                w => w,
            };
            out.baender.push(Band { art: if gross > 3.4 { Gewaesser::Fluss } else { Gewaesser::Bach }, name: String::new(), punkte: b.punkte, halb: b.halb, spiegel: b.spiegel, nach, aus: b.aus });
        }
        graeben(&mut out, roh, plan);
        for f in fluesse.iter().filter(|f| f.kanal) {
            for &(k, hub) in &f.schleusen {
                let p = f.leit[(k + 1).min(f.leit.len() - 1)];
                let (r, y) = (richtung(&f.leit, k), f.leit_y[k]);
                let hin = if hub > 0.0 { r } else { (-r.0, -r.1) };
                out.schleusen.push(Schleuse { x: p.0, z: p.1, hin, oben: y.max(y - hub), unten: y.min(y - hub), halb: f.leit_halb[k] });
            }
        }
        // ---- walls
        for (n, s) in roh.seen.iter().enumerate() {
            let Some((a, b)) = s.wall else { continue };
            let stau = s.art == Seeart::Stausee;
            let gross = stau && s.tief > 26.0;
            let krone = s.y + if stau { 2.6 } else { 0.7 };
            out.waelle.push(Wall { art: if gross { Wallart::Staumauer } else { Wallart::Erddamm }, punkte: gleich(&[a, b], 20.0), krone: vec![krone; gleich(&[a, b], 20.0).len()], halb: if stau { 3.6 } else { 1.7 }, steil: if gross { 1.7 } else if stau { 0.45 } else { 0.5 }, see: Some(n as u32) });
        }
        // (a lake ends at its dam's face: the relief's contour runs somewhere through it)
        for w in &out.waelle {
            let (Some(n), a, b) = (w.see, w.punkte[0], w.punkte[w.punkte.len() - 1]) else { continue };
            let s = &mut seen[n as usize];
            let l = weit(a, b).max(1.0);
            let r = ((b.0 - a.0) / l, (b.1 - a.1) / l);
            let ab = |p: P| (p.0 - a.0) * r.1 - (p.1 - a.1) * r.0;
            let see = if ab((s.x, s.z)) > 0.0 { 1.0 } else { -1.0 };
            for p in s.rand.iter_mut() {
                let (laengs, d) = ((p.0 - a.0) * r.0 + (p.1 - a.1) * r.1, ab(*p) * see);
                let soll = w.halb + 0.9;
                if (-4.0..l + 4.0).contains(&laengs) && d < soll && d > -60.0 {
                    let k = (soll - d) * see;
                    (p.0, p.1) = (p.0 + r.1 * k, p.1 - r.0 * k);
                }
            }
        }
        if plan.meer.is_some() {
            deiche(&mut out, roh, plan);
        }
        fertig(&mut out, seen, &fluesse, roh, werk);
        roh.fluesse = fluesse;
        out
    }

    /// the nearest running water: its number in `laeufe`, how far from its bank (< 0: in it), the share of the way along it, across it (-1: left bank, 1: right bank)
    #[inline]
    fn nah(&self, x: f32, z: f32) -> Option<(usize, f32, f32, f32)> {
        let mut best: Option<(usize, f32, f32, f32)> = None;
        for &n in self.fein.an(x, z) {
            let l = &self.laeufe[n as usize];
            let q = lot(x, z, l.a.0, l.a.1, l.b.0, l.b.1);
            let h = l.halb[0] + (l.halb[1] - l.halb[0]) * q[1];
            let m = sqrt_fast(q[0]);
            let d = m - h;
            if best.is_none_or(|b| d < b.1) {
                best = Some((n as usize, d, q[1], if q[2] > 0.0 { m / h.max(0.1) } else { -m / h.max(0.1) }));
            }
        }
        best.filter(|b| b.1 < WEIT)
    }

    /// the nearest running water (up to WEIT m from its bank): how far from its bank (< 0: in it), its surface, its half width
    #[inline]
    pub fn fluss(&self, x: f32, z: f32) -> Option<[f32; 3]> {
        self.nah(x, z).map(|(n, d, t, _)| {
            let l = &self.laeufe[n];
            [d, misch(l.y[0], l.y[1], t), misch(l.halb[0], l.halb[1], t)]
        })
    }

    /// the nearest piece of running water and its kind: how far from its bank a place is (< 0: in it), the share of the way along the piece,
    /// across it (-1: left bank, 1: right bank; beyond them outside)
    pub fn lauf(&self, x: f32, z: f32) -> Option<(&Lauf, &Laufart, [f32; 3])> {
        self.nah(x, z).map(|(n, d, t, s)| (&self.laeufe[n], &self.laufarten[n], [d, t, s]))
    }

    /// the band that runs there or near by (its number in `baender`), how far its bank is
    pub fn band(&self, x: f32, z: f32) -> Option<(u32, f32)> {
        self.nah(x, z).map(|b| (self.laufarten[b.0].band, b.1))
    }

    /// how fast the running water goes there (m/s, x and z); 0 on land and in a lake
    pub fn stroemung(&self, x: f32, z: f32) -> [f32; 2] {
        match self.nah(x, z) {
            Some((n, d, _, s)) if d < 0.0 => self.zug(n, s),
            _ => [0.0; 2],
        }
    }

    fn zug(&self, n: usize, s: f32) -> [f32; 2] {
        let (l, a) = (&self.laeufe[n], &self.laufarten[n]);
        let e = weit(l.a, l.b).max(0.01);
        // (fastest where it is deepest: towards the outer bank)
        let m = s - 0.35 * a.bogen;
        let v = a.tempo * (1.0 - 0.8 * (m * m).min(1.0));
        [(l.b.0 - l.a.0) / e * v, (l.b.1 - l.a.1) / e * v]
    }

    /// how far outside the nearest lake's shore (< 0: in it); its level.  The sea is a lake too
    #[inline]
    pub fn see(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        self.see_nr(x, z).map(|(d, n)| (d, self.seen[n as usize].y))
    }

    /// how far outside the nearest lake's shore; its number in `seen`
    #[inline]
    pub fn see_nr(&self, x: f32, z: f32) -> Option<(f32, u16)> {
        let s = self.seekarte.an(x, z).filter(|s| s.0 < 3000.0);
        match (s, self.weiher.an(x, z)) {
            (Some(a), Some(b)) => Some(if b.0 < a.0 { b } else { a }),
            (a, b) => a.or(b),
        }
    }

    /// how far outside the shore of the nearest pond of a place (up to seen::WEIHER_AB); its number in `seen`
    #[inline]
    pub fn weiher_nr(&self, x: f32, z: f32) -> Option<(f32, u16)> {
        self.weiher.an(x, z)
    }

    /// the ponds of the places
    pub fn weiher(&self) -> &[See] {
        &self.seen[(self.weiher.erster as usize).min(self.seen.len())..]
    }

    /// the ponds of the places come in, once
    pub(crate) fn weiher_ein(&mut self, neu: Vec<See>) {
        let erster = self.seen.len();
        self.seen.extend(neu);
        self.weiher = Weiherkarte::neu(&self.seen, erster);
    }

    /// the standing water in a box [x0, z0, x1, z1] as triangles for a picture: points (x, level, z), three numbers a triangle (seen from above they
    /// turn from +x to +z).  `n` cells a side; `mehr`: so far over the shore (m).  Islands stay free, the sea is in it too
    pub fn seeflaeche(&self, k: [f32; 4], n: usize, mehr: f32) -> (Vec<[f32; 3]>, Vec<u32>) {
        let (sx, sz) = ((k[2] - k[0]) / n as f32, (k[3] - k[1]) / n as f32);
        let mut ecken: Vec<(f32, u16)> = Vec::with_capacity((n + 1) * (n + 1));
        let mut nass = false;
        for j in 0..=n {
            for i in 0..=n {
                let e = self.see_nr(k[0] + i as f32 * sx, k[1] + j as f32 * sz).map_or((3000.0, 0), |(d, s)| (d - mehr, s));
                nass |= e.0 < 1.5 * sx.max(sz);
                ecken.push(e);
            }
        }
        let (mut punkte, mut drei) = (Vec::new(), Vec::new());
        if !nass {
            return (punkte, drei);
        }
        let mut an: Vec<u32> = vec![u32::MAX; 3 * (n + 1) * (n + 1)];
        for j in 0..n {
            for i in 0..n {
                let e = [j * (n + 1) + i, j * (n + 1) + i + 1, (j + 1) * (n + 1) + i + 1, (j + 1) * (n + 1) + i];
                if e.iter().all(|&e| ecken[e].0 >= 0.0) {
                    continue;
                }
                // (the cell's outline as far as it is in the water)
                let mut ring: [u32; 8] = [0; 8];
                let mut zahl = 0;
                for q in 0..4 {
                    let (a, b) = (e[q], e[(q + 1) & 3]);
                    let ort = |e: usize| (k[0] + (e % (n + 1)) as f32 * sx, k[1] + (e / (n + 1)) as f32 * sz);
                    if ecken[a].0 < 0.0 {
                        if an[3 * a] == u32::MAX {
                            an[3 * a] = punkte.len() as u32;
                            let p = ort(a);
                            punkte.push([p.0, self.seen[ecken[a].1 as usize].y, p.1]);
                        }
                        ring[zahl] = an[3 * a];
                        zahl += 1;
                    }
                    if (ecken[a].0 < 0.0) != (ecken[b].0 < 0.0) {
                        let platz = 3 * a.min(b) + if q & 1 == 0 { 1 } else { 2 };
                        if an[platz] == u32::MAX {
                            an[platz] = punkte.len() as u32;
                            let (u, v) = (ecken[a.min(b)], ecken[a.max(b)]);
                            let t = (u.0 / (u.0 - v.0)).clamp(0.0, 1.0);
                            let (p, r) = (ort(a.min(b)), ort(a.max(b)));
                            punkte.push([misch(p.0, r.0, t), self.seen[if u.0 < 0.0 { u.1 } else { v.1 } as usize].y, misch(p.1, r.1, t)]);
                        }
                        ring[zahl] = an[platz];
                        zahl += 1;
                    }
                }
                for q in 2..zahl {
                    drei.extend([ring[0], ring[q - 1], ring[q]]);
                }
            }
        }
        (punkte, drei)
    }

    /// water, or nearer to it than `rand` (running water: up to WEIT)
    pub fn nass(&self, x: f32, z: f32, rand: f32) -> bool {
        self.see(x, z).is_some_and(|s| s.0 < rand) || self.fluss(x, z).is_some_and(|f| f[0] < rand)
    }

    /// the water's surface where a place lies in it
    pub fn spiegel(&self, x: f32, z: f32) -> Option<f32> {
        self.fluss(x, z).filter(|f| f[0] < 0.0).map(|f| f[1]).or_else(|| self.see(x, z).filter(|s| s.0 < 0.0).map(|s| s.1))
    }

    /// the water at a place without what men built in it: its surface, how deep it is by itself (m)
    pub fn tiefe(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        self.zelle(x, z).map(|c| (c.y, c.tief))
    }

    /// do boats go there: rivers from some 9 m of breadth on, canals, arms as broad, lakes and the sea
    pub fn schiffbar(&self, x: f32, z: f32) -> bool {
        match self.nah(x, z) {
            Some((n, d, _, _)) if d < 0.0 => self.boote(n),
            _ => self.see_nr(x, z).is_some_and(|s| s.0 < 0.0 && !self.seen[s.1 as usize].art.im_ort()),
        }
    }

    /// do boats go on the running water nearest to a place
    pub(crate) fn boote_bei(&self, x: f32, z: f32) -> bool {
        self.nah(x, z).is_some_and(|q| self.boote(q.0))
    }

    /// do boats go on that piece of running water (of `laeufe`)
    pub fn boote(&self, n: usize) -> bool {
        match self.baender[self.laufarten[n].band as usize].art {
            Gewaesser::Strom | Gewaesser::Kanal => true,
            Gewaesser::Nebenarm | Gewaesser::Fluss => self.laeufe[n].halb[0].max(self.laeufe[n].halb[1]) >= BOOTSBREIT,
            Gewaesser::Bach | Gewaesser::Graben => false,
        }
    }

    /// a piece of running water (of `laeufe`) between houses: no bars of gravel, both its banks steep
    pub(crate) fn einfassen(&mut self, n: usize) {
        let a = &mut self.laufarten[n];
        a.bogen = a.bogen.clamp(-0.10, 0.10);
        a.hang = a.hang.max(0.75);
        a.kiesbett = false;
    }

    /// a river's bed over the way across it (-1: left bank .. 1: right bank): deep at the outer bank, a bar of gravel at the inner one
    fn sohle(&self, n: usize, t: f32, s: f32) -> f32 {
        let (l, a) = (&self.laeufe[n], &self.laufarten[n]);
        let (y, halb) = (misch(l.y[0], l.y[1], t), misch(l.halb[0], l.halb[1], t));
        let tief = 0.28 + 0.115 * halb.min(42.0);
        let mitte = 0.45 * a.bogen;
        let u = if s > mitte { (s - mitte) / (1.0 - mitte) } else { (mitte - s) / (1.0 + mitte) };
        let mut bett = y - 0.10 - tief * (1.0 + 0.30 * a.bogen.abs()) * (1.0 - u * u).max(0.0);
        let innen = -s * if a.bogen > 0.0 { 1.0 } else { -1.0 };
        let b = a.bogen.abs();
        let bank = smooth(3.0, 7.0, halb) * smooth(0.95 - 0.55 * b, 1.08 - 0.42 * b, innen) * smooth(0.10, 0.30, b);
        if bank > 0.0 {
            bett = misch(bett, y + 0.28, bank);
        }
        bett
    }

    /// the ground with the beds cut into it, the dykes and dams on it
    pub fn bett(&self, x: f32, z: f32, h: f32) -> f32 {
        let mut h = h;
        // (the lake whose dam lies between it and this place)
        let mut hinter = u32::MAX;
        for &n in self.wallkorb.an(x, z) {
            let (w, i) = self.wallstuecke[n as usize];
            let w = &self.waelle[w as usize];
            let (a, b) = (w.punkte[i as usize], w.punkte[i as usize + 1]);
            let q = lot(x, z, a.0, a.1, b.0, b.1);
            let d = (sqrt_fast(q[0]) - w.halb).max(0.0);
            h = h.max(misch(w.krone[i as usize], w.krone[i as usize + 1], q[1]) - w.steil * d);
            if let Some(n) = w.see && d < 45.0 {
                let s = &self.seen[n as usize];
                let seite = |x: f32, z: f32| (b.0 - a.0) * (z - a.1) - (b.1 - a.1) * (x - a.0);
                if seite(x, z) * seite(s.x, s.z) < 0.0 {
                    hinter = n;
                }
            }
        }
        if let Some((n, d, t, s)) = self.nah(x, z) {
            if d < 0.0 {
                h = h.min(self.sohle(n, t, s));
            } else if d < 34.0 {
                let (l, a) = (&self.laeufe[n], &self.laufarten[n]);
                let y = misch(l.y[0], l.y[1], t);
                // (the outer bank steep, the inner one a beach; the ground is never lower than the water beside it)
                let aussen = a.bogen * if s > 0.0 { 1.0 } else { -1.0 };
                let steil = misch(a.hang, if aussen > 0.0 { a.hang.max(1.1) } else { 0.10 }, aussen.abs() * smooth(3.0, 7.0, l.halb[0]));
                let hang = y - 0.10 + if aussen < -0.3 { 0.30 } else { 0.0 } * smooth(3.0, 7.0, l.halb[0]) + steil * (d - 0.5).max(0.0);
                h += (h.min(hang) - h) * smooth(34.0, 16.0, d);
                h = h.max(y - 0.10 + 0.24 * (d / 1.4).min(1.0) - 0.02 * d);
            }
        }
        if let Some((d, n)) = self.seekarte.an(x, z) {
            if d < 40.0 {
                let s = &self.seen[n as usize];
                if d < 0.0 {
                    h = h.min(s.y - s.tiefe(-d));
                } else if hinter != n as u32 {
                    // (not behind its dam: there the valley goes on)
                    h = h.max(s.y + (0.10 + 0.012 * d) * smooth(40.0, 25.0, d) - 2.0 * smooth(25.0, 40.0, d));
                }
            }
        }
        // ---- a place's pond: uphill its bank is cut into the ground, downhill it has a low rim
        if let Some((d, n)) = self.weiher.an(x, z) && d < 24.0 {
            let s = &self.seen[n as usize];
            if d < 0.0 {
                h = h.min(s.y - s.tiefe(-d));
            } else {
                // (a moat's stand steeper)
                let (rand, eben, steil) = if s.art == Seeart::Zierbecken { (0.06, 1.0, 0.45) } else if s.tief > 2.0 { (0.14, 0.35, 0.72) } else { (0.14, 0.35, 0.45) };
                h = h.min(s.y + rand + steil * (d - eben).max(0.0)).max(s.y + rand - 0.35 * (d - 1.6).max(0.0));
            }
        }
        h
    }

    /// the water at a place: its surface, how it runs, foams, how deep it is
    pub fn zelle(&self, x: f32, z: f32) -> Option<Wasserzelle> {
        if let Some((n, d, t, s)) = self.nah(x, z) {
            if d < 0.0 {
                let l = &self.laeufe[n];
                let y = misch(l.y[0], l.y[1], t);
                let tief = y - self.sohle(n, t, s);
                if tief > 0.0 {
                    let a = &self.laufarten[n];
                    // (white where it falls; flecks along a steep bank)
                    let schaum = a.schaum * (0.55 + 0.45 * grad(x / 1.9, z / 1.9, 0x5C)).clamp(0.0, 1.0);
                    // (over a lake's or the sea's own bed the deeper one counts)
                    let see = self.seekarte.an(x, z).filter(|s| s.0 < 0.0).map_or(0.0, |(d, n)| self.seen[n as usize].tiefe(-d));
                    return Some(Wasserzelle { y, stroemung: self.zug(n, s), schaum, tief: tief.max(see) });
                }
            }
        }
        let (d, n) = self.see_nr(x, z)?;
        let s = &self.seen[n as usize];
        (d < 0.0).then(|| Wasserzelle { y: s.y, stroemung: [0.0; 2], schaum: if s.art == Seeart::Meer { 0.35 * smooth(-14.0, -1.0, d) } else { 0.0 }, tief: s.tiefe(-d) })
    }

    /// the nearest shore within some 30 m (beside a river of gravel 46 m): what it is, how far it is (< 0: in the water), the water's level
    pub fn ufer(&self, x: f32, z: f32) -> Option<(Ufer, f32, f32)> {
        let a = self.nah(x, z).filter(|b| b.1.abs() < 30.0 || self.kies_bei(b.0, b.1, x, z)).map(|(n, d, t, s)| {
            let l = &self.laeufe[n];
            (self.laufarten[n].ufer[usize::from(s > 0.0)], d, misch(l.y[0], l.y[1], t))
        });
        let b = self.see_nr(x, z).filter(|s| s.0.abs() < 30.0).map(|(d, n)| {
            let s = &self.seen[n as usize];
            // (it changes along the shore)
            let w = grad(x / 170.0, z / 170.0, s.salz ^ 0x5D);
            let art = match s.art {
                Seeart::Meer => if w > -0.45 { Ufer::Sand } else { Ufer::Schilf },
                Seeart::Bergsee | Seeart::Maar => if w > 0.1 { Ufer::Fels } else { Ufer::Kies },
                Seeart::Stausee => if self.mauer_nah(x, z) { Ufer::Mauer } else { Ufer::Kies },
                Seeart::Moorsee | Seeart::Altarm => if w > 0.45 { Ufer::Boeschung } else { Ufer::Schilf },
                Seeart::Teich => if w > 0.0 { Ufer::Boeschung } else { Ufer::Schilf },
                Seeart::See => if w > 0.30 { Ufer::Sand } else if w > 0.05 { Ufer::Boeschung } else { Ufer::Schilf },
                // (a pond has a clump of reeds here and there, a moat fewer)
                Seeart::Weiher => if grad(x / 19.0, z / 19.0, s.salz ^ 0x5E) > if s.tief > 2.0 { 0.34 } else { 0.10 } { Ufer::Schilf } else { Ufer::Boeschung },
                Seeart::Zierbecken => Ufer::Mauer,
            };
            (art, d, s.y)
        });
        match (a, b) {
            (Some(a), Some(b)) => Some(if a.1.abs() < b.1.abs() { a } else { b }),
            (a, b) => a.or(b),
        }
    }

    /// bare gravel beside and between the arms of a river that comes out of the mountains
    pub fn kiesbett(&self, x: f32, z: f32) -> bool {
        self.nah(x, z).is_some_and(|b| b.1 > 0.0 && self.kies_bei(b.0, b.1, x, z))
    }

    fn kies_bei(&self, n: usize, d: f32, x: f32, z: f32) -> bool {
        self.laufarten[n].kiesbett && d < 34.0 + 12.0 * grad(x / 45.0, z / 45.0, 0x5E)
    }

    fn mauer_nah(&self, x: f32, z: f32) -> bool {
        self.wallkorb.an(x, z).iter().any(|&n| {
            let (w, i) = self.wallstuecke[n as usize];
            let w = &self.waelle[w as usize];
            let (a, b) = (w.punkte[i as usize], w.punkte[i as usize + 1]);
            w.see.is_some() && lot(x, z, a.0, a.1, b.0, b.1)[0] < 30.0 * 30.0
        })
    }

    /// the nearest dyke or dam whose slopes may reach a place: its kind, how far its middle line is (woods and fields keep off it)
    pub fn wallfuss(&self, x: f32, z: f32) -> Option<(Wallart, f32)> {
        let mut best: Option<(Wallart, f32)> = None;
        for &n in self.wallkorb.an(x, z) {
            let (w, i) = self.wallstuecke[n as usize];
            let w = &self.waelle[w as usize];
            let (a, b) = (w.punkte[i as usize], w.punkte[i as usize + 1]);
            let d = sqrt(lot(x, z, a.0, a.1, b.0, b.1)[0]);
            let weit = w.halb + match w.art { Wallart::Deich => 22.0, Wallart::Staumauer => 34.0, Wallart::Erddamm => 44.0 };
            if d < weit && best.is_none_or(|b| d < b.1) {
                best = Some((w.art, d));
            }
        }
        best
    }

    /// is a place on a dyke's or a dam's crest or slope: its kind
    pub fn wall(&self, x: f32, z: f32) -> Option<Wallart> {
        self.wallkorb.an(x, z).iter().find_map(|&n| {
            let (w, i) = self.wallstuecke[n as usize];
            let w = &self.waelle[w as usize];
            let (a, b) = (w.punkte[i as usize], w.punkte[i as usize + 1]);
            (lot(x, z, a.0, a.1, b.0, b.1)[0] < (w.halb + 12.0) * (w.halb + 12.0)).then_some(w.art)
        })
    }
}

/// everything is there: the pieces, their kinds, the indices
fn fertig(out: &mut Wasser, seen: Vec<See>, fluesse: &[Fluss], roh: &Roh, werk: &Werk) {
    out.seen = seen;
    for (b, f) in out.baender.iter().zip(fluesse) {
        let n = b.punkte.len();
        out.stroeme.push(Strom { punkte: b.punkte.clone(), spiegel: b.spiegel.clone(), halb: b.halb.iter().sum::<f32>() / n as f32, aue: f.leit_aue.iter().sum::<f32>() / f.leit_aue.len() as f32 });
    }
    out.baeche = out.baender[fluesse.len()..].iter().map(|b| Bach { punkte: b.punkte.clone(), spiegel: b.spiegel.clone(), halb: b.halb.clone() }).collect();
    let teile = {
        let b = &out.baender;
        let r = &roh.raster;
        werk.alle(b.len(), &|n| {
            // (an arm is as the river it leaves)
            let von = match (b[n].art, b[n].nach) { (Gewaesser::Nebenarm, Wohin::Band(v)) => v as usize, _ => n };
            laufarten(&b[n], n as u32, fluesse.get(von).map_or(0.0, |f| f.kies), r)
        })
    };
    for t in teile {
        for (l, a) in t {
            out.laeufe.push(l);
            out.laufarten.push(a);
        }
    }
    let l = &out.laeufe;
    let kasten = |n: usize, rand: f32| {
        let l = &l[n];
        let r = l.halb[0].max(l.halb[1]) + rand;
        [l.a.0.min(l.b.0) - r, l.a.1.min(l.b.1) - r, l.a.0.max(l.b.0) + r, l.a.1.max(l.b.1) + r]
    };
    out.fein = Korb::neu(80.0, l.len(), &|n| kasten(n, WEIT));
    out.korb = Verzeichnis::neu(&(0..l.len()).map(|n| kasten(n, 34.0)).collect::<Vec<_>>());
    out.seekarte = Seekarte::neu(&out.seen, werk);
    for (n, w) in out.waelle.iter().enumerate() {
        out.wallstuecke.extend((0..w.punkte.len().saturating_sub(1)).map(|i| (n as u32, i as u32)));
    }
    if !out.wallstuecke.is_empty() {
        let (w, s) = (&out.waelle, &out.wallstuecke);
        out.wallkorb = Korb::neu(80.0, s.len(), &|n| {
            let w = &w[s[n].0 as usize];
            let (a, b) = (w.punkte[s[n].1 as usize], w.punkte[s[n].1 as usize + 1]);
            // (as far as its foot can be)
            let r = w.halb + if w.art == Wallart::Deich { 30.0 } else { 90.0f32.min(70.0 / w.steil) };
            [a.0.min(b.0) - r, a.1.min(b.1) - r, a.0.max(b.0) + r, a.1.max(b.1) + r]
        });
    }
}

/// a band's pieces: how each bends, runs, foams, what its banks are
fn laufarten(b: &Band, nr: u32, kies: f32, r: &crate::form::Raster) -> Vec<(Lauf, Laufart)> {
    let n = b.punkte.len();
    // (how it bends, smoothed over some of its widths)
    let mut bogen = vec![0.0f32; n];
    for i in 1..n - 1 {
        let (p, q, s) = (b.punkte[i - 1], b.punkte[i], b.punkte[i + 1]);
        let (ux, uz, vx, vz) = (q.0 - p.0, q.1 - p.1, s.0 - q.0, s.1 - q.1);
        let (l, m) = (sqrt_fast(ux * ux + uz * uz).max(0.5), sqrt_fast(vx * vx + vz * vz).max(0.5));
        // (cross > 0: it turns to the right in x east, z south; the outer bank is then on the left)
        bogen[i] = -(ux * vz - uz * vx) / (l * m) / (0.5 * (l + m)) * 2.0 * b.halb[i];
    }
    for _ in 0..4 {
        let alt = bogen.clone();
        for i in 1..n - 1 {
            bogen[i] = 0.5 * alt[i] + 0.25 * (alt[i - 1] + alt[i + 1]);
        }
    }
    let mut out = Vec::with_capacity(n - 1);
    for i in 1..n {
        let (p, q) = (b.punkte[i - 1], b.punkte[i]);
        // (its fall over some pieces)
        let (v, w) = (i.saturating_sub(4), (i + 3).min(n - 1));
        let lang: f32 = b.punkte[v..=w].windows(2).map(|t| weit(t[0], t[1])).sum();
        let faellt = ((b.spiegel[v] - b.spiegel[w]) / lang.max(1.0)).max(0.0);
        let hier = ((b.spiegel[i - 1] - b.spiegel[i]) / weit(p, q).max(0.5)).max(0.0);
        let halb = 0.5 * (b.halb[i - 1] + b.halb[i]);
        let still = matches!(b.art, Gewaesser::Kanal | Gewaesser::Graben);
        let hyd = 0.62 * (0.28 + 0.115 * halb.min(42.0));
        let tempo = if still { 0.03 } else { (26.0 * powf(hyd, 0.667) * sqrt(faellt)).clamp(0.12, 2.8) };
        let schaum = if still { 0.0 } else { (0.75 * smooth(0.02, 0.13, faellt) + 0.4 * smooth(0.08, 0.35, hier)).min(1.0) };
        let k = (0.9 * bogen[i - 1].clamp(-1.6, 1.6) * 1.5).clamp(-1.0, 1.0);
        let s = &r.v[r.nr(q.0, q.1)];
        let los = grad(q.0 / 90.0, q.1 / 90.0, nr ^ 0x71);
        let sandig = matches!(s.gestein, Gestein::Sand | Gestein::Ton | Gestein::Geschiebe | Gestein::Loess | Gestein::Torf);
        let ufer = core::array::from_fn(|q| {
            let aussen = k * if q == 1 { 1.0 } else { -1.0 };
            if still {
                Ufer::Boeschung
            } else if faellt > 0.03 && s.berg > 0.3 && los > -0.3 {
                Ufer::Fels
            } else if s.gestein != Gestein::Torf && (kies > 0.0 || faellt > 0.004 && halb > 1.6 && aussen < 0.35) {
                Ufer::Kies
            } else if aussen < -0.35 && halb > 3.0 {
                if sandig { Ufer::Sand } else { Ufer::Kies }
            } else if faellt < 0.0012 && aussen < 0.3 && los > -0.05 && halb > 1.0 {
                Ufer::Schilf
            } else {
                Ufer::Boeschung
            }
        });
        out.push((Lauf { a: p, b: q, y: [b.spiegel[i - 1], b.spiegel[i]], halb: [b.halb[i - 1], b.halb[i]] }, Laufart { band: nr, bogen: k, tempo, schaum, hang: misch(0.55, 1.5, smooth(0.012, 0.06, faellt)), kiesbett: kies > 0.0, ufer }));
    }
    out
}

/// islands: here and there an arm goes round one.  A river of gravel has many
fn arme(baender: &mut Vec<Band>, nr: usize, f: &Fluss, salz: u32) {
    let n = f.punkte.len();
    let mut i = 12;
    let mut los = 0;
    while i + 12 < n {
        los += 1;
        let r = |q: i32| rand01(los * 7 + q, nr as i32, salz ^ 0xE1);
        let w = 2.0 * f.halb[i];
        let ds = weit(f.punkte[i], f.punkte[i + 1]).max(1.0);
        let schritt = |m: f32| (m / ds) as usize;
        if w < 22.0 && f.kies <= 0.0 {
            i += schritt(400.0).max(1);
            continue;
        }
        let kies = f.kies > 0.0;
        let lang = w * if kies { misch(5.0, 14.0, r(1)) } else { misch(5.0, 11.0, r(1)) };
        let m = schritt(lang).max(6);
        let naechst = if kies { schritt(w * misch(0.5, 5.0, r(2))) } else { schritt(w * misch(16.0, 90.0, r(2))) }.max(2);
        if i + m + 6 >= n || vom_platz(f.punkte[i].0, f.punkte[i].1) < 4200.0 || vom_platz(f.punkte[i + m].0, f.punkte[i + m].1) < 4200.0 {
            i += naechst;
            continue;
        }
        // (inside of a bend: there it cuts through)
        let (a, b) = (f.punkte[i], f.punkte[i + m]);
        let mitte = f.punkte[i + m / 2];
        let quer = (b.0 - a.0) * (mitte.1 - a.1) - (b.1 - a.1) * (mitte.0 - a.0);
        let sehne = weit(a, b);
        let seite = if quer.abs() > 0.8 * w * sehne { if quer > 0.0 { -1.0 } else { 1.0 } } else if r(3) < 0.5 { 1.0 } else { -1.0 };
        let halb = 0.5 * w * if kies { misch(0.35, 0.8, r(4)) } else { misch(0.32, 0.6, r(4)) };
        let weg = 0.5 * w + halb + w * if kies { misch(0.4, 2.6, r(5)) } else { misch(0.35, 1.1, r(5)) };
        let mut p = Vec::with_capacity(m + 1);
        for k in 0..=m {
            let t = k as f32 / m as f32;
            let d = richtung(&f.punkte, i + k);
            let s = sin(core::f32::consts::PI * t).max(0.0);
            let off = seite * weg * s * sqrt_fast(sqrt_fast(s)) * (1.0 + 0.2 * grad(t * 5.0, los as f32, salz ^ 0xE2));
            let q = f.punkte[i + k];
            p.push((q.0 - d.1 * off, q.1 + d.0 * off));
        }
        runden(&mut p, 3);
        // (it comes near to no other part of the river)
        let frei = p.iter().enumerate().step_by(2).all(|(k, q)| f.punkte.iter().enumerate().all(|(j, s)| (j + 4 > i && j < i + m + 5) || (s.0 - q.0).abs() > 3.0 * w || weit(*s, *q) > w + halb + 8.0) && (k * 5 < m || k * 5 > 4 * m || weit(*q, f.punkte[i + k]) > 0.5 * w + halb + 3.0));
        if frei && sehne > 2.5 * w {
            let spiegel = f.spiegel[i..=i + m].to_vec();
            let h: Vec<f32> = (0..=m).map(|k| halb * (1.0 + 0.25 * grad(k as f32 * 0.4, los as f32, salz ^ 0xE3))).collect();
            baender.push(Band { art: Gewaesser::Nebenarm, name: String::new(), punkte: p, halb: h, spiegel, nach: Wohin::Band(nr as u32), aus: None });
            i += if kies { m / 2 } else { m };
        }
        i += naechst;
    }
}

/// where great rivers reach the sea: they widen, or part into arms
fn muenden(out: &mut Wasser, fluesse: &[Fluss], roh: &Roh, plan: &Plan) {
    let Some(meer) = plan.meer else { return };
    let salz = plan.salz ^ 0xE7;
    let nass = |p: P| roh.see_an[roh.feld.knoten(p.0, p.1)] == 1;
    for (i, f) in fluesse.iter().enumerate() {
        if f.nach != Muendung::Meer {
            continue;
        }
        let n = f.punkte.len();
        // (it ends where the sea begins)
        let gefunden = (0..n).find(|&k| nass(f.punkte[k]));
        let ende = gefunden.unwrap_or(n - 1);
        let ab = (ende + 3).min(n - 1);
        let b = &mut out.baender[i];
        b.punkte.truncate(ab + 1);
        b.halb.truncate(ab + 1);
        b.spiegel.truncate(ab + 1);
        if gefunden.is_none() {
            // (what it brought has pushed the shore out: on to where the water is now)
            let (mut p, d) = (b.punkte[ab], richtung(&f.punkte, n - 2));
            let mut hin = d;
            for t in 0..240 {
                let w = (t as f32 / 12.0).min(1.0) * 0.12;
                hin = (misch(hin.0, 1.1 * grad(t as f32 * 40.0 / (13.0 * f.halb[n - 1] + 200.0), 0.5, salz), w), misch(hin.1, 0.8 * meer.seite, w));
                let l = weit(hin, (0.0, 0.0)).max(0.1);
                p = (p.0 + hin.0 / l * 40.0, p.1 + hin.1 / l * 40.0);
                b.punkte.push(p);
                b.halb.push(f.halb[n - 1]);
                b.spiegel.push(meer.y);
                if nass(p) && nass((p.0 + hin.0 / l * 80.0, p.1 + hin.1 / l * 80.0)) {
                    break;
                }
            }
        }
        let ab = b.punkte.len() - 1;
        let gross = f.halb[ende] > 38.0;
        let ds = weit(f.punkte[0], f.punkte[1]).max(1.0);
        let trichter = ((if gross { 3600.0 } else { 900.0 }) / ds) as usize;
        for k in 0..=ab {
            let t = 1.0 - ((ab - k) as f32 / trichter as f32).min(1.0);
            b.halb[k] *= 1.0 + 1.2 * t * t;
        }
        if !gross {
            continue;
        }
        // ---- a delta: arms that leave it one after the other
        let zahl = 1 + (rand01(i as i32, 1, salz) * 3.0) as usize;
        let fluss = out.baender[i].clone();
        // (how far each of its points is from its end)
        let mut bis = vec![0.0f32; ab + 1];
        for k in (0..ab).rev() {
            bis[k] = bis[k + 1] + weit(fluss.punkte[k], fluss.punkte[k + 1]);
        }
        let mut arme: Vec<Band> = Vec::new();
        // (many are tried: most would cross a bend)
        for a in 0..40 {
            if arme.len() >= zahl {
                break;
            }
            let zurueck = misch(2200.0, 9500.0, rand01(a, 2, salz));
            let Some(k) = (0..ab).find(|&k| bis[k] < zurueck) else { continue };
            let (von, hier) = (fluss.punkte[k], f.halb[k.min(n - 1)]);
            let frei_ab = bis[k] - 9.0 * hier;
            let links = if a % 2 == 0 { 1.0 } else { -1.0 } * if rand01(i as i32, 3, salz) < 0.5 { 1.0 } else { -1.0 };
            let w = links * misch(0.35, 1.15, rand01(a, 4, salz));
            // (to the sea, off to one side)
            let (hx, hz) = (sin(w), meer.seite * cos(w));
            let mut p = vec![von];
            let mut da = false;
            for t in 1..170 {
                let q = (von.0 + hx * 90.0 * t as f32, von.1 + hz * 90.0 * t as f32);
                p.push(q);
                if nass(q) {
                    p.push((q.0 + hx * 90.0, q.1 + hz * 90.0));
                    da = true;
                    break;
                }
                if roh.feld.spline(q.0, q.1) > fluss.spiegel[k] + 6.0 {
                    break;
                }
            }
            if !da || p.len() < 8 {
                continue;
            }
            let m = p.len();
            let halb = hier * misch(0.30, 0.65, rand01(a, 5, salz));
            let spiel: Vec<f32> = (0..m).map(|k| (5.0 * halb) * (k.min(m - 1 - k) as f32 / 8.0).min(1.0)).collect();
            let l = wandern(&p, &spiel, &vec![0.0; m], &vec![2.0 * halb; m], 0.7, salz ^ a as u32);
            // (free of its sisters and of the river itself)
            let frei = |q: P| fluss.punkte.iter().zip(&bis).all(|(s, b)| (*b > frei_ab && *b < bis[k] + 2.0 * hier) || weit(*s, q) > 1.4 * hier + halb + 15.0) && arme.iter().all(|b| b.punkte.iter().all(|s| weit(*s, q) > 2.0 * halb + b.halb[0] + 20.0));
            if !l.punkte.iter().enumerate().skip((8.0 * hier / (1.1 * halb)) as usize + 3).step_by(2).all(|(_, q)| frei(*q)) {
                continue;
            }
            let z = l.punkte.len();
            let y0 = fluss.spiegel[k];
            arme.push(Band { art: Gewaesser::Nebenarm, name: String::new(), halb: (0..z).map(|t| halb * (1.0 + 0.8 * smooth(0.6, 1.0, t as f32 / z as f32))).collect(), spiegel: (0..z).map(|t| misch(y0, meer.y, t as f32 / (z - 1) as f32)).collect(), punkte: l.punkte, nach: Wohin::See(0), aus: None });
        }
        out.baender.extend(arme);
    }
}

/// ditches: in bogs and in the marsh, straight and square, their water stands
fn graeben(out: &mut Wasser, roh: &Roh, plan: &Plan) {
    let f = &roh.feld;
    let salz = plan.salz ^ 0xEB;
    let mut felder: Vec<(P, P, f32, f32, f32, f32)> = Vec::new();
    for b in plan.steine.iter().filter(|b| b.art == crate::landschaft::Form::Moor) {
        felder.push(((b.x, b.z), b.hin, 0.72 * b.l, 0.72 * b.b, 340.0, 1.3));
    }
    if let Some(m) = plan.meer {
        // (the marsh in pieces, each with its own way)
        for k in 0..16 {
            let x = crate::X0 + 3000.0 + k as f32 * 6100.0 + 2000.0 * rand01(k, 1, salz);
            let z = m.seite * m.z;
            // (where the shore is there, and then inland)
            let mut z1 = z + m.seite * 9000.0;
            while plan.kueste(x, z1) < 900.0 && z1 * m.seite > 0.0 {
                z1 -= m.seite * 200.0;
            }
            let w = 0.5 * grad(x / 9000.0, 0.5, salz);
            felder.push(((x, z1 - m.seite * 1100.0), (cos(w), sin(w)), misch(1500.0, 2700.0, rand01(k, 2, salz)), misch(900.0, 1700.0, rand01(k, 3, salz)), 290.0, 1.5));
        }
    }
    let marsch = plan.meer.is_some();
    // (what is there already)
    let da: Vec<(P, P, f32)> = out.baender.iter().flat_map(|b| (1..b.punkte.len()).map(|i| (b.punkte[i - 1], b.punkte[i], b.halb[i]))).collect();
    let korb = Korb::neu(80.0, da.len(), &|n| { let (a, b, h) = da[n]; let r = h + 30.0; [a.0.min(b.0) - r, a.1.min(b.1) - r, a.0.max(b.0) + r, a.1.max(b.1) + r] });
    let frei = |p: P| korb.an(p.0, p.1).iter().all(|&n| { let (a, b, h) = da[n as usize]; let r = h + 16.0; lot(p.0, p.1, a.0, a.1, b.0, b.1)[0] > r * r });
    for (nr, (o, hin, l, b, je, halb)) in felder.into_iter().enumerate() {
        let ort = |u: f32, v: f32| (o.0 + hin.0 * u - hin.1 * v, o.1 + hin.1 * u + hin.0 * v);
        let gut = |p: P| {
            let k = f.knoten(p.0, p.1);
            let s = &roh.raster.v[roh.raster.nr(p.0, p.1)];
            roh.see_an[k] == 0 && !roh.fest[k] && frei(p) && vom_platz(p.0, p.1) > 4500.0 && (s.moor > 0.5 || marsch && s.gestein == Gestein::Ton && plan.kueste(p.0, p.1) > 420.0 && s.h < plan.meer.map_or(0.0, |m| m.y) + 2.2)
        };
        let mut linie = |von: P, nach: P, halb: f32| {
            let p = gleich(&[von, nach], 30.0);
            // (the longest part of it that lies in flat wet ground)
            let mut i = 0;
            while i < p.len() {
                if !gut(p[i]) {
                    i += 1;
                    continue;
                }
                let mut j = i;
                while j < p.len() && gut(p[j]) {
                    j += 1;
                }
                if j - i > 5 {
                    let mut q = p[i..j].to_vec();
                    let h = |p: P| f.spline(p.0, p.1);
                    if h(q[0]) < h(q[q.len() - 1]) {
                        q.reverse();
                    }
                    // (it falls with the ground; where it would lie too deep it begins anew)
                    let mut y = f32::MAX;
                    let mut spiegel: Vec<f32> = Vec::new();
                    let mut von = 0;
                    for k in 0..=q.len() {
                        let g = q.get(k).map_or(f32::MIN, |&p| h(p) - 0.55);
                        if k == q.len() || g > y + 1.3 {
                            if k - von > 5 {
                                out.baender.push(Band { art: Gewaesser::Graben, name: String::new(), halb: vec![halb; k - von], spiegel: core::mem::take(&mut spiegel), punkte: q[von..k].to_vec(), nach: Wohin::Weg, aus: None });
                            }
                            spiegel.clear();
                            von = k;
                            y = f32::MAX;
                        }
                        y = y.min(g);
                        spiegel.push(y);
                    }
                }
                i = j + 1;
            }
        };
        linie(ort(-l, 0.0), ort(l, 0.0), 2.0 * halb);
        let mut u = -l + 0.5 * je;
        let mut k = 0;
        while u < l {
            k += 1;
            for s in [-1.0, 1.0] {
                let bis = b * misch(0.55, 1.0, rand01(k, nr as i32 * 2 + (s > 0.0) as i32, salz ^ 5));
                linie(ort(u, s * 3.0 * halb), ort(u, s * bis), halb);
            }
            u += je * misch(0.75, 1.3, rand01(k, nr as i32, salz ^ 6));
        }
    }
}

/// dykes: along the shore, a little behind it
fn deiche(out: &mut Wasser, roh: &Roh, plan: &Plan) {
    let Some(m) = plan.meer else { return };
    // (the line where the shore's distance, smoothed, is so much: a raster of 200 m)
    const JE: f32 = 200.0;
    let nx = ((crate::X1 - crate::X0 + 2.0 * crate::RAND) / JE) as usize + 1;
    let nz = ((crate::Z1 - crate::Z0 + 2.0 * crate::RAND) / JE) as usize + 1;
    let o = (crate::X0 - crate::RAND, crate::Z0 - crate::RAND);
    let mut v = vec![0.0f32; nx * nz];
    for j in 0..nz {
        for i in 0..nx {
            let (x, z) = (o.0 + i as f32 * JE, o.1 + j as f32 * JE);
            v[j * nx + i] = if i == 0 || j == 0 || i + 1 == nx || j + 1 == nz { 1.0 } else { plan.kueste(x, z) - 520.0 };
        }
    }
    for _ in 0..3 {
        let alt = v.clone();
        for j in 1..nz - 1 {
            for i in 1..nx - 1 {
                let k = j * nx + i;
                v[k] = 0.4 * alt[k] + 0.15 * (alt[k - 1] + alt[k + 1] + alt[k - nx] + alt[k + nx]);
            }
        }
    }
    for r in crate::umriss::ringe(&v, nx, nz, JE, o) {
        if r.len() < 30 {
            continue;
        }
        let mut p = r;
        runden(&mut p, 3);
        let mut teil: Vec<P> = Vec::new();
        p.push(p[0]);
        let p = gleich(&p, 40.0);
        for q in p.into_iter().chain([(f32::MAX, 0.0)]) {
            let gut = q.0 < 1.0e6 && {
                let h = roh.feld.spline(q.0, q.1);
                let k = roh.feld.knoten(q.0, q.1);
                h < m.y + 3.4 && h > m.y - 0.4 && roh.see_an[k] == 0 && q.0 > crate::X0 - 2500.0 && q.0 < crate::X1 + 2500.0
            };
            if gut {
                teil.push(q);
            } else if teil.len() > 12 {
                let q = core::mem::take(&mut teil);
                out.waelle.push(Wall { art: Wallart::Deich, krone: vec![m.y + 6.2; q.len()], punkte: q, halb: 1.8, steil: 0.30, see: None });
            } else {
                teil.clear();
            }
        }
    }
}

/// the nearest great river: how far its middle, its surface there
pub fn strom_an(stroeme: &[Strom], p: P) -> Option<(f32, f32)> {
    let mut best = (f32::MAX, 0.0);
    for s in stroeme {
        for (q, y) in s.punkte.iter().zip(&s.spiegel) {
            let d = (q.0 - p.0) * (q.0 - p.0) + (q.1 - p.1) * (q.1 - p.1);
            if d < best.0 {
                best = (d, *y);
            }
        }
    }
    (best.0 < f32::MAX).then(|| (sqrt(best.0), best.1))
}

/// how uneven a circle is: the mean slope, the greatest
pub fn uneben(f: &Feld, x: f32, z: f32, r: f32) -> [f32; 2] {
    let (mut sum, mut max, mut n) = (0.0f32, 0.0f32, 0.0f32);
    for ring in 0..3 {
        let w = r * (ring as f32 + 0.4) / 3.0;
        for q in 0..8 {
            let (s, c) = crate::noise::sin_cos((q as f32 + 0.5 * ring as f32) * core::f32::consts::FRAC_PI_4);
            let a = f.neigung(x + c * w, z + s * w, 40.0);
            (sum, max, n) = (sum + a, max.max(a), n + 1.0);
        }
    }
    [sum / n, max]
}
