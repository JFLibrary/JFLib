// panzer_ki -- (experiment) the tanks' own crews: they look for the other side in the town's streets, lay the gun and fire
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

use alloc::vec::Vec;

use physics::math::{atan2, clamp, sincos, sqrt};
use physics::{Filter, Simulation, Vec3};
use base::rng::Pcg32;

use crate::bauart::Gruppe;
use crate::beschuss::{beschuss, strahl, Anflug, Ausgang, Ziel};
use crate::gefecht::weite;
use crate::netz::Netz;
use crate::panzer::{im_rumpf, turm_iso, Auftrag, Panzer};
use crate::spiel::{gier_von_iso, DT};
use crate::umfeld::{Art as Hinderart, Hindernis};
use crate::welt::{EBENE_TUER, EBENE_WELT};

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
}

fn d2(a: [f64; 2], b: [f64; 2]) -> f64 {
    let (x, z) = (a[0] - b[0], a[1] - b[1]);
    sqrt(x * x + z * z)
}

impl Strassen {
    pub fn aus(n: &Netz) -> Strassen {
        let knoten = n.knoten.iter().map(|k| k.ort).collect();
        let mut kanten: Vec<Kante> = Vec::new();
        for s in &n.spuren {
            if kanten.iter().any(|k| (k.von, k.nach) == (s.nach, s.von) || (k.von, k.nach) == (s.von, s.nach)) {
                continue;
            }
            // (the lane lies `quer` right of the middle; right of [dx, dz] is [-dz, dx])
            let l = s.weg.laenge();
            let m = (l / 4.0) as usize + 1;
            let p: Vec<[f64; 2]> = (0..=m)
                .map(|k| {
                    let (q, d) = s.weg.bei(l * k as f64 / m as f64);
                    [q[0] + d[1] * s.quer, q[1] - d[0] * s.quer]
                })
                .collect();
            let lang = p.windows(2).map(|w| d2(w[0], w[1])).sum();
            kanten.push(Kante { von: s.von, nach: s.nach, p, lang });
        }
        Strassen { knoten, kanten }
    }

    /// the nearest place on the streets: the street, its point there, how far
    pub fn naechste(&self, q: [f64; 2]) -> Option<(usize, usize, f64)> {
        let mut best: Option<(usize, usize, f64)> = None;
        for (i, k) in self.kanten.iter().enumerate() {
            for (j, p) in k.p.iter().enumerate() {
                let d = d2(*p, q);
                if best.is_none_or(|b| d < b.2) {
                    best = Some((i, j, d));
                }
            }
        }
        best
    }

    /// the way along the streets from one place to another; `meiden`: streets it would rather not take
    pub fn weg(&self, von: [f64; 2], nach: [f64; 2], meiden: &[usize]) -> Vec<[f64; 2]> {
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
        // the shortest way between the junctions (they are few: the plain form of it)
        let n = self.knoten.len();
        let mut kosten = alloc::vec![f64::INFINITY; n];
        let mut durch: Vec<Option<usize>> = alloc::vec![None; n];
        let mut fertig = alloc::vec![false; n];
        let teil = |k: &Kante, a: usize, b: usize| -> f64 { k.p[a.min(b)..=a.max(b)].windows(2).map(|w| d2(w[0], w[1])).sum() };
        kosten[a.von] = teil(a, 0, ja);
        kosten[a.nach] = teil(a, ja, a.p.len() - 1);
        loop {
            let mut u = None;
            for i in 0..n {
                if !fertig[i] && kosten[i].is_finite() && u.is_none_or(|u: usize| kosten[i] < kosten[u]) {
                    u = Some(i);
                }
            }
            let Some(u) = u else { break };
            fertig[u] = true;
            for (i, k) in self.kanten.iter().enumerate() {
                let w = if k.von == u { k.nach } else if k.nach == u { k.von } else { continue };
                let c = kosten[u] + k.lang * if meiden.contains(&i) { 6.0 } else { 1.0 } + 8.0;
                if c < kosten[w] {
                    (kosten[w], durch[w]) = (c, Some(i));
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
}

/// what a crew can know in a tick
pub struct Lagebild<'a> {
    pub sim: &'a Simulation,
    pub ziele: &'a [Ziel],
    pub panzer: &'a [Panzer],
    pub hindernisse: &'a [Hindernis],
    pub strassen: &'a Strassen,
    pub uhr: u64,
}

/// how far a crew sees a tank, how near it goes to one it sees
const SICHT: f64 = 650.0;
const NAH: f64 = 170.0;
/// so long it looks before its first shot (s; and up to as much again)
const REAKTION: f64 = 1.9;
/// how far beside its place it aims at first (rad: 6.5 mils)
const FEHLER: f64 = 0.0065;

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
}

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
        sim.world().ray_cast(a, w * (1.0 / l), l - luft, &Filter::mask(EBENE_WELT | EBENE_TUER)).is_none()
    }

    /// whom it sees best: the one it already fights, else the nearest
    fn suchen(&self, b: &Lagebild, auge: Vec3, seite: u8) -> Option<usize> {
        let mut best: Option<(f64, usize)> = None;
        for (i, z) in b.ziele.iter().enumerate() {
            if z.wrack || z.bau.art.seite() == seite {
                continue;
            }
            let d = weite(z.lage.pos, auge);
            if d > SICHT || best.is_some_and(|x| d * if Some(i) == self.ziel { 0.6 } else { 1.0 } >= x.0) {
                continue;
            }
            if Ki::frei(b.sim, auge, z.turm_mitte(), 1.2) || Ki::frei(b.sim, auge, z.wanne_mitte() + Vec3::new(0.0, 0.3, 0.0), 1.8) {
                best = Some((d * if Some(i) == self.ziel { 0.6 } else { 1.0 }, i));
            }
        }
        best.map(|x| x.1)
    }

    /// the place to aim at: one the shell goes through and the town leaves free, the more it breaks there the better
    fn zielpunkt(&mut self, b: &Lagebild, p: &Panzer, z: &Ziel, m: Vec3) {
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
            if !Ki::frei(b.sim, m, o, 1.5) {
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
        let seite = p.bau.art.seite();
        let mut a = Auftrag::default();
        // ---- look (a fifth of a second between two looks, each crew in its own tick)
        if (b.uhr + 3 * self.nr as u64).is_multiple_of(12) {
            let neu = self.suchen(b, auge, seite);
            if neu != self.ziel {
                if neu.is_some() {
                    let mut w = self.wuerfel(b.uhr);
                    self.gesehen = -w.f64() * REAKTION;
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
                self.zielpunkt(b, p, z, muendung);
            }
            a = self.schiessen(b, p, z, &l, i);
        } else {
            self.weg_seit += DT;
            a.richten = match (self.blick, self.zuletzt) {
                (Some((d, _)), _) => Some([im_rumpf(&l, d)[0], 0.0]),
                // (it keeps the place in its sight for a while)
                (None, Some(q)) if self.weg_seit < 6.0 => Some([im_rumpf(&l, q - l.pos)[0], 0.01]),
                _ => Some([0.0, 0.02]),
            };
        }
        // ---- the way
        if p.faehrt() {
            self.fahren(b, p, &l, &mut a);
        } else {
            (a.bremse, self.klemmt) = (true, 0.0);
            self.tun = if self.ziel.is_some() { Tun::Kaempft } else { Tun::Steht };
        }
        a
    }

    /// the gun on the target: ahead of where it is, above it for the drop; the shot when it rests there
    fn schiessen(&mut self, b: &Lagebild, p: &Panzer, z: &Ziel, l: &physics::Iso, nr: usize) -> Auftrag {
        let (w, rechner) = (p.waffe(), p.bau.w.rechner);
        let zapfen = turm_iso(&p.bau, l, p.turm).transform_point(Vec3::new(0.0, p.bau.zapfen[0], p.bau.zapfen[1]));
        let punkt = z.iso(self.punkt.0).transform_point(self.punkt.1);
        let weit = (punkt - zapfen).length();
        let t = weit / w.v0;
        // (the longer it looks the better; a computer helps, a broken sight does not)
        let v = z.tempo.length();
        let ruhe = 1.0 / (1.0 + 0.45 * self.gesehen.max(0.0) + 0.35 * self.schuesse as f64);
        let um = weit * FEHLER * ruhe * if rechner { 0.45 } else { 1.0 } * if p.optik_ganz() { 1.0 } else { 3.0 } + 0.10 * v * ruhe;
        let quer = Vec3::new(punkt.z - zapfen.z, 0.0, -(punkt.x - zapfen.x)).normalize_or_zero();
        let ziel = punkt + z.tempo * t + Vec3::new(0.0, 0.5 * 9.81 * t * t + self.fehler[1] * um * 0.7, 0.0) + quer * (self.fehler[0] * um);
        let soll = im_rumpf(l, ziel - zapfen);
        let mut a = Auftrag { richten: Some(soll), ..Auftrag::default() };
        let dt = game::camera::wrap_angle(soll[0] - p.turm).abs();
        let dr = (soll[1] - p.rohr).abs();
        let genau = (0.35 / weit.max(5.0)).max(0.0015);
        let ruhig = if rechner { 12.0 } else { 1.2 };
        if dt < genau && dr < genau && self.gesehen > REAKTION && p.geladen() >= 1.0 && p.granaten() > 0 && p.kanone_ganz() && p.tempo(b.sim).abs() < ruhig {
            // (nothing of the town and nobody of its own in the way)
            let (m, r) = p.bohrung(b.sim);
            let frei = match strahl(b.sim, b.ziele, Some(p.nr), m, r, weit + 30.0) {
                None => true,
                Some(x) => x.panzer == Some(nr) || x.panzer.is_some_and(|k| b.ziele[k].bau.art.seite() != p.bau.art.seite()) || x.t > weit - 2.5 && x.panzer.is_none(),
            };
            if frei {
                a.feuer = true;
                self.schuesse += 1;
                let mut w = self.wuerfel(b.uhr);
                self.fehler = [w.f64() * 2.0 - 1.0, w.f64() * 2.0 - 1.0];
            }
        }
        a
    }

    /// where it goes, how it steers there
    fn fahren(&mut self, b: &Lagebild, p: &Panzer, l: &physics::Iso, a: &mut Auftrag) {
        let hier = [l.pos.x, l.pos.z];
        let v = p.tempo(b.sim);
        let seite = p.bau.art.seite();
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
        if let Some(i) = self.ziel {
            let z = &b.ziele[i];
            let d = weite(z.lage.pos, l.pos);
            let naeher = d > NAH * 1.6 || !self.durch && d > 45.0 && self.gesehen > 6.0;
            if !naeher || p.geladen() >= 1.0 && self.gesehen < 12.0 {
                let w = im_rumpf(l, z.lage.pos - l.pos)[0];
                a.bremse = v.abs() > 0.3;
                self.tun = Tun::Kaempft;
                // (turning it would only take its gun off the target while that is laid)
                if w.abs() > 0.35 && (p.geladen() < 0.6 || w.abs() > 1.4) {
                    a.bremse = false;
                    a.seite = -clamp(1.5 * w, -0.7, 0.7);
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
            let ziel = b.ziele.iter().filter(|z| !z.wrack && z.bau.art.seite() != seite).min_by(|x, y| weite(x.lage.pos, l.pos).total_cmp(&weite(y.lage.pos, l.pos)));
            match ziel {
                Some(z) => {
                    self.weg = b.strassen.weg(hier, [z.lage.pos.x, z.lage.pos.z], &self.meiden);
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
        let reise = (0.62 * p.bau.w.vor).min(9.5);
        let tempo = (reise / (1.0 + 2.6 * biegt)).max(2.4) * clamp(1.25 - 1.3 * w.abs(), 0.0, 1.0);
        let mut vor = if w.abs() > 0.95 { 0.0 } else { tempo / p.bau.w.vor };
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
        // ---- stuck on something
        if !halt && vor > 0.12 && v < 0.35 {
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
