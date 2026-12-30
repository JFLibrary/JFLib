// landstrich/aufbau/moebel -- what stands in the rooms: boxes of three dozen kinds, along the walls and in rows, none before a door, on the stairs or where one
// has to walk.
//
//   MOEBEL         the kinds: name, half their size, what they are made of
//   einrichten     what is in one room
//
// Places are the wing's (Trakt::innen).  A piece's own frame: x along its front, z the way it looks.

use alloc::vec::Vec;

use super::fassade::wuerfel;
use super::grundriss::{Eck, Schacht, WEGE};
use super::Raumart;
use crate::math::sqrt;
use crate::typen::{Hausart, P};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Stoff {
    Holz,
    Dunkel,
    Polster,
    Weiss,
    Stein,
    Eisen,
    Karton,
    Stroh,
    Wasser,
    Schiefer,
}

/// a kind of furniture: half its breadth, height, depth (m), its materials (the body, what lies or shines on it)
#[derive(Clone, Copy, Debug)]
pub struct Art {
    pub name: &'static str,
    pub halb: [f32; 3],
    pub stoff: [Stoff; 2],
}

const fn art(name: &'static str, breit: f32, hoch: f32, tief: f32, stoff: [Stoff; 2]) -> Art {
    Art { name, halb: [0.5 * breit, 0.5 * hoch, 0.5 * tief], stoff }
}

pub const BETT: u8 = 0;
pub const SCHRANK: u8 = 1;
pub const TISCH: u8 = 2;
pub const STUHL: u8 = 3;
pub const SOFA: u8 = 4;
pub const ZEILE: u8 = 5;
pub const OFEN: u8 = 6;
pub const REGAL: u8 = 7;
pub const THEKE: u8 = 8;
pub const PULT: u8 = 9;
pub const WERKBANK: u8 = 10;
pub const MASCHINE: u8 = 11;
pub const KISTE: u8 = 12;
pub const BECKEN: u8 = 13;
pub const BANK: u8 = 14;
pub const ALTAR: u8 = 15;
pub const BOX: u8 = 16;
pub const HEU: u8 = 17;
pub const WANNE: u8 = 18;
pub const WASCHTISCH: u8 = 19;
pub const SPIND: u8 = 20;
pub const ETAGENBETT: u8 = 21;
pub const TAFEL: u8 = 22;
pub const GELAENDER: u8 = 23;
pub const SCHULBANK: u8 = 24;
pub const DREHBANK: u8 = 25;
pub const BOHRWERK: u8 = 26;
pub const PRESSE: u8 = 27;
pub const PALETTE: u8 = 28;
pub const HOCHREGAL: u8 = 29;
pub const LAUFKRAN: u8 = 30;
pub const KRANBAHN: u8 = 31;
pub const GARDEROBE: u8 = 32;
/// (no furniture: a balcony that lies in the house, seen from the room: its glass wall)
pub const LOGGIA: u8 = 33;

/// what Moebel::art counts
pub const MOEBEL: [Art; 34] = [
    art("Bett", 1.0, 0.55, 2.0, [Stoff::Holz, Stoff::Weiss]),
    art("Schrank", 1.4, 2.0, 0.6, [Stoff::Dunkel, Stoff::Dunkel]),
    art("Tisch", 1.4, 0.75, 0.8, [Stoff::Holz, Stoff::Holz]),
    art("Stuhl", 0.45, 0.9, 0.45, [Stoff::Holz, Stoff::Holz]),
    art("Sofa", 1.9, 0.8, 0.85, [Stoff::Polster, Stoff::Polster]),
    art("Küchenzeile", 2.2, 0.9, 0.6, [Stoff::Weiss, Stoff::Stein]),
    art("Ofen", 0.8, 1.6, 0.7, [Stoff::Weiss, Stoff::Eisen]),
    art("Regal", 1.6, 1.9, 0.45, [Stoff::Holz, Stoff::Karton]),
    art("Theke", 2.6, 1.1, 0.7, [Stoff::Dunkel, Stoff::Holz]),
    art("Schreibtisch", 1.5, 0.75, 0.75, [Stoff::Holz, Stoff::Weiss]),
    art("Werkbank", 2.2, 0.9, 0.75, [Stoff::Holz, Stoff::Eisen]),
    art("Maschine", 2.4, 1.7, 1.3, [Stoff::Eisen, Stoff::Dunkel]),
    art("Kiste", 1.0, 0.9, 0.9, [Stoff::Holz, Stoff::Holz]),
    art("Becken", 8.0, 0.55, 4.0, [Stoff::Stein, Stoff::Wasser]),
    art("Bank", 3.0, 0.9, 0.5, [Stoff::Dunkel, Stoff::Dunkel]),
    art("Altar", 2.2, 1.05, 0.9, [Stoff::Stein, Stoff::Weiss]),
    art("Box", 2.8, 1.3, 0.08, [Stoff::Holz, Stoff::Eisen]),
    art("Heuballen", 1.2, 0.9, 0.9, [Stoff::Stroh, Stoff::Stroh]),
    art("Wanne", 1.7, 0.55, 0.75, [Stoff::Weiss, Stoff::Weiss]),
    art("Waschtisch", 0.7, 0.85, 0.5, [Stoff::Weiss, Stoff::Weiss]),
    art("Spind", 0.9, 1.9, 0.5, [Stoff::Eisen, Stoff::Eisen]),
    art("Etagenbett", 0.95, 1.7, 2.0, [Stoff::Eisen, Stoff::Weiss]),
    art("Tafel", 3.0, 1.2, 0.06, [Stoff::Holz, Stoff::Schiefer]),
    art("Geländer", 2.0, 1.0, 0.05, [Stoff::Holz, Stoff::Holz]),
    art("Schulbank", 1.2, 0.76, 0.84, [Stoff::Holz, Stoff::Dunkel]),
    art("Drehbank", 2.9, 1.3, 0.95, [Stoff::Eisen, Stoff::Eisen]),
    art("Bohrwerk", 0.8, 2.0, 1.0, [Stoff::Eisen, Stoff::Eisen]),
    art("Presse", 1.6, 2.7, 1.3, [Stoff::Eisen, Stoff::Eisen]),
    art("Palette", 1.2, 1.15, 0.8, [Stoff::Holz, Stoff::Karton]),
    art("Hochregal", 2.8, 3.2, 1.0, [Stoff::Eisen, Stoff::Karton]),
    art("Laufkran", 10.0, 0.7, 1.3, [Stoff::Eisen, Stoff::Eisen]),
    art("Kranbahn", 10.0, 0.34, 0.24, [Stoff::Eisen, Stoff::Eisen]),
    art("Garderobe", 1.8, 1.75, 0.34, [Stoff::Holz, Stoff::Polster]),
    art("Loggia", 3.0, 2.5, 1.0, [Stoff::Holz, Stoff::Holz]),
];

/// a piece in the wing's frame: its kind, the middle of its foot, how high that is over the room's floor, which way it looks (WEGE), half its size
#[derive(Clone, Copy, Debug)]
pub struct Stueck {
    pub art: u8,
    pub ort: P,
    pub auf: f32,
    pub hin: usize,
    pub halb: [f32; 3],
}

impl Stueck {
    pub fn eck(&self) -> Eck {
        let (x, z) = if self.hin & 1 == 0 { (self.halb[0], self.halb[2]) } else { (self.halb[2], self.halb[0]) };
        Eck::neu([self.ort.0 - x, self.ort.0 + x], [self.ort.1 - z, self.ort.1 + z])
    }
}

/// a room to be furnished
pub struct Leer<'a> {
    pub haus: Hausart,
    pub art: Raumart,
    pub eck: Eck,
    pub hoch: f32,
    /// what has to stay free: before doors, before and on stairs, posts, gates' lanes
    pub frei: Vec<Eck>,
    /// what of that is solid, the places right behind its doors
    pub fest: Vec<Eck>,
    pub tueren: Vec<P>,
    /// windows on its four sides, along u or v
    pub fenster: [Vec<[f32; 2]>; 4],
    pub geschoss: usize,
    pub wurf: u32,
    pub stuecke: &'a mut Vec<Stueck>,
    /// the first of them that is this room's
    pub ab: usize,
    /// so many of its doors one gets to from the first
    pub wege: usize,
}

impl Leer<'_> {
    fn w(&self, k: u32) -> f32 {
        wuerfel(self.wurf, k)
    }

    /// has a piece room there, and a man before it
    fn passt(&self, s: &Stueck, davor: f32) -> bool {
        let e = s.eck();
        let d = WEGE[s.hin];
        let weit = |v: f32| if v > 0.0 { davor } else { 0.0 };
        let vor = Eck { von: (e.von.0 - weit(-d.0), e.von.1 - weit(-d.1)), bis: (e.bis.0 + weit(d.0), e.bis.1 + weit(d.1)) };
        self.eck.fasst(&vor) && !self.frei.iter().any(|f| f.trifft(&e, 0.01)) && !self.stuecke[self.ab..].iter().any(|q| { let q = q.eck(); q.trifft(&vor, 0.01) })
    }

    /// is it farther than that from every other piece and the walls
    fn luft(&self, s: &Stueck, weit: f32) -> bool {
        let e = s.eck();
        let e = Eck { von: (e.von.0 - weit, e.von.1 - weit), bis: (e.bis.0 + weit, e.bis.1 + weit) };
        self.eck.fasst(&e) && !self.frei.iter().any(|f| f.trifft(&e, weit - 0.01)) && !self.stuecke[self.ab..].iter().any(|q| q.eck().trifft(&e, 0.01))
    }

    /// can one walk from its first door to nearly all of it, to how many of the others
    fn geht(&self) -> (bool, usize) {
        const RAND: f32 = 0.42;
        let e = self.eck;
        let je = sqrt(e.flaeche() / 2600.0).max(0.2);
        let (n, m) = ((e.breit() / je) as usize, (e.tief() / je) as usize);
        if self.tueren.is_empty() || je > 0.31 || n < 3 || m < 3 {
            return (true, 0);
        }
        // (0 free, 1 taken, 2 been there; nobody stands with his middle right at a wall)
        let mut z = alloc::vec![0u8; n * m];
        for (k, v) in z.iter_mut().enumerate() {
            let (i, j) = (k % n, k / n);
            *v = u8::from(i == 0 || j == 0 || i + 1 == n || j + 1 == m);
        }
        let mut zu = |q: &Eck, rand: f32| {
            let hier = |a: f32, l: f32, n: usize| ((a / l * n as f32 + 0.5).max(0.0) as usize).min(n);
            let (i0, i1) = (hier(q.von.0 - rand - e.von.0, e.breit(), n), hier(q.bis.0 + rand - e.von.0, e.breit(), n));
            let (j0, j1) = (hier(q.von.1 - rand - e.von.1, e.tief(), m), hier(q.bis.1 + rand - e.von.1, e.tief(), m));
            for j in j0..j1.max(j0) {
                z[j * n + i0..j * n + i1.max(i0)].fill(1);
            }
        };
        for q in &self.fest {
            zu(q, 0.3);
        }
        for q in &self.stuecke[self.ab..] {
            zu(&q.eck(), RAND);
        }
        let mut offen: Vec<usize> = Vec::new();
        let zelle = |p: P| { let (i, j) = (((p.0 - e.von.0) / e.breit() * n as f32) as usize, ((p.1 - e.von.1) / e.tief() * m as f32) as usize); j.min(m - 1) * n + i.min(n - 1) };
        if let Some(k) = self.tueren.iter().map(|p| zelle(*p)).find(|k| z[*k] == 0) {
            z[k] = 2;
            offen.push(k);
        }
        while let Some(k) = offen.pop() {
            let (i, j) = (k % n, k / n);
            for q in [(i > 0).then(|| k - 1), (i + 1 < n).then_some(k + 1), (j > 0).then(|| k - n), (j + 1 < m).then_some(k + n)].into_iter().flatten() {
                if z[q] == 0 {
                    z[q] = 2;
                    offen.push(q);
                }
            }
        }
        let (frei, da) = z.iter().enumerate().filter(|(k, _)| { let (i, j) = (k % n, k / n); i > 0 && j > 0 && i + 1 < n && j + 1 < m }).fold((0usize, 0usize), |s, (_, v)| (s.0 + usize::from(*v != 1), s.1 + usize::from(*v == 2)));
        (da * 100 >= frei * 88, self.tueren.iter().filter(|p| z[zelle(**p)] == 2).count())
    }

    /// what was put there since `m` stays where one still gets about
    fn bleibt(&mut self, m: usize) -> bool {
        let (weit, tueren) = self.geht();
        let gut = weit && tueren >= self.wege;
        if !gut {
            self.stuecke.truncate(m);
        }
        gut
    }

    /// rows put there since `m`: where they shut a door or a part of the room, those by the doors go again, else all of them
    fn lichten(&mut self, m: usize) {
        for nah in [0.0f32, 0.75, 1.5] {
            if nah > 0.0 {
                let (mut n, tueren) = (0, &self.tueren);
                self.stuecke.retain(|s| {
                    n += 1;
                    n <= m || { let e = s.eck(); !tueren.iter().any(|p| e.hat(*p, -nah)) }
                });
            }
            let (weit, tueren) = self.geht();
            if weit && tueren >= self.wege {
                return;
            }
        }
        self.stuecke.truncate(m);
    }

    fn setze(&mut self, art: u8, ort: P, hin: usize, halb: [f32; 3], auf: f32) {
        self.stuecke.push(Stueck { art, ort, auf, hin, halb });
    }

    /// a piece with its back to a wall, somewhere it fits
    fn an_wand(&mut self, art: u8, wurf: u32) -> bool {
        self.an_wand_wie(art, MOEBEL[art as usize].halb, wurf, None)
    }

    fn an_wand_wie(&mut self, art: u8, halb: [f32; 3], wurf: u32, seite: Option<usize>) -> bool {
        let e = self.eck;
        let von = (self.w(wurf) * 4.0) as usize;
        let hoch = 2.0 * halb[1] > 1.15;
        for k in 0..4 {
            let n = (von + k) & 3;
            if seite.is_some_and(|s| s != n) {
                continue;
            }
            // (side n: 0 the front, its pieces look back)
            let hin = (n + 2) & 3;
            let (lo, hi) = if n & 1 == 0 { (e.von.0, e.bis.0) } else { (e.von.1, e.bis.1) };
            let platz = hi - lo - 2.0 * halb[0];
            if platz < 0.0 {
                continue;
            }
            let n_stellen = (platz / 0.3) as usize + 1;
            let ab = (self.w(wurf + 1) * n_stellen as f32) as usize;
            for q in 0..n_stellen {
                // (from a corner first: rooms look fuller that way and stay free in the middle)
                let q = if self.w(wurf + 2) < 0.6 { if ab & 1 == 0 { q } else { n_stellen - 1 - q } } else { (ab + q) % n_stellen };
                let a = lo + halb[0] + platz * q as f32 / (n_stellen - 1).max(1) as f32;
                if hoch && self.fenster[n].iter().any(|f| f[0] < a + halb[0] - 0.05 && f[1] > a - halb[0] + 0.05) {
                    continue;
                }
                let weg = halb[2] + 0.02;
                let ort = match n { 0 => (a, e.bis.1 - weg), 1 => (e.bis.0 - weg, a), 2 => (a, e.von.1 + weg), _ => (e.von.0 + weg, a) };
                let s = Stueck { art, ort, auf: 0.0, hin, halb };
                if self.passt(&s, 0.62) {
                    self.stuecke.push(s);
                    if self.bleibt(self.stuecke.len() - 1) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// ... along a certain wall, as near to its middle as there is room; so high over the floor
    fn mitten(&mut self, art: u8, halb: [f32; 3], seite: usize, auf: f32) -> bool {
        let e = self.eck;
        let (lo, hi) = if seite & 1 == 0 { (e.von.0, e.bis.0) } else { (e.von.1, e.bis.1) };
        let platz = 0.5 * (hi - lo) - halb[0] - 0.05;
        if platz < 0.0 {
            return false;
        }
        for k in 0..2 * (platz / 0.2) as usize + 1 {
            let a = 0.5 * (lo + hi) + if k & 1 == 0 { 0.1 } else { -0.1 } * ((k + 1) & !1) as f32;
            let weg = halb[2] + 0.02;
            let ort = match seite { 0 => (a, e.bis.1 - weg), 1 => (e.bis.0 - weg, a), 2 => (a, e.von.1 + weg), _ => (e.von.0 + weg, a) };
            let s = Stueck { art, ort, auf, hin: (seite + 2) & 3, halb };
            if self.passt(&s, 0.62) {
                self.stuecke.push(s);
                return true;
            }
        }
        false
    }

    /// desks along the walls, a chair before each
    fn pulte(&mut self, zahl: usize, wurf: u32) {
        for k in 0..zahl {
            if self.an_wand(PULT, wurf + 3 * k as u32) {
                self.stuhl_davor();
            }
        }
    }

    /// a chair before the piece that was put there last
    fn stuhl_davor(&mut self) {
        let Some(p) = self.stuecke.last().copied() else { return };
        let (d, m) = (WEGE[p.hin], self.stuecke.len());
        let weit = p.halb[2] + 0.16 + 0.12 * self.w(m as u32);
        let s = Stueck { art: STUHL, ort: (p.ort.0 + d.0 * weit, p.ort.1 + d.1 * weit), auf: 0.0, hin: (p.hin + 2) & 3, halb: MOEBEL[STUHL as usize].halb };
        if !self.frei.iter().any(|f| f.trifft(&s.eck(), 0.01)) && !self.stuecke[self.ab..m - 1].iter().any(|q| q.eck().trifft(&s.eck(), 0.01)) {
            self.stuecke.push(s);
            self.bleibt(m);
        }
    }

    /// pieces of some kinds along the walls, about every so many metres of them
    fn ringsum(&mut self, arten: &[u8], je: f32, hoechstens: usize, wurf: u32) {
        let zahl = ((2.0 * (self.eck.breit() + self.eck.tief()) / je) as usize).clamp(1, hoechstens);
        for k in 0..zahl {
            self.an_wand(arten[(self.w(wurf + 5 * k as u32) * arten.len() as f32) as usize % arten.len()], wurf + 5 * k as u32 + 1);
        }
    }

    /// a works' floor: machines in rows, a row of one kind, pallets and crates beside them
    fn maschinen(&mut self, arten: &[u8], hin: usize, hoechstens: usize) {
        let e = self.eck;
        let quer = hin & 1 == 0;
        let je = if quer { [4.7f32, 4.1] } else { [4.1, 4.7] };
        let n = |l: f32, j: f32| (((l - 2.6) / j) as usize).min(40);
        let (nx, nz) = (n(e.breit(), je[0]), n(e.tief(), je[1]));
        let (mut zahl, m) = (0, self.stuecke.len());
        for k in 0..nx * nz {
            if zahl >= hoechstens {
                break;
            }
            let (i, j) = (k % nx, k / nx);
            let art = arten[(self.w(200 + if quer { j } else { i } as u32) * arten.len() as f32) as usize % arten.len()];
            let halb = MOEBEL[art as usize].halb;
            if 2.0 * halb[1] > self.hoch - 0.3 {
                continue;
            }
            let ort = (e.von.0 + 1.3 + (e.breit() - 2.6) * (i as f32 + 0.5) / nx as f32, e.von.1 + 1.3 + (e.tief() - 2.6) * (j as f32 + 0.5) / nz as f32);
            let s = Stueck { art, ort, auf: 0.0, hin, halb };
            if !self.luft(&s, 0.8) {
                continue;
            }
            self.stuecke.push(s);
            zahl += 1;
            // (what it makes, beside it)
            let w = self.w(260 + k as u32);
            if w < 0.55 {
                let (d, neben) = (WEGE[(hin + 1) & 3], if w < 0.35 { PALETTE } else { KISTE });
                let b = MOEBEL[neben as usize].halb;
                let weit = halb[0] + b[0] + 0.12;
                let q = Stueck { art: neben, ort: (ort.0 + d.0 * weit, ort.1 + d.1 * weit), auf: 0.0, hin, halb: b };
                // (room enough to walk past both)
                self.stuecke.pop();
                let frei = self.luft(&q, 0.9);
                self.stuecke.push(s);
                if frei {
                    self.stuecke.push(q);
                }
            }
        }
        self.lichten(m);
    }

    /// a crane over a hall without posts: its two rails along the longer walls, its girder from one to the other.  Nothing is asked for it down on the floor
    fn kran(&mut self) {
        let e = self.eck;
        let quer = e.breit() < e.tief();
        let (kurz, lang) = if quer { (e.breit(), e.tief()) } else { (e.tief(), e.breit()) };
        if !(6.5..=16.0).contains(&kurz) || lang < 10.0 || self.hoch < 5.2 || self.fest.iter().any(|q| self.eck.trifft(q, 0.1)) {
            return;
        }
        let (k, b) = (MOEBEL[LAUFKRAN as usize].halb, MOEBEL[KRANBAHN as usize].halb);
        let auf = self.hoch - 0.75 - 2.0 * k[1];
        let m = e.mitte();
        for s in [-1.0f32, 1.0] {
            let weg = s * (0.5 * kurz - b[2] - 0.02);
            self.setze(KRANBAHN, if quer { (m.0 + weg, m.1) } else { (m.0, m.1 + weg) }, match (quer, s > 0.0) { (true, true) => 3, (true, false) => 1, (false, true) => 2, _ => 0 }, [0.5 * lang - 0.05, b[1], b[2]], auf - 2.0 * b[1]);
        }
        let a = (0.24 + 0.52 * self.w(300) - 0.5) * lang;
        self.setze(LAUFKRAN, if quer { (m.0, m.1 + a) } else { (m.0 + a, m.1) }, if quer { 0 } else { 1 }, [0.5 * kurz - 0.05, k[1], k[2]], auf);
    }

    /// a class: the blackboard on a wall without windows, the desk before it, the pupils' benches in rows that look at it, the way in beside them
    fn klasse(&mut self, sonst: usize) {
        let e = self.eck;
        let breit = |n: usize| if n & 1 == 0 { e.breit() } else { e.tief() };
        let vorn = (0..4).filter(|n| self.fenster[*n].is_empty() && breit(*n) > 3.4).min_by(|a, b| breit(*a).total_cmp(&breit(*b))).unwrap_or(sonst);
        let tafel = MOEBEL[TAFEL as usize].halb;
        self.mitten(TAFEL, if breit(vorn) > 4.6 { tafel } else { [1.0, tafel[1], tafel[2]] }, vorn, 0.85);
        let (d, gegen) = (WEGE[vorn], (vorn + 2) & 3);
        // (so far along the board's wall, so far away from it)
        let laengs = vorn & 1 == 0;
        let wand = match vorn { 0 => e.bis.1, 1 => e.bis.0, 2 => e.von.1, _ => e.von.0 };
        let ort = |a: f32, weg: f32| if laengs { (a, wand - d.1 * weg) } else { (wand - d.0 * weg, a) };
        let (lo, hi, tief) = if laengs { (e.von.0, e.bis.0, e.tief()) } else { (e.von.1, e.bis.1, e.breit()) };
        // ---- the way in is on the side where its doors are
        let tuer = self.tueren.first().map_or(lo, |p| if laengs { p.0 } else { p.1 });
        let unten = tuer < 0.5 * (lo + hi);
        let (b, je) = (MOEBEL[SCHULBANK as usize].halb, 1.0);
        let gang = 0.62;
        let (lo2, hi2) = if unten { (lo + 1.25, hi - 0.45) } else { (lo + 0.45, hi - 1.25) };
        let n = ((hi2 - lo2 + gang) / (2.0 * b[0] + gang)) as usize;
        let zeilen = ((tief - 2.5 - 0.5) / je) as usize;
        let m = self.stuecke.len();
        for z in 0..zeilen.min(8) {
            for k in 0..n.min(6) {
                let a = if unten { hi2 - b[0] - k as f32 * (2.0 * b[0] + gang) } else { lo2 + b[0] + k as f32 * (2.0 * b[0] + gang) };
                let s = Stueck { art: SCHULBANK, ort: ort(a, 2.5 + b[2] + z as f32 * je), auf: 0.0, hin: vorn, halb: b };
                if self.passt(&s, 0.0) {
                    self.stuecke.push(s);
                }
            }
        }
        self.lichten(m);
        // ---- the teacher's desk, a chair behind it
        let p = MOEBEL[PULT as usize].halb;
        for a in [0.27f32, -0.27, 0.0] {
            let a = 0.5 * (lo + hi) + if unten { a } else { -a } * (hi - lo);
            let (s, stuhl) = (Stueck { art: PULT, ort: ort(a, 1.45), auf: 0.0, hin: gegen, halb: p }, Stueck { art: STUHL, ort: ort(a, 0.75), auf: 0.0, hin: gegen, halb: MOEBEL[STUHL as usize].halb });
            if self.passt(&s, 0.0) && self.passt(&stuhl, 0.0) {
                let m = self.stuecke.len();
                self.stuecke.extend([s, stuhl]);
                if self.bleibt(m) {
                    break;
                }
            }
        }
        self.an_wand_wie(SCHRANK, MOEBEL[SCHRANK as usize].halb, 9, Some(gegen));
    }

    /// a table with chairs round it, free of the walls
    fn tisch(&mut self, stuehle: usize, wurf: u32) -> bool {
        let e = self.eck;
        let m = MOEBEL[TISCH as usize].halb;
        let mitte = e.mitte();
        for k in 0..9 {
            let (i, j) = ([0.0f32, 0.18, -0.18][k % 3], [0.0f32, 0.18, -0.18][k / 3]);
            for dreh in 0..2 {
                let hin = (dreh + usize::from(e.breit() < e.tief())) & 1;
                let ort = (mitte.0 + i * e.breit(), mitte.1 + j * e.tief());
                let s = Stueck { art: TISCH, ort, auf: 0.0, hin, halb: m };
                if !self.luft(&s, 0.95) {
                    continue;
                }
                let vorher = self.stuecke.len();
                self.stuecke.push(s);
                let (d, q) = (WEGE[hin], WEGE[(hin + 1) & 3]);
                for (n, (a, b)) in [(-0.35f32, 1.0f32), (0.35, -1.0), (0.35, 1.0), (-0.35, -1.0)].into_iter().take(stuehle).enumerate() {
                    let weg = b * (m[2] + 0.22 + 0.08 * self.w(wurf + 5 + n as u32));
                    self.setze(STUHL, (ort.0 + q.0 * a + d.0 * weg, ort.1 + q.1 * a + d.1 * weg), if b > 0.0 { (hin + 2) & 3 } else { hin }, MOEBEL[STUHL as usize].halb, 0.0);
                }
                if !self.bleibt(vorher) {
                    continue;
                }
                return true;
            }
        }
        false
    }

    /// rows across the room: `laengs` they run along u.  Each `je` from the next, `rand` from the walls, parted by an aisle in the middle where they are long
    #[allow(clippy::too_many_arguments)]
    fn reihen(&mut self, art: u8, laengs: bool, hin: usize, je: f32, rand: [f32; 2], gang: f32, hoechstens: usize, stueck: f32) {
        let e = self.eck;
        let halb = MOEBEL[art as usize].halb;
        let (l0, l1, t0, t1) = if laengs { (e.von.0, e.bis.0, e.von.1, e.bis.1) } else { (e.von.1, e.bis.1, e.von.0, e.bis.0) };
        let (l0, l1, t0, t1) = (l0 + rand[0], l1 - rand[0], t0 + rand[1], t1 - rand[1]);
        if l1 - l0 < 1.2 || t1 - t0 < 0.4 {
            return;
        }
        // ---- blocks between the aisles, none longer than `stueck`
        let n = (((l1 - l0 + gang) / (stueck + gang)) + 0.999) as usize;
        let n = (n.max(1)).min((((l1 - l0 + gang) / (0.7 + gang)) as usize).max(1));
        let block = (l1 - l0 - (n - 1) as f32 * gang) / n as f32;
        let zeilen = (((t1 - t0 - 2.0 * halb[2]) / je) as usize + 1).min(200);
        let (mut zahl, m) = (0, self.stuecke.len());
        'alle: for z in 0..zeilen {
            let t = t0 + halb[2] + z as f32 * je + 0.5 * (t1 - t0 - 2.0 * halb[2] - (zeilen - 1) as f32 * je);
            for b in 0..n {
                if zahl >= hoechstens {
                    break 'alle;
                }
                let a = l0 + b as f32 * (block + gang) + 0.5 * block;
                let s = Stueck { art, ort: if laengs { (a, t) } else { (t, a) }, auf: 0.0, hin, halb: [0.5 * block, halb[1], halb[2]] };
                if self.passt(&s, 0.0) {
                    self.stuecke.push(s);
                    zahl += 1;
                }
            }
        }
        self.lichten(m);
    }

    /// single pieces on a grid
    fn raster(&mut self, art: u8, je: [f32; 2], rand: f32, hoechstens: usize, hin: usize) {
        let e = self.eck;
        let halb = MOEBEL[art as usize].halb;
        let n = |l: f32, j: f32| (((l - 2.0 * rand) / j) as usize).min(40);
        let (nx, nz) = (n(e.breit(), je[0]), n(e.tief(), je[1]));
        let (mut zahl, m) = (0, self.stuecke.len());
        for k in 0..nx * nz {
            if zahl >= hoechstens {
                break;
            }
            let (i, j) = (k % nx, k / nx);
            let x = e.von.0 + rand + (e.breit() - 2.0 * rand) * (i as f32 + 0.5) / nx as f32;
            let z = e.von.1 + rand + (e.tief() - 2.0 * rand) * (j as f32 + 0.5) / nz as f32;
            let s = Stueck { art, ort: (x, z), auf: 0.0, hin, halb };
            if self.luft(&s, 0.75) {
                self.stuecke.push(s);
                zahl += 1;
            }
        }
        self.lichten(m);
    }
}

/// does what hangs high up (a crane, its rails) still hang: walls behind both ends of the girder, all along a rail.  `steht`: does this tile stand
pub fn haengt(a: &super::Aufbau, m: &super::Moebel, steht: &dyn Fn(usize) -> bool) -> bool {
    if !matches!(m.art, LAUFKRAN | KRANBAHN) {
        return true;
    }
    let an = |s: f32| {
        let p = [m.ort[0] - m.hin.1 * s, m.ort[1] + m.halb[1], m.ort[2] + m.hin.0 * s];
        a.tafeln.iter().filter(|t| t.rolle == super::Rolle::Aussen && t.aussen()[1].abs() < 0.3).any(|t| {
            let d = [p[0] - t.o[0], p[1] - t.o[1], p[2] - t.o[2]];
            let auf = |v: [f32; 3]| d[0] * v[0] + d[1] * v[1] + d[2] * v[2];
            let (x, y, lx, ly) = (auf(t.u), auf(t.v), a.linien_x(t), a.linien_y(t));
            let k = |l: &[f32], x: f32| l.partition_point(|v| *v <= x);
            let (i, j) = (k(lx, x), k(ly, y));
            auf(t.aussen()).abs() < 0.9 && (1..lx.len()).contains(&i) && (1..ly.len()).contains(&j) && steht(t.nr(i - 1, j - 1))
        })
    };
    if m.art == LAUFKRAN { [-m.halb[0], m.halb[0]].iter().all(|s| an(*s)) } else { (0..=8).all(|k| an((k as f32 / 4.0 - 1.0) * 0.98 * m.halb[0])) }
}

/// furnish a room.  `vorn`: which way it looks (to a church's altar, a school's board: WEGE)
pub fn einrichten(r: &mut Leer, vorn: usize) {
    use Hausart as H;
    r.wege = r.geht().1;
    let (e, f) = (r.eck, r.eck.flaeche());
    let laengs = vorn & 1 == 0;
    let gegen = (vorn + 2) & 3;
    // (so many of a kind for its floor)
    let je = |m2: f32, hoechstens: usize| ((f / m2) as usize).clamp(1, hoechstens);
    match r.art {
        Raumart::Flur => {
            let eng = e.breit().min(e.tief());
            if eng > 2.7 && f > 12.0 {
                r.an_wand(if matches!(r.haus, H::Unterkunft | H::Schule | H::Feuerwehr) { SPIND } else { SCHRANK }, 1);
            }
            // (a long one: something every few steps)
            if e.breit().max(e.tief()) > 9.0 && eng > 1.75 {
                match r.haus {
                    H::Schule | H::Universitaet | H::Unterkunft | H::Theater | H::Museum => r.ringsum(&[GARDEROBE, GARDEROBE, BANK], 9.0, 14, 60),
                    H::Fabrik | H::Lager | H::Halle | H::Werkstatt | H::Kraftwerk => r.ringsum(&[SPIND, GARDEROBE, KISTE], 10.0, 10, 60),
                    _ => r.ringsum(&[GARDEROBE, BANK, SCHRANK], 12.0, 10, 60),
                }
            }
        }
        Raumart::Treppenhaus => {}
        Raumart::Wohnen => {
            r.tisch(if f > 16.0 { 4 } else { 2 }, 10);
            r.an_wand(SOFA, 1);
            r.an_wand(REGAL, 4);
            r.an_wand(OFEN, 7);
            if f > 24.0 {
                r.an_wand(SCHRANK, 20);
            }
        }
        Raumart::Schlafen => match r.haus {
            H::Unterkunft | H::Kommandohaus | H::Berghuette | H::Feuerwehr => {
                for k in 0..je(6.5, 6) {
                    r.an_wand(ETAGENBETT, 1 + 3 * k as u32);
                }
                for k in 0..je(8.0, 4) {
                    r.an_wand(SPIND, 40 + 3 * k as u32);
                }
                r.tisch(4, 10);
            }
            _ => {
                let betten = match r.haus { H::Krankenhaus => je(8.0, 6), _ => 1 + usize::from(r.w(30) < 0.5 && f > 13.0) };
                for k in 0..betten {
                    r.an_wand(BETT, 1 + 3 * k as u32);
                }
                r.an_wand(if r.haus == H::Krankenhaus { WASCHTISCH } else { SCHRANK }, 20);
                if f > 14.0 {
                    r.pulte(1, 24);
                }
            }
        },
        Raumart::Kueche => {
            r.an_wand(ZEILE, 1);
            r.an_wand(OFEN, 4);
            r.tisch(if f > 14.0 { 4 } else { 2 }, 10);
            if f > 18.0 {
                r.an_wand(SCHRANK, 7);
            }
        }
        Raumart::Bad => match r.haus {
            // (where many wash themselves: one basin beside the other)
            H::Unterkunft | H::Kommandohaus | H::Feuerwehr | H::Schule | H::Universitaet => {
                for k in 0..je(4.0, 8) {
                    r.an_wand(WASCHTISCH, 1 + 3 * k as u32);
                }
            }
            _ => {
                r.an_wand(WANNE, 1);
                r.an_wand(WASCHTISCH, 4);
            }
        },
        Raumart::Dachboden => {
            for k in 0..je(22.0, 14) {
                let (x, z) = (r.w(50 + 2 * k as u32), r.w(51 + 2 * k as u32));
                let art = [KISTE, KISTE, STUHL, PALETTE][(r.w(90 + k as u32) * 4.0) as usize % 4];
                let s = Stueck { art, ort: (e.von.0 + x * e.breit(), e.von.1 + z * e.tief()), auf: 0.0, hin: 0, halb: MOEBEL[art as usize].halb };
                if r.luft(&s, 0.7) {
                    r.stuecke.push(s);
                }
            }
        }
        Raumart::Laden => {
            if r.haus == H::Supermarkt || f > 260.0 {
                r.an_wand(THEKE, 1);
                r.reihen(REGAL, laengs, vorn, 2.4, [1.6, 1.8], 2.0, 120, 9.0);
            } else {
                r.an_wand_wie(THEKE, [(0.16 * e.breit()).clamp(0.9, 1.8), 0.55, 0.35], 1, None);
                for k in 0..je(12.0, 6) {
                    r.an_wand(REGAL, 4 + 3 * k as u32);
                }
                if f > 40.0 {
                    r.raster(TISCH, [3.6, 3.2], 1.2, 5, 0);
                }
            }
        }
        Raumart::Gastraum => {
            r.an_wand(THEKE, 1);
            let n = je(9.0, 12);
            let (a, b) = (e.breit() / 3.0, e.tief() / 3.1);
            let (nx, nz) = ((a as usize).max(1), (b as usize).max(1));
            for k in 0..(nx * nz).min(n) {
                let ort = (e.von.0 + e.breit() * ((k % nx) as f32 + 0.5) / nx as f32, e.von.1 + e.tief() * ((k / nx) as f32 + 0.5) / nz as f32);
                let s = Stueck { art: TISCH, ort, auf: 0.0, hin: 0, halb: MOEBEL[TISCH as usize].halb };
                if r.luft(&s, 0.85) {
                    r.stuecke.push(s);
                    for (x, z, hin) in [(-0.35f32, 0.64f32, 2usize), (0.35, -0.64, 0)] {
                        r.setze(STUHL, (ort.0 + x, ort.1 + z), hin, MOEBEL[STUHL as usize].halb, 0.0);
                    }
                }
            }
        }
        Raumart::Buero => {
            if f > 55.0 {
                // ---- one for many: desks in rows, each with its chair
                let m = r.stuecke.len();
                r.raster(PULT, if laengs { [2.7, 2.5] } else { [2.5, 2.7] }, 1.3, 40, vorn);
                let pulte: Vec<Stueck> = r.stuecke[m..].to_vec();
                let d = WEGE[vorn];
                for p in pulte {
                    r.setze(STUHL, (p.ort.0 + d.0 * 0.62, p.ort.1 + d.1 * 0.62), gegen, MOEBEL[STUHL as usize].halb, 0.0);
                }
                r.lichten(m);
                r.ringsum(&[SCHRANK, REGAL], 6.0, 10, 60);
            } else {
                r.pulte(je(11.0, 6), 1);
                r.an_wand(SCHRANK, 30);
                r.an_wand(REGAL, 33);
                if f > 26.0 {
                    r.tisch(4, 10);
                }
            }
        }
        Raumart::Klasse => {
            r.klasse(vorn);
        }
        Raumart::Saal => match r.haus {
            H::Kirche | H::Kapelle | H::Kloster => {
                if e.breit().min(e.tief()) > 2.6 {
                    r.reihen(BANK, laengs, vorn, 1.05, [0.95, 2.4], 1.5, 60, 0.5 * (if laengs { e.breit() } else { e.tief() } - 3.4).clamp(1.4, 6.0));
                }
            }
            H::Theater => r.reihen(BANK, laengs, vorn, 1.1, [1.3, 2.2], 1.4, 80, 7.0),
            H::Schwimmbad => {
                let halb = [(0.5 * e.breit() - 2.2).clamp(1.5, 12.5), 0.275, (0.5 * e.tief() - 2.2).clamp(1.2, 8.0)];
                let s = Stueck { art: BECKEN, ort: e.mitte(), auf: 0.0, hin: 0, halb };
                if r.luft(&s, 0.9) {
                    r.stuecke.push(s);
                }
                r.an_wand(BANK, 1);
                r.an_wand(BANK, 5);
            }
            H::Markthalle => r.reihen(THEKE, laengs, vorn, 3.8, [2.6, 2.4], 2.8, 60, 5.0),
            H::Bahnhof => {
                r.an_wand(THEKE, 1);
                r.raster(BANK, [5.0, 3.0], 1.6, 10, vorn);
            }
            H::Museum | H::Schloss | H::Rathaus => {
                r.raster(ALTAR, [4.6, 4.6], 0.9, 8, vorn);
                r.an_wand(BANK, 1);
            }
            _ => r.ringsum(&[BANK], 11.0, 10, 1),
        },
        Raumart::Halle => match r.haus {
            H::Fabrik | H::Kraftwerk | H::Saegewerk | H::Werkstatt | H::Halle => {
                let hin = if laengs { vorn } else { (vorn + 1) & 3 };
                match r.haus {
                    H::Kraftwerk => r.raster(MASCHINE, [5.4, 4.6], 1.6, je(60.0, 40), vorn),
                    H::Saegewerk => r.maschinen(&[MASCHINE, PALETTE, PALETTE], hin, je(28.0, 50)),
                    H::Werkstatt => r.maschinen(&[DREHBANK, BOHRWERK, MASCHINE], hin, je(34.0, 30)),
                    _ => r.maschinen(&[DREHBANK, MASCHINE, PRESSE, BOHRWERK, DREHBANK], hin, je(26.0, 60)),
                }
                r.ringsum(&[WERKBANK, WERKBANK, REGAL, SPIND, PALETTE, KISTE], 6.5, 22, 1);
                r.kran();
            }
            _ => {
                r.ringsum(&[WERKBANK, SPIND, KISTE, REGAL], 8.0, 16, 1);
            }
        },
        Raumart::Lager => {
            if f > 70.0 && r.hoch > 3.7 {
                // ---- high racks back to back, pallets before the walls
                r.reihen(HOCHREGAL, laengs, vorn, 3.9, [1.9, 1.7], 2.6, 60, 8.4);
                r.ringsum(&[PALETTE, PALETTE, KISTE], 7.0, 14, 60);
            } else if f > 70.0 {
                r.reihen(REGAL, laengs, vorn, 3.4, [1.7, 1.6], 2.2, 60, 7.0);
                r.ringsum(&[PALETTE, KISTE], 9.0, 10, 60);
            } else {
                for k in 0..je(9.0, 4) {
                    r.an_wand(REGAL, 1 + 3 * k as u32);
                }
            }
            for k in 0..je(20.0, 6) {
                r.an_wand(KISTE, 30 + 3 * k as u32);
            }
        }
        Raumart::Stall => match r.haus {
            H::Scheune if r.geschoss == 0 => {
                for k in 0..je(18.0, 10) {
                    r.an_wand(HEU, 1 + 3 * k as u32);
                }
                r.an_wand(KISTE, 40);
            }
            H::Garage | H::Schuppen => {
                r.an_wand(if f > 9.0 { WERKBANK } else { KISTE }, 1);
                r.an_wand(REGAL, 4);
            }
            _ => {
                // ---- boxes along the longer walls: what parts them stands out from the wall
                let quer = e.breit() < e.tief();
                let l = if quer { e.tief() } else { e.breit() };
                let kurz = if quer { e.breit() } else { e.tief() };
                let n = (l / 2.6) as usize;
                // (as deep as the lane to the gate lets them be)
                for tief in [(0.5 * kurz - 0.95).clamp(0.0, 2.8), 1.75, 1.4, 1.1] {
                    if tief < 1.0 || tief > 0.5 * kurz - 0.9 || !r.stuecke.is_empty() {
                        continue;
                    }
                    for k in 1..n {
                        for s in [0.0f32, 1.0] {
                            if s > 0.0 && kurz < 6.6 {
                                continue;
                            }
                            let a = if quer { e.von.1 } else { e.von.0 } + l * k as f32 / n as f32;
                            let b = if quer { e.von.0 } else { e.von.1 } + if s > 0.0 { kurz - 0.5 * tief } else { 0.5 * tief };
                            let q = Stueck { art: BOX, ort: if quer { (b, a) } else { (a, b) }, auf: 0.0, hin: if quer { 0 } else { 1 }, halb: [0.5 * tief, 0.65, 0.04] };
                            if r.passt(&q, 0.0) {
                                r.stuecke.push(q);
                            }
                        }
                    }
                }
                for k in 0..je(45.0, 6).max(2) {
                    r.an_wand(HEU, 1 + 3 * k as u32);
                }
            }
        },
        Raumart::Gewoelbe => {
            for k in 0..je(12.0, 10) {
                r.an_wand(KISTE, 1 + 3 * k as u32);
            }
        }
    }
}

/// rails round a hole in the floor: along its open sides, across the flight nobody goes up any more.  `zu(place)`: is there a wall within a hand's breadth
pub fn gelaender(s: &Schacht, stock: usize, zu: &dyn Fn(P) -> bool, v: &mut Vec<Stueck>) {
    let (l, b) = (s.lang(), s.breit());
    let mut rail = |a: P, e: P| {
        let m = (0.5 * (a.0 + e.0), 0.5 * (a.1 + e.1));
        let (x, z) = ((a.0 - e.0).abs(), (a.1 - e.1).abs());
        if !zu(m) {
            v.push(Stueck { art: GELAENDER, ort: m, auf: 0.0, hin: usize::from(z > x), halb: [0.5 * x.max(z), 0.5, 0.025] });
        }
    };
    if stock > s.von {
        for q in [-1.0f32, 1.0] {
            rail(s.ort(0.0, q * (0.5 * b + 0.03)), s.ort(l, q * (0.5 * b + 0.03)));
        }
        rail(s.ort(l + 0.03, -0.5 * b), s.ort(l + 0.03, 0.5 * b));
        if stock == s.bis {
            // (the lower flight's half: nothing goes on from here)
            let q = s.links;
            rail(s.ort(-0.03, 0.02 * q), s.ort(-0.03, 0.5 * b * q));
        }
    }
}
