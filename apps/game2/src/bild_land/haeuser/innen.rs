// bild_land/haeuser/innen -- a building from inside: the inner faces of its walls with paint or paper, partitions, floors and ceilings, stairs, the frames of
// its windows.  Drawn where one can look in: a building somebody goes into, one that is broken open (truemmer.rs).
//
//   Licht      how much of the sky a place in the building sees: rooms are as dark as their windows are small, bright where the roof is gone.  A face takes it
//              from its corners (farben::innen: each colour runs from dark to bright)
//   Raumbild   a building's rooms: which colour where
//   waende, decken, treppen, fenster   its parts

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use landstrich::aufbau::{Bauart, Fuell, Raumart, Rolle, Tafel};
use landstrich::typen::merkmal;

use super::bruch::Lage;
use super::durchgang::{doppelt, Innenraum, Loch};
use super::farben::{self, raum as f};
use super::form::{mal, minus, plus, punkt, wuerfel, Bauplatz, Muster, V};
use super::schnitt::{ohne, schnittmenge, Blaetter, Blatt, Bogen, Feld, Riss, P2};
use super::stoffe::{GLATT, RAUM, RAUMBETON, RAUMBRETT, RAUMFLIESE};

/// how bright it is somewhere in a building
pub struct Licht<'a> {
    bl: &'a Blaetter<'a>,
    /// (what was asked already: by half metres)
    da: BTreeMap<[i16; 4], f32>,
    /// a lamp burns: at least so bright
    pub lampe: f32,
}

/// where it looks for the sky, how much each counts
const BLICKE: [([f32; 3], f32); 11] = [
    ([0.05, 1.0, 0.03], 2.0), ([0.62, 0.78, 0.0], 1.0), ([-0.62, 0.78, 0.05], 1.0), ([0.05, 0.78, 0.62], 1.0), ([-0.05, 0.78, -0.62], 1.0),
    ([0.90, 0.22, 0.38], 0.8), ([-0.38, 0.22, 0.90], 0.8), ([-0.90, 0.22, -0.38], 0.8), ([0.38, 0.22, -0.90], 0.8), ([0.71, 0.05, -0.71], 0.6), ([-0.71, 0.05, 0.71], 0.6),
];

impl<'a> Licht<'a> {
    pub fn neu(bl: &'a Blaetter<'a>) -> Licht<'a> {
        Licht { bl, da: BTreeMap::new(), lampe: 0.0 }
    }

    /// at a place of the picture before a face that looks to n: 0 .. 1
    pub fn an(&mut self, p: V, n: V) -> f32 {
        let q = [0, 1, 2].map(|k| p[k] + n[k] * 0.30);
        let z = |v: f32| (v * 1.6 + 8000.5) as i32 as i16;
        let seite = (n[0] > 0.4) as i16 | ((n[0] < -0.4) as i16) << 1 | ((n[2] > 0.4) as i16) << 2 | ((n[2] < -0.4) as i16) << 3 | ((n[1] < -0.4) as i16) << 4;
        let nr = [z(q[0]), z(q[1]), z(q[2]), seite];
        if let Some(h) = self.da.get(&nr) {
            return h.max(self.lampe);
        }
        let (mut summe, mut alle) = (0.0f32, 0.0f32);
        for (d, g) in BLICKE {
            // (what lies behind the face does not count)
            let c = punkt(d, n);
            if c < -0.25 {
                continue;
            }
            alle += g;
            summe += g * self.frei(q, d);
        }
        let h = landstrich::math::sqrt((summe / alle.max(0.1)).min(1.0));
        self.da.insert(nr, h);
        h.max(self.lampe)
    }

    /// does the sky come in along d: through what is gone, less through a pane
    fn frei(&self, p: V, d: V) -> f32 {
        let mut offen = 1.0f32;
        for b in &self.bl.v {
            let nd = punkt(b.e.n, d);
            if nd.abs() < 0.02 {
                continue;
            }
            let t = punkt(minus(b.e.o, p), b.e.n) / nd;
            if t < 0.02 {
                continue;
            }
            let q = minus(plus(p, d.map(|v| v * t)), b.e.o);
            let (x, y) = (punkt(q, b.e.u), punkt(q, b.e.v));
            if x < 0.0 || y < 0.0 || x >= b.l[0] || y >= b.l[1] {
                continue;
            }
            let i = (b.kern.x.partition_point(|v| *v <= x) - 1).min(b.kern.nu - 1);
            let j = (b.kern.y.partition_point(|v| *v <= y) - 1).min(b.kern.nv - 1);
            let nr = b.t.nr(i, j);
            match self.bl.w.a.fuell[nr] {
                Fuell::Stoff if self.bl.w.stand[nr] < super::schnitt::WEG => {
                    // (tiles off, rafters there)
                    if b.t.rolle == Rolle::Dach && self.bl.w.stand[nr] == super::schnitt::SCHALE { offen *= 0.7 } else { return 0.0 }
                }
                Fuell::Scheibe if self.bl.w.stand[nr] < super::schnitt::RISS => offen *= 0.65,
                Fuell::Tuer | Fuell::Tor if self.bl.w.stand[nr] < super::schnitt::RISS => return 0.0,
                _ => {}
            }
        }
        // (one that looks flat sees the houses over there)
        if d[1] < 0.3 { 0.75 * offen } else { offen }
    }
}

/// a room without a window: what comes in from the next ones
const GRUND: f32 = 0.36;

/// one kind of paint on a wall: over the dado, under it
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Anstrich {
    oben: u8,
    unten: u8,
    /// how high the lower one goes (cm over the floor)
    hoch: u8,
    /// paper: 0 none, 1 narrow stripes, 2 broad ones with a line beside each; their colour
    muster: u8,
    streifen: u8,
}

pub struct Raumbild<'a> {
    pub bl: &'a Blaetter<'a>,
    pub licht: Licht<'a>,
    /// it burnt
    pub brand: bool,
    /// ... down to this height (y of the picture)
    pub brand_ab: f32,
    pub salz: u32,
    /// a door its front did not have is of old boards
    pub alt: bool,
    /// flats and houses have paper on their walls
    papier: bool,
    /// its floors' upper sides, how thick they are: by wings (y of the picture)
    boeden: Vec<(u8, f32, f32)>,
    /// how bright each room is even in its corners: by its windows, by what is broken open
    grundlicht: BTreeMap<u32, f32>,
}

impl<'a> Raumbild<'a> {
    pub fn neu(bl: &'a Blaetter<'a>, brand: bool) -> Raumbild<'a> {
        let mut boeden: Vec<(u8, f32, f32)> = Vec::new();
        for b in bl.v.iter().filter(|b| b.t.rolle == Rolle::Decke && b.e.n[1] > 0.9) {
            if !boeden.iter().any(|q| q.0 == b.t.trakt && (q.1 - b.e.o[1]).abs() < 0.05) {
                boeden.push((b.t.trakt, b.e.o[1], b.t.dick[0] + b.t.dick[1]));
            }
        }
        boeden.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let mut r = Raumbild { bl, licht: Licht::neu(bl), brand, brand_ab: f32::MIN, salz: bl.w.nr.1.wrapping_mul(0x9E37_79B9) ^ bl.w.nr.0 as u32, alt: false, papier: !bl.v.iter().any(|b| matches!(b.t.bauart, Bauart::Blech | Bauart::Glasbau)), boeden, grundlicht: BTreeMap::new() };
        r.beleuchten();
        r
    }

    /// which room a place of the picture lies in (a number that is the same all over it), what it is
    fn raum(&self, trakt: u8, p: V) -> (u32, Option<Raumart>) {
        let w = self.bl.w;
        let q = minus(p, self.bl.null);
        for (n, r) in w.a.raeume.iter().enumerate() {
            let t = &w.trakte[r.trakt as usize];
            let (a, b) = t.innen(q[0], q[2]);
            if a > r.von.0 - 0.1 && a < r.bis.0 + 0.1 && b > r.von.1 - 0.1 && b < r.bis.1 + 0.1 && q[1] > r.unten - 0.2 && q[1] < r.oben + 0.3 {
                return (n as u32 + 1, Some(r.art));
            }
        }
        // (a bay, a stair's tower without rooms of its own: it is part of the room it opens into)
        // (a round wing: its rooms are squares of its plan)
        let rund = w.trakte.get(trakt as usize).is_some_and(|t| t.hat(merkmal::RUND));
        if rund || !w.a.raeume.iter().any(|r| r.trakt == trakt) {
            let weit = |r: &landstrich::aufbau::Raum| {
                let (a, b) = w.trakte[r.trakt as usize].innen(q[0], q[2]);
                (r.von.0 - a).max(a - r.bis.0).max(0.0) + (r.von.1 - b).max(b - r.bis.1).max(0.0)
            };
            let nah = w.a.raeume.iter().enumerate().filter(|(_, r)| q[1] > r.unten - 0.2 && q[1] < r.oben + 0.3 && r.art != Raumart::Dachboden && (!rund || r.trakt == trakt || !w.a.raeume.iter().any(|r| r.trakt == trakt))).map(|(n, r)| (weit(r), n)).min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, n)) = nah.filter(|n| n.0 < 3.5) {
                return (n as u32 + 1, Some(w.a.raeume[n].art));
            }
        }
        let t = &w.trakte[(trakt as usize).min(w.trakte.len() - 1)];
        // (without a plan: a storey)
        let g = ((q[1] - t.ab) / t.hoch.max(1.0)) as u32;
        (0x1000 + trakt as u32 * 64 + g, None)
    }

    fn anstrich(&self, (nr, art): (u32, Option<Raumart>)) -> Anstrich {
        let w = |k: u32| wuerfel(self.salz ^ nr.wrapping_mul(0x51_7CC1), k);
        let eins = |v: &[u8], k: u32| v[(w(k) * v.len() as f32) as usize % v.len()];
        let wohnen = |k: u32| eins(&[f::CREME, f::LIND, f::HIMMEL, f::OCKER, f::ROSE, f::GIPS, f::LACHS, f::GELB, f::TAUBE, f::CREME], k);
        let zwei = |oben: u8, unten: u8, hoch: u8| Anstrich { oben, unten, hoch, muster: 0, streifen: 0 };
        let glatt = |c: u8| zwei(c, c, 0);
        match art {
            Some(Raumart::Treppenhaus | Raumart::Flur) => zwei(f::GIPS, eins(&[f::SALBEI, f::OCKER, f::NUSS, f::TAUBE], 1), 135),
            Some(Raumart::Bad) => zwei(f::GIPS, f::KACHEL, 190),
            Some(Raumart::Kueche) => zwei(wohnen(2), f::KACHEL, 150),
            Some(Raumart::Dachboden) => glatt(if w(3) < 0.5 { f::ZIEGEL } else { f::MOERTEL }),
            Some(Raumart::Stall | Raumart::Lager) => glatt(f::MOERTEL),
            Some(Raumart::Halle) => glatt(eins(&[f::GIPS, f::BETON, f::ZIEGEL], 4)),
            Some(Raumart::Gewoelbe | Raumart::Saal) => glatt(f::GIPS),
            Some(Raumart::Klasse) => zwei(f::GIPS, eins(&[f::LIND, f::HIMMEL, f::GELB], 5), 140),
            Some(Raumart::Gastraum) => zwei(f::CREME, f::NUSS, 110),
            Some(Raumart::Buero | Raumart::Laden) => glatt(eins(&[f::GIPS, f::CREME, f::HIMMEL], 6)),
            _ if w(8) < 0.55 && self.papier => {
                let c = wohnen(2);
                let streifen = match c { f::HIMMEL | f::TAUBE => f::GIPS, f::OCKER | f::LACHS | f::ROSE => f::CREME, f::GIPS | f::CREME => eins(&[f::LACHS, f::SALBEI, f::HIMMEL, f::OCKER], 9), _ => f::GIPS };
                Anstrich { oben: c, unten: if w(7) < 0.2 { f::NUSS } else { c }, hoch: if w(7) < 0.2 { 95 } else { 0 }, muster: if w(10) < 0.6 { 1 } else { 2 }, streifen }
            }
            _ => if w(7) < 0.16 { zwei(wohnen(2), f::NUSS, 95) } else { glatt(wohnen(2)) },
        }
    }

    /// a corner's light, less where it burnt
    /// the light that comes in through each room's openings and goes back and forth between its walls
    fn beleuchten(&mut self) {
        let bl = self.bl;
        let w = bl.w;
        let mut offen: BTreeMap<u32, f32> = BTreeMap::new();
        for b in bl.v.iter().filter(|b| matches!(b.t.rolle, Rolle::Aussen | Rolle::Dach)) {
            let dick = b.t.dick[0] + b.t.dick[1];
            for j in 0..b.t.nv() {
                for i in 0..b.t.nu() {
                    let k = b.t.nr(i, j);
                    let durch = match w.a.fuell[k] {
                        Fuell::Scheibe => if w.stand[k] >= super::schnitt::RISS { 1.0 } else { 0.7 },
                        Fuell::Tuer | Fuell::Tor if w.stand[k] >= super::schnitt::RISS => 1.0,
                        Fuell::Stoff if w.stand[k] >= super::schnitt::WEG => 1.0,
                        _ => continue,
                    };
                    let (lx, ly) = (w.a.linien_x(&b.t), w.a.linien_y(&b.t));
                    let m = w.a.mitte(&b.t, i, j);
                    let nr = self.raum(b.t.trakt, b.e.p(m[0], m[1], -dick - 0.4)).0;
                    *offen.entry(nr).or_insert(0.0) += durch * (lx[i + 1] - lx[i]) * (ly[j + 1] - ly[j]);
                }
            }
        }
        // ---- a floor, a partition that is broken through: what lights the room beyond lights this one too, as far as the hole lets it
        let mut wege: BTreeMap<(u32, u32), f32> = BTreeMap::new();
        for b in bl.v.iter().filter(|b| matches!(b.t.rolle, Rolle::Decke | Rolle::Innen) && !b.kern.ganz) {
            let dick = b.t.dick[0] + b.t.dick[1];
            let (lx, ly) = (w.a.linien_x(&b.t), w.a.linien_y(&b.t));
            for j in 0..b.t.nv() {
                for i in 0..b.t.nu() {
                    let k = b.t.nr(i, j);
                    if w.a.fuell[k] == Fuell::Leer || w.stand[k] < super::schnitt::WEG {
                        continue;
                    }
                    let m = w.a.mitte(&b.t, i, j);
                    let [p, q] = [0.4, -dick - 0.4].map(|h| self.raum(b.t.trakt, b.e.p(m[0], m[1], h)).0);
                    if p != q {
                        *wege.entry((p.min(q), p.max(q))).or_insert(0.0) += (lx[i + 1] - lx[i]) * (ly[j + 1] - ly[j]);
                    }
                }
            }
        }
        let vorher = offen.clone();
        for ((p, q), f) in wege {
            for (p, q) in [(p, q), (q, p)] {
                let da = vorher.get(&q).copied().unwrap_or(0.0);
                if da > 0.0 {
                    *offen.entry(p).or_insert(0.0) += 0.6 * f.min(da);
                }
            }
        }
        // (one without a window: its door lets light in, somebody left the lamp on)
        for (k, q) in w.a.raeume.iter().enumerate().filter(|q| !matches!(q.1.art, Raumart::Dachboden | Raumart::Gewoelbe)) {
            self.grundlicht.insert(k as u32 + 1, if self.brand { GRUND } else if q.art == Raumart::Stall { 0.55 } else { 0.68 });
        }
        for (nr, f) in offen {
            let boden = match w.a.raeume.get((nr as usize).wrapping_sub(1)) {
                Some(q) => ((q.bis.0 - q.von.0) * (q.bis.1 - q.von.1)).abs(),
                None => w.trakte.get(((nr - 0x1000.min(nr)) / 64) as usize).map_or(60.0, |t| t.breit * t.tief),
            };
            let h = GRUND + 0.60 * landstrich::math::sqrt((3.0 * f / boden.max(4.0)).min(1.0));
            let da = self.grundlicht.get(&nr).copied().unwrap_or(0.0);
            self.grundlicht.insert(nr, h.max(da));
        }
    }

    fn grund_an(&self, p: V, n: V) -> f32 {
        let q = [0, 1, 2].map(|k| p[k] + n[k] * 0.25);
        // (which wing: a place of the picture lies in one of them, mostly the first)
        let e = minus(q, self.bl.null);
        let t = self.bl.w.trakte.iter().position(|t| { let (a, b) = t.innen(e[0], e[2]); a.abs() < 0.5 * t.breit + 0.1 && b.abs() < 0.5 * t.tief + 0.1 }).unwrap_or(0);
        self.grundlicht.get(&self.raum(t as u8, q).0).copied().unwrap_or(GRUND)
    }

    fn hell(&mut self, p: V, n: V) -> f32 {
        // (no sky lights a ceiling: all it has is what comes back from the floor)
        let boden = (self.grund_an(p, n) * if n[1] < -0.5 { 1.22 } else { 1.0 }).min(1.0);
        let direkt = self.licht.an(p, n);
        let h = boden + (1.0 - boden) * direkt;
        if !self.brand || p[1] < self.brand_ab {
            return h;
        }
        // (soot hangs under the ceiling, comes in clouds.  Where the day comes in through a hole one sees it for what it is, not a black room)
        let r = landstrich::aufbau::rauschen(p[0] + 0.7 * p[1], p[2] + 0.4 * p[1], 1.7, self.salz);
        h * (0.20 + 0.55 * r) + 0.14 * direkt * (1.0 - r)
    }

    /// how bright a room is as a whole: over the middle of its floor
    fn raumlicht(&mut self, nr: u32, hier: V) -> f32 {
        let p = match self.bl.w.a.raeume.get((nr as usize).wrapping_sub(1)) {
            Some(q) => {
                let t = &self.bl.w.trakte[q.trakt as usize];
                let (u, v) = (0.5 * (q.von.0 + q.bis.0), 0.5 * (q.von.1 + q.bis.1));
                plus(self.bl.null, [t.x - t.hin.1 * u + t.hin.0 * v, q.unten + 0.6, t.z + t.hin.0 * u + t.hin.1 * v])
            }
            None => hier,
        };
        let boden = self.grund_an(p, [0.0, 1.0, 0.0]);
        boden + (1.0 - boden) * self.licht.an(p, [0.0, 1.0, 0.0])
    }

    /// a flat piece of a room in one colour, its light from its corners
    pub fn stueck(&mut self, bp: &mut Bauplatz, k: u8, p: &[V], n: V) {
        if p.len() < 3 {
            return;
        }
        // (a church's roof from below ends along its verges' steps: more corners than one piece takes)
        if p.len() > 16 {
            self.stueck(bp, k, &p[..16], n);
            let rest: Vec<V> = p[..1].iter().chain(&p[15..]).copied().collect();
            return self.stueck(bp, k, &rest, n);
        }
        let mut uv = [[0.0f32; 2]; 16];
        let zahl = p.len();
        for (u, p) in uv.iter_mut().zip(p) {
            *u = farben::innen(k, self.hell(*p, n));
        }
        bp.flaeche(RAUM, &p[..zahl], n, &uv[..zahl]);
    }

    /// are the building's floors of wood
    fn holzdecken(&self) -> bool {
        !self.bl.w.a.tafeln.iter().any(|q| q.rolle == Rolle::Decke && q.bauart == Bauart::Beton)
    }

    /// a box: o its middle, its three directions times half its size
    pub fn quader(&mut self, bp: &mut Bauplatz, k: u8, o: V, a: V, b: V, c: V) {
        for (n, u, v) in [(a, b, c), (b, c, a), (c, a, b)] {
            for s in [1.0f32, -1.0] {
                let nn = super::form::einheit(n.map(|x| x * s));
                let e = |p: f32, q: f32| [0, 1, 2].map(|i| o[i] + n[i] * s + u[i] * p + v[i] * q);
                self.stueck(bp, k, &[e(-1.0, -1.0), e(1.0, -1.0), e(1.0, 1.0), e(-1.0, 1.0)], nn);
            }
        }
    }
}

/// (farther off) one side of a wall, the lower side of a slope in few pieces, its light by how high it is: `oben` the sky comes in from above
pub fn seite_grob(bp: &mut Bauplatz, r: &Raumbild, b: &Blatt, riss: &Riss, tief: f32, hinten: bool, oben: bool) {
    let n = if hinten { b.e.n.map(|v| -v) } else { b.e.n };
    let w = r.bl.w;
    let vor = if hinten { -0.3 } else { 0.3 };
    let nu = riss.nu;
    let m = |k: usize| [0.5 * (riss.x[k % nu] + riss.x[k % nu + 1]), 0.5 * (riss.y[k / nu] + riss.y[k / nu + 1])];
    let leer = |k: usize| { let m = m(k); w.a.kachel(&b.t, m[0], m[1]).is_none_or(|q| w.a.fuell[b.t.nr(q.0, q.1)] == Fuell::Leer) };
    let raum = |k: usize| { let m = m(k); r.raum(b.t.trakt, b.e.p(m[0], m[1], vor - tief)) };
    let umriss = if b.t.rolle == Rolle::Dach { &b.umriss } else { &b.giebel };
    let mut v: Vec<(Vec<P2>, usize)> = Vec::new();
    riss.stuecke(&|f| f == Feld::Da, &|k| raum(k).0 << 1 | u32::from(leer(k)), &mut |p, (i, j)| v.push((p.to_vec(), j * nu + i)));
    let hoch = b.l[1].max(1.0);
    for (p, k) in v {
        if leer(k) && umriss.is_none() {
            continue;
        }
        let p = match umriss { Some(g) => schnittmenge(&p, g), None => p };
        if p.len() < 3 {
            continue;
        }
        let farbe = if b.t.rolle == Rolle::Dach { f::BALKEN } else { r.anstrich(raum(k)).oben };
        let e: Vec<V> = p.iter().map(|q| b.e.p(q[0], q[1], -tief)).collect();
        let uv: Vec<P2> = p.iter().map(|q| {
            let h = if b.t.rolle == Rolle::Dach { 0.34 } else if oben { 0.42 + 0.45 * (q[1] / hoch).clamp(0.0, 1.0) } else { 0.36 };
            farben::innen(farbe, if r.brand { 0.45 * h } else { h })
        }).collect();
        bp.flaeche(GLATT, &e, n, &uv);
    }
}

/// so many tiles a piece at most: the light comes from its corners
const BLOCK: usize = 5;

/// the horizontal strips of a wall that have one paint: from, to (in the sheet), 0 over the dado, 1 under it, 2 where a floor lies
fn streifen(r: &Raumbild, b: &Blatt, hoch: f32) -> Vec<(f32, f32, u8)> {
    let mut v = Vec::new();
    let mut y = -0.02f32;
    let dado = hoch;
    for &(_, oben, dick) in r.boeden.iter().filter(|q| q.0 == b.t.trakt) {
        let y1 = oben - b.e.o[1];
        if y1 < 0.05 || y1 > b.l[1] + 0.3 {
            continue;
        }
        if y1 - dick > y {
            v.push((y, y1 - dick, 3));
        }
        v.push(((y1 - dick).max(y), y1, 2));
        y = y1;
    }
    if y < b.l[1] {
        v.push((y, b.l[1] + 9.0, 3));
    }
    let mut aus = Vec::with_capacity(2 * v.len());
    for (a, e, k) in v {
        if k != 3 || dado <= 0.0 {
            aus.push((a, e, if k == 3 { 0 } else { k }));
        } else {
            aus.push((a, (a + dado).min(e), 1));
            if a + dado < e {
                aus.push((a + dado, e, 0));
            }
        }
    }
    aus
}

fn kasten2(x0: f32, y0: f32, x1: f32, y1: f32) -> [P2; 4] {
    [[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
}

/// one side of a wall: `tief` behind its outer face, seen from its back (`hinten`) or its front
fn wandseite(bp: &mut Bauplatz, r: &mut Raumbild, b: &Blatt, tief: f32, hinten: bool, innenraum: &Innenraum) {
    let n = if hinten { b.e.n.map(|v| -v) } else { b.e.n };
    let w = r.bl.w;
    // (the front's outer side: only what of it is a wall of another wing's rooms)
    let nur = !hinten && b.t.rolle == Rolle::Aussen;
    let vor = |p: P2| b.e.p(p[0], p[1], -tief + if hinten { -0.25 } else { 0.25 });
    // (the windows under an arch: its tiles have them in steps)
    let boegen: Vec<&[P2]> = b.boegen.iter().filter(|g| b.t.rolle == Rolle::Aussen && (hinten || g.durch)).map(|g| &g.umriss[..]).collect();
    let im_bogen = |i: usize, j: usize| (b.kern.feld[j * b.kern.nu + i] == Feld::Offen || w.a.fuell[b.t.nr(i, j)] == Fuell::Leer && b.kern.feld[j * b.kern.nu + i] == Feld::Da) && boegen.iter().any(|g| { let q = spanne(g); b.kern.x[i + 1] > q[0] && b.kern.x[i] < q[1] && b.kern.y[j + 1] > q[2] && b.kern.y[j] < q[3] });
    let nu = b.kern.nu;
    let leer = |i: usize, j: usize| w.a.fuell[b.t.nr(i, j)] == Fuell::Leer;
    let kachel = |k: usize| { let (i, j) = (k % nu, k / nu); kasten2(b.kern.x[i], b.kern.y[j], b.kern.x[i + 1], b.kern.y[j + 1]) };
    // ---- a tile another wing's rooms may lie before: 0 all of it is wall here, 1 nothing, 2 a part (a roof's slope, a wing's side cuts it)
    let mehrere = w.trakte.len() > 1 && b.t.rolle == Rolle::Aussen;
    let teil: Vec<u8> = (0..b.kern.feld.len()).map(|k| {
        let (i, j) = (k % nu, k / nu);
        if !nur && !leer(i, j) || im_bogen(i, j) {
            return 0;
        }
        if nur && leer(i, j) {
            return 1;
        }
        if !mehrere {
            // (over a gable's edge: only what the gable cuts)
            return u8::from(b.giebel.is_none());
        }
        let (frei, drin) = innenraum.vor_der_wand(r.bl, b, &kachel(k));
        let (wand, offen) = if nur { (drin, frei) } else { (frei, drin) };
        if wand.is_empty() { 1 } else if offen.is_empty() { 0 } else { 2 }
    }).collect();
    // ---- which room each tile looks into
    let mut raeume: Vec<(u32, Option<Raumart>)> = Vec::with_capacity(b.kern.feld.len());
    for k in 0..b.kern.feld.len() {
        let (i, j) = (k % nu, k / nu);
        raeume.push(if b.kern.feld[k] == Feld::Offen && !im_bogen(i, j) || teil[k] == 1 { (0, None) } else { r.raum(b.t.trakt, vor(w.a.mitte(&b.t, i, j))) });
    }
    let mut stuecke: Vec<(Vec<P2>, usize)> = Vec::new();
    b.kern.stuecke(&|f| f == Feld::Da, &|k| if teil[k] == 2 { 1 << 30 | k as u32 } else { raeume[k].0 << 12 | ((k % nu / BLOCK) as u32) << 6 | (k / nu / BLOCK) as u32 | u32::from(teil[k] == 1) << 31 }, &mut |p, (i, j)| stuecke.push((p.to_vec(), j * nu + i)));
    stuecke.retain(|q| teil[q.1] != 1);
    if !boegen.is_empty() {
        for k in (0..b.kern.feld.len()).filter(|k| im_bogen(k % nu, k / nu) && w.stand.get(b.t.nr(k % nu, k / nu)).is_some_and(|s| *s < super::schnitt::WEG)) {
            stuecke.push((kachel(k).to_vec(), k));
        }
        for g in &boegen {
            stuecke = stuecke.into_iter().flat_map(|(p, k)| ohne(&p, g).into_iter().map(move |p| (p, k))).collect();
        }
    }
    if teil.contains(&2) {
        let mut neu = Vec::with_capacity(stuecke.len() + 16);
        for (p, k) in stuecke {
            if teil[k] != 2 {
                neu.push((p, k));
                continue;
            }
            let (frei, drin) = innenraum.vor_der_wand(r.bl, b, &p);
            // (a strip a finger high under a way is its floor's)
            for q in (if nur { drin } else { frei }).into_iter().filter(|q| { let s = spanne(q); s[3] - s[2] > 0.06 }) {
                // (the wall's own thickness where the other wing's roof cuts it: seen from under that roof)
                if hinten {
                    let rand = b.giebel.as_ref().map_or(q.clone(), |g| schnittmenge(&q, g));
                    for m in 0..rand.len() {
                        let (a, e) = (rand[m], rand[(m + 1) % rand.len()]);
                        let l = landstrich::math::sqrt((e[0] - a[0]) * (e[0] - a[0]) + (e[1] - a[1]) * (e[1] - a[1]));
                        let auf = |g: &[P2]| (0..g.len()).any(|s| { let (c, d) = (g[s], g[(s + 1) % g.len()]); let h = landstrich::math::sqrt((d[0] - c[0]) * (d[0] - c[0]) + (d[1] - c[1]) * (d[1] - c[1])).max(1e-5); [a, e].iter().all(|p| ((d[0] - c[0]) * (p[1] - c[1]) - (d[1] - c[1]) * (p[0] - c[0])).abs() < 2e-3 * h) });
                        if l > 0.02 && !auf(&p) && !b.giebel.as_ref().is_some_and(|g| auf(g)) {
                            let nach = [(e[1] - a[1]) / l, -(e[0] - a[0]) / l];
                            r.stueck(bp, f::GIPS, &[b.e.p(a[0], a[1], VOR), b.e.p(e[0], e[1], VOR), b.e.p(e[0], e[1], -tief), b.e.p(a[0], a[1], -tief)], b.e.d(nach[0], nach[1], 0.0));
                        }
                    }
                }
                neu.push((q, k));
            }
        }
        stuecke = neu;
    }
    if hinten {
        for q in doppelt(r.bl, b) {
            let q = kasten2(q[0], q[2], q[1], q[3]);
            stuecke = stuecke.into_iter().flat_map(|(p, k)| ohne(&p, &q).into_iter().map(move |p| (p, k))).collect();
        }
    }
    let mut letzter: Option<(u32, Anstrich, Vec<(f32, f32, u8)>)> = None;
    for (p, k) in stuecke {
        let p = match &b.giebel { Some(g) => schnittmenge(&p, g), None => p };
        if p.len() < 3 {
            continue;
        }
        // (a part of a tile: the room before it, not before its tile's middle)
        let raum = if teil[k] == 2 { let m = p.iter().fold([0.0f32; 2], |m, q| [m[0] + q[0] / p.len() as f32, m[1] + q[1] / p.len() as f32]); r.raum(b.t.trakt, vor(m)) } else { raeume[k] };
        if letzter.as_ref().is_none_or(|l| l.0 != raum.0) {
            let a = r.anstrich(raum);
            letzter = Some((raum.0, a, streifen(r, b, a.hoch as f32 * 0.01)));
        }
        let Some((_, a, zonen)) = &letzter else { continue };
        let (a, zonen) = (*a, zonen.clone());
        let (lo, hi) = p.iter().fold((f32::MAX, f32::MIN), |q, e| (q.0.min(e[1]), q.1.max(e[1])));
        for (y0, y1, was) in zonen {
            if y1 <= lo + 1e-4 || y0 >= hi - 1e-4 {
                continue;
            }
            let q = if y0 <= lo && y1 >= hi { p.clone() } else { schnittmenge(&p, &kasten2(-1.0, y0, b.l[0] + 1.0, y1)) };
            let e: Vec<V> = q.iter().map(|q| b.e.p(q[0], q[1], -tief)).collect();
            let c = match was { 0 => a.oben, 1 => a.unten, _ => if matches!(b.t.bauart, Bauart::Beton) { f::BETON } else { f::ZIEGEL } };
            r.stueck(bp, c, &e, n);
            if was == 2 || r.brand && b.e.o[1] + hi > r.brand_ab {
                continue;
            }
            // ---- a skirting board, paper with stripes, a line where the paint changes
            let v = if hinten { -1.0f32 } else { 1.0 };
            let leiste = |bp: &mut Bauplatz, r: &mut Raumbild, x: P2, y: P2, vor: f32, c: u8| {
                let q = schnittmenge(&p, &kasten2(x[0], y[0], x[1], y[1]));
                if q.len() > 2 {
                    let e: Vec<V> = q.iter().map(|q| b.e.p(q[0], q[1], -tief + v * vor)).collect();
                    r.stueck(bp, c, &e, n);
                }
            };
            let boden = y0.max(0.0);
            if boden > lo - 0.02 && boden < hi && (a.hoch == 0 || was == 1) && a.unten != f::KACHEL && a.oben != f::MOERTEL && a.oben != f::BETON {
                leiste(bp, r, [-1.0, b.l[0] + 1.0], [boden, boden + 0.09], 0.014, if a.unten == f::NUSS { f::BALKEN } else { f::GIPS });
            }
            if was == 1 && y1 < hi {
                leiste(bp, r, [-1.0, b.l[0] + 1.0], [y1 - 0.025, y1 + 0.01], 0.012, if a.unten == f::KACHEL { f::TAUBE } else { f::BALKEN });
            }
            if was == 0 && a.muster > 0 {
                let (x0, x1) = p.iter().fold((f32::MAX, f32::MIN), |q, e| (q.0.min(e[0]), q.1.max(e[0])));
                let je = if a.muster == 1 { 0.32 } else { 0.55 };
                let k0 = (x0 / je) as i32;
                for k in k0..=(x1 / je) as i32 {
                    let x = (k as f32 + 0.5) * je;
                    leiste(bp, r, [x - 0.03, x + 0.03], [y0, y1], 0.004, a.streifen);
                    if a.muster == 2 {
                        leiste(bp, r, [x + 0.07, x + 0.085], [y0, y1], 0.004, a.streifen);
                    }
                }
            }
        }
    }
}

/// from .. to along a piece, from .. to up
fn spanne(g: &[P2]) -> [f32; 4] {
    g.iter().fold([f32::MAX, f32::MIN, f32::MAX, f32::MIN], |q, p| [q[0].min(p[0]), q[1].max(p[0]), q[2].min(p[1]), q[3].max(p[1])])
}

/// an arched opening from inside: its reveal, a window's frame
fn bogen(bp: &mut Bauplatz, r: &mut Raumbild, b: &Blatt, Bogen { umriss: g, durch }: &Bogen, dick: f32) {
    let w = r.bl.w;
    let q = spanne(g);
    let (i, j) = b.kern.kachel(0.5 * (q[0] + q[1]), 0.5 * (q[2] + q[3]));
    let was = w.a.fuell[b.t.nr(i, j)];
    // (one between two wings goes through both walls' plaster)
    let tief = if *durch { -VOR } else if was == Fuell::Scheibe { 0.2f32.min(0.6 * dick) } else { 0.10f32.min(0.6 * dick) };
    let heil = w.stand[b.t.nr(i, j)] < super::schnitt::RISS;
    for k in 0..g.len() {
        let (a, e) = (g[k], g[(k + 1) % g.len()]);
        let l = landstrich::math::sqrt((e[0] - a[0]) * (e[0] - a[0]) + (e[1] - a[1]) * (e[1] - a[1]));
        if l < 0.01 || was != Fuell::Scheibe && a[1].max(e[1]) < q[2] + 0.02 {
            continue;
        }
        // (into the opening)
        let n = [-(e[1] - a[1]) / l, (e[0] - a[0]) / l];
        let m = [0.5 * (a[0] + e[0]), 0.5 * (a[1] + e[1])];
        if b.kern.weg(m[0] - 0.15 * n[0], m[1] - 0.15 * n[1]) {
            continue;
        }
        r.stueck(bp, f::GIPS, &[b.e.p(a[0], a[1], -tief), b.e.p(e[0], e[1], -tief), b.e.p(e[0], e[1], -dick), b.e.p(a[0], a[1], -dick)], b.e.d(n[0], n[1], 0.0));
        if was == Fuell::Scheibe && heil && q[1] - q[0] > 0.3 {
            let h = 0.03;
            r.quader(bp, f::GIPS, b.e.p(m[0] + h * n[0], m[1] + h * n[1], -tief - 0.03), b.e.d(0.5 * (e[0] - a[0]), 0.5 * (e[1] - a[1]), 0.0), b.e.d(h * n[0], h * n[1], 0.0), b.e.d(0.0, 0.0, 0.025));
        }
    }
}

fn drin(g: &[P2], p: P2) -> bool {
    (0..g.len()).all(|k| { let (a, b) = (g[k], g[(k + 1) % g.len()]); (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) >= -1e-3 })
}

/// a sheet's holes that were made: windows, doors as rectangles (from, to in tiles)
pub fn oeffnungen(bl: &Blaetter, t: &Tafel) -> Vec<([usize; 4], Fuell)> {
    let (nu, nv) = (t.nu(), t.nv());
    let mut weg = alloc::vec![false; nu * nv];
    let mut v = Vec::new();
    let was = |i: usize, j: usize| bl.w.a.fuell[t.nr(i, j)];
    for j in 0..nv {
        for i in 0..nu {
            let f = was(i, j);
            if weg[j * nu + i] || !matches!(f, Fuell::Scheibe | Fuell::Tuer | Fuell::Tor | Fuell::Leer) || f == Fuell::Leer && t.rolle != Rolle::Innen {
                continue;
            }
            let e = (i..nu).find(|q| was(*q, j) != f || weg[j * nu + q]).unwrap_or(nu);
            let o = (j + 1..nv).find(|q| !(i..e).all(|m| was(m, *q) == f && !weg[q * nu + m])).unwrap_or(nv);
            for q in j..o {
                weg[q * nu + i..q * nu + e].fill(true);
            }
            v.push(([i, j, e, o], f));
        }
    }
    v
}

/// the four sides of an opening from one depth to another; those whose wall is gone are not there
fn leibung(bp: &mut Bauplatz, r: &mut Raumbild, b: &Blatt, q: &[usize; 4], [t0, t1]: [f32; 2], k: u8, boden: bool) {
    if t1 - t0 < 0.02 {
        return;
    }
    let (x, y) = ([b.kern.x[q[0]], b.kern.x[q[2]]], [b.kern.y[q[1]], b.kern.y[q[3]]]);
    let steht = |i: i32, j: i32| b.kern.an(i, j) == Feld::Da;
    let (mi, mj) = (((q[0] + q[2]) / 2) as i32, ((q[1] + q[3]) / 2) as i32);
    let p = |x: f32, y: f32, t: f32| b.e.p(x, y, -t);
    for (da, a, e, n) in [
        (steht(q[0] as i32 - 1, mj), [x[0], y[0]], [x[0], y[1]], b.e.d(1.0, 0.0, 0.0)),
        (steht(q[2] as i32, mj), [x[1], y[0]], [x[1], y[1]], b.e.d(-1.0, 0.0, 0.0)),
        (steht(mi, q[3] as i32), [x[0], y[1]], [x[1], y[1]], b.e.d(0.0, -1.0, 0.0)),
        (boden && steht(mi, q[1] as i32 - 1), [x[0], y[0]], [x[1], y[0]], b.e.d(0.0, 1.0, 0.0)),
    ] {
        if da {
            r.stueck(bp, k, &[p(a[0], a[1], t0), p(e[0], e[1], t0), p(e[0], e[1], t1), p(a[0], a[1], t1)], n);
        }
    }
}

/// a window's frame as one sees it from inside
fn rahmen(bp: &mut Bauplatz, r: &mut Raumbild, b: &Blatt, x: P2, y: P2, tief: f32) {
    let h = 0.035;
    let (u, v, n) = (b.e.u, b.e.v, b.e.n);
    let m = |a: V, k: f32| a.map(|q| q * k);
    let (bx, by) = (x[1] - x[0], y[1] - y[0]);
    let teil = |r: &mut Raumbild, bp: &mut Bauplatz, cx: f32, cy: f32, hx: f32, hy: f32| r.quader(bp, f::GIPS, b.e.p(cx, cy, -tief - 0.045), m(u, hx), m(v, hy), m(n, 0.03));
    teil(r, bp, x[0] + h, 0.5 * (y[0] + y[1]), h, 0.5 * by);
    teil(r, bp, x[1] - h, 0.5 * (y[0] + y[1]), h, 0.5 * by);
    teil(r, bp, 0.5 * (x[0] + x[1]), y[0] + h, 0.5 * bx, h);
    teil(r, bp, 0.5 * (x[0] + x[1]), y[1] - h, 0.5 * bx, h);
    if bx > 0.75 {
        teil(r, bp, 0.5 * (x[0] + x[1]), 0.5 * (y[0] + y[1]), 0.028, 0.5 * by);
    }
    if by > 1.2 {
        teil(r, bp, 0.5 * (x[0] + x[1]), y[0] + 0.68 * by, 0.5 * bx, 0.022);
    }
}

/// the inner sides of the outer walls, the partitions with both of theirs, what is open in them
/// how far a front that has become a wall between two rooms is plastered over: its timber, its base are behind that (m)
const VOR: f32 = 0.09;

pub fn waende(bp: &mut Bauplatz, r: &mut Raumbild, loecher: &[Loch], innenraum: &Innenraum) {
    let bl = r.bl;
    let loggien: Vec<&landstrich::aufbau::Moebel> = bl.w.a.moebel.iter().filter(|m| m.art == landstrich::aufbau::moebel::LOGGIA).collect();
    for b in &bl.v {
        let dick = b.t.dick[0] + b.t.dick[1];
        match b.t.rolle {
            Rolle::Aussen => {
                if b.e.n[1].abs() > 0.3 {
                    continue;
                }
                wandseite(bp, r, b, dick, true, innenraum);
                // (where another wing stands before it, it is a wall between two rooms)
                if bl.w.trakte.len() > 1 {
                    wandseite(bp, r, b, -VOR, false, innenraum);
                }
                for g in &b.boegen {
                    bogen(bp, r, b, g, dick);
                }
                let andere = doppelt(bl, b);
                let gerade = |q: &[usize; 4]| {
                    let m = [0.5 * (b.kern.x[q[0]] + b.kern.x[q[2]]), 0.5 * (b.kern.y[q[1]] + b.kern.y[q[3]])];
                    !b.boegen.iter().any(|g| drin(&g.umriss, m)) && !andere.iter().any(|q| m[0] > q[0] && m[0] < q[1] && m[1] > q[2] && m[1] < q[3])
                };
                for (q, f) in oeffnungen(bl, &b.t).into_iter().filter(|q| gerade(&q.0)) {
                    let tief = if f == Fuell::Scheibe { 0.14f32 } else { 0.10 }.min(0.6 * dick);
                    // (a loggia is open there: its glass is farther in, moebel.rs)
                    if f == Fuell::Scheibe && loggien.iter().any(|m| { let d = minus(plus(bl.null, m.ort), b.e.p(0.5 * (b.kern.x[q[0]] + b.kern.x[q[2]]), b.kern.y[q[1]], 0.0)); punkt(d, b.e.u).abs() < 0.3 && punkt(d, b.e.n).abs() < 1.3 && (-1.0..0.6).contains(&d[1]) }) {
                        continue;
                    }
                    leibung(bp, r, b, &q, [tief, dick], f::GIPS, true);
                    let heil = (q[1]..q[3]).all(|j| (q[0]..q[2]).all(|i| bl.w.stand[b.t.nr(i, j)] < super::schnitt::RISS));
                    if f == Fuell::Scheibe && heil {
                        rahmen(bp, r, b, [b.kern.x[q[0]], b.kern.x[q[2]]], [b.kern.y[q[1]], b.kern.y[q[3]]], tief);
                    }
                }
                // (ways through it into the next wing)
                for l in loecher.iter().filter(|l| l.tuer.is_none() && core::ptr::eq(&bl.v[l.blatt], b)) {
                    for (p, q, n) in [([l.x[0], l.y[0]], [l.x[0], l.y[1]], [1.0f32, 0.0]), ([l.x[1], l.y[0]], [l.x[1], l.y[1]], [-1.0, 0.0]), ([l.x[0], l.y[1]], [l.x[1], l.y[1]], [0.0, -1.0])] {
                        let m = [0.5 * (p[0] + q[0]) - 0.1 * n[0], 0.5 * (p[1] + q[1]) - 0.1 * n[1]];
                        if m[0] > 0.0 && m[0] < b.l[0] && !b.kern.weg(m[0], m[1]) {
                            r.stueck(bp, f::NUSS, &[b.e.p(p[0], p[1], VOR), b.e.p(q[0], q[1], VOR), b.e.p(q[0], q[1], -dick), b.e.p(p[0], p[1], -dick)], b.e.d(n[0], n[1], 0.0));
                        }
                    }
                }
            }
            Rolle::Innen => {
                wandseite(bp, r, b, 0.0, false, innenraum);
                wandseite(bp, r, b, dick, true, innenraum);
                for (q, _) in oeffnungen(bl, &b.t) {
                    leibung(bp, r, b, &q, [0.0, dick], f::NUSS, false);
                }
                // (its upper end, its two sides: seen where the ceiling or the wall beside it is gone)
                raender(bp, r, b, dick);
            }
            _ => {}
        }
    }
}

/// the narrow faces at a partition's top and ends
fn raender(bp: &mut Bauplatz, r: &mut Raumbild, b: &Blatt, dick: f32) {
    let k = &b.kern;
    let da = |i: usize, j: usize| k.feld[j * k.nu + i] == Feld::Da && r.bl.w.a.fuell[b.t.nr(i, j)] == Fuell::Stoff;
    let mut v: Vec<(P2, P2, V)> = Vec::new();
    for (fest, zahl) in [(0usize, k.nu), (1, k.nv), (2, k.nv)] {
        let an = |m: usize| match fest { 0 => da(m, k.nv - 1), 1 => da(0, m), _ => da(k.nu - 1, m) };
        let mut m = 0;
        while m < zahl {
            if !an(m) {
                m += 1;
                continue;
            }
            let e = (m..zahl).find(|q| !an(*q)).unwrap_or(zahl);
            v.push(match fest {
                0 => ([k.x[m], b.l[1]], [k.x[e], b.l[1]], b.e.v),
                1 => ([0.0, k.y[m]], [0.0, k.y[e]], b.e.d(-1.0, 0.0, 0.0)),
                _ => ([b.l[0], k.y[m]], [b.l[0], k.y[e]], b.e.u),
            });
            m = e;
        }
    }
    for (a, e, n) in v {
        // (a little inside: a partition ends in the outer wall, not in its plaster)
        r.stueck(bp, f::ZIEGEL, &[b.e.p(a[0], a[1], 0.0), b.e.p(e[0], e[1], 0.0), b.e.p(e[0], e[1], -dick), b.e.p(a[0], a[1], -dick)].map(|p| [0, 1, 2].map(|c| p[c] - 0.045 * n[c])), n);
    }
}

/// the ground floor (the plan's sheets begin over it): what lies there room by room, without rooms in squares
pub fn grund(bp: &mut Bauplatz, r: &mut Raumbild, fein: bool) {
    let bl = r.bl;
    for (n, t) in bl.w.trakte.iter().enumerate().filter(|t| t.1.ab < 0.05 && t.1.geschosse > 0) {
        // ---- what is floor (Aufbau::sohlen): pieces of its plan at their heights; behind a gate that lies low a sill, a ramp (treppen)
        let sohlen: Vec<([f32; 4], f32)> = bl.w.a.sohlen.iter().filter(|s| s.trakt as usize == n).map(|s| ([s.von.0, s.bis.0, s.von.1, s.bis.1], s.oben)).collect();
        if sohlen.is_empty() && !bl.w.a.sohlen.is_empty() {
            continue;
        }
        let (a, b) = (0.5 * t.breit - 0.05, 0.5 * t.tief - 0.05);
        let ort = |u: f32, v: f32, h: f32| plus(bl.null, [t.x - t.hin.1 * u + t.hin.0 * v, t.ab + h, t.z + t.hin.0 * u + t.hin.1 * v]);
        let wohin = |u: f32, v: f32| [-t.hin.1 * u + t.hin.0 * v, 0.0, t.hin.0 * u + t.hin.1 * v];
        // (its edge, down into the ground: seen where the wall before it is gone)
        let u = bl.unten - bl.null[1];
        let mut rand = |p: P2, q: P2, n: P2, oben: f32| {
            let l = (p[0] - q[0]).abs() + (p[1] - q[1]).abs();
            bp.wand(super::stoffe::BETON, Muster::Meter(farben::BETON_DUNKEL), &[ort(p[0], p[1], u), ort(q[0], q[1], u), ort(q[0], q[1], oben), ort(p[0], p[1], oben)], wohin(n[0], n[1]), &[[0.0, 8.0], [l, 8.0], [l, 8.0 - u + oben], [0.0, 8.0 - u + oben]]);
        };
        let rund = t.hat(merkmal::RUND);
        // (a round one: its walls' feet, else a circle)
        let mut kreis: Vec<P2> = Vec::new();
        if rund {
            kreis.extend(bl.v.iter().filter(|w| w.t.trakt as usize == n && w.t.rolle == Rolle::Aussen && w.e.n[1].abs() < 0.3 && (w.t.o[1] - t.ab).abs() < 0.3).map(|w| { let q = minus(w.e.p(0.0, 0.0, -0.05), bl.null); let (u, v) = t.innen(q[0], q[2]); [u, v] }));
            if kreis.len() < 6 {
                kreis = (0..20).map(|k| { let (s, c) = landstrich::math::sin_cos(k as f32 * core::f32::consts::TAU / 20.0); [c * a, s * b] }).collect();
            }
            kreis.sort_unstable_by(|p, q| landstrich::math::atan2(p[1], p[0]).total_cmp(&landstrich::math::atan2(q[1], q[0])));
            for k in 0..kreis.len() {
                let (p, q) = (kreis[k], kreis[(k + 1) % kreis.len()]);
                rand(q, p, [0.5 * (p[0] + q[0]) / a, 0.5 * (p[1] + q[1]) / b], 0.01);
            }
        } else {
            for (p, q, n) in [([a, b], [a, -b], [1.0, 0.0]), ([a, -b], [-a, -b], [0.0, -1.0]), ([-a, -b], [-a, b], [-1.0, 0.0])] {
                rand(p, q, n, 0.01);
            }
            // (its front in pieces: lower before a ramp)
            if sohlen.is_empty() {
                rand([-a, b], [a, b], [0.0, 1.0], 0.01);
            }
            for (q, oben) in sohlen.iter().filter(|q| q.0[3] > b) {
                rand([q[0].max(-a), b], [q[1].min(a), b], [0.0, 1.0], oben + 0.01);
            }
        }
        // ---- its surface: room by room, under all of it the bare floor (a door's sill, a wall that fell); without rooms fields of three metres
        let ganz = alloc::vec![([-a, a, -b, b], 0.0f32)];
        let zimmer: Vec<[f32; 4]> = bl.w.a.raeume.iter().filter(|q| q.trakt as usize == n && (q.unten - t.ab).abs() < 0.3).map(|q| [q.von.0, q.bis.0, q.von.1, q.bis.1]).collect();
        let mut felder: Vec<([f32; 4], f32, bool)> = Vec::new();
        for (s, oben) in if sohlen.is_empty() { &ganz } else { &sohlen } {
            let schnitt = |q: &[f32; 4]| [q[0].max(s[0]).max(-a), q[1].min(s[1]).min(a), q[2].max(s[2]).max(-b), q[3].min(s[3]).min(b)];
            let alles = schnitt(&[-a, a, -b, b]);
            if zimmer.is_empty() && !rund {
                let je = if fein { 3.0 } else { 6.0 };
                let (nu, nv) = ((((alles[1] - alles[0]) / je) as usize).max(1), (((alles[3] - alles[2]) / je) as usize).max(1));
                for k in 0..nu * nv {
                    let teil = |lo: f32, hi: f32, i: usize, n: usize| lo + (hi - lo) * i as f32 / n as f32;
                    let (i, j) = (k % nu, k / nu);
                    felder.push(([teil(alles[0], alles[1], i, nu), teil(alles[0], alles[1], i + 1, nu), teil(alles[2], alles[3], j, nv), teil(alles[2], alles[3], j + 1, nv)], oben + 0.012, true));
                }
                continue;
            }
            if !rund {
                felder.push((alles, oben + 0.002, false));
            }
            // (a round wing's one room is all of it)
            if !rund || zimmer.len() > 1 {
                felder.extend(zimmer.iter().map(|q| (schnitt(q), oben + 0.012, true)));
            }
        }
        if rund {
            felder.push(([-a, a, -b, b], 0.002, true));
        }
        for (q, h, eigen) in felder {
            if q[1] - q[0] < 0.05 || q[3] - q[2] < 0.05 {
                continue;
            }
            let m = ort(0.5 * (q[0] + q[1]), 0.5 * (q[2] + q[3]), 0.4);
            let (nr, art) = r.raum(n as u8, m);
            let mut hell = if fein { r.licht.an(m, [0.0, 1.0, 0.0]) } else { 0.45 };
            if r.brand && m[1] > r.brand_ab {
                hell *= 0.4;
            }
            let wurf = wuerfel(r.salz ^ nr.wrapping_mul(0x51_7CC1), 11);
            // (a round one: its circle)
            let ecken: Vec<P2> = if rund && q[1] >= a && q[3] >= b { kreis.iter().map(|p| p.map(|c| 0.995 * c)).collect() } else { alloc::vec![[q[0], q[2]], [q[1], q[2]], [q[1], q[3]], [q[0], q[3]]] };
            let e: Vec<V> = ecken.iter().map(|p| ort(p[0], p[1], h)).collect();
            let uv: Vec<P2> = ecken.iter().map(|p| [p[0] + 60.0, p[1] + 60.0]).collect();
            match art {
                _ if !eigen => bp.wand(RAUMBETON, Muster::Meter(farben::belag(4, 0.9 * hell)), &e, [0.0, 1.0, 0.0], &uv),
                Some(Raumart::Stall | Raumart::Lager | Raumart::Halle) => bp.wand(RAUMBETON, Muster::Meter(farben::belag(4, hell)), &e, [0.0, 1.0, 0.0], &uv),
                Some(Raumart::Bad | Raumart::Kueche | Raumart::Laden | Raumart::Flur | Raumart::Treppenhaus | Raumart::Gewoelbe) => bp.wand(RAUMFLIESE, Muster::Meter(farben::belag(2, hell)), &e, [0.0, 1.0, 0.0], &uv),
                _ if art.is_none() && wurf < 0.5 => bp.wand(RAUMFLIESE, Muster::Meter(farben::belag(2, hell)), &e, [0.0, 1.0, 0.0], &uv),
                _ => bp.wand(RAUMBRETT, Muster::Meter(farben::belag(usize::from(wurf > 0.75), hell)), &e, [0.0, 1.0, 0.0], &uv),
            }
        }
    }
}

/// floors from above, ceilings from below; a roof's lower side
pub fn decken(bp: &mut Bauplatz, r: &mut Raumbild, innen: &Innenraum) {
    let bl = r.bl;
    for b in &bl.v {
        let dick = b.t.dick[0] + b.t.dick[1];
        let holz = b.t.bauart != Bauart::Beton;
        let salz = r.salz ^ (b.t.geschoss as u32) << 9;
        let w = |k: u32| wuerfel(salz, k);
        let nu = b.kern.nu;
        let mut v: Vec<(Vec<P2>, usize)> = Vec::new();
        match b.t.rolle {
            Rolle::Decke => {
                b.kern.stuecke(&|f| f == Feld::Da, &|k| r.raum(b.t.trakt, w_mitte(bl, b, k, 0.4 * b.e.n[1])).0 << 10 | ((k % nu / BLOCK) as u32) << 5 | (k / nu / BLOCK) as u32, &mut |p, (i, j)| v.push((p.to_vec(), j * nu + i)));
                // ---- what lies on it: boards, tiles, linoleum by rooms, in the light its room has
                let oben = b.e.n[1] > 0.0;
                // (a wing over a gateway, a tower's cabin: its front has it on beams that reach a finger's breadth into the room)
                let auf = if bl.w.trakte[b.t.trakt as usize].ab > 2.0 { 0.025 } else { 0.0 };
                let mut licht: BTreeMap<u32, f32> = BTreeMap::new();
                // (a tile may reach from one room into the next: cut under the wall between them)
                let zimmer = zimmer_auf(bl, b, if oben { auf } else { -dick - auf });
                let mut boden: Vec<(Vec<P2>, V, (u32, Option<Raumart>))> = Vec::with_capacity(v.len());
                for (p, k) in &v {
                    let vor = if oben { 0.4 } else { -dick - 0.4 };
                    let mut rest = alloc::vec![p.clone()];
                    for (nr, art, g) in &zimmer {
                        let mut neu = Vec::with_capacity(rest.len());
                        for q in rest {
                            let s = schnittmenge(&q, g);
                            let [x0, x1, y0, y1] = if s.len() > 2 { spanne(&s) } else { [0.0; 4] };
                            if (x1 - x0).min(y1 - y0) < 0.02 {
                                neu.push(q);
                                continue;
                            }
                            boden.push((s, b.e.p(0.5 * (x0 + x1), 0.5 * (y0 + y1), vor), (*nr, Some(*art))));
                            neu.extend(ohne(&q, g).into_iter().filter(|q| { let [x0, x1, y0, y1] = spanne(q); (x1 - x0).min(y1 - y0) > 0.004 }));
                        }
                        rest = neu;
                    }
                    let m = w_mitte(bl, b, *k, vor);
                    boden.extend(rest.into_iter().map(|q| (q, m, r.raum(b.t.trakt, m))));
                }
                for (p, m, (nr, art)) in &boden {
                    let (m, nr, art) = (*m, *nr, *art);
                    let o: Vec<V> = p.iter().map(|q| b.e.p(q[0], q[1], if oben { auf } else { -dick - auf })).collect();
                    let hell = match licht.get(&nr) { Some(h) => *h, None => { let h = r.raumlicht(nr, m); licht.insert(nr, h); h } };
                    let q = wuerfel(r.salz ^ nr.wrapping_mul(0x51_7CC1), 11);
                    let belag = match art { Some(Raumart::Bad | Raumart::Kueche) => 2, Some(Raumart::Klasse | Raumart::Buero) => 3, _ if !holz && q < 0.5 => 2 + usize::from(w(3) < 0.6), _ => usize::from(q > 0.75) };
                    let stoff = match belag { 0 | 1 => RAUMBRETT, 2 => RAUMFLIESE, _ => RAUM };
                    let uv: Vec<P2> = p.iter().map(|q| [q[0] + 3.0, q[1] + 60.0]).collect();
                    let hell = if r.brand { 0.35 * hell } else { hell };
                    // (under the roof nobody lays tiles: the bare screed)
                    if !holz && b.e.o[1] - bl.null[1] > bl.w.trakte[b.t.trakt as usize].traufe() - 0.6 {
                        r.stueck(bp, f::BETON, &o, [0.0, 1.0, 0.0]);
                    } else {
                        bp.wand(stoff, Muster::Meter(farben::belag(belag, hell)), &o, [0.0, 1.0, 0.0], &uv);
                    }
                }
                for (p, _) in &v {
                    let u: Vec<V> = p.iter().map(|q| b.e.p(q[0], q[1], if oben { -dick } else { 0.0 })).collect();
                    r.stueck(bp, f::GIPS, &u, [0.0, -1.0, 0.0]);
                }
            }
            Rolle::Dach => {
                // (where its tiles lie: laths and boards from below; where only the rafters are left one looks through)
                let flach = b.e.n[1] > 0.97;
                let riss: &Riss = if holz { &b.schale } else { &b.kern };
                riss.stuecke(&|f| f == Feld::Da, &|k| ((k % nu / BLOCK) as u32) << 8 | (k / nu / BLOCK) as u32, &mut |p, (i, j)| v.push((p.to_vec(), j * nu + i)));
                let (tief, k) = if holz && !flach { (0.05, f::BALKEN) } else { (dick, if b.t.bauart == Bauart::Blech { f::STAHL } else { f::GIPS }) };
                let n = b.e.n.map(|v| -v);
                for (p, k0) in &v {
                    let p = match &b.umriss { Some(g) => schnittmenge(p, g), None => if bl.w.a.fuell[b.t.erste as usize + k0] == Fuell::Leer { continue } else { p.clone() } };
                    let e: Vec<V> = p.iter().map(|q| b.e.p(q[0], q[1], -tief)).collect();
                    // (none of it in another wing's rooms)
                    for e in innen.ohne(bl, b.t.trakt, &e) {
                        r.stueck(bp, k, &e, n);
                    }
                }
            }
            _ => {}
        }
    }
}

/// the rooms on a floor, a little way under the walls round them: their numbers, kinds, corners in the sheet (counter-clockwise)
fn zimmer_auf(bl: &Blaetter, b: &Blatt, auf: f32) -> Vec<(u32, Raumart, Vec<P2>)> {
    let y = b.e.o[1] - bl.null[1] + auf * b.e.n[1];
    bl.w.a.raeume.iter().enumerate().filter(|(_, r)| r.trakt == b.t.trakt && (r.unten - y).abs() < 0.3).map(|(n, r)| {
        let t = &bl.w.trakte[r.trakt as usize];
        let h = 0.05;
        let mut g: Vec<P2> = [(r.von.0 - h, r.von.1 - h), (r.bis.0 + h, r.von.1 - h), (r.bis.0 + h, r.bis.1 + h), (r.von.0 - h, r.bis.1 + h)].iter().map(|(u, v)| {
            let d = minus(plus(bl.null, [t.x - t.hin.1 * u + t.hin.0 * v, y, t.z + t.hin.0 * u + t.hin.1 * v]), b.e.o);
            [punkt(d, b.e.u), punkt(d, b.e.v)]
        }).collect();
        if (g[1][0] - g[0][0]) * (g[2][1] - g[1][1]) - (g[1][1] - g[0][1]) * (g[2][0] - g[1][0]) < 0.0 {
            g.reverse();
        }
        (n as u32 + 1, r.art, g)
    }).collect()
}

/// a tile's middle, so far over its sheet
fn w_mitte(bl: &Blaetter, b: &Blatt, k: usize, vor: f32) -> V {
    let m = bl.w.a.mitte(&b.t, k % b.t.nu(), k / b.t.nu());
    b.e.p(m[0], m[1], vor)
}

/// flights of stairs, their strings and rails
pub fn treppen(bp: &mut Bauplatz, r: &mut Raumbild) {
    let bl = r.bl;
    for t in &bl.w.a.treppen {
        let o = plus(bl.null, t.fuss);
        // (where what it leads to is gone it fell with it)
        let steht = |s: f32| {
            let p = [o[0] + t.hin.0 * t.lang * s, o[1] + t.hoch * s, o[2] + t.hin.1 * t.lang * s];
            bl.steht_bei(p, 1.1, &[Rolle::Decke, Rolle::Innen, Rolle::Aussen], usize::MAX)
        };
        let ganz = steht(1.0);
        if !ganz && !steht(0.0) && (t.geschoss > 0 || t.hoch == 0.0) {
            continue;
        }
        let q = (-t.hin.1, t.hin.0);
        let halb = 0.5 * t.breit;
        let p = |a: f32, b: f32, y: f32| [o[0] + t.hin.0 * a + q.0 * b, o[1] + y, o[2] + t.hin.1 * a + q.1 * b];
        if t.hoch == 0.0 {
            // ---- a landing
            let (tritt, wange) = if r.holzdecken() { (f::DIELE, f::NUSS) } else { (f::BETON, f::GIPS) };
            r.quader(bp, wange, p(0.5 * t.lang, 0.0, -0.10), mal([t.hin.0, 0.0, t.hin.1], 0.5 * t.lang), [0.0, 0.085, 0.0], mal([q.0, 0.0, q.1], halb));
            r.stueck(bp, tritt, &[p(0.0, -halb, 0.0), p(0.0, halb, 0.0), p(t.lang, halb, 0.0), p(t.lang, -halb, 0.0)], [0.0, 1.0, 0.0]);
            continue;
        }
        if t.glatt {
            // ---- a ramp down to a gate, the floor's edge beside it
            let n = super::form::einheit([-t.hin.0 * t.hoch, t.lang, -t.hin.1 * t.hoch]);
            let l = t.breit;
            bp.wand(RAUMBETON, Muster::Meter(farben::belag(4, 0.6)), &[p(0.0, -halb, 0.004), p(0.0, halb, 0.004), p(t.lang, halb, t.hoch + 0.004), p(t.lang, -halb, t.hoch + 0.004)], n, &[[0.0, 0.0], [l, 0.0], [l, t.lang], [0.0, t.lang]]);
            for s in [-1.0f32, 1.0] {
                r.stueck(bp, f::BETON, &[p(0.0, s * halb, 0.0), p(0.0, s * halb, t.hoch), p(t.lang, s * halb, t.hoch)], [-q.0 * s, 0.0, -q.1 * s]);
            }
            continue;
        }
        let bis = if ganz { 1.0 } else { 0.35 + 0.3 * wuerfel(r.salz, 700 + t.geschoss as u32) };
        let zahl = ((t.hoch / 0.18) as usize).max(3);
        let (l, h) = (t.lang / zahl as f32, t.hoch / zahl as f32);
        let holz = r.holzdecken();
        let (tritt, wange) = if holz { (f::DIELE, f::NUSS) } else { (f::BETON, f::GIPS) };
        let (vor, hoch) = ([-t.hin.0, 0.0, -t.hin.1], [0.0, 1.0, 0.0]);
        for i in 0..(zahl as f32 * bis) as usize {
            let (a0, a1, y0, y1) = (i as f32 * l, (i + 1) as f32 * l, i as f32 * h, (i + 1) as f32 * h);
            r.stueck(bp, tritt, &[p(a0, -halb, y1), p(a0, halb, y1), p(a1, halb, y1), p(a1, -halb, y1)], hoch);
            r.stueck(bp, wange, &[p(a0, -halb, y0), p(a0, halb, y0), p(a0, halb, y1), p(a0, -halb, y1)], vor);
        }
        let ende = t.lang * bis;
        for s in [-1.0f32, 1.0] {
            let n = [q.0 * s, 0.0, q.1 * s];
            let e = |a: f32, y: f32| p(a, s * halb, y);
            let steig = t.hoch / t.lang;
            r.stueck(bp, wange, &[e(0.0, -0.05), e(ende, ende * steig - 0.25), e(ende, ende * steig + 0.05), e(0.0, h + 0.05)], n);
            // (a rail with its posts)
            let hl = |a: f32| p(a, s * (halb - 0.03), a * steig + 1.0);
            bp.stab(GLATT, farben::HOLZ_DUNKEL, hl(0.0), hl(ende), 0.055);
            for k in 0..=(ende / 0.8) as usize {
                let a = (k as f32 * 0.8).min(ende);
                bp.stab(GLATT, farben::HOLZ_DUNKEL, p(a, s * (halb - 0.03), a * steig), hl(a), 0.03);
            }
        }
        // (from below)
        let steig = t.hoch / t.lang;
        let n = super::form::einheit([t.hin.0 * steig, -1.0, t.hin.1 * steig]);
        r.stueck(bp, wange, &[p(0.1, -halb, -0.02), p(0.1, halb, -0.02), p(ende, halb, ende * steig - 0.22), p(ende, -halb, ende * steig - 0.22)], n);
    }
}

/// a lamp under the ceiling of each room.  Where the lit ones hang (as many burn in the evening as the painted panes have)
pub fn lampen(bp: &mut Bauplatz, r: &mut Raumbild) -> Vec<V> {
    let bl = r.bl;
    let mut v = Vec::new();
    for (n, q) in bl.w.a.raeume.iter().enumerate() {
        let (b, t) = (q.bis.0 - q.von.0, q.bis.1 - q.von.1);
        if q.oben - q.unten < 2.0 || r.brand {
            continue;
        }
        // (in a large room several, in rows)
        let (nb, nt) = (((b.abs() / 5.5) as usize + 1).min(4), ((t.abs() / 5.5) as usize + 1).min(4));
        for k in 0..nb * nt {
            let f = [(k % nb) as f32 + 0.5, (k / nb) as f32 + 0.5];
            let mut o = plus(bl.null, raumort(bl, q, [f[0] / nb as f32, f[1] / nt as f32], q.oben));
            // (in a hall, a nave on a long cord: its light reaches six metres)
            let hoch = (0.22 * (q.oben - q.unten)).clamp(0.35, 1.4).max(q.oben - q.unten - 3.6);
            // (from what is over it, in a hall from its roof)
            let Some(h) = bl.decke_ueber([o[0], o[1] - 0.8, o[2]]).filter(|h| h - o[1] < 6.0) else { continue };
            let u = [o[0], o[1].min(h) - hoch, o[2]];
            // (its cord goes on into what it hangs from)
            o[1] = h + 0.18;
            bp.stab(GLATT, farben::RUSS, o, u, 0.012);
            // (its shade: a cone, bright from below)
            let farbe = [f::CREME, f::STOFF_ROT, f::SALBEI, f::GIPS][(r.salz as usize ^ n * 7) % 4];
            const ECKEN: usize = 8;
            let ring = |i: usize, rad: f32, h: f32| { let (s, c) = landstrich::math::sin_cos(i as f32 / ECKEN as f32 * core::f32::consts::TAU); [u[0] + c * rad, u[1] + h, u[2] + s * rad] };
            for i in 0..ECKEN {
                let (s, c) = landstrich::math::sin_cos((i as f32 + 0.5) / ECKEN as f32 * core::f32::consts::TAU);
                let e = [ring(i, 0.19, -0.13), ring(i + 1, 0.19, -0.13), ring(i + 1, 0.05, 0.02), ring(i, 0.05, 0.02)];
                r.stueck(bp, farbe, &e, super::form::einheit([c, 0.9, s]));
                bp.flaeche(RAUM, &[u, ring(i, 0.18, -0.12), ring(i + 1, 0.18, -0.12)], [0.0, -1.0, 0.0], &[farben::innen(f::CREME, 1.0); 3]);
            }
            if wuerfel(r.salz ^ n as u32 * 0x51_7CC1, 340) < 0.42 {
                v.push([u[0], u[1] - 0.16, u[2]]);
            }
        }
    }
    v
}

/// a place of a room: how far across it, along it (0 .. 1), so high (the building's frame)
fn raumort(bl: &Blaetter, q: &landstrich::aufbau::Raum, f: P2, y: f32) -> V {
    let t = &bl.w.trakte[q.trakt as usize];
    let (a, b) = (q.von.0 + (q.bis.0 - q.von.0) * f[0], q.von.1 + (q.bis.1 - q.von.1) * f[1]);
    // (rooms are rectangles of their wing's plan: across, out of its front)
    [t.x - t.hin.1 * a + t.hin.0 * b, y, t.z + t.hin.0 * a + t.hin.1 * b]
}
