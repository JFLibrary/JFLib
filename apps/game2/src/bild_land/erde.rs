// bild_land/erde -- the ground that was hit, as the picture has it: the game's one layer of rubble and craters (game2_core zerstoerung::Auflage) with what it lies
// on at each metre.  The terrain, the ground's map, the rubble's own meshes and the holes in the streets all take it from here, so they change together.
//
//   Tafel      64 x 64 m of it, worked out beside the picture (one of them some ms); Punkt a metre
//   Stand      all of them about the eye, the craters: what somebody builds from (Welt::erde)
//   Erdwerk    keeps it up to date: what the game says it is now -> tiles that changed -> terrain, map, meshes
//
// Without damage there is no tile and nothing is asked: the terrain's samples, the map's texels are the same bits as before.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::sync::Arc;
use alloc::vec::Vec;

use core::cell::Cell;

use game2_core::flugplatz::Land;
use game2_core::land_boden::{auf_karte, fest};
use game2_core::zerstoerung::auflage::{Auflage, Schuttart, SEITE as TAFEL};
use game2_core::zerstoerung::treffer::haus_an;
use game2_core::zerstoerung::{werk, Belag, HausNr, Klasse, Krater};
use render3d::Scene;

use super::haeuser::kaputt::Karte;
use super::schlange::{Art, Blick, Schlange, Strom};
use super::haeuser::zellen::ab;
use super::Welt;

pub const SEITE: i32 = TAFEL as i32;
/// tiles so near are worked out, beyond the second they go (the streets' meshes end at 480 m, the terrain's points are 4 m apart there)
const WEIT: [f64; 2] = [640.0, 800.0];
/// a tile on which rubble still comes down is worked out no more often than that (µs)
const PAUSE: u64 = 250_000;
/// so many of the terrain's levels know of it: points every four metres, within 500 m (bild_munster.rs: 250 a side).  The next one would reach farther than
/// the tiles, so that each that came near had to be asked for again there; now a level finds what lies in it when its window gets to it
pub const STUFEN: u32 = 3;
/// so far from the eye those windows reach, and what it goes until this is worked out again (m)
const FENSTER: f64 = 130.0 * (1 << (STUFEN - 1)) as f64 + 50.0;
/// so many places of the terrain are asked anew in a picture, about: some milliseconds
const HOEHEN: i64 = 8_000;
/// what lies farther off than the tiles comes on the map that often (µs)
const FERN: u64 = 1_000_000;
/// under the rubble's own mesh the terrain lies so much lower (m)
const SENKE: f32 = 0.10;
/// nearer to a wall that stands than this the terrain stays under the house: it would stick out on the wall's other side (land_boden/schaden.rs)
const WAND: f32 = 0.9;

/// what a place is
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Was {
    /// nothing lies there
    #[default]
    Leer,
    Frei,
    /// in a building that was hit; there, near one of its walls that stand; in one that is whole (the rubble is outside)
    Haus,
    Wand,
    Ganz,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Punkt {
    /// what the layer lies on: street, pavement, land; a building's floor
    pub h: f32,
    /// how high it lies over that (cm; below 0: a crater), how much of that is rubble (dm)
    pub a: i16,
    pub schutt: u8,
    /// Schuttart, Was
    was: u8,
}

/// beside a hole; a street there
const AM_LOCH: u8 = 0x08;
const UNTER_BELAG: u8 = 0x80;

impl Punkt {
    pub fn art(&self) -> Schuttart {
        use Schuttart as A;
        [A::Erde, A::Ziegel, A::Stein, A::Beton, A::Holz, A::Blech][(self.was & 7) as usize % 6]
    }

    pub fn was(&self) -> Was {
        [Was::Leer, Was::Frei, Was::Haus, Was::Wand, Was::Ganz][(self.was >> 4 & 7) as usize % 5]
    }

    /// how far below the layer the terrain keeps (m): it has a point a metre, on the crest beside a hole its corners would come through what lies there, under a
    /// street it would stand before the broken edge
    fn senke(&self) -> f32 {
        if self.a < 0 || self.was & UNTER_BELAG != 0 || self.was & AM_LOCH != 0 && self.a > 0 { 3.0 * SENKE } else if self.was & AM_LOCH != 0 { 1.5 * SENKE } else { SENKE }
    }

    /// (m) as one sees it: nothing in a building that is whole
    pub fn hoch(&self) -> f32 {
        if self.was() == Was::Ganz { 0.0 } else { self.a as f32 * 0.01 }
    }
}

pub struct Tafel {
    /// Auflage's number when it was worked out, Stand::nr when something in each of its quarters (32 m) changed last
    lauf: u32,
    pub viertel: [u32; 4],
    punkte: Vec<Punkt>,
}

impl Tafel {
    fn neu(l: Land, a: &Auflage, kaputt: &Karte, n: (i32, i32)) -> Tafel {
        let (x0, z0) = (n.0 * SEITE, n.1 * SEITE);
        let mut punkte = alloc::vec![Punkt::default(); (SEITE * SEITE) as usize];
        // (the same few buildings again and again)
        let mut haeuser: BTreeMap<HausNr, (Was, f32, bool)> = BTreeMap::new();
        if let Some(t) = a.tafel(n.0, n.1) {
            for (i, z) in t.iter().enumerate().filter(|(_, z)| z.hoch != 0 || z.schutt != 0) {
                let (x, y) = (x0 + i as i32 % SEITE, z0 + i as i32 / SEITE);
                if auf_karte(x as f64, y as f64) {
                    continue;
                }
                let (was, h) = match haus_an(l, x as f64, y as f64, 0.0) {
                    None => (Was::Frei, fest(l, x as f64, y as f64) as f32),
                    Some(nr) => {
                        let (was, null, stumpf) = *haeuser.entry(nr).or_insert_with(|| {
                            let k = kaputt.get(&nr).map_or(Klasse::Heil, |s| s.klasse);
                            (if k == Klasse::Heil { Was::Ganz } else { Was::Haus }, werk::hausgrund(l, nr)[1] as f32, k == Klasse::Stumpf)
                        });
                        let o = &l.0.orte[nr.0 as usize];
                        let tief = o.bestand.teile(&o.bestand.haeuser[nr.1 as usize]).iter().map(|t| werk::wand(t, x as f32 - o.x, y as f32 - o.z)).fold(f32::MIN, f32::max);
                        (if was == Was::Haus && tief < WAND && !stumpf { Was::Wand } else { was }, null)
                    }
                };
                punkte[i] = Punkt { h, a: z.hoch, schutt: z.schutt, was: z.art as u8 | (was as u8) << 4 };
            }
        }
        // ---- a building beside a hole: its nearest metres are known too, though nothing lies there
        if let Some(t) = a.tafel(n.0, n.1) {
            for i in 0..SEITE * SEITE {
                let (u, v) = (i % SEITE, i / SEITE);
                let (x, y) = (x0 + u, z0 + v);
                let leer = t[i as usize].hoch == 0 && t[i as usize].schutt == 0;
                if t[i as usize].hoch < 0 {
                    continue;
                }
                let tief = |p: i32, q: i32| if (0..SEITE).contains(&(u + p)) && (0..SEITE).contains(&(v + q)) { t[((v + q) * SEITE + u + p) as usize].hoch } else { a.zelle(x + p, y + q).hoch };
                if !(0..9).any(|k| tief(k % 3 - 1, k / 3 - 1) < -10) || auf_karte(x as f64, y as f64) {
                    continue;
                }
                if let Some(nr) = haus_an(l, x as f64, y as f64, 0.0) {
                    if leer {
                        punkte[i as usize] = Punkt { h: werk::hausgrund(l, nr)[1] as f32, a: 0, schutt: 0, was: (Was::Ganz as u8) << 4 };
                    }
                } else {
                    let weg = matches!(super::krater_land::weg(l.0, x as f64, y as f64), Some(Ok(_)));
                    punkte[i as usize].was |= AM_LOCH | if weg { UNTER_BELAG } else { 0 };
                }
            }
        }
        Tafel { lauf: a.lauf(), viertel: [0; 4], punkte }
    }
}

/// the ground's damage about the eye at a moment
#[derive(Clone, Default)]
pub struct Stand {
    /// it goes up with every change
    pub nr: u32,
    /// the game's own layer, for what lies farther off than the tiles
    pub schicht: Arc<Auflage>,
    pub tafeln: BTreeMap<(i32, i32), Arc<Tafel>>,
    pub krater: Arc<Vec<Krater>>,
    /// the craters by the tiles they and what they threw out reach
    korb: Arc<Korb>,
}

/// so many of its radii round a crater lies what it threw out
pub const WURF: f64 = 3.2;

impl Stand {
    /// (without the game: pictures, tests) everything there is
    pub fn ganz(l: Land, (schicht, krater): (Arc<Auflage>, Arc<Vec<Krater>>), kaputt: &Karte) -> Stand {
        let tafeln = schicht.seit(0).map(|n| { let mut t = Tafel::neu(l, &schicht, kaputt, n); t.viertel = [1; 4]; (n, Arc::new(t)) }).collect();
        Stand { nr: 1, tafeln, korb: Arc::new(korb(&krater)), schicht, krater }
    }

    pub fn leer(&self) -> bool {
        self.schicht.leer()
    }

    pub fn punkt(&self, x: i32, z: i32) -> Punkt {
        self.tafeln.get(&(x.div_euclid(SEITE), z.div_euclid(SEITE))).map_or(Punkt::default(), |t| t.punkte[(z.rem_euclid(SEITE) * SEITE + x.rem_euclid(SEITE)) as usize])
    }

    /// is there a tile within `r` m of a box
    pub fn trifft(&self, k: [f64; 4], r: f64) -> bool {
        let s = SEITE as f64;
        !self.tafeln.is_empty() && (ab((k[1] - r) / s)..=ab((k[3] + r) / s)).any(|q| (ab((k[0] - r) / s)..=ab((k[2] + r) / s)).any(|i| self.tafeln.contains_key(&(i, q))))
    }

    /// when something within a box changed last (Stand::nr; 0: never)
    pub fn stempel(&self, k: [f64; 4]) -> u32 {
        if self.tafeln.is_empty() {
            return 0;
        }
        let h = 0.5 * SEITE as f64;
        let mut n = 0;
        for q in ab(k[1] / h)..=ab(k[3] / h) {
            for i in ab(k[0] / h)..=ab(k[2] / h) {
                if let Some(t) = self.tafeln.get(&(i.div_euclid(2), q.div_euclid(2))) {
                    n = n.max(t.viertel[(q.rem_euclid(2) * 2 + i.rem_euclid(2)) as usize]);
                }
            }
        }
        n
    }

    /// the craters whose earth may lie in a box
    pub fn krater_in(&self, k: [f64; 4]) -> Vec<Krater> {
        if self.korb.is_empty() {
            return Vec::new();
        }
        let s = SEITE as f64;
        let mut v: BTreeSet<u32> = BTreeSet::new();
        for q in ab(k[1] / s)..=ab(k[3] / s) {
            for i in ab(k[0] / s)..=ab(k[2] / s) {
                v.extend(self.korb.get(&(i, q)).into_iter().flat_map(|k| k.iter()));
            }
        }
        v.into_iter().filter_map(|n| self.krater.get(n as usize)).filter(|c| c.belag != Belag::Bruecke && { let r = WURF * c.r as f64; c.ort.x + r > k[0] && c.ort.x - r < k[2] && c.ort.z + r > k[1] && c.ort.z - r < k[3] }).copied().collect()
    }

    /// what the terrain is there, `h` without damage: the bodies' ground (land_boden/schaden.rs `soll`), a little lower where the rubble has a mesh of its own
    pub fn boden(&self, level: u32, x: f64, z: f64, h: f64) -> f64 {
        // (up to sixteen points for one place, nearly always of the same tile)
        let zuletzt = Cell::new(None);
        let punkt = |x: i32, z: i32| -> Punkt {
            let n = (x.div_euclid(SEITE), z.div_euclid(SEITE));
            let t: Option<&Arc<Tafel>> = match zuletzt.get() {
                Some((m, t)) if m == n => t,
                _ => {
                    let t = self.tafeln.get(&n);
                    zuletzt.set(Some((n, t)));
                    t
                }
            };
            t.map_or(Punkt::default(), |t| t.punkte[(z.rem_euclid(SEITE) * SEITE + x.rem_euclid(SEITE)) as usize])
        };
        let eins = |x: i32, z: i32| -> f64 {
            let p = punkt(x, z);
            let s = if level > 1 { 0.0 } else { p.senke() };
            let y = (p.h + p.a as f32 * 0.01 - s) as f64;
            match p.was() {
                Was::Leer if level < 2 && p.was & AM_LOCH != 0 => h - s as f64,
                Was::Leer => h,
                Was::Frei if level < 2 && p.a >= 0 && p.was & AM_LOCH != 0 => (h - if p.was & UNTER_BELAG != 0 { 3.0 } else { 1.5 } * SENKE as f64).max(y),
                Was::Frei if p.a < 0 => h.min(y),
                Was::Frei => h.max(y),
                // (a building has its own rubble, haeuser/schutt.rs.  Beside a hole the ground under it goes down with that: from there to the wall the
                // finer net has the flank)
                _ if level > 1 => h,
                _ => (0..9).map(|n| punkt(x + n % 3 - 1, z + n / 3 - 1)).filter(|q| q.was() == Was::Frei && q.a < -10).fold(h, |h, q| h.min((q.h + q.a as f32 * 0.01 - 3.0 * SENKE) as f64)),
            }
        };
        let (i, k) = (ab(x), ab(z));
        if level < 2 {
            return eins(i, k);
        }
        // (points far apart: what lies about each of them on the whole)
        let (n, je) = (4, 1 << (level - 2));
        let mut s = 0.0;
        for q in 0..n * n {
            s += eins(i + (q % n) * je - 2 * je, k + (q / n) * je - 2 * je) - h;
        }
        h + s / (n * n) as f64
    }

    /// how much higher or lower the ground is there (m)
    pub fn hub(&self, x: f64, z: f64) -> f32 {
        let (i, k) = (ab(x), ab(z));
        let (a, b) = ((x - i as f64) as f32, (z - k as f64) as f32);
        let h = |i: i32, k: i32| self.punkt(i, k).hoch();
        (h(i, k) * (1.0 - a) + h(i + 1, k) * a) * (1.0 - b) + (h(i, k + 1) * (1.0 - a) + h(i + 1, k + 1) * a) * b
    }
}

/// the numbers of the craters by tiles (a tile's list is shared: a new crater copies few of them)
type Korb = BTreeMap<(i32, i32), Arc<Vec<u32>>>;

/// those from the number `ab_nr` on into it
fn in_korb(korb: &mut Korb, krater: &[Krater], ab_nr: usize) {
    for (n, k) in krater.iter().enumerate().skip(ab_nr) {
        let (r, s) = (WURF * k.r as f64, SEITE as f64);
        for q in ab((k.ort.z - r) / s)..=ab((k.ort.z + r) / s) {
            for i in ab((k.ort.x - r) / s)..=ab((k.ort.x + r) / s) {
                Arc::make_mut(korb.entry((i, q)).or_default()).push(n as u32);
            }
        }
    }
}

fn korb(krater: &[Krater]) -> Korb {
    let mut korb = Korb::new();
    in_korb(&mut korb, krater, 0);
    korb
}

/// the ground of a whole tile
fn ganz(n: (i32, i32)) -> Feld {
    [n.0 * SEITE, n.1 * SEITE, (n.0 + 1) * SEITE, (n.1 + 1) * SEITE]
}

/// what changed: from, to (whole metres)
pub type Feld = [i32; 4];

pub struct Erdwerk {
    /// what the game has now
    schicht: Arc<Auflage>,
    krater: Arc<Vec<Krater>>,
    /// tiles to work out: since which number of the layer; when each was the last time (µs)
    soll: BTreeMap<(i32, i32), u32>,
    zuletzt: BTreeMap<(i32, i32), u64>,
    strom: Strom<Tafel>,
    /// where craters came that are not on the map yet
    neue_krater: Vec<Feld>,
    /// what the terrain still has to ask anew: so many places a picture (each costs it some microseconds)
    hoehen: Vec<Feld>,
    /// up to which number of the layer the tiles were looked through, about where
    lauf: u32,
    ort: [f64; 2],
    /// the same for the map of the ground, which needs no tiles: up to which number it knows of each, of all, when it heard of what is far off (µs)
    gemalt: BTreeMap<(i32, i32), u32>,
    gemalt_bis: u32,
    fern: u64,
}

impl Default for Erdwerk {
    fn default() -> Erdwerk {
        Erdwerk { schicht: Arc::default(), krater: Arc::default(), soll: BTreeMap::new(), zuletzt: BTreeMap::new(), strom: Strom::neu(Art::Erde, 0), neue_krater: Vec::new(), hoehen: Vec::new(), lauf: 0, ort: [f64::MAX; 2], gemalt: BTreeMap::new(), gemalt_bis: 0, fern: 0 }
    }
}

/// what the picture has to do because of it
#[derive(Default)]
pub struct Neues {
    /// where the tiles are others
    pub felder: Vec<Feld>,
    /// where the map is to be painted anew: what comes near is on it already
    pub karte: Vec<Feld>,
    /// all of it anew (another game)
    pub alles: bool,
}

impl Erdwerk {
    /// the map is painted with that on it -> what it is painted from
    pub fn von(&mut self, (schicht, krater): (Arc<Auflage>, Arc<Vec<Krater>>)) -> Stand {
        (self.schicht, self.krater, self.gemalt_bis) = (schicht.clone(), krater.clone(), schicht.lauf());
        Stand { korb: Arc::new(korb(&krater)), schicht, krater, ..Stand::default() }
    }

    pub fn wartet(&self) -> usize {
        self.soll.len() + self.strom.warten.len() + self.hoehen.len()
    }

    /// `da`: the game's layer and craters after its last tick
    pub fn setzen(&mut self, s: &mut Scene, w: &Arc<Welt>, sch: &Schlange, b: &Blick, da: &(Arc<Auflage>, Arc<Vec<Krater>>), sofort: bool) -> Neues {
        let mut neues = Neues::default();
        if da.0.leer() && self.schicht.leer() && self.hoehen.is_empty() {
            return neues;
        }
        // ---- another game: all of it goes
        if da.0.lauf() < self.schicht.lauf() || da.1.len() < self.krater.len() {
            let alt = w.erde();
            neues.felder = alt.tafeln.keys().map(|t| [t.0 * SEITE - 2, t.1 * SEITE - 2, (t.0 + 1) * SEITE + 2, (t.1 + 1) * SEITE + 2]).collect();
            neues.karte = alt.tafeln.keys().chain(self.gemalt.keys()).copied().collect::<BTreeSet<_>>().into_iter().map(ganz).collect();
            neues.alles = true;
            *w.erde.lock() = Arc::new(Stand { nr: alt.nr + 1, ..Stand::default() });
            let strom = core::mem::replace(&mut self.strom, Strom::neu(Art::Erde, 0));
            let hoehen = core::mem::take(&mut self.hoehen);
            *self = Erdwerk { strom, hoehen, ..Erdwerk::default() };
        }
        self.schicht = da.0.clone();
        let mitte = [b.auge.x, b.auge.z];
        let weg = |n: (i32, i32)| {
            let d = |p: f64, q: f64| (q - p).max(p - q - SEITE as f64).max(0.0);
            let (x, y) = (d(mitte[0], (n.0 * SEITE) as f64), d(mitte[1], (n.1 * SEITE) as f64));
            physics::math::sqrt(x * x + y * y)
        };
        let jetzt = plat::time_us();
        // ---- which tiles: those that changed; after the eye went on those that came near
        if self.lauf != self.schicht.lauf() || (0..2).any(|i| (mitte[i] - self.ort[i]).abs() > 24.0) {
            let stand = w.erde();
            for n in self.schicht.seit(0).filter(|n| weg(*n) < WEIT[0]) {
                let lauf = self.schicht.stand(n);
                if stand.tafeln.get(&n).is_none_or(|t| t.lauf < lauf) {
                    self.soll.insert(n, lauf);
                }
            }
            let bis = &mut self.gemalt_bis;
            self.soll.retain(|n, l| {
                let da = weg(*n) < WEIT[1];
                if !da {
                    // (left behind before it was worked out: the map has still to hear of it)
                    *bis = (*bis).min(l.saturating_sub(1));
                }
                da
            });
            (self.lauf, self.ort) = (self.schicht.lauf(), mitte);
            if stand.tafeln.keys().any(|n| weg(*n) > WEIT[1]) {
                let mut neu = (*stand).clone();
                for n in stand.tafeln.keys().copied().filter(|n| weg(*n) > WEIT[1]) {
                    neu.tafeln.remove(&n);
                    self.zuletzt.remove(&n);
                    neues.felder.push([n.0 * SEITE, n.1 * SEITE, (n.0 + 1) * SEITE, (n.1 + 1) * SEITE]);
                }
                *w.erde.lock() = Arc::new(neu);
            }
        }
        if !Arc::ptr_eq(&self.krater, &da.1) {
            let alt = self.krater.last().map_or(0, |k| k.nr);
            let neu = da.1.iter().rev().take_while(|k| self.krater.is_empty() || k.nr != alt);
            self.neue_krater.extend(neu.map(|k| { let r = WURF * k.r as f64; [ab(k.ort.x - r), ab(k.ort.z - r), ab(k.ort.x + r) + 1, ab(k.ort.z + r) + 1] }));
            let vorher = core::mem::replace(&mut self.krater, da.1.clone());
            let mut neu = (*w.erde()).clone();
            // (a town has ten thousand: only what came since is looked at, unless one of the old ones was forgotten)
            let bleibt = vorher.len();
            if bleibt > 0 && self.krater.len() >= bleibt && self.krater[0] == vorher[0] && self.krater[bleibt / 2] == vorher[bleibt / 2] && self.krater[bleibt - 1] == vorher[bleibt - 1] {
                in_korb(Arc::make_mut(&mut neu.korb), &self.krater, bleibt);
            } else {
                neu.korb = Arc::new(korb(&self.krater));
            }
            neu.krater = self.krater.clone();
            *w.erde.lock() = Arc::new(neu);
        }
        // ---- far off the map alone changes
        let faellig = sofort || jetzt - self.fern > FERN;
        if faellig && self.gemalt_bis != self.schicht.lauf() {
            let vorher = neues.karte.len();
            for n in self.schicht.seit(self.gemalt_bis).filter(|n| weg(*n) >= WEIT[0] && !self.soll.contains_key(n)) {
                if self.gemalt.get(&n).is_none_or(|g| *g < self.schicht.stand(n)) {
                    self.gemalt.insert(n, self.schicht.lauf());
                    neues.karte.push(ganz(n));
                }
            }
            self.gemalt_bis = self.schicht.lauf();
            if neues.karte.len() > vorher {
                let neu = Stand { schicht: self.schicht.clone(), ..(*w.erde()).clone() };
                *w.erde.lock() = Arc::new(neu);
            }
        }
        if faellig {
            self.fern = jetzt;
            neues.karte.append(&mut self.neue_krater);
        }
        if self.soll.is_empty() && self.strom.warten.is_empty() {
            return self.fertig(s, neues, sofort);
        }
        // ---- made beside the picture
        let soll: Vec<((i32, i32), f32)> = self.soll.keys().filter(|n| sofort || self.zuletzt.get(n).is_none_or(|t| jetzt - t > PAUSE)).map(|n| (*n, (60.0 - 0.05 * weg(*n)) as f32)).collect();
        let (w1, a) = (w.clone(), self.schicht.clone());
        self.strom.weiter(sch, soll, sofort, move |n| Tafel::neu(Land(w1.l), &a, &w1.schaden.lock().clone(), n));
        if self.strom.warten.is_empty() {
            return self.fertig(s, neues, sofort);
        }
        let mut stand = (*w.erde()).clone();
        stand.nr += 1;
        stand.schicht = self.schicht.clone();
        for (n, mut t) in self.strom.warten.drain(..) {
            self.zuletzt.insert(n, jetzt);
            if self.soll.get(&n).is_some_and(|l| *l <= t.lauf) {
                self.soll.remove(&n);
            }
            let alt = stand.tafeln.get(&n);
            let gemalt = self.gemalt.get(&n).is_some_and(|g| *g >= self.schicht.stand(n));
            t.viertel = alt.map_or([0; 4], |a| a.viertel);
            // (by quarters what is no longer as it was)
            for v in 0..4 {
                let (x0, z0, h) = (v % 2 * SEITE / 2, v / 2 * SEITE / 2, SEITE / 2);
                let mut f: Feld = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
                for z in z0..z0 + h {
                    for x in x0..x0 + h {
                        let i = (z * SEITE + x) as usize;
                        if t.punkte[i] != alt.map_or(Punkt::default(), |a| a.punkte[i]) {
                            f = [f[0].min(x), f[1].min(z), f[2].max(x), f[3].max(z)];
                        }
                    }
                }
                if f[0] <= f[2] {
                    t.viertel[v as usize] = stand.nr;
                    let f = [n.0 * SEITE + f[0], n.1 * SEITE + f[1], n.0 * SEITE + f[2], n.1 * SEITE + f[3]];
                    neues.felder.push(f);
                    if !gemalt {
                        neues.karte.push(f);
                    }
                }
            }
            if !gemalt {
                self.gemalt.insert(n, t.lauf);
            }
            stand.tafeln.insert(n, Arc::new(t));
        }
        *w.erde.lock() = Arc::new(stand);
        self.fertig(s, neues, sofort)
    }

    /// the terrain there anew (a coarse level's points take what lies about them)
    fn fertig(&mut self, s: &mut Scene, neues: Neues, sofort: bool) -> Neues {
        let weg = |f: &Feld| (0..2).map(|i| (f[i] as f64 - self.ort[i]).max(self.ort[i] - f[i + 2] as f64)).fold(0.0, f64::max);
        for f in neues.felder.iter().filter(|f| weg(f) < FENSTER) {
            // (one that waits already is asked for as it is then)
            if !self.hoehen.iter().any(|h| h[0] <= f[0] && h[1] <= f[1] && h[2] >= f[2] && h[3] >= f[3]) {
                self.hoehen.push(*f);
            }
        }
        // (the nearest first)
        self.hoehen.sort_by(|a, b| weg(b).total_cmp(&weg(a)));
        let mut rest = HOEHEN;
        while (sofort || rest > 0) && let Some(f) = self.hoehen.pop() {
            s.invalidate_terrain([f[0] as f64 - 9.0, f[1] as f64 - 9.0], [f[2] as f64 + 9.0, f[3] as f64 + 9.0]);
            // (by the windows it is in; from 4 m on each place asks sixteen, and every coarse level is asked too, few places with woods and waters)
            let d = weg(&f);
            rest -= 3_000 + (0..STUFEN).filter(|k| d < 125.0 * (1 << k) as f64).map(|k| { let n = |a: i32, b: i32| ((b - a + 18) >> k) as i64 + 2; n(f[0], f[2]) * n(f[1], f[3]) * if k < 2 { 1 } else { 16 } }).sum::<i64>();
        }
        neues
    }
}
