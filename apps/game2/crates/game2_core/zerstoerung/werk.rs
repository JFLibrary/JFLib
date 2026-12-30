// zerstoerung/werk -- one building in work: its sheets, a byte a tile of what became of them, where its frame lies in the region
//
//   Stoff     how a kind of wall breaks: how near a burst takes a tile, how much further it takes its outer layer, what a hull needs to go through
//   Werk      the building; made anew from the region whenever it is asked for and not at hand
//   wand      where a place lies about a wing: how far inside it is
//
// A Werk is worked with, a Schaden is kept: packen and mit go from the one to the other.

use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use alloc::vec::Vec;

use landstrich::aufbau::tafeln::Gestalt;
use landstrich::aufbau::{self, Aufbau, Bauart, Fuell, Rolle};
use landstrich::math::sqrt;
use landstrich::typen::{merkmal, Trakt, P};
use physics::Vec3;

use super::auflage::Schuttart;
use super::{HausNr, Klasse, Schaden};
use crate::flugplatz::Land;
use crate::munster::fern;

pub(super) const GANZ: u8 = 0;
pub(super) const SCHALE: u8 = 1;
pub(crate) const RISS: u8 = 2;
pub(crate) const WEG: u8 = 3;

/// how a kind of wall breaks; reaches in cube roots of the charge (kg)
#[derive(Clone, Copy, Debug)]
pub struct Stoff {
    /// nearer than this a tile is gone, nearer than this its outer layer is
    pub weg: f32,
    pub schale: f32,
    /// so much further in a closed room
    pub innen: f32,
    /// what a hull needs to push it over (J/m³)
    pub rammen: f32,
    /// only what is armoured gets through
    pub schwer: bool,
    /// it burns
    pub brennt: bool,
    /// what lies there afterwards, how much of a tile's volume is solid
    pub art: Schuttart,
    pub dicht: f32,
}

pub fn stoff(b: Bauart) -> Stoff {
    let s = |weg, schale, innen, rammen, schwer, brennt, art, dicht| Stoff { weg, schale, innen, rammen, schwer, brennt, art, dicht };
    match b {
        Bauart::Ziegel => s(0.85, 1.6, 1.45, 170.0e3, true, false, Schuttart::Ziegel, 1.0),
        Bauart::Stein => s(0.75, 1.4, 1.35, 240.0e3, true, false, Schuttart::Stein, 1.0),
        Bauart::Fachwerk => s(1.0, 1.8, 1.8, 120.0e3, true, true, Schuttart::Ziegel, 0.9),
        Bauart::Beton => s(0.60, 1.2, 1.2, 700.0e3, true, false, Schuttart::Beton, 1.0),
        Bauart::Holz => s(1.10, 1.9, 1.9, 40.0e3, false, true, Schuttart::Holz, 0.45),
        Bauart::Leicht => s(1.7, 2.4, 1.9, 20.0e3, false, true, Schuttart::Ziegel, 0.8),
        Bauart::Blech => s(1.4, 2.2, 1.9, 20.0e3, false, false, Schuttart::Blech, 0.2),
        Bauart::Glasbau => s(1.4, 2.2, 1.9, 20.0e3, false, false, Schuttart::Blech, 0.3),
    }
}

/// what a sheet has beside landstrich::aufbau::Tafel
#[derive(Clone, Copy, Debug)]
pub(super) struct Blatt {
    /// its box
    pub lo: [f32; 3],
    pub hi: [f32; 3],
    /// so far (m) a tile hangs on beside one that stands: its kind's, further where the building has a wider span
    pub weit: f32,
    /// its foot stands on the ground
    pub grund: bool,
    /// its part of Werk::traeger
    pub von: u32,
    pub bis: u32,
}

#[derive(Clone, Debug)]
pub struct Werk {
    pub nr: HausNr,
    pub a: Aufbau,
    /// a tile's state (landstrich::aufbau::Stand as a number)
    pub stand: Vec<u8>,
    /// where its frame's zero lies: the place's middle, the building's floor; the lowest ground under it, over that
    pub null: Vec3,
    pub tief: f32,
    pub trakte: Vec<Trakt>,
    /// the middle of the circle round it
    pub mitte: P,
    pub(super) blatt: Vec<Blatt>,
    /// a tile (sorted), what carries it: a tile, BODEN (tragwerk::Gruendung)
    pub(super) traeger: Vec<[u32; 2]>,
    pub(super) reihe: Vec<u16>,
    pub(super) gegruendet: bool,
    /// (while that is worked out: its damage does not count)
    pub(super) heil: bool,
    /// what has come to lie on a floor so far (m³ by blocks of tiles: the first one's number)
    pub(super) last: BTreeMap<u32, f32>,
    /// changed since it was packed; the tick it was wanted last
    pub(super) neu: bool,
    pub(super) zuletzt: u64,
}

/// the ground under a building as its bodies and its picture have it: the lowest its walls go, its floor
pub fn hausgrund(land: Land, nr: HausNr) -> [f64; 2] {
    let o = &land.0.orte[nr.0 as usize];
    // (worked out once the land is there: land_boden::lagen)
    if !o.bestand.lage.leer() {
        return [o.bestand.lage.tief(nr.1 as usize) as f64, o.bestand.lage.null(nr.1 as usize) as f64];
    }
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for t in o.bestand.teile(&o.bestand.haeuser[nr.1 as usize]) {
        for (p, q) in [(0.0, 0.0), (1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            let e = t.ecke(p, q);
            let y = fern(Some(land), (o.x + e.0) as f64, (o.z + e.1) as f64);
            (lo, hi) = (lo.min(y), hi.max(y));
        }
    }
    if lo > hi { [0.0, 0.0] } else { [lo - 0.6, hi + 0.15] }
}

/// buildings that take damage: all that have sheets, castles in ruins and what is just being built too; not a bare slab on the ground
pub fn bricht(land: Land, nr: HausNr) -> bool {
    let o = &land.0.orte[nr.0 as usize];
    let h = &o.bestand.haeuser[nr.1 as usize];
    let t = o.bestand.teile(h);
    (0..t.len()).any(|i| !matches!(aufbau::tafeln::gestalt(h, t, i), Gestalt::Fehlt | Gestalt::Rohbau(landstrich::rohbau::Stand::Sohle)))
}

/// how far a place lies inside a wing's walls (below 0: outside of them), whatever its height
pub fn wand(t: &Trakt, x: f32, z: f32) -> f32 {
    let (u, v) = t.innen(x, z);
    if t.hat(merkmal::RUND) { 0.5 * t.breit - sqrt(u * u + v * v) } else { (0.5 * t.breit - u.abs()).min(0.5 * t.tief - v.abs()) }
}

/// a floor, a roof: it lies on something
pub(super) fn liegt(r: Rolle) -> bool {
    matches!(r, Rolle::Decke | Rolle::Dach)
}

impl Werk {
    pub fn neu(land: Land, nr: HausNr) -> Werk {
        Werk::aus(land, nr, aufbau::aufbau(&land.0.orte[nr.0 as usize].bestand, nr.1 as usize))
    }

    fn aus(land: Land, nr: HausNr, a: Aufbau) -> Werk {
        let o = &land.0.orte[nr.0 as usize];
        let [lo, null] = hausgrund(land, nr);
        let blatt = a.tafeln.iter().map(|t| {
            let (lx, ly) = (a.linien_x(t), a.linien_y(t));
            let (x, y) = (lx[lx.len() - 1], ly[ly.len() - 1]);
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for (p, q) in [(0.0, 0.0), (x, 0.0), (0.0, y), (x, y)] {
                for tief in [0.0, t.dick[0] + t.dick[1]] {
                    let e = t.ort(p, q, tief);
                    for k in 0..3 {
                        (lo[k], hi[k]) = (lo[k].min(e[k]), hi[k].max(e[k]));
                    }
                }
            }
            Blatt { lo, hi, weit: t.bauart.traegt(), grund: !liegt(t.rolle) && t.o[1] < 0.35, von: 0, bis: 0 }
        }).collect();
        Werk {
            nr,
            stand: alloc::vec![GANZ; a.fuell.len()],
            null: Vec3::new(o.x as f64, null, o.z as f64),
            tief: (lo - null) as f32,
            trakte: o.bestand.teile(&o.bestand.haeuser[nr.1 as usize]).to_vec(),
            mitte: { let h = &o.bestand.haeuser[nr.1 as usize]; (h.x, h.z) },
            blatt,
            a,
            traeger: Vec::new(),
            reihe: Vec::new(),
            gegruendet: false,
            heil: false,
            last: BTreeMap::new(),
            neu: false,
            zuletzt: 0,
        }
    }

    /// ... with the damage it has
    pub fn mit(land: Land, nr: HausNr, s: Option<&Schaden>) -> Werk {
        Werk::neu(land, nr).kaputt(s)
    }

    /// ... with the damage it has, without its furniture (aufbau::leer): the rules ask for no more
    pub(super) fn leer(land: Land, nr: HausNr, s: Option<&Schaden>) -> Werk {
        Werk::aus(land, nr, aufbau::leer(&land.0.orte[nr.0 as usize].bestand, nr.1 as usize)).kaputt(s)
    }

    fn kaputt(self, s: Option<&Schaden>) -> Werk {
        let mut w = self;
        if let Some(s) = s {
            for (n, z) in w.stand.iter_mut().enumerate() {
                *z = aufbau::lies(&s.stand, n) as u8;
            }
            super::treffer::scheiben(&w.a, w.mitte, &s.fern, &mut w.stand);
        }
        w
    }

    /// a place of the region in the building's frame, and back
    pub fn hinein(&self, p: Vec3) -> [f32; 3] {
        [(p.x - self.null.x) as f32, (p.y - self.null.y) as f32, (p.z - self.null.z) as f32]
    }

    pub fn hinaus(&self, p: [f32; 3]) -> Vec3 {
        self.null + Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64)
    }

    /// a tile that stands and is no opening
    #[inline]
    pub fn steht(&self, n: usize) -> bool {
        self.a.fuell[n] == Fuell::Stoff && (self.stand[n] != WEG || self.heil)
    }

    /// is a place in one of its rooms: between walls, under the roof
    pub fn im_raum(&self, p: [f32; 3]) -> bool {
        self.trakte.iter().any(|t| p[1] > t.ab - 0.1 && p[1] < t.traufe() + 0.35 * t.dachhoch && wand(t, p[0], p[2]) > 0.1)
    }

    pub fn volumen(&self, t: &aufbau::Tafel, i: usize, j: usize) -> f32 {
        self.a.flaeche(t, i, j) * (t.dick[0] + t.dick[1]) * stoff(t.bauart).dicht
    }

    /// two bits a tile
    pub fn packen(&self) -> Arc<[u8]> {
        self.stand.chunks(4).map(|c| c.iter().enumerate().fold(0, |b, (k, z)| b | z << (2 * k))).collect()
    }

    /// what is left of it as one sees it from afar; how high its parts are over its floor, by quarters (Schaden::hoch)
    pub fn klasse(&self) -> (Klasse, [f32; 4]) {
        let (mut wand, mut wand_da, mut dach, mut dach_da, mut loch) = (0u32, 0u32, 0u32, 0u32, false);
        let mut hoch = [0.0f32; 4];
        let vorn = self.trakte.first().map_or((0.0, 1.0), |t| t.hin);
        let m = [self.mitte.0, self.mitte.1];
        for t in &self.a.tafeln {
            let (nu, nv) = (t.nu(), t.nv());
            let (lx, ly) = (self.a.linien_x(t), self.a.linien_y(t));
            for j in 0..nv {
                for i in 0..nu {
                    let n = t.nr(i, j);
                    if self.a.fuell[n] != Fuell::Stoff {
                        continue;
                    }
                    let da = self.stand[n] != WEG;
                    loch |= !da;
                    match t.rolle {
                        Rolle::Aussen | Rolle::Stuetze => (wand, wand_da) = (wand + 1, wand_da + u32::from(da)),
                        Rolle::Dach => (dach, dach_da) = (dach + 1, dach_da + u32::from(da)),
                        _ => {}
                    }
                    // (every other tile is enough for how high it is)
                    if da && (i + j) % 2 == 0 {
                        let (a, b) = (0.5 * (lx[i] + lx[i + 1]), ly[j + 1]);
                        let p = [t.o[0] + t.u[0] * a + t.v[0] * b - m[0], t.o[1] + t.v[1] * b, t.o[2] + t.u[2] * a + t.v[2] * b - m[1]];
                        let k = viertel(vorn, p[0], p[2]);
                        hoch[k] = hoch[k].max(p[1]);
                    }
                }
            }
        }
        let k = if wand > 0 && 100 * wand_da < 24 * wand {
            Klasse::Stumpf
        } else if dach > 0 && 100 * dach_da < 45 * dach {
            Klasse::DachWeg
        } else if loch {
            Klasse::Loecher
        } else {
            Klasse::Heil
        };
        (k, hoch)
    }
}

/// which of its quarters a place lies in, about its middle: front right, front left, back right, back left (right as one looks at its front)
pub fn viertel(vorn: P, x: f32, z: f32) -> usize {
    let (rechts, front) = (z * vorn.0 - x * vorn.1, x * vorn.0 + z * vorn.1);
    usize::from(rechts < 0.0) + 2 * usize::from(front < 0.0)
}
