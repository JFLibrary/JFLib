// bild_land/autos/laden -- a kind of car as its script made it (content/fahrzeuge/ziv_*.jfs, baked by tools/munster.py as zivil_*): three to five stages, each
// its parts, a part's faces by what they are made of; of most kinds what is left of one that burnt out, in two stages
//
//   Gruppe      what moves by itself: a door, the bonnet, a wheel, a pane; the steering wheel, a gauge's hand, a lamp
//   Autonetz    one kind; `dach` how high it is over each field of game2_core::autos
//   ganz        a stage as it stands, one mesh for each material
//   nah         a kind's near stage part by part, for one that somebody drives

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::autos::{Wagenart, NX, NZ};

use super::packen::Stufe;
use super::stoffe::{self, Teilstoff};
use super::tafel;
use crate::bild_weite::Netz;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gruppe {
    Karosse,
    Haube,
    Klappe,
    Innen,
    /// front left, front right, rear left, rear right
    Tuer(u8),
    /// a van's sliding door: left, right
    Schiebetuer(u8),
    Rad(u8),
    /// the windscreen, the rear one, left, right; a door's: 4 + the door
    Scheibe(u8),
    Lenkrad,
    /// a gauge's hand: how fast, the engine's turns
    Zeiger(u8),
    Licht(Licht),
    /// what is under the bonnet
    Motor,
    /// what else moves by itself on a machine, a lorry, a boat (GELENKE's place)
    Gelenk(u8),
}

/// the joints of machines, lorries and boats by their names in the scripts ("gelenk NAME"); the measures beside a model say about which axis each turns,
/// along which it slides, how far (content/fahrzeuge/ziv_*_masse.jfs GELENKE)
pub const GELENKE: [&str; 26] = [
    // a forklift: its mast tilts, the inner one and the carriage with the forks go up
    "mast", "innenmast", "gabel",
    // an excavator, a loader, a dozer, a roller: what slews on the tracks, the boom, the stick, the bucket; a loader's arms; a blade; the front half that steers
    "oberwagen", "ausleger", "stiel", "loeffel", "hubarm", "schaufel", "schild", "vorderwagen", "hinterwagen",
    // lorries: a tipping body, a drum, a tail lift, a crane's telescope, a ladder, a refuse lorry's hopper, a semi-trailer
    "mulde", "trommel", "ladebordwand", "kran", "leiter", "schuettung", "auflieger", "stuetzen",
    // the fields: a combine's cutter, its reel, its pipe, a plough's or a harrow's frame
    "schneidwerk", "haspel", "rohr", "rahmen",
    // boats: the rudder with its tiller, an outboard motor
    "ruder", "aussenborder",
];

/// the lamps, each its own faces; whoever drives lets them shine (stoffe::LEUCHTET)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Licht {
    Abblend,
    Tag,
    Schluss,
    Brems,
    Rueckfahr,
    BlinkLinks,
    BlinkRechts,
    /// the instruments, the screen
    Tacho,
    /// a beacon, a taxi's sign
    Dach,
}

#[derive(Clone)]
pub struct Teil {
    pub gruppe: Gruppe,
    pub stoff: Teilstoff,
    pub netz: Netz,
}

pub struct Autonetz {
    /// (empty once they are on the graphics card: raeumen)
    stufen: Vec<Vec<Teil>>,
    /// triangles in each stage
    pub zahl: Vec<usize>,
    /// the parts as those that are bent share them: the near stage's faces cut finer, the next one's a little, the coarser ones
    zum_biegen: Vec<Stufe>,
    /// what is left of one that burnt, near by and farther off (none: the whole one, burnt)
    wrack: Vec<Stufe>,
    pub dach: [[f32; NX]; NZ],
}

pub const LEER: Netz = (Vec::new(), Vec::new(), Vec::new(), Vec::new());

/// a part's name -> which stage (the burnt ones from 100 on), what it is
fn gruppe(name: &str) -> Option<(usize, Gruppe)> {
    let mut w = name.split(' ');
    let st = w.next()?;
    let stufe = match st.strip_prefix('w') { Some(n) => 100 + n.parse::<usize>().ok()?, None => st.strip_prefix('s')?.parse::<usize>().ok()? };
    let was = w.next()?;
    let ecke = |n: &str| match n { "vl" => Some(0), "vr" => Some(1), "hl" => Some(2), "hr" => Some(3), _ => None };
    let g = match was {
        "haube" => Gruppe::Haube,
        "klappe" => Gruppe::Klappe,
        "innen" => Gruppe::Innen,
        "tuer" => Gruppe::Tuer(ecke(w.next()?)?),
        "schiebetuer" => Gruppe::Schiebetuer(u8::from(w.next()? != "l")),
        // (more axles than two: 4, 5 the middle one, 6, 7 one more, 8, 9 ..)
        "rad" => { let e = w.next()?; Gruppe::Rad(ecke(e).or_else(|| match e { "ml" => Some(4), "mr" => Some(5), "nl" => Some(6), "nr" => Some(7), "ol" => Some(8), "or" => Some(9), _ => None })?) }
        // (a side's panes: "l", or by their door "lv", "lh")
        "scheibe" => Gruppe::Scheibe(match w.next()? { "v" => 0, "h" => 1, "lv" => 4, "rv" => 5, "lh" => 6, "rh" => 7, q if q.starts_with('l') => 2, _ => 3 }),
        "lenkrad" => Gruppe::Lenkrad,
        "zeiger" => Gruppe::Zeiger(u8::from(w.next()? != "tacho")),
        "motor" => Gruppe::Motor,
        "gelenk" => { let n = w.next()?; GELENKE.iter().position(|g| *g == n).map_or(Gruppe::Karosse, |n| Gruppe::Gelenk(n as u8)) }
        "licht" => Gruppe::Licht(match w.next()? { "abblend" => Licht::Abblend, "tag" => Licht::Tag, "schluss" => Licht::Schluss, "brems" => Licht::Brems, "rueckfahr" => Licht::Rueckfahr, "blink_l" => Licht::BlinkLinks, "blink_r" => Licht::BlinkRechts, "dach" => Licht::Dach, _ => Licht::Tacho }),
        _ => Gruppe::Karosse,
    };
    Some((stufe, g))
}

/// a kind's file -> its stages, the burnt ones
pub fn lesen(ordner: &str, a: Wagenart) -> Option<(Vec<Vec<Teil>>, Vec<Vec<Teil>>)> {
    let doc = gltf::load_without_images(&plat::read_file(&format!("{ordner}/{}/model.glb", a.mass().name))?, &mut |_| None, &gltf::Limits::DEFAULT).ok()?;
    let alle: Vec<_> = doc.instances(None).into_iter().filter_map(|i| Some((doc.nodes.get(i.node).and_then(|n| gruppe(&n.name))?, i))).collect();
    let zahl = alle.iter().filter(|q| q.0.0 < 100).map(|q| q.0.0 + 1).max()?.min(super::STUFEN);
    let wracks = alle.iter().filter(|q| q.0.0 >= 100).map(|q| q.0.0 - 99).max().unwrap_or(0).min(2);
    let mut stufen: [Vec<Vec<Teil>>; 2] = [(0..zahl).map(|_| Vec::new()).collect(), (0..wracks).map(|_| Vec::new()).collect()];
    for ((stufe, g), i) in alle {
        let m = doc.meshes.get(i.mesh)?;
        let Some(ziel) = stufen[usize::from(stufe >= 100)].get_mut(stufe % 100) else { continue };
        let Some(p) = m.primitives.get(i.primitive) else { continue };
        let was = p.material.and_then(|k| doc.materials.get(k)).map_or("", |m| m.name.as_str());
        // (over a windscreen the lining goes on down to the pane: black there, the roof looks as if it hung before one's eyes)
        let was = if g == Gruppe::Innen && was == "ziv_dichtung" { "ziv_himmel" } else { was };
        // (the grained ones only where there are finer stages behind: the plain fields of the others are cheap)
        let (stoff, ding) = stoffe::teilstoff(was, zahl > 3 && stufe == 0);
        // (a boat's heights count from the water: no road's dirt on what is painted there)
        let nass = if a.mass().tief > 0.0 { 0.8 } else { 0.0 };
        let (mut pp, mut nn) = (p.positions.clone(), p.normals.clone());
        let mut ix: Vec<u32> = if p.indices.is_empty() { (0..pp.len() as u32).collect() } else { p.indices.clone() };
        let uv: Vec<[f32; 2]> = match stoff {
            Teilstoff::Teile => tafel::uv(ding, &mut pp, &mut nn, &mut ix),
            Teilstoff::Lack if ding == stoffe::SCHILD => tafel::rahmen(&pp, &ix, tafel::Lage::Schild).into_iter().map(|q| stoffe::schild_uv(a as usize, q)).collect(),
            Teilstoff::Rau | Teilstoff::Polster => pp.iter().zip(&nn).map(|(q, n)| stoffe::rau_uv(*q, *n)).collect(),
            Teilstoff::Stahl | Teilstoff::Plane | Teilstoff::Segel | Teilstoff::Ladung | Teilstoff::Stroh => pp.iter().zip(&nn).map(|(q, n)| stoffe::rau_uv(*q, *n).map(|v| 0.5 * v)).collect(),
            Teilstoff::Planken => pp.iter().zip(&nn).map(|(q, n)| stoffe::planken_uv(*q, *n, ding == 1)).collect(),
            Teilstoff::Rumpf => pp.iter().map(|q| stoffe::rumpf_uv(*q)).collect(),
            _ => pp.iter().map(|q| stoffe::lack_uv([q[0], q[1] + nass, q[2]])).collect(),
        };
        match ziel.iter_mut().find(|t| t.gruppe == g && t.stoff == stoff) {
            Some(t) => dazu(&mut t.netz, &pp, &nn, &uv, &ix),
            None => ziel.push(Teil { gruppe: g, stoff, netz: (pp, nn, uv, ix) }),
        }
    }
    let [s, w] = stufen;
    (s.len() >= 3 && s.iter().chain(&w).all(|s| !s.is_empty())).then_some((s, w))
}

/// a kind's near stage, part by part (whoever drives one moves its doors, wheels, hands, lets its lamps shine)
pub fn nah(ordner: &str, a: Wagenart) -> Option<Vec<Teil>> {
    lesen(ordner, a).map(|mut q| q.0.swap_remove(0))
}

impl Gruppe {
    /// a pane: which of a car's four sides it is on (game2_core autos::Delle::glas)
    pub fn scheibe(self) -> Option<u8> {
        match self { Gruppe::Scheibe(n) => Some(if n < 4 { n } else { 2 + n % 2 }), _ => None }
    }
}

impl Autonetz {
    /// its stages are on the graphics card: only what is bent stays -> how much that is (bytes)
    pub fn raeumen(&mut self) -> usize {
        self.stufen = Default::default();
        self.zum_biegen.iter().chain(&self.wrack).map(Stufe::bytes).sum()
    }

    pub fn lesen(ordner: &str, a: Wagenart) -> Option<Autonetz> {
        let (stufen, wracks) = lesen(ordner, a)?;
        let dach = dach(&stufen[1], a);
        let zahl: Vec<usize> = stufen.iter().map(|s| s.iter().map(|t| t.netz.3.len() / 3).sum()).collect();
        // (so small the faces of the first two are cut, so that a fold finds an edge: m)
        // (what is not driven over is dented at most: larger ones do; a ship as it is)
        let m = a.mass();
        let weit = if m.tief > 0.0 { 9.0 } else if m.gross { 1.7 } else { 1.0 };
        let fein = |s: &[Vec<Teil>]| -> Vec<Stufe> {
            s.iter().enumerate().map(|(n, s)| Stufe::neu(&match n { 0 => s.iter().map(|t| super::knautsch::feiner(t, weit * if matches!(t.gruppe, Gruppe::Innen | Gruppe::Motor | Gruppe::Lenkrad) { 0.42 } else { 0.19 })).collect(), 1 if zahl.len() > 3 => s.iter().map(|t| super::knautsch::feiner(t, weit * 0.30)).collect(), _ => s.clone() })).collect()
        };
        Some(Autonetz { zum_biegen: fein(&stufen), wrack: fein(&wracks), zahl, stufen, dach })
    }

    /// how many stages it has
    pub fn anzahl(&self) -> usize {
        self.zahl.len()
    }

    /// what is bent in a stage; `brand`: it burnt out -> its parts, are they those of a burnt one
    pub fn biegen(&self, stufe: usize, brand: bool) -> (Arc<Vec<Teil>>, bool) {
        match self.wrack.get(stufe) {
            Some(w) if brand => (w.auf(), true),
            _ => (self.zum_biegen[stufe.min(self.zum_biegen.len() - 1)].auf(), false),
        }
    }

    pub fn ganz(&self, stufe: usize) -> Vec<(Teilstoff, Netz)> {
        let mut out: Vec<(Teilstoff, Netz)> = Vec::new();
        for t in &self.stufen[stufe] {
            match out.iter_mut().find(|o| o.0 == t.stoff) {
                Some(o) => dazu(&mut o.1, &t.netz.0, &t.netz.1, &t.netz.2, &t.netz.3),
                None => out.push((t.stoff, t.netz.clone())),
            }
        }
        out.sort_by_key(|t| t.0);
        out
    }
}

pub fn dazu(n: &mut Netz, p: &[[f32; 3]], nn: &[[f32; 3]], uv: &[[f32; 2]], ix: &[u32]) {
    let ab = n.0.len() as u32;
    n.0.extend_from_slice(p);
    n.1.extend_from_slice(nn);
    n.2.extend_from_slice(uv);
    n.3.extend(ix.iter().map(|i| i + ab));
}

/// how high its faces go over each field: the triangles that touch it, sampled
fn dach(teile: &[Teil], a: Wagenart) -> [[f32; NX]; NZ] {
    let m = a.mass();
    let f = m.feld();
    let mut h = [[0.0f32; NX]; NZ];
    for t in teile.iter().filter(|t| !matches!(t.gruppe, Gruppe::Rad(_))) {
        for d in t.netz.3.chunks_exact(3) {
            let p = [d[0], d[1], d[2]].map(|i| t.netz.0[i as usize]);
            for (u, v) in [(0.0f32, 0.0f32), (1.0, 0.0), (0.0, 1.0), (0.33, 0.33), (0.5, 0.0), (0.0, 0.5), (0.5, 0.5), (0.2, 0.6), (0.6, 0.2), (0.2, 0.2)] {
                let q = [0, 1, 2].map(|k| p[0][k] + (p[1][k] - p[0][k]) * u + (p[2][k] - p[0][k]) * v);
                let (i, k) = (((q[0] as f64 + m.halb[0]) / f[0]) as i32, ((q[2] as f64 + m.halb[2]) / f[1]) as i32);
                if (0..NX as i32).contains(&i) && (0..NZ as i32).contains(&k) {
                    let z = &mut h[k as usize][i as usize];
                    *z = z.max(q[1]);
                }
            }
        }
    }
    // (a field none of its faces touch: as high as the kind's line)
    for (k, r) in h.iter_mut().enumerate() {
        for (i, v) in r.iter_mut().enumerate() {
            if *v < 0.15 {
                *v = m.oben(m.mitte(i, k)[1] / m.halb[2]) as f32;
            }
        }
    }
    h
}

/// (a name for the notes)
pub fn stand(da: usize) -> String {
    format!("{da} von {} Arten Autos gebacken", Wagenart::ALLE.len())
}
