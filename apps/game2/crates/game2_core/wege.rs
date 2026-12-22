// wege -- (wave 5) the ways of the town's people: pavements, crossings, lanes, squares, paths and bridges as a graph, and the
// places to go to (doors, shop windows, benches, stops, wells).  Read from content/leute/wege.bin, which apps/game2/tools/
// wege.py makes from the plan and the baked collision (src/wegebau.rs); nothing of it is drawn by hand
//
//   Punkt     a point of a way: the ground's height there and `frei`, how far a person's middle may be from it in any
//             direction (the distance to the nearest wall, lamp or kerb less half a person, LEIB); between two points of a way
//             both are linear.  So the discs along a way are the ground it offers, and whoever stays in them is in no wall
//   Kante     a way between two nodes with its points, its kind (Wegart)
//   Ziel      a place to go to: beside which way (and where along it), where one stands there, where one looks, the door's
//             leaf behind it
//   Netz      all of it; weg(): the shortest way from a place on one to a place on another (Dijkstra's search toward the
//             goal, the smaller number first among equals: the same on every target); hoehe(): the ground beside a way's
//             middle line, its kerbs taken at their own slant
//
// wege.bin (little-endian): "G2WEGE03", five u32 (nodes, ways, inner points, places, bytes of names), then the points of the
// nodes, per way its two nodes (u16), its count of inner points (u8) and kind (u8), the inner points way by way, the places,
// the names (UTF-8, one line each).  A point is 8 bytes: x and z in 1/32 m from WURZEL (u16), y in 1 cm (i8), frei in 5 cm
// (u8), the kerb's slant in 1/32 (i8), its marks (u8).

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use physics::math::{atan2, sqrt};
use physics::Vec3;

use crate::gelaende::Gelaende;

/// the data file as built in
pub const WEGE_BIN: &[u8] = include_bytes!("../../content/leute/wege.bin");
const KENNUNG: &[u8; 8] = b"G2WEGE03";
/// where the file's coordinates begin (x, z)
pub const WURZEL: [f64; 2] = [-960.0, -576.0];
const RASTER: f64 = 32.0;
/// half a person across: the radius of its capsule, what `frei` leaves to walls
pub const LEIB: f64 = 0.25;
/// less room than this beside a way's middle: one person at a time
pub const ENG: f64 = 0.18;

/// what a way is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wegart {
    Gehweg,
    Gasse,
    Platz,
    /// over the roadway
    Uebergang,
    Pfad,
    Bruecke,
}

const WEGARTEN: [Wegart; 6] = [Wegart::Gehweg, Wegart::Gasse, Wegart::Platz, Wegart::Uebergang, Wegart::Pfad, Wegart::Bruecke];

impl Wegart {
    pub fn nummer(self) -> u8 {
        WEGARTEN.iter().position(|w| *w == self).unwrap_or(0) as u8
    }
}

/// from this point to the next the way lies on the roadway
pub const AUF_FAHRBAHN: u8 = 1;
/// ... where cars or the tram cross a square
pub const AUF_FAHRWEG: u8 = 2;
/// a kerb: this point and the next lie on each other, one above the other
pub const STUFE: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Punkt {
    pub ort: Vec3,
    pub frei: f64,
    /// a kerb's slant: so many metres further along the way per metre to the right of it
    pub schraege: f64,
    pub marken: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kante {
    pub a: u16,
    pub b: u16,
    pub art: Wegart,
    /// its points in Netz::punkte (the nodes' own first and last)
    pub von: u32,
    pub bis: u32,
    pub laenge: f64,
    /// what the search pays for it
    pub kosten: f64,
}

/// what a place is
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Zielart {
    Haustuer,
    Ladentuer,
    Werkstatt,
    Gasthaus,
    Schaufenster,
    Kirche,
    Rathaus,
    Bahnhof,
    Schule,
    Haltestelle,
    Bank,
    Brunnen,
    Denkmal,
    Saeule,
    /// a free spot on a square for people who talk
    Treff,
    /// by the water, on a bridge, on a park path
    Aussicht,
    Muehle,
    Post,
    Schloss,
}

pub const ZIELARTEN: [Zielart; 19] = [
    Zielart::Haustuer,
    Zielart::Ladentuer,
    Zielart::Werkstatt,
    Zielart::Gasthaus,
    Zielart::Schaufenster,
    Zielart::Kirche,
    Zielart::Rathaus,
    Zielart::Bahnhof,
    Zielart::Schule,
    Zielart::Haltestelle,
    Zielart::Bank,
    Zielart::Brunnen,
    Zielart::Denkmal,
    Zielart::Saeule,
    Zielart::Treff,
    Zielart::Aussicht,
    Zielart::Muehle,
    Zielart::Post,
    Zielart::Schloss,
];

impl Zielart {
    pub fn nummer(self) -> u8 {
        ZIELARTEN.iter().position(|z| *z == self).unwrap_or(0) as u8
    }

    /// one goes in there
    pub fn tuer(self) -> bool {
        use Zielart::*;
        matches!(self, Haustuer | Ladentuer | Werkstatt | Gasthaus | Kirche | Rathaus | Bahnhof | Schule | Muehle | Post | Schloss)
    }
}

/// a place to go to
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ziel {
    pub art: Zielart,
    /// the way it lies at and how far along
    pub kante: u16,
    pub s: f64,
    /// where one stands (the ground's height with it) and the yaw one looks there (a door: into it)
    pub ort: Vec3,
    /// ort's height over the flat plan (0: a pavement, -0.15: a roadway)
    pub hoch: f64,
    pub gier: f64,
    /// how far a person's middle may be from `ort`
    pub frei: f64,
    /// a door: the point of its leaf on the ground, where one goes in; else what one looks at
    pub tuer: Vec3,
    /// the line of Netz::namen (0: none)
    pub name: u16,
}

/// a way's number and the direction it is walked (true: from a to b)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Schritt {
    pub kante: u16,
    pub vor: bool,
}

/// the ground a way offers at a place along it
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lage {
    pub ort: Vec3,
    /// ort's height over the flat plan
    pub hoch: f64,
    /// its direction (unit, from a to b)
    pub dx: f64,
    pub dz: f64,
    pub frei: f64,
    /// the segment
    pub punkt: u32,
}

/// the people's ways
#[derive(Clone, Debug, Default)]
pub struct Netz {
    /// the ground under the ways (None: as the file has them, on the flat plan).  The points and nodes keep their height over the flat
    /// plan; what the functions here give, and the places (`ziele`), lies in the world
    pub gelaende: Option<Arc<Gelaende>>,
    /// every way's points one after the other
    pub punkte: Vec<Punkt>,
    /// per point how far along its way it is
    pub strecke: Vec<f64>,
    pub knoten: Vec<Punkt>,
    pub kanten: Vec<Kante>,
    pub ziele: Vec<Ziel>,
    pub namen: Vec<String>,
    /// per node where its ways begin in `aus` (one more at the end)
    anfang: Vec<u32>,
    /// the ways out of the nodes: the way, the node at its other end
    aus: Vec<(u16, u16)>,
}

/// the memory of a search, kept between searches
#[derive(Clone, Debug, Default)]
pub struct Suche {
    kosten: Vec<f64>,
    von: Vec<(u16, u16)>,
    /// which search wrote a node last
    stempel: Vec<u32>,
    runde: u32,
    haufen: Vec<(f64, f64, u16)>,
}

struct Leser<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Leser<'a> {
    fn n(&mut self, n: usize) -> Result<&'a [u8], String> {
        let s = self.b.get(self.i..self.i.saturating_add(n)).ok_or_else(|| format!("wege.bin endet bei Byte {}", self.i))?;
        self.i += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.n(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, String> {
        let b = self.n(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Result<u32, String> {
        let b = self.n(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn xz(&mut self) -> Result<[f64; 2], String> {
        Ok([WURZEL[0] + self.u16()? as f64 / RASTER, WURZEL[1] + self.u16()? as f64 / RASTER])
    }
    fn punkt(&mut self) -> Result<Punkt, String> {
        let [x, z] = self.xz()?;
        let y = self.u8()? as i8 as f64 / 100.0;
        let frei = self.u8()? as f64 / 20.0;
        let schraege = self.u8()? as i8 as f64 / 32.0;
        Ok(Punkt { ort: Vec3::new(x, y, z), frei, schraege, marken: self.u8()? })
    }
}

/// a coordinate as the file keeps it (achse: 0 x, 1 z)
pub fn gerundet(v: f64, achse: usize) -> f64 {
    WURZEL[achse] + (((v - WURZEL[achse]) * RASTER + 0.5) as i64) as f64 / RASTER
}

/// a point as the file holds it (wegebau.rs writes with it)
pub fn punkt_bytes(p: &Punkt, out: &mut Vec<u8>) {
    let q = |v: f64, lo: f64, hi: f64| -> f64 {
        let v = if v >= 0.0 { v + 0.5 } else { v - 0.5 };
        if v < lo { lo } else if v > hi { hi } else { v }
    };
    out.extend_from_slice(&(q((p.ort.x - WURZEL[0]) * RASTER, 0.0, 65535.0) as u16).to_le_bytes());
    out.extend_from_slice(&(q((p.ort.z - WURZEL[1]) * RASTER, 0.0, 65535.0) as u16).to_le_bytes());
    out.push(q(p.ort.y * 100.0, -128.0, 127.0) as i8 as u8);
    // (down: never more room than there is)
    let f = p.frei * 20.0 + 1e-6;
    out.push(if f <= 0.0 { 0 } else if f >= 255.0 { 255 } else { f as u8 });
    out.push(q(p.schraege * 32.0, -127.0, 127.0) as i8 as u8);
    out.push(p.marken);
}

/// a way as wegebau.rs has it: its nodes, its kind, its inner points
pub type KanteRoh = (u16, u16, Wegart, Vec<Punkt>);

/// the file from its parts
pub fn schreiben(knoten: &[Punkt], kanten: &[KanteRoh], ziele: &[Ziel], namen: &[String]) -> Vec<u8> {
    let mut o = Vec::new();
    o.extend_from_slice(KENNUNG);
    let text = namen.iter().map(|n| format!("{n}\n")).collect::<String>();
    let innen: usize = kanten.iter().map(|k| k.3.len()).sum();
    for n in [knoten.len(), kanten.len(), innen, ziele.len(), text.len()] {
        o.extend_from_slice(&(n as u32).to_le_bytes());
    }
    for p in knoten {
        punkt_bytes(p, &mut o);
    }
    for (a, b, art, pts) in kanten {
        o.extend_from_slice(&a.to_le_bytes());
        o.extend_from_slice(&b.to_le_bytes());
        o.push(pts.len() as u8);
        o.push(art.nummer());
    }
    for (_, _, _, pts) in kanten {
        for p in pts {
            punkt_bytes(p, &mut o);
        }
    }
    for z in ziele {
        o.push(z.art.nummer());
        o.push((z.frei * 20.0 + 1e-6) as u8);
        o.extend_from_slice(&z.kante.to_le_bytes());
        o.extend_from_slice(&((z.s * 100.0 + 0.5) as u16).to_le_bytes());
        for p in [z.ort, z.tuer] {
            for v in [(p.x - WURZEL[0]) * RASTER, (p.z - WURZEL[1]) * RASTER] {
                o.extend_from_slice(&((v + 0.5) as u16).to_le_bytes());
            }
            let y = (p.y * 100.0).min(126.0);
            o.push((if y >= 0.0 { y + 0.5 } else { y - 0.5 }) as i8 as u8);
        }
        o.extend_from_slice(&z.name.to_le_bytes());
    }
    o.extend_from_slice(text.as_bytes());
    o
}

impl Netz {
    /// the built-in file
    pub fn eingebaut(gelaende: &Arc<Gelaende>) -> Result<Netz, String> {
        let mut n = Netz::lesen(WEGE_BIN)?;
        for z in &mut n.ziele {
            (z.ort, z.tuer) = (gelaende.welt(z.ort), gelaende.welt(z.tuer));
        }
        n.gelaende = Some(gelaende.clone());
        Ok(n)
    }

    /// the ground at (x, z)
    pub fn boden(&self, x: f64, z: f64) -> f64 {
        self.gelaende.as_ref().map_or(0.0, |g| g.hoehe(x, z))
    }

    /// the point at (x, z) so high over the flat plan
    pub fn auf(&self, x: f64, z: f64, hoch: f64) -> Vec3 {
        Vec3::new(x, self.boden(x, z) + hoch, z)
    }

    /// a file's bytes -> the ways, every number checked
    pub fn lesen(b: &[u8]) -> Result<Netz, String> {
        let mut l = Leser { b, i: 0 };
        if l.n(8)? != KENNUNG {
            return Err(String::from("wege.bin: keine Wege dieser Version"));
        }
        let (nk, ne, np, nz, nt) = (l.u32()? as usize, l.u32()? as usize, l.u32()? as usize, l.u32()? as usize, l.u32()? as usize);
        if nk.max(ne).max(nz) > 65535 || np > 1 << 20 || nt > 1 << 16 || b.len() != 28 + nk * 8 + ne * 6 + np * 8 + nz * 18 + nt {
            return Err(String::from("wege.bin: die Länge passt nicht zu den Zahlen am Anfang"));
        }
        let mut n = Netz::default();
        for _ in 0..nk {
            n.knoten.push(l.punkt()?);
        }
        let mut roh = Vec::with_capacity(ne);
        for i in 0..ne {
            let (a, b, anzahl, art) = (l.u16()?, l.u16()?, l.u8()? as usize, l.u8()?);
            let art = *WEGARTEN.get(art as usize).ok_or_else(|| format!("wege.bin: Weg {i}: die Art {art}"))?;
            if a as usize >= nk || b as usize >= nk {
                return Err(format!("wege.bin: Weg {i}: ein Knoten, den es nicht gibt"));
            }
            roh.push((a, b, anzahl, art));
        }
        if roh.iter().map(|r| r.2).sum::<usize>() != np {
            return Err(String::from("wege.bin: die Punkte der Wege passen nicht zu ihrer Zahl"));
        }
        for (i, &(a, b, anzahl, art)) in roh.iter().enumerate() {
            let von = n.punkte.len() as u32;
            n.punkte.push(n.knoten[a as usize]);
            for _ in 0..anzahl {
                let p = l.punkt()?;
                n.punkte.push(p);
            }
            n.punkte.push(n.knoten[b as usize]);
            let bis = n.punkte.len() as u32;
            // (what a node's own marks say belongs to the way that begins there only when that way says so too: the file puts the
            // marks of a way's first segment on its first inner point's twin, so none is taken from the node)
            n.punkte[von as usize].marken &= AUF_FAHRBAHN | AUF_FAHRWEG;
            let mut s = 0.0;
            for k in von as usize..bis as usize {
                if k > von as usize {
                    let d = n.punkte[k].ort - n.punkte[k - 1].ort;
                    s += sqrt(d.x * d.x + d.z * d.z);
                }
                n.strecke.push(s);
            }
            if !(s > 0.0) {
                return Err(format!("wege.bin: Weg {i} ist ein Punkt"));
            }
            // (over the roadway only where it shortens the way; the pavements' own room is worth a little more than a lane's)
            let kosten = match art {
                Wegart::Uebergang => s * 1.5 + 6.0,
                Wegart::Gasse => s * 1.1,
                _ => s,
            };
            // (where two do not get past each other, steps on a pavement: rather another way)
            let eng: f64 = (von..bis - 1).filter(|&i| n.punkte[i as usize].frei.min(n.punkte[i as usize + 1].frei) < ENG).map(|i| n.strecke[i as usize + 1] - n.strecke[i as usize]).sum();
            let kosten = kosten + if eng > 0.0 { 10.0 + 4.0 * eng } else { 0.0 };
            n.kanten.push(Kante { a, b, art, von, bis, laenge: s, kosten });
        }
        for i in 0..nz {
            let (art, frei, kante, s) = (l.u8()?, l.u8()? as f64 / 20.0, l.u16()?, l.u16()? as f64 / 100.0);
            let art = *ZIELARTEN.get(art as usize).ok_or_else(|| format!("wege.bin: Ziel {i}: die Art {art}"))?;
            let [x, z] = l.xz()?;
            let y = l.u8()? as i8 as f64 / 100.0;
            let [tx, tz] = l.xz()?;
            let ty = l.u8()? as i8 as f64 / 100.0;
            let name = l.u16()?;
            let Some(k) = n.kanten.get(kante as usize) else { return Err(format!("wege.bin: Ziel {i}: ein Weg, den es nicht gibt")) };
            let (ort, tuer) = (Vec3::new(x, y, z), Vec3::new(tx, ty, tz));
            let d = tuer - ort;
            let gier = if d.x == 0.0 && d.z == 0.0 { 0.0 } else { atan2(-d.x, -d.z) };
            n.ziele.push(Ziel { art, kante, s: s.min(k.laenge), ort, hoch: ort.y, gier, frei, tuer, name });
        }
        let text = core::str::from_utf8(l.n(nt)?).map_err(|_| String::from("wege.bin: die Namen sind kein UTF-8"))?;
        n.namen = text.lines().map(String::from).collect();
        if let Some(i) = n.ziele.iter().position(|z| z.name != 0 && z.name as usize >= n.namen.len()) {
            return Err(format!("wege.bin: Ziel {i}: ein Name, den es nicht gibt"));
        }
        // the ways out of each node
        let mut grad = alloc::vec![0u32; nk + 1];
        for k in &n.kanten {
            grad[k.a as usize + 1] += 1;
            grad[k.b as usize + 1] += 1;
        }
        for i in 0..nk {
            grad[i + 1] += grad[i];
        }
        let mut platz = grad.clone();
        n.aus = alloc::vec![(0, 0); ne * 2];
        for (i, k) in n.kanten.iter().enumerate() {
            for (von, nach) in [(k.a, k.b), (k.b, k.a)] {
                let p = &mut platz[von as usize];
                n.aus[*p as usize] = (i as u16, nach);
                *p += 1;
            }
        }
        n.anfang = grad;
        Ok(n)
    }

    /// the ways out of a node: (the way, the node at its other end)
    pub fn von(&self, knoten: u16) -> &[(u16, u16)] {
        &self.aus[self.anfang[knoten as usize] as usize..self.anfang[knoten as usize + 1] as usize]
    }

    /// the name of a place ("" none)
    pub fn name(&self, z: &Ziel) -> &str {
        self.namen.get(z.name as usize).map_or("", |n| n.as_str())
    }

    /// the place s metres along a way (its middle line), from the segment `punkt` on if it is known
    pub fn lage(&self, kante: u16, s: f64) -> Lage {
        let l = self.lage_flach(kante, s);
        Lage { ort: self.auf(l.ort.x, l.ort.z, l.hoch), ..l }
    }

    /// the same on the flat plan (its height the one over it): for whoever asks for the way and not for the ground
    pub fn lage_flach(&self, kante: u16, s: f64) -> Lage {
        let k = &self.kanten[kante as usize];
        let (von, bis) = (k.von as usize, k.bis as usize);
        // (the last point whose place is not beyond s: halving)
        let (mut lo, mut hi) = (von, bis - 1);
        while hi - lo > 1 {
            let m = (lo + hi) / 2;
            if self.strecke[m] <= s {
                lo = m;
            } else {
                hi = m;
            }
        }
        // (a kerb's two points lie on each other: its direction is the next segment's)
        let mut i = lo;
        while i + 2 < bis && self.strecke[i + 1] - self.strecke[i] < 1e-6 {
            i += 1;
        }
        while i > von && self.strecke[i + 1] - self.strecke[i] < 1e-6 {
            i -= 1;
        }
        let (p, q) = (&self.punkte[i], &self.punkte[i + 1]);
        let l = self.strecke[i + 1] - self.strecke[i];
        let t = if l > 0.0 { ((s - self.strecke[i]) / l).clamp(0.0, 1.0) } else { 0.0 };
        let d = q.ort - p.ort;
        let inv = if l > 0.0 { 1.0 / l } else { 0.0 };
        let o = p.ort + d * t;
        Lage { ort: o, hoch: o.y, dx: d.x * inv, dz: d.z * inv, frei: p.frei + (q.frei - p.frei) * t, punkt: i as u32 }
    }

    /// the ground's height at a point beside the middle line: `s` along the way, `rechts` metres to the right of it (seen from a to b)
    pub fn hoehe(&self, kante: u16, s: f64, rechts: f64) -> f64 {
        let l = self.lage_flach(kante, s);
        self.boden(l.ort.x - l.dz * rechts, l.ort.z + l.dx * rechts) + self.flach(kante, s, rechts)
    }

    /// ... over the flat plan: a kerb lies at its own slant
    pub fn flach(&self, kante: u16, s: f64, rechts: f64) -> f64 {
        let l = self.lage_flach(kante, s);
        let k = &self.kanten[kante as usize];
        let (von, bis) = (k.von as usize, k.bis as usize);
        let mut y = l.hoch;
        // (the kerbs within reach: one whose line at this side lies on the other side of s)
        let i = l.punkt as usize;
        for j in i.saturating_sub(4).max(von)..(i + 5).min(bis - 1) {
            let p = &self.punkte[j];
            if p.marken & STUFE == 0 {
                continue;
            }
            let (vorher, nachher) = (p.ort.y, self.punkte[j + 1].ort.y);
            let mitte = self.strecke[j];
            let hier = mitte + rechts * p.schraege;
            if s < mitte && s >= hier {
                y += nachher - vorher;
            } else if s >= mitte && s < hier {
                y += vorher - nachher;
            }
        }
        y
    }

    /// the place on a way nearest to p, searched from the segment `punkt` at most `weit` segments to both sides -> (s, the
    /// distance, the room there)
    pub fn naechste(&self, kante: u16, p: Vec3, punkt: u32, weit: u32) -> (f64, f64, f64, u32) {
        let k = &self.kanten[kante as usize];
        let lo = punkt.saturating_sub(weit).max(k.von);
        let hi = (punkt + weit + 1).min(k.bis - 1).max(lo + 1);
        let mut best = (0.0, f64::INFINITY, 0.0, lo);
        for i in lo as usize..hi as usize {
            let (a, b) = (&self.punkte[i], &self.punkte[i + 1]);
            let l = self.strecke[i + 1] - self.strecke[i];
            let (dx, dz) = (b.ort.x - a.ort.x, b.ort.z - a.ort.z);
            let (ex, ez) = (p.x - a.ort.x, p.z - a.ort.z);
            let t = if l > 1e-9 { ((ex * dx + ez * dz) / (l * l)).clamp(0.0, 1.0) } else { 0.0 };
            let (fx, fz) = (ex - dx * t, ez - dz * t);
            let d = fx * fx + fz * fz;
            if d < best.1 {
                best = (self.strecke[i] + l * t, d, a.frei + (b.frei - a.frei) * t, i as u32);
            }
        }
        (best.0, sqrt(best.1), best.2, best.3)
    }

    /// the shortest way from `s0` along `k0` to `s1` along `k1`: the ways to walk in order, each with its direction (k0 first,
    /// k1 last; once, when it is the same way and the direct line along it is the shortest).  None: no way there
    pub fn weg(&self, (k0, s0): (u16, f64), (k1, s1): (u16, f64), q: &mut Suche) -> Option<Vec<Schritt>> {
        let (a, b) = (self.kanten.get(k0 as usize)?, self.kanten.get(k1 as usize)?);
        // (half a way costs its share)
        let je = |k: &Kante| k.kosten / k.laenge;
        let direkt = if k0 == k1 { (s1 - s0).abs() * je(a) } else { f64::INFINITY };
        let ziel = self.ziel_ort(k1, s1);
        let n = self.knoten.len();
        if q.kosten.len() != n {
            *q = Suche { kosten: alloc::vec![0.0; n], von: alloc::vec![(0, 0); n], stempel: alloc::vec![0; n], runde: 0, haufen: Vec::new() };
        }
        q.runde = q.runde.wrapping_add(1);
        if q.runde == 0 {
            q.stempel.iter_mut().for_each(|s| *s = 0);
            q.runde = 1;
        }
        q.haufen.clear();
        // (the straight line to the goal never costs more than the way: a length costs at least itself)
        let rest = |p: &Punkt| -> f64 {
            let (dx, dz) = (p.ort.x - ziel.x, p.ort.z - ziel.z);
            sqrt(dx * dx + dz * dz)
        };
        const KEINER: u16 = u16::MAX;
        let setze = |q: &mut Suche, k: u16, g: f64, von: (u16, u16)| {
            let i = k as usize;
            if q.stempel[i] != q.runde || g < q.kosten[i] {
                q.stempel[i] = q.runde;
                q.kosten[i] = g;
                q.von[i] = von;
                haufen_rein(&mut q.haufen, (g + rest(&self.knoten[i]), g, k));
            }
        };
        setze(q, a.a, s0 * je(a), (k0, KEINER));
        setze(q, a.b, (a.laenge - s0) * je(a), (k0, KEINER));
        // the goal's two ends, whichever comes first
        let mut best = (direkt, KEINER);
        while let Some((f, g, k)) = haufen_raus(&mut q.haufen) {
            if f >= best.0 {
                break;
            }
            if g > q.kosten[k as usize] {
                continue;
            }
            for (ende, weit) in [(b.a, s1), (b.b, b.laenge - s1)] {
                if ende == k && g + weit * je(b) < best.0 {
                    best = (g + weit * je(b), k);
                }
            }
            for &(kante, nach) in self.von(k) {
                setze(q, nach, g + self.kanten[kante as usize].kosten, (kante, k));
            }
        }
        if best.0 == f64::INFINITY {
            return None;
        }
        if best.1 == KEINER {
            return Some(alloc::vec![Schritt { kante: k0, vor: s1 >= s0 }]);
        }
        let mut out = alloc::vec![Schritt { kante: k1, vor: best.1 == b.a }];
        let mut k = best.1;
        loop {
            let (kante, vorher) = q.von[k as usize];
            let e = &self.kanten[kante as usize];
            // (it leaves the way at k: forward when k is its end b; a loop from a node to itself is never the shortest)
            out.push(Schritt { kante, vor: e.b == k && !(vorher == KEINER && e.a == e.b && s0 * 2.0 < e.laenge) });
            if vorher == KEINER {
                break;
            }
            k = vorher;
            if out.len() > n {
                return None;
            }
        }
        out.reverse();
        Some(out)
    }

    /// the middle line's point at (kante, s)
    fn ziel_ort(&self, kante: u16, s: f64) -> Vec3 {
        self.lage(kante, s).ort
    }
}

/// a heap by the first number, then the smaller node
fn vor(a: &(f64, f64, u16), b: &(f64, f64, u16)) -> bool {
    a.0 < b.0 || (a.0 == b.0 && a.2 < b.2)
}

fn haufen_rein(h: &mut Vec<(f64, f64, u16)>, e: (f64, f64, u16)) {
    let mut i = h.len();
    h.push(e);
    while i > 0 {
        let p = (i - 1) / 2;
        if !vor(&h[i], &h[p]) {
            break;
        }
        h.swap(i, p);
        i = p;
    }
}

fn haufen_raus(h: &mut Vec<(f64, f64, u16)>) -> Option<(f64, f64, u16)> {
    let n = h.len().checked_sub(1)?;
    h.swap(0, n);
    let e = h.pop();
    let mut i = 0;
    loop {
        let (l, r) = (2 * i + 1, 2 * i + 2);
        let mut m = i;
        if l < n && vor(&h[l], &h[m]) {
            m = l;
        }
        if r < n && vor(&h[r], &h[m]) {
            m = r;
        }
        if m == i {
            return e;
        }
        h.swap(i, m);
        i = m;
    }
}
