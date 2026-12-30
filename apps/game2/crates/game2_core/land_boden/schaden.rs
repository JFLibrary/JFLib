// land_boden/schaden -- (the region) its damage (zerstoerung) at the solid ground: what a burst does where it goes off, the bodies of what is left
//
//   treffer         a burst: buildings, walls, fences and lamps, bridges, the crater
//   einschlag       a shell without a charge, a bullet
//   rammen          a vehicle goes on into a building
//   schaden_tick    a tick of the damage; bodies of what changed anew, the tiles' ground up and down with rubble and craters
//   haus_neu        a building's bodies as it stands now
//   sengen          the trees beside a building that burnt out
//   hoehe, dach, strahl   what fest, Landstrich::dach and strahl say, with the damage;  oberstes: what something that falls comes down on
//
// Under what stands or drives the ground does not jump: it comes up and goes down by a few centimetres a tick.  Whatever rested where it moved is
// named in `geweckt`: a vehicle that is held still would hang over a crater for ever (spiel.rs wakes it).

use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use alloc::vec::Vec;

use landstrich::typen::{Bestand, Grund, Zaunart, P};
use physics::math::sqrt;
use physics::{Iso, RigidBody, Shape, Simulation, Vec3};

use super::{auf_karte, deck, ding_haelt, fest, kachel, stueck, stuecke, zaun_haelt, Bedarf, LandBoden, Schluessel, Sorte, N, SEITE};
use crate::flugplatz::Land;
use crate::munster::{fern, kubikwurzel};
use crate::welt::EBENE_WELT;
use crate::zerstoerung::treffer::haus_an;
use crate::zerstoerung::werk::{hausgrund, wand};
use super::umgelegt::{ding_druck, zaun_druck};
use crate::zerstoerung::{mauern, Belag, HausNr, Klasse, Staub, Zerstoerung};

/// buildings whose bodies are made anew in a tick, no building sooner again than after so many ticks
const HAEUSER: usize = 3;
const RUHE: u64 = 8;
/// so many new boxes of one building a tick; of one that is whole and only gets its rooms
const TAUSCH: usize = 120;
pub(super) const AUSBAU: usize = 60;
/// (Verlauf::last)
const VIEL: usize = 5_000;
/// places of the ground a tick looks at; so much it comes up, goes down in one under what stands on it (m)
const PUNKTE: usize = 1_600;
const HEBT: f32 = 0.015;
const SENKT: f32 = 0.04;
/// a bridge gives way under a charge like this at once, or under so much of it all told in the same dozen metres (kg)
const BRUECKE: [f64; 2] = [50.0, 90.0];
/// no thing of a place feels a burst farther off than so many times the cube root of its charge (kg, m; umgelegt.rs)
const DRUCK: f64 = 6.0;
/// nearer to a wall that stands than this the rubble in a building is no solid ground: it would stick out on the wall's other side
const WAND: f32 = 0.9;

/// a place's hard surfaces (their boxes, their numbers) by squares, very large ones by themselves; how many of its surfaces were looked at so far: a city
/// has seventy thousand, so that goes on a little every tick from when somebody comes there
#[derive(Default)]
pub(super) struct Hart {
    bis: usize,
    felder: BTreeMap<(i32, i32), Vec<([f32; 4], u32)>>,
    gross: Vec<([f32; 4], u32)>,
}

const HART: f32 = 64.0;
const FLAECHEN: usize = 3_000;

impl Hart {
    fn weiter(&mut self, b: &Bestand, zahl: usize) {
        let bis = b.flaechen.len().min(self.bis.saturating_add(zahl));
        for (n, f) in b.flaechen[self.bis..bis].iter().enumerate().filter(|(_, f)| belag_von(f.art) != Belag::Erde) {
            let (k, n) = (landstrich::geo::kasten(&f.ecken), (self.bis + n) as u32);
            let q = k.map(|v| landstrich::noise::floor_i(v / HART));
            if (q[2] - q[0] + 1) * (q[3] - q[1] + 1) > 200 {
                self.gross.push((k, n));
                continue;
            }
            for z in q[1]..=q[3] {
                for x in q[0]..=q[2] {
                    self.felder.entry((x, z)).or_default().push((k, n));
                }
            }
        }
        self.bis = bis;
    }

    /// the topmost hard surface at a place
    fn an(&self, b: &Bestand, q: P) -> Option<Belag> {
        let hier = self.felder.get(&(landstrich::noise::floor_i(q.0 / HART), landstrich::noise::floor_i(q.1 / HART)));
        hier.into_iter().flatten().chain(&self.gross).filter(|(k, n)| q.0 > k[0] && q.0 < k[2] && q.1 > k[1] && q.1 < k[3] && landstrich::siedlung::geo::drin(&b.flaechen[*n as usize].ecken, q)).map(|k| k.1).max().map(|n| belag_von(b.flaechen[n as usize].art))
    }
}

/// (from, to: tile's places, the ends not with them)
type Feld = [usize; 4];

/// what a place is to rubble
#[derive(Clone, Copy, Debug, Default)]
pub(super) enum Stelle {
    #[default]
    Offen,
    Frei,
    /// in a building, so far inside its walls, its floor so high; which of the eight places round it (NEBEN) are outside, for one close to a wall
    Haus(HausNr, f32, f32, u8),
}

const NEBEN: [(i32, i32); 8] = [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)];

/// what one of a building's bodies is made of: which sheet, its middle, half its size
pub(super) type Klotz = (u16, [u32; 6]);

/// a building's bodies: their names; which of its tiles were solid when they were made (empty: not all of them are there yet), was it hollow, whole
#[derive(Default)]
pub(super) struct Kloetze {
    pub namen: Vec<Klotz>,
    pub fest: Vec<bool>,
    pub art: (bool, bool),
}

/// how high the ground is, with rubble and craters; where rubble lies in a building, over its floor
fn boden(land: Land, z: &Zerstoerung, p: [f64; 2]) -> f64 {
    if z.auflage.an(p[0], p[1]) == 0.0 { fest(land, p[0], p[1]) } else { z.boden(land, p[0], p[1]) }
}

/// how high something lies that comes down there: a roof or what is left of it too
pub fn oberstes(land: Land, z: Option<&Zerstoerung>, p: [f64; 2]) -> f64 {
    let da = z.map_or_else(|| land.0.dach(p[0] as f32, p[1] as f32), |z| z.dach(land, p[0] as f32, p[1] as f32)) as f64;
    z.map_or_else(|| fest(land, p[0], p[1]), |z| boden(land, z, p)).max(fest(land, p[0], p[1]) + da)
}

impl LandBoden {
    // ---- heights with the damage

    /// how high the ground is, with rubble and craters; in a damaged building its floor
    pub fn hoehe(&self, x: f64, z: f64) -> f64 {
        boden(self.land, &self.zerstoerung, [x, z])
    }

    /// does the roof over a place still stand
    pub fn bedacht(&self, x: f64, z: f64) -> bool {
        let voll = self.land.0.dach(x as f32, z as f32);
        voll > 0.0 && self.dach(x as f32, z as f32) > voll - 0.5
    }

    /// how high the roof over a place is, or what is left there
    pub fn dach(&self, x: f32, z: f32) -> f32 {
        self.zerstoerung.dach(self.land, x, z)
    }

    /// (land_boden::strahl)
    pub fn strahl(&self, o: Vec3, d: Vec3, weit: f64) -> Option<(f64, Vec3)> {
        super::strahl_mit(self.land, Some(&self.zerstoerung.reste()), o, d, weit)
    }

    /// (land_boden::hindernis)
    pub fn hindernis(&self, x: f64, z: f64) -> f64 {
        let h = super::hindernis(self.land, x, z);
        let unten = self.hoehe(x, z);
        if self.land.0.dach(x as f32, z as f32) <= 0.0 || self.bedacht(x, z) {
            return h.max(unten);
        }
        (fest(self.land, x, z) + self.dach(x as f32, z as f32) as f64).max(unten) + 0.5
    }

    // ---- hits

    fn belag(&mut self, x: f64, z: f64) -> Belag {
        let l = self.land.0;
        let p = (x as f32, z as f32);
        for &n in l.ortskorb.an(p.0, p.1) {
            let o = &l.orte[n as usize];
            let v = self.hart.entry(n as u16).or_default();
            v.weiter(&o.bestand, usize::MAX);
            if let Some(b) = v.an(&o.bestand, (p.0 - o.x, p.1 - o.z)) {
                return b;
            }
        }
        if l.wege.an(p.0, p.1).is_some() { Belag::Decke } else { Belag::Erde }
    }

    /// a burst: its charge (kg TNT); `frei`: neither water nor a vehicle keeps it off the ground
    pub fn treffer(&mut self, sim: &mut Simulation, ort: Vec3, richtung: Vec3, ladung: f64, nr: u32, frei: bool) {
        if auf_karte(ort.x, ort.z) || ladung <= 0.0 {
            return;
        }
        let t0 = self.messen.map_or(0, |f| f());
        self.getroffen(sim, ort, richtung, ladung, nr, frei);
        self.schaden_da[0] += self.messen.map_or(0, |f| f()) - t0;
    }

    fn getroffen(&mut self, sim: &mut Simulation, ort: Vec3, richtung: Vec3, ladung: f64, nr: u32, frei: bool) {
        self.zerstoerung.treffer(self.land, ort, richtung, ladung, 0.0, nr);
        self.drumherum(sim, ort, ladung, nr, frei);
    }

    /// what a burst does beside the buildings: walls, fences, lamps, bridges, the crater
    fn drumherum(&mut self, sim: &mut Simulation, ort: Vec3, ladung: f64, nr: u32, frei: bool) {
        let c = kubikwurzel(ladung);
        self.mauern_treffen(sim, ort, c, ladung, nr);
        self.druck(sim, ort, c);
        self.splittern(ort, ladung);
        if self.bruecke_treffen(sim, ort, ladung, nr) || !frei || ladung < crate::munster::LADUNG_MIN || haus_an(self.land, ort.x, ort.z, 0.0).is_some() {
            return;
        }
        let hoch = (ort.y - self.hoehe(ort.x, ort.z)).max(0.0);
        let belag = self.belag(ort.x, ort.z);
        self.zerstoerung.krater(self.land, ort, ladung, belag, hoch, nr);
        self.im_loch(sim, ort);
    }

    /// a burst's splinters in the trees about it: near it they fall (LandBoden::umwerfen), then come trunks without a crown, bare ones, brown ones; what several
    /// bursts did adds up.  In a dense wood that is work for some ticks (`weiter_splittern`)
    fn splittern(&mut self, ort: Vec3, ladung: f64) {
        if ladung >= SPLITTERT {
            self.splitter.push_back((ort, ladung, 0));
        }
    }

    /// so many squares of SPLITTERFELD m of the bursts that wait
    pub(super) fn weiter_splittern(&mut self, felder: usize) {
        for _ in 0..felder {
            let Some(&(ort, ladung, n)) = self.splitter.front() else { return };
            // (nobody waits: each at once)
            let alles = felder == usize::MAX;
            let r = crate::munster::faellweite(ladung);
            let weit = (SPLITTER_WEIT * r).min(60.0);
            let je = if alles { 1 } else { (2.0 * weit / SPLITTERFELD) as i32 + 1 };
            if n + 1 >= je * je {
                self.splitter.pop_front();
            } else if let Some(q) = self.splitter.front_mut() {
                q.2 += 1;
            }
            let seite = 2.0 * weit / je as f64;
            // (from its middle outwards)
            let (i, k) = if je > 1 {
                let mut v: Vec<(i32, i32)> = (0..je * je).map(|n| (n % je, n / je)).collect();
                v.sort_by_key(|q| ((2 * q.0 + 1 - je) * (2 * q.0 + 1 - je) + (2 * q.1 + 1 - je) * (2 * q.1 + 1 - je), *q));
                v[n as usize]
            } else {
                (0, 0)
            };
            let (x, z) = (ort.x - weit + i as f64 * seite, ort.z - weit + k as f64 * seite);
            self.splitterfeld(ort, r, weit, [x, z, x + seite, z + seite]);
        }
    }

    fn splitterfeld(&mut self, ort: Vec3, r: f64, weit: f64, k: [f64; 4]) {
        // (walls keep much of it)
        let stark = r * r * if haus_an(self.land, ort.x, ort.z, 0.0).is_some() { 0.4 } else { 1.0 };
        let nah = |x: f32, z: f32| (x as f64 - ort.x) * (x as f64 - ort.x) + (z as f64 - ort.z) * (z as f64 - ort.z);
        // (each tree is in one square)
        let hier = |s: &super::Stamm| s.hoch > 1.0 && s.x as f64 >= k[0] && (s.x as f64) < k[2] && s.z as f64 >= k[1] && (s.z as f64) < k[3] && nah(s.x, s.z) < weit * weit;
        let (mx, mz, halb) = (0.5 * (k[0] + k[2]), 0.5 * (k[1] + k[3]), 0.5 * (k[2] - k[0]) + 0.01);
        let mut alle: Vec<(super::Stamm, f32)> = self.finden(mx, mz, halb, |s, _| hier(s)).into_iter().map(|(q, n)| { let s = &self.kacheln[&q].staemme[n]; (s.0, s.1) }).collect();
        alle.extend(self.fern_staemme(mx, mz, halb).into_iter().filter(|s| hier(&s.0)));
        // (what grows under a wood's trees, bushes: nobody runs into those, they have no bodies)
        landstrich::baeume::im_kasten(self.land.0, [k[0] as f32, k[1] as f32, k[2] as f32, k[3] as f32], &mut |b| {
            let s = super::Stamm { x: b.x, z: b.z, r: b.r, hoch: b.hoch, art: b.art };
            if b.r < 0.035 && hier(&s) {
                alle.push((s, fern(Some(self.land), s.x as f64, s.z as f64) as f32));
            }
        });
        let mut neu: Vec<(super::Stamm, f32, Baumrest)> = Vec::new();
        for (s, y) in alle {
            let nr = super::stelle(&s);
            let w = self.wunden.entry(nr).or_insert(0.0);
            // (behind a house it is spared most of it)
            let zwischen = |t: f64| haus_an(self.land, ort.x + (s.x as f64 - ort.x) * t, ort.z + (s.z as f64 - ort.z) * t, 0.0).is_some();
            let da = (stark / nah(s.x, s.z).max(1.0)) as f32 * if zwischen(0.4) || zwischen(0.75) { SCHUTZ } else { 1.0 };
            *w += da;
            // (one that falls at once takes what is left of its crown with it)
            let ganz = da >= 1.0 && crate::zerstoerung::wuerfel(nr.0 as u32, nr.1 as u32, 0xBA04) < 0.6;
            if let Some(rest) = wunde(*w, nr).map(|r| if ganz { Baumrest::Kahl } else { r }).filter(|r| self.entkront.get(&nr).is_none_or(|e| e.2 < *r)) {
                neu.push((s, y, rest));
            }
        }
        if !neu.is_empty() {
            let da = Arc::make_mut(&mut self.entkront);
            da.extend(neu.into_iter().map(|t| (super::stelle(&t.0), t)));
        }
    }

    /// what stood where there is a hole now is gone, the heavy things too: stacks, containers, huts
    fn im_loch(&mut self, sim: &mut Simulation, ort: Vec3) {
        const WEIT: f64 = 16.0;
        let l = self.land.0;
        let mut weg: Vec<Schluessel> = Vec::new();
        for k in kachel(ort.z - WEIT)..=kachel(ort.z + WEIT) {
            for i in kachel(ort.x - WEIT)..=kachel(ort.x + WEIT) {
                for s in self.korb.auf(i, k).filter(|s| s.0 == Sorte::Ding && !self.platt.contains(s)) {
                    let o = &l.orte[s.1 as usize];
                    let d = &o.bestand.dinge[s.2 as usize];
                    if weicht(d.art, d.wurf) && loch_an(&self.zerstoerung.auflage, o.x + d.x, o.z + d.z) {
                        weg.push(s);
                    }
                }
            }
        }
        weg.sort();
        weg.dedup();
        for s in weg {
            self.platt.insert(s);
            self.erneuern(sim, s);
        }
    }

    /// weeks of fire that were worked out beforehand (zerstoerung::raffer): the buildings as they are left, then everything about them, burst by burst
    pub fn umkaempft(&mut self, sim: &mut Simulation, z: crate::zerstoerung::Zerstoerung, v: impl Iterator<Item = (Vec3, f64, u32)>) {
        let vorher = core::mem::replace(&mut self.zerstoerung, z);
        self.zerstoerung.nach(self.land, vorher);
        for (ort, ladung, nr) in v {
            if !auf_karte(ort.x, ort.z) {
                let trocken = self.land.0.wasser.spiegel(ort.x as f32, ort.z as f32).is_none_or(|y| (y as f64) < fest(self.land, ort.x, ort.z) + 0.4);
                self.drumherum(sim, ort, ladung, nr, trocken);
                self.weiter_splittern(usize::MAX);
                // (the trees: they lie already when one comes)
                let r = crate::munster::faellweite(ladung);
                for q in self.finden(ort.x, ort.z, r, |s, _| (s.x as f64 - ort.x) * (s.x as f64 - ort.x) + (s.z as f64 - ort.z) * (s.z as f64 - ort.z) < r * r) {
                    self.faellen(sim, q, [1.0, 0.0]);
                }
                self.fern_umwerfen(ort.x, ort.z, r, 0.5 * super::GESEHEN);
            }
        }
        self.platt.liegen();
    }

    /// a shell without a charge, a bullet (mm)
    pub fn einschlag(&mut self, ort: Vec3, kaliber: f64) {
        if !auf_karte(ort.x, ort.z) {
            self.zerstoerung.einschlag(self.land, ort, kaliber);
        }
    }

    /// loose rubble a hull would lie on gives way (Zerstoerung::bauch)
    pub fn bauch(&mut self, huelle: &Iso, halb: Vec3, unten: &dyn Fn(f64) -> f64, raeder: bool) {
        if !auf_karte(huelle.pos.x, huelle.pos.z) {
            self.zerstoerung.bauch(self.land, huelle, halb, unten, raeder);
        }
    }

    /// a hull goes on into what stands there (Zerstoerung::rammen); its bodies are out of the way in this very tick -> the energy that took (J)
    #[allow(clippy::too_many_arguments)]
    pub fn rammen(&mut self, sim: &mut Simulation, huelle: &Iso, halb: Vec3, unter: f64, v: Vec3, masse: f64, panzer: bool) -> f64 {
        if auf_karte(huelle.pos.x, huelle.pos.z) {
            return 0.0;
        }
        let t0 = self.messen.map_or(0, |f| f());
        let e = self.zerstoerung.rammen(self.land, huelle, halb, unter, v, masse, panzer);
        if panzer {
            self.zerstoerung.walzen(huelle, halb);
        }
        while let Some(h) = self.zerstoerung.sofort.pop_first() {
            // (a wall that broke is out of the way before the next step: no waiting)
            self.haeuser_ruhe.remove(&h);
            self.haus_wechsel(sim, h, true);
        }
        self.schaden_da[1] += self.messen.map_or(0, |f| f()) - t0;
        e
    }

    fn mauern_treffen(&mut self, sim: &mut Simulation, ort: Vec3, c: f64, ladung: f64, nr: u32) {
        let l = self.land.0;
        let r = 2.6 * c + 0.3;
        let mut alle: Vec<Schluessel> = Vec::new();
        for k in kachel(ort.z - r)..=kachel(ort.z + r) {
            for i in kachel(ort.x - r)..=kachel(ort.x + r) {
                alle.extend(self.korb.auf(i, k).filter(|s| s.0 == Sorte::Zaun && !self.platt.contains(s)));
            }
        }
        alle.sort_unstable();
        alle.dedup();
        for s in alle {
            let o = &l.orte[s.1 as usize];
            let z = &o.bestand.zaeune[s.2 as usize];
            let q = (s.3 >> 8) as usize;
            let zahl = mauern::stuecke(z, q);
            // (a town wall is one body a stretch, but breaks in pieces)
            let teile = if zahl == stuecke(z, q) { s.3 & 255..(s.3 & 255) + u32::from(zahl > 0) } else { 0..zahl };
            let (dx, dz) = ((ort.x - o.x as f64) as f32, (ort.z - o.z as f64) as f32);
            let mut neu = false;
            let mut leer = true;
            for i in teile.clone() {
                let Some(m) = mauern::stueck(z, stueck(q, i)) else { continue };
                let p = m.ort(0.5);
                let weit = r as f32 + 0.5 * m.lang();
                if (p.0 - dx).abs() > weit || (p.1 - dz).abs() > weit {
                    leer = false;
                    continue;
                }
                let mitte = Vec3::new((o.x + p.0) as f64, 0.0, (o.z + p.1) as f64);
                let y = ort.y - fern(Some(self.land), mitte.x, mitte.z);
                let (n, w) = self.zerstoerung.mauer_treffer((s.1, s.2, stueck(q, i)), &m, mitte, [dx, y as f32, dz], ladung as f32, nr);
                neu |= n;
                leer &= w;
            }
            if !neu {
                continue;
            }
            if leer && zaun_haelt(z).is_some() {
                self.platt.insert(s);
            }
            self.erneuern(sim, s);
        }
    }

    /// a thing's bodies anew, if it has some just now
    fn erneuern(&mut self, sim: &mut Simulation, s: Schluessel) {
        let Some(n) = self.gemeinsam.get(&s).map(|g| g.1) else { return };
        let neu = self.koerper(sim, s);
        self.zerstoerung.hat_koerper(s.0 == Sorte::Haus, (s.1, s.2), true);
        if let Some(g) = self.gemeinsam.insert(s, (neu, n)) {
            for k in g.0 {
                sim.remove(k);
            }
        }
    }

    /// fences, hedges, lamps, tables, stalls, huts, cranes near a burst: broken to pieces, or thrown over, away from it (umgelegt.rs says how near).  `c`: the cube
    /// root of its charge
    fn druck(&mut self, sim: &mut Simulation, ort: Vec3, c: f64) {
        let l = self.land.0;
        // (walls keep much of it)
        let c = c * if haus_an(self.land, ort.x, ort.z, 0.0).is_some() { 0.45 } else { 1.0 };
        let r = DRUCK * c;
        // (None: in pieces)
        let mut weg: Vec<(Schluessel, Option<[f64; 2]>)> = Vec::new();
        for k in kachel(ort.z - r)..=kachel(ort.z + r) {
            for i in kachel(ort.x - r)..=kachel(ort.x + r) {
                for s in self.korb.auf(i, k).filter(|s| matches!(s.0, Sorte::Zaun | Sorte::Ding) && !self.platt.zerbrochen(s)) {
                    let o = &l.orte[s.1 as usize];
                    let (dx, dz) = (ort.x - o.x as f64, ort.z - o.z as f64);
                    if s.0 == Sorte::Zaun {
                        let z = &o.bestand.zaeune[s.2 as usize];
                        let q = (s.3 >> 8) as usize;
                        if zaun_haelt(z).is_none() || matches!(z.art, Zaunart::Mauer | Zaunart::Bruchsteinmauer) && z.hoch > 0.5 {
                            continue;
                        }
                        let (a, b, zahl) = (z.punkte[q], z.punkte[q + 1], stuecke(z, q) as f32);
                        let t = ((s.3 & 255) as f32 + 0.5) / zahl;
                        let m = ((a.0 + (b.0 - a.0) * t) as f64, (a.1 + (b.1 - a.1) * t) as f64);
                        let weit = zaun_druck(z) * c + 0.8;
                        if (m.0 - dx).abs() > weit || (m.1 - dz).abs() > weit {
                            continue;
                        }
                        let y = fern(Some(self.land), m.0 + o.x as f64, m.1 + o.z as f64);
                        if abstand([m.0 - dx, (y - ort.y).min(0.0) + 0.5, m.1 - dz]) < weit {
                            weg.push((s, None));
                        }
                    } else {
                        let d = &o.bestand.dinge[s.2 as usize];
                        let v = [d.x as f64 - dx, 0.0, d.z as f64 - dz];
                        if v[0].abs() > r || v[2].abs() > r {
                            continue;
                        }
                        // (cars, bicycles, containers are autos.rs')
                        let Some([bricht, kippt]) = ding_druck(d.art).filter(|_| crate::autos::von_ding(o, d).is_none()) else { continue };
                        let y = fern(Some(self.land), (o.x + d.x) as f64, (o.z + d.z) as f64);
                        // (none is as strong as the next one; what is large is near sooner)
                        let zaeh = 0.8 + 0.4 * crate::zerstoerung::wuerfel(s.1 as u32, s.2, 0xD17);
                        let gross = super::ding_halb(d.art, d.wurf).map_or(0.0, |h| 0.7 * h[0].min(h[2]));
                        let weit = (abstand([v[0], (y + 1.0 - ort.y).min(0.0), v[2]]) - gross).max(0.0) / (c * zaeh as f64);
                        if weit < bricht {
                            weg.push((s, None));
                        } else if weit < kippt && !self.platt.contains(&s) {
                            let l = abstand([v[0], 0.0, v[2]]).max(1e-6);
                            weg.push((s, Some([v[0] / l, v[2] / l])));
                        }
                    }
                }
            }
        }
        weg.sort_by_key(|w| w.0);
        weg.dedup_by_key(|w| w.0);
        for (s, kippt) in weg {
            if let Some(hin) = kippt {
                let hin = self.fallrichtung(s.1, s.2, hin);
                self.platt.faellt(s, hin, 0.0);
            } else {
                self.platt.zerbricht(s);
            }
            self.erneuern(sim, s);
        }
    }

    /// a burst on a bridge or close under it: is it on one?  A large charge, or many at one place, take its deck away
    fn bruecke_treffen(&mut self, sim: &mut Simulation, ort: Vec3, ladung: f64, nr: u32) -> bool {
        let korb = self.korb.clone();
        let mut auf = false;
        for s in korb.auf(kachel(ort.x), kachel(ort.z)).filter(|s| s.0 == Sorte::Bruecke) {
            let b = &korb.bruecken[s.2 as usize];
            let mut weit = 0.0f64;
            let mut best: Option<(f64, f64, f64)> = None;
            for w in b.linie.windows(2) {
                let (p, q) = (w[0], w[1]);
                let (ex, ez) = ((q.0 .0 - p.0 .0) as f64, (q.0 .1 - p.0 .1) as f64);
                let l = sqrt(ex * ex + ez * ez).max(1e-6);
                let t = (((ort.x - p.0 .0 as f64) * ex + (ort.z - p.0 .1 as f64) * ez) / (l * l)).clamp(0.0, 1.0);
                let d = abstand([ort.x - p.0 .0 as f64 - ex * t, 0.0, ort.z - p.0 .1 as f64 - ez * t]);
                if best.is_none_or(|b| d < b.0) {
                    best = Some((d, weit + l * t, p.1 as f64 + (q.1 - p.1) as f64 * t));
                }
                weit += l;
            }
            let Some((d, m, y)) = best else { continue };
            if d > b.halb as f64 + 1.0 || ort.y < y - 3.5 || ort.y > y + 2.5 {
                continue;
            }
            let luecke = self.gesprengt.get(&s.2).copied().or(b.luecke);
            if luecke.is_some_and(|g| m > g[0] as f64 && m < g[1] as f64) {
                continue;
            }
            auf = true;
            if ort.y > y - 0.6 {
                self.zerstoerung.brueckenmal(Vec3::new(ort.x, y, ort.z), ort.y - y, b.halb as f64 - d, ladung, nr);
            }
            let last = self.zerstoerung.bruecken.entry((s.2, (m / 12.0) as u32)).or_insert(0.0);
            *last += ladung as f32;
            if ladung < BRUECKE[0] && (*last as f64) < BRUECKE[1] {
                continue;
            }
            let halb = 1.25 * kubikwurzel(ladung.max(BRUECKE[1]));
            let mut g = [(m - halb).max(0.0) as f32, (m + halb).min(weit) as f32];
            // (one gap a bridge: it grows)
            if let Some(a) = luecke {
                g = [g[0].min(a[0]), g[1].max(a[1])];
            }
            self.sprengen(sim, s.2, g);
            // (what stood on it)
            self.geweckt.push((ort, 0.5 * (g[1] - g[0]) as f64 + 14.0));
        }
        auf
    }

    // ---- a tick

    /// the damage goes on; bodies and ground follow it.  `bedarf`: who stands or drives where
    pub(super) fn schaden_tick(&mut self, sim: &mut Simulation, bedarf: &[Bedarf]) {
        let t0 = self.messen.map_or(0, |f| f());
        let t = self.zerstoerung.takt() + 1;
        self.zerstoerung.tick(self.land, t);
        let t1 = self.messen.map_or(0, |f| f());
        // ---- buildings
        // (one no tile holds gets its bodies when a tile comes: after weeks of fire they are thousands, and who opened a door waited for all of them)
        for h in self.zerstoerung.geformt() {
            if self.gemeinsam.contains_key(&(Sorte::Haus, h.0, h.1, 0)) || self.betreten.ist(h) {
                self.haeuser_neu.entry(h).or_insert(t);
            }
        }
        for n in 0..HAEUSER {
            // (a tick that did much already makes one)
            if n > 0 && self.zerstoerung.verlauf.last > VIEL {
                break;
            }
            let Some(h) = self.haeuser_neu.iter().filter(|h| *h.1 <= t).min_by_key(|h| (*h.1, *h.0)).map(|h| *h.0) else { break };
            self.haus_neu(sim, h);
        }
        self.haeuser_ruhe.retain(|_, r| *r > t);
        if t & 15 == 0 {
            self.sengen(sim, 8);
        }
        self.weiter_splittern(SPLITTERFELDER);
        // ---- the streets of the places somebody is in, one place at a time
        let l = self.land.0;
        for b in bedarf.iter().filter(|b| b.eng > 0.0 && !auf_karte(b.ort.x, b.ort.z)) {
            let offen = l.ortskorb.an(b.ort.x as f32, b.ort.z as f32).iter().find(|n| self.hart.get(&(**n as u16)).map_or(0, |h| h.bis) < l.orte[**n as usize].bestand.flaechen.len());
            if let Some(n) = offen {
                self.hart.entry(*n as u16).or_default().weiter(&l.orte[*n as usize].bestand, FLAECHEN);
                break;
            }
        }
        let t2 = self.messen.map_or(0, |f| f());
        self.angleichen(sim, bedarf);
        let [a, b] = core::mem::take(&mut self.schaden_da);
        self.schaden_us = [t1 - t0, t2 - t1, self.messen.map_or(0, |f| f()) - t2, a, b];
    }

    /// a building's bodies as it stands now (nothing, if no tile holds it just now: it gets them when one comes)
    pub fn haus_neu(&mut self, sim: &mut Simulation, nr: HausNr) {
        self.haus_wechsel(sim, nr, false);
    }

    /// `sofort`: all of them now, or many of them one tick after the other
    fn haus_wechsel(&mut self, sim: &mut Simulation, nr: HausNr, sofort: bool) {
        let t = self.zerstoerung.takt();
        if let Some(ab) = self.haeuser_ruhe.get(&nr).filter(|_| self.haeuser_neu.contains_key(&nr)) {
            // (a moment ago already: later)
            self.haeuser_neu.insert(nr, (*ab).max(t + 1));
            return;
        }
        self.haeuser_neu.remove(&nr);
        // (its panes alone: no body of it changes, unless somebody is in it)
        let ganz = self.zerstoerung.steht_ganz(nr);
        if ganz && !self.betreten.ist(nr) {
            return;
        }
        let s = (Sorte::Haus, nr.0, nr.1, 0);
        if !self.gemeinsam.contains_key(&s) {
            return;
        }
        self.haeuser_ruhe.insert(nr, t + RUHE);
        self.haus_tauschen(sim, nr, if sofort { usize::MAX } else if ganz { AUSBAU } else { TAUSCH });
        if ganz {
            return;
        }
        // (what stood on one of its floors)
        let o = &self.land.0.orte[nr.0 as usize];
        let h = &o.bestand.haeuser[nr.1 as usize];
        self.geweckt.push((Vec3::new((o.x + h.x) as f64, 0.0, (o.z + h.z) as f64), h.r as f64));
        // (its rubble was no ground as long as it was solid, nor close to its walls before it was a stump)
        let stumpf = self.zerstoerung.haus(nr).is_some_and(|s| s.klasse >= Klasse::Stumpf);
        if self.haus_boden.insert(nr, stumpf) != Some(stumpf) {
            let r = h.r as f64;
            self.feld(o.x as f64 + h.x as f64 - r, o.z as f64 + h.z as f64 - r, o.x as f64 + h.x as f64 + r, o.z as f64 + h.z as f64 + r);
        }
    }

    /// ... only those that are others than before: a shell changes a few of its hundreds
    pub(super) fn haus_tauschen(&mut self, sim: &mut Simulation, nr: HausNr, hoechstens: usize) {
        let s = (Sorte::Haus, nr.0, nr.1, 0);
        let Some(alt) = self.gemeinsam.get(&s).map(|g| g.0.len()) else { return };
        let kennt = self.kloetze.remove(&nr).filter(|k| k.namen.len() == alt);
        let Some(mut f) = self.haus_als(nr, kennt.as_ref()) else { return self.erneuern(sim, s) };
        let (formen, neu, kacheln) = (core::mem::take(&mut f.v), core::mem::take(&mut f.namen), f.fest.len());
        let Some(g) = self.gemeinsam.get_mut(&s) else { return };
        let alt = core::mem::take(&mut g.0);
        let mut namen = Vec::with_capacity(alt.len() + neu.len());
        let mut da: Vec<(Klotz, Option<physics::BodyId>)> = Vec::new();
        for (n, id) in alt.into_iter().enumerate() {
            // (what it had when it was whole has no names: that goes last)
            let k = kennt.as_ref().map_or((super::hohl::UNBEKANNT, [n as u32, 0, 0, 0, 0, 0]), |k| k.namen[n]);
            if kennt.is_some() && f.bleibt(&k) {
                g.0.push(id);
                namen.push(k);
            } else {
                da.push((k, Some(id)));
            }
        }
        da.sort_by_key(|k| k.0);
        let zahl = formen.len();
        let mut anders = 0;
        let mut fehlt = false;
        for ((form, iso), k) in formen.into_iter().zip(neu) {
            let gleich = da.binary_search_by_key(&k, |d| d.0).ok().and_then(|n| da[n].1.take());
            if gleich.is_none() {
                if anders >= hoechstens {
                    fehlt = true;
                    continue;
                }
                anders += 1;
            }
            let Some(id) = gleich.or_else(|| sim.add(RigidBody::fixed(form, iso).with_layers(EBENE_WELT, u32::MAX)).ok()) else { continue };
            g.0.push(id);
            namen.push(k);
        }
        for (k, id) in da.into_iter().filter_map(|d| d.1.map(|id| (d.0, id))) {
            if fehlt {
                g.0.push(id);
                namen.push(k);
            } else {
                sim.remove(id);
            }
        }
        if fehlt {
            // (what was there stays until all of the new is)
            self.haeuser_ruhe.remove(&nr);
            self.haeuser_neu.insert(nr, self.zerstoerung.takt() + 1);
        }
        self.kloetze.insert(nr, Kloetze { namen, fest: if fehlt { Vec::new() } else { f.fest }, art: f.art });
        // (a box is worth three tiles, one that is new or goes fifteen)
        let last = 3 * zahl + 15 * anders + kacheln / 32;
        self.zerstoerung.dazu(last);
        self.zerstoerung.verlauf.last += last;
        self.zerstoerung.hat_koerper(true, nr, true);
        if !fehlt {
            self.tueren_fest(sim, nr);
        }
    }

    /// (checks) are the bodies of damaged buildings what they would be if all of each were made at once -> how many buildings, how many of them are not
    pub fn koerper_pruefen(&self) -> (usize, usize) {
        let (mut zahl, mut anders) = (0, 0);
        for (nr, k) in self.kloetze.iter().filter(|k| !k.1.fest.is_empty() && !self.haeuser_neu.contains_key(k.0)) {
            let Some(mut soll) = self.haus_als(*nr, None).filter(|f| f.art == k.art && f.fest == k.fest) else { continue };
            let mut ist = k.namen.clone();
            soll.namen.sort_unstable();
            ist.sort_unstable();
            zahl += 1;
            anders += usize::from(soll.namen != ist);
        }
        (zahl, anders)
    }

    /// what is left of a building, of a wall, as solid shapes (None: nothing of it is damaged)
    pub(super) fn beschaedigt(&self, s: Schluessel) -> Option<Vec<(Shape, Iso)>> {
        let mut v = Vec::new();
        match s.0 {
            Sorte::Haus => return self.haus_als((s.1, s.2), None).map(|f| f.v),
            Sorte::Zaun => {
                let o = &self.land.0.orte[s.1 as usize];
                let z = &o.bestand.zaeune[s.2 as usize];
                let q = (s.3 >> 8) as usize;
                let zahl = mauern::stuecke(z, q);
                let teile = if zahl == stuecke(z, q) { s.3 & 255..(s.3 & 255) + u32::from(zahl > 0) } else { 0..zahl };
                if !teile.clone().any(|i| self.zerstoerung.mauer((s.1, s.2, stueck(q, i))).is_some()) {
                    return None;
                }
                for i in teile {
                    if let Some(m) = mauern::stueck(z, stueck(q, i)) {
                        mauer_formen(self.land, (o.x, o.z), &m, self.zerstoerung.mauer((s.1, s.2, stueck(q, i))), &mut v);
                    }
                }
            }
            _ => return None,
        }
        Some(v)
    }

    // ---- the ground

    /// places of the ground that are to be looked at again
    fn feld(&mut self, x0: f64, z0: f64, x1: f64, z1: f64) {
        let bis = (N - 1) as f64;
        for k in kachel(z0 - 1.0)..=kachel(z1 + 1.0) {
            for i in kachel(x0 - 1.0)..=kachel(x1 + 1.0) {
                let (ox, oz) = (i as f64 * SEITE, k as f64 * SEITE);
                let r = [(x0 - ox - 1.0).clamp(0.0, bis) as usize, (z0 - oz - 1.0).clamp(0.0, bis) as usize, (x1 - ox + 1.0).clamp(0.0, bis) as usize + 1, (z1 - oz + 1.0).clamp(0.0, bis) as usize + 1];
                offen(&mut self.uneben, (i, k), r);
            }
        }
    }

    fn stelle(&self, x: i32, z: i32) -> Stelle {
        let Some(nr) = haus_an(self.land, x as f64, z as f64, 0.0) else { return Stelle::Frei };
        let o = &self.land.0.orte[nr.0 as usize];
        let tief = o.bestand.teile(&o.bestand.haeuser[nr.1 as usize]).iter().map(|t| wand(t, x as f32 - o.x, z as f32 - o.z)).fold(f32::MIN, f32::max);
        let aussen = if tief >= WAND { 0 } else { NEBEN.iter().enumerate().filter(|(_, d)| haus_an(self.land, (x + d.0) as f64, (z + d.1) as f64, 0.0).is_none()).fold(0u8, |m, (n, _)| m | 1 << n) };
        Stelle::Haus(nr, tief, hausgrund(self.land, nr)[1] as f32, aussen)
    }

    /// how high a place of a tile's ground is to be (`h`: as the land has it; `a`: what lies there, cm; `ort`: where it is)
    fn soll(&self, s: Stelle, a: i16, h: f32, ort: (i32, i32)) -> f32 {
        let Stelle::Haus(nr, tief, null, neben) = s else { return h + a as f32 * 0.01 };
        let Some(s) = self.zerstoerung.haus(nr).filter(|_| !self.zerstoerung.steht_ganz(nr)) else { return h };
        let voll = null + a as f32 * 0.01;
        if tief >= WAND || s.klasse >= Klasse::Stumpf {
            return h.max(voll);
        }
        // (close to a wall no higher than what lies before it outside, or the ground would show through it there.  It used to stay bare: a ditch a stride wide and
        // as deep as the heaps on both sides, behind every hole one could drive in through; cars fell into it and never came out)
        let aussen = NEBEN.iter().enumerate().filter(|n| neben & 1 << n.0 != 0).map(|(_, d)| (ort.0 + d.0, ort.1 + d.1)).fold(f32::MIN, |m, (x, z)| m.max(fest(self.land, x as f64, z as f64) as f32 + 0.01 * self.zerstoerung.auflage.zelle(x, z).hoch as f32));
        h.max(voll.min(aussen))
    }

    /// a tile that was just made: its ground with what lies and gapes there
    pub(super) fn boden_mit(&self, i: i32, k: i32, h: &[f32]) -> Option<Vec<f32>> {
        let a = &self.zerstoerung.auflage;
        if a.leer() || !(0..4).any(|q| a.da(i + q % 2, k + q / 2)) {
            return None;
        }
        let (x0, z0) = (i * SEITE as i32, k * SEITE as i32);
        Some(h.iter().enumerate().map(|(q, h)| {
            let (x, z) = (x0 + (q % N) as i32, z0 + (q / N) as i32);
            match a.zelle(x, z).hoch {
                0 => *h,
                a => self.soll(self.stelle(x, z), a, *h, (x, z)),
            }
        }).collect())
    }

    /// the bodies' ground after the layer: so many places a tick, one field after the other
    fn angleichen(&mut self, sim: &mut Simulation, bedarf: &[Bedarf]) {
        for (x0, z0, x1, z1) in self.zerstoerung.auflage.neues() {
            self.feld(x0 as f64, z0 as f64, x1 as f64, z1 as f64);
        }
        let mut rest = PUNKTE;
        let alle = core::mem::take(&mut self.uneben);
        let mut spaeter: Vec<((i32, i32), Feld)> = Vec::new();
        for (t, f) in alle {
            if rest == 0 {
                offen(&mut self.uneben, t, f);
                continue;
            }
            let (i, k) = t;
            // (one that is not there takes it with it when it comes)
            let Some(mut q) = self.kacheln.remove(&t) else { continue };
            let b = f[2] - f[0];
            let bis = f[3].min(f[1] + rest.div_ceil(b.max(1)));
            rest = rest.saturating_sub(b * (bis - f[1]));
            let (x0, z0) = (i * SEITE as i32, k * SEITE as i32);
            let nah: Vec<([f64; 2], f64)> = bedarf.iter().filter(|b| b.eng > 0.0).map(|b| ([b.ort.x - x0 as f64, b.ort.z - z0 as f64], b.eng.min(12.0))).filter(|(p, r)| p[0] + r > f[0] as f64 && p[0] - r < f[2] as f64 && p[1] + r > f[1] as f64 && p[1] - r < bis as f64).collect();
            if q.stellen.is_empty() {
                q.stellen.resize(N * N, Stelle::Offen);
            }
            let ist = q.ist.as_deref().unwrap_or(&q.h);
            let mut neu: Vec<f32> = Vec::with_capacity(b * (bis - f[1]));
            let (mut langsam, mut anders) = (None::<Feld>, None::<Feld>);
            let dazu = |f: &mut Option<Feld>, x: usize, z: usize| {
                let a = f.get_or_insert([x, z, x + 1, z + 1]);
                *a = [a[0].min(x), a[1].min(z), a[2].max(x + 1), a[3].max(z + 1)];
            };
            let tafel = self.zerstoerung.auflage.tafel(i, k);
            for z in f[1]..bis {
                for x in f[0]..f[2] {
                    let n = z * N + x;
                    let (wx, wz) = (x0 + x as i32, z0 + z as i32);
                    let a = if x < N - 1 && z < N - 1 { tafel.map_or(0, |t| t[z * (N - 1) + x].hoch) } else { self.zerstoerung.auflage.zelle(wx, wz).hoch };
                    let soll = if a == 0 { q.h[n] } else {
                        if matches!(q.stellen[n], Stelle::Offen) {
                            q.stellen[n] = self.stelle(wx, wz);
                        }
                        self.soll(q.stellen[n], a, q.h[n], (wx, wz))
                    };
                    let v = if soll != ist[n] && nah.iter().any(|(p, r)| (p[0] - x as f64).abs() < *r && (p[1] - z as f64).abs() < *r) { soll.clamp(ist[n] - SENKT, ist[n] + HEBT) } else { soll };
                    if v != soll {
                        dazu(&mut langsam, x, z);
                    }
                    if v != ist[n] {
                        dazu(&mut anders, x, z);
                    }
                    neu.push(v);
                }
            }
            if bis < f[3] {
                offen(&mut self.uneben, t, [f[0], bis, f[2], f[3]]);
            }
            spaeter.extend(langsam.map(|l| (t, l)));
            if let Some(a) = anders {
                let ist = q.ist.get_or_insert_with(|| q.h.clone());
                let mut werte: Vec<f32> = Vec::with_capacity((a[2] - a[0]) * (a[3] - a[1]));
                for z in a[1]..a[3] {
                    for x in a[0]..a[2] {
                        let v = neu[(z - f[1]) * b + x - f[0]];
                        ist[z * N + x] = v;
                        werte.push(v);
                    }
                }
                sim.set_heights(q.boden, [a[0], a[1]], [a[2] - a[0], a[3] - a[1]], &werte);
                let m = Vec3::new(x0 as f64 + 0.5 * (a[0] + a[2]) as f64, 0.0, z0 as f64 + 0.5 * (a[1] + a[3]) as f64);
                self.geweckt.push((m, 0.71 * (a[2] - a[0]).max(a[3] - a[1]) as f64 + 1.0));
            }
            self.kacheln.insert(t, q);
        }
        // (what goes slowly comes last: nobody waits for it)
        for (t, f) in spaeter {
            offen(&mut self.uneben, t, f);
        }
    }

    /// what came down since this was asked last: pieces of buildings, how heavy, how fast
    pub fn gelandet(&mut self) -> Vec<Staub> {
        let bis = core::mem::replace(&mut self.staub_da, self.zerstoerung.staub.last().map_or(0, |s| s.nr));
        self.zerstoerung.staub.iter().filter(|s| s.nr > bis).copied().collect()
    }

    /// rubble came down on a place: a tree that stands there loses its crown (`entkront`, for the picture: its trunk stays), lamps, signs, benches, fences
    /// lie down -> is it one of the first there (a car under it takes these alone)
    pub(crate) fn verschuettet(&mut self, sim: &mut Simulation, ort: Vec3) -> bool {
        let n = self.verschuettet.entry((super::ab(ort.x), super::ab(ort.z))).or_insert(0);
        if *n >= 4 {
            return false;
        }
        *n += 1;
        if *n > 1 {
            return true;
        }
        for (q, n) in self.finden(ort.x, ort.z, 2.4, |s, y| s.hoch > 3.0 && y + 0.35 * s.hoch as f64 > ort.y - 1.0) {
            let s = &self.kacheln[&q].staemme[n];
            let (stelle, s) = (super::stelle(&s.0), (s.0, s.1, Baumrest::Stumpf));
            Arc::make_mut(&mut self.entkront).insert(stelle, s);
        }
        self.druck(sim, ort, 1.1);
        true
    }

    /// what burnt out since this was asked last took the leaves of the trees beside it with it (`entkront`), and what burns of the things there: so many buildings
    fn sengen(&mut self, sim: &mut Simulation, viele: usize) {
        let z = &self.zerstoerung;
        if self.versengt.2 != z.lauf() {
            let neu: Vec<HausNr> = z.seit(self.versengt.2).map(|h| h.0).filter(|h| z.haus(*h).is_some_and(|s| s.klasse >= Klasse::Ausgebrannt)).collect();
            self.versengt.2 = z.lauf();
            for h in neu {
                if self.versengt.1.insert(h) {
                    self.versengt.0.push(h);
                }
            }
        }
        let l = self.land.0;
        let ab = self.versengt.0.len().saturating_sub(viele);
        let mut je: BTreeMap<u16, Vec<u32>> = BTreeMap::new();
        for nr in self.versengt.0.split_off(ab) {
            je.entry(nr.0).or_default().push(nr.1);
        }
        let mut verbrannt = Vec::new();
        for (ort, haeuser) in je {
            let o = &l.orte[ort as usize];
            // (a place's trees and things looked at once, however many of its buildings burnt: those by squares of 32 m)
            let feld = |v: f32| super::ab(v as f64 / 32.0);
            let mut korb: BTreeMap<(i32, i32), Vec<u32>> = BTreeMap::new();
            for n in haeuser {
                let h = &o.bestand.haeuser[n as usize];
                let r = h.r + 9.0 + HEISS;
                for k in feld(h.z - r)..=feld(h.z + r) {
                    for i in feld(h.x - r)..=feld(h.x + r) {
                        korb.entry((i, k)).or_default().push(n);
                    }
                }
            }
            let z = &self.zerstoerung;
            let rest = |x: f32, y: f32| korb.get(&(feld(x), feld(y))).into_iter().flatten().filter_map(|n| versengt(&o.bestand, *n as usize, z.haus((ort, *n))?, x, y)).max();
            let mut neu = Vec::new();
            for (t, rest) in o.bestand.baeume.iter().filter(|t| t.hoch > 3.0).filter_map(|t| rest(t.x, t.z).map(|r| (t, r))) {
                let (x, z) = (o.x + t.x, o.z + t.z);
                let stamm = super::Stamm { x, z, r: super::dick(t.hoch), hoch: t.hoch, art: t.art };
                let ort = super::stelle(&stamm);
                if !self.liegt.contains(&ort) && self.entkront.get(&ort).is_none_or(|e| e.2 < rest) {
                    let y = fern(Some(self.land), x as f64, z as f64) as f32;
                    neu.push((ort, (stamm, y, rest)));
                }
            }
            for (n, d) in o.bestand.dinge.iter().enumerate().filter(|d| super::umgelegt::brennt(d.1.art)) {
                let schluessel = (Sorte::Ding, ort, n as u32, 0);
                if !self.platt.zerbrochen(&schluessel) && rest(d.x, d.z).is_some_and(|r| r >= Baumrest::Kahl) {
                    verbrannt.push(schluessel);
                }
            }
            if !neu.is_empty() {
                Arc::make_mut(&mut self.entkront).extend(neu);
            }
        }
        for s in verbrannt {
            self.platt.zerbricht(s);
            self.erneuern(sim, s);
        }
    }

    /// where something moved since this was asked last, how far round it: who rests there is to be woken
    pub fn geweckt(&mut self) -> Vec<(Vec3, f64)> {
        core::mem::take(&mut self.geweckt)
    }
}

/// a thing heavy enough to stop a vehicle, but not when the ground under it goes: neither basins nor masts and towers
fn weicht(a: landstrich::typen::Dingart, wurf: u16) -> bool {
    use landstrich::typen::Dingart as D;
    !matches!(a, D::Rundbecken | D::Belebung | D::Absetzbecken | D::Sandfang | D::Schwimmbecken | D::Planschbecken | D::Loeschteich | D::Steg | D::Bandbruecke)
        && ding_haelt(a).is_none()
        && super::ding_halb(a, wurf).is_some_and(|h| h[0].max(h[2]) < 6.6 && h[1] < 4.6)
}

/// what is left of a tree that stands and is not whole any more
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Baumrest {
    /// its leaves are scorched
    Braun,
    /// it has none, nor its thin twigs
    Kahl,
    /// a splintered trunk without a crown
    Stumpf,
}

/// such trees by their places (tenths of a metre), the ground at their feet
pub type Kahle = BTreeMap<(i32, i32), (super::Stamm, f32, Baumrest)>;

/// from this charge on splinters reach the trees (kg TNT); so many times as far as they fall
const SPLITTERT: f64 = 0.4;
const SPLITTER_WEIT: f64 = 5.0;
/// they are looked for square by square (m); so many of these a tick
const SPLITTERFELD: f64 = 12.0;
const SPLITTERFELDER: usize = 1;
/// what comes through or over a house
const SCHUTZ: f32 = 0.15;
/// (of the square of how far they fall over that of how far the tree stands) from here on it is brown, bare, a trunk
const WUNDEN: [(f32, Baumrest); 3] = [(0.42, Baumrest::Stumpf), (0.14, Baumrest::Kahl), (0.05, Baumrest::Braun)];

/// what splinters left of the tree at that place: none is as tough as the next one
pub fn wunde(w: f32, nr: (i32, i32)) -> Option<Baumrest> {
    let zaeh = 0.70 + 0.75 * crate::zerstoerung::wuerfel(nr.0 as u32, nr.1 as u32, 0xBA03);
    WUNDEN.iter().find(|s| w >= s.0 * zaeh).map(|s| s.1)
}

/// what a building that burnt out or came down left of a tree at (x, z) of its place
pub fn versengt(b: &Bestand, haus: usize, s: &crate::zerstoerung::Schaden, x: f32, z: f32) -> Option<Baumrest> {
    let h = &b.haeuser[haus];
    let weit = match s.klasse {
        // (fire reaches farther than what falls; some stand luckily)
        Klasse::Ausgebrannt => 4.0 + 5.0 * crate::zerstoerung::wuerfel(haus as u32, (x * 10.0) as i32 as u32, (z * 10.0) as i32 as u32),
        Klasse::Stumpf => 5.0,
        _ => return None,
    };
    // (beyond that the heat alone)
    let r = h.r + weit + HEISS;
    if (x - h.x).abs() >= r || (z - h.z).abs() >= r {
        return None;
    }
    let ab = b.teile(h).iter().map(|t| wand(t, x, z)).fold(f32::MIN, f32::max);
    if ab > -weit {
        Some(if s.klasse == Klasse::Stumpf { Baumrest::Stumpf } else { Baumrest::Kahl })
    } else {
        (s.klasse == Klasse::Ausgebrannt && ab > -weit - HEISS).then_some(Baumrest::Braun)
    }
}

/// so much farther than it takes the leaves a fire turns them brown (m)
const HEISS: f32 = 4.0;

/// is the ground gone there (35 cm and more)?
fn loch_an(a: &crate::zerstoerung::auflage::Auflage, x: f32, z: f32) -> bool {
    a.zelle(super::ab(x as f64 + 0.5), super::ab(z as f64 + 0.5)).hoch < -35
}

/// what stands in rubble (three hands deep) or in a hole, by the layer alone: fences' pieces and things as LandBoden::alle_platt has them; trees whose crowns
/// are gone, the ground at their feet.  Cars deep in it are buried
#[allow(clippy::type_complexity)]
pub fn im_schutt(land: Land, z: &crate::zerstoerung::Zerstoerung) -> (Vec<(u16, bool, u32, u32)>, Vec<(super::Stamm, f32)>) {
    let l = land.0;
    let a = &z.auflage;
    let (mut platt, mut kahl) = (Vec::new(), Vec::new());
    let steckt = |x: f32, z: f32, breit: f32, schutt: u8, hoch: i16| {
        [(0.0, 0.0), (breit, 0.0), (-breit, 0.0), (0.0, breit), (0.0, -breit)].iter().any(|d| {
            let c = a.zelle(super::ab((x + d.0) as f64 + 0.5), super::ab((z + d.1) as f64 + 0.5));
            c.schutt >= schutt && c.hoch > 0 || c.hoch < hoch
        })
    };
    let weg = |x: f32, z: f32, breit: f32| steckt(x, z, breit, 3, -15);
    let tafeln: Vec<(i32, i32)> = a.seit(0).into_iter().collect();
    if tafeln.is_empty() {
        return (platt, kahl);
    }
    for (n, o) in l.orte.iter().enumerate() {
        let k = o.kasten();
        if !tafeln.iter().any(|t| (t.0 * 64) as f32 - 4.0 < k[2] && (t.0 * 64 + 68) as f32 > k[0] && (t.1 * 64) as f32 - 4.0 < k[3] && (t.1 * 64 + 68) as f32 > k[1]) {
            continue;
        }
        for (m, z) in o.bestand.zaeune.iter().enumerate().filter(|z| zaun_haelt(z.1).is_some()) {
            for q in 0..z.punkte.len().saturating_sub(1) {
                let (p, r, zahl) = (z.punkte[q], z.punkte[q + 1], stuecke(z, q));
                for i in 0..zahl {
                    let an = |t: f32| { let t = (i as f32 + t) / zahl as f32; (o.x + p.0 + (r.0 - p.0) * t, o.z + p.1 + (r.1 - p.1) * t) };
                    if [0.2, 0.5, 0.8].iter().any(|t| { let q = an(*t); weg(q.0, q.1, 0.3) }) {
                        platt.push((n as u16, true, m as u32, stueck(q, i)));
                    }
                }
            }
        }
        for (m, d) in o.bestand.dinge.iter().enumerate().filter(|d| ding_haelt(d.1.art).is_some()) {
            if weg(o.x + d.x, o.z + d.z, 0.7) {
                platt.push((n as u16, false, m as u32, 0));
            }
        }
        for (m, _) in o.bestand.dinge.iter().enumerate().filter(|d| weicht(d.1.art, d.1.wurf) && loch_an(a, o.x + d.1.x, o.z + d.1.z)) {
            platt.push((n as u16, false, m as u32, 0));
        }
        for (m, d) in o.bestand.dinge.iter().enumerate().filter(|d| crate::autos::von_ding(o, d.1).is_some()) {
            if steckt(o.x + d.x, o.z + d.z, 1.1, 9, -35) {
                platt.push((n as u16, false, m as u32, 0));
            }
        }
        for t in o.bestand.baeume.iter().filter(|t| t.hoch > 3.0 && weg(o.x + t.x, o.z + t.z, 0.6)) {
            let (x, z) = (o.x + t.x, o.z + t.z);
            kahl.push((super::Stamm { x, z, r: super::dick(t.hoch), hoch: t.hoch, art: t.art }, fern(Some(land), x as f64, z as f64) as f32));
        }
    }
    for t in tafeln {
        // (only about what lies there: a wood's trees are worked out anew each time)
        let Some(f) = a.belegt(t) else { continue };
        let k = [0, 1, 2, 3].map(|n| (64 * if n & 1 == 0 { t.0 } else { t.1 } + if n < 2 { (f[n] - 2).max(0) } else { (f[n] + 3).min(64) }) as f32);
        for s in l.staemme(k).into_iter().filter(|s| s.hoch > 3.0 && weg(s.x, s.z, 0.6)) {
            kahl.push((s, fern(Some(land), s.x as f64, s.z as f64) as f32));
        }
    }
    (platt, kahl)
}

/// what the war did to a region before any game in it begins (zerstoerung/vorher.rs), with what lies in the rubble of it
#[derive(Clone, Debug, Default)]
pub struct Vorher {
    pub zerstoerung: crate::zerstoerung::Zerstoerung,
    platt: super::umgelegt::Umgelegt,
    entkront: Arc<super::Kahle>,
    versengt: (Vec<HausNr>, alloc::collections::BTreeSet<HausNr>, u32),
}

impl Vorher {
    pub fn neu(land: Land, korb: &Arc<super::Korb>, werk: &landstrich::Werk) -> Vorher {
        Vorher::aus(land, korb, crate::zerstoerung::Zerstoerung::vorher(land, werk))
    }

    /// (it was kept: Zerstoerung::ablegen)
    pub fn aus(land: Land, korb: &Arc<super::Korb>, z: crate::zerstoerung::Zerstoerung) -> Vorher {
        let mut b = LandBoden::neu(land, korb.clone());
        b.zerstoerung = z;
        b.nachholen(&mut Simulation::new());
        Vorher { zerstoerung: b.zerstoerung, platt: b.platt, entkront: b.entkront, versengt: b.versengt }
    }
}

impl LandBoden {
    /// a game begins in a region the war has been at
    pub fn mit_vorher(mut self, v: &Vorher) -> LandBoden {
        self.zerstoerung = v.zerstoerung.clone();
        (self.platt, self.entkront, self.versengt) = (v.platt.clone(), v.entkront.clone(), v.versengt.clone());
        self
    }

    /// damage that came without its blasts (a state somebody set, a test's bombardment): what stands in its rubble and its holes lies down
    pub fn nachholen(&mut self, sim: &mut Simulation) {
        let (platt, kahl) = im_schutt(self.land, &self.zerstoerung);
        for (o, zaun, n, stueck) in platt {
            let s = (if zaun { Sorte::Zaun } else { Sorte::Ding }, o, n, stueck);
            let d = (!zaun).then(|| ding_haelt(self.land.0.orte[o as usize].bestand.dinge[n as usize].art)).flatten();
            if self.platt.insert(s) && d.is_some_and(|d| d.0) {
                // (any way, long ago)
                let (si, co) = physics::math::sincos((n.wrapping_mul(0x9E37_79B9) >> 8) as f64 * 3.7e-7);
                let hin = self.fallrichtung(o, n, [si, co]);
                self.platt.faellt(s, hin, 9.0);
            }
        }
        let da = Arc::make_mut(&mut self.entkront);
        for (t, y) in kahl {
            da.insert(super::stelle(&t), (t, y, Baumrest::Stumpf));
        }
        self.sengen(sim, usize::MAX);
        // (the craters tell what burst there: Zerstoerung::krater)
        let r1 = crate::munster::krater_mass(1.0).0;
        for (ort, r) in self.zerstoerung.kraters.iter().filter(|k| k.belag != Belag::Bruecke).map(|k| (k.ort, k.r as f64 / r1)).collect::<Vec<_>>() {
            self.splittern(ort, r * r * r);
            self.druck(sim, ort, r);
        }
        self.weiter_splittern(usize::MAX);
        self.platt.liegen();
    }
}

/// a field to look at again, one with those it meets
fn offen(v: &mut Vec<((i32, i32), Feld)>, t: (i32, i32), f: Feld) {
    if f[0] >= f[2] || f[1] >= f[3] {
        return;
    }
    match v.iter_mut().find(|(q, a)| *q == t && a[0] <= f[2] && f[0] <= a[2] && a[1] <= f[3] && f[1] <= a[3]) {
        Some((_, a)) => *a = [a[0].min(f[0]), a[1].min(f[1]), a[2].max(f[2]), a[3].max(f[3])],
        None => v.push((t, f)),
    }
}

fn abstand(v: [f64; 3]) -> f64 {
    sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2])
}

fn belag_von(g: Grund) -> Belag {
    match g {
        Grund::Beton | Grund::Startbahn | Grund::Landeplatz | Grund::Vorfeld | Grund::Ladezone | Grund::Klaerbecken => Belag::Beton,
        Grund::Asphalt | Grund::Parkplatz | Grund::Pflaster | Grund::Hof | Grund::Platten | Grund::Verbund | Grund::Badplatten | Grund::Exerzierplatz => Belag::Decke,
        _ => Belag::Erde,
    }
}

/// a piece of a wall as it stands
fn mauer_formen(land: Land, o: (f32, f32), s: &mauern::Stueck, bits: Option<u128>, v: &mut Vec<(Shape, Iso)>) {
    let lang = s.lang().max(0.01);
    let boden = |t: f32| { let p = s.ort(t); let (x, z) = ((o.0 + p.0) as f64, (o.1 + p.1) as f64); Vec3::new(x, fern(Some(land), x, z), z) };
    let (dx, dz) = (((s.b.0 - s.a.0) / lang) as f64, ((s.b.1 - s.a.1) / lang) as f64);
    let quer = Vec3::new(-dz, 0.0, dx) * (0.5 * s.dick as f64);
    let reihe = (s.hoch / s.reihen as f32) as f64;
    for [i, e, j, f] in mauern::form(s, bits.unwrap_or(0)) {
        let auf = Vec3::new(0.0, f as f64 * reihe, 0.0);
        let (a, b) = (boden(i as f32 / mauern::SPALTEN as f32) + auf, boden(e as f32 / mauern::SPALTEN as f32) + auf);
        deck([a - quer, a + quer], [b - quer, b + quer], (f - j) as f64 * reihe + if j == 0 { 0.4 } else { 0.0 }, v);
    }
}
