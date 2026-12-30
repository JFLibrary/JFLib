// landstrich/aufbau/lage -- how the buildings of a place stand on their ground: each one's floor, the lowest ground under it, who stands close by, the sills
// of its gates.  Worked out once the land is there (the game's own ground knows the airfields too: game2_core land_boden.rs `lagen`), never kept on the disk.
//
//   Lagen::neu        for a place, from the ground's height
//   Lagen::davor      what stands before a place of a wing's wall
//
// Without it (a land nobody worked it out for) every building stands on level ground at 0 and has no neighbours.

use alloc::vec::Vec;

use super::fassade::{hoehe, Plan};
use crate::ablage::{Ablage, Quelle};
use crate::kirchenbau::wand;
use crate::typen::{merkmal, Bestand, Trakt};

#[derive(Clone, Copy, Debug)]
struct Lage {
    /// its floor, its foot in the ground (over the region's zero)
    null: f32,
    tief: f32,
    /// its part of Lagen::nachbarn, of Lagen::schwellen
    nachbarn: (u32, u16),
    schwellen: (u32, u16),
}

#[derive(Clone, Debug, Default)]
pub struct Lagen {
    haeuser: Vec<Lage>,
    /// houses near enough to stand before a wall
    nachbarn: Vec<u32>,
    /// gate by gate, wing by wing: its sill over the region's zero, how long the drive up to it is
    schwellen: Vec<(f32, f32)>,
}

/// (nothing of it is kept: whoever reads a land works it out again)
impl Ablage for Lagen {
    fn ablegen(&self, _: &mut Vec<u8>) {}

    fn holen(_: &mut Quelle) -> Option<Self> {
        Some(Lagen::default())
    }
}

/// so far before a wall something is looked for (m)
const WEIT: f32 = 2.2;

impl Lagen {
    /// `boden`: the land's height at a place (about the place's middle), `fest`: the same with the streets' surfaces on it
    pub fn neu(b: &Bestand, boden: &dyn Fn(f32, f32) -> f32, fest: &dyn Fn(f32, f32) -> f32) -> Lagen {
        let mut l = Lagen { haeuser: Vec::with_capacity(b.haeuser.len()), ..Lagen::default() };
        // ---- each one's floor: a hand over the highest ground under its corners
        for h in &b.haeuser {
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for t in b.teile(h) {
                for (p, q) in [(0.0, 0.0), (1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                    let e = t.ecke(p, q);
                    let y = boden(e.0, e.1);
                    (lo, hi) = (lo.min(y), hi.max(y));
                }
            }
            if lo > hi {
                let y = boden(h.x, h.z);
                (lo, hi) = (y, y);
            }
            l.haeuser.push(Lage { null: hi + 0.15, tief: lo - 0.6, nachbarn: (0, 0), schwellen: (0, 0) });
        }
        // ---- the sills of its gates
        for (n, h) in b.haeuser.iter().enumerate() {
            let (ab, teile) = (l.schwellen.len(), b.teile(h));
            for (i, t) in teile.iter().enumerate().filter(|t| t.1.hat(merkmal::TORE)) {
                let (p, w) = (Plan::von(h, teile, i), wand(t, 0));
                if !p.hat_tore(w.halb) {
                    continue;
                }
                let (zahl, halb, _) = p.tormass(w.halb);
                let y0 = l.haeuser[n].null + t.ab;
                l.schwellen.extend((0..zahl).map(|k| p.torschwelle(Plan::tor(w.halb, k, zahl), halb, y0, &|a, weit| { let q = w.ort(a, weit); fest(q.0, q.1) })));
            }
            l.haeuser[n].schwellen = (ab as u32, (l.schwellen.len() - ab) as u16);
        }
        // ---- who stands close by: from the west to the east
        let mut reihe: Vec<u32> = (0..b.haeuser.len() as u32).collect();
        let links = |n: u32| { let h = &b.haeuser[n as usize]; h.x - h.r };
        reihe.sort_unstable_by(|p, q| links(*p).total_cmp(&links(*q)).then(p.cmp(q)));
        let mut paare: Vec<(u32, u32)> = Vec::new();
        for (k, &p) in reihe.iter().enumerate() {
            let h = &b.haeuser[p as usize];
            for &q in reihe[k + 1..].iter().take_while(|q| links(**q) < h.x + h.r + WEIT) {
                let g = &b.haeuser[q as usize];
                let (dx, dz, r) = (g.x - h.x, g.z - h.z, g.r + h.r + WEIT);
                if dx * dx + dz * dz < r * r {
                    paare.extend([(p, q), (q, p)]);
                }
            }
        }
        paare.sort_unstable();
        for w in paare.chunk_by(|a, b| a.0 == b.0) {
            l.haeuser[w[0].0 as usize].nachbarn = (l.nachbarn.len() as u32, w.len() as u16);
            l.nachbarn.extend(w.iter().map(|q| q.1));
        }
        l
    }

    /// nobody worked it out
    pub fn leer(&self) -> bool {
        self.haeuser.is_empty()
    }

    /// a building's floor over the region's zero
    pub fn null(&self, haus: usize) -> f32 {
        self.haeuser.get(haus).map_or(0.0, |l| l.null)
    }

    /// its foot in the ground
    pub fn tief(&self, haus: usize) -> f32 {
        self.haeuser.get(haus).map_or(-0.6, |l| l.tief)
    }

    /// the buildings close by
    pub fn nachbarn(&self, haus: usize) -> &[u32] {
        self.haeuser.get(haus).map_or(&[], |l| &self.nachbarn[l.nachbarn.0 as usize..l.nachbarn.0 as usize + l.nachbarn.1 as usize])
    }

    /// the sills of its gates, gate by gate, wing by wing: over the region's zero, how long the drive before it is
    pub fn schwellen(&self, haus: usize) -> &[(f32, f32)] {
        self.haeuser.get(haus).map_or(&[], |l| &self.schwellen[l.schwellen.0 as usize..l.schwellen.0 as usize + l.schwellen.1 as usize])
    }
}

/// does a wing stand over a place of the plan, a finger round it too
pub fn deckt(t: &Trakt, x: f32, z: f32) -> bool {
    let (u, v) = t.innen(x, z);
    u.abs() < 0.5 * t.breit + 0.04 && v.abs() < 0.5 * t.tief + 0.04
}

/// how high another wing, another building stands over a place, up to its eaves (over the region's zero; f32::MIN: nothing does)
pub fn davor(b: &Bestand, haus: usize, trakt: usize, x: f32, z: f32) -> f32 {
    hoechstes(b, core::iter::once(haus).chain(nebenan(b, haus)), (haus, trakt), x, z)
}

/// the same for other buildings alone
pub fn fremdes(b: &Bestand, haus: usize, x: f32, z: f32) -> f32 {
    hoechstes(b, nebenan(b, haus), (haus, usize::MAX), x, z)
}

fn nebenan(b: &Bestand, haus: usize) -> impl Iterator<Item = usize> + '_ {
    b.lage.nachbarn(haus).iter().map(|n| *n as usize)
}

fn hoechstes(b: &Bestand, haeuser: impl Iterator<Item = usize>, (haus, trakt): (usize, usize), x: f32, z: f32) -> f32 {
    let mut hoch = f32::MIN;
    for h in haeuser {
        for (i, t) in b.teile(&b.haeuser[h]).iter().enumerate() {
            if h == haus && i == trakt || t.ab > 0.05 || !deckt(t, x, z) {
                continue;
            }
            hoch = hoch.max(b.lage.null(h) + t.geschosse as f32 * hoehe(t));
        }
    }
    hoch
}
