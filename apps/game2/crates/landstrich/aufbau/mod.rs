// landstrich/aufbau -- a building taken apart into sheets: its outer walls, inner walls, floors, roofs, chimneys, each a flat grid of tiles with an
// outer layer and a core.  Made when somebody goes in or something hits it, from its wings and its throw alone, the same each time; never kept.
//
//   aufbau, huelle     all of it; its outside alone
//   Aufbau             the sheets, the lines of their grids, what is in each tile, what carries what, the rooms
//   Stand, lies, setze what became of a tile: two bits each
//   kaesten            what stands as few boxes, for the bodies
//   davor              what lies before its walls and is walked and driven on
//   probe_schaden      damage made up from a throw, for checks and pictures
//
// Places are over the building's floor (y) and in the place's own metres (x, z), as Trakt has them.  A sheet's u goes along it, its v up (walls) or away
// from the edge it begins at (floors, roofs); u x v looks out of the house at walls and roofs, up at floors.

pub mod davor;
pub mod fassade;
pub mod grundriss;
pub mod lage;
pub mod moebel;
pub mod raeume;
pub mod tafeln;

use alloc::vec::Vec;

use crate::math::sqrt;
use crate::typen::{Bestand, Fassade, Hausart, Trakt, P};

/// no tile is broader than this (m) as long as the house has fewer than ZUVIEL
pub const KANTE: f32 = 0.5;
pub const ZUVIEL: usize = 24_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Rolle {
    Aussen,
    Innen,
    Decke,
    Dach,
    Kamin,
    Stuetze,
}

/// what a wall is built of: how thick its layers are, how it breaks, how far it carries itself sideways
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Bauart {
    Ziegel,
    Stein,
    Fachwerk,
    Beton,
    Holz,
    Leicht,
    Blech,
    Glasbau,
}

impl Bauart {
    /// its outer layer, its core (m)
    pub fn dick(self) -> [f32; 2] {
        match self {
            Bauart::Ziegel => [0.03, 0.37],
            Bauart::Stein => [0.15, 0.45],
            Bauart::Fachwerk => [0.03, 0.16],
            Bauart::Beton => [0.04, 0.20],
            Bauart::Holz => [0.03, 0.17],
            Bauart::Leicht => [0.02, 0.08],
            Bauart::Blech => [0.02, 0.10],
            Bauart::Glasbau => [0.02, 0.08],
        }
    }

    /// so far (m) a tile hangs on beside one that stands
    pub fn traegt(self) -> f32 {
        match self {
            Bauart::Ziegel => 0.5,
            Bauart::Stein => 0.6,
            Bauart::Fachwerk => 2.5,
            Bauart::Beton => 5.5,
            Bauart::Holz => 4.5,
            Bauart::Leicht => 0.75,
            Bauart::Blech | Bauart::Glasbau => 12.0,
        }
    }
}

/// how a wing's walls are built
pub fn bauart(t: &Trakt, art: Hausart) -> Bauart {
    match t.fassade {
        Fassade::Bruchstein | Fassade::Sandstein => Bauart::Stein,
        Fassade::Fachwerk => Bauart::Fachwerk,
        Fassade::Platte | Fassade::Beton => Bauart::Beton,
        Fassade::Holz | Fassade::Schindeln => Bauart::Holz,
        Fassade::Blech => Bauart::Blech,
        Fassade::Glas => Bauart::Glasbau,
        Fassade::Putz if matches!(art, Hausart::Schuppen | Hausart::Garage) => Bauart::Leicht,
        _ => Bauart::Ziegel,
    }
}

/// what is in a tile as long as nothing happened to it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Fuell {
    Leer,
    Stoff,
    Scheibe,
    Tuer,
    Tor,
}

#[derive(Clone, Copy, Debug)]
pub struct Tafel {
    pub rolle: Rolle,
    pub bauart: Bauart,
    pub trakt: u8,
    pub geschoss: u8,
    /// a corner, the two directions (length 1)
    pub o: [f32; 3],
    pub u: [f32; 3],
    pub v: [f32; 3],
    /// outer layer, core (m); the sheet lies in the outer face
    pub dick: [f32; 2],
    /// its grid's lines in Aufbau::linien (from its corner, m): the first one, how many
    pub x: (u32, u16),
    pub y: (u32, u16),
    /// its first tile in Aufbau::fuell; they lie row by row along u
    pub erste: u32,
}

impl Tafel {
    pub fn nu(&self) -> usize {
        self.x.1 as usize - 1
    }

    pub fn nv(&self) -> usize {
        self.y.1 as usize - 1
    }

    /// a tile's number in the house
    pub fn nr(&self, i: usize, j: usize) -> usize {
        self.erste as usize + j * self.nu() + i
    }

    /// a place of the sheet, so far behind its outer face
    pub fn ort(&self, x: f32, y: f32, tief: f32) -> [f32; 3] {
        let n = self.aussen();
        [0, 1, 2].map(|k| self.o[k] + self.u[k] * x + self.v[k] * y - n[k] * tief)
    }

    /// where its outer face looks
    pub fn aussen(&self) -> [f32; 3] {
        let (u, v) = (self.u, self.v);
        [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
    }

    /// a point in its frame: along u, along v, how far behind its outer face (negative: before it)
    pub fn darin(&self, p: [f32; 3]) -> [f32; 3] {
        let d = [p[0] - self.o[0], p[1] - self.o[1], p[2] - self.o[2]];
        let s = |a: [f32; 3]| d[0] * a[0] + d[1] * a[1] + d[2] * a[2];
        [s(self.u), s(self.v), -s(self.aussen())]
    }
}

/// a flight of stairs: the middle of its foot, which way it goes up, how broad, how long, how high.  hoch 0: a landing.  `glatt`: a ramp without steps (behind a
/// gate that lies lower than the floor)
#[derive(Clone, Copy, Debug)]
pub struct Treppe {
    pub trakt: u8,
    pub geschoss: u8,
    pub fuss: [f32; 3],
    pub hin: P,
    pub breit: f32,
    pub lang: f32,
    pub hoch: f32,
    pub glatt: bool,
}

/// between two flights side by side, a landing at their end: a thin upright sheet from the lower one to the upper one, open for a stride where they begin.  Without it
/// a foot on the lower one catches on the sides of the upper one's steps
#[derive(Clone, Copy, Debug)]
pub struct Wange {
    /// the middle of its thickness where the lower flight begins, the way that one goes up, half its thickness
    pub fuss: [f32; 3],
    pub hin: P,
    pub dick: f32,
    /// its corners: so far along, so high over the floor of the building
    pub ecken: [[f32; 2]; 3],
}

pub fn wangen(treppen: &[Treppe]) -> impl Iterator<Item = Wange> + '_ {
    treppen.windows(3).filter_map(|t| {
        let (a, p, b) = (&t[0], &t[1], &t[2]);
        let gegen = a.hin.0 * b.hin.0 + a.hin.1 * b.hin.1 < -0.9 && a.trakt == b.trakt;
        if !gegen || p.hoch.abs() > 0.01 || a.hoch < 0.1 || b.hoch < 0.1 || (b.fuss[1] - a.fuss[1] - a.hoch).abs() > 0.05 {
            return None;
        }
        // (along the lower one, beside it)
        let (dx, dz) = (b.fuss[0] - a.fuss[0], b.fuss[2] - a.fuss[2]);
        let (s, q) = (dx * a.hin.0 + dz * a.hin.1, dz * a.hin.0 - dx * a.hin.1);
        let spalt = q.abs() - 0.5 * (a.breit + b.breit);
        let (vorn, ende) = ((s - b.lang).max(0.0) + 0.45, a.lang.max(s));
        if !(-0.05..0.5).contains(&spalt) || ende < vorn + 0.3 {
            return None;
        }
        let m = 0.5 * (q + q.signum() * 0.5 * (a.breit - b.breit));
        let (unten, oben) = (a.fuss[1] + a.hoch * vorn / a.lang, b.fuss[1] + b.hoch * (s - vorn) / b.lang);
        Some(Wange { fuss: [a.fuss[0] - a.hin.1 * m, a.fuss[1], a.fuss[2] + a.hin.0 * m], hin: a.hin, dick: 0.5 * spalt.max(0.0) + 0.015, ecken: [[vorn, unten], [ende, b.fuss[1] - 0.05], [vorn, oben - 0.05]] })
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Raumart {
    Flur,
    Treppenhaus,
    Wohnen,
    Schlafen,
    Kueche,
    Bad,
    Dachboden,
    Laden,
    Gastraum,
    Buero,
    Klasse,
    Halle,
    Saal,
    Lager,
    Stall,
    Gewoelbe,
}

/// a room: a box in its wing's frame (Trakt::innen), its floor, its ceiling
#[derive(Clone, Debug)]
pub struct Raum {
    pub art: Raumart,
    pub trakt: u8,
    pub geschoss: u8,
    pub von: P,
    pub bis: P,
    pub unten: f32,
    pub oben: f32,
    /// where somebody would stand in it: at its windows, its door, its stairs, and which way he looks
    pub plaetze: Vec<([f32; 3], P)>,
}

/// a piece of furniture: which (moebel::MOEBEL), its foot's middle, which way it looks, half its size (along its front, up, along `hin`)
#[derive(Clone, Copy, Debug)]
pub struct Moebel {
    pub art: u8,
    pub raum: u16,
    pub ort: [f32; 3],
    pub hin: P,
    pub halb: [f32; 3],
}

/// a door's or a gate's leaf: its sheet, its tiles there (columns, rows: from, to), hinged at the beginning or the end of u.  A gate too far under the floor to
/// drive in has none: it stays shut
#[derive(Clone, Copy, Debug)]
pub struct Tuer {
    pub tafel: u16,
    pub i: (u16, u16),
    pub j: (u16, u16),
    pub am_ende: bool,
    pub tor: bool,
    /// the picture from outside does not have it: the wing had no way in
    pub neu: bool,
}

/// what a wing stands on inside: a rectangle of its plan (Trakt::innen; of a round wing what lies in its circle) is floor at that height, whatever stands on
/// it.  Nothing breaks it.  Where a gate lies lower a ramp is left out of it
#[derive(Clone, Copy, Debug)]
pub struct Sohle {
    pub trakt: u8,
    pub von: P,
    pub bis: P,
    pub oben: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Aufbau {
    pub tafeln: Vec<Tafel>,
    pub linien: Vec<f32>,
    pub fuell: Vec<Fuell>,
    /// a tile of a floor or a roof, the tile under it that carries it
    pub stuetzen: Vec<[u32; 2]>,
    pub treppen: Vec<Treppe>,
    pub raeume: Vec<Raum>,
    pub moebel: Vec<Moebel>,
    pub tueren: Vec<Tuer>,
    pub sohlen: Vec<Sohle>,
}

impl Aufbau {
    /// the lines of a sheet's grid, along u and along v: one more than it has tiles
    pub fn linien_x(&self, t: &Tafel) -> &[f32] {
        &self.linien[t.x.0 as usize..t.x.0 as usize + t.x.1 as usize]
    }

    pub fn linien_y(&self, t: &Tafel) -> &[f32] {
        &self.linien[t.y.0 as usize..t.y.0 as usize + t.y.1 as usize]
    }

    /// a tile's middle in its sheet
    pub fn mitte(&self, t: &Tafel, i: usize, j: usize) -> [f32; 2] {
        let (x, y) = (self.linien_x(t), self.linien_y(t));
        [0.5 * (x[i] + x[i + 1]), 0.5 * (y[j] + y[j + 1])]
    }

    pub fn flaeche(&self, t: &Tafel, i: usize, j: usize) -> f32 {
        let (x, y) = (self.linien_x(t), self.linien_y(t));
        (x[i + 1] - x[i]) * (y[j + 1] - y[j])
    }

    /// the tile at a place of a sheet
    pub fn kachel(&self, t: &Tafel, x: f32, y: f32) -> Option<(usize, usize)> {
        let in_ = |l: &[f32], a: f32| if a < l[0] || a >= l[l.len() - 1] { None } else { Some(l.partition_point(|v| *v <= a) - 1) };
        Some((in_(self.linien_x(t), x)?, in_(self.linien_y(t), y)?))
    }

    /// the sheet a tile belongs to
    pub fn tafel_von(&self, nr: usize) -> usize {
        self.tafeln.partition_point(|t| t.erste as usize <= nr) - 1
    }

    /// a new sheet with its lines, all of it full; its number
    pub fn neu(&mut self, mut t: Tafel, x: &[f32], y: &[f32]) -> usize {
        t.x = (self.linien.len() as u32, x.len() as u16);
        self.linien.extend_from_slice(x);
        t.y = (self.linien.len() as u32, y.len() as u16);
        self.linien.extend_from_slice(y);
        t.erste = self.fuell.len() as u32;
        self.fuell.resize(self.fuell.len() + (x.len() - 1) * (y.len() - 1), Fuell::Stoff);
        self.tafeln.push(t);
        self.tafeln.len() - 1
    }
}

// ---- what became of it

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Stand {
    Ganz = 0,
    /// its outer layer is off
    Schale = 1,
    Riss = 2,
    Weg = 3,
}

/// so many bytes a house's tiles take
pub fn bytes(kacheln: usize) -> usize {
    kacheln.div_ceil(4)
}

pub fn lies(stand: &[u8], nr: usize) -> Stand {
    match stand.get(nr / 4).map_or(0, |b| b >> (nr % 4 * 2) & 3) {
        0 => Stand::Ganz,
        1 => Stand::Schale,
        2 => Stand::Riss,
        _ => Stand::Weg,
    }
}

pub fn setze(stand: &mut [u8], nr: usize, s: Stand) {
    let (b, um) = (&mut stand[nr / 4], nr % 4 * 2);
    *b = *b & !(3 << um) | (s as u8) << um;
}

/// what stands of a sheet as few boxes: rectangles of tiles that lie together
#[derive(Clone, Copy, Debug)]
pub struct Kasten {
    pub tafel: u16,
    /// its middle, its two directions (the third: Tafel::aussen), half its size along them and through the wall
    pub mitte: [f32; 3],
    pub u: [f32; 3],
    pub v: [f32; 3],
    pub halb: [f32; 3],
}

/// `stand`: what became of the tiles (empty: nothing).  Panes, doors and gates are no boxes; `auch` says which others are left out (their numbers)
pub fn kaesten(a: &Aufbau, stand: &[u8], auch: &dyn Fn(usize) -> bool) -> Vec<Kasten> {
    let mut v = Vec::new();
    let mut da: Vec<bool> = Vec::new();
    for n in 0..a.tafeln.len() {
        kaesten_von(a, n, &|k| a.fuell[k] == Fuell::Stoff && lies(stand, k) != Stand::Weg && !auch(k), &mut da, &mut v);
    }
    v
}

/// ... of one sheet, its number `n` (`steht`: which tiles are solid, whatever is in them; `da`: room to work in)
pub fn kaesten_von(a: &Aufbau, n: usize, steht: &dyn Fn(usize) -> bool, da: &mut Vec<bool>, v: &mut Vec<Kasten>) {
    let t = &a.tafeln[n];
    let (nu, nv) = (t.nu(), t.nv());
    let (lx, ly) = (a.linien_x(t), a.linien_y(t));
    da.clear();
    da.extend((0..nu * nv).map(|k| steht(k + t.erste as usize)));
    let dick = t.dick[0] + t.dick[1];
    for j in 0..nv {
        let mut i = 0;
        while i < nu {
            if !da[j * nu + i] {
                i += 1;
                continue;
            }
            let e = (i..nu).find(|m| !da[j * nu + m]).unwrap_or(nu);
            let f = (j + 1..nv).find(|q| !(i..e).all(|m| da[q * nu + m])).unwrap_or(nv);
            for q in j..f {
                da[q * nu + i..q * nu + e].fill(false);
            }
            let mitte = t.ort(0.5 * (lx[i] + lx[e]), 0.5 * (ly[j] + ly[f]), 0.5 * dick);
            v.push(Kasten { tafel: n as u16, mitte, u: t.u, v: t.v, halb: [0.5 * (lx[e] - lx[i]), 0.5 * (ly[f] - ly[j]), 0.5 * dick] });
            i = e;
        }
    }
}

/// even noise 0 .. 1 over a sheet, a wave so long (m)
pub fn rauschen(x: f32, y: f32, je: f32, salz: u32) -> f32 {
    let wurf = |i: u32, k: u32| {
        let mut h = salz ^ i.wrapping_mul(0x9E37_79B9) ^ k.wrapping_mul(0x85EB_CA6B);
        h = (h ^ h >> 15).wrapping_mul(0xC2B2_AE35);
        h = (h ^ h >> 13).wrapping_mul(0x27D4_EB2F);
        ((h ^ h >> 16) & 0xFF_FFFF) as f32 / 16_777_216.0
    };
    let (x, y) = (x / je + 4096.0, y / je + 4096.0);
    // (anywhere in the land: places west and north of its middle too)
    let ab = |v: f32| { let i = v as i32; if i as f32 > v { i - 1 } else { i } };
    let (i, k) = (ab(x), ab(y));
    let glatt = |t: f32| t * t * (3.0 - 2.0 * t);
    let (a, b) = (glatt(x - i as f32), glatt(y - k as f32));
    let (i, k) = (i as u32, k as u32);
    let (rechts, vorn) = (i.wrapping_add(1), k.wrapping_add(1));
    let o = wurf(i, k) + (wurf(rechts, k) - wurf(i, k)) * a;
    let u = wurf(i, vorn) + (wurf(rechts, vorn) - wurf(i, vorn)) * a;
    o + (u - o) * b
}

/// all of a building
pub fn aufbau(b: &Bestand, haus: usize) -> Aufbau {
    tafeln::zerlegen(b, haus, true, true)
}

/// ... without what stands in its rooms and what they are for (no Aufbau::raeume, no moebel): the same sheets, tiles, stairs, doors in half the time,
/// for who asks only what stands
pub fn leer(b: &Bestand, haus: usize) -> Aufbau {
    tafeln::zerlegen(b, haus, true, false)
}

/// its outside alone: walls and roofs, for what hits it.  They are the first sheets of `aufbau`, their tiles have the same numbers
pub fn huelle(b: &Bestand, haus: usize) -> Aufbau {
    tafeln::zerlegen(b, haus, false, false)
}

/// holes with worn edges at made up places, `wieviel` 0 .. 1 of the house gone: two bits a tile.  Nothing asks here whether what is left would stand
pub fn probe_schaden(a: &Aufbau, salz: u32, wieviel: f32) -> Vec<u8> {
    let mut stand = alloc::vec![0u8; bytes(a.fuell.len())];
    let hoch = a.tafeln.iter().map(|t| t.o[1] + t.v[1] * a.linien_y(t).last().copied().unwrap_or(0.0)).fold(1.0, f32::max);
    for (n, t) in a.tafeln.iter().enumerate() {
        for j in 0..t.nv() {
            for i in 0..t.nu() {
                let m = a.mitte(t, i, j);
                let p = t.ort(m[0], m[1], 0.0);
                // (one field through all sheets, so a hole goes through walls, floors and roof at one place; more of it high up)
                let grob = 0.5 * (rauschen(p[0] + 0.37 * p[1], p[2], 6.5, salz) + rauschen(p[2] - 0.41 * p[1], p[1] + 0.3 * p[0], 5.0, salz ^ 0x51));
                let fein = rauschen(m[0], m[1], 1.3, salz ^ n as u32) - 0.5;
                let w = grob + 0.16 * fein + 0.22 * (p[1] / hoch - 0.5);
                let ab = 1.0 - 0.95 * sqrt(wieviel.clamp(0.0, 1.0));
                let s = if w > ab { Stand::Weg } else if w > ab - 0.05 { Stand::Riss } else if w > ab - 0.11 { Stand::Schale } else { Stand::Ganz };
                if wieviel > 0.0 && s != Stand::Ganz {
                    setze(&mut stand, t.nr(i, j), s);
                }
            }
        }
    }
    stand
}
