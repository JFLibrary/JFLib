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
use alloc::vec::Vec;

use physics::math::{atan2, sqrt};

use crate::daten::{Daten, Wert};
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
    pub fn eingebaut() -> Result<Netz, String> {
        Netz::lesen(NETZ_JFS)
    }

    pub fn lesen(src: &str) -> Result<Netz, String> {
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
        Ok(Netz { knoten, spuren, wege, gebaut })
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
