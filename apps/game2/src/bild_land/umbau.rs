// bild_land/umbau -- what is seen of damage from afar: the buildings of a square kilometre in one mesh, the land's map from 2 m a texel on.  Neither is made
// anew for every shell: a square waits until so many of its buildings look different or nothing happened there for a while, and one square a second at
// the most (docs/GAME2.md "Schutt und Krater im Bild").

use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::zerstoerung::{HausNr, Klasse};

use super::erde::Feld;
use super::haeuser::kaputt::Karte;
use super::haeuser::zellen::ab;
use super::{Welt, KACHEL, X0, Z0};

/// buildings that changed, how long nothing did (µs), between two squares
const HAEUSER: u32 = 12;
const RUHE: u64 = 20_000_000;
const PAUSE: u64 = 1_000_000;

#[derive(Default)]
pub struct Umbau {
    lauf: u32,
    klassen: BTreeMap<HausNr, Klasse>,
    /// squares with changes: how many buildings, since when nothing more came
    offen: BTreeMap<(i32, i32), (u32, u64)>,
    zuletzt: u64,
}

fn km(x: f64, z: f64) -> (i32, i32) {
    (ab((x - X0) / KACHEL), ab((z - Z0) / KACHEL))
}

impl Umbau {
    /// the squares are made with that in them
    pub fn von(&mut self, stand: &(u32, Arc<Karte>)) {
        (self.lauf, self.klassen) = (stand.0, stand.1.iter().filter(|s| s.1.klasse != Klasse::Heil).map(|(n, s)| (*n, s.klasse)).collect());
    }

    /// buildings that look different from above now, as fields for the map; `felder`: where the ground changed
    pub fn neues(&mut self, w: &Welt, stand: &(u32, Arc<Karte>), felder: &[Feld]) -> Vec<Feld> {
        let jetzt = plat::time_us();
        for f in felder {
            let (a, b) = (km(f[0] as f64, f[1] as f64), km(f[2] as f64, f[3] as f64));
            for k in a.1..=b.1 {
                for i in a.0..=b.0 {
                    self.offen.entry((i, k)).or_insert((0, 0)).1 = jetzt;
                }
            }
        }
        if stand.0 == self.lauf {
            return Vec::new();
        }
        // (another game: what was damaged is whole again)
        let vorher = if stand.0 < self.lauf { (core::mem::take(&mut self.klassen), self.lauf = 0).0 } else { BTreeMap::new() };
        let mut aus = Vec::new();
        let mut dazu = |nr: HausNr| {
            let o = &w.l.orte[nr.0 as usize];
            let h = &o.bestand.haeuser[nr.1 as usize];
            let (x, z, r) = ((o.x + h.x) as f64, (o.z + h.z) as f64, h.r as f64 + 1.0);
            let q = self.offen.entry(km(x, z)).or_insert((0, 0));
            *q = (q.0 + 1, jetzt);
            aus.push([ab(x - r), ab(z - r), ab(x + r) + 1, ab(z + r) + 1]);
        };
        for (nr, s) in stand.1.iter().filter(|(_, s)| s.lauf > self.lauf && s.klasse != Klasse::Heil) {
            if self.klassen.insert(*nr, s.klasse) != Some(s.klasse) {
                dazu(*nr);
            }
        }
        for nr in vorher.into_keys().filter(|n| !self.klassen.contains_key(n)) {
            dazu(nr);
        }
        self.lauf = stand.0;
        aus
    }

    /// a square whose turn it is (`sofort`: all of them)
    pub fn dran(&mut self, sofort: bool) -> Vec<(i32, i32)> {
        if self.offen.is_empty() {
            return Vec::new();
        }
        if sofort {
            return core::mem::take(&mut self.offen).into_keys().collect();
        }
        let jetzt = plat::time_us();
        if jetzt < self.zuletzt + PAUSE {
            return Vec::new();
        }
        let n = self.offen.iter().filter(|(_, q)| q.0 >= HAEUSER || jetzt > q.1 + RUHE).max_by_key(|(_, q)| q.0).map(|q| *q.0);
        n.into_iter().inspect(|n| { self.offen.remove(n); self.zuletzt = jetzt; }).collect()
    }

    pub fn wartet(&self) -> usize {
        self.offen.len()
    }
}
