//! What wheels come to hangs on a street: rows of bays, gates, a village's paved yards.  The last thing a place's plan does: its ground is looked at as
//! squares of a metre, a car goes out from the streets over all that is paved, and to whatever it did not get to a drive is laid: the shortest one that is
//! broad enough, round houses, rather over ground that is paved already than through beds, with bends.  Fences get a gate there, trees and what else is in
//! the way go.  What no drive can be laid to is no car park, no garage.
//!
//!   Feld          the squares: paved, a street, taken, bays, where one got to
//!   Suche         the cheapest way from some squares to one that a car gets to
//!   anschliessen  a place's drives
//!   zaehlen       what of a finished place cars do not get to (a rule: pruefen)

use super::bau::Bau;
use super::geo::*;
use super::linien::Raster;
use super::parken::BUCHT as BREIT;
use super::plan::teile_wo;
use super::technik::halb as groesse;
use crate::aufbau::fassade::Plan;
use crate::kirchenbau::wand;
use crate::noise::hash2;
use crate::orte::OrtArt;
use crate::typen::*;
use alloc::collections::BinaryHeap;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Reverse;

const HART: u8 = 1;
const STRASSE: u8 = 2;
/// a wall, a basin, a machine, rails
const ZU: u8 = 4;
const BUCHT: u8 = 8;
/// a car gets there
const DA: u8 = 16;
const ZAUN: u8 = 32;
/// beds, playgrounds, pitches: rather round them
const TEUER: u8 = 64;
const BAUM: u8 = 128;

/// one drives on it
pub fn befahrbar(g: Grund) -> bool {
    use Grund::*;
    matches!(g, Pflaster | Asphalt | Parkplatz | Hof | Kies | Beton | Lagerplatz | Platten | Verbund | Ladezone | Exerzierplatz | Vorfeld | Startbahn | Landeplatz)
}

pub struct Feld {
    o: P,
    nx: usize,
    nz: usize,
    z: Vec<u8>,
    /// where a car stood: with its corner on that square
    da: Vec<u64>,
}

impl Feld {
    /// a place as it stands; `bahn`: the region's rails through it, `mehr`: the region's own roads (their lines, half their width)
    pub fn neu(b: &Bestand, bahn: &[Vec<P>], mehr: &[(Vec<P>, f32)]) -> Feld {
        let mut k = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        let mut dazu = |p: P, r: f32| k = [k[0].min(p.0 - r), k[1].min(p.1 - r), k[2].max(p.0 + r), k[3].max(p.1 + r)];
        b.gassen.iter().filter(|g| g.art != Gassenart::Fussweg).flat_map(|g| &g.punkte).for_each(|p| dazu(*p, 14.0));
        b.trakte.iter().for_each(|t| dazu((t.x, t.z), 0.5 * (t.breit + t.tief) + 12.0));
        b.flaechen.iter().filter(|f| befahrbar(f.art)).flat_map(|f| &f.ecken).for_each(|p| dazu(*p, 6.0));
        if k[0] > k[2] {
            return Feld { o: (0.0, 0.0), nx: 1, nz: 1, z: vec![0], da: vec![0] };
        }
        let (nx, nz) = ((k[2] - k[0]) as usize + 1, (k[3] - k[1]) as usize + 1);
        let mut f = Feld { o: (k[0], k[1]), nx, nz, z: vec![0; nx * nz], da: vec![0; nx * nz / 64 + 1] };
        for x in &b.flaechen {
            use Grund as G;
            let neu = match x.art {
                G::Parkplatz => HART | BUCHT,
                G::Teich | G::Becken | G::Klaerbecken | G::Abraum => ZU,
                G::Nutzgarten | G::Spielplatz | G::Sportplatz | G::Tennisplatz | G::Friedhof | G::Badplatten => TEUER,
                a if befahrbar(a) => HART,
                _ => 0,
            };
            f.vieleck(&x.ecken, &mut |c| *c = neu);
        }
        for (l, h) in b.landwege.iter().map(|(l, k)| (l, k.halb() + 1.0)).chain(mehr.iter().map(|(l, h)| (l, *h))) {
            l.windows(2).for_each(|w| f.band(w[0], w[1], h, &mut |c| *c = HART | STRASSE));
        }
        // (a farm by itself: its drive is its street)
        let einzeln = !b.gassen.iter().any(|g| g.art < Gassenart::Zufahrt);
        // (a drive first, then the streets over it)
        for strasse in [false, true] {
            for g in b.gassen.iter().filter(|g| g.art != Gassenart::Fussweg && (g.art < Gassenart::Zufahrt || einzeln) == strasse) {
                g.punkte.windows(2).for_each(|w| f.band(w[0], w[1], g.halb + g.gehweg, &mut |c| *c = HART | if strasse { STRASSE } else { 0 }));
            }
        }
        for (l, h) in bahn.iter().map(|l| (l, 3.0)).chain(b.gleise.iter().map(|l| (l, 1.7))) {
            // (one drives over tracks that lie in a street or a yard)
            l.windows(2).for_each(|w| f.band(w[0], w[1], h, &mut |c| if *c & HART == 0 { *c |= ZU }));
        }
        for t in b.trakte.iter().filter(|t| t.ab < 2.2) {
            f.kiste((t.x, t.z), t.hin, 0.5 * t.tief, 0.5 * t.breit, &mut |c| *c = ZU);
        }
        for d in &b.dinge {
            let h = match d.art {
                Dingart::Container => (1.3, 3.1),
                Dingart::Brunnen | Dingart::Denkmal | Dingart::Kiosk => (1.6, 1.6),
                Dingart::Schuettgut => (4.4, 4.4),
                Dingart::Baukran => (2.4, 2.4),
                Dingart::Grab | Dingart::Liegen | Dingart::Fussbecken | Dingart::Wagenbox | Dingart::Preistafel | Dingart::Trainerbank | Dingart::Spielstand => continue,
                a => match groesse(a, d.wurf) { Some(h) => h, None => continue },
            };
            f.kiste((d.x, d.z), d.hin, h.1, h.0, &mut |c| if *c & STRASSE == 0 { *c |= ZU });
        }
        for z in b.zaeune.iter().filter(|z| z.art != Zaunart::Freileitung) {
            let bit = if matches!(z.art, Zaunart::Stadtmauer | Zaunart::Kaimauer) { ZU } else { ZAUN };
            for w in z.punkte.windows(2) {
                let n = (abstand(w[0], w[1]) / 0.5) as i32 + 1;
                for i in 0..=n {
                    if let Some(c) = f.nr(mi(w[0], w[1], i as f32 / n as f32)) && f.z[c] & STRASSE == 0 {
                        f.z[c] |= bit;
                    }
                }
            }
        }
        for t in &b.baeume {
            if let Some(c) = f.nr((t.x, t.z)) {
                f.z[c] |= BAUM;
            }
        }
        f
    }

    /// its squares about a place as letters, for tools
    pub fn zeichnen(&self, m: P, r: i32) -> alloc::string::String {
        let mut s = alloc::string::String::new();
        for z in -r..=r {
            for x in -r..=r {
                let c = self.nr((m.0 + x as f32, m.1 + z as f32)).map_or(0, |i| self.z[i]);
                s.push(match c {
                    c if c & ZU != 0 => '#',
                    c if c & BUCHT != 0 => 'B',
                    c if c & ZAUN != 0 => '+',
                    c if c & STRASSE != 0 => '=',
                    c if c & DA != 0 => 'o',
                    c if c & HART != 0 => 'x',
                    c if c & BAUM != 0 => 't',
                    c if c & TEUER != 0 => ':',
                    _ => '.',
                });
            }
            s.push('\n');
        }
        s
    }

    fn nr(&self, p: P) -> Option<usize> {
        let (x, z) = (p.0 - self.o.0, p.1 - self.o.1);
        (x >= 0.0 && z >= 0.0 && x < self.nx as f32 && z < self.nz as f32).then(|| z as usize * self.nx + x as usize)
    }

    fn ort(&self, i: usize) -> P {
        (self.o.0 + (i % self.nx) as f32 + 0.5, self.o.1 + (i / self.nx) as f32 + 0.5)
    }

    fn an(&self, p: P) -> u8 {
        self.nr(p).map_or(ZU, |i| self.z[i])
    }

    /// the squares whose middle lies in a polygon, row by row
    fn spannen(&self, p: &[P], f: &mut dyn FnMut(core::ops::Range<usize>)) {
        let (lo, hi) = p.iter().fold((f32::MAX, f32::MIN), |s, q| (s.0.min(q.1), s.1.max(q.1)));
        let (von, bis) = ((lo - self.o.1 - 0.5).max(0.0) as usize, ((hi - self.o.1 + 0.5).max(0.0) as usize).min(self.nz));
        let mut x: Vec<f32> = Vec::new();
        for k in von..bis {
            let y = self.o.1 + k as f32 + 0.5;
            x.clear();
            for i in 0..p.len() {
                let (a, b) = (p[i], p[(i + 1) % p.len()]);
                if (a.1 > y) != (b.1 > y) {
                    x.push(a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0) - self.o.0);
                }
            }
            x.sort_unstable_by(f32::total_cmp);
            for w in x.chunks_exact(2) {
                let (a, b) = ((w[0] + 0.5).max(0.0) as usize, ((w[1] + 0.5).max(0.0) as usize).min(self.nx));
                if a < b {
                    f(k * self.nx + a..k * self.nx + b);
                }
            }
        }
    }

    fn vieleck(&mut self, p: &[P], f: &mut dyn FnMut(&mut u8)) {
        let mut z = core::mem::take(&mut self.z);
        self.spannen(p, &mut |r| z[r].iter_mut().for_each(&mut *f));
        self.z = z;
    }

    fn zellen(&self, p: &[P]) -> Vec<usize> {
        let mut v = Vec::new();
        self.spannen(p, &mut |r| v.extend(r));
        v
    }

    fn band(&mut self, a: P, b: P, h: f32, f: &mut dyn FnMut(&mut u8)) {
        let um = |x: f32, y: f32, o: f32, n: usize| ((x.min(y) - h - o).max(0.0) as usize, ((x.max(y) + h - o + 1.0).max(0.0) as usize).min(n));
        let ((x0, x1), (z0, z1)) = (um(a.0, b.0, self.o.0, self.nx), um(a.1, b.1, self.o.1, self.nz));
        for k in z0..z1 {
            for i in x0..x1 {
                let q = (self.o.0 + i as f32 + 0.5, self.o.1 + k as f32 + 0.5);
                if lot(q, a, b).0 < h * h {
                    f(&mut self.z[k * self.nx + i]);
                }
            }
        }
    }

    /// a box: half of it along h, across
    fn kiste(&mut self, m: P, h: P, a: f32, b: f32, f: &mut dyn FnMut(&mut u8)) {
        self.vieleck(&eckig(m, h, 2.0 * a, 2.0 * b), f);
    }

    /// has a car room there on paved ground: this square and the three to its right and below
    fn wagen(&self, i: usize) -> bool {
        let gut = |i: usize| self.z[i] & HART != 0 && self.z[i] & (ZU | BUCHT | ZAUN) == 0;
        i % self.nx + 1 < self.nx && i / self.nx + 1 < self.nz && gut(i) && gut(i + 1) && gut(i + self.nx) && gut(i + self.nx + 1)
    }

    fn war_da(&self, i: usize) -> bool {
        self.da[i >> 6] >> (i & 63) & 1 != 0
    }

    fn hin(&mut self, i: usize) {
        self.da[i >> 6] |= 1 << (i & 63);
        for j in [i, i + 1, i + self.nx, i + self.nx + 1] {
            self.z[j] |= DA;
        }
    }

    /// from the streets on, wherever it is paved
    pub fn fluten(&mut self) {
        let von: Vec<usize> = (0..self.z.len()).filter(|i| self.z[*i] & STRASSE != 0).collect();
        let mut v = Vec::new();
        for i in von {
            self.z[i] |= DA;
            if self.wagen(i) {
                self.hin(i);
                v.push(i);
            }
        }
        self.weiter(v);
    }

    fn weiter(&mut self, mut v: Vec<usize>) {
        while let Some(i) = v.pop() {
            let (x, z) = (i % self.nx, i / self.nx);
            for (da, j) in [(x > 0, i.wrapping_sub(1)), (x + 1 < self.nx, i + 1), (z > 0, i.wrapping_sub(self.nx)), (z + 1 < self.nz, i + self.nx)] {
                if da && !self.war_da(j) && self.wagen(j) {
                    self.hin(j);
                    v.push(j);
                }
            }
        }
    }

    /// nothing solid on the squares round that one
    fn frei(&self, i: usize, um: &[(i32, i32)], was: u8) -> bool {
        let (x, z) = ((i % self.nx) as i32, (i / self.nx) as i32);
        um.iter().all(|d| { let (a, b) = (x + d.0, z + d.1); a >= 0 && b >= 0 && a < self.nx as i32 && b < self.nz as i32 && self.z[b as usize * self.nx + a as usize] & was == 0 })
    }

    fn strecke_frei(&self, a: P, b: P, um: &[(i32, i32)], was: u8) -> bool {
        let n = (abstand(a, b) / 0.6) as i32 + 1;
        (0..=n).all(|i| self.nr(mi(a, b, i as f32 / n as f32)).is_some_and(|c| self.frei(c, um, was)))
    }

    /// a row of bays: does a car get to it
    fn reihe(&self, e: &[P]) -> bool {
        let v = einheit(minus(e[0], e[3]));
        let n = (abstand(e[0], e[1]) / 2.0) as i32 + 1;
        let da = (0..n).filter(|i| [2.0f32, 3.0, 4.0].iter().any(|t| self.an(hin(mi(e[0], e[1], (*i as f32 + 0.5) / n as f32), v, *t)) & DA != 0)).count();
        2 * da >= n as usize
    }

    /// a gate (its middle on the wall, the way out): does a car get to it, without a piece of lawn between
    fn tor(&self, q: P, aus: P) -> bool {
        for i in 1..=9 {
            let c = self.an(hin(q, aus, 0.3 + 0.5 * i as f32));
            if c & DA != 0 {
                return true;
            }
            if c & HART == 0 && i > 1 {
                return false;
            }
        }
        false
    }
}

/// the squares nearer than r
fn scheibe(r: f32) -> Vec<(i32, i32)> {
    let n = r as i32 + 1;
    (-n..=n).flat_map(|b| (-n..=n).map(move |a| (a, b))).filter(|d| ((d.0 * d.0 + d.1 * d.1) as f32) < r * r).collect()
}

/// so far out one looks (m)
const WEIT: i32 = 110;
const BREITE: usize = 2 * WEIT as usize + 1;

struct Suche {
    kosten: Vec<f32>,
    von: Vec<u32>,
    benutzt: Vec<u32>,
    haufen: BinaryHeap<Reverse<(u32, u32)>>,
}

impl Suche {
    fn neu() -> Suche {
        Suche { kosten: vec![f32::MAX; BREITE * BREITE], von: vec![u32::MAX; BREITE * BREITE], benutzt: Vec::new(), haufen: BinaryHeap::new() }
    }

    /// from squares of a field to the nearest one a car gets to: the squares on the way, what it costs (a metre over a lawn 1)
    fn weg(&mut self, f: &Feld, start: &[usize], um: &[(i32, i32)], hoechstens: f32, buchten: bool, nass: &dyn Fn(P) -> bool) -> Option<(Vec<usize>, f32)> {
        for i in self.benutzt.drain(..) {
            self.kosten[i as usize] = f32::MAX;
        }
        self.haufen.clear();
        let m = *start.get(start.len() / 2)?;
        let (mx, mz) = ((m % f.nx) as i32, (m / f.nx) as i32);
        let hier = |i: usize| { let (a, b) = ((i % f.nx) as i32 - mx + WEIT, (i / f.nx) as i32 - mz + WEIT); (a >= 0 && b >= 0 && a < BREITE as i32 && b < BREITE as i32).then(|| b as usize * BREITE + a as usize) };
        let dort = |c: usize| { let (a, b) = ((c % BREITE) as i32 + mx - WEIT, (c / BREITE) as i32 + mz - WEIT); (a >= 0 && b >= 0 && a < f.nx as i32 && b < f.nz as i32).then(|| b as usize * f.nx + a as usize) };
        let was = if buchten { ZU } else { ZU | BUCHT };
        for i in start {
            if f.frei(*i, um, was) && let Some(c) = hier(*i) && self.kosten[c] > 0.0 {
                self.kosten[c] = 0.0;
                self.von[c] = u32::MAX;
                self.benutzt.push(c as u32);
                self.haufen.push(Reverse((0, c as u32)));
            }
        }
        while let Some(Reverse((k, c))) = self.haufen.pop() {
            let c = c as usize;
            let k = k as f32 / 256.0;
            if k > self.kosten[c] + 0.01 {
                continue;
            }
            let Some(i) = dort(c) else { continue };
            if f.z[i] & DA != 0 {
                let mut v = vec![i];
                let mut c = c;
                while self.von[c] != u32::MAX {
                    c = self.von[c] as usize;
                    v.extend(dort(c));
                }
                v.reverse();
                return Some((v, k));
            }
            for (a, b, l) in [(1i32, 0i32, 1.0f32), (-1, 0, 1.0), (0, 1, 1.0), (0, -1, 1.0), (1, 1, 1.4142), (1, -1, 1.4142), (-1, 1, 1.4142), (-1, -1, 1.4142)] {
                let (x, z) = ((c % BREITE) as i32 + a, (c / BREITE) as i32 + b);
                if x < 0 || z < 0 || x >= BREITE as i32 || z >= BREITE as i32 {
                    continue;
                }
                let d = z as usize * BREITE + x as usize;
                let Some(j) = dort(d) else { continue };
                if self.kosten[d] <= k + 0.3 * l || !f.frei(j, um, was) {
                    continue;
                }
                let g = f.z[j];
                let preis = if g & HART != 0 { 0.5 } else { 1.0 } * l + if g & TEUER != 0 { 3.0 } else { 0.0 } + if g & ZAUN != 0 { 3.0 } else { 0.0 } + if g & BAUM != 0 { 4.0 } else { 0.0 } + if buchten && !f.frei(j, um, BUCHT) { 7.0 } else { 0.0 };
                let neu = k + preis;
                if neu < hoechstens && neu + 0.01 < self.kosten[d] && (g & HART != 0 || !nass(f.ort(j))) {
                    if self.kosten[d] == f32::MAX {
                        self.benutzt.push(d as u32);
                    }
                    self.kosten[d] = neu;
                    self.von[d] = c as u32;
                    self.haufen.push(Reverse(((neu * 256.0) as u32, d as u32)));
                }
            }
        }
        None
    }
}

struct Leger<'a, 'b> {
    bau: &'a mut Bau<'b>,
    f: Feld,
    s: Suche,
    neu: Vec<Fahrt>,
}

impl Leger<'_, '_> {
    /// so broad a drive from there to the nearest place a car gets to: its line (from the target on), what it costs
    fn suche(&mut self, start: &[usize], halb: f32, hoechstens: f32, buchten: bool) -> Option<(Vec<P>, f32)> {
        let um = scheibe(halb + 0.45);
        let bau = &*self.bau;
        let nass = |p: P| bau.boden.wasser(p) < 2.0 * bau.boden.je + 3.0 && (bau.a.wasser)(p.0, p.1) < 2.0 || (bau.a.wege)(p.0, p.1) < 0.3;
        let (v, k) = self.s.weg(&self.f, start, &um, hoechstens, buchten, &nass)?;
        let was = if buchten { ZU } else { ZU | BUCHT };
        // ---- as straight as it goes: past nothing it went round
        let teuer = |c: usize| { let g = self.f.z[c]; u32::from(g & (TEUER | ZAUN | BAUM) != 0) + u32::from(g & HART == 0) };
        let summe = |a: P, b: P| { let n = abstand(a, b) as i32 + 1; (0..=n).filter_map(|i| self.f.nr(mi(a, b, i as f32 / n as f32))).map(teuer).sum::<u32>() };
        let mut l = vec![self.f.ort(v[0])];
        let mut i = 0;
        while i + 1 < v.len() {
            let mut best = i + 1;
            let mut da = 0;
            let mut j = i + 1;
            while j < v.len() && j < i + 90 {
                da += teuer(v[j]);
                let (a, b) = (self.f.ort(v[i]), self.f.ort(v[j]));
                if self.f.strecke_frei(a, b, &um, was) && summe(a, b) <= da + 2 {
                    best = j;
                }
                j += 1;
            }
            l.push(self.f.ort(v[best]));
            i = best;
        }
        Some((l, k))
    }

    /// bends instead of corners, where there is room
    fn runden(&self, l: &[P], halb: f32) -> Vec<P> {
        let um = scheibe(halb + 0.2);
        let mut v = vec![l[0]];
        for i in 1..l.len().saturating_sub(1) {
            let (a, b) = (minus(l[i], l[i - 1]), minus(l[i + 1], l[i]));
            let (la, lb) = (laenge(a), laenge(b));
            let c = skalar(einheit(a), einheit(b));
            let mut fertig = false;
            if c < 0.96 {
                for r in [6.0f32, 4.0, 2.5, 1.5] {
                    let r = r.min(0.48 * la).min(0.48 * lb);
                    let (p, q) = (hin(l[i], einheit(a), -r), hin(l[i], einheit(b), r));
                    let bogen: Vec<P> = [0.0f32, 0.25, 0.5, 0.75, 1.0].iter().map(|t| mi(mi(p, l[i], *t), mi(l[i], q, *t), *t)).collect();
                    if bogen.windows(2).all(|w| self.f.strecke_frei(w[0], w[1], &um, ZU)) {
                        v.extend(bogen);
                        fertig = true;
                        break;
                    }
                }
            }
            if !fertig {
                v.push(l[i]);
            }
        }
        if l.len() > 1 {
            v.push(l[l.len() - 1]);
        }
        v
    }

    /// without the knots two pieces of a line leave where they meet: no step shorter than a pace, no turning back on the spot
    fn glatt(&self, l: &[P], halb: f32) -> Vec<P> {
        let um = scheibe(halb + 0.2);
        let mut v: Vec<P> = l.to_vec();
        let mut i = 1;
        while i + 1 < v.len() {
            let (a, b) = (minus(v[i], v[i - 1]), minus(v[i + 1], v[i]));
            let kurz = laenge(a).min(laenge(b)) < 1.4;
            let kehrt = skalar(einheit(a), einheit(b)) < 0.1;
            // (the first piece runs straight out of its gate)
            if (kurz || kehrt) && (i > 1 || laenge(a) < 0.5) && self.f.strecke_frei(v[i - 1], v[i + 1], &um, ZU) || laenge(a) < 0.3 {
                v.remove(i);
                i = i.saturating_sub(1).max(1);
            } else {
                i += 1;
            }
        }
        v
    }

    /// lays it: its ground, its squares, on from there; at a street it opens like a trumpet
    fn legen(&mut self, l: &[P], halb: f32, art: Grund) {
        let l = self.glatt(l, halb);
        let mut l = self.runden(&l, halb);
        for i in (1..l.len().saturating_sub(1)).rev() {
            if abstand(l[i], l[i - 1]) < 0.5 {
                l.remove(i);
            }
        }
        let n = l.len();
        if n < 2 || abstand(l[n - 2], l[n - 1]) < 0.01 {
            return;
        }
        let d = einheit(minus(l[n - 1], l[n - 2]));
        let an_strasse = self.f.an(l[n - 1]) & STRASSE != 0;
        // (a little into what it leads to and comes from: no gap where they meet; under a pavement so far that its corners are there too where it comes aslant)
        l[n - 1] = hin(l[n - 1], d, if an_strasse { 2.0 } else { halb.min(1.5) });
        if self.f.an(l[0]) & HART != 0 {
            l[0] = hin(l[0], einheit(minus(l[0], l[1])), 0.6 * halb);
        }
        // (its mouth: a point 1.8 m before the pavement)
        let mund = if an_strasse && abstand(l[n - 2], l[n - 1]) > 3.9 { l.insert(n - 1, hin(l[n - 1], d, -3.1)); 0.9 } else { 0.0 };
        let (mut re, mut li) = (daneben(&l, halb), daneben(&l, -halb));
        let n = l.len();
        re[n - 1] = hin(re[n - 1], innen(d), mund);
        li[n - 1] = hin(li[n - 1], innen(d), -mund);
        li.reverse();
        re.extend(li);
        let re = richtig(re);
        // (its squares are those of its ground: what is counted later)
        self.f.vieleck(&re, &mut |c| if *c & ZU == 0 { *c = *c & (STRASSE | DA) | HART });
        for w in l.windows(2) {
            self.f.band(w[0], w[1], halb + 0.3, &mut |c| *c &= !(ZAUN | BAUM));
        }
        self.bau.grund(re, art);
        self.weiter_an(&l, halb);
        self.neu.push(Fahrt { punkte: l, halb, strasse: an_strasse });
    }

    /// a car goes on from there over what is paved now
    fn weiter_an(&mut self, l: &[P], halb: f32) {
        let mut v = Vec::new();
        let r = halb as i32 + 2;
        for w in l.windows(2) {
            let n = abstand(w[0], w[1]) as i32 + 1;
            for i in 0..=n {
                let p = mi(w[0], w[1], i as f32 / n as f32);
                for a in -r..=r {
                    for b in -r..=r {
                        if let Some(c) = self.f.nr((p.0 + a as f32, p.1 + b as f32)) && self.f.war_da(c) {
                            v.push(c);
                        }
                    }
                }
            }
        }
        v.sort_unstable();
        v.dedup();
        self.f.weiter(v);
    }

    /// a gap in the rows a drive goes through: whole bays, their cars with them
    fn durch_reihen(&mut self, l: &[P], halb: f32) {
        let b = &mut self.bau.b;
        let proben: Vec<P> = l.windows(2).flat_map(|w| { let n = (abstand(w[0], w[1]) / 0.5) as i32 + 1; let (a, b) = (w[0], w[1]); (0..=n).map(move |i| mi(a, b, i as f32 / n as f32)) }).collect();
        let k = proben.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |k: [f32; 4], p| [k[0].min(p.0), k[1].min(p.1), k[2].max(p.0), k[3].max(p.1)]);
        for nr in 0..b.flaechen.len() {
            let x = &b.flaechen[nr];
            if x.art != Grund::Parkplatz || x.ecken.len() != 4 || x.ecken.iter().all(|p| p.0 < k[0] - 4.0 || p.1 < k[1] - 4.0 || p.0 > k[2] + 4.0 || p.1 > k[3] + 4.0) {
                continue;
            }
            let e = [x.ecken[0], x.ecken[1], x.ecken[2], x.ecken[3]];
            let (u, v, lang, tief) = (einheit(minus(e[1], e[0])), einheit(minus(e[3], e[0])), abstand(e[0], e[1]), abstand(e[0], e[3]));
            let mut weg = (f32::MAX, f32::MIN);
            for p in &proben {
                let (x, y) = (skalar(minus(*p, e[0]), u), skalar(minus(*p, e[0]), v));
                if x > -halb && x < lang + halb && y > -0.3 && y < tief + 0.3 {
                    weg = (weg.0.min(x - halb - 0.1), weg.1.max(x + halb + 0.1));
                }
            }
            if weg.0 > weg.1 {
                continue;
            }
            // (whole bays; one broad one alone goes)
            let je = if tief > 8.0 { 3.7 } else { BREIT };
            let ganz = (lang / je + 0.3) as i32;
            let (von, bis) = (((weg.0 / je).max(0.0) as i32).min(ganz), ((weg.1 / je + 0.999).max(0.0) as i32).min(ganz));
            let teile: Vec<(f32, f32)> = [(0, von), (bis, ganz)].into_iter().filter(|t| t.1 - t.0 >= 2).map(|t| (t.0 as f32 * je, t.1 as f32 * je)).collect();
            let viereck = |t: (f32, f32)| vec![hin(e[0], u, t.0), hin(e[0], u, t.1), hin(e[3], u, t.1), hin(e[3], u, t.0)];
            let bleibt = |p: P| { let x = skalar(minus(p, e[0]), u); teile.iter().any(|t| x > t.0 && x < t.1) };
            b.dinge.retain(|d| !drin(&e, (d.x, d.z)) || !wagen(d.art) || bleibt((d.x, d.z)));
            self.f.vieleck(&e, &mut |c| *c &= !BUCHT);
            for t in &teile {
                self.f.vieleck(&viereck(*t), &mut |c| *c |= BUCHT);
            }
            match teile[..] {
                [] => b.flaechen[nr].art = Grund::Asphalt,
                [a] => b.flaechen[nr].ecken = viereck(a),
                [a, c, ..] => {
                    b.flaechen[nr].ecken = viereck(a);
                    b.flaechen.push(Flaeche { ecken: viereck(c), art: Grund::Parkplatz });
                }
            }
        }
    }

    /// what lies under the aisle before a row, or the slab it lies on
    fn platte(&self, nr: usize) -> Option<usize> {
        let e = &self.bau.b.flaechen[nr].ecken;
        let m = hin(mi(e[0], e[1], 0.5), einheit(minus(e[0], e[3])), 2.0);
        (nr.saturating_sub(90)..nr).rev().find(|i| { let f = &self.bau.b.flaechen[*i]; f.art != Grund::Parkplatz && f.ecken.len() > 2 && drin(&f.ecken, m) })
    }

    fn reihen(&mut self) {
        let alle: Vec<usize> = (0..self.bau.b.flaechen.len()).filter(|i| { let f = &self.bau.b.flaechen[*i]; f.art == Grund::Parkplatz && f.ecken.len() == 4 }).collect();
        for nr in alle {
            let e = self.bau.b.flaechen[nr].ecken.clone();
            if self.bau.b.flaechen[nr].art != Grund::Parkplatz || self.f.reihe(&e) {
                continue;
            }
            let v = einheit(minus(e[0], e[3]));
            let (n, lang) = (abstand(e[0], e[1]) as i32, abstand(e[0], e[1]));
            let start: Vec<usize> = (0..=n).filter_map(|i| self.f.nr(hin(mi(e[0], e[1], ((i as f32 + 0.5) / (n + 1) as f32 * lang).clamp(0.0, lang) / lang), v, 3.0))).collect();
            // (from its own aisle, where it has one)
            let auf: Vec<usize> = start.iter().copied().filter(|i| self.f.z[*i] & HART != 0).collect();
            let start = if auf.is_empty() { start } else { auf };
            let gross = abstand(e[0], e[3]) > 8.0;
            let weg = [(2.75f32, 60.0f32, false), (1.9, 80.0, false), (2.6, 90.0, true), (1.7, 110.0, true)].into_iter().filter(|x| !gross || x.0 > 1.8).find_map(|(h, k, b)| self.suche(&start, h, k, b).map(|w| (w.0, h, b)));
            let art = self.platte(nr).map(|i| self.bau.b.flaechen[i].art).filter(|a| befahrbar(*a)).unwrap_or(Grund::Asphalt);
            if let Some((l, h, b)) = weg {
                if b {
                    self.durch_reihen(&l, h);
                }
                if l.len() > 1 {
                    self.legen(&l, h, art);
                }
            }
            // ---- nobody gets there: a green
            if self.bau.b.flaechen[nr].art == Grund::Parkplatz && !self.f.reihe(&self.bau.b.flaechen[nr].ecken) {
                self.begruenen(nr);
            }
        }
    }

    fn begruenen(&mut self, nr: usize) {
        let platte = self.platte(nr);
        let e = self.bau.b.flaechen[nr].ecken.clone();
        self.bau.b.flaechen[nr].art = Grund::Rasen;
        self.bau.b.dinge.retain(|d| !(wagen(d.art) || matches!(d.art, Dingart::Tafel | Dingart::Ladesaeule | Dingart::Parkautomat)) || !drin(&e, (d.x, d.z)) && rand_abstand(&e, (d.x, d.z)) > 0.6);
        self.f.vieleck(&e, &mut |c| *c = 0);
        // (the last of its slab: that too)
        let Some(p) = platte.filter(|p| self.bau.b.flaechen[*p].art == Grund::Asphalt && inhalt(&self.bau.b.flaechen[*p].ecken).abs() < 2500.0) else { return };
        let q = self.bau.b.flaechen[p].ecken.clone();
        if self.bau.b.flaechen[p..(p + 120).min(self.bau.b.flaechen.len())].iter().any(|f| f.art == Grund::Parkplatz && drin(&q, schwerpunkt(&f.ecken))) {
            return;
        }
        if !self.f.zellen(&q).iter().any(|i| self.f.z[*i] & DA != 0) {
            self.bau.b.flaechen[p].art = Grund::Rasen;
            self.f.vieleck(&q, &mut |c| *c &= !HART);
            self.bau.b.dinge.retain(|d| !wagen(d.art) || !drin(&q, (d.x, d.z)));
        }
    }

    fn tore(&mut self) {
        let dorf = matches!(self.bau.a.art, OrtArt::Dorf | OrtArt::Weiler);
        for h in 0..self.bau.b.haeuser.len() {
            let haus = self.bau.b.haeuser[h];
            for i in 0..haus.zahl as usize {
                let teile = self.bau.b.teile(&haus);
                let mut t = teile[i];
                let Some((mut q, mut aus, mut tor, breit)) = front(&haus, teile, i) else { continue };
                if tor.iter().all(|x| self.f.tor(hin(q, innen_quer(aus), *x), aus)) {
                    continue;
                }
                let klein = haus.art == Hausart::Garage;
                let halb = if klein { 1.5 } else { (breit + 0.35).clamp(1.5, 2.2) };
                let wurf = hash2((t.x * 4.0) as i32, (t.z * 4.0) as i32, 0xFA47);
                let heer = matches!(haus.art, Hausart::Fahrzeughalle | Hausart::Munitionsbunker | Hausart::Unterkunft);
                let hof = matches!(haus.art, Hausart::Scheune | Hausart::Stall | Hausart::Bauernhaus | Hausart::Schuppen | Hausart::Saegewerk | Hausart::Wassermuehle | Hausart::Forsthaus);
                let art = if heer { Grund::Beton } else if hof { [Grund::Kies, Grund::Kies, Grund::Pflaster, Grund::Beton][wurf as usize >> 5 & 3] } else if klein { if dorf { [Grund::Kies, Grund::Pflaster, Grund::Verbund, Grund::Kies][wurf as usize >> 5 & 3] } else { [Grund::Pflaster, Grund::Verbund, Grund::Pflaster, Grund::Asphalt][wurf as usize >> 5 & 3] } } else { [Grund::Asphalt, Grund::Beton, Grund::Verbund, Grund::Asphalt][wurf as usize >> 5 & 3] };
                if self.zum_tor(q, aus, &tor, breit, halb, art) {
                    continue;
                }
                // ---- not from there: its gate is on the other side
                if t.dach != Dachform::Pult && !t.hat(merkmal::RUND) && !t.hat(merkmal::GAUBEN) {
                    t.hin = mal(t.hin, -1.0);
                    (q, aus) = (hin(q, aus, -t.tief), mal(aus, -1.0));
                    tor.reverse();
                    if tor.iter().all(|x| self.f.tor(hin(q, innen_quer(aus), *x), aus)) || self.zum_tor(q, aus, &tor, breit, halb, art) {
                        self.bau.b.trakte[haus.erster as usize + i].hin = t.hin;
                        continue;
                    }
                }
                // ---- nobody gets there with a car: a door, a garage is a shed
                if klein {
                    self.bau.b.haeuser[h].art = Hausart::Schuppen;
                }
                let t = &mut self.bau.b.trakte[haus.erster as usize + i];
                t.merkmale = t.merkmale & !merkmal::TORE | merkmal::TUER;
            }
        }
    }

    fn zum_tor(&mut self, q: P, aus: P, tor: &[f32], breit: f32, halb: f32, art: Grund) -> bool {
        let u = innen_quer(aus);
        let (a, e) = (tor[0], tor[tor.len() - 1]);
        let m = hin(q, u, 0.5 * (a + e));
        let um = scheibe(1.3);
        // ---- how far straight out there is room
        let raum = |s: &Self, x: f32| (2..=14).take_while(|i| s.f.nr(hin(hin(q, u, x), aus, 0.5 * *i as f32 + 0.6)).is_some_and(|c| s.f.frei(c, &um, ZU | BUCHT))).count() as f32 * 0.5 + 0.8;
        let weg = |s: &mut Self, start: &[usize]| [(halb, 70.0f32), (1.4, 110.0), (1.25, 130.0)].into_iter().find_map(|(h, k)| s.suche(start, h, k, false).map(|w| (w.0, h)));
        if tor.len() > 1 {
            // (before several a yard along all of them)
            let tief = tor.iter().map(|x| raum(self, *x)).fold(f32::MAX, f32::min).min(5.5);
            if tief < 2.2 {
                return false;
            }
            let l = 0.5 * (e - a) + breit + 0.3;
            let (von, bis) = (hin(hin(m, u, -l), aus, 0.5 * tief), hin(hin(m, u, l), aus, 0.5 * tief));
            let n = (2.0 * l) as i32;
            let start: Vec<usize> = (0..=n).filter_map(|i| self.f.nr(hin(mi(von, bis, i as f32 / n.max(1) as f32), aus, (1.8 - 0.5 * tief).max(0.0)))).collect();
            let Some((w, h)) = weg(self, &start) else { return false };
            let p = richtig(vec![hin(m, u, -l), hin(m, u, l), hin(hin(m, u, l), aus, tief), hin(hin(m, u, -l), aus, tief)]);
            self.f.vieleck(&p, &mut |c| if *c & ZU == 0 { *c = *c & (STRASSE | DA) | HART });
            self.bau.grund(p, art);
            self.neu.push(Fahrt { punkte: vec![von, bis], halb: 0.5 * tief, strasse: false });
            self.weiter_an(&[von, bis], 0.5 * tief + 1.0);
            if !tor.iter().all(|x| self.f.tor(hin(q, u, *x), aus)) && w.len() > 1 {
                self.legen(&w, h, art);
            }
            return true;
        }
        let r = raum(self, a).min(6.5);
        if r < 2.0 {
            return false;
        }
        // (a street, a yard straight before it)
        let gerade = (3..=2 * r as i32).map(|i| 0.5 * i as f32).find(|s| self.f.an(hin(m, aus, *s)) & DA != 0);
        if let Some(s) = gerade {
            self.legen(&[hin(m, aus, 0.1), hin(m, aus, s.max(1.2))], halb, art);
            return true;
        }
        let start: Vec<usize> = self.f.nr(hin(m, aus, r)).into_iter().collect();
        let Some((w, h)) = weg(self, &start) else { return false };
        let mut line = vec![hin(m, aus, 0.1)];
        if r > 4.0 {
            line.push(hin(m, aus, 0.55 * r));
        }
        line.extend(w);
        self.legen(&line, h, art);
        true
    }

    /// a village's yards and pads
    fn hoefe(&mut self) {
        for nr in 0..self.bau.b.flaechen.len() {
            let x = &self.bau.b.flaechen[nr];
            if !befahrbar(x.art) || x.art == Grund::Parkplatz || x.ecken.len() < 3 || inhalt(&x.ecken).abs() < 45.0 {
                continue;
            }
            let (e, art) = (x.ecken.clone(), x.art);
            let hart: Vec<usize> = self.f.zellen(&e).into_iter().filter(|i| self.f.z[*i] & HART != 0 && self.f.z[*i] & (ZU | BUCHT) == 0).collect();
            if hart.len() < 30 || hart.iter().any(|i| self.f.z[*i] & DA != 0) {
                continue;
            }
            let weg = [(1.6f32, 60.0f32), (1.35, 75.0)].into_iter().find_map(|(h, k)| self.suche(&hart, h, k, false).map(|w| (w.0, h)));
            match weg {
                Some((l, h)) if l.len() > 1 => self.legen(&l, h, if matches!(art, Grund::Asphalt | Grund::Beton | Grund::Pflaster | Grund::Verbund) { art } else { Grund::Kies }),
                Some(_) => {}
                None => {
                    self.bau.b.flaechen[nr].art = Grund::Wiese;
                    self.f.vieleck(&e, &mut |c| *c &= !HART);
                }
            }
        }
    }

    /// fences get a gate, trees and what else stands in a drive go
    fn freimachen(&mut self) {
        let r = self.bau.a.radius * 1.3 + 60.0;
        let mut korb = Raster::neu(r, 16.0);
        let mut stuecke: Vec<(P, P, f32)> = Vec::new();
        for f in &self.neu {
            for w in f.punkte.windows(2) {
                let h = f.halb + 1.0;
                korb.ein([w[0].0.min(w[1].0) - h, w[0].1.min(w[1].1) - h, w[0].0.max(w[1].0) + h, w[0].1.max(w[1].1) + h], stuecke.len() as u32);
                stuecke.push((w[0], w[1], f.halb));
            }
        }
        let auf = |p: P, luft: f32| korb.irgend([p.0, p.1, p.0, p.1], |n| { let s = &stuecke[n as usize]; lot(p, s.0, s.1).0 < (s.2 + luft) * (s.2 + luft) });
        let b = &mut self.bau.b;
        b.baeume.retain(|t| !auf((t.x, t.z), 0.5));
        b.dinge.retain(|d| wagen(d.art) || groesse(d.art, d.wurf).is_some() && !matches!(d.art, Dingart::Wagenbox) || matches!(d.art, Dingart::Schranke | Dingart::Parkschranke | Dingart::Oberleitungsmast | Dingart::Strommast | Dingart::Container | Dingart::Steg) || !auf((d.x, d.z), 0.35));
        let mut neu: Vec<Zaun> = Vec::new();
        b.zaeune.retain_mut(|z| {
            if matches!(z.art, Zaunart::Freileitung | Zaunart::Stadtmauer | Zaunart::Kaimauer) || !z.punkte.windows(2).any(|w| { let n = (abstand(w[0], w[1]) / 0.8) as i32 + 1; (0..=n).any(|i| auf(mi(w[0], w[1], i as f32 / n as f32), 0.3)) }) {
                return true;
            }
            for t in teile_wo(&z.punkte, 0.5, &|p| !auf(p, 0.3)) {
                if bogenmass(&t) > 0.7 {
                    neu.push(Zaun { punkte: t, art: z.art, hoch: z.hoch });
                }
            }
            false
        });
        b.zaeune.extend(neu);
    }
}

fn wagen(a: Dingart) -> bool {
    matches!(a, Dingart::Auto | Dingart::Lieferwagen | Dingart::Lastwagen | Dingart::Bus | Dingart::Traktor | Dingart::Anhaenger | Dingart::Gabelstapler)
}

/// along a front, as kirchenbau::Wand counts it
fn innen_quer(aus: P) -> P {
    (aus.1, -aus.0)
}

/// a wing's gates: the middle of its front, the way out, where along it they are, half a gate's breadth
fn front(haus: &Haus, teile: &[Trakt], i: usize) -> Option<(P, P, Vec<f32>, f32)> {
    let t = &teile[i];
    if !t.hat(merkmal::TORE) || t.ab > 0.5 || t.hat(merkmal::RAMPE) || haus.art == Hausart::Lokschuppen {
        return None;
    }
    let (p, w) = (Plan::von(haus, teile, i), wand(t, 0));
    if !p.hat_tore(w.halb) {
        return None;
    }
    let (zahl, halb, _) = p.tormass(w.halb);
    Some((w.ort(0.0, 0.0), w.aus, (0..zahl).map(|k| Plan::tor(w.halb, k, zahl)).collect(), halb))
}

/// slabs of asphalt: their numbers, whether rows of bays lie on them, all that are near each other in pairs with what lies between
fn fugen(b: &Bestand) -> Vec<[P; 4]> {
    let asphalt: Vec<(&[P], [f32; 4])> = b.flaechen.iter().filter(|f| f.art == Grund::Asphalt && f.ecken.len() == 4 && (60.0..9000.0).contains(&inhalt(&f.ecken).abs()))
        .map(|f| (&f.ecken[..], f.ecken.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |k, p| [k[0].min(p.0), k[1].min(p.1), k[2].max(p.0), k[3].max(p.1)]))).collect();
    if asphalt.is_empty() {
        return Vec::new();
    }
    let r = asphalt.iter().map(|a| a.1[2].abs().max(a.1[3].abs()).max(a.1[0].abs()).max(a.1[1].abs())).fold(0.0f32, f32::max) + 5.0;
    let mut korb = Raster::neu(r, 30.0);
    for (n, a) in asphalt.iter().enumerate() {
        korb.ein(a.1, n as u32);
    }
    let mut mit = vec![false; asphalt.len()];
    for m in b.flaechen.iter().filter(|f| f.art == Grund::Parkplatz && f.ecken.len() == 4).map(|f| schwerpunkt(&f.ecken)) {
        korb.irgend([m.0, m.1, m.0, m.1], |n| { mit[n as usize] |= drin(asphalt[n as usize].0, m); false });
    }
    let mut v = Vec::new();
    for i in (0..asphalt.len()).filter(|i| mit[*i]) {
        let (e, k) = asphalt[i];
        let (u, w, la, lb) = (einheit(minus(e[1], e[0])), einheit(minus(e[3], e[0])), abstand(e[0], e[1]), abstand(e[0], e[3]));
        let mut nachbarn: Vec<u32> = Vec::new();
        korb.irgend([k[0] - 3.5, k[1] - 3.5, k[2] + 3.5, k[3] + 3.5], |n| { if n as usize != i && !(mit[n as usize] && (n as usize) < i) && !nachbarn.contains(&n) { nachbarn.push(n) } false });
        nachbarn.sort_unstable();
        for n in nachbarn {
            let q = asphalt[n as usize].0;
            let c = skalar(einheit(minus(q[1], q[0])), u).abs();
            if c > 0.05 && c < 0.998 {
                continue;
            }
            let x = q.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |s, p| { let d = minus(*p, e[0]); let (a, b) = (skalar(d, u), skalar(d, w)); [s[0].min(a), s[1].min(b), s[2].max(a), s[3].max(b)] });
            // (beside each other one way, a strip between them the other)
            for quer in [false, true] {
                let (a, lang, breit) = if quer { ([x[1], x[0], x[3], x[2]], lb, la) } else { (x, la, lb) };
                let (von, bis) = (a[1].max(0.0), a[3].min(breit));
                let (g0, g1) = if a[0] >= lang { (lang, a[0]) } else { (a[2], 0.0) };
                if bis - von > 3.0 && g1 - g0 > 0.1 && g1 - g0 < 3.2 {
                    let p = |s: f32, t: f32| if quer { hin(hin(e[0], w, s), u, t) } else { hin(hin(e[0], u, s), w, t) };
                    v.push([p(g0 - 0.05, von), p(g1 + 0.05, von), p(g1 + 0.05, bis), p(g0 - 0.05, bis)]);
                }
            }
        }
    }
    v
}

/// strips of lawn under 3.2 m between two slabs with bays on them (a rule: pruefen)
pub fn inseln(b: &Bestand) -> Vec<P> {
    let v = fugen(b);
    let mut raus: Vec<P> = Vec::new();
    for q in &v {
        let m = mi(q[0], q[2], 0.5);
        let hart = b.flaechen.iter().rev().find(|f| f.ecken.len() > 2 && drin(&f.ecken, m)).is_some_and(|f| befahrbar(f.art));
        if !hart && !b.trakte.iter().any(|t| t.ab < 1.0 && drin(&eckig((t.x, t.z), innen(t.hin), t.breit + 0.6, t.tief + 0.6), m)) {
            raus.push(m);
        }
    }
    raus
}

/// car parks that lie side by side are one: what is left between them is paved, its fence, its trees go
fn zusammen(bau: &mut Bau) -> Vec<Fahrt> {
    let mut neu = Vec::new();
    for q in fugen(&bau.b) {
        let (a, b) = (mi(q[0], q[1], 0.5), mi(q[3], q[2], 0.5));
        let breit = abstand(q[0], q[1]);
        // (no wall, no street, no path between them)
        let n = (abstand(a, b) / 1.5) as i32 + 1;
        if (0..=n).any(|i| { let p = mi(a, b, i as f32 / n as f32); bau.im_haus(p, 0.3) || bau.zur_strasse(p, 2.0) < 0.5 * breit }) {
            continue;
        }
        bau.grund(richtig(q.to_vec()), Grund::Asphalt);
        neu.push(Fahrt { punkte: vec![a, b], halb: 0.5 * breit, strasse: false });
    }
    neu
}

/// the last of a place's plan: a drive to every row of bays, every gate, every paved yard of a village
pub fn anschliessen(bau: &mut Bau) {
    if !matches!(bau.a.art, OrtArt::Grossstadt | OrtArt::Stadt | OrtArt::Dorf | OrtArt::Weiler | OrtArt::Einzel) {
        return;
    }
    let neu = zusammen(bau);
    let mut f = Feld::neu(&bau.b, bau.a.bahn, &[]);
    f.fluten();
    let dorf = matches!(bau.a.art, OrtArt::Dorf | OrtArt::Weiler);
    let mut x = Leger { bau, f, s: Suche::neu(), neu };
    x.reihen();
    x.tore();
    if dorf {
        x.hoefe();
    }
    x.freimachen();
    let neu = core::mem::take(&mut x.neu);
    bau.b.fahrten = neu;
    let t = Tore::neu(&bau.b, None);
    vor_toren_frei(&mut bau.b, &t);
}

/// how far a thing that would be in the way before a gate reaches from its middle; None: it drives, or it belongs there
fn im_weg(d: &Ding) -> Option<f32> {
    use Dingart as D;
    match d.art {
        a if wagen(a) => None,
        D::Schranke | D::Parkschranke | D::Wagenbox | D::Oberleitungsmast | D::Strommast | D::Leitungsmast | D::Signal | D::Prellbock | D::Steg => None,
        D::Gueterwagen | D::Kesselwagen | D::Flachwagen | D::Lokomotive | D::Boot => None,
        D::Misthaufen | D::Sandhaufen | D::Erdhaufen => Some(1.9),
        D::Schuettgut => Some(3.5),
        D::Container | D::Holzstapel | D::Strohballen | D::Rohre | D::Bauwagen => Some(1.3),
        D::Gartenmoebel | D::Kabeltrommel | D::Trampolin | D::Klettergeruest | D::Schaukel | D::Palettenstapel => Some(1.0),
        a => Some(groesse(a, d.wurf).map_or(0.35, |h| h.0.min(h.1))),
    }
}

/// every gate: the middle of its sill, the way out, half its breadth, how long the drive up to it is
pub struct Tore {
    v: Vec<(P, P, f32, f32)>,
    korb: Raster,
}

impl Tore {
    /// `boden`: the ground's height at a place (about the place's middle), once the land has one: a gate over the ground has a drive up to it (lage.rs)
    pub fn neu(b: &Bestand, boden: Option<&dyn Fn(f32, f32) -> f32>) -> Tore {
        let mut v = Vec::new();
        for h in &b.haeuser {
            let teile = b.teile(h);
            let mut null = None;
            for i in 0..h.zahl as usize {
                let Some((q, aus, tor, halb)) = front(h, teile, i) else { continue };
                let lang = |x: f32| boden.map_or(0.0, |g| {
                    let y = *null.get_or_insert_with(|| teile.iter().flat_map(|t| [(0.0, 0.0), (1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)].map(|(p, q)| t.ecke(p, q))).map(|e| g(e.0, e.1)).fold(f32::MIN, f32::max) + 0.15);
                    let w = wand(&teile[i], 0);
                    Plan::von(h, teile, i).torschwelle(x, halb, y + teile[i].ab, &|a, weit| { let q = w.ort(a, weit); g(q.0, q.1) }).1
                });
                v.extend(tor.iter().map(|x| *x).map({ let mut lang = lang; move |x| (hin(q, innen_quer(aus), x), aus, halb, lang(x)) }));
            }
        }
        let weit = v.iter().map(|t| t.0.0.abs().max(t.0.1.abs())).fold(0.0f32, f32::max) + 20.0;
        let mut korb = Raster::neu(weit, 16.0);
        for (n, (q, ..)) in v.iter().enumerate() {
            korb.ein([q.0 - 13.0, q.1 - 13.0, q.0 + 13.0, q.1 + 13.0], n as u32);
        }
        Tore { v, korb }
    }

    /// does a thing at q, reaching so far, lie on the drive up to a gate or in the four metres before that
    fn davor(&self, q: P, r: f32) -> bool {
        self.korb.irgend([q.0, q.1, q.0, q.1], |n| {
            let (m, aus, halb, lang) = self.v[n as usize];
            let (x, y) = (skalar(minus(q, m), innen_quer(aus)).abs(), skalar(minus(q, m), aus));
            x < halb + r - 0.3 && y > 0.0 && y < lang + 4.0 + r
        })
    }
}

/// what stands right before a gate: a dung heap, a stack of wood, a tree
pub fn vor_toren(b: &Bestand, boden: Option<&dyn Fn(f32, f32) -> f32>) -> Vec<P> {
    let t = Tore::neu(b, boden);
    let baum = b.baeume.iter().map(|b| (b.x, b.z)).filter(|p| t.davor(*p, 0.5));
    baum.chain(b.dinge.iter().filter(|d| im_weg(d).is_some_and(|r| t.davor((d.x, d.z), r))).map(|d| (d.x, d.z))).collect()
}

/// they go; a farm's dung heap finds another place in its yard (hof.rs)
pub fn vor_toren_frei(b: &mut Bestand, t: &Tore) {
    if !t.v.is_empty() {
        b.dinge.retain(|d| im_weg(d).is_none_or(|r| !t.davor((d.x, d.z), r)));
        b.baeume.retain(|b| !t.davor((b.x, b.z), 0.5));
    }
}

/// is a place so far before one of the gates of the last few houses built
pub fn vor_neuem_tor(b: &Bestand, q: P, r: f32, weit: f32) -> bool {
    b.haeuser.iter().rev().take(5).any(|h| (0..h.zahl as usize).any(|i| front(h, b.teile(h), i).is_some_and(|(m, aus, tor, halb)| {
        let (x, y) = (skalar(minus(q, m), innen_quer(aus)), skalar(minus(q, m), aus));
        y > -1.0 && y < weit + r && tor.iter().any(|t| (t - x).abs() < halb + r)
    })))
}

/// what cars do not get to: of so many rows of bays (and bays), gates, paved places over 60 m² (a village's), and where
#[derive(Clone, Debug, Default)]
pub struct Ohne {
    pub reihen: usize,
    pub buchten: usize,
    pub tore: usize,
    pub hoefe: usize,
    pub reihen_ohne: Vec<P>,
    pub tore_ohne: Vec<(P, P, Hausart)>,
    pub hoefe_ohne: Vec<P>,
    /// the same by their numbers: the rows and the paved places in Bestand::flaechen; the gates in Bestand::haeuser, with the wing
    reihen_nr: Vec<u32>,
    hoefe_nr: Vec<u32>,
    tore_nr: Vec<(u32, u32)>,
}

/// the region's roads near a place, about its middle
pub fn strassen_um(l: &crate::Landstrich, o: &crate::orte::Ort) -> Vec<(Vec<P>, f32)> {
    let nahe = |p: &P| laenge((p.0 - o.x, p.1 - o.z)) < 1.2 * o.radius + 60.0;
    l.netz.strassen.iter().filter(|s| s.klasse != Klasse::Bahn && s.klasse != Klasse::Autobahn && s.punkte.iter().any(nahe)).map(|s| (s.punkte.iter().map(|p| (p.0 - o.x, p.1 - o.z)).collect(), s.halb)).collect()
}

/// what the last steps of the land have cut off (a house moved back from the pavement closes a gateway, say) is no car park and no gate any more, in a village no yard
pub fn nachziehen(b: &mut Bestand, o: &Ohne) {
    for nr in &o.reihen_nr {
        let f = &mut b.flaechen[*nr as usize];
        f.art = Grund::Rasen;
        b.dinge.retain(|d| !(wagen(d.art) || matches!(d.art, Dingart::Tafel | Dingart::Ladesaeule | Dingart::Parkautomat)) || !drin(&f.ecken, (d.x, d.z)) && rand_abstand(&f.ecken, (d.x, d.z)) > 0.6);
    }
    for nr in &o.hoefe_nr {
        b.flaechen[*nr as usize].art = Grund::Rasen;
    }
    // (a shop's window takes the whole front)
    b.trakte.iter_mut().filter(|t| t.hat(merkmal::LADEN) && t.hat(merkmal::TORE)).for_each(|t| t.merkmale &= !merkmal::TORE);
    for (h, t) in &o.tore_nr {
        let haus = &mut b.haeuser[*h as usize];
        if haus.art == Hausart::Garage {
            haus.art = Hausart::Schuppen;
        }
        let t = &mut b.trakte[haus.erster as usize + *t as usize];
        t.merkmale = t.merkmale & !merkmal::TORE | merkmal::TUER;
    }
}

pub fn zaehlen(b: &Bestand, art: OrtArt, mehr: &[(Vec<P>, f32)]) -> Ohne {
    let mut o = Ohne::default();
    let mut f = Feld::neu(b, &[], mehr);
    f.fluten();
    for (nr, x) in b.flaechen.iter().enumerate().filter(|(_, x)| x.art == Grund::Parkplatz && x.ecken.len() == 4) {
        o.reihen += 1;
        o.buchten += (abstand(x.ecken[0], x.ecken[1]) / BREIT + 0.3) as usize;
        if !f.reihe(&x.ecken) {
            o.reihen_ohne.push(mi(x.ecken[0], x.ecken[2], 0.5));
            o.reihen_nr.push(nr as u32);
        }
    }
    for (nr, h) in b.haeuser.iter().enumerate() {
        for i in 0..h.zahl as usize {
            let Some((q, aus, tor, _)) = front(h, b.teile(h), i) else { continue };
            // (behind a wall there is none)
            if tor.iter().all(|x| f.an(hin(hin(q, innen_quer(aus), *x), aus, 0.7)) & ZU != 0) {
                continue;
            }
            o.tore += 1;
            if !tor.iter().all(|x| f.tor(hin(q, innen_quer(aus), *x), aus)) {
                o.tore_ohne.push((q, aus, h.art));
                o.tore_nr.push((nr as u32, i as u32));
            }
        }
    }
    if matches!(art, OrtArt::Dorf | OrtArt::Weiler) {
        for (nr, x) in b.flaechen.iter().enumerate().filter(|(_, x)| befahrbar(x.art) && x.art != Grund::Parkplatz && x.ecken.len() > 2 && inhalt(&x.ecken).abs() > 60.0) {
            let hart: Vec<usize> = f.zellen(&x.ecken).into_iter().filter(|i| f.z[*i] & HART != 0 && f.z[*i] & ZU == 0).collect();
            o.hoefe += 1;
            if hart.len() > 30 && !hart.iter().any(|i| f.z[*i] & DA != 0) {
                o.hoefe_ohne.push(schwerpunkt(&x.ecken));
                o.hoefe_nr.push(nr as u32);
            }
        }
    }
    o
}
