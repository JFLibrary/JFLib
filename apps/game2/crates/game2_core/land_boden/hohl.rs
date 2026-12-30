// land_boden/hohl -- (the region) a building's bodies when somebody goes into it: its rooms (betreten.rs says which ones, and has their doors)
//
//   betreten_tick   a tick of it: who is near makes a building hollow, some seconds after the last one left it is a hull again; its doors
//   haus_formen     what stands of a building's sheets as boxes, the floor on the ground; in a hollow one stairs, furniture, panes, the steps before its doors
//   davor           what vehicles drive on before a building: the drives up to its gates, its loading ramp
//   haustuer        E at a door
//   decke           how high the room is somebody stands in
//
// Old and new bodies change in the same tick, when all of the new ones are there (schaden.rs, haus_tauschen): nobody falls through a floor.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use landstrich::aufbau::davor::{Keil, Keilart};
use landstrich::aufbau::{self, Fuell, Moebel, Rolle, Treppe};
use landstrich::typen::{merkmal, Trakt};
use physics::math::{atan2, sincos, sqrt};
use physics::{Filter, Iso, Quat, Shape, Simulation, Vec3};

use super::schaden::{Klotz, Kloetze, AUSBAU};
use super::{auf_karte, fest, Bedarf, LandBoden, Sorte};
use crate::betreten::{self, Betreten, Blatt, Hohl};
use crate::flugplatz::Land;
use crate::welt::{EBENE_TUER, EBENE_WELT};
use crate::zerstoerung::treffer::haeuser_um;
use crate::zerstoerung::werk::{bricht, Werk, RISS, WEG};
use crate::zerstoerung::HausNr;

/// what a box is made of beside the sheets (Klotz): the floor on the ground, unknown, stairs, furniture, what lies before it, its other parts
pub(super) const SOHLE: u16 = u16::MAX;
pub(super) const UNBEKANNT: u16 = u16::MAX - 1;
const TREPPE: u16 = u16::MAX - 2;
const MOEBEL: u16 = u16::MAX - 3;
const DAVOR: u16 = u16::MAX - 4;
const BEIWERK: u16 = u16::MAX - 5;

/// steeper stairs than this (rise by run) are steps of their own, not a slope: a figure's feet hold up to 40 degrees
const STEIL: f32 = 0.78;

fn v3(p: [f32; 3]) -> Vec3 {
    Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64)
}

/// a turn about the axis that points up: a box's z looks this way on the plan
fn dreh(hin: (f32, f32)) -> Quat {
    Quat::from_axis_angle(Vec3::Y, atan2(hin.0 as f64, hin.1 as f64))
}

/// boxes with the names of what they are
#[derive(Default)]
pub(super) struct Formen {
    pub v: Vec<(Shape, Iso)>,
    pub namen: Vec<Klotz>,
    /// which of its tiles are solid; is it hollow, is it whole
    pub fest: Vec<bool>,
    pub art: (bool, bool),
    /// the sheets left out, for nothing of them changed (empty: all are here)
    pub gleich: Vec<bool>,
}

impl Formen {
    /// does a body it had stay as it is
    pub fn bleibt(&self, k: &Klotz) -> bool {
        // (furniture falls with the floor under it)
        !self.gleich.is_empty() && k.0 != MOEBEL && self.gleich.get(k.0 as usize).is_none_or(|g| *g)
    }

    fn dazu(&mut self, art: u16, nr: usize, teil: u32, form: Shape, iso: Iso) {
        self.namen.push((art, [nr as u32, teil, 0, 0, 0, 0]));
        self.v.push((form, iso));
    }

    /// a body from its corners
    fn huelle(&mut self, art: u16, nr: usize, p: &[Vec3]) {
        if let Ok(s) = Shape::hull_from_points(p) {
            self.dazu(art, nr, 0, s, Iso::IDENTITY);
        }
    }
}

/// which of a building's tiles are solid.  In a hollow one (`hohl`) a pane is as solid as the wall round it, a gate without a leaf stays shut
fn feste(w: &Werk, hohl: bool) -> Vec<bool> {
    let mut v: Vec<bool> = w.a.fuell.iter().zip(&w.stand).map(|(f, s)| match f {
        Fuell::Leer => false,
        Fuell::Stoff => *s != WEG,
        _ => hohl && *s < RISS,
    }).collect();
    if hohl {
        // (doors are leaves: betreten.rs)
        for t in &w.a.tueren {
            let s = &w.a.tafeln[t.tafel as usize];
            for (i, j) in (t.j.0..t.j.1).flat_map(|j| (t.i.0..t.i.1).map(move |i| (i, j))) {
                let k = s.nr(i as usize, j as usize);
                v[k] &= w.a.fuell[k] == Fuell::Stoff;
            }
        }
    }
    v
}

/// is the floor under a place gone (what the picture asks for a piece of furniture: haeuser/moebel.rs)
fn faellt(w: &Werk, p: [f32; 3]) -> bool {
    w.a.tafeln.iter().filter(|t| t.rolle == Rolle::Decke && t.aussen()[1].abs() > 0.9).any(|t| {
        let d = [p[0] - t.o[0], p[1] - t.o[1], p[2] - t.o[2]];
        let an = |a: [f32; 3]| d[0] * a[0] + d[1] * a[1] + d[2] * a[2];
        let (x, y, lx, ly) = (an(t.u), an(t.v), w.a.linien_x(t), w.a.linien_y(t));
        let k = |l: &[f32], x: f32| l.partition_point(|v| *v <= x);
        let (i, j) = (k(lx, x), k(ly, y));
        d[1] > -0.35 && d[1] < 0.55 && (1..lx.len()).contains(&i) && (1..ly.len()).contains(&j) && w.stand[t.nr(i - 1, j - 1)] == WEG
    })
}

/// a building of tiles: what stands of each sheet as boxes, under each of its wings the floor on the ground.  `f` says which tiles are solid, which sheets are left
/// out (then the floor, the stairs are left out too); `moebel` (a hollow one): all somebody in it touches
fn haus_formen(w: &Werk, moebel: Option<&[Moebel]>, f: &mut Formen) {
    let alles = f.gleich.is_empty();
    // ---- the floor on the ground
    for (n, s) in w.a.sohlen.iter().enumerate().filter(|_| alles) {
        let Some(t) = w.trakte.get(s.trakt as usize) else { continue };
        let ort = |u: f32, v: f32| [t.x - t.hin.1 * u + t.hin.0 * v, t.z + t.hin.0 * u + t.hin.1 * v];
        let (mitte, hoch) = (0.5 * (w.tief + s.oben), 0.5 * (s.oben - w.tief) as f64);
        if hoch < 0.02 {
            continue;
        }
        if t.hat(merkmal::RUND) {
            let r = 0.5 * t.breit as f64;
            let p: Vec<Vec3> = (0..24).map(|i| { let (s, c) = sincos((i / 2) as f64 * core::f64::consts::TAU / 12.0); Vec3::new(r * c, if i % 2 == 0 { -hoch } else { hoch }, r * s) }).collect();
            if let Ok(q) = Shape::hull_from_points(&p) {
                f.dazu(SOHLE, n, 0, q, Iso::new(w.hinaus([t.x, mitte, t.z]), dreh(t.hin)));
            }
            continue;
        }
        let m = ort(0.5 * (s.von.0 + s.bis.0), 0.5 * (s.von.1 + s.bis.1));
        let halb = Vec3::new(0.5 * (s.bis.0 - s.von.0) as f64, hoch, 0.5 * (s.bis.1 - s.von.1) as f64);
        f.dazu(SOHLE, n, 0, Shape::cuboid(halb), Iso::new(w.hinaus([m[0], mitte, m[1]]), dreh(t.hin)));
    }
    // ---- what stands
    let (mut da, mut kaesten) = (Vec::new(), Vec::new());
    for n in (0..w.a.tafeln.len()).filter(|n| alles || !f.gleich[*n]) {
        aufbau::kaesten_von(&w.a, n, &|k| f.fest[k], &mut da, &mut kaesten);
    }
    for k in kaesten {
        let ([a, b, c], [d, e, g]) = (k.mitte.map(f32::to_bits), k.halb.map(f32::to_bits));
        f.namen.push((k.tafel, [a, b, c, d, e, g]));
        let (x, y) = (v3(k.u), v3(k.v));
        // (right-handed, whichever way the sheet's outside looks)
        let z = x.cross(y);
        f.v.push((Shape::cuboid(v3(k.halb)), Iso::new(w.hinaus(k.mitte), super::drehung([x, y, z]))));
    }
    let Some(moebel) = moebel else { return };
    let ganz = f.art.1;
    for (n, m) in moebel.iter().enumerate().filter(|m| ganz || !faellt(w, m.1.ort) && aufbau::moebel::haengt(&w.a, m.1, &|k| w.stand[k] != WEG)) {
        let iso = Iso::new(w.hinaus([m.ort[0], m.ort[1] + m.halb[1], m.ort[2]]), dreh(m.hin));
        f.dazu(MOEBEL, n, 0, Shape::cuboid(v3(m.halb)), iso);
    }
    if !alles {
        return;
    }
    for (n, t) in w.a.treppen.iter().enumerate() {
        treppe(w, n, t, f);
    }
    for (n, t) in aufbau::wangen(&w.a.treppen).enumerate() {
        let ecke = |e: [f32; 2], r: f32| w.hinaus([t.fuss[0] + t.hin.0 * e[0] - t.hin.1 * r, e[1], t.fuss[2] + t.hin.1 * e[0] + t.hin.0 * r]);
        let v: Vec<Vec3> = t.ecken.iter().flat_map(|e| [ecke(*e, -t.dick), ecke(*e, t.dick)]).collect();
        f.huelle(TREPPE, 1000 + n, &v);
    }
}

/// a flight of stairs as a slope, a landing as a slab
fn treppe(w: &Werk, n: usize, t: &Treppe, f: &mut Formen) {
    const DICK: f32 = 0.10;
    let (halb, lang) = (0.5 * t.breit, 0.5 * t.lang);
    let mitte = |s: f32, y: f32| [t.fuss[0] + t.hin.0 * s, t.fuss[1] + y, t.fuss[2] + t.hin.1 * s];
    if t.hoch.abs() < 0.01 {
        return f.dazu(TREPPE, n, 0, Shape::cuboid(v3([halb, DICK, lang])), Iso::new(w.hinaus(mitte(lang, -DICK)), dreh(t.hin)));
    }
    if t.hoch > STEIL * t.lang {
        // (low ones: a round foot rides on their edges as on a slope; on high ones the next but one is in its way)
        let zahl = (t.hoch / 0.13) as usize + 1;
        let (je, auf) = (t.lang / zahl as f32, t.hoch / zahl as f32);
        for i in 0..zahl {
            // (treads that overlap on the plan, open between them: whoever goes under them needs the room; half a step up from the floor, half a one at their head)
            let (s, y) = ((i as f32 + 0.5) * je, (i as f32 + 0.5) * auf);
            f.dazu(TREPPE, n, i as u32 + 1, Shape::cuboid(v3([halb, 0.03, 0.5 * je + 0.04])), Iso::new(w.hinaus(mitte(s, y - 0.03)), dreh(t.hin)));
        }
        return;
    }
    // (its top from the foot to the head)
    let l = landstrich::math::sqrt(t.lang * t.lang + t.hoch * t.hoch);
    let (co, si) = (t.lang / l, t.hoch / l);
    let (x, z) = (Vec3::new(t.hin.1 as f64, 0.0, -t.hin.0 as f64), Vec3::new((t.hin.0 * co) as f64, si as f64, (t.hin.1 * co) as f64));
    let y = z.cross(x);
    let m = w.hinaus(mitte(lang, 0.5 * t.hoch)) - y * DICK as f64;
    f.dazu(TREPPE, n, 0, Shape::cuboid(v3([halb, DICK, 0.5 * l])), Iso::new(m, super::drehung([x, y, z])));
}

/// something that lies before a building (its frame: the place's middle, the building's floor)
fn keil(k: &Keil, o: Vec3) -> Vec<Vec3> {
    let tief = k.fuss[0].min(k.fuss[1]).min(k.oben) - 0.5;
    let mut p = Vec::with_capacity(12);
    for (q, fuss) in [(-1.0f32, k.fuss[0]), (1.0, k.fuss[1])] {
        for (weit, y) in [(0.0, k.oben), (k.flach, k.oben), (k.lang, fuss), (0.0, tief), (k.lang, tief.min(fuss - 0.2))] {
            let e = k.ecke(weit, q);
            p.push(o + Vec3::new(e.0 as f64, y as f64, e.1 as f64));
        }
    }
    p
}

/// where a building's frame has its zero
fn null(land: Land, nr: HausNr) -> Vec3 {
    let o = &land.0.orte[nr.0 as usize];
    Vec3::new(o.x as f64, crate::zerstoerung::werk::hausgrund(land, nr)[1], o.z as f64)
}

/// what vehicles drive on before a building
pub(super) fn davor(land: Land, nr: HausNr, f: &mut Formen) {
    let o = &land.0.orte[nr.0 as usize];
    for (n, k) in aufbau::davor::fahrbahnen(&o.bestand, nr.1 as usize, &|x, z| fest(land, (o.x + x) as f64, (o.z + z) as f64) as f32).iter().enumerate() {
        f.huelle(DAVOR, n, &keil(k, null(land, nr)));
    }
}

/// the ground a parked car stands on: fest(), and over it the drives up to the gates near it (no loading ramp: a lorry stands before that)
pub(super) fn standflaeche(land: Land, x: f64, z: f64, r: f64) -> impl Fn(f64, f64) -> f64 {
    let keile: Vec<(Vec3, Keil)> = haeuser_um(land, x, z, r as f32 + 6.0).into_iter().flat_map(|(_, nr)| {
        let o = &land.0.orte[nr.0 as usize];
        let v = aufbau::davor::fahrbahnen(&o.bestand, nr.1 as usize, &|x, z| fest(land, (o.x + x) as f64, (o.z + z) as f64) as f32);
        v.into_iter().filter(|k| k.art == Keilart::Auffahrt).map(move |k| (null(land, nr), k))
    }).collect();
    move |x, z| keile.iter().filter_map(|(o, k)| k.hoch(((x - o.x) as f32, (z - o.z) as f32), 0.12).map(|y| o.y + y as f64)).fold(fest(land, x, z), f64::max)
}

/// the steps before its doors
fn stufen(land: Land, w: &Werk, f: &mut Formen) {
    let o = &land.0.orte[w.nr.0 as usize];
    for (n, k) in aufbau::davor::stufen(&o.bestand, w.nr.1 as usize, &w.a, &|x, z| fest(land, (o.x + x) as f64, (o.z + z) as f64) as f32).iter().enumerate() {
        f.huelle(DAVOR, 1000 + n, &keil(k, w.null));
    }
}

/// a building's plan: how far outside of its walls a place is (less than 0: in it)
fn abstand(teile: &[Trakt], x: f32, z: f32) -> f32 {
    teile.iter().map(|t| {
        // (beside a corner as far as it is, not only along one side)
        let (u, v) = t.innen(x, z);
        if t.hat(merkmal::RUND) {
            return landstrich::math::sqrt(u * u + v * v) - 0.5 * t.breit;
        }
        let (a, b) = (u.abs() - 0.5 * t.breit, v.abs() - 0.5 * t.tief);
        if a > 0.0 && b > 0.0 { landstrich::math::sqrt(a * a + b * b) } else { a.max(b) }
    }).fold(f32::MAX, f32::min)
}

impl LandBoden {
    /// all bodies a building has now, as shapes; None: it is a hull (land_boden::formen).  `alt`: those it has; of a sheet whose tiles stand as they did when they were
    /// made nothing changes (Formen::gleich), most of them, whatever hits it
    pub(super) fn haus_als(&self, nr: HausNr, alt: Option<&Kloetze>) -> Option<Formen> {
        let hohl = self.betreten.ist(nr);
        let ganz = self.zerstoerung.steht_ganz(nr);
        if !hohl && ganz || !bricht(self.land, nr) {
            return None;
        }
        let mut f = Formen { art: (hohl, ganz), ..Formen::default() };
        let moebel = self.betreten.hohl.get(&nr).map(|h| &h.moebel[..]);
        self.zerstoerung.mit_werk(self.land, nr, |w| {
            f.fest = feste(w, hohl);
            if let Some(k) = alt.filter(|k| k.art == f.art && k.fest.len() == f.fest.len()) {
                f.gleich = w.a.tafeln.iter().map(|t| { let r = t.erste as usize..t.erste as usize + t.nu() * t.nv(); k.fest[r.clone()] == f.fest[r] }).collect();
            }
            haus_formen(w, moebel, &mut f);
            if hohl && f.gleich.is_empty() {
                stufen(self.land, w, &mut f);
            }
        });
        if !f.gleich.is_empty() {
            return Some(f);
        }
        davor(self.land, nr, &mut f);
        // (scaffolds, buttresses, columns, a gate's arch stand as long as nothing is broken)
        if ganz {
            let mut v = Vec::new();
            super::beiwerk(self.land, nr, &mut v);
            for (n, (s, iso)) in v.into_iter().enumerate() {
                f.dazu(BEIWERK, n, 0, s, iso);
            }
        }
        Some(f)
    }

    /// how far a place is outside of a building's walls
    fn weit_weg(&self, nr: HausNr, p: Vec3) -> f64 {
        let o = &self.land.0.orte[nr.0 as usize];
        let h = &o.bestand.haeuser[nr.1 as usize];
        abstand(o.bestand.teile(h), (p.x - o.x as f64) as f32, (p.z - o.z as f64) as f32) as f64
    }

    /// who is near makes buildings hollow; the empty ones become hulls again.  Before the tiles: one that comes with a guest in it has its rooms at once
    pub(super) fn betreten_tick(&mut self, sim: &mut Simulation, bedarf: &[Bedarf]) {
        let t = self.uhr;
        let gaeste = core::mem::take(&mut self.betreten.gaeste);
        if t % betreten::FRAGT == 0 || self.betreten.eilt {
            self.betreten.eilt = false;
            // ---- who comes to which one, how near he is
            let mut nah: Vec<(f64, HausNr, bool)> = Vec::new();
            for g in gaeste.iter().filter(|g| !auf_karte(g.ort.x, g.ort.z)) {
                let tempo = sqrt(g.v.x * g.v.x + g.v.z * g.v.z);
                let r = if g.zu_fuss { betreten::NAH } else { g.halb[1] + 1.0 + betreten::VORAUS * tempo };
                for (_, nr) in haeuser_um(self.land, g.ort.x, g.ort.z, r as f32) {
                    let d = self.weit_weg(nr, g.ort);
                    let kommt = if g.zu_fuss {
                        d < betreten::NAH
                    } else {
                        // (one it stands in; along its way, its middle's and its nose's: a long one that creeps is at the gate long before its middle, only one with a gate it goes to,
                        // not all it passes.  Not one it runs down: furniture, stairs would hold it)
                        self.zerstoerung.steht_ganz(nr) && (d < 0.0 || (0.2..betreten::SCHNELL).contains(&tempo) && betreten::hat_tor(self.land, nr) && (0..=3).any(|k| [0.0, g.halb[1] / tempo].iter().any(|n| self.weit_weg(nr, g.ort + g.v * (betreten::VORAUS * k as f64 / 3.0 + n)) < g.halb[0] + 0.4)))
                    };
                    if kommt {
                        nah.push((d, nr, g.zu_fuss));
                    }
                }
            }
            nah.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            for (_, nr, fuss) in &nah {
                self.betreten.hier(*nr, t);
                if let Some(h) = self.betreten.hohl.get_mut(nr).filter(|_| *fuss) {
                    h.fuss = t + betreten::BLEIBT;
                }
            }
            // ---- one more a time (to take it apart takes a millisecond), those somebody is in at once
            let mut neu = 0;
            for (d, nr, fuss) in nah {
                if self.betreten.ist(nr) || self.betreten.voll(nr) || !self.betreten.platz() || neu > 0 && d > betreten::GLEICH {
                    continue;
                }
                neu += usize::from(self.aushoehlen(sim, nr, d < betreten::GLEICH));
                if let Some(h) = self.betreten.hohl.get_mut(&nr).filter(|_| fuss) {
                    h.fuss = t + betreten::BLEIBT;
                }
            }
            // ---- whatever else rests or drives in one keeps it hollow
            for nr in self.betreten.alle() {
                if bedarf.iter().any(|b| b.eng > 0.0 && self.weit_weg(nr, b.ort) < 1.0) {
                    self.betreten.hier(nr, t);
                }
            }
            if let Some(nr) = self.betreten.verlassen(t) {
                self.fuellen(sim, nr);
            }
            // ---- a vehicle broke one: boxes without what stands in it, or its furniture, its stairs held the vehicle
            for nr in self.betreten.hohl.iter().filter(|h| h.1.fuss < t).map(|h| *h.0).filter(|nr| !self.zerstoerung.steht_ganz(*nr)).collect::<Vec<_>>() {
                self.fuellen(sim, nr);
            }
            // ---- a pane, a door broke: its bodies follow
            for (nr, lauf) in self.betreten.hohl.iter().filter(|h| h.1.fertig).map(|h| (*h.0, h.1.lauf)) {
                if self.zerstoerung.haus(nr).map_or(0, |s| s.lauf) != lauf {
                    self.haeuser_neu.entry(nr).or_insert(self.zerstoerung.takt() + 1);
                }
            }
            self.tore_auf(&gaeste);
        }
        self.tueren_tick(sim, &gaeste);
    }

    /// a building gets its rooms; false: it has none
    fn aushoehlen(&mut self, sim: &mut Simulation, nr: HausNr, sofort: bool) -> bool {
        if !betreten::kann(self.land, nr) {
            self.betreten.merke_voll(nr);
            return false;
        }
        let w = self.zerstoerung.werk_als(self.land, nr, true);
        let blaetter = Blatt::alle(w);
        let (mut leer, mut moebel) = (w.a.raeume.is_empty(), w.a.moebel.clone());
        if leer {
            // (it was in work already, without them)
            let a = aufbau::aufbau(&self.land.0.orte[nr.0 as usize].bestand, nr.1 as usize);
            (leer, moebel) = (a.raeume.is_empty() && a.tueren.is_empty(), a.moebel);
        }
        if leer {
            self.betreten.merke_voll(nr);
            return true;
        }
        self.betreten.hohl.insert(nr, Hohl { bis: self.uhr + betreten::BLEIBT, fuss: 0, blaetter, moebel, fertig: false, lauf: 0 });
        self.zerstoerung.hohl.insert(nr);
        if self.gemeinsam.contains_key(&(Sorte::Haus, nr.0, nr.1, 0)) {
            self.haus_tauschen(sim, nr, if sofort { usize::MAX } else { AUSBAU });
        }
        true
    }

    /// ... and is a hull again, if nothing lies in it
    fn fuellen(&mut self, sim: &mut Simulation, nr: HausNr) {
        let s = (Sorte::Haus, nr.0, nr.1, 0);
        let hat = self.gemeinsam.contains_key(&s);
        if hat && self.zerstoerung.steht_ganz(nr) && self.liegt_etwas_in(sim, nr) {
            return self.betreten.hier(nr, self.uhr);
        }
        self.betreten_vergessen(nr);
        if !hat {
            return;
        }
        if !self.zerstoerung.steht_ganz(nr) {
            self.haeuser_neu.insert(nr, self.zerstoerung.takt() + 1);
            return;
        }
        // (nobody is there: the old ones go a few a tick)
        let neu = self.koerper(sim, s);
        self.kloetze.remove(&nr);
        self.haeuser_neu.remove(&nr);
        self.zerstoerung.hat_koerper(true, nr, true);
        if let Some(g) = self.gemeinsam.get_mut(&s) {
            let alt = core::mem::replace(&mut g.0, neu);
            self.fort.extend(alt);
        }
    }

    /// its doors go with it
    pub(super) fn betreten_vergessen(&mut self, nr: HausNr) {
        if let Some(h) = self.betreten.hohl.remove(&nr) {
            self.fort.extend(h.blaetter.iter().filter_map(|b| b.koerper));
        }
        self.zerstoerung.hohl.remove(&nr);
        self.zerstoerung.offen_tueren.retain(|q| q.0 != nr);
    }

    /// is something in a building that moves or could
    fn liegt_etwas_in(&self, sim: &Simulation, nr: HausNr) -> bool {
        let o = &self.land.0.orte[nr.0 as usize];
        let y = null(self.land, nr).y;
        let mut v = Vec::new();
        o.bestand.teile(&o.bestand.haeuser[nr.1 as usize]).iter().any(|t| {
            let hoch = 0.5 * (t.traufe() + 0.5) as f64;
            let iso = Iso::new(Vec3::new((o.x + t.x) as f64, y + hoch, (o.z + t.z) as f64), dreh(t.hin));
            v.clear();
            sim.world().overlap(&Shape::cuboid(Vec3::new(0.5 * t.breit as f64, hoch, 0.5 * t.tief as f64)), &iso, &Filter::mask(!(EBENE_WELT | EBENE_TUER | crate::welt::EBENE_BRUEST)), &mut v);
            !v.is_empty()
        })
    }

    /// the leaves of a building whose rooms are there: shut ones are bodies, broken ones are not
    pub(super) fn tueren_fest(&mut self, sim: &mut Simulation, nr: HausNr) {
        let Some(mut h) = self.betreten.hohl.remove(&nr) else { return };
        h.fertig = true;
        h.lauf = self.zerstoerung.haus(nr).map_or(0, |s| s.lauf);
        self.zerstoerung.mit_werk(self.land, nr, |w| {
            for b in &mut h.blaetter {
                b.kaputt = b.kacheln.iter().any(|n| w.stand[*n as usize] >= RISS);
            }
        });
        for b in &mut h.blaetter {
            b.stellen(sim);
        }
        self.betreten.hohl.insert(nr, h);
    }

    /// a gate goes up for a vehicle that comes to it at walking pace; faster it goes through its leaves
    fn tore_auf(&mut self, gaeste: &[betreten::Gast]) {
        let Betreten { hohl, laute, .. } = &mut self.betreten;
        for h in hohl.values_mut().filter(|h| h.fertig) {
            for g in gaeste.iter().filter(|g| !g.zu_fuss) {
                let auf: Vec<u16> = h.blaetter.iter().filter(|b| b.tor && !b.offen && b.kommt(g)).map(|b| b.gruppe).collect();
                h.blaetter.iter_mut().filter(|b| auf.contains(&b.gruppe)).for_each(|b| b.offen = true);
                laute.extend(auf.first().and_then(|n| h.blaetter.iter().find(|b| b.gruppe == *n)).map(Blatt::laut));
            }
        }
    }

    /// leaves swing; nobody is shut in one
    fn tueren_tick(&mut self, sim: &mut Simulation, gaeste: &[betreten::Gast]) {
        let (betreten, offen) = (&mut self.betreten, &mut self.zerstoerung.offen_tueren);
        for (nr, h) in betreten.hohl.iter_mut().filter(|h| h.1.fertig) {
            for k in 0..h.blaetter.len() {
                if h.blaetter[k].ruht() {
                    continue;
                }
                let vorher = h.blaetter[k].winkel;
                h.blaetter[k].schwingen();
                // (about to shut: whoever stands in it keeps the whole door open)
                if h.blaetter[k].winkel <= 0.0 && vorher > 0.0 && h.blaetter[k].steht_jemand(sim, gaeste) {
                    let g = h.blaetter[k].gruppe;
                    h.blaetter.iter_mut().filter(|b| b.gruppe == g).for_each(|b| b.offen = true);
                    h.blaetter[k].winkel = vorher;
                }
                let b = &mut h.blaetter[k];
                b.stellen(sim);
                if vorher <= 0.0 && b.winkel > 0.0 {
                    offen.extend(b.kacheln.iter().map(|n| (*nr, *n)));
                } else if b.winkel <= 0.0 {
                    b.kacheln.iter().for_each(|n| { offen.remove(&(*nr, *n)); });
                }
            }
        }
    }

    /// the door before somebody's eyes: what E does there, where it is; `benutzen`: he does it
    pub fn haustuer(&mut self, sim: &Simulation, kopf: Vec3, blick: Vec3, benutzen: bool) -> Option<(&'static str, Vec3)> {
        let mut alle: Vec<(f64, HausNr, usize)> = self.betreten.hohl.iter().filter(|h| h.1.fertig).flat_map(|(nr, h)| h.blaetter.iter().enumerate().filter_map(move |(k, b)| b.im_blick(kopf, blick).map(|w| (w.0, *nr, k)))).collect();
        alle.sort_by(|a, b| a.0.total_cmp(&b.0).then((a.1, a.2).cmp(&(b.1, b.2))));
        // (not through a wall)
        let (_, nr, k) = alle.into_iter().find(|(_, nr, k)| {
            let b = &self.betreten.hohl[nr].blaetter[*k];
            let Some((_, ziel)) = b.im_blick(kopf, blick) else { return false };
            let d = ziel - kopf;
            let l = d.length();
            l < 0.2 || sim.world().ray_cast(kopf, d * (1.0 / l), l - 0.12, &Filter::mask(EBENE_WELT | EBENE_TUER)).is_none_or(|t| Some(t.0) == b.koerper)
        })?;
        let h = self.betreten.hohl.get_mut(&nr)?;
        let (gruppe, offen, tor, ort) = (h.blaetter[k].gruppe, h.blaetter[k].offen, h.blaetter[k].tor, h.blaetter[k].lage.pos);
        if benutzen {
            // (where the walls of two wings lie in each other, each has its door there)
            let mit: Vec<u16> = h.blaetter.iter().filter(|b| b.gruppe == gruppe || (b.lage.pos - ort).length() < 0.6).map(|b| b.gruppe).collect();
            for b in h.blaetter.iter_mut().filter(|b| mit.contains(&b.gruppe)) {
                b.offen = !offen;
            }
            self.betreten.laute.push(h.blaetter[k].laut());
        }
        // (the middle of the whole opening)
        let v: Vec<Vec3> = h.blaetter.iter().filter(|b| b.gruppe == gruppe).map(|b| b.lage.pos).collect();
        let m = v.iter().fold(Vec3::ZERO, |a, b| a + *b) * (1.0 / v.len() as f64);
        let text = match (tor, offen) { (false, false) => "Tür öffnen", (false, true) => "Tür schließen", (true, false) => "Tor öffnen", (true, true) => "Tor schließen" };
        Some((text, Vec3::new(m.x, (kopf.y - 0.3).clamp(m.y - 1.0, m.y + 1.0), m.z)))
    }

    /// (on foot) how high the room is over somebody's feet in a building he went into; None: he is in none
    pub fn decke(&self, sim: &Simulation, fuss: Vec3) -> Option<f64> {
        self.betreten.hohl.iter().find(|h| h.1.fertig && self.weit_weg(*h.0, fuss) < -0.1)?;
        let von = fuss + Vec3::new(0.0, 0.9, 0.0);
        sim.world().ray_cast(von, Vec3::Y, 12.0, &Filter::mask(EBENE_WELT)).map(|(_, h)| 0.9 + h.t)
    }

    /// (checks) what of a building's bodies is about a place: which of them, where
    pub fn kloetze_bei(&self, sim: &Simulation, nr: HausNr, p: Vec3, r: f64) -> Vec<String> {
        self.kloetze_an(sim, nr, &Shape::sphere(r), &Iso::at(p), None)
    }

    /// (checks) ... in a shape, but `ohne`
    pub fn kloetze_an(&self, sim: &Simulation, nr: HausNr, form: &Shape, lage: &Iso, ohne: Option<physics::BodyId>) -> Vec<String> {
        let mut v = Vec::new();
        sim.world().overlap(form, lage, &Filter::mask(u32::MAX), &mut v);
        v.retain(|id| Some(*id) != ohne);
        v.iter().map(|id| {
            let art = self.klotz(nr, id);
            sim.world().body(*id).map_or(art.clone(), |b| format!("{art} bei {:.2?} {:?}", b.iso.inverse_transform_point(lage.pos).to_array(), match &b.shape { Shape::Box { half } => half.to_array().map(|v| (100.0 * v) as i32), _ => [0; 3] }))
        }).collect()
    }

    /// (checks) what a body is, of that building or of what else is there
    pub fn klotz(&self, nr: HausNr, id: &physics::BodyId) -> String {
        let hier = self.gemeinsam.get(&(Sorte::Haus, nr.0, nr.1, 0));
        let i = hier.and_then(|g| g.0.iter().position(|k| k == id));
        let name = i.and_then(|i| self.kloetze.get(&nr).and_then(|k| k.namen.get(i)));
        match name {
            Some((SOHLE, n)) => format!("Sohle {}", n[0]),
            Some((TREPPE, n)) => format!("Treppe {}/{}", n[0], n[1]),
            Some((MOEBEL, n)) => format!("Möbel {}", n[0]),
            Some((DAVOR, n)) => format!("davor {}", n[0]),
            Some((BEIWERK, n)) => format!("Beiwerk {}", n[0]),
            Some((t, _)) => self.zerstoerung.mit_werk(self.land, nr, |w| w.a.tafeln.get(*t as usize).map_or(format!("unbekannt"), |s| format!("Tafel {t} {:?} Trakt {} Geschoss {}", s.rolle, s.trakt, s.geschoss))),
            None if self.betreten.hohl.get(&nr).is_some_and(|h| h.blaetter.iter().any(|b| b.koerper == Some(*id))) => String::from("Türblatt"),
            None if i.is_some() => String::from("Hülle"),
            None => self.gemeinsam.iter().find(|g| g.1.0.contains(id)).map_or_else(|| String::from("fremd"), |g| match g.0 {
                (Sorte::Zaun, o, n, _) => format!("{:?}", self.land.0.orte[*o as usize].bestand.zaeune[*n as usize].art),
                (Sorte::Ding, o, n, _) => format!("{:?}", self.land.0.orte[*o as usize].bestand.dinge[*n as usize].art),
                s => format!("{s:?}"),
            }),
        }
    }

    /// (picture) the hollow buildings, their doors that are not shut: which (Aufbau::tueren), how far (rad)
    pub fn betretene(&self) -> Vec<(HausNr, Vec<(u16, f32)>)> {
        self.betreten.hohl.iter().filter(|h| h.1.fertig).map(|(n, h)| (*n, h.blaetter.iter().filter(|b| b.winkel > 0.0).map(|b| (b.nr, b.winkel)).collect())).collect()
    }
}
