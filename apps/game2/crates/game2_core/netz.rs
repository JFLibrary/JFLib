// netz -- (wave 5) the roads the traffic drives on: content/fahrzeuge/netz.jfs, made from the plan by tools/netz.py
//
//   Spur      a lane from one junction to the next, right-hand traffic
//   Kreuzweg  a way through a junction from one lane onto another: its right of way (rang), which others cross it or lead into the same
//             lane, where it crosses the rails
//   Knoten    a junction, a square, an edge of the built town (vehicles come and go there), a dead end
//   Netz      all of it, and for each lane and way how fast its bends let one drive
//
// A place on the net is a piece (a lane or a way, Stueck) and a length along it; a vehicle holds the pieces it goes over as its route
// (verkehr.rs).

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use physics::math::{atan2, sqrt};

use crate::daten::{Daten, Wert};
use crate::gelaende::Gelaende;
use crate::weg::Weg;

pub const NETZ_JFS: &str = include_str!("../../content/fahrzeuge/netz.jfs");

/// a piece of the net
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stueck {
    Spur(u16),
    Weg(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KnotenArt {
    Kreuzung,
    Platz,
    /// the edge of the built town
    Rand,
    Ende,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knoten {
    pub ort: [f64; 2],
    pub art: KnotenArt,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spur {
    pub strasse: String,
    pub von: usize,
    pub nach: usize,
    pub tempo: f64,
    /// a main street, a country road
    pub haupt: bool,
    pub land: bool,
    /// how far right of the street's middle, the width of the whole roadway
    pub quer: f64,
    pub breite: f64,
    /// the tram runs in the street's middle
    pub bahn: bool,
    pub weg: Weg,
    /// the ways that lead on from its end
    pub weiter: Vec<u16>,
    /// the bends: [length, the root of the radius there] every BOGEN metres
    pub bogen: Vec<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Richtung {
    Gerade,
    Rechts,
    Links,
    Wende,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Kreuzweg {
    pub von: u16,
    pub nach: u16,
    pub art: Richtung,
    pub rang: i32,
    /// the ways that come too near to this one (they cross it, lead into the same lane, turn off from the same lane), from which
    /// length along them on they are clear of it again (a vehicle whose rear is past it is no longer in the way), and from which
    /// length along this one on they are near
    pub kreuzt: Vec<(u16, f64, f64)>,
    /// over the rails: [from, to] along the way, [from, to] along the tram's line
    pub gleis: Vec<[f64; 4]>,
    pub weg: Weg,
    pub bogen: Vec<f64>,
}

impl Kreuzweg {
    /// do two ways lead over the same junction
    pub fn knoten_gleich(&self, o: &Kreuzweg, n: &Netz) -> bool {
        n.spuren[self.von as usize].nach == n.spuren[o.von as usize].nach
    }
}

/// the spacing of the bends' values (m)
pub const BOGEN: f64 = 2.0;
/// two ways nearer than this are in each other's way (two vehicles and a little air), looked at every PAAR metres
const BREIT: f64 = 2.1;
const PAAR: f64 = 0.8;

#[derive(Clone, Debug, PartialEq)]
pub struct Netz {
    pub knoten: Vec<Knoten>,
    pub spuren: Vec<Spur>,
    pub wege: Vec<Kreuzweg>,
    /// the built cells [x0, z0, x1, z1]
    pub gebaut: [f64; 4],
    /// (wave 5, part 2) how many of the lanes are the town's: those after them are the country road's to Erlenried, on which no vehicle
    /// starts and which no lane of the town leads to by itself
    pub stadt: usize,
    /// ... the town's last lane and the way from it onto them (a vehicle at the town's edge that somebody follows drives on there,
    /// turns in the village and comes back; an errand's way leads there)
    pub ueber_land: Option<(u16, u16)>,
    /// the ground under it
    pub gelaende: Arc<Gelaende>,
}

/// the country road beyond the town's net: its middle from the net's edge to Erlenried's square (citymap.jfs: Landstraße nach Erlenried,
/// Dorfstraße, Dorfplatz)
const LANDSTRASSE: &str = "Landstraße nach Erlenried";
pub const LAND: [[f64; 2]; 4] = [[251.829, 499.67], [330.0, 650.0], [480.0, 800.0], [600.0, 800.0]];
/// the turn on the village's square: the radius of the circle to the left, of the bend back into the road (m)
const WENDE: [f64; 2] = [9.0, 6.0];
const DORFSTRASSE: &str = "Dorfstraße";

/// a line beside another one, `rechts` metres to the right of its direction, its corners rounded
fn neben(p: &[[f64; 2]], rechts: f64) -> Vec<[f64; 2]> {
    let r = |a: [f64; 2], b: [f64; 2]| {
        let (x, z) = (b[0] - a[0], b[1] - a[1]);
        let l = sqrt(x * x + z * z);
        [x / l, z / l]
    };
    let n = p.len();
    let mut out = Vec::new();
    for i in 0..n {
        let (vor, nach) = (if i > 0 { r(p[i - 1], p[i]) } else { r(p[0], p[1]) }, if i + 1 < n { r(p[i], p[i + 1]) } else { r(p[n - 2], p[n - 1]) });
        // (the corner of the line beside it lies on the two directions' middle)
        let q = [-vor[1] - nach[1], vor[0] + nach[0]];
        let c = rechts / (0.5 * (q[0] * q[0] + q[1] * q[1]));
        let e = [p[i][0] + q[0] * c, p[i][1] + q[1] * c];
        if i == 0 || i + 1 == n {
            out.push(e);
            continue;
        }
        const T: f64 = 14.0;
        let (a, b) = ([e[0] - vor[0] * T, e[1] - vor[1] * T], [e[0] + nach[0] * T, e[1] + nach[1] * T]);
        for k in 0..=12 {
            let t = k as f64 / 12.0;
            let u = 1.0 - t;
            out.push([0, 1].map(|j| u * u * a[j] + 2.0 * u * t * e[j] + t * t * b[j]));
        }
    }
    out
}

/// the root of the radius of the bend at every BOGEN metres of a line: by how much the chord of a car's axles turns over 2 m
fn bogen(w: &Weg) -> Vec<f64> {
    let l = w.laenge();
    let n = (l / BOGEN) as usize + 2;
    let mut v = Vec::with_capacity(n);
    let kurs = |s: f64| {
        let (a, _) = w.bei((s - 1.2).max(0.0));
        let (b, _) = w.bei((s + 1.2).min(l));
        atan2(b[1] - a[1], b[0] - a[0])
    };
    for k in 0..n {
        let s = k as f64 * BOGEN;
        let d = game::camera::wrap_angle(kurs(s + 1.0) - kurs(s - 1.0)).abs();
        v.push(sqrt(2.0 / d.max(1e-3)));
    }
    v
}

impl Netz {
    pub fn eingebaut(gelaende: &Arc<Gelaende>) -> Result<Netz, String> {
        Netz::lesen(NETZ_JFS, gelaende)
    }

    pub fn lesen(src: &str, gelaende: &Arc<Gelaende>) -> Result<Netz, String> {
        let d = Daten::lesen(src).map_err(|e| format!("netz.jfs: {e}"))?;
        let liste = |n: &str| d.get(n).and_then(|v| v.liste()).ok_or_else(|| format!("netz.jfs: {n} fehlt"));
        let z = |w: &Wert, n: &str| w.get(n).and_then(|v| v.zahl()).ok_or_else(|| format!("netz.jfs: {n} fehlt"));
        let t = |w: &Wert, n: &str| w.get(n).and_then(|v| v.text()).map(String::from).ok_or_else(|| format!("netz.jfs: {n} fehlt"));
        let mut knoten = Vec::new();
        for k in liste("knoten")? {
            let ort = k.get("ort").and_then(|v| v.zahlen::<2>()).ok_or("netz.jfs: knoten.ort fehlt")?;
            let art = match t(k, "art")?.as_str() {
                "kreuzung" => KnotenArt::Kreuzung,
                "rand" => KnotenArt::Rand,
                "ende" => KnotenArt::Ende,
                _ => KnotenArt::Platz,
            };
            knoten.push(Knoten { ort, art });
        }
        let mut spuren = Vec::new();
        for s in liste("spuren")? {
            let weg = s.get("punkte").and_then(Weg::aus).ok_or("netz.jfs: eine Spur ohne Linie")?;
            let klasse = t(s, "klasse")?;
            let (von, nach) = (z(s, "von")? as usize, z(s, "nach")? as usize);
            if von >= knoten.len() || nach >= knoten.len() {
                return Err(String::from("netz.jfs: eine Spur zu einem Knoten, den es nicht gibt"));
            }
            let b = bogen(&weg);
            spuren.push(Spur {
                strasse: t(s, "strasse")?,
                von,
                nach,
                tempo: z(s, "tempo")?,
                haupt: klasse == "main",
                land: klasse == "country",
                quer: z(s, "quer")?,
                breite: z(s, "breite")?,
                bahn: matches!(s.get("bahn"), Some(Wert::Bool(true))),
                weg,
                weiter: Vec::new(),
                bogen: b,
            });
        }
        let mut wege = Vec::new();
        for (i, w) in liste("wege")?.iter().enumerate() {
            let weg = w.get("punkte").and_then(Weg::aus).ok_or("netz.jfs: ein Weg ohne Linie")?;
            let (von, nach) = (z(w, "von")? as usize, z(w, "nach")? as usize);
            if von >= spuren.len() || nach >= spuren.len() {
                return Err(String::from("netz.jfs: ein Weg zu einer Spur, die es nicht gibt"));
            }
            let art = match t(w, "art")?.as_str() {
                "gerade" => Richtung::Gerade,
                "rechts" => Richtung::Rechts,
                "links" => Richtung::Links,
                _ => Richtung::Wende,
            };
            let mut gleis = Vec::new();
            for g in w.get("gleis").and_then(|v| v.liste()).ok_or("netz.jfs: gleis fehlt")? {
                gleis.push(g.zahlen::<4>().ok_or("netz.jfs: gleis: [a, b, c, d] erwartet")?);
            }
            let mut kreuzt = Vec::new();
            for k in w.get("kreuzt").and_then(|v| v.liste()).ok_or("netz.jfs: kreuzt fehlt")? {
                kreuzt.push((k.zahl().ok_or("netz.jfs: kreuzt: eine Zahl erwartet")? as u16, 0.0, 0.0));
            }
            let b = bogen(&weg);
            spuren[von].weiter.push(i as u16);
            wege.push(Kreuzweg { von: von as u16, nach: nach as u16, art, rang: z(w, "rang")? as i32, kreuzt, gleis, weg, bogen: b });
        }
        let n = wege.len();
        if wege.iter().any(|w| w.kreuzt.iter().any(|k| k.0 as usize >= n)) {
            return Err(String::from("netz.jfs: kreuzt nennt einen Weg, den es nicht gibt"));
        }
        // the ways that turn off from the same lane, and for every pair the last place where two vehicles on them would touch
        let punkte: Vec<Vec<[f64; 2]>> = wege.iter().map(|w| (0..=(w.weg.laenge() / PAAR) as usize).map(|k| w.weg.bei(k as f64 * PAAR).0).collect()).collect();
        for i in 0..n {
            let von = wege[i].von;
            let andere: Vec<u16> = spuren[von as usize].weiter.iter().copied().filter(|&k| k as usize != i).collect();
            wege[i].kreuzt.extend(andere.into_iter().map(|k| (k, 0.0, 0.0)));
            let frei: Vec<(f64, f64)> = wege[i].kreuzt.iter().map(|&(k, _, _)| {
                let nah = |p: &[f64; 2], wege: &[[f64; 2]]| wege.iter().any(|q| (p[0] - q[0]) * (p[0] - q[0]) + (p[1] - q[1]) * (p[1] - q[1]) < BREIT * BREIT);
                let (hier, dort) = (&punkte[i], &punkte[k as usize]);
                (dort.iter().rposition(|p| nah(p, hier)).map_or(0.0, |l| (l + 1) as f64 * PAAR), hier.iter().position(|p| nah(p, dort)).map_or(0.0, |l| l as f64 * PAAR))
            }).collect();
            for (k, (f, ab)) in wege[i].kreuzt.iter_mut().zip(frei) {
                (k.1, k.2) = (f, ab);
            }
        }
        let gebaut = d.get("gebaut").and_then(|v| v.zahlen::<4>()).ok_or("netz.jfs: gebaut fehlt")?;
        let stadt = spuren.len();
        let mut n = Netz { knoten, spuren, wege, gebaut, stadt, ueber_land: None, gelaende: gelaende.clone() };
        n.land();
        Ok(n)
    }

    /// (wave 5, part 2) the country road from the net's edge to Erlenried and back, after everything the town's has
    fn land(&mut self) {
        let art = |n: &Netz, k: usize| n.knoten[k].art == KnotenArt::Rand;
        let (Some(aus), Some(ein)) = (self.spuren.iter().position(|s| s.strasse == LANDSTRASSE && art(self, s.nach)), self.spuren.iter().position(|s| s.strasse == LANDSTRASSE && art(self, s.von))) else { return };
        let rand = Knoten { ort: LAND[0], art: KnotenArt::Kreuzung };
        let k = self.knoten.len();
        self.knoten.extend([rand, Knoten { ort: LAND[3], art: KnotenArt::Ende }]);
        let mut zurueck = LAND;
        zurueck.reverse();
        let (quer, breite, tempo) = (self.spuren[aus].quer, self.spuren[aus].breite, self.spuren[aus].tempo);
        for (i, p) in [neben(&LAND, quer), neben(&zurueck, quer)].into_iter().enumerate() {
            let Some(weg) = Weg::neu(p) else { return };
            // (it begins and ends 3 m from the net's edge: the ways onto it and off it lead there; in the village the way back begins
            // where the turn on the square comes back to the road)
            let (von, l) = (if i == 0 { 3.0 } else { WENDE[0] + WENDE[1] }, weg.laenge() - if i == 0 { 0.0 } else { 3.0 });
            let mut q = alloc::vec![weg.bei(von).0];
            q.extend(weg.p.iter().zip(&weg.s).filter(|(_, s)| **s > von + 1.0 && **s < l - 1.0).map(|(p, _)| *p));
            q.push(weg.bei(l).0);
            let Some(weg) = Weg::neu(q) else { return };
            let b = bogen(&weg);
            self.spuren.push(Spur { strasse: String::from(LANDSTRASSE), von: k + i, nach: k + 1 - i, tempo, haupt: false, land: true, quer, breite, bahn: false, weg, weiter: Vec::new(), bogen: b });
        }
        let (hin, her) = (self.stadt, self.stadt + 1);
        let ende = |n: &Netz, s: usize| {
            let l = n.spuren[s].weg.laenge();
            n.spuren[s].weg.bei(l)
        };
        let anfang = |n: &Netz, s: usize| n.spuren[s].weg.bei(0.0);
        for (von, nach, art) in [(aus, hin, Richtung::Gerade), (hin, her, Richtung::Wende), (her, ein, Richtung::Gerade)] {
            let ((a, ra), (b, rb)) = (ende(self, von), anfang(self, nach));
            let p = if art == Richtung::Wende {
                // (round over the village's square, to the left three quarters of a circle, then right into the road again)
                let [gross, klein] = WENDE;
                const VIERTEL: f64 = core::f64::consts::FRAC_PI_2;
                // (a point of a circle: from its right side forward)
                let kreis = |m: [f64; 2], r: f64, w: f64| {
                    let (si, co) = physics::math::sincos(w * VIERTEL / 6.0);
                    [m[0] + r * (ra[0] * si - ra[1] * co), m[1] + r * (ra[1] * si + ra[0] * co)]
                };
                let m = [a[0] + ra[1] * gross, a[1] - ra[0] * gross];
                let k = [m[0] - ra[0] * (gross + klein), m[1] - ra[1] * (gross + klein)];
                (0..=18).map(|i| kreis(m, gross, i as f64)).chain((1..6).map(|i| kreis(k, klein, 6.0 - i as f64))).chain([b]).collect()
            } else {
                (0..=6).map(|k| k as f64 / 6.0).map(|t| {
                    let (u, l) = (1.0 - t, 0.4 * sqrt((b[0] - a[0]) * (b[0] - a[0]) + (b[1] - a[1]) * (b[1] - a[1])));
                    [0, 1].map(|j| u * u * u * a[j] + 3.0 * u * u * t * (a[j] + ra[j] * l) + 3.0 * u * t * t * (b[j] - rb[j] * l) + t * t * t * b[j])
                }).collect()
            };
            let Some(weg) = Weg::neu(p) else { return };
            let b = bogen(&weg);
            let w = self.wege.len() as u16;
            self.wege.push(Kreuzweg { von: von as u16, nach: nach as u16, art, rang: 1, kreuzt: Vec::new(), gleis: Vec::new(), weg, bogen: b });
            if von == aus {
                self.ueber_land = Some((aus as u16, w));
            } else {
                self.spuren[von].weiter.push(w);
            }
        }
    }

    /// the ways on from a lane, the one out into the country too
    pub fn weiter(&self, spur: u16) -> impl Iterator<Item = u16> + '_ {
        self.spuren[spur as usize].weiter.iter().copied().chain(self.ueber_land.filter(|l| l.0 == spur).map(|l| l.1))
    }

    /// the name of the road at a length of a lane (the country road's lanes run on through the village as its street)
    pub fn strasse(&self, spur: u16, s: f64) -> &str {
        let sp = &self.spuren[spur as usize];
        if spur as usize >= self.stadt && sp.weg.bei(s).0[0] > LAND[2][0] { DORFSTRASSE } else { &sp.strasse }
    }

    pub fn weg(&self, s: Stueck) -> &Weg {
        match s {
            Stueck::Spur(i) => &self.spuren[i as usize].weg,
            Stueck::Weg(i) => &self.wege[i as usize].weg,
        }
    }

    pub fn laenge(&self, s: Stueck) -> f64 {
        self.weg(s).laenge()
    }

    /// the root of the radius of the bend near a length of a piece
    pub fn bogen(&self, s: Stueck, l: f64) -> f64 {
        let b = match s {
            Stueck::Spur(i) => &self.spuren[i as usize].bogen,
            Stueck::Weg(i) => &self.wege[i as usize].bogen,
        };
        let k = ((l / BOGEN).max(0.0) as usize).min(b.len() - 1);
        b[k].min(b[(k + 1).min(b.len() - 1)])
    }

    /// is the piece there (a save of another town's net names pieces this one does not have)
    pub fn gibt(&self, s: Stueck) -> bool {
        match s {
            Stueck::Spur(i) => (i as usize) < self.spuren.len(),
            Stueck::Weg(i) => (i as usize) < self.wege.len(),
        }
    }

    /// does b follow a on a route
    pub fn folgt(&self, a: Stueck, b: Stueck) -> bool {
        match (a, b) {
            (Stueck::Spur(x), Stueck::Weg(y)) => self.wege[y as usize].von == x,
            (Stueck::Weg(x), Stueck::Spur(y)) => self.wege[x as usize].nach == y,
            _ => false,
        }
    }
}
