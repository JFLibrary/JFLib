//! Where people live: cities, the towns between them, villages round them all, hamlets; their names; what stands in them.

use crate::siedlung::{self, Auftrag};
use crate::typen::*;
use crate::form::Feld;
use crate::gelaende::{Hoehenstufe, Landschaft};
use crate::netz::Netz;
use crate::math::sqrt;
use crate::noise::{grad, smooth};
use crate::rng::Rng;
use crate::wasser::{uneben, Wasser};
use crate::{OST, X0, X1, Z0, Z1, vom_platz, Werk, Zone};
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum OrtArt {
    /// the barracks with their airfield (the game has its own map of them)
    Platz,
    Grossstadt,
    Stadt,
    Dorf,
    Weiler,
    /// one house or a few by themselves (Einzelart)
    Einzel,
}

/// what a single place is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Einzelart {
    Berghuette, Jagdhuette, Forsthaus, Schutzhuette, Aussichtsturm, Burgruine, Kapelle, Saegewerk, Steinbruch, Muehle, Hof, Umspannwerk, Windrad, Sendemast, Alm, Biwak,
}

impl Einzelart {
    pub fn radius(self) -> f32 {
        match self {
            Einzelart::Hof | Einzelart::Saegewerk | Einzelart::Steinbruch | Einzelart::Burgruine | Einzelart::Umspannwerk => 80.0,
            Einzelart::Berghuette | Einzelart::Forsthaus | Einzelart::Alm | Einzelart::Muehle => 55.0,
            _ => 32.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Ort {
    pub art: OrtArt,
    pub x: f32,
    pub z: f32,
    pub radius: f32,
    pub name: String,
    /// where roads come in, about its middle; which
    pub einfahrten: Vec<(f32, f32)>,
    pub zufahrten: Vec<Klasse>,
    /// the railway's lines through it or past it, about its middle
    pub gleise: Vec<Vec<(f32, f32)>>,
    pub bestand: Bestand,
    pub einzel: Option<Einzelart>,
    /// what kind of town or village it is to be (None: what suits its ground)
    pub typ: Option<Ortstyp>,
    /// its houses by squares of HAUSKORB m: where each square's begin, their numbers
    pub korb: (Vec<u32>, Vec<u32>),
}

const HAUSKORB: f32 = 50.0;

impl Ort {
    fn korb_n(&self) -> i32 {
        (2.4 * self.radius / HAUSKORB) as i32 + 1
    }

    fn korb_nr(&self, x: f32, z: f32) -> usize {
        let n = self.korb_n();
        let i = |v: f32| crate::noise::floor_i((v + 1.2 * self.radius) / HAUSKORB).clamp(0, n - 1);
        (i(z) * n + i(x)) as usize
    }

    /// the houses that may stand over a place of the region
    pub fn haeuser_bei(&self, x: f32, z: f32) -> &[u32] {
        if self.korb.0.is_empty() {
            return &[];
        }
        let k = self.korb_nr(x - self.x, z - self.z);
        &self.korb.1[self.korb.0[k] as usize..self.korb.0[k + 1] as usize]
    }

    fn korb_von(&self, bestand: &Bestand) -> (Vec<u32>, Vec<u32>) {
        let n = self.korb_n();
        let mut v: Vec<(u32, u32)> = Vec::new();
        for (nr, h) in bestand.haeuser.iter().enumerate() {
            let r = h.r;
            let (a, b) = (self.korb_nr(h.x - r, h.z - r) as i32, self.korb_nr(h.x + r, h.z + r) as i32);
            for z in a / n..=b / n {
                for x in a % n..=b % n {
                    v.push(((z * n + x) as u32, nr as u32));
                }
            }
        }
        v.sort_unstable();
        let mut ab = alloc::vec![0u32; (n * n) as usize + 1];
        for e in &v {
            ab[e.0 as usize + 1] += 1;
        }
        for i in 1..ab.len() {
            ab[i] += ab[i - 1];
        }
        (ab, v.into_iter().map(|e| e.1).collect())
    }

    /// with its houses' index made from what stands in it
    pub(crate) fn mit_korb(mut self) -> Ort {
        self.korb = self.korb_von(&self.bestand);
        self
    }

    pub fn kasten(&self) -> [f32; 4] {
        [self.x - self.radius, self.z - self.radius, self.x + self.radius, self.z + self.radius]
    }

    pub fn einzel(art: Einzelart, p: P, radius: f32) -> Ort {
        Ort { art: OrtArt::Einzel, x: p.0, z: p.1, radius, name: String::new(), einfahrten: Vec::new(), zufahrten: Vec::new(), gleise: Vec::new(), bestand: Bestand::default(), einzel: Some(art), typ: None, korb: Default::default() }
    }

    /// so far from its middle something stands: as planned, or before it is planned as far as it may be
    pub fn gebaut(&self) -> f32 {
        if !self.bestand.umriss.is_empty() {
            return self.bestand.umriss.iter().map(|p| sqrt(p.0 * p.0 + p.1 * p.1)).fold(0.0, f32::max);
        }
        match self.art {
            OrtArt::Platz => 1700.0,
            OrtArt::Grossstadt | OrtArt::Stadt => 0.88 * self.radius,
            OrtArt::Einzel => 0.7 * self.radius,
            _ => 0.8 * self.radius,
        }
    }

    /// does a place of the region lie on its built up ground (inside Bestand::umriss)
    pub fn bebaut(&self, x: f32, z: f32) -> bool {
        siedlung::geo::drin(&self.bestand.umriss, (x - self.x, z - self.z))
    }

    /// where the region's roads end at it
    pub fn rand(&self) -> f32 {
        match self.art {
            OrtArt::Grossstadt => 0.97 * self.radius,
            OrtArt::Platz => 1800.0,
            _ => 0.97 * self.radius,
        }
    }
}

const VORN: [&str; 60] = [
    "Alt", "Neu", "Ober", "Nieder", "Groß", "Klein", "Hohen", "Langen", "Stein", "Eichen", "Buchen", "Birken", "Erlen", "Wolfs", "Hirsch", "Reh", "Mühl", "Kirch", "Herren", "Garl",
    "Bischofs", "Winter", "Sommer", "Rauten", "Schwarzen", "Weißen", "Roten", "Grünen", "Linden", "Ahls", "Barn", "Dorn", "Elms", "Fahlen", "Garten", "Harmen", "Isern", "Jessen", "Ketten", "Lauen",
    "Marl", "Nord", "Oster", "Süder", "Wester", "Rade", "Salz", "Tannen", "Ulmen", "Volken", "Wenden", "Zell", "Brunn", "Heide", "Moor", "Sand", "Distel", "Krähen", "Falken", "Otter",
];
const HINTEN: [&str; 34] = [
    "dorf", "hausen", "heim", "stedt", "feld", "berg", "bach", "born", "hagen", "holz", "kirchen", "leben", "lingen", "rode", "see", "tal", "wald", "weiler", "wiesen", "brück", "furt", "au", "büttel", "horst", "kamp",
    "loh", "mar", "sen", "bostel", "beck", "grund", "winkel", "riede", "husen",
];
const STADT: [&str; 8] = ["burg", "stadt", "furt", "brück", "haven", "münde", "berg", "heim"];

fn name(rng: &mut Rng, art: OrtArt, da: &mut Vec<String>) -> String {
    for _ in 0..60 {
        let v = VORN[(rng.next_u64() % VORN.len() as u64) as usize];
        let h = if matches!(art, OrtArt::Grossstadt | OrtArt::Stadt) { STADT[(rng.next_u64() % STADT.len() as u64) as usize] } else { HINTEN[(rng.next_u64() % HINTEN.len() as u64) as usize] };
        let mut s = String::from(v);
        if s.to_lowercase().ends_with(h.as_bytes()[0] as char) && s.len() > 4 {
            continue;
        }
        s.push_str(h);
        if !da.contains(&s) {
            da.push(s.clone());
            return s;
        }
    }
    String::from("Neudorf")
}

pub fn waehlen(f: &Feld, w: &Wasser, l: &Landschaft, rng: &mut Rng, salz: u32) -> Vec<Ort> {
    let mut orte: Vec<Ort> = Vec::new();
    let mut namen = Vec::new();
    let mut hin = |orte: &mut Vec<Ort>, art, x: f32, z: f32, radius, rng: &mut Rng| {
        let name = match art { OrtArt::Platz if x < 1.0 => String::from("Munster West"), OrtArt::Platz => String::from("Munster Ost"), _ => name(rng, art, &mut namen) };
        orte.push(Ort { art, x, z, radius, name, einfahrten: Vec::new(), zufahrten: Vec::new(), gleise: Vec::new(), bestand: Bestand::default(), einzel: None, typ: None, korb: Default::default() });
    };
    hin(&mut orte, OrtArt::Platz, 0.0, 0.0, 2200.0, rng);
    hin(&mut orte, OrtArt::Platz, OST, 0.0, 2200.0, rng);
    let weg = |orte: &[Ort], x: f32, z: f32| orte.iter().map(|o| (sqrt((o.x - x) * (o.x - x) + (o.z - z) * (o.z - z)), o.radius, o.art)).fold((f32::MAX, 0.0, OrtArt::Weiler), |a, b| if b.0 - b.1 < a.0 - a.1 { b } else { a });
    // ---- the cities: where it is even, on a river, best where two meet; how many and how large, the seed says
    let zahl = 3 + (rng.next_u64() % 5) as usize;
    let gross = rng.range_f32(0.85, 1.2);
    let mut kandidaten: Vec<(f32, f32, f32)> = Vec::new();
    for _ in 0..2600 {
        let (x, z) = (rng.range_f32(X0 + 4000.0, X1 - 4000.0), rng.range_f32(Z0 + 4000.0, Z1 - 4000.0));
        if vom_platz(x, z) < 12_500.0 || l.insel(x, z) || l.boden(x, z).stufe >= Hoehenstufe::Bergland || w.nass(x, z, 60.0) || w.see(x, z).is_some_and(|s| s.0 < 900.0) {
            continue;
        }
        let u = uneben(f, x, z, 1900.0);
        // (the river goes through it, its old centre stands on one bank; a second water near by)
        let (mut breit, mut nah) = (0.0f32, f32::MAX);
        let mut weitere = 0.0f32;
        for q in 0..12 {
            let (s, c) = crate::noise::sin_cos(q as f32 * core::f32::consts::TAU / 12.0);
            for r in [350.0f32, 800.0, 1500.0] {
                if let Some([d, _, h]) = w.fluss(x + c * r, z + s * r).filter(|q| q[0] < 60.0) {
                    if h > breit {
                        (breit, nah) = (h, r + d);
                    }
                    if r > 800.0 && h > 4.0 {
                        weitere += 0.12;
                    }
                }
            }
        }
        let am = (0.9 + 0.028 * breit.min(70.0)) * if breit > 3.0 { 1.0 - smooth(900.0, 2200.0, nah) } else { 0.0 };
        let wert = 2.1 * am + weitere.min(0.8) - 24.0 * u[0] - 2.2 * u[1] + 0.9 * rng.next_f32();
        kandidaten.push((wert, x, z));
    }
    kandidaten.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut stand = 0;
    while stand < zahl && !kandidaten.is_empty() {
        // (they spread over the land: not all of them on the one great river)
        let staedte: Vec<P> = orte.iter().filter(|o| o.art == OrtArt::Grossstadt).map(|o| (o.x, o.z)).collect();
        let wert = |k: &(f32, f32, f32)| k.0 - staedte.iter().map(|s| 1.5 * (1.0 - smooth(4000.0, 21_000.0, (s.0 - k.1).abs())) + 0.5 * (1.0 - smooth(5000.0, 20_000.0, (s.1 - k.2).abs()))).sum::<f32>();
        let best = (0..kandidaten.len()).max_by(|&a, &b| wert(&kandidaten[a]).total_cmp(&wert(&kandidaten[b]))).unwrap_or(0);
        let (_, x, z) = kandidaten.swap_remove(best);
        let r = gross * match stand { 0 => rng.range_f32(2500.0, 3100.0), 1 | 2 => rng.range_f32(1900.0, 2500.0), _ => rng.range_f32(1450.0, 1950.0) };
        if x - r < X0 + 700.0 || x + r > X1 - 700.0 || z - r < Z0 + 700.0 || z + r > Z1 - 700.0 {
            continue;
        }
        let (d, rad, _) = weg(&orte, x, z);
        if d < rad + r + if stand < 3 { 11_000.0 } else { 7_500.0 } {
            continue;
        }
        hin(&mut orte, OrtArt::Grossstadt, x, z, r, rng);
        stand += 1;
    }
    // ---- the towns: at a river, where a valley opens, else where it is even
    let soll = 16 + (rng.next_u64() % 22) as usize;
    let mut kandidaten: Vec<(f32, f32, f32)> = Vec::new();
    for _ in 0..3600 {
        let (x, z) = (rng.range_f32(X0 + 2500.0, X1 - 2500.0), rng.range_f32(Z0 + 2500.0, Z1 - 2500.0));
        let u = uneben(f, x, z, 420.0);
        if w.nass(x, z, 90.0) || u[0] > 0.06 || vom_platz(x, z) < 5200.0 || l.insel(x, z) || l.boden(x, z).stufe >= Hoehenstufe::Gebirge {
            continue;
        }
        let fluss = w.fluss(x, z).map_or(0.0, |q| if q[0] < 420.0 { 0.35 + 0.03 * q[2].min(20.0) } else { 0.0 });
        let tal = f.neigung(x, z, 1500.0);
        kandidaten.push((fluss - 9.0 * u[0] + 3.0 * tal.min(0.1) + 0.8 * rng.next_f32(), x, z));
    }
    kandidaten.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut stand = 0;
    for &(_, x, z) in &kandidaten {
        if stand >= soll {
            break;
        }
        let (d, rad, a) = weg(&orte, x, z);
        let platz = if a == OrtArt::Grossstadt { rad + 3400.0 } else if a == OrtArt::Platz { 5200.0 } else { 7600.0 };
        if d < platz {
            continue;
        }
        hin(&mut orte, OrtArt::Stadt, x, z, rng.range_f32(480.0, 860.0), rng);
        stand += 1;
    }
    // ---- the villages: near together round the cities and on rich soil, thin on sand and in the mountains, there in the valleys; the
    // hamlets between them
    let dicht = rng.range_f32(0.82, 1.3);
    for (art, versuche, hoechstens) in [(OrtArt::Dorf, 26_000, 720), (OrtArt::Weiler, 16_000, 460)] {
        let mut zahl = 0;
        for _ in 0..versuche {
            if zahl >= hoechstens {
                break;
            }
            let (x, z) = (rng.range_f32(X0 + 900.0, X1 - 900.0), rng.range_f32(Z0 + 900.0, Z1 - 900.0));
            let stadt = orte.iter().filter(|o| o.art == OrtArt::Grossstadt).map(|o| sqrt((o.x - x) * (o.x - x) + (o.z - z) * (o.z - z)) - o.radius).fold(f32::MAX, f32::min);
            let boden = l.boden(x, z);
            let gut = boden.guete;
            let eng = dicht * (1650.0 + 600.0 * smooth(3000.0, 14_000.0, stadt) + 1100.0 * (0.62 - gut).max(0.0) - 300.0 * (gut - 0.62).max(0.0) + 420.0 * grad(x / 9000.0, z / 9000.0, salz ^ 0x91));
            let dorf = art == OrtArt::Dorf;
            let nah = |o: &Ort| {
                let d = sqrt((o.x - x) * (o.x - x) + (o.z - z) * (o.z - z));
                d < match (o.art, dorf) {
                    (OrtArt::Platz, _) => 3900.0,
                    (OrtArt::Grossstadt, true) => o.radius + 900.0,
                    (OrtArt::Grossstadt, false) => o.radius + 700.0,
                    (OrtArt::Stadt, true) => o.radius + 0.72 * eng,
                    (_, true) => eng,
                    (OrtArt::Stadt, false) => o.radius + 700.0,
                    (_, false) => 1050.0,
                }
            };
            // (nobody lives in a bog, above the last trees; few in the high mountains, on dunes)
            if boden.moor > 0.5 || boden.stufe >= Hoehenstufe::Almen || rng.next_f32() < 0.75 * boden.heide.max(if boden.stufe == Hoehenstufe::Gebirge { 0.8 } else { 0.0 }) {
                continue;
            }
            if orte.iter().any(nah) || w.nass(x, z, if dorf { 70.0 } else { 45.0 }) {
                continue;
            }
            let u = uneben(f, x, z, if dorf { 260.0 } else { 130.0 });
            if u[0] > if dorf { 0.085 } else { 0.12 } || u[1] > 0.24 {
                continue;
            }
            // (in high country nobody builds on the ridges)
            let h = f.spline(x, z);
            if h > 120.0 {
                let mut um = 0.0;
                for q in 0..8 {
                    let (s, c) = crate::noise::sin_cos(q as f32 * core::f32::consts::FRAC_PI_4);
                    um += f.spline(x + 700.0 * c, z + 700.0 * s) / 8.0;
                }
                if h > um + 6.0 && rng.next_f32() < 0.85 {
                    continue;
                }
            }
            hin(&mut orte, art, x, z, if dorf { rng.range_f32(230.0, 380.0) } else { rng.range_f32(120.0, 165.0) }, rng);
            zahl += 1;
        }
    }
    debug_assert!(orte.iter().all(|o| o.art == OrtArt::Platz || vom_platz(o.x, o.z) > 3000.0));
    orte
}

impl Einzelart {
    fn typ(self) -> Ortstyp {
        match self {
            Einzelart::Berghuette => Ortstyp::Berghuette,
            Einzelart::Jagdhuette => Ortstyp::Jagdhuette,
            Einzelart::Forsthaus => Ortstyp::Forsthaus,
            Einzelart::Schutzhuette => Ortstyp::Schutzhuette,
            Einzelart::Aussichtsturm => Ortstyp::Aussichtsturm,
            Einzelart::Burgruine => Ortstyp::Burgruine,
            Einzelart::Kapelle => Ortstyp::Kapelle,
            Einzelart::Saegewerk => Ortstyp::Saegewerk,
            Einzelart::Steinbruch => Ortstyp::Steinbruch,
            Einzelart::Muehle => Ortstyp::Muehle,
            Einzelart::Hof => Ortstyp::Einzelhof,
            Einzelart::Umspannwerk => Ortstyp::Umspannwerk,
            Einzelart::Windrad => Ortstyp::Windrad,
            Einzelart::Sendemast => Ortstyp::Sendemast,
            Einzelart::Alm => Ortstyp::Alm,
            Einzelart::Biwak => Ortstyp::Biwakplatz,
        }
    }
}

/// the part of the country a place lies in: its places build alike (some 25 km across, their borders bent)
fn gegend(x: f32, z: f32, salz: u32) -> u32 {
    let (a, b) = (x + 9000.0 * grad(x / 16_000.0, z / 16_000.0, salz ^ 0xB1), z + 9000.0 * grad(x / 16_000.0, z / 16_000.0, salz ^ 0xB2));
    crate::noise::hash2(crate::noise::floor_i(a / 26_000.0), crate::noise::floor_i(b / 22_000.0), salz ^ 0xB3)
}

/// what stands in every place: each is planned by itself, on as many hands as there are
pub fn planen(orte: &mut [Ort], f: &Feld, w: &Wasser, netz: &Netz, seed: u64, zone: Zone, werk: &Werk) {
    let salz = crate::noise::hash2(seed as i32, (seed >> 32) as i32, 0x0127);
    let alle: &[Ort] = orte;
    let fertig = werk.alle(alle.len(), &|nr| {
        let o = &alle[nr];
        if o.art == OrtArt::Platz {
            return (Bestand::default(), (Vec::new(), Vec::new()));
        }
        let (ox, oz) = (o.x, o.z);
        let hoehe = |x: f32, z: f32| f.spline(ox + x, oz + z);
        let frei = |x: f32, z: f32| !w.nass(ox + x, oz + z, 7.0) && f.neigung(ox + x, oz + z, 20.0) < 0.2;
        // (the water's index knows no more than what lies near by)
        let wasser = |x: f32, z: f32| w.fluss(ox + x, oz + z).map_or(60.0, |q| q[0]).min(w.see(ox + x, oz + z).map_or(60.0, |q| q.0)).min(60.0);
        let wege = |x: f32, z: f32| netz.nah(ox + x, oz + z, 0.0);
        let ein: Vec<(P, Klasse)> = o.einfahrten.iter().enumerate().map(|(i, p)| (*p, o.zufahrten.get(i).copied().unwrap_or(if i < 2 { Klasse::Haupt } else { Klasse::Neben }))).collect();
        let a = Auftrag {
            seed: seed ^ (nr as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15),
            art: o.art,
            typ: o.einzel.map(|e| e.typ()).or(o.typ),
            radius: o.radius,
            einfahrten: &ein,
            bahn: &o.gleise,
            hoehe: &hoehe,
            frei: &frei,
            wasser: &wasser,
            wege: &wege,
            zone,
            einwohner: 0,
            gegend: gegend(ox, oz, salz),
        };
        let b = siedlung::planen(&a);
        let korb = o.korb_von(&b);
        (b, korb)
    });
    for (o, (b, korb)) in orte.iter_mut().zip(fertig) {
        o.bestand = b;
        o.korb = korb;
    }
}
