// zerstoerung/mauern -- garden walls, quarry walls, town walls: pieces of four metres, each of 8 x up to 8 tiles, a hole through them, a gap
//
//   stuecke, stueck   the pieces of a stretch of a wall, by the numbers land_boden::stueck gives them too
//   mauer_treffer     a burst at one of them; what stands on nothing falls, what fell lies at its foot
//   form              what stands of one: boxes along it
//
// A town wall is metres of stone: a burst takes one step of a tile's states at most.  A quay's always holds.  Two bits a tile: tile 8 * row + column.

use alloc::vec::Vec;

use landstrich::aufbau::{rauschen, Bauart};
use landstrich::math::sqrt;
use landstrich::typen::{Zaun, Zaunart, P};
use physics::Vec3;

use super::treffer::stufe;
use super::werk::{stoff, WEG};
use super::{hash, Zerstoerung};

pub const SPALTEN: usize = 8;
const LANG: f32 = 4.0;
/// a tile is about so high (m)
const REIHE: f32 = 0.5;

/// a piece: from where to where (the place's frame), how high over the ground, in how many rows of tiles, how thick
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stueck {
    pub a: P,
    pub b: P,
    pub hoch: f32,
    pub reihen: usize,
    pub dick: f32,
    pub art: Bauart,
}

impl Stueck {
    pub fn lang(&self) -> f32 {
        let (x, z) = (self.b.0 - self.a.0, self.b.1 - self.a.1);
        sqrt(x * x + z * z)
    }

    pub fn ort(&self, t: f32) -> P {
        (self.a.0 + (self.b.0 - self.a.0) * t, self.a.1 + (self.b.1 - self.a.1) * t)
    }
}

/// walls of stone that break: how thick, of what
fn mauer(z: &Zaun) -> Option<(f32, Bauart)> {
    match z.art {
        Zaunart::Stadtmauer => Some((1.4, Bauart::Stein)),
        Zaunart::Mauer if z.hoch > 0.5 => Some((0.30, Bauart::Ziegel)),
        Zaunart::Bruchsteinmauer if z.hoch > 0.5 => Some((0.30, Bauart::Stein)),
        _ => None,
    }
}

/// in how many pieces a stretch breaks (0: it does not)
pub fn stuecke(z: &Zaun, q: usize) -> u32 {
    let (Some(_), Some(a), Some(b)) = (mauer(z), z.punkte.get(q), z.punkte.get(q + 1)) else { return 0 };
    let lang = sqrt((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1));
    ((lang / LANG) as u32 + 1).min(255)
}

/// a piece by its number (its stretch << 8, which of the stretch's)
pub fn stueck(z: &Zaun, nr: u32) -> Option<Stueck> {
    let (q, i) = ((nr >> 8) as usize, nr & 255);
    let zahl = stuecke(z, q);
    let (dick, art) = mauer(z).filter(|_| i < zahl)?;
    let (a, b) = (z.punkte[q], z.punkte[q + 1]);
    let an = |i: u32| { let t = i as f32 / zahl as f32; (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t) };
    Some(Stueck { a: an(i), b: an(i + 1), hoch: z.hoch, reihen: ((z.hoch / REIHE + 0.5) as usize).clamp(1, 8), dick, art })
}

/// a tile's state (landstrich::aufbau::Stand as a number)
pub fn kachel(bits: u128, spalte: usize, reihe: usize) -> u8 {
    (bits >> (2 * (SPALTEN * reihe + spalte)) & 3) as u8
}

/// what stands of a piece: from which column to which, from which row to which (the ends not with it)
pub fn form(s: &Stueck, bits: u128) -> Vec<[usize; 4]> {
    let mut da = [[false; SPALTEN]; 8];
    for (j, r) in da.iter_mut().enumerate().take(s.reihen) {
        for (i, d) in r.iter_mut().enumerate() {
            *d = kachel(bits, i, j) != WEG;
        }
    }
    let mut v = Vec::new();
    for j in 0..s.reihen {
        for i in 0..SPALTEN {
            if !da[j][i] {
                continue;
            }
            let e = (i..SPALTEN).find(|m| !da[j][*m]).unwrap_or(SPALTEN);
            let f = (j + 1..s.reihen).find(|q| !da[*q][i..e].iter().all(|d| *d)).unwrap_or(s.reihen);
            da[j..f].iter_mut().for_each(|r| r[i..e].fill(false));
            v.push([i, e, j, f]);
        }
    }
    v
}

impl Zerstoerung {
    /// a burst near a piece of a wall (`null`: the ground at its middle; `ort`: where it burst, in the place's frame) -> it changed, nothing stands any more
    pub fn mauer_treffer(&mut self, nr: (u16, u32, u32), s: &Stueck, mitte: Vec3, ort: [f32; 3], ladung: f32, wurf: u32) -> (bool, bool) {
        let c = crate::munster::kubikwurzel(ladung as f64) as f32;
        let st = stoff(s.art);
        let lang = s.lang().max(0.01);
        let (ux, uz) = ((s.b.0 - s.a.0) / lang, (s.b.1 - s.a.1) / lang);
        let (dx, dz) = (ort[0] - s.a.0, ort[2] - s.a.1);
        let (pu, quer) = (dx * ux + dz * uz, dz * ux - dx * uz);
        let tief = (quer.abs() - 0.5 * s.dick).max(0.0);
        let r = (st.weg * c).max(0.1 * c * c / sqrt(s.dick));
        let weit = (st.schale * c).max(1.25 * r);
        if tief > weit / 0.62 || pu < -weit / 0.62 || pu > lang + weit / 0.62 {
            return (false, false);
        }
        let alt = self.mauern.get(&nr).copied().unwrap_or(0);
        let mut bits = alt;
        let salz = hash(wurf, nr.1, nr.2);
        let (b, h) = (lang / SPALTEN as f32, s.hoch / s.reihen as f32);
        let dick = s.dick > 0.8;
        for j in 0..s.reihen {
            for i in 0..SPALTEN {
                let z = kachel(bits, i, j);
                let (x, y) = ((i as f32 + 0.5) * b, (j as f32 + 0.5) * h);
                let e = sqrt((x - pu) * (x - pu) + (y - ort[1]) * (y - ort[1]) + tief * tief) * (0.62 + 0.76 * rauschen(x, y, 1.3, salz));
                let neu = if dick { if e < r && z < WEG { z + 1 } else { z } } else { stufe(z, e, r, weit, false) };
                let k = 2 * (SPALTEN * j + i);
                bits = bits & !(3 << k) | (neu as u128) << k;
            }
        }
        if bits == alt {
            return (false, false);
        }
        // ---- what has nothing under it, a tile's width beside what has
        for j in 1..s.reihen {
            let unten = |i: usize| kachel(bits, i, j - 1) != WEG;
            let traegt: [bool; SPALTEN] = core::array::from_fn(|i| kachel(bits, i, j) != WEG && unten(i));
            for i in 0..SPALTEN {
                if !traegt[i] && !(i > 0 && traegt[i - 1] && i + 1 < SPALTEN && traegt[i + 1]) {
                    bits |= 3 << (2 * (SPALTEN * j + i));
                }
            }
        }
        // ---- it lies at its foot, away from the burst rather
        let hin = if quer > 0.0 { -1.0 } else { 1.0 };
        let mut leer = true;
        for j in 0..s.reihen {
            for i in 0..SPALTEN {
                leer &= kachel(bits, i, j) == WEG;
                if kachel(bits, i, j) == WEG && kachel(alt, i, j) != WEG {
                    let m = b * h * s.dick * st.dicht;
                    let (x, q) = ((i as f32 + 0.5) * b - 0.5 * lang, hin * (0.3 + 0.35 * (j as f32 + 0.5) * h));
                    self.gefallen += m as f64;
                    self.abladen(mitte.x + (ux * x - uz * q) as f64, mitte.z + (uz * x + ux * q) as f64, m * super::schutt::LOCKER, 1.0, st.art);
                }
            }
        }
        self.mauern.insert(nr, bits);
        self.lauf += 1;
        self.mauern_lauf = self.lauf;
        (true, leer)
    }

    /// what was hit of the walls: a piece (place, wall, its number), its tiles
    pub fn mauern(&self) -> impl Iterator<Item = ((u16, u32, u32), u128)> + '_ {
        self.mauern.iter().map(|(n, b)| (*n, *b))
    }

    pub fn mauer(&self, nr: (u16, u32, u32)) -> Option<u128> {
        self.mauern.get(&nr).copied()
    }

    /// Zerstoerung::lauf when a wall changed last
    pub fn mauern_lauf(&self) -> u32 {
        self.mauern_lauf
    }
}
