// zerstoerung/tragwerk -- what still stands of a building: from the ground up, how far each tile carries sideways, what falls when nothing does
//
//   Gruendung   once a building is hit: which tile stands on which (its floors' edges say so already: Aufbau::stuetzen); as built all of it stands,
//               so whatever the rules below would drop as it is gets the span or the hold it needs
//   Rechnung    the forces of one building, sheet by sheet, over as many ticks as its size takes
//   fallen      the tiles without a force, those that stand as needles, crumbs, chimneys that lost their roof
//
// A force is a length (m): so far a tile may still hang on beside one that has something under it.  It goes up through a wall row by row; an opening
// hands it on as long as both its sides stand (its lintel); a row that lost most of its stones about a place carries nothing there any more.
// Floors and roofs get it where a wall that stands is under them and hand it on as far as their beams span.

use alloc::vec::Vec;

use landstrich::aufbau::{rauschen, Bauart, Fuell, Rolle, Tafel};

use super::werk::{liegt, Werk, WEG};

/// it stands on the ground (Werk::traeger)
pub(super) const BODEN: u32 = u32::MAX;
/// a wall's row carries what is over it as long as so much of it stands within so many metres to both sides
const REIHE: f32 = 0.30;
const UM: f32 = 3.0;
/// a piece of wall that nothing holds sideways stands so many times higher than it is wide
const SCHLANK: f32 = 7.0;
/// what hangs together of a sheet and is smaller than this falls (m²)
const KRUEMEL: f32 = 0.8;
/// a chimney without a roof breaks off so high over the last floor
const SCHLOT: f32 = 2.5;

#[derive(Clone, Debug, Default)]
pub(super) struct Rechnung {
    pub kraft: Vec<f32>,
    /// the next sheet of Werk::reihe
    pub n: usize,
}

/// the numbers of the tiles that fall
pub(super) type Faellt = Vec<u32>;

/// an opening that is still framed: it hands on what its two sides carry
#[inline]
fn rahmen(w: &Werk, n: usize) -> bool {
    match w.a.fuell[n] {
        Fuell::Stoff => false,
        Fuell::Leer => true,
        _ => w.heil || w.stand[n] != WEG,
    }
}

impl Rechnung {
    pub fn neu(w: &Werk) -> Rechnung {
        Rechnung { kraft: alloc::vec![0.0; w.a.fuell.len()], n: 0 }
    }

    /// the next sheet -> how many tiles that cost; None: all are done
    pub fn weiter(&mut self, w: &Werk) -> Option<usize> {
        let n = *w.reihe.get(self.n)? as usize;
        self.n += 1;
        let t = &w.a.tafeln[n];
        if liegt(t.rolle) { platte(w, n, &mut self.kraft) } else { wand(w, n, &mut self.kraft) }
        Some(t.nu() * t.nv() * if liegt(t.rolle) { 2 } else { 1 })
    }
}

fn traeger<'a>(w: &'a Werk, n: usize) -> &'a [[u32; 2]] {
    let b = &w.blatt[n];
    &w.traeger[b.von as usize..b.bis as usize]
}

/// a wall, a chimney, a column: row by row from below
fn wand(w: &Werk, n: usize, kraft: &mut [f32]) {
    let t = &w.a.tafeln[n];
    let b = &w.blatt[n];
    let (nu, nv, erste) = (t.nu(), t.nv(), t.erste as usize);
    let lx = w.a.linien_x(t);
    let mut auf = traeger(w, n).iter().peekable();
    let breit = lx[nu] > 5.0 && matches!(t.rolle, Rolle::Aussen | Rolle::Innen);
    // (which tiles of the row below hand something up)
    let mut unten = alloc::vec![false; nu];
    // (lengths from the row's beginning: of stones it had, of stones that carry)
    let mut war = alloc::vec![0.0f32; nu + 1];
    let mut ist = alloc::vec![0.0f32; nu + 1];
    for j in 0..nv {
        let ab = erste + j * nu;
        for i in 0..nu {
            kraft[ab + i] = if w.steht(ab + i) && (unten[i] || j == 0 && b.grund) { b.weit } else { 0.0 };
        }
        while let Some(q) = auf.next_if(|q| (q[0] as usize) < ab + nu) {
            if (q[1] == BODEN || kraft[q[1] as usize] > 0.0) && w.steht(q[0] as usize) {
                kraft[q[0] as usize] = b.weit;
            }
        }
        let k = &mut kraft[ab..ab + nu];
        for i in 1..nu {
            let v = k[i - 1] - 0.5 * (lx[i + 1] - lx[i - 1]);
            if v > k[i] && w.steht(ab + i) {
                k[i] = v;
            }
        }
        for i in (0..nu - 1).rev() {
            let v = k[i + 1] - 0.5 * (lx[i + 2] - lx[i]);
            if v > k[i] && w.steht(ab + i) {
                k[i] = v;
            }
        }
        // ---- openings between two sides that stand
        let mut i = 0;
        while i < nu {
            if !rahmen(w, ab + i) {
                i += 1;
                continue;
            }
            let e = (i..nu).find(|m| !rahmen(w, ab + m)).unwrap_or(nu);
            if i > 0 && e < nu && k[i - 1] > 0.0 && k[e] > 0.0 {
                k[i..e].fill(1e-3);
            }
            i = e;
        }
        // ---- what of it carries the next row
        for i in 0..nu {
            unten[i] = k[i] > 0.0;
            if breit {
                let l = lx[i + 1] - lx[i];
                let stein = w.a.fuell[ab + i] == Fuell::Stoff;
                war[i + 1] = war[i] + if stein { l } else { 0.0 };
                ist[i + 1] = ist[i] + if stein && k[i] > 0.0 { l } else { 0.0 };
            }
        }
        if breit && ist[nu] < war[nu] - 0.01 {
            let (mut a, mut e) = (0, 0);
            for i in 0..nu {
                let m = 0.5 * (lx[i] + lx[i + 1]);
                while lx[a + 1] < m - UM {
                    a += 1;
                }
                while e < nu && lx[e] < m + UM {
                    e += 1;
                }
                unten[i] &= ist[e] - ist[a] >= REIHE * (war[e] - war[a]);
            }
        }
    }
}

/// a floor, a slope of a roof: from what stands under it
fn platte(w: &Werk, n: usize, kraft: &mut [f32]) {
    let t = &w.a.tafeln[n];
    let weit = w.blatt[n].weit;
    let (nu, nv, erste) = (t.nu(), t.nv(), t.erste as usize);
    let (lx, ly) = (w.a.linien_x(t), w.a.linien_y(t));
    kraft[erste..erste + nu * nv].fill(0.0);
    for q in traeger(w, n) {
        if (q[1] == BODEN || kraft[q[1] as usize] > 0.0) && w.steht(q[0] as usize) {
            kraft[q[0] as usize] = weit;
        }
    }
    let k = &mut kraft[erste..erste + nu * nv];
    for _ in 0..2 {
        for j in 0..nv {
            for i in 0..nu {
                let q = j * nu + i;
                if w.steht(erste + q) {
                    let mut m = k[q];
                    if i > 0 {
                        m = m.max(k[q - 1] - 0.5 * (lx[i + 1] - lx[i - 1]));
                    }
                    if j > 0 {
                        m = m.max(k[q - nu] - 0.5 * (ly[j + 1] - ly[j - 1]));
                    }
                    k[q] = m;
                }
            }
        }
        for j in (0..nv).rev() {
            for i in (0..nu).rev() {
                let q = j * nu + i;
                if w.steht(erste + q) {
                    let mut m = k[q];
                    if i + 1 < nu {
                        m = m.max(k[q + 1] - 0.5 * (lx[i + 2] - lx[i]));
                    }
                    if j + 1 < nv {
                        m = m.max(k[q + nu] - 0.5 * (ly[j + 2] - ly[j]));
                    }
                    k[q] = m;
                }
            }
        }
    }
}

// ---- as it was built

/// a tile of another sheet that stands under a place (walls' feet, what hangs over a neighbour's roof): the wall it goes on from, else a floor or a roof
fn darunter(w: &Werk, unter: &[u16], p: [f32; 3], nah: f32) -> Option<u32> {
    let mut best: Option<(f32, u32)> = None;
    for &m in unter {
        let (t, b) = (&w.a.tafeln[m as usize], &w.blatt[m as usize]);
        if (0..3).any(|k| p[k] < b.lo[k] - nah || p[k] > b.hi[k] + nah) {
            continue;
        }
        let [x, y, tief] = t.darin(p);
        let dick = t.dick[0] + t.dick[1];
        let (lx, ly) = (w.a.linien_x(t), w.a.linien_y(t));
        let (lang, hoch) = (lx[lx.len() - 1], ly[ly.len() - 1]);
        if x < -nah || x > lang + nah || y < -nah || y > hoch + nah {
            continue;
        }
        let ab = if liegt(t.rolle) { tief.abs() + 0.2 } else { (tief - 0.5 * dick).abs() - 0.5 * dick };
        // (nothing stands on what begins over it)
        if ab > nah || !liegt(t.rolle) && t.o[1] > p[1] - 0.05 {
            continue;
        }
        let y = if liegt(t.rolle) { y } else { y - 0.25 };
        let Some((i, j)) = w.a.kachel(t, x.clamp(0.01, lang - 0.01), y.clamp(0.01, hoch - 0.01)) else { continue };
        let q = t.nr(i, j);
        if w.a.fuell[q] == Fuell::Stoff && best.is_none_or(|b| ab < b.0) {
            best = Some((ab, q as u32));
        }
    }
    best.map(|b| b.1)
}

/// the sheets that may stand under one at all
fn nachbarn(w: &Werk, n: usize, nah: f32, out: &mut Vec<u16>) {
    let a = &w.blatt[n];
    out.clear();
    out.extend(w.blatt.iter().enumerate().filter(|(m, b)| *m != n && (0..3).all(|k| a.lo[k] - nah <= b.hi[k] && a.hi[k] + nah >= b.lo[k])).map(|(m, _)| m as u16));
}

/// which sheet's forces are worked out when: walls that stand on the ground, then storey by storey a floor and what stands on it, the roofs last
fn rang(w: &Werk, n: usize) -> i32 {
    let t = &w.a.tafeln[n];
    let hoch = (t.o[1] * 100.0) as i32;
    match t.rolle {
        Rolle::Dach => 100_000_000 + hoch,
        Rolle::Decke => 1_000 + 10 * hoch + 1,
        _ if w.blatt[n].grund => hoch - 1_000,
        // (a storey's walls stand on its floor, which lies a hand under them or level with them)
        _ => 1_000 + 10 * (hoch + 45) + 2,
    }
}

fn ordnen(w: &mut Werk, alle: &mut Vec<[u32; 2]>) {
    alle.sort_unstable();
    alle.dedup();
    let mut k = 0;
    for (t, b) in w.a.tafeln.iter().zip(w.blatt.iter_mut()) {
        let ende = t.erste + (t.nu() * t.nv()) as u32;
        b.von = k as u32;
        while k < alle.len() && alle[k][0] < ende {
            k += 1;
        }
        b.bis = k as u32;
    }
    w.traeger.clone_from(alle);
}

/// what stands on what, found out once a building is hit: as it was built all of it stands
#[derive(Clone, Debug)]
pub(super) struct Gruendung {
    alle: Vec<[u32; 2]>,
    /// each sheet's own reach
    weite: Vec<f32>,
    r: Rechnung,
    runde: usize,
    teil: Teil,
    /// (what is found in this round; the sheets about the one it is at)
    neu: Vec<[u32; 2]>,
    fehlt: bool,
    um: Vec<u16>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Teil {
    /// the feet of a sheet
    Fuss(usize),
    Kraft,
    /// what of a sheet has nothing under it after a round
    Suchen(usize),
}

impl Gruendung {
    /// the floors' edges, the feet of the walls that stand on something else than the ground
    pub fn neu(w: &mut Werk) -> Gruendung {
        let mut reihe: Vec<u16> = (0..w.a.tafeln.len() as u16).collect();
        reihe.sort_by_key(|n| (rang(w, *n as usize), *n));
        w.reihe = reihe;
        Gruendung { alle: w.a.stuetzen.clone(), weite: w.blatt.iter().map(|b| b.weit).collect(), r: Rechnung::default(), runde: 0, teil: Teil::Fuss(0), neu: Vec::new(), fehlt: false, um: Vec::new() }
    }

    /// a round of forces from the beginning (floors: how far they really span is asked first)
    fn runde(&mut self, w: &mut Werk) -> usize {
        ordnen(w, &mut self.alle);
        for (t, b) in w.a.tafeln.iter().zip(w.blatt.iter_mut()) {
            if liegt(t.rolle) {
                b.weit = WEIT;
            }
        }
        (self.r, self.teil) = (Rechnung::neu(w), Teil::Kraft);
        w.stand.len() / 4 + self.alle.len()
    }

    /// on with it -> how many tiles were looked at; None: done
    pub fn weiter(&mut self, w: &mut Werk) -> Option<usize> {
        match self.teil {
            Teil::Fuss(n) => {
                let Some(t) = w.a.tafeln.get(n) else { return Some(self.runde(w)) };
                self.teil = Teil::Fuss(n + 1);
                if liegt(t.rolle) || w.blatt[n].grund {
                    return Some(1);
                }
                nachbarn(w, n, 0.5, &mut self.um);
                for i in 0..t.nu() {
                    let q = t.nr(i, 0);
                    if w.a.fuell[q] == Fuell::Stoff {
                        let p = t.ort(w.a.mitte(t, i, 0)[0], 0.0, 0.5 * (t.dick[0] + t.dick[1]));
                        if let Some(m) = darunter(w, &self.um, p, 0.5) {
                            self.alle.push([q as u32, m]);
                        }
                    }
                }
                Some(t.nu() * 8 + w.blatt.len())
            }
            Teil::Kraft => {
                w.heil = true;
                let k = self.r.weiter(w);
                w.heil = false;
                if k.is_none() {
                    (self.teil, self.fehlt) = (Teil::Suchen(0), false);
                }
                Some(k.unwrap_or(1))
            }
            Teil::Suchen(n) if n < w.a.tafeln.len() => {
                self.teil = Teil::Suchen(n + 1);
                Some(self.suchen(w, n))
            }
            _ if !self.fehlt || self.runde > 5 => {
                w.gegruendet = true;
                None
            }
            _ => {
                let mut neu = core::mem::take(&mut self.neu);
                self.alle.append(&mut neu);
                self.runde += 1;
                Some(self.runde(w))
            }
        }
    }

    fn suchen(&mut self, w: &mut Werk, n: usize) -> usize {
        let t = w.a.tafeln[n];
        let mut fern = 0.0f32;
        let nah = [0.6, 1.2, 2.4][self.runde.min(2)];
        let mut wie = t.nu() * t.nv();
        let mut erster = true;
        for j in 0..t.nv() {
            for i in 0..t.nu() {
                let q = t.nr(i, j);
                if w.a.fuell[q] != Fuell::Stoff {
                    continue;
                }
                if self.r.kraft[q] > 0.0 {
                    fern = fern.max(WEIT - self.r.kraft[q]);
                    continue;
                }
                self.fehlt = true;
                // (of what hangs together its lowest or outermost tiles are enough)
                let an = |a: usize, b: usize| w.a.fuell[t.nr(a, b)] == Fuell::Stoff && self.r.kraft[t.nr(a, b)] <= 0.0;
                if self.runde < 3 && j > 0 && an(i, j - 1) && (!liegt(t.rolle) || i > 0 && i + 1 < t.nu() && j + 1 < t.nv()) {
                    continue;
                }
                if self.runde > 3 {
                    self.neu.push([q as u32, BODEN]);
                    continue;
                }
                if erster {
                    nachbarn(w, n, nah, &mut self.um);
                    erster = false;
                }
                wie += 8;
                let m = w.a.mitte(&t, i, j);
                let p = t.ort(m[0], w.a.linien_y(&t)[j], 0.5 * (t.dick[0] + t.dick[1]));
                match darunter(w, &self.um, p, nah) {
                    Some(m) => self.neu.push([q as u32, m]),
                    None if self.runde == 3 => self.neu.push([q as u32, BODEN]),
                    None => {}
                }
            }
        }
        if liegt(t.rolle) {
            w.blatt[n].weit = self.weite[n].max(fern + 0.3);
        }
        wie
    }
}

/// longer than any beam (m)
const WEIT: f32 = 1.0e4;

// ---- what falls

/// how far up a wall a floor that stands holds it: the height of its highest floor at a place of its outside (none: 0)
fn hoechste_decke(w: &Werk, trakt: u8) -> f32 {
    let mut y = 0.0f32;
    for t in w.a.tafeln.iter().filter(|t| t.rolle == Rolle::Decke && t.trakt == trakt) {
        if t.o[1] <= y {
            continue;
        }
        let (von, bis) = (t.erste as usize, t.erste as usize + t.nu() * t.nv());
        let da = (von..bis).filter(|n| w.steht(*n)).count();
        if 4 * da > bis - von {
            y = t.o[1];
        }
    }
    y
}

/// the tiles that have no force left; and of what has one: needles, chimneys without a roof, crumbs
pub(super) fn fallen(w: &Werk, kraft: &[f32]) -> Faellt {
    let mut v: Faellt = Vec::new();
    let mut weg: Vec<bool> = Vec::new();
    let mut hoehe: Vec<f32> = Vec::new();
    for t in &w.a.tafeln {
        let (nu, nv, erste) = (t.nu(), t.nv(), t.erste as usize);
        let versehrt = w.stand[erste..erste + nu * nv].contains(&WEG);
        weg.clear();
        weg.extend((erste..erste + nu * nv).map(|n| w.steht(n) && kraft[n] <= 0.0));
        let steht = |weg: &[bool], q: usize| w.steht(erste + q) && !weg[q];
        if t.rolle == Rolle::Kamin {
            kamin(w, t, &mut weg);
        } else if versehrt && !liegt(t.rolle) {
            nadeln(w, t, &mut weg, &mut hoehe);
        }
        if versehrt || weg.contains(&true) {
            kruemel(w, t, &mut weg, &steht);
        }
        v.extend((0..nu * nv).filter(|q| weg[*q]).map(|q| (erste + q) as u32));
    }
    v
}

/// a burst in a building without a roof: walls that stand free about it lose their gable, later one hit of three takes a storey over the last floor
/// -> the tiles
pub(super) fn wackeln(w: &Werk, p: [f32; 3], weit: f32, nr: u32) -> Faellt {
    let mut v: Faellt = Vec::new();
    for (n, t) in w.a.tafeln.iter().enumerate().filter(|(_, t)| t.rolle == Rolle::Aussen) {
        let b = &w.blatt[n];
        if (0..3).step_by(2).any(|k| p[k] < b.lo[k] - weit || p[k] > b.hi[k] + weit) {
            continue;
        }
        let (nu, nv, erste) = (t.nu(), t.nv(), t.erste as usize);
        let (lx, ly) = (w.a.linien_x(t), w.a.linien_y(t));
        let Some(oben) = (0..nv).rev().find(|j| (0..nu).any(|i| w.steht(erste + j * nu + i))) else { continue };
        let hoch = t.o[1] + ly[oben + 1];
        let traufe = w.trakte.get(t.trakt as usize).map_or(hoch, |t| t.traufe());
        let halt = hoechste_decke(w, t.trakt) + 0.3;
        let salz = super::hash(nr, w.nr.1, n as u32);
        let ab = if hoch > traufe + 0.6 {
            traufe
        } else if salz % 3 == 0 && hoch > halt + 1.0 {
            (hoch - 3.0).max(halt)
        } else {
            continue;
        };
        for j in 0..=oben {
            for i in 0..nu {
                let m = [0.5 * (lx[i] + lx[i + 1]), 0.5 * (ly[j] + ly[j + 1])];
                let q = erste + j * nu + i;
                // (it breaks along no straight line)
                if t.o[1] + m[1] > (ab + 1.6 * (rauschen(m[0], 0.0, 1.8, salz) - 0.35)).max(halt) && w.steht(q) {
                    v.push(q as u32);
                }
            }
        }
    }
    v
}

fn kamin(w: &Werk, t: &Tafel, weg: &mut [bool]) {
    // (is there a roof about it?)
    let ly = w.a.linien_y(t);
    let fuss = t.ort(0.5 * w.a.linien_x(t)[t.nu()], 0.0, 0.2);
    let mut oben = 0.0f32;
    for (d, b) in w.a.tafeln.iter().zip(&w.blatt).filter(|(d, _)| d.rolle == Rolle::Dach) {
        if fuss[0] < b.lo[0] - 1.0 || fuss[0] > b.hi[0] + 1.0 || fuss[2] < b.lo[2] - 1.0 || fuss[2] > b.hi[2] + 1.0 {
            continue;
        }
        let (lx, ly) = (w.a.linien_x(d), w.a.linien_y(d));
        for j in 0..d.nv() {
            for i in 0..d.nu() {
                let m = [0.5 * (lx[i] + lx[i + 1]), 0.5 * (ly[j] + ly[j + 1])];
                let p = [d.o[0] + d.u[0] * m[0] + d.v[0] * m[1], d.o[1] + d.v[1] * m[1], d.o[2] + d.u[2] * m[0] + d.v[2] * m[1]];
                if p[1] > oben && (p[0] - fuss[0]).abs() < 2.0 && (p[2] - fuss[2]).abs() < 2.0 && w.steht(d.nr(i, j)) {
                    oben = p[1];
                }
            }
        }
    }
    let bis = (oben + 1.9).max(hoechste_decke(w, t.trakt) + SCHLOT);
    for j in 0..t.nv() {
        if t.o[1] + ly[j] > bis {
            for i in 0..t.nu() {
                weg[j * t.nu() + i] = w.steht(t.nr(i, j));
            }
        }
    }
}

/// pieces of a wall much higher than they are wide, with no floor that holds them
fn nadeln(w: &Werk, t: &Tafel, weg: &mut [bool], hoehe: &mut Vec<f32>) {
    let (nu, nv, erste) = (t.nu(), t.nv(), t.erste as usize);
    let (lx, ly) = (w.a.linien_x(t), w.a.linien_y(t));
    let halt = hoechste_decke(w, t.trakt) - t.o[1];
    // (from above: how high what stands reaches over each column)
    hoehe.clear();
    hoehe.resize(nu, 0.0);
    for j in (0..nv).rev() {
        let da = |weg: &[bool], i: usize| { let q = j * nu + i; w.a.fuell[erste + q] == Fuell::Stoff && w.stand[erste + q] != WEG && !weg[q] || rahmen(w, erste + q) && w.a.fuell[erste + q] != Fuell::Leer };
        let mut i = 0;
        while i < nu {
            if !da(weg, i) {
                hoehe[i] = 0.0;
                i += 1;
                continue;
            }
            let e = (i..nu).find(|m| !da(weg, *m)).unwrap_or(nu);
            let oben = hoehe[i..e].iter().fold(ly[j + 1], |a, b| a.max(*b));
            let breit = lx[e] - lx[i];
            // (what stands at a corner leans on the other wall: twice as high)
            let mal = if i == 0 || e == nu { 2.0 * SCHLANK } else { SCHLANK };
            if oben > halt + 0.8 && oben - ly[j].max(halt) > mal * breit * if t.bauart == Bauart::Beton { 1.5 } else { 1.0 } {
                // (everything of it over this row)
                for q in j..nv {
                    for m in i..e {
                        weg[q * nu + m] |= w.steht(erste + q * nu + m) && ly[q] >= halt;
                    }
                }
                hoehe[i..e].fill(0.0);
            } else {
                hoehe[i..e].fill(oben);
            }
            i = e;
        }
    }
}

/// what hangs together of a sheet and is too small to stay
fn kruemel(w: &Werk, t: &Tafel, weg: &mut [bool], steht: &dyn Fn(&[bool], usize) -> bool) {
    let (nu, nv) = (t.nu(), t.nv());
    // (openings with their frames hold together what is beside them)
    let da = |weg: &[bool], q: usize| steht(weg, q) || rahmen(w, t.erste as usize + q) && w.a.fuell[t.erste as usize + q] != Fuell::Leer;
    let hat_steine = (0..nu * nv).any(|q| w.a.fuell[t.erste as usize + q] == Fuell::Stoff);
    let mut gesehen = alloc::vec![false; nu * nv];
    let mut stapel: Vec<u32> = Vec::new();
    let mut teil: Vec<u32> = Vec::new();
    for s in 0..nu * nv {
        if gesehen[s] || !da(weg, s) {
            continue;
        }
        gesehen[s] = true;
        stapel.push(s as u32);
        teil.clear();
        let (mut flaeche, mut steine) = (0.0, 0u32);
        while let Some(q) = stapel.pop() {
            teil.push(q);
            let (i, j) = (q as usize % nu, q as usize / nu);
            flaeche += w.a.flaeche(t, i, j);
            steine += u32::from(steht(weg, q as usize));
            let mut hin = |ja: bool, m: usize| {
                if ja && !gesehen[m] && da(weg, m) {
                    gesehen[m] = true;
                    stapel.push(m as u32);
                }
            };
            let q = q as usize;
            hin(i > 0, q.wrapping_sub(1));
            hin(i + 1 < nu, q + 1);
            hin(j > 0, q.wrapping_sub(nu));
            hin(j + 1 < nv, q + nu);
        }
        // (a frame no stone holds any more goes with the crumbs)
        if (flaeche < KRUEMEL || steine == 0) && teil.len() < nu * nv && (steine > 0 || hat_steine) {
            for q in &teil {
                weg[*q as usize] = true;
            }
        }
    }
}

/// (tests, tools) a building as it was built: its tiles, those that hold on nothing but a rule, those that would fall all the same
#[derive(Clone, Copy, Debug, Default)]
pub struct Probe {
    pub kacheln: usize,
    pub boden: usize,
    pub faellt: usize,
}

pub fn probe(l: crate::flugplatz::Land, nr: super::HausNr) -> Probe {
    let mut w = Werk::neu(l, nr);
    let mut g = Gruendung::neu(&mut w);
    while g.weiter(&mut w).is_some() {}
    let mut r = Rechnung::neu(&w);
    while r.weiter(&w).is_some() {}
    Probe { kacheln: w.stand.len(), boden: w.traeger.iter().filter(|t| t[1] == BODEN).count(), faellt: fallen(&w, &r.kraft).len() }
}

/// (tests) of a damaged building at rest: how many of its tiles stand without any force
pub fn haengt(l: crate::flugplatz::Land, nr: super::HausNr, s: &super::Schaden) -> usize {
    let mut w = Werk::mit(l, nr, Some(s));
    let mut g = Gruendung::neu(&mut w);
    while g.weiter(&mut w).is_some() {}
    let mut r = Rechnung::neu(&w);
    while r.weiter(&w).is_some() {}
    (0..w.stand.len()).filter(|n| w.steht(*n) && r.kraft[*n] <= 0.0).count()
}
