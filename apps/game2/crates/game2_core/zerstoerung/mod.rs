// zerstoerung -- (the region) what fire, shells, bombs and tanks did to its buildings, walls, streets
//
//   Zerstoerung   every damaged building's tiles (landstrich::aufbau), what waits to be worked out, the one layer of rubble and craters over the ground
//   Schaden       one building's;  Reste: how high what is left of them is, for rays and what flies
//   treffer       bursts, shells, their way through a building;  rammen: vehicles
//   tragwerk      what still stands, what falls;  feuer: what burns out
//   schutt        pieces in the air, rubble, craters;  auflage: the layer they lie in
//   mauern        garden, quarry and town walls
//   werk          a building in work
//   raffer        weeks of fire at once, before a game begins
//   ablage        kept as bytes and back
//
// Everything follows from the game's state: how much a tick may do is counted in tiles, places and boxes, never timed.  A building nobody touched is not in
// here; one with broken panes alone keeps the places of the hits (Treffer), not its tiles.  Whoever draws or stands on it asks what changed since (seit).

pub mod ablage;
pub mod auflage;
pub mod feuer;
pub mod mauern;
pub mod raffer;
pub mod rammen;
pub mod schutt;
pub mod tragwerk;
pub mod treffer;
pub mod vorher;
pub mod werk;

use alloc::collections::{BTreeMap, BTreeSet, VecDeque};
use alloc::sync::Arc;
use alloc::vec::Vec;

pub use landstrich::aufbau::Stand;

use crate::flugplatz::Land;
use auflage::Auflage;
pub use schutt::{Belag, Fallstueck, Krater, Staub};
use tragwerk::{Gruendung, Rechnung};
use treffer::Sprengung;
pub use treffer::{Flugende, Schuss, KANONE};
use werk::Werk;

/// which building: its place in Landstrich::orte, its number there
pub type HausNr = (u16, u32);

/// a hit that broke panes alone: 4 cm steps from the building's middle (Haus::x, z), its floor; by what (treffer::VON_SPRENGUNG, VON_KUGEL), how hard: the
/// cube root of its charge (kg) in sixteenths
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Treffer {
    pub ort: [i16; 3],
    pub art: u8,
    pub mass: u8,
}

/// a fire: when it began (tick), how far down from the roof it came (0 .. 1; 1: it is out and glows)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brand {
    pub seit: u64,
    pub weit: f32,
}

/// what is left of a building, seen from afar and from above
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
#[repr(u8)]
pub enum Klasse {
    #[default]
    Heil,
    Loecher,
    DachWeg,
    Ausgebrannt,
    Stumpf,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Schaden {
    /// Zerstoerung::lauf when it changed last
    pub lauf: u32,
    /// two bits a tile (landstrich::aufbau::lies); empty: its panes alone
    pub stand: Arc<[u8]>,
    /// far bursts that are not in `stand` yet (treffer::scheiben)
    pub fern: Vec<Treffer>,
    pub brand: Option<Brand>,
    pub klasse: Klasse,
    /// how high over its floor its highest standing part is, by quarters of its box (front right, front left, back right, back left)
    pub hoch: [f32; 4],
}

/// what stands of the buildings that lost their roofs (Schaden::hoch); which of the damaged ones have bodies: a ray meets those, not their heights
#[derive(Clone, Debug, Default)]
pub struct Reste {
    hoch: BTreeMap<HausNr, [f32; 4]>,
    fest: BTreeSet<HausNr>,
}

impl Reste {
    pub fn dach(&self, l: Land, x: f32, z: f32) -> f32 {
        let h = l.0.dach(x, z);
        if h <= 0.0 || self.hoch.is_empty() {
            return h;
        }
        let Some((nr, s)) = treffer::haus_an(l, x as f64, z as f64, 0.0).and_then(|nr| self.hoch.get(&nr).map(|s| (nr, s))) else { return h };
        let o = &l.0.orte[nr.0 as usize];
        let b = &o.bestand.haeuser[nr.1 as usize];
        let vorn = o.bestand.teile(b).first().map_or((0.0, 1.0), |t| t.hin);
        h.min(s[werk::viertel(vorn, x - o.x - b.x, z - o.z - b.z)])
    }

    /// ... for a ray: a damaged building whose tiles are bodies is not there by its height
    pub fn im_weg(&self, l: Land, x: f32, z: f32) -> f32 {
        if !self.fest.is_empty() && l.0.dach(x, z) > 0.0 && treffer::haus_an(l, x as f64, z as f64, 0.0).is_some_and(|nr| self.fest.contains(&nr)) {
            return 0.0;
        }
        self.dach(l, x, z)
    }
}

/// buildings in work at hand; the one that was not wanted for longest goes, large ones later (a church takes milliseconds to be made anew), none that was wanted
/// within the last so many ticks: two small ones beside a tank would drive each other out in every tick
const ARBEIT: usize = 48;
const GERADE: u64 = 90;
/// what a tick may do all told, in tiles whose forces are asked (a tenth of a microsecond each): what hits and hulls did since the last one is taken off it,
/// down to so much; half of the rest for bursts at more buildings, then fires, then forces.  Places where rubble slides, tiles packed
const LAST: usize = 10_000;
const WENIGSTENS: usize = 3_000;
const FELDER: usize = 1_600;
const PACKEN: usize = 14_000;
/// a building's forces are asked again no sooner (ticks)
const RUHE: u64 = 6;

/// what the last tick did (for tests and measurements)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Verlauf {
    pub aufbauten: usize,
    pub kacheln: usize,
    pub gelandet: usize,
    pub felder: usize,
    pub gepackt: usize,
    /// all of it, as LAST counts
    pub last: usize,
}

/// what is being worked out about a building
#[derive(Clone, Debug)]
enum Arbeit {
    Gruenden(HausNr, Gruendung),
    Kraft(HausNr, Rechnung),
}

#[derive(Clone, Debug, Default)]
pub struct Zerstoerung {
    haeuser: BTreeMap<HausNr, Schaden>,
    reste: Arc<Reste>,
    /// a piece of a wall (place, wall, its number: land_boden::stueck): two bits for each of its tiles
    mauern: BTreeMap<(u16, u32, u32), u128>,
    mauern_lauf: u32,
    pub auflage: Auflage,
    /// pieces in the air, those a picture shows; the others
    pub stuecke: Vec<Fallstueck>,
    stille: Vec<Fallstueck>,
    /// what came down lately, the craters
    pub staub: Vec<Staub>,
    pub kraters: Vec<Krater>,
    /// solid m³ that came down so far
    pub gefallen: f64,
    pub verlauf: Verlauf,
    lauf: u32,
    takt: u64,
    nr: u32,
    staub_nr: u32,
    /// rubble that did not fill a centimetre yet (cm m²)
    rest: f64,
    arbeit: BTreeMap<HausNr, Werk>,
    offen: VecDeque<Sprengung>,
    voll: VecDeque<HausNr>,
    /// whose forces are to be asked, from which tick on
    schlange: BTreeMap<HausNr, u64>,
    rechnung: Option<Arbeit>,
    rutscht: BTreeSet<(i32, i32)>,
    brennt: BTreeMap<HausNr, feuer::Feuer>,
    faellig: BTreeSet<(u64, HausNr)>,
    herde: BTreeMap<u32, u8>,
    kugeln: BTreeMap<(HausNr, u32), u8>,
    /// whose bodies are wanted in this very tick: a hull is in them (land_boden/schaden.rs)
    pub(crate) sofort: BTreeSet<HausNr>,
    /// all of them as the picture takes them (`bild`), up to which `lauf`
    fuers_bild: (u32, Arc<BTreeMap<HausNr, Arc<Schaden>>>),
    /// the buildings whose `lauf` went up since (each place that does that says so here: to look through all of them every tick costs more than the damage)
    frisch: Vec<HausNr>,
    /// the layer and the craters as the picture takes them (`boden_bild`)
    schicht: Arc<Auflage>,
    loecher: Arc<Vec<Krater>>,
    /// (m along it in dozens) what bridges have taken so far (kg)
    pub(crate) bruecken: BTreeMap<(u32, u32), f32>,
    /// buildings whose tiles changed since land_boden/schaden.rs asked (a pane more or less is no other body)
    geformt: BTreeSet<HausNr>,
    /// work done since the last tick (LAST)
    schuld: usize,
    /// (land_boden/hohl.rs) buildings with their rooms as bodies; the tiles of doors in them that are not shut: nothing runs against those
    pub(crate) hohl: BTreeSet<HausNr>,
    pub(crate) offen_tueren: BTreeSet<(HausNr, u32)>,
    /// where a tank pushed rubble up against a plinth: so high (cm) it stays under its tracks
    rampen: BTreeMap<(i32, i32), i16>,
    /// a tile that holds a tank although it pushes, what that has put into it so far (J)
    gestemmt: BTreeMap<(HausNr, u32), f64>,
    /// where a hull works its way through rubble (k, i): in this tick, in the last one; nothing slides in under it meanwhile
    haelt: [BTreeSet<(i32, i32)>; 2],
}

/// even bits out of three numbers
pub(crate) fn hash(a: u32, b: u32, c: u32) -> u32 {
    let mut h = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B) ^ c.wrapping_mul(0xC2B2_AE35);
    h = (h ^ h >> 15).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ h >> 12).wrapping_mul(0x297A_2D39);
    h ^ h >> 15
}

/// 0 .. 1
pub(crate) fn wuerfel(a: u32, b: u32, c: u32) -> f32 {
    (hash(a, b, c) >> 8) as f32 / 16_777_216.0
}

impl Zerstoerung {
    /// a tick: the bursts that wait, what comes down, what has nothing under it any more, what burns, rubble that slides
    pub fn tick(&mut self, l: Land, takt: u64) {
        self.takt = takt;
        self.verlauf = Verlauf::default();
        self.sammeln();
        // (what a hull has left again: the rubble round it comes after)
        if self.haelt.iter().any(|h| !h.is_empty()) {
            let neu = core::mem::take(&mut self.haelt[0]);
            let alt = core::mem::replace(&mut self.haelt[1], neu);
            for (k, i) in alt {
                if !self.haelt[1].contains(&(k, i)) {
                    self.nachgeben(i, k);
                }
            }
        }
        let frei = LAST.saturating_sub(core::mem::take(&mut self.schuld)).max(WENIGSTENS);
        self.verlauf.last = LAST - frei.min(LAST);
        if self.ruht() {
            return;
        }
        while self.schuld < frei / 2 && let Some(s) = self.offen.pop_front() {
            self.wirken(l, s);
        }
        if self.schuld < frei / 2 && let Some(h) = self.voll.pop_front() && self.haeuser.get(&h).is_some_and(|s| s.fern.len() >= treffer::FERNE) {
            // (Werk::mit has worked them in)
            self.zurueck(h);
            self.werk(l, h).neu = true;
        }
        self.landen(l);
        self.brennen(l, frei / 2);
        self.kraefte(l, frei.saturating_sub(self.schuld).max(WENIGSTENS));
        self.rutschen(l, FELDER);
        let mut n = 0;
        for h in self.arbeit.iter().filter(|w| w.1.neu).map(|w| *w.0).collect::<Vec<_>>() {
            if n >= PACKEN {
                break;
            }
            n += self.arbeit[&h].stand.len();
            self.zurueck(h);
        }
        self.verlauf.gepackt = n;
        self.sammeln();
        self.verlauf.last += core::mem::take(&mut self.schuld) + self.verlauf.kacheln;
    }

    /// what changed since the last time into what the picture has of it
    fn sammeln(&mut self) {
        if self.schicht.lauf() != self.auflage.lauf() {
            Arc::make_mut(&mut self.schicht).nachziehen(&mut self.auflage);
        }
        if (self.loecher.len(), self.loecher.last()) != (self.kraters.len(), self.kraters.last()) {
            self.loecher = Arc::new(self.kraters.clone());
        }
        if self.fuers_bild.0 == self.lauf {
            return;
        }
        self.fuers_bild.0 = self.lauf;
        if self.frisch.is_empty() {
            return;
        }
        let v = Arc::make_mut(&mut self.fuers_bild.1);
        self.frisch.sort_unstable();
        self.frisch.dedup();
        for nr in self.frisch.drain(..) {
            if let Some(s) = self.haeuser.get(&nr) {
                v.insert(nr, Arc::new(s.clone()));
            }
        }
    }

    /// every building that took damage, as it was after the last tick; its number is `lauf` then
    pub fn bild(&self) -> (u32, Arc<BTreeMap<HausNr, Arc<Schaden>>>) {
        self.fuers_bild.clone()
    }

    /// rubble and craters as they were after the last tick
    pub fn boden_bild(&self) -> (Arc<Auflage>, Arc<Vec<Krater>>) {
        (self.schicht.clone(), self.loecher.clone())
    }

    /// the buildings that need other bodies since this was asked last
    pub(crate) fn geformt(&mut self) -> BTreeSet<HausNr> {
        core::mem::take(&mut self.geformt)
    }

    /// work somebody else did for it (as LAST counts): the next tick does so much less
    pub(crate) fn dazu(&mut self, last: usize) {
        self.schuld += last;
    }

    /// its last tick
    pub fn uhr(&self) -> u64 {
        self.takt
    }

    /// nothing is going on
    pub fn ruht(&self) -> bool {
        self.offen.is_empty() && self.voll.is_empty() && self.stuecke.is_empty() && self.stille.is_empty() && self.schlange.is_empty() && self.rechnung.is_none() && self.rutscht.is_empty() && self.faellig.first().is_none_or(|f| f.0 > self.takt) && !self.arbeit.values().any(|w| w.neu)
    }

    /// a building in work
    pub(crate) fn werk(&mut self, l: Land, haus: HausNr) -> &mut Werk {
        self.werk_als(l, haus, false)
    }

    /// ... `moebel`: with its rooms and what stands in them, if it is not in work yet (somebody goes into it)
    pub(crate) fn werk_als(&mut self, l: Land, haus: HausNr, moebel: bool) -> &mut Werk {
        if !self.arbeit.contains_key(&haus) {
            while self.arbeit.len() >= ARBEIT {
                let dran = match &self.rechnung {
                    Some(Arbeit::Gruenden(h, _) | Arbeit::Kraft(h, _)) => Some(*h),
                    None => None,
                };
                let Some(alt) = self.arbeit.iter().filter(|w| Some(*w.0) != dran).min_by_key(|w| (w.1.zuletzt + GERADE > self.takt, w.1.zuletzt + w.1.stand.len() as u64 / 3, *w.0)).map(|w| *w.0) else { break };
                self.zurueck(alt);
                self.arbeit.remove(&alt);
            }
            self.verlauf.aufbauten += 1;
            let s = self.haeuser.get(&haus);
            let w = if moebel { Werk::mit(l, haus, s) } else { Werk::leer(l, haus, s) };
            // (to take one apart takes two thirds of the time)
            self.schuld += w.stand.len() * 2 / 3;
            self.arbeit.insert(haus, w);
        }
        let takt = self.takt;
        // (it is there: put in a line ago)
        let w = self.arbeit.entry(haus).or_insert_with(|| Werk::leer(l, haus, None));
        w.zuletzt = takt;
        w
    }

    /// what was worked at goes back to what is kept
    fn zurueck(&mut self, haus: HausNr) {
        let Some(w) = self.arbeit.get_mut(&haus).filter(|w| w.neu) else { return };
        w.neu = false;
        self.geformt.insert(haus);
        let (klasse, hoch) = w.klasse();
        let stand = w.packen();
        let s = self.haeuser.entry(haus).or_default();
        self.lauf += 1;
        s.lauf = self.lauf;
        self.frisch.push(haus);
        s.stand = stand;
        s.fern.clear();
        s.klasse = if klasse == Klasse::Heil { s.klasse } else { s.klasse.max(klasse) };
        s.hoch = hoch;
        if s.klasse >= Klasse::DachWeg && self.reste.hoch.get(&haus) != Some(&hoch) {
            Arc::make_mut(&mut self.reste).hoch.insert(haus, hoch);
        }
    }

    /// a building's forces are to be asked, not before a tick
    fn pruefen(&mut self, haus: HausNr, ab: u64) {
        let ab = ab.max(self.takt + 1);
        self.schlange.entry(haus).and_modify(|a| *a = (*a).min(ab)).or_insert(ab);
    }

    fn kraefte(&mut self, l: Land, frei: usize) {
        let mut frei = frei as isize;
        let mut erstes = true;
        while frei > 0 {
            let arbeit = match self.rechnung.take() {
                Some(a) => a,
                None => {
                    let Some(haus) = self.schlange.iter().filter(|s| *s.1 <= self.takt).min_by_key(|s| (*s.1, *s.0)).map(|s| *s.0) else { return };
                    self.schlange.remove(&haus);
                    let w = self.werk(l, haus);
                    frei -= (w.stand.len() / 8) as isize;
                    if w.gegruendet { Arbeit::Kraft(haus, Rechnung::neu(w)) } else { Arbeit::Gruenden(haus, Gruendung::neu(w)) }
                }
            };
            match arbeit {
                Arbeit::Gruenden(haus, mut g) => {
                    erstes = false;
                    let w = self.werk(l, haus);
                    match g.weiter(w) {
                        Some(k) => {
                            frei -= k as isize;
                            self.verlauf.kacheln += k;
                            self.rechnung = Some(Arbeit::Gruenden(haus, g));
                        }
                        None => self.rechnung = Some(Arbeit::Kraft(haus, Rechnung::neu(w))),
                    }
                }
                Arbeit::Kraft(haus, mut r) => {
                    let takt = self.takt;
                    let w = self.werk(l, haus);
                    if let Some(k) = r.weiter(w) {
                        erstes = false;
                        frei -= k as isize;
                        self.verlauf.kacheln += k;
                        self.rechnung = Some(Arbeit::Kraft(haus, r));
                        continue;
                    }
                    let k = w.stand.len() as isize;
                    if frei < k && !erstes {
                        // (that needs a tick of its own)
                        self.rechnung = Some(Arbeit::Kraft(haus, r));
                        return;
                    }
                    erstes = false;
                    let v = tragwerk::fallen(w, &r.kraft);
                    for q in &v {
                        w.stand[*q as usize] = werk::WEG;
                    }
                    w.neu |= !v.is_empty();
                    frei -= k;
                    self.verlauf.kacheln += k as usize;
                    if !v.is_empty() {
                        self.loesen(l, haus, &v, None, takt);
                        // (what leant on that falls a little later)
                        self.pruefen(haus, takt + RUHE + (hash(haus.1, takt as u32, 5) % 14) as u64);
                    }
                }
            }
        }
    }

    pub fn haus(&self, nr: HausNr) -> Option<&Schaden> {
        self.haeuser.get(&nr)
    }

    /// nothing of its tiles is damaged but panes
    pub fn steht_ganz(&self, nr: HausNr) -> bool {
        self.arbeit.get(&nr).is_none_or(|w| !w.neu) && self.haeuser.get(&nr).is_none_or(|s| s.klasse == Klasse::Heil)
    }

    /// a building's tiles as they are now, in work or made for this (without its furniture: Werk::mit has that)
    pub fn mit_werk<T>(&self, l: Land, nr: HausNr, f: impl FnOnce(&Werk) -> T) -> T {
        match self.arbeit.get(&nr) {
            Some(w) => f(w),
            None => f(&Werk::leer(l, nr, self.haeuser.get(&nr))),
        }
    }

    pub fn haeuser(&self) -> impl Iterator<Item = (HausNr, &Schaden)> + '_ {
        self.haeuser.iter().map(|(n, s)| (*n, s))
    }

    /// what changed after `lauf`: a building, its damage's number
    pub fn seit(&self, lauf: u32) -> impl Iterator<Item = (HausNr, u32)> + '_ {
        self.haeuser.iter().filter(move |(_, s)| s.lauf > lauf).map(|(n, s)| (*n, s.lauf))
    }

    pub fn lauf(&self) -> u32 {
        self.lauf
    }

    /// its ticks: what Brand::seit, Fallstueck::ab and auf are counted in
    pub fn takt(&self) -> u64 {
        self.takt
    }

    /// set a building's damage as it is (checks, pictures, a game that was kept)
    pub fn setzen(&mut self, nr: HausNr, mut s: Schaden) {
        self.lauf += 1;
        s.lauf = self.lauf;
        self.arbeit.remove(&nr);
        self.frisch.push(nr);
        self.geformt.insert(nr);
        if s.klasse >= Klasse::DachWeg {
            Arc::make_mut(&mut self.reste).hoch.insert(nr, s.hoch);
        }
        self.haeuser.insert(nr, s);
    }

    /// how high the roof over a place is over its building's floor, or what is left there (0: nothing stands there): Landstrich::dach with the damage
    pub fn dach(&self, l: Land, x: f32, z: f32) -> f32 {
        self.reste.dach(l, x, z)
    }

    /// what is left, for whoever looks along rays
    pub fn reste(&self) -> Arc<Reste> {
        self.reste.clone()
    }

    /// (land_boden.rs) a building's bodies are there from now on, or no more
    pub(crate) fn hat_koerper(&mut self, haus: bool, nr: HausNr, da: bool) {
        if haus && da && (!self.steht_ganz(nr) || self.hohl.contains(&nr)) {
            if !self.reste.fest.contains(&nr) {
                Arc::make_mut(&mut self.reste).fest.insert(nr);
            }
        } else if haus && self.reste.fest.contains(&nr) {
            Arc::make_mut(&mut self.reste).fest.remove(&nr);
        }
    }

    /// for tests: everything that is waited for, at once -> ticks that took
    pub fn abwarten(&mut self, l: Land, hoechstens: u64) -> u64 {
        for n in 0..hoechstens {
            if self.ruht() {
                // (between two stages of the fires nothing happens)
                let Some(f) = self.faellig.first().filter(|_| !self.brennt.is_empty()) else { return n };
                self.takt = f.0 - 1;
            }
            let t = self.takt + 1;
            self.tick(l, t);
        }
        hoechstens
    }
}
