// zerstoerung/auflage -- the one layer over the region's ground: rubble on it, craters in it, a value a metre
//
//   Zelle     how high it lies there (below 0: a crater), how much of that is rubble, of what
//   Auflage   the tiles of it that are not empty; an: its height at a place, evenly between its values.  A copy shares the tiles until they change:
//             the picture has one of its own (Zerstoerung::boden_bild)

use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use alloc::vec::Vec;

/// a tile's side (m): the one of the bodies' ground (land_boden::SEITE)
pub const SEITE: usize = 64;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Schuttart {
    #[default]
    Erde,
    Ziegel,
    Stein,
    Beton,
    Holz,
    Blech,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Zelle {
    /// cm over the ground, below 0: dug
    pub hoch: i16,
    /// so much of it is rubble (dm)
    pub schutt: u8,
    pub art: Schuttart,
}

type Kachel = Arc<[Zelle; SEITE * SEITE]>;

#[derive(Clone, Debug, Default)]
pub struct Auflage {
    pub(super) kacheln: BTreeMap<(i32, i32), (u32, Kachel)>,
    pub(super) lauf: u32,
    /// what was set since somebody asked (neues): by tiles, the first and the last place (metres)
    pub(super) neu: BTreeMap<(i32, i32), (i32, i32, i32, i32)>,
    /// the tiles that changed since a copy took them (`nachziehen`), `lauf` as it was then
    pub(super) frisch: Vec<(i32, i32)>,
    pub(super) gezogen: u32,
}

fn ab(v: f64) -> i32 {
    let i = v as i32;
    if (i as f64) > v { i - 1 } else { i }
}

impl Auflage {
    /// the value at a whole metre
    pub fn zelle(&self, x: i32, z: i32) -> Zelle {
        let s = SEITE as i32;
        self.kacheln.get(&(x.div_euclid(s), z.div_euclid(s))).map_or(Zelle::default(), |k| k.1[(z.rem_euclid(s) * s + x.rem_euclid(s)) as usize])
    }

    pub fn setzen(&mut self, x: i32, z: i32, w: Zelle) {
        let s = SEITE as i32;
        self.lauf += 1;
        let k = self.kacheln.entry((x.div_euclid(s), z.div_euclid(s))).or_insert_with(|| (0, Arc::new([Zelle::default(); SEITE * SEITE])));
        if k.0 <= self.gezogen {
            self.frisch.push((x.div_euclid(s), z.div_euclid(s)));
        }
        k.0 = self.lauf;
        Arc::make_mut(&mut k.1)[(z.rem_euclid(s) * s + x.rem_euclid(s)) as usize] = w;
        let n = self.neu.entry((x.div_euclid(s), z.div_euclid(s))).or_insert((x, z, x, z));
        *n = (n.0.min(x), n.1.min(z), n.2.max(x), n.3.max(z));
    }

    /// a whole tile where none was
    pub(super) fn tafel_setzen(&mut self, n: (i32, i32), k: Kachel) {
        let s = SEITE as i32;
        self.lauf += 1;
        self.kacheln.insert(n, (self.lauf, k));
        self.frisch.push(n);
        self.neu.insert(n, (n.0 * s, n.1 * s, n.0 * s + s - 1, n.1 * s + s - 1));
    }

    /// where it changed since this was asked last (metres: from x, z to x, z); for the one who keeps the bodies' ground (land_boden/schaden.rs)
    pub fn neues(&mut self) -> Vec<(i32, i32, i32, i32)> {
        core::mem::take(&mut self.neu).into_values().collect()
    }

    /// a tile's values, row by row (None: nothing lies there)
    pub fn tafel(&self, i: i32, k: i32) -> Option<&[Zelle; SEITE * SEITE]> {
        self.kacheln.get(&(i, k)).map(|k| &*k.1)
    }

    /// where in a tile anything lies or is gone: its first and last places (x, z, x, z; metres from the tile's corner)
    pub fn belegt(&self, n: (i32, i32)) -> Option<[i32; 4]> {
        let s = SEITE as i32;
        self.kacheln.get(&n)?.1.iter().enumerate().filter(|c| c.1.hoch != 0 || c.1.schutt != 0).fold(None, |k: Option<[i32; 4]>, (n, _)| {
            let (x, z) = (n as i32 % s, n as i32 / s);
            Some(k.map_or([x, z, x, z], |k| [k[0].min(x), k[1].min(z), k[2].max(x), k[3].max(z)]))
        })
    }

    /// is anything in a tile
    pub fn da(&self, i: i32, k: i32) -> bool {
        self.kacheln.contains_key(&(i, k))
    }

    /// how high it lies over the ground there (m)
    pub fn an(&self, x: f64, z: f64) -> f64 {
        if self.kacheln.is_empty() {
            return 0.0;
        }
        let (i, k) = (ab(x), ab(z));
        let (a, b) = (x - i as f64, z - k as f64);
        let h = |i: i32, k: i32| self.zelle(i, k).hoch as f64 * 0.01;
        (h(i, k) * (1.0 - a) + h(i + 1, k) * a) * (1.0 - b) + (h(i, k + 1) * (1.0 - a) + h(i + 1, k + 1) * a) * b
    }

    /// the tiles (their numbers: metres / SEITE) that changed after `lauf`
    pub fn seit(&self, lauf: u32) -> impl Iterator<Item = (i32, i32)> + '_ {
        self.kacheln.iter().filter(move |(_, k)| k.0 > lauf).map(|(n, _)| *n)
    }

    pub fn lauf(&self) -> u32 {
        self.lauf
    }

    /// (`lauf` as it was when a tile changed last; 0: nothing lies there)
    pub fn stand(&self, n: (i32, i32)) -> u32 {
        self.kacheln.get(&n).map_or(0, |k| k.0)
    }

    /// the one copy of `von` takes what changed since it did that last (not all tiles looked through: after weeks of war there are thousands)
    pub fn nachziehen(&mut self, von: &mut Auflage) {
        for n in von.frisch.drain(..) {
            if let Some(k) = von.kacheln.get(&n) {
                self.kacheln.insert(n, k.clone());
            }
        }
        von.gezogen = von.lauf;
        self.lauf = von.lauf;
    }

    /// is anything within `r` m of a place (tiles alone: quickly)
    pub fn nah(&self, x: f64, z: f64, r: f64) -> bool {
        let s = SEITE as f64;
        !self.kacheln.is_empty() && (ab((z - r) / s)..=ab((z + r) / s)).any(|k| (ab((x - r) / s)..=ab((x + r) / s)).any(|i| self.da(i, k)))
    }

    pub fn leer(&self) -> bool {
        self.kacheln.is_empty()
    }
}
