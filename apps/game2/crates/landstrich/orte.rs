//! Where people live: cities, the towns between them, villages round them all, hamlets; their names; what stands in them.

use crate::siedlung::{self, Auftrag};
use crate::typen::*;
use crate::form::Feld;
use crate::gelaende::{Hoehenstufe, Landschaft};
use crate::netz::{Netz, Planer};
use crate::math::sqrt;
use crate::noise::{grad, smooth};
use crate::rng::Rng;
use crate::wasser::{uneben, Wasser};
use crate::{OST, Z0, Z1, vom_platz, Werk, Zone};
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum OrtArt {
    /// the barracks with their airfield (the game has its own map of them)
    Platz,
    /// a side's lesser base, north or south of its main barracks: halls, quarters, a short runway, places for helicopters, a loading ramp
    Stuetzpunkt,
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

/// so many times farther than a town is wide its longest arms may reach
pub const AUSLAUF: f32 = 1.16;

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

/// a base's ground in its own frame (Ort::lager_ort: u towards the front, n beside it): its fence [u0, n0, u1, n1]
pub const LAGER: [f32; 4] = [-425.0, -625.0, 345.0, 625.0];
/// its gate (u, n); the railway comes in from the front and ends before the fence: from there to there
pub const LAGER_TOR: P = (345.0, 170.0);
pub const LAGER_BAHN: [P; 2] = [(745.0, -345.0), (415.0, -305.0)];
const LAGER_R: f32 = 860.0;

impl Ort {
    /// (a base) the way its u runs: towards the front, turned a little, no two alike; its n: north or south
    pub fn lager_hin(&self) -> (P, P) {
        let h = crate::noise::hash2(self.x as i32, self.z as i32, 0x57A);
        let w = 0.5 * (crate::noise::unit(h, 1) - 0.5);
        let (s, c) = crate::noise::sin_cos(w);
        let innen = if self.x < crate::MITTE { 1.0 } else { -1.0 };
        let u = (c * innen, s * innen);
        let v = if h & 1 == 0 { 1.0 } else { -1.0 };
        (u, (-u.1 * v, u.0 * v))
    }

    /// (a base) a place of its own frame on the region's ground
    pub fn lager_ort(&self, p: P) -> P {
        let (u, n) = self.lager_hin();
        (self.x + u.0 * p.0 + n.0 * p.1, self.z + u.1 * p.0 + n.1 * p.1)
    }

    /// (a base) a place of the region in its own frame
    pub fn lager_innen(&self, x: f32, z: f32) -> P {
        let (u, n) = self.lager_hin();
        let (dx, dz) = (x - self.x, z - self.z);
        (dx * u.0 + dz * u.1, dx * n.0 + dz * n.1)
    }

    /// (a base) does a place of the region lie inside its fence, or nearer to it than `rand`
    pub fn im_lager(&self, x: f32, z: f32, rand: f32) -> bool {
        self.art == OrtArt::Stuetzpunkt && {
            let (u, n) = self.lager_innen(x, z);
            u > LAGER[0] - rand && u < LAGER[2] + rand && n > LAGER[1] - rand && n < LAGER[3] + rand
        }
    }

    /// where a road to it leads: to a base's gate, else to its middle
    pub fn ziel(&self) -> P {
        if self.art == OrtArt::Stuetzpunkt { self.lager_ort((LAGER_TOR.0 + 230.0, LAGER_TOR.1 + 20.0)) } else { (self.x, self.z) }
    }

    /// (a base) the two ends of the stretch of railway beside it
    pub fn lager_bahn(&self) -> [P; 2] {
        LAGER_BAHN.map(|p| self.lager_ort(p))
    }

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

    /// some of its houses are gone: the index anew
    pub(crate) fn neu_verzeichnen(&mut self) {
        self.korb = self.korb_von(&self.bestand);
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

    /// so wide it is thought: a town stays back from this here and reaches beyond it there (Plan::rand), all of it within its radius
    pub fn gedacht(&self) -> f32 {
        if matches!(self.art, OrtArt::Grossstadt | OrtArt::Stadt) { self.radius / AUSLAUF } else { self.radius }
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

/// the great city on the line between the two sides (its number): nobody's at the beginning
pub fn mitte(orte: &[Ort]) -> Option<usize> {
    let da = |o: &Ort| o.art == OrtArt::Grossstadt && (o.x - crate::MITTE).abs() < 5000.0 && o.z.abs() < 6500.0;
    orte.iter().enumerate().filter(|(_, o)| da(o)).max_by(|a, b| a.1.radius.total_cmp(&b.1.radius)).map(|o| o.0)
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

/// what the syllables could give too: towns and villages there are, and places of the camps and battles of two wars, which no game names its villages after
const ECHT: [&str; 237] = [
    "Ahlsdorf", "Ahlshausen", "Altdorf", "Altheim", "Barnstedt", "Birkenau", "Birkenfeld", "Bischofsberg", "Bischofsburg", "Bischofsheim", "Bischofswiesen",
    "Brunntal", "Buchenau", "Buchenbach", "Buchenberg", "Buchenwald", "Distelhausen", "Dornbach", "Dornberg", "Dornburg", "Dorndorf", "Dornhausen",
    "Dornheim", "Dornstadt", "Eichenau", "Eichenberg", "Eichendorf", "Elmshausen", "Elmstal", "Erlenbach", "Erlensee", "Falkenau", "Falkenberg", "Falkenburg",
    "Falkendorf", "Falkenhagen", "Falkenhorst", "Falkensee", "Garlstedt", "Gartenberg", "Gartenfeld", "Gartenstadt", "Grünenbach", "Grünenberg", "Grünenwald",
    "Harmenhausen", "Heidesee", "Herrenberg", "Herrenburg", "Herrenhausen", "Hirschau", "Hirschbach", "Hirschberg", "Hirschfeld", "Hohenau", "Hohenberg",
    "Hohenburg", "Hohenfurt", "Hohenhausen", "Hohenheim", "Hohenkirchen", "Hohenstadt", "Isernhagen", "Kettenbach", "Kettenburg", "Kettenheim", "Kettenkamp",
    "Kirchbach", "Kirchberg", "Kirchdorf", "Kirchrode", "Kirchweiler", "Krähenberg", "Krähenwinkel", "Langenau", "Langenbach", "Langenberg", "Langenburg",
    "Langendorf", "Langenfeld", "Langenhagen", "Langenhorst", "Langental", "Lauenau", "Lauenberg", "Lauenbrück", "Lauenburg", "Lauenhagen", "Lauenstedt",
    "Lindenau", "Lindenberg", "Lindenfeld", "Lindental", "Moorburg", "Moordorf", "Mühlau", "Mühlbach", "Mühlbeck", "Mühlberg", "Mühlburg", "Mühldorf",
    "Mühlhausen", "Mühlheim", "Mühltal", "Neuberg", "Neuburg", "Neudorf", "Neuhagen", "Neuhausen", "Neuheim", "Neukirchen", "Neulingen", "Neurode",
    "Neustadt", "Neuweiler", "Niederau", "Niederberg", "Niederhagen", "Niederkirchen", "Niederwald", "Nordburg", "Norddorf", "Nordhausen", "Nordheim",
    "Nordholz", "Nordkirchen", "Nordsee", "Nordstadt", "Nordstedt", "Oberau", "Oberberg", "Oberburg", "Oberhausen", "Oberkirchen", "Obersee", "Oberstadt",
    "Oberwald", "Osterberg", "Osterburg", "Osterfeld", "Osterhausen", "Osterholz", "Ostersee", "Osterwald", "Otterbach", "Otterberg", "Otterstadt",
    "Radeberg", "Radeburg", "Radefeld", "Rautenberg", "Rehau", "Rehbach", "Rehberg", "Rehborn", "Rehburg", "Rehfeld", "Rehlingen", "Rotenberg", "Rotenburg",
    "Rotensee", "Salzbach", "Salzberg", "Salzburg", "Salzhausen", "Sandau", "Sandberg", "Sandbostel", "Sandhausen", "Sandhorst", "Sandstedt", "Schwarzenau",
    "Schwarzenbach", "Schwarzenbeck", "Schwarzenberg", "Schwarzenborn", "Schwarzenburg", "Schwarzenfeld", "Schwarzenholz", "Schwarzensee", "Sommerau",
    "Sommerberg", "Sommerfeld", "Sommerhausen", "Steinau", "Steinbach", "Steinbeck", "Steinberg", "Steinbrück", "Steinburg", "Steinfeld", "Steinfurt",
    "Steinhagen", "Steinhausen", "Steinheim", "Steinhorst", "Steinkirchen", "Steinstadt", "Steinweiler", "Steinwiesen", "Süderau", "Süderburg", "Süderholz",
    "Tannenberg", "Tannenburg", "Volkenrode", "Weißenbach", "Weißenberg", "Weißenborn", "Weißenburg", "Weißenheim", "Weißensee", "Weißenstadt", "Wendenburg",
    "Westerau", "Westerberg", "Westerburg", "Westerhausen", "Westerheim", "Westerholz", "Westerloh", "Westerstedt", "Westerwald", "Winterbach", "Winterberg",
    "Winterburg", "Winterfeld", "Winterhausen", "Winterlingen", "Wolfsbach", "Wolfsberg", "Wolfsburg", "Wolfsfeld", "Wolfshagen", "Wolfsheim", "Zellberg",
    "Zellhausen",
];

/// is a place called like a real one
pub fn echt(name: &str) -> bool {
    ECHT.contains(&name.trim_start_matches("Lager "))
}

/// the names thrown so far, and those given (most of them the same)
#[derive(Default)]
struct Vergeben {
    wuerfe: Vec<String>,
    da: Vec<String>,
}

fn name(rng: &mut Rng, art: OrtArt, namen: &mut Vergeben) -> String {
    let enden: &[&str] = if matches!(art, OrtArt::Grossstadt | OrtArt::Stadt) { &STADT } else { &HINTEN };
    let doppelt = |v: &str, h: &str| v.to_lowercase().ends_with(h.as_bytes()[0] as char) && v.len() > 4;
    for _ in 0..60 {
        let v = VORN[(rng.next_u64() % VORN.len() as u64) as usize];
        let i = (rng.next_u64() % enden.len() as u64) as usize;
        if doppelt(v, enden[i]) {
            continue;
        }
        let s = [v, enden[i]].concat();
        if namen.wuerfe.contains(&s) {
            continue;
        }
        namen.wuerfe.push(s.clone());
        // (a real one, one that was given already: the next ending that is neither.  Not a new throw, the land stays the same whatever its places are called)
        let gut = |s: &String| !ECHT.contains(&s.as_str()) && !namen.da.contains(s);
        let s = if gut(&s) { Some(s) } else { (1..enden.len()).map(|k| enden[(i + k) % enden.len()]).filter(|h| !doppelt(v, h)).map(|h| [v, h].concat()).find(gut) };
        if let Some(s) = s {
            namen.da.push(s.clone());
            return s;
        }
    }
    String::from("Neufurt")
}

/// how far it is from each main barracks (m): along the cheapest road, the cheapest railway one could build over the bare land.  What is built in the end runs
/// from place to place and is a little longer, on both sides
struct Wegweite<'a> {
    p: &'a Planer<'a>,
    v: [Vec<f32>; 2],
}

impl<'a> Wegweite<'a> {
    /// from a side's main barracks (0 west, 1 east) to a place (400 km: no way there)
    fn von(&self, seite: usize, p: P) -> f32 {
        // (a node in a lake, on a steep slope: one of those round it)
        [(0.0, 0.0), (240.0, 0.0), (-240.0, 0.0), (0.0, 240.0), (0.0, -240.0)].iter().map(|d| self.v[seite][self.p.g.i((p.0 + d.0, p.1 + d.1))]).fold(400_000.0, f32::min)
    }

    /// can a place be reached without going three times round the mountains
    fn gut(&self, p: P) -> bool {
        let seite = usize::from(p.0 > crate::MITTE);
        self.von(seite, p) < 1.55 * abstand((seite as f32 * OST, 0.0), p) + 9000.0
    }
}

/// a place where a city or a town could lie: how good it is, where
type Kandidat = (f32, P);

/// a choice of cities and towns: what it is worth, each one's kind, place, radius
struct Wahl {
    wert: f32,
    orte: Vec<(OrtArt, P, f32)>,
}

fn abstand(a: P, b: P) -> f32 {
    sqrt((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1))
}

/// how deep in a side's land its towns lie (km): as many of them in each of these on both sides
const TIEFEN: [[f32; 2]; 5] = [[7.0, 14.5], [13.5, 21.5], [20.5, 28.5], [27.5, 35.5], [33.5, 40.5]];

/// one way to place them.  `g`, `s`: how many cities, towns each side has; `mitte`, `gross`, `klein`: where they could lie (gross, klein: west, east)
#[allow(clippy::too_many_arguments)]
fn versuch(rng: &mut Rng, g: usize, je: &[usize; 5], mitte: &[Kandidat], gross: &[Vec<Kandidat>; 2], klein: &[Vec<Kandidat>; 2], lager: &[P], weite: &Wegweite, schiene: &Wegweite) -> Wahl {
    let mut orte: Vec<(OrtArt, P, f32)> = Vec::new();
    let mut wert = 0.0f32;
    let r0 = rng.range_f32(2750.0, 3250.0);
    let m = mitte[(rng.next_u64() % mitte.len().min(14) as u64) as usize];
    orte.push((OrtArt::Grossstadt, m.1, r0));
    wert += 1.2 * m.0;
    // ---- as much city on both sides, not the same cities
    let mut radien: [Vec<f32>; 2] = Default::default();
    for v in &mut radien {
        *v = (0..g).map(|i| match i { 0 => rng.range_f32(2050.0, 2650.0), 1 => rng.range_f32(1700.0, 2300.0), _ => rng.range_f32(1450.0, 1850.0) }).collect();
    }
    let summe = |v: &[f32]| v.iter().map(|r| r * r).sum::<f32>();
    let k = sqrt(summe(&radien[0]) / summe(&radien[1]).max(1.0));
    for r in &mut radien[1] {
        *r = (*r * k).clamp(1400.0, 2700.0);
    }
    wert -= 25.0 * (summe(&radien[0]) / summe(&radien[1]).max(1.0) - 1.0).abs();
    // (how deep each of them lies: as on the other side, some kilometres more or less)
    let tiefen: Vec<f32> = match g { 2 => alloc::vec![rng.range_f32(14_000.0, 21_000.0), rng.range_f32(25_000.0, 32_000.0)], _ => alloc::vec![rng.range_f32(13_500.0, 18_000.0), rng.range_f32(20_000.0, 26_000.0), rng.range_f32(27_000.0, 33_000.0)] };
    let mut weiten: [Vec<f32>; 2] = Default::default();
    let mut gleise: [Vec<f32>; 2] = Default::default();
    for (seite, kand) in gross.iter().enumerate() {
        // (the largest is not always the nearest)
        let ab = (rng.next_u64() % g as u64) as usize;
        for i in 0..g {
            let (r, t) = (radien[seite][(i + ab) % g], tiefen[i]);
            let mut best: Option<(f32, Kandidat)> = None;
            for _ in 0..90 {
                let k = kand[(rng.next_u64() % kand.len() as u64) as usize];
                if crate::tiefe(k.1.0) < crate::ROT[0] + r + 600.0 || k.1.1.abs() + r > 26_800.0 || orte.iter().any(|o| abstand(o.1, k.1) < o.2 + r + if o.0 == OrtArt::Grossstadt { 8200.0 } else { 0.0 }) || lager.iter().any(|&l| abstand(l, k.1) < r + 3200.0) {
                    continue;
                }
                // (one of them in the north, the next in the south)
                let hoehe = orte.iter().skip(1).filter(|o| (o.1.0 < crate::MITTE) == (k.1.0 < crate::MITTE)).map(|o| (12_000.0 - (o.1.1 - k.1.1).abs()).max(0.0) / 12_000.0).sum::<f32>();
                let v = k.0 - (crate::tiefe(k.1.0) - t).abs() / 3500.0 - 1.1 * hoehe + 0.7 * rng.next_f32();
                if best.is_none_or(|b| v > b.0) {
                    best = Some((v, k));
                }
            }
            let Some((v, k)) = best else { wert -= 40.0; continue };
            wert += v;
            weiten[seite].push(weite.von(seite, k.1));
            gleise[seite].push(schiene.von(seite, k.1));
            orte.push((OrtArt::Grossstadt, k.1, r));
        }
    }
    // ---- the towns, so many in each strip
    let mut kleine: [Vec<f32>; 2] = Default::default();
    let zahl: usize = je.iter().sum();
    let mut maasse: Vec<f32> = (0..zahl).map(|i| 480.0 + 400.0 * (i as f32 + rng.next_f32()) / zahl as f32).collect();
    for (seite, kand) in klein.iter().enumerate() {
        for i in (1..zahl).rev() {
            maasse.swap(i, (rng.next_u64() % (i as u64 + 1)) as usize);
        }
        let mut nr = 0;
        for (t, &n) in TIEFEN.iter().zip(je) {
            for _ in 0..n {
                let r = maasse[nr];
                nr += 1;
                let mut best: Option<(f32, Kandidat)> = None;
                for v in 0..150 {
                    let k = kand[(rng.next_u64() % kand.len() as u64) as usize];
                    let d = 0.001 * crate::tiefe(k.1.0);
                    // (at last anywhere in its land)
                    let mehr = if v < 110 { 0.0 } else { 4.0 };
                    if d < (t[0] - mehr).max(6.6) || d > t[1] + mehr || lager.iter().any(|&l| abstand(l, k.1) < r + 2600.0) {
                        continue;
                    }
                    let nah = orte.iter().map(|o| abstand(o.1, k.1) - o.2 - r - if o.0 == OrtArt::Grossstadt { 2900.0 } else { 4700.0 }).fold(f32::MAX, f32::min);
                    if nah < 0.0 {
                        continue;
                    }
                    // (spread over the land)
                    let v = k.0 + 0.9 * (nah / 5000.0).min(1.0) + 0.5 * rng.next_f32();
                    if best.is_none_or(|b| v > b.0) {
                        best = Some((v, k));
                    }
                }
                let Some((v, k)) = best else { wert -= 15.0; continue };
                wert += 0.35 * v;
                kleine[seite].push(weite.von(seite, k.1));
                gleise[seite].push(schiene.von(seite, k.1));
                orte.push((OrtArt::Stadt, k.1, r));
            }
        }
    }
    // ---- as far to the first towns, to the cities, on the one side as on the other
    for v in kleine.iter_mut().chain(&mut weiten).chain(&mut gleise) {
        v.sort_unstable_by(f32::total_cmp);
    }
    let ungleich = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| 2.0 * (a - b).abs() / (a + b).max(1.0)).sum::<f32>();
    let ganz = |v: &[f32], n: usize| v.iter().take(n).sum::<f32>();
    let mittel = |a: f32, b: f32| 2.0 * (a - b).abs() / (a + b).max(1.0);
    // (the first three of them, cities or towns: what a side takes first)
    let mut erste: [Vec<f32>; 2] = core::array::from_fn(|s| kleine[s].iter().chain(&weiten[s]).copied().collect());
    erste.iter_mut().for_each(|v| v.sort_unstable_by(f32::total_cmp));
    let ab = |a: f32, b: f32, frei: f32| (mittel(a, b) - frei).max(0.0);
    let drei = |s: usize| &erste[s][..erste[s].len().min(3)];
    wert -= 6.0 * ungleich(drei(0), drei(1)) + 60.0 * ab(ganz(&erste[0], 3), ganz(&erste[1], 3), 0.01) + 12.0 * mittel(ganz(&kleine[0], 99), ganz(&kleine[1], 99));
    wert -= 70.0 * ab(weite.von(0, m.1), weite.von(1, m.1), 0.01) + 60.0 * ab(schiene.von(0, m.1), schiene.von(1, m.1), 0.01);
    wert -= 50.0 * ab(ganz(&gleise[0], 3), ganz(&gleise[1], 3), 0.01);
    wert -= 5.0 * ungleich(&weiten[0], &weiten[1]) + 12.0 * mittel(ganz(&weiten[0], 9), ganz(&weiten[1], 9));
    // ---- no mirror: a place whose counterpart lies where a mirror would show it
    let spiegel = orte.iter().filter(|o| o.1.0 < crate::MITTE).map(|a| orte.iter().filter(|b| b.1.0 > crate::MITTE).map(|b| abstand((OST - b.1.0, b.1.1), a.1)).fold(f32::MAX, f32::min)).filter(|d| *d < 2600.0).count();
    wert -= 0.8 * (spiegel as f32 - 2.0).max(0.0);
    Wahl { wert, orte }
}

pub fn waehlen<'a>(f: &'a Feld, w: &'a Wasser, l: &Landschaft, rng: &mut Rng, salz: u32, werk: &Werk) -> (Vec<Ort>, Planer<'a>) {
    let mut orte: Vec<Ort> = Vec::new();
    let mut namen = Vergeben::default();
    let mut hin = |orte: &mut Vec<Ort>, art, x: f32, z: f32, radius, rng: &mut Rng| {
        let name = match art {
            OrtArt::Platz if x < 1.0 => String::from("Munster West"),
            OrtArt::Platz => String::from("Munster Ost"),
            OrtArt::Stuetzpunkt => { let mut s = String::from("Lager "); s.push_str(&name(rng, OrtArt::Dorf, &mut namen)); s }
            _ => name(rng, art, &mut namen),
        };
        orte.push(Ort { art, x, z, radius, name, einfahrten: Vec::new(), zufahrten: Vec::new(), gleise: Vec::new(), bestand: Bestand::default(), einzel: None, typ: None, korb: Default::default() });
    };
    hin(&mut orte, OrtArt::Platz, 0.0, 0.0, 2200.0, rng);
    hin(&mut orte, OrtArt::Platz, OST, 0.0, 2200.0, rng);
    for p in l.plan.stuetzen {
        hin(&mut orte, OrtArt::Stuetzpunkt, p.0, p.1, LAGER_R, rng);
    }
    let lager = l.plan.stuetzen;
    // ---- where a city could lie: where it is even, on a river, best where two meet.  The great one on the line between the two sides has its basin
    let wurf = rng.next_u64();
    let fluss = |x: f32, z: f32| {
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
        (2.1 * am + weitere.min(0.8), breit)
    };
    let stadtgrund = |x: f32, z: f32, eng: bool| !(l.insel(x, z) || eng && l.boden(x, z).stufe >= Hoehenstufe::Bergland || w.nass(x, z, 60.0) || w.see(x, z).is_some_and(|s| s.0 < 900.0));
    let mut mitte: Vec<Kandidat> = Vec::new();
    for eng in [true, false] {
        if mitte.is_empty() {
            mitte = werk.alle(700, &|n| {
                let mut r = Rng::new(wurf ^ (n as u64 + 1).wrapping_mul(0x2545_F491_4F6C_DD1D));
                let (x, z) = (crate::MITTE + r.range_f32(-4400.0, 4400.0), r.range_f32(-5900.0, 5900.0));
                if !stadtgrund(x, z, eng) {
                    return None;
                }
                let u = uneben(f, x, z, 2300.0);
                let (am, breit) = fluss(x, z);
                (!eng || breit > 9.0 && u[0] < 0.07).then_some((am - 24.0 * u[0] - 2.2 * u[1] + 0.5 * r.next_f32(), (x, z)))
            }).into_iter().flatten().collect();
        }
    }
    if mitte.is_empty() {
        mitte.push((0.0, l.plan.mitte));
    }
    mitte.sort_by(|a, b| b.0.total_cmp(&a.0));
    // (the cities of a side keep some kilometres off the middle: that is the great one's)
    const GROSS: u64 = 0x9E37_79B9_7F4A_7C15;
    let beste = |zahl: usize, seite: usize, hoechstens: usize, salz: u64, eins: &(dyn Fn(P, &mut Rng) -> Option<f32> + Sync)| -> Vec<Kandidat> {
        let mut v: Vec<Kandidat> = werk.alle(zahl, &|n| {
            let mut r = Rng::new(wurf ^ (n as u64 * 2 + seite as u64 + 1).wrapping_mul(salz));
            let t = r.range_f32(crate::ROT[0] + 900.0, crate::MITTE - if salz == GROSS { 7000.0 } else { 3000.0 });
            let p = (if seite == 0 { t } else { OST - t }, r.range_f32(-26_000.0, 26_000.0));
            eins(p, &mut r).map(|v| (v, p))
        }).into_iter().flatten().collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        // (in every strip of the land some, or all of them crowd where it is best)
        let mut je = [0usize; 24];
        v.retain(|k| { let n = &mut je[((crate::tiefe(k.1.0) / 7500.0) as usize).min(5) * 4 + ((k.1.1 + 26_000.0) / 13_001.0) as usize]; *n += 1; *n <= hoechstens });
        v
    };
    let gross: [Vec<Kandidat>; 2] = core::array::from_fn(|s| beste(3600, s, 34, GROSS, &|(x, z), r| {
        if !stadtgrund(x, z, true) {
            return None;
        }
        let u = uneben(f, x, z, 1900.0);
        Some(fluss(x, z).0 - 24.0 * u[0] - 2.2 * u[1] + 0.9 * r.next_f32())
    }));
    // ---- the towns: at a river, where a valley opens, else where it is even
    let klein: [Vec<Kandidat>; 2] = core::array::from_fn(|s| beste(4200, s, 40, 0xD6E8_FEB8_6659_FD93, &|(x, z), r| {
        let u = uneben(f, x, z, 420.0);
        if w.nass(x, z, 90.0) || u[0] > 0.06 || vom_platz(x, z) < 6000.0 || l.insel(x, z) || l.boden(x, z).stufe >= Hoehenstufe::Gebirge {
            return None;
        }
        let am = w.fluss(x, z).map_or(0.0, |q| if q[0] < 420.0 { 0.35 + 0.03 * q[2].min(20.0) } else { 0.0 });
        Some(am - 9.0 * u[0] + 3.0 * f.neigung(x, z, 1500.0).min(0.1) + 0.8 * r.next_f32())
    }));
    // ---- how far each place is from both barracks, by road and by rail; whom no train reaches but through a long tunnel is no town
    let planer = Planer::neu(f, w, &orte, salz, werk);
    let start = |k: usize| if k < 2 { crate::netz::tor(&orte[k]) } else { crate::netz::ladehof(&orte[k - 2]) };
    let mut fluten = werk.alle(4, &|k| planer.g.fluten(planer.g.i(start(k)), if k < 2 { Klasse::Haupt } else { Klasse::Bahn })).into_iter();
    let mut paar = || Wegweite { p: &planer, v: [fluten.next().unwrap_or_default(), fluten.next().unwrap_or_default()] };
    let (weite, schiene) = (paar(), paar());
    let (mut gross, mut klein) = (gross, klein);
    let zu = |v: &mut Vec<Kandidat>, mindestens: usize| {
        let da: Vec<Kandidat> = v.iter().copied().filter(|k| weite.gut(k.1) && schiene.gut(k.1)).collect();
        if da.len() >= mindestens {
            *v = da;
        }
    };
    zu(&mut mitte, 6);
    let beide: Vec<Kandidat> = mitte.iter().copied().filter(|k| [0, 1].iter().all(|&s| weite.von(s, k.1).max(schiene.von(s, k.1)) < 300_000.0)).collect();
    if !beide.is_empty() {
        mitte = beide;
    }
    // (the great city as far from the one barracks as from the other, by road and by rail)
    let ungleich = |w: &Wegweite, p: P| { let (a, b) = (w.von(0, p), w.von(1, p)); 2.0 * (a - b).abs() / (a + b).max(1.0) };
    for k in &mut mitte {
        k.0 -= 26.0 * (ungleich(&weite, k.1) - 0.02).max(0.0) + 26.0 * (ungleich(&schiene, k.1) - 0.02).max(0.0);
    }
    mitte.sort_by(|a, b| b.0.total_cmp(&a.0));
    gross.iter_mut().for_each(|v| zu(v, 60));
    klein.iter_mut().for_each(|v| zu(v, 120));
    // ---- how many: the same on both sides, in the same depth of their land; many ways to place them, the fairest is taken
    let g = 2 + usize::from(rng.next_f32() < 0.5);
    let zahl = 9 + (rng.next_u64() % 4) as usize;
    let mut je = [2usize, 2, 2, 2, 1];
    for _ in 9..zahl {
        je[(rng.next_u64() % 5) as usize] += 1;
    }
    let zuege = werk.alle(2400, &|n| versuch(&mut Rng::new(wurf ^ (n as u64 + 1).wrapping_mul(0xA24B_AED4_963E_E407)), g, &je, &mitte, &gross, &klein, &lager, &weite, &schiene));
    let mut best: Option<Wahl> = None;
    for z in zuege {
        if best.as_ref().is_none_or(|b| z.wert > b.wert) {
            best = Some(z);
        }
    }
    if let Some(b) = best {
        let mut v = b.orte;
        v.sort_by_key(|o| o.0);
        for (art, p, r) in v {
            hin(&mut orte, art, p.0, p.1, r * AUSLAUF, rng);
        }
    }
    // ---- the villages: near together round the cities and on rich soil, thin on sand and in the mountains, there in the valleys; the
    // hamlets between them.  Behind the red lines only small ones; behind the barracks none
    let dicht = rng.range_f32(0.82, 1.3);
    for (art, versuche, hoechstens) in [(OrtArt::Dorf, 26_000, 640), (OrtArt::Weiler, 16_000, 420)] {
        // (as many on both sides at most)
        let mut je_seite = [0; 2];
        for _ in 0..versuche {
            let (x, z) = (rng.range_f32(crate::WELT[0] + 700.0, crate::WELT[1] - 700.0), rng.range_f32(Z0 + 900.0, Z1 - 900.0));
            let seite = usize::from(x > crate::MITTE);
            if je_seite[seite] >= hoechstens / 2 {
                continue;
            }
            let hinten = crate::tiefe(x) < crate::ROT[0];
            let stadt = orte.iter().filter(|o| o.art == OrtArt::Grossstadt).map(|o| sqrt((o.x - x) * (o.x - x) + (o.z - z) * (o.z - z)) - o.gedacht()).fold(f32::MAX, f32::min);
            let boden = l.boden(x, z);
            let gut = boden.guete;
            let eng = dicht * (1650.0 + 600.0 * smooth(3000.0, 14_000.0, stadt) + 1100.0 * (0.62 - gut).max(0.0) - 300.0 * (gut - 0.62).max(0.0) + 420.0 * grad(x / 9000.0, z / 9000.0, salz ^ 0x91)) * if hinten { 1.25 } else { 1.0 };
            let dorf = art == OrtArt::Dorf;
            let nah = |o: &Ort| {
                let d = sqrt((o.x - x) * (o.x - x) + (o.z - z) * (o.z - z));
                d < match (o.art, dorf) {
                    (OrtArt::Platz, _) => 3900.0,
                    (OrtArt::Stuetzpunkt, _) => o.radius + 900.0,
                    (OrtArt::Grossstadt, true) => o.radius + 900.0,
                    (OrtArt::Grossstadt, false) => o.radius + 700.0,
                    (OrtArt::Stadt, true) => o.gedacht() + 0.72 * eng,
                    (_, true) => eng,
                    (OrtArt::Stadt, false) => o.gedacht() + 700.0,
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
            hin(&mut orte, art, x, z, if !dorf { rng.range_f32(120.0, 165.0) } else if hinten { rng.range_f32(220.0, 275.0) } else { rng.range_f32(230.0, 380.0) }, rng);
            je_seite[seite] += 1;
        }
    }
    debug_assert!(orte.iter().all(|o| o.art == OrtArt::Platz || vom_platz(o.x, o.z) > 3000.0));
    (orte, planer)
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
#[allow(clippy::too_many_arguments)]
pub fn planen(orte: &mut [Ort], halden: &[Vec<crate::halden::Halde>], f: &Feld, w: &Wasser, netz: &Netz, seed: u64, zone: Zone, werk: &Werk) {
    let salz = crate::noise::hash2(seed as i32, (seed >> 32) as i32, 0x0127);
    let alle: &[Ort] = orte;
    // (which of its kind each town is: the second is not dressed as the first)
    let nte: Vec<u8> = alle.iter().enumerate().map(|(i, o)| alle[..i].iter().filter(|q| o.typ.is_some() && q.typ == o.typ && q.einzel.is_none()).count() as u8).collect();
    // (`weite`: the same town, built so much farther out)
    let einer = |nr: usize, weite: f32| {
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
        let einwaerts: Vec<P> = netz.ein.get(nr).map_or(Vec::new(), |v| v.iter().map(|e| e.0).collect());
        let a = Auftrag {
            seed: seed ^ (nr as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) ,
            art: o.art,
            typ: o.einzel.map(|e| e.typ()).or(o.typ),
            radius: o.radius,
            einfahrten: &ein,
            einwaerts: &einwaerts,
            bahn: &o.gleise,
            hoehe: &hoehe,
            frei: &frei,
            wasser: &wasser,
            wege: &wege,
            zone,
            einwohner: 0,
            gegend: gegend(ox, oz, salz),
            lager: (o.art == OrtArt::Stuetzpunkt).then(|| o.lager_hin()),
            weite,
            nte: nte[nr],
            halden: &halden[nr],
        };
        let b = siedlung::planen(&a);
        let korb = o.korb_von(&b);
        (b, korb)
    };
    let mut fertig = werk.alle(alle.len(), &|nr| einer(nr, 1.0));
    // ---- as many houses in the cities and towns of the one side as in those of the other: the largest of the one are built a little farther out, of the other
    // a little less far, until it comes out even
    let mitte = mitte(alle);
    let mut staedte: Vec<usize> = (0..alle.len()).filter(|&n| Some(n) != mitte && matches!(alle[n].art, OrtArt::Grossstadt | OrtArt::Stadt)).collect();
    let mut weite = alloc::vec![1.0f32; alle.len()];
    for runde in 0..6 {
        // (> 0: more in the east)
        let vz = |n: usize| if alle[n].x > crate::MITTE { 1i64 } else { -1 };
        let zahl = |n: usize| fertig[n].0.haeuser.len() as i64;
        let (mehr, summe) = staedte.iter().fold((0i64, 0i64), |s, &n| (s.0 + vz(n) * zahl(n), s.1 + zahl(n)));
        if mehr.abs() * 50 < summe {
            break;
        }
        // (whose houses count most, on both sides)
        staedte.sort_by_key(|&n| (core::cmp::Reverse(zahl(n)), n));
        let wahl: Vec<usize> = staedte.iter().copied().take(if runde == 0 { 10 } else { 6 }).collect();
        let da: i64 = wahl.iter().map(|&n| zahl(n)).sum();
        let teil = (mehr as f32 / da.max(1) as f32).clamp(-0.3, 0.3);
        let neu: Vec<(usize, f32)> = wahl.iter().map(|&n| (n, (weite[n] * sqrt(1.0 - 1.15 * teil * vz(n) as f32)).clamp(0.78, 1.18))).filter(|q| (q.1 - weite[q.0]).abs() > 0.004).collect();
        let v = werk.alle(neu.len(), &|k| einer(neu[k].0, neu[k].1));
        for ((n, w), b) in neu.into_iter().zip(v) {
            // (what the town needs for the game it must have)
            if b.0.kaserne.as_ref().is_some_and(|q| q.rampe.is_some() || fertig[n].0.kaserne.as_ref().is_none_or(|q| q.rampe.is_none())) {
                weite[n] = w;
                fertig[n] = b;
            }
        }
    }
    for (o, (b, korb)) in orte.iter_mut().zip(fertig) {
        o.bestand = b;
        o.korb = korb;
    }
}
