// land_boden -- (the region, landstrich) solid ground between its two airfields: tiles of it around whatever moves, gone again behind it
//
//   fest         the height wheels roll at: the land's own, on a road its surface
//   Korb         what stands where, by tiles: houses, walls, large things, trees, streets, bridges (made once for a region)
//   Bedarf       what needs ground: where, which way it goes, how far round it
//   LandBoden    the tiles that are there, those that are being made; the trees and walls that fell, the bridges that were blown up
//
// A tile is SEITE x SEITE m, its ground a field of heights a metre apart: the same points as the picture's nearest terrain, so what one sees is what
// one stands on.  With it come the houses (each wing one body with its roof), town walls, large things, trunks and the bridges that touch it; what lies on several
// tiles is there once, as long as one of them is.
//
// Everything here follows from the game's state alone, never from a clock: how much a tick may do is counted in rows of heights and in bodies.  A tile
// begins before it is needed (Bedarf: the way of the next seconds); where something is about to stand on one that is not ready, it is
// finished at once.  Over a tile that is not there an aircraft knows the land by its height alone (Panzer::unten), and there is nothing to touch.
//
// Without a region none of this exists.  What fire and tanks did to it: land_boden/schaden.rs; buildings somebody goes into: land_boden/hohl.rs.

mod hohl;
mod schaden;
mod umgelegt;
pub use schaden::{im_schutt, oberstes, versengt, wunde, Baumrest, Kahle, Vorher};
pub use umgelegt::{zerbricht, Liste};

use alloc::collections::{BTreeMap, BTreeSet, VecDeque};
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use landstrich::flurdinge::{self, Flurart, Flurding};
use landstrich::aufbau::lage::Lagen;
use landstrich::bruecken::{Kasten, Teil};
use landstrich::typen::{merkmal, Baumart, Bruecke, Dachform, Dingart, Hausart, Stamm, Trakt, Tunnel, Zaunart, P};
use landstrich::Landstrich;
use physics::math::{clamp, sincos, sqrt};
use physics::{BodyId, Iso, Quat, RigidBody, Shape, Simulation, TriMesh, Vec3};

use crate::autos::{self, Wagenart};
use crate::flugplatz::{self, Land};
use crate::munster::{fern, fern_in, Gelaende, HALB, PFLANZEN};
use crate::welt::{EBENE_BRUEST, EBENE_WELT};

/// a tile's side (m), its heights a side.  (The airfields' maps end on a tile's edge, both of them)
pub const SEITE: f64 = 64.0;
const N: usize = 65;
/// so much a tick makes: rows of N heights, bodies; so many bodies of old tiles it takes away
const REIHEN: usize = 8;
const KOERPER: usize = 14;
const RAEUMT: usize = 24;
/// a tile stays so long after the last one needed it (ticks)
const BLEIBT: u64 = 6 * crate::spiel::TAKTE as u64;
/// the walls at the region's edge, over the ground of the tiles there: how far inside of it, how high (m; what flies turns back before: jet.rs,
/// flug.rs)
pub const LANDRAND: f64 = 60.0;
const RANDHOCH: f64 = 9.0;

fn ab(v: f64) -> i32 {
    let i = v as i32;
    if (i as f64) > v { i - 1 } else { i }
}

fn kachel(v: f64) -> i32 {
    ab(v / SEITE)
}

/// inside one of the airfields' maps: their ground is always there
pub fn auf_karte(x: f64, z: f64) -> bool {
    (x - flugplatz::platz(x)).abs() <= HALB && z.abs() <= HALB
}

/// the ground wheels roll on: the land, a road's or a street's surface over its bed, a pavement
pub fn fest(land: Land, x: f64, z: f64) -> f64 {
    fest_in(land.0, x, z)
}

fn fest_in(l: &Landstrich, x: f64, z: f64) -> f64 {
    let h = fern_in(l, x, z);
    l.wege.an(x as f32, z as f32).map_or(h, |s| h.max(if s.y.is_nan() { h + landstrich::wege::HUB as f64 } else { s.y as f64 } + s.hoch as f64))
}

/// how every building of the region stands on its ground (Bestand::lage), once it is made or read
pub fn lagen(l: &mut Landstrich, werk: &landstrich::Werk) {
    let v = werk.alle(l.orte.len(), &|n| {
        let o = &l.orte[n];
        Lagen::neu(&o.bestand, &|x, z| fern_in(l, (o.x + x) as f64, (o.z + z) as f64) as f32, &|x, z| fest_in(l, (o.x + x) as f64, (o.z + z) as f64) as f32)
    });
    for (o, v) in l.orte.iter_mut().zip(v) {
        o.bestand.lage = v;
    }
}

/// how deep a vehicle's middle lies under the land (None: above it; on a map; in a tunnel)
pub fn verschuettet(land: Land, m: Vec3) -> Option<f64> {
    if auf_karte(m.x, m.z) {
        return None;
    }
    let tief = fern(Some(land), m.x, m.z) - m.y;
    (tief > 0.0 && !(tief > 4.0 && land.0.im_tunnel(m.x as f32, m.z as f32).is_some())).then_some(tief)
}

/// how high what stands there stands: the stone of a quay too
pub fn stand(land: Land, x: f64, z: f64) -> f64 {
    let h = fest(land, x, z);
    land.0.kais.fuss(x as f32, z as f32).map_or(h, |p| h.max(fern(Some(land), p.0 as f64, p.1 as f64) + 0.18))
}

/// how high one would touch something: crowns, roofs, the water, the ground.  The same everywhere outside the maps, whether bodies are there or not
pub fn hindernis(land: Land, x: f64, z: f64) -> f64 {
    let h = fest(land, x, z);
    let s = land.0.wasser.spiegel(x as f32, z as f32).map_or(h, |s| h.max(s as f64));
    s.max(flugplatz::hindernis(Some(land), x, z, h))
}

/// where a ray meets the land or a house in it, by their heights alone (outside the maps: there everything is a body) -> how far, which way that
/// looks.  It goes in steps as long as it is high over the ground: a chimney it may miss
pub fn strahl(land: Land, o: Vec3, d: Vec3, weit: f64) -> Option<(f64, Vec3)> {
    strahl_mit(land, None, o, d, weit)
}

/// ... with what is left of damaged buildings
pub fn strahl_mit(land: Land, reste: Option<&crate::zerstoerung::Reste>, o: Vec3, d: Vec3, weit: f64) -> Option<(f64, Vec3)> {
    // (> 0: free)
    let frei = |p: Vec3| {
        if auf_karte(p.x, p.z) {
            return 30.0;
        }
        let h = p.y - fest(land, p.x, p.z);
        if h > 0.0 && h < 45.0 { h - reste.map_or_else(|| land.0.dach(p.x as f32, p.z as f32), |r| r.im_weg(land, p.x as f32, p.z as f32)) as f64 } else { h }
    };
    let (mut t, mut alt) = (0.0, 0.0);
    for n in 0..900 {
        let p = o + d * t;
        if p.y > HOECHSTENS && d.y >= 0.0 {
            return None;
        }
        let f = if p.y > HOECHSTENS { p.y - HOECHSTENS + 20.0 } else { frei(p) };
        if f <= 0.0 {
            if n == 0 {
                // (it begins under something: what is above it there is no wall)
                return None;
            }
            let (mut a, mut b) = (alt, t);
            for _ in 0..9 {
                let m = 0.5 * (a + b);
                if frei(o + d * m) > 0.0 { a = m } else { b = m }
            }
            let p = o + d * b;
            let e = 0.8;
            let v = Vec3::new(fest(land, p.x - e, p.z) - fest(land, p.x + e, p.z), 2.0 * e, fest(land, p.x, p.z - e) - fest(land, p.x, p.z + e));
            return Some((b, v.normalize_or_zero()));
        }
        if t >= weit {
            return None;
        }
        alt = t;
        t = (t + (0.55 * f).max(0.8 + 0.004 * t)).min(weit);
    }
    None
}

/// no mountain is higher (m)
const HOECHSTENS: f64 = 1900.0;

/// inside the region, so far from its edge
pub fn im_land(x: f64, z: f64, rand: f64) -> bool {
    x > landstrich::X0 as f64 + rand && x < landstrich::X1 as f64 - rand && z > landstrich::Z0 as f64 + rand && z < landstrich::Z1 as f64 - rand
}

/// at the walls round the region
pub fn am_rand(p: Vec3) -> bool {
    !im_land(p.x, p.z, LANDRAND + 3.0)
}

// ---- what stands where

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Sorte {
    Haus,
    Zaun,
    Ding,
    Bruecke,
    Tunnel,
    // (these are the tile's own)
    Baum,
    Rampe,
}

/// a thing of a place (`a`: which place; a bridge, a tunnel: 0), its number there, of a line the piece
type Schluessel = (Sorte, u16, u32, u32);

#[derive(Clone, Debug, Default)]
pub struct Korb {
    /// sorted by tile
    was: Vec<(u32, Schluessel)>,
    pub bruecken: Vec<Bruecke>,
    pub tunnel: Vec<Tunnel>,
    /// the trees round the airfields' maps (Gelaende::ferne), at both of them
    ferne: Vec<Stamm>,
}

/// Schluessel's place of a tree of Korb::ferne
const FERNE: u16 = u16::MAX;

fn nummer(i: i32, k: i32) -> u32 {
    ((k + 0x4000) as u32) << 16 | (i + 0x4000) as u32 & 0xFFFF
}

/// a car of a place (autos.rs): its kind, its colour, where it stands
pub fn wagen(land: Land, o: &landstrich::orte::Ort, d: &landstrich::typen::Ding) -> Option<(Wagenart, u8, Iso)> {
    let (a, farbe) = autos::von_ding(o, d)?;
    let nass = a.mass().tief > 0.0;
    let (x, z, hin) = ((o.x + d.x) as f64, (o.z + d.z) as f64, [d.hin.0 as f64, d.hin.1 as f64]);
    let lage = if nass {
        autos::lage(a, x, z, hin, &|x, z| land.0.wasser.spiegel(x as f32, z as f32).map_or_else(|| fest(land, x, z), |s| s as f64))
    } else {
        autos::lage(a, x, z, hin, &hohl::standflaeche(land, x, z, a.mass().halb[2]))
    };
    Some((a, farbe, lage))
}

/// large things are solid: half their sizes (across, up, along the way they face: a car's length is the last), as the picture has them
/// (game2 t_land_haus.rs compares them); `wurf`: a rock's size
pub fn ding_halb(a: Dingart, wurf: u16) -> Option<[f64; 3]> {
    Some(match a {
        Dingart::Wachhaus => [0.7, 1.25, 0.7],
        Dingart::Denkmal => [0.9, 1.9, 0.9],
        // (a jet in a basin: only its foot)
        Dingart::Brunnen if wurf == 1 => [0.5, 0.30, 0.5],
        Dingart::Brunnen => [2.1, 0.40, 2.1],
        Dingart::Felsblock => { let g = felsgroesse(wurf) as f64; [1.15 * g, 0.50 * g, 1.0 * g] }
        Dingart::Panzersperre => [0.7, 0.6, 0.7],
        Dingart::Prellbock => [1.2, 0.62, 0.8],
        Dingart::Kiosk => [1.3, 1.25, 1.0],
        // (a crane's mast; heaps: formen makes them round)
        Dingart::Baukran => [0.7, 16.0, 0.7],
        Dingart::Schuettgut => [3.9, 0.85, 3.35],
        Dingart::Erdhaufen => [2.4, 0.62, 1.8],
        Dingart::Sandhaufen => [1.4, 0.45, 1.25],
        Dingart::Bauwagen => [1.17, 1.50, 2.35],
        Dingart::Toilettenhaus => [0.56, 1.17, 0.56],
        Dingart::Steinpalette => [0.60, 0.55, 0.40],
        Dingart::Schalholz => [0.65, 0.24, 2.0],
        Dingart::Misthaufen => [1.9, 0.42, 1.6],
        Dingart::Zapfsaeule => [0.5, 1.0, 0.28],
        Dingart::Tischtennis => [0.76, 0.38, 1.37],
        // (its boards: koerper lays them over the water)
        Dingart::Steg => [0.9, 0.12, 4.8],
        _ => return crate::land_technik::halb(a, wurf),
    })
}

/// how high a thing of a place stands: at its middle's ground, or on the quay there; what is long and level (a basin, a pool, a bay of a switchyard) on the highest of what is under it
pub fn dingboden(land: Land, o: &landstrich::orte::Ort, d: &landstrich::typen::Ding) -> f64 {
    use landstrich::siedlung::technik;
    if !technik::oben_auf(d.art) {
        return stand(land, (o.x + d.x) as f64, (o.z + d.z) as f64);
    }
    technik::proben((o.x + d.x, o.z + d.z), d.hin, d.art, d.wurf).map(|q| fest(land, q.0 as f64, q.1 as f64)).fold(f64::MIN, f64::max)
}

/// how large a rock is (times its model)
pub fn felsgroesse(wurf: u16) -> f32 {
    0.6 + (wurf & 255) as f32 / 160.0
}

/// a wall one does not drive or walk through: half its thickness
fn mauer_halb(a: Zaunart, hoch: f32) -> Option<f64> {
    match a {
        Zaunart::Stadtmauer => Some(0.7),
        Zaunart::Kaimauer => Some(0.5 * (landstrich::kai::BLOCK[0] + landstrich::kai::BLOCK[1]) as f64),
        Zaunart::Mauer | Zaunart::Bruchsteinmauer if hoch > 0.5 => Some(0.15),
        _ => None,
    }
}

/// a place's trees that would stand on a pitch, a court or in a pool, by their numbers: they are not there, neither here nor in the picture
/// (game2 bild_land/haeuser)
pub fn baeume_im_weg(b: &landstrich::typen::Bestand) -> Vec<u32> {
    use landstrich::typen::Grund;
    let plaetze: Vec<_> = b.flaechen.iter().filter(|f| matches!(f.art, Grund::Sportplatz | Grund::Tennisplatz | Grund::Becken)).map(|f| (landstrich::geo::kasten(&f.ecken), &f.ecken)).collect();
    b.baeume.iter().enumerate().filter(|(_, t)| plaetze.iter().any(|(k, e)| t.x > k[0] && t.x < k[2] && t.z > k[1] && t.z < k[3] && landstrich::siedlung::geo::drin(e, (t.x, t.z)))).map(|(n, _)| n as u32).collect()
}

/// a fence, a hedge or a garden wall gives way in pieces of about this length (m)
const BRUCH: f32 = 4.0;

/// what it costs to go through a fence or a wall (J for each metre of its height); None: nobody drives through it
fn zaun_haelt(z: &landstrich::typen::Zaun) -> Option<f64> {
    Some(match z.art {
        Zaunart::Mauer | Zaunart::Bruchsteinmauer if z.hoch < 2.6 => 260_000.0,
        Zaunart::Latten => 9_000.0,
        Zaunart::Maschen => 14_000.0,
        Zaunart::Bauzaun => 3_500.0,
        Zaunart::Stacheldraht | Zaunart::Weidezaun => 4_000.0,
        Zaunart::Gelaender => 38_000.0,
        Zaunart::Hecke => 22_000.0,
        _ => return None,
    })
}

/// in how many pieces the stretch q of a fence gives way
pub fn stuecke(z: &landstrich::typen::Zaun, q: usize) -> u32 {
    let (a, b) = (z.punkte[q], z.punkte[q + 1]);
    let lang = sqrt(((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1)) as f64) as f32;
    if zaun_haelt(z).is_none() { 1 } else { ((lang / BRUCH) as u32 + 1).min(255) }
}

/// a piece's number: the stretch, which of its pieces
pub fn stueck(q: usize, i: u32) -> u32 {
    (q as u32) << 8 | i
}

/// what stands about without a body gives way: does it fall over (else it is flat), what that costs (J)
fn ding_haelt(a: Dingart) -> Option<(bool, f64)> {
    use Dingart as D;
    Some(match a {
        D::Laterne => (true, 42_000.0),
        D::Fahnenmast | D::Signal | D::Preistafel => (true, 26_000.0),
        D::Litfasssaeule => (true, 70_000.0),
        D::Haltestelle | D::Hochsitz | D::Bildstock | D::Telefonzelle | D::Stromkasten => (true, 14_000.0),
        D::Schild | D::Ortsschild | D::Wegweiser | D::Wegkreuz | D::Briefkasten | D::Hydrant | D::Poller | D::Grabstein | D::Grab | D::Tafel | D::Parkautomat | D::Ladesaeule | D::Bauschild => (true, 6_000.0),
        D::Muelleimer | D::Muelltonnen | D::Sonnenschirm | D::Waescheleine | D::Waeschespinne | D::Teppichstange | D::Schaukel | D::Rutsche | D::Zielscheibe | D::Blumenkuebel | D::Fass => (true, 3_000.0),
        D::Marktstand | D::Gewaechshaus | D::Holzstapel | D::Palettenstapel | D::Klettergeruest | D::Folientunnel => (false, 12_000.0),
        D::Bank | D::Fahrraeder | D::Gartenmoebel | D::Trampolin | D::Kompost | D::Hochbeet | D::Einkaufswagen | D::Zelt | D::Futterkrippe | D::Picknicktisch | D::Schranke | D::Baustoffe | D::Parkschranke | D::Liegen | D::Pflanztisch | D::Spielstand | D::Baustahl => (false, 4_000.0),
        _ => return None,
    })
}

/// solid, but a tank goes through it
fn gibt(a: Dingart) -> bool {
    matches!(a, Dingart::Wachhaus | Dingart::Prellbock | Dingart::Kiosk | Dingart::Zapfsaeule | Dingart::Tischtennis | Dingart::Toilettenhaus | Dingart::Steinpalette | Dingart::Schalholz) || crate::land_technik::gibt_nach(a)
}

/// how long a thing lies that falls over (m; as the picture draws them)
pub(crate) fn masthoehe(a: Dingart) -> f64 {
    match a {
        Dingart::Laterne => 7.6,
        Dingart::Fahnenmast => 9.0,
        Dingart::Baukran => 32.0,
        Dingart::Lichtmast | Dingart::Strommast | Dingart::Leitungsmast | Dingart::Oberleitungsmast => 9.0,
        Dingart::Signal => 6.0,
        Dingart::Litfasssaeule => 3.2,
        Dingart::Hochsitz => 4.5,
        Dingart::Haltestelle | Dingart::Wegkreuz => 2.8,
        _ => 1.5,
    }
}

/// what a vehicle ran over just now: how many trees, how many other things, what these cost it (J)
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Umgefahren {
    pub baeume: u32,
    pub dinge: u32,
    pub energie: f64,
}

/// the squares in which one looks for what stands in the fields (m: those of the picture's high seats)
const FLUR: f64 = 200.0;
const NULL: (f32, f32) = (landstrich::X0 - landstrich::RAND, landstrich::Z0 - landstrich::RAND);

/// what a thing of the fields costs who runs it over (J; 0: it lies there, one goes over it)
fn flur_haelt(a: Flurart) -> f64 {
    match a {
        // (posts and wire; tubes on two posts; half a ton of water in a tub; three hundredweight of straw)
        Flurart::Zaun => 2_500.0,
        Flurart::Tor => 9_000.0,
        Flurart::Raufe => 12_000.0,
        Flurart::Traenke => 18_000.0,
        Flurart::Hochsitz => 16_000.0,
        Flurart::Rundballen => 22_000.0,
        Flurart::Bienen => 3_000.0,
        Flurart::Scheuche => 300.0,
        Flurart::Lesehaufen => 0.0,
    }
}

/// what a section of a guard rail costs who breaks it (J): a car, a lorry at an angle does not have as much
const PLANKE: f64 = 330_000.0;
/// ... a heavy vehicle: it goes over it, the posts bend
const PLANKE_SCHWER: f64 = 90_000.0;

/// what was run over beside the region's roads (for the picture): sections of guard rails (edge, landstrich::wege::geraet::nummer) with the way they were
/// pushed; the metres beside carriageways somebody drove over (what stands on one lies there), with his way
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rand {
    pub planken: BTreeMap<(u32, u32), [i8; 2]>,
    pub meter: BTreeMap<(i32, i32), [i8; 2]>,
}

/// the metre a place lies in (Rand::meter)
pub fn meter(x: f32, z: f32) -> (i32, i32) {
    (landstrich::noise::floor_i(x), landstrich::noise::floor_i(z))
}

/// no more metres than this are kept
const METER: usize = 60_000;

impl Umgefahren {
    pub fn zahl(&self) -> u32 {
        self.baeume + self.dinge
    }
}

impl Korb {
    pub fn neu(l: &Landstrich, g: &Gelaende) -> Korb {
        let mut was = Vec::new();
        let mut hin = |x0: f32, z0: f32, x1: f32, z1: f32, s: Schluessel| {
            for k in kachel(z0 as f64)..=kachel(z1 as f64) {
                for i in kachel(x0 as f64)..=kachel(x1 as f64) {
                    was.push((nummer(i, k), s));
                }
            }
        };
        let strecke = |o: P, a: P, b: P, r: f32| (o.0 + a.0.min(b.0) - r, o.1 + a.1.min(b.1) - r, o.0 + a.0.max(b.0) + r, o.1 + a.1.max(b.1) + r);
        for (n, o) in l.orte.iter().enumerate() {
            let (n, m) = (n as u16, (o.x, o.z));
            for (q, h) in o.bestand.haeuser.iter().enumerate() {
                hin(m.0 + h.x - h.r, m.1 + h.z - h.r, m.0 + h.x + h.r, m.1 + h.z + h.r, (Sorte::Haus, n, q as u32, 0));
            }
            for (q, z) in o.bestand.zaeune.iter().enumerate().filter(|z| mauer_halb(z.1.art, z.1.hoch).is_some() || zaun_haelt(z.1).is_some()) {
                for (p, w) in z.punkte.windows(2).enumerate() {
                    let zahl = stuecke(z, p);
                    let an = |i: u32| { let t = i as f32 / zahl as f32; (w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t) };
                    for i in 0..zahl {
                        let (a, b, c, d) = strecke(m, an(i), an(i + 1), if z.art == Zaunart::Kaimauer { 2.6 } else { 0.8 });
                        hin(a, b, c, d, (Sorte::Zaun, n, q as u32, stueck(p, i)));
                    }
                }
            }
            for (q, d) in o.bestand.dinge.iter().enumerate() {
                if let Some(r) = ding_halb(d.art, d.wurf).map(|h| h[0].max(h[2])).or_else(|| autos::von_ding(o, d).map(|a| a.0.mass().halb[2])).or_else(|| ding_haelt(d.art).map(|_| 0.6)).or_else(|| umgelegt::ding_druck(d.art).map(|_| 0.6)) {
                    let r = r as f32;
                    hin(m.0 + d.x - r, m.1 + d.z - r, m.0 + d.x + r, m.1 + d.z + r, (Sorte::Ding, n, q as u32, 0));
                }
            }
            for (q, r) in o.bestand.rampen.iter().enumerate() {
                let e = 0.5 * r.lang + r.auf[0].max(r.auf[1]) + r.breit;
                hin(m.0 + r.x - e, m.1 + r.z - e, m.0 + r.x + e, m.1 + r.z + e, (Sorte::Rampe, n, q as u32, 0));
            }
            let fort = baeume_im_weg(&o.bestand);
            for (q, b) in o.bestand.baeume.iter().enumerate().filter(|b| !matches!(b.1.art, Baumart::Strauch | Baumart::Hasel) && fort.binary_search(&(b.0 as u32)).is_err()) {
                hin(m.0 + b.x, m.1 + b.z, m.0 + b.x, m.1 + b.z, (Sorte::Baum, n, q as u32, 0));
            }
        }
        // ---- the wood round the maps, as the picture has it (none in a road's way)
        let mut ferne = Vec::new();
        for b in &g.ferne {
            let (_, dick, hoch) = PFLANZEN[b.art as usize];
            for ost in [0.0, flugplatz::OST] {
                let s = Stamm { x: (b.ort.x + ost) as f32, z: b.ort.z as f32, r: (dick * b.gross) as f32, hoch: (hoch * b.gross) as f32, art: if b.art == 0 { Baumart::Kiefer } else { Baumart::Birke } };
                if l.netz.nah(s.x, s.z, 0.0) > 2.0 {
                    hin(s.x, s.z, s.x, s.z, (Sorte::Baum, FERNE, ferne.len() as u32, 0));
                    ferne.push(s);
                }
            }
        }
        // (the region's first, so their numbers are those of Landstrich::bruecken; then those in the places)
        let mut bruecken = l.bruecken().to_vec();
        bruecken.extend(l.ortsbruecken());
        // (a tunnel in pieces: each tile has those that touch it)
        let tunnel = l.netz.tunnel.clone();
        for (n, t) in tunnel.iter().enumerate() {
            for (q, w) in t.linie.windows(2).enumerate() {
                let (a, b, c, d) = strecke((0.0, 0.0), w[0].0, w[1].0, t.halb + 2.0);
                hin(a, b, c, d, (Sorte::Tunnel, 0, n as u32, q as u32));
            }
        }
        for (n, b) in bruecken.iter().enumerate() {
            // (all of it at once: whoever drives onto it sees its other end)
            let r = b.halb;
            let k = b.linie.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |k, p| [k[0].min(p.0 .0), k[1].min(p.0 .1), k[2].max(p.0 .0), k[3].max(p.0 .1)]);
            let mut da = BTreeSet::new();
            for w in b.linie.windows(2) {
                let (a, e) = (w[0].0, w[1].0);
                for j in kachel((a.1.min(e.1) - r) as f64)..=kachel((a.1.max(e.1) + r) as f64) {
                    for i in kachel((a.0.min(e.0) - r) as f64)..=kachel((a.0.max(e.0) + r) as f64) {
                        da.insert((i, j));
                    }
                }
            }
            if k[0] <= k[2] {
                was.extend(da.into_iter().map(|(i, j)| (nummer(i, j), (Sorte::Bruecke, 0, n as u32, 0))));
            }
        }
        was.sort_unstable();
        Korb { was, bruecken, tunnel, ferne }
    }

    fn auf(&self, i: i32, k: i32) -> impl Iterator<Item = Schluessel> + '_ {
        let n = nummer(i, k);
        let ab = self.was.partition_point(|w| w.0 < n);
        self.was[ab..].iter().take_while(move |w| w.0 == n).map(|w| w.1)
    }

    /// how many entries it has
    pub fn zahl(&self) -> usize {
        self.was.len()
    }
}

// ---- the bodies

/// a wing as a body: its walls and its roof in one (`null`: the building's floor, `tiefst`: so deep its walls go)
fn trakt(o: P, t: &Trakt, tiefst: f64, null: f64, v: &mut Vec<(Shape, Iso)>) {
    trakt_schlank(o, t, tiefst, null, 1.0, v);
}

/// a church tower's spire of eight sides on its square top (as the picture has it: haeuser/kirche.rs achteck): its foot that swings out, the spire, the four
/// corners that lean against it
fn turmhelm(o: P, t: &Trakt, null: f64, v: &mut Vec<(Shape, Iso)>) {
    let rot = Quat::from_axis_angle(Vec3::Y, physics::math::atan2(t.hin.0 as f64, t.hin.1 as f64));
    let (a, h) = (0.5 * t.breit as f64 + 0.42, t.dachhoch as f64);
    let ort = Iso::new(Vec3::new((o.0 + t.x) as f64, null + t.traufe() as f64, (o.1 + t.z) as f64), rot);
    let r = 1.0 / physics::math::sincos(core::f64::consts::PI / 8.0).1;
    // (corner i of the eight at such a breadth and height)
    let e = |i: usize, breit: f64, y: f64| { let (s, c) = sincos((i as f64 - 0.5) * core::f64::consts::TAU / 8.0); Vec3::new(r * s * a * breit, y, r * c * a * breit) };
    let mut dazu = |p: Vec<Vec3>| {
        if let Ok(s) = Shape::hull_from_points(&p) {
            v.push((s, ort));
        }
    };
    let knick = 0.055 * h;
    dazu((0..8).flat_map(|i| [e(i, 1.0, 0.02), e(i, 0.86, knick)]).collect());
    dazu((0..8).map(|i| e(i, 0.86, knick)).chain([Vec3::new(0.0, h, 0.0)]).collect());
    for (i, (x, z)) in [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)].into_iter().enumerate() {
        let g = 0.86 * (1.0 - (0.17 - 0.055) / 0.945) * a * 0.72;
        dazu(alloc::vec![Vec3::new(x * a, 0.02, z * a), e(2 * i + 1, 1.0, 0.02), e(2 * i + 2, 1.0, 0.02), Vec3::new(x * g, 0.17 * h, z * g), Vec3::new(x * 0.5 * g, 0.02, z * 0.5 * g)]);
    }
}

/// does a mansard roof run all round: both its ends stand free, as the picture finds it (haeuser/dach.rs rundum, wand.rs bauen)
fn mansarde_rundum(ort: &landstrich::orte::Ort, nr: usize, teile: &[Trakt], i: usize) -> bool {
    let t = &teile[i];
    let (la, lb) = if t.laengs { (t.breit, t.tief) } else { (t.tief, t.breit) };
    let zu = |q: &Trakt, p: P| { let (u, v) = q.innen(p.0, p.1); u.abs() < 0.5 * q.breit && v.abs() < 0.5 * q.tief && q.traufe() >= t.traufe() - 0.4 };
    let frei = |n: usize| {
        let w = landstrich::kirchenbau::wand(t, n);
        let k = if w.halb > 9.0 { 5 } else { 3 };
        let zahl = (0..k).filter(|j| {
            let p = w.ort((*j as f32 / (k - 1) as f32 - 0.5) * 1.8 * w.halb, 0.28);
            teile.iter().enumerate().any(|(j, q)| j != i && zu(q, p)) || ort.haeuser_bei(ort.x + p.0, ort.z + p.1).iter().any(|h| *h as usize != nr && ort.bestand.teile(&ort.bestand.haeuser[*h as usize]).iter().any(|q| zu(q, p)))
        }).count();
        2 * zahl < k
    };
    t.dach == Dachform::Mansarde && !t.hat(merkmal::RUND) && t.dachhoch >= 0.4 && la > 0.8 * lb && if t.laengs { frei(1) && frei(3) } else { frei(0) && frei(2) }
}

/// such a roof: steep to its break, flat above it, no gables
fn mansarddach(o: P, t: &Trakt, null: f64, v: &mut Vec<(Shape, Iso)>) {
    let rot = Quat::from_axis_angle(Vec3::Y, physics::math::atan2(t.hin.0 as f64, t.hin.1 as f64));
    let (br, ti, h) = (0.5 * t.breit as f64, 0.5 * t.tief as f64, t.dachhoch as f64);
    let (la, lb) = if t.laengs { (br, ti) } else { (ti, br) };
    let (a, b) = (la - 0.30 * lb, 0.70 * lb);
    let first = a - a.min(b);
    let ecken = |a: f64, b: f64, y: f64| [(-a, -b), (a, -b), (a, b), (-a, b)].map(|q| if t.laengs { Vec3::new(q.0, y, q.1) } else { Vec3::new(q.1, y, q.0) });
    let p: Vec<Vec3> = ecken(la, lb, 0.0).into_iter().chain(ecken(a, b, 0.68 * h)).chain(ecken(first, 0.0, h).into_iter().take(2)).collect();
    if let Ok(s) = Shape::hull_from_points(&p) {
        v.push((s, Iso::new(Vec3::new((o.0 + t.x) as f64, null + t.traufe() as f64, (o.1 + t.z) as f64), rot)));
    }
}

/// a dome, an onion on a tower: what is round about its middle, cut where its outline turns in again (landstrich::aufbau::tafeln::kuppel, as the sheets have it)
fn kuppeldach(o: P, t: &Trakt, null: f64, zug: &[[f32; 2]], seiten: usize, v: &mut Vec<(Shape, Iso)>) {
    let rot = Quat::from_axis_angle(Vec3::Y, physics::math::atan2(t.hin.0 as f64, t.hin.1 as f64));
    let ort = Iso::new(Vec3::new((o.0 + t.x) as f64, null, (o.1 + t.z) as f64), rot);
    // (corners as far outside of the round as its sides are inside)
    let k = 2.0 / (1.0 + physics::math::sincos(core::f64::consts::PI / seiten as f64).1);
    let ring = |q: [f32; 2]| (0..if q[0] < 0.01 { 1 } else { seiten }).map(move |i| { let (s, c) = sincos((i as f64 + 0.5) * core::f64::consts::TAU / seiten as f64); Vec3::new(q[0] as f64 * k * s, q[1] as f64, q[0] as f64 * k * c) });
    let mut ab = 0;
    for e in 1..zug.len() {
        let innen = e + 1 == zug.len() || { let (a, b, c) = (zug[e - 1], zug[e], zug[e + 1]); (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]) < -0.01 };
        if innen {
            let p: Vec<Vec3> = zug[ab..=e].iter().flat_map(|q| ring(*q)).collect();
            if let Ok(s) = Shape::hull_from_points(&p) {
                v.push((s, ort));
            }
            ab = e;
        }
    }
}

/// a works' roof of teeth from its front to its back, each with its panes to the back (haeuser/dach.rs)
fn sheddach(o: P, t: &Trakt, null: f64, v: &mut Vec<(Shape, Iso)>) {
    let rot = Quat::from_axis_angle(Vec3::Y, physics::math::atan2(t.hin.0 as f64, t.hin.1 as f64));
    let (a, b, h) = (0.5 * t.breit as f64, 0.5 * t.tief as f64, t.dachhoch as f64);
    let ort = Iso::new(Vec3::new((o.0 + t.x) as f64, null + t.traufe() as f64, (o.1 + t.z) as f64), rot);
    let zahl = ((t.tief / 7.0) as usize).max(1);
    let je = 2.0 * b / zahl as f64;
    for i in 0..zahl {
        let (vorn, hinten) = (b - i as f64 * je, b - (i + 1) as f64 * je);
        let p: Vec<Vec3> = [-a, a].into_iter().flat_map(|x| [Vec3::new(x, 0.0, vorn), Vec3::new(x, 0.0, hinten), Vec3::new(x, h, hinten + 0.12 * je)]).collect();
        if let Ok(s) = Shape::hull_from_points(&p) {
            v.push((s, ort));
        }
    }
}

/// a windmill grows narrower upwards
fn muehle(o: P, t: &Trakt, tiefst: f64, null: f64, v: &mut Vec<(Shape, Iso)>) {
    trakt_schlank(o, t, tiefst, null, if t.hat(merkmal::RUND) { 0.68 } else { 1.0 }, v);
}

/// a car park: below its first deck it stands back 1.2 m behind its columns, the decks reach out over that (as the picture has it: sonder.rs)
fn parkhaus(o: P, t: &Trakt, tiefst: f64, null: f64, v: &mut Vec<(Shape, Iso)>) {
    if t.hat(merkmal::RUND) || t.geschosse < 2 || t.ab > 0.0 || t.breit < 8.0 || t.tief < 8.0 {
        return trakt(o, t, tiefst, null, v);
    }
    let unten = t.hoch - 0.4;
    trakt(o, &Trakt { breit: t.breit - 2.4, tief: t.tief - 2.4, geschosse: 1, hoch: unten, dach: Dachform::Flach, ..*t }, tiefst, null, v);
    trakt(o, &Trakt { ab: unten, hoch: (t.traufe() - unten) / t.geschosse as f32, ..*t }, tiefst, null, v);
}

/// a crane at a quay as its picture has it (game2 haeuser/sonder.rs): four legs that lean, the portal on them, the cabin; one drives through under it.
/// Its jib hangs higher than anything drives
fn kran(o: P, t: &Trakt, tiefst: f64, null: f64, v: &mut Vec<(Shape, Iso)>) {
    let (hx, hz) = (t.hin.0 as f64, t.hin.1 as f64);
    let rot = Quat::from_axis_angle(Vec3::Y, physics::math::atan2(hx, hz));
    let m = Vec3::new((o.0 + t.x) as f64, 0.0, (o.1 + t.z) as f64);
    const HOCH: f64 = 9.0;
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let (u, k) = (Vec3::new(3.2 * x, tiefst, 3.2 * z), Vec3::new(1.9 * x, null + HOCH, 1.9 * z));
        let mitte = (u + k) * 0.5;
        let p: Vec<Vec3> = [u, k].into_iter().flat_map(|q| [(-0.3, -0.3), (0.3, -0.3), (0.3, 0.3), (-0.3, 0.3)].map(|e| q + Vec3::new(e.0, 0.0, e.1) - mitte)).collect();
        if let Ok(s) = Shape::hull_from_points(&p) {
            v.push((s, Iso::new(m + rot.rotate(mitte), rot)));
        }
    }
    for (b, u, h) in [(2.4, 0.0, 0.9), (2.0, 0.9, 3.2)] {
        v.push((Shape::cuboid(Vec3::new(b, 0.5 * h, b)), Iso::new(m + Vec3::new(0.0, null + HOCH + u + 0.5 * h, 0.0), rot)));
    }
}

/// `oben`: how broad it is at its eaves (times its foot)
fn trakt_schlank(o: P, t: &Trakt, tiefst: f64, null: f64, oben: f64, v: &mut Vec<(Shape, Iso)>) {
    let (hx, hz) = (t.hin.0 as f64, t.hin.1 as f64);
    // (its frame: +x along the front, +z where the front looks)
    let rot = Quat::from_axis_angle(Vec3::Y, physics::math::atan2(hx, hz));
    let (br, ti) = (0.5 * t.breit as f64, 0.5 * t.tief as f64);
    let fuss = if t.ab > 0.0 { null + t.ab as f64 } else { tiefst };
    let (traufe, first) = (null + t.traufe() as f64, null + t.first() as f64);
    if !(br > 0.05 && ti > 0.05 && traufe > fuss + 0.05) {
        return;
    }
    let m = Vec3::new((o.0 + t.x) as f64, 0.0, (o.1 + t.z) as f64);
    let rund = t.hat(merkmal::RUND);
    let dach = first - traufe;
    if !rund && (dach < 0.4 || matches!(t.dach, Dachform::Flach | Dachform::Ohne)) {
        v.push((Shape::cuboid(Vec3::new(br, 0.5 * (traufe - fuss), ti)), Iso::new(m + Vec3::new(0.0, 0.5 * (traufe + fuss), 0.0), rot)));
        return;
    }
    let y = |h: f64| h - fuss;
    let mut p: Vec<Vec3> = Vec::with_capacity(14);
    let ecken: Vec<(f64, f64)> = if rund {
        (0..10).map(|i| { let (s, c) = sincos(i as f64 * core::f64::consts::TAU / 10.0); (br * c, ti * s) }).collect()
    } else {
        alloc::vec![(-br, -ti), (br, -ti), (br, ti), (-br, ti)]
    };
    for &(x, z) in &ecken {
        p.push(Vec3::new(x, 0.0, z));
        p.push(Vec3::new(oben * x, y(traufe), oben * z));
    }
    if dach >= 0.4 {
        // (along the ridge, across it)
        let (la, lc) = if t.laengs { (oben * br, oben * ti) } else { (oben * ti, oben * br) };
        let mut hin = |a: f64, c: f64, h: f64| p.push(if t.laengs { Vec3::new(a, y(h), c) } else { Vec3::new(c, y(h), a) });
        match t.dach {
            Dachform::Zelt | Dachform::Kuppel => {
                if t.dach == Dachform::Kuppel {
                    for (a, c) in [(-0.7, -0.7), (0.7, -0.7), (0.7, 0.7), (-0.7, 0.7)] {
                        hin(a * la, c * lc, traufe + 0.6 * dach);
                    }
                }
                hin(0.0, 0.0, first);
            }
            _ if rund => hin(0.0, 0.0, first),
            Dachform::Walm => [-1.0, 1.0].into_iter().for_each(|s| hin(s * (la - lc).max(0.0), 0.0, first)),
            Dachform::Krueppelwalm => [-1.0, 1.0].into_iter().for_each(|s| hin(s * (la - 0.3 * lc).max(0.0), 0.0, first)),
            Dachform::Pult => {
                // (the front is the low side)
                p.push(Vec3::new(-br, y(first), -ti));
                p.push(Vec3::new(br, y(first), -ti));
            }
            Dachform::Mansarde => {
                for (s, c) in [(-1.0, -0.72), (1.0, -0.72), (1.0, 0.72), (-1.0, 0.72)] {
                    hin(s * la, c * lc, traufe + 0.72 * dach);
                }
                [-1.0, 1.0].into_iter().for_each(|s| hin(s * la, 0.0, first));
            }
            Dachform::Tonne => {
                // (the corners of the picture's arch: game2 bild_land/haeuser/dach.rs giebel)
                for (c, h) in [(0.94, 0.34), (0.77, 0.64), (0.50, 0.866)] {
                    for (s, q) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                        hin(s * la, q * c * lc, traufe + h * dach);
                    }
                }
                [-1.0, 1.0].into_iter().for_each(|s| hin(s * la, 0.0, first));
            }
            Dachform::Shed => {
                for (a, c) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    hin(a * la, c * lc, traufe + 0.7 * dach);
                }
            }
            _ => [-1.0, 1.0].into_iter().for_each(|s| hin(s * la, 0.0, first)),
        }
    }
    if let Ok(s) = Shape::hull_from_points(&p) {
        v.push((s, Iso::new(m + Vec3::new(0.0, fuss, 0.0), rot)));
    }
}

/// a house that is being built (landstrich::rohbau, as the picture has it): its ground slab, its walls as high as they are, its slabs and columns, the
/// scaffold's posts and boards; under a new roof it is solid
fn rohbau(o: P, t: &Trakt, s: landstrich::rohbau::Stand, wurf: u32, tiefst: f64, null: f64, v: &mut Vec<(Shape, Iso)>) {
    use landstrich::rohbau::{self as plan, Stand, DECKE, DICK};
    let rot = Quat::from_axis_angle(Vec3::Y, physics::math::atan2(t.hin.0 as f64, t.hin.1 as f64));
    let m = Vec3::new((o.0 + t.x) as f64, 0.0, (o.1 + t.z) as f64);
    let (a, b) = (0.5 * t.breit as f64, 0.5 * t.tief as f64);
    let mut kasten = |x: f64, z: f64, halb: [f64; 2], y0: f64, y1: f64| {
        if y1 - y0 > 0.02 {
            v.push((Shape::cuboid(Vec3::new(halb[0], 0.5 * (y1 - y0), halb[1])), Iso::new(m + Vec3::new(0.0, 0.5 * (y0 + y1), 0.0) + rot.rotate(Vec3::new(x, 0.0, z)), rot)));
        }
    };
    kasten(0.0, 0.0, [a + 0.12, b + 0.12], tiefst, null);
    for h in plan::decken(t, s) {
        kasten(0.0, 0.0, [a, b], null + (h - DECKE) as f64, null + h as f64);
    }
    for (p, y0, y1, dick) in plan::stuetzen(t, s) {
        // (a prop falls over: only columns)
        if dick {
            // (the plan's frame: its first number runs along the front the other way than the body's x)
            kasten(-p.0 as f64, p.1 as f64, [0.18, 0.18], null + y0 as f64, null + y1 as f64);
        }
    }
    let auf = plan::geruest(wurf, t, s);
    let waende = plan::waende(wurf, t, s);
    for (n, w) in waende.iter().enumerate() {
        let r = Quat::from_axis_angle(Vec3::Y, physics::math::atan2(w.wand.aus.0 as f64, w.wand.aus.1 as f64));
        let mut an = |x: f32, tief: f32, halb: [f64; 2], y0: f64, y1: f64| {
            let p = w.wand.ort(x, tief);
            if y1 - y0 > 0.02 {
                v.push((Shape::cuboid(Vec3::new(halb[0], 0.5 * (y1 - y0), halb[1])), Iso::new(Vec3::new((o.0 + p.0) as f64, 0.5 * (y0 + y1), (o.1 + p.1) as f64), r)));
            }
        };
        if s != Stand::Skelett {
            for k in w.kloetze() {
                an(0.5 * (k[0] + k[1]), -0.5 * DICK, [0.5 * (k[1] - k[0]) as f64, 0.5 * DICK as f64], null, null + k[2] as f64);
            }
        }
        if auf[n] > 0.0 {
            geruest(o, &w.wand, auf[n], tiefst.max(null - 1.4), null, v);
        }
    }
}

/// a scaffold before a wall: its posts, its decks
fn geruest(o: P, w: &landstrich::kirchenbau::Wand, auf: f32, fuss: f64, null: f64, v: &mut Vec<(Shape, Iso)>) {
    use landstrich::rohbau::GERUEST;
    let r = Quat::from_axis_angle(Vec3::Y, physics::math::atan2(w.aus.0 as f64, w.aus.1 as f64));
    let mut an = |x: f32, tief: f32, halb: [f64; 2], y0: f64, y1: f64| {
        let p = w.ort(x, tief);
        v.push((Shape::cuboid(Vec3::new(halb[0], 0.5 * (y1 - y0), halb[1])), Iso::new(Vec3::new((o.0 + p.0) as f64, 0.5 * (y0 + y1), (o.1 + p.1) as f64), r)));
    };
    let l = w.halb;
    let bis = null + auf as f64;
    let zahl = ((2.0 * l / GERUEST[3]) as usize).max(1);
    for i in 0..=zahl {
        for (b, h) in [(GERUEST[0], 0.0), (GERUEST[0] + GERUEST[1], 1.0)] {
            an(-l + 2.0 * l * i as f32 / zahl as f32, b, [0.03, 0.03], fuss, bis + h);
        }
    }
    for k in 1..=(auf / GERUEST[2] + 0.5) as i32 {
        let y = null + (k as f32 * GERUEST[2]) as f64;
        an(0.0, GERUEST[0] + 0.5 * GERUEST[1], [l as f64, 0.5 * GERUEST[1] as f64], y, y + 0.05);
    }
}

/// what still stands of a wing (landstrich::ruinen, as the picture has it): boxes along each of its walls, its rubble
fn mauerreste(o: P, h: &landstrich::typen::Haus, teile: &[Trakt], i: usize, tiefst: f64, null: f64, v: &mut Vec<(Shape, Iso)>) {
    let t = &teile[i];
    let r = landstrich::ruinen::rest(h, teile, i);
    let dick = 0.5 * landstrich::ruinen::DICK as f64;
    for s in &r.seiten {
        let rot = Quat::from_axis_angle(Vec3::Y, physics::math::atan2(s.wand.aus.0 as f64, s.wand.aus.1 as f64));
        for k in s.kloetze() {
            let p = s.wand.ort(0.5 * (k[0] + k[1]), -(dick as f32));
            let hoch = 0.5 * (null + k[2] as f64 - tiefst);
            v.push((Shape::cuboid(Vec3::new(0.5 * (k[1] - k[0]) as f64, hoch, dick)), Iso::new(Vec3::new((o.0 + p.0) as f64, tiefst + hoch, (o.1 + p.1) as f64), rot)));
        }
    }
    for h in landstrich::ruinen::haufen(t, &r) {
        let m = Vec3::new((o.0 + h.m.0) as f64, null, (o.1 + h.m.1) as f64);
        let ring = |k: f64, y: f64| -> Vec<Vec3> { (0..8).map(|i| { let (s, c) = sincos(i as f64 * core::f64::consts::TAU / 8.0); let (a, b) = (k * c * h.halb[0] as f64, k * s * h.halb[1] as f64); Vec3::new(h.u.0 as f64 * a - h.u.1 as f64 * b, y, h.u.1 as f64 * a + h.u.0 as f64 * b) }).collect() };
        if let Ok(s) = Shape::hull_from_points(&[ring(0.95, -0.6), ring(0.45, 0.72 * h.hoch as f64), ring(0.15, 0.95 * h.hoch as f64)].concat()) {
            v.push((s, Iso::at(m)));
        }
    }
}

/// what stands before a church's walls and carries their vaults (landstrich::kirchenbau, as the picture has them): a pier each, thinner towards its top;
/// over an aisle's roof the arch from it to the nave
fn strebepfeiler(o: P, teile: &[Trakt], tiefst: f64, null: f64, v: &mut Vec<(Shape, Iso)>) {
    for i in (0..teile.len()).filter(|i| !teile[*i].hat(merkmal::ZERSTOERT)) {
        for p in landstrich::kirchenbau::pfeiler(teile, i) {
            let rot = Quat::from_axis_angle(Vec3::Y, physics::math::atan2(p.hin.0 as f64, p.hin.1 as f64));
            let m = Vec3::new((o.0 + p.ort.0) as f64, tiefst, (o.1 + p.ort.1) as f64);
            let (a, b, h) = (p.halb as f64, p.vor as f64, null + p.hoch as f64 - tiefst);
            // (its foot, its head: a hand into the wall, half as deep)
            let quer = |z: [f64; 2], y: f64| [(-a, z[0]), (a, z[0]), (a, z[1]), (-a, z[1])].map(|q| Vec3::new(q.0, y, q.1));
            let e: Vec<Vec3> = [quer([-0.1, b], 0.0), quer([-0.1, b], 0.45 * h), quer([-0.1, 0.55 * b], h)].concat();
            if let Ok(s) = Shape::hull_from_points(&e) {
                v.push((s, Iso::new(m, rot)));
            }
            if let Some(auf) = p.bogen {
                let (t, auf) = (teile[i].tief as f64, null + auf as f64 - tiefst);
                let a = 0.55 * a;
                let e: Vec<Vec3> = [(0.0, h - 1.6), (0.0, h), (-t, auf - 0.6), (-t, auf + 0.4)].iter().flat_map(|&(z, y)| [Vec3::new(-a, y, z), Vec3::new(a, y, z)]).collect();
                if let Ok(s) = Shape::hull_from_points(&e) {
                    v.push((s, Iso::new(m, rot)));
                }
            }
        }
    }
}

/// a stadium's stand as the picture has it (game2 bild_land/haeuser/sonder.rs): its rows rise from the pitch to the wall behind, a roof leans over them
fn tribuene(o: P, t: &Trakt, tiefst: f64, null: f64, v: &mut Vec<(Shape, Iso)>) {
    let rot = Quat::from_axis_angle(Vec3::Y, physics::math::atan2(t.hin.0 as f64, t.hin.1 as f64));
    let (a, b, h) = (0.5 * t.breit as f64, 0.5 * t.tief as f64, t.traufe() as f64);
    let iso = Iso::new(Vec3::new((o.0 + t.x) as f64, null, (o.1 + t.z) as f64), rot);
    let u = tiefst - null;
    let quer = |p: &[(f64, f64)]| -> Vec<Vec3> { p.iter().flat_map(|&(z, y)| [Vec3::new(-a, y, z), Vec3::new(a, y, z)]).collect() };
    for p in [quer(&[(b, u), (b, 1.0), (-0.72 * b, h - 1.6), (-b, h), (-b, u)]), quer(&[(-b, h + 3.3), (-b, h + 3.5), (0.55 * b, h + 4.9), (0.55 * b, h + 5.1)])] {
        if let Ok(s) = Shape::hull_from_points(&p) {
            v.push((s, iso));
        }
    }
}

/// a deck between two of its cross sections: the surface, so thick; two centimetres longer at both ends, so that no ray falls through the joint
/// between two of them
fn deck(a: [Vec3; 2], b: [Vec3; 2], dick: f64, v: &mut Vec<(Shape, Iso)>) {
    let w = (b[0] + b[1] - a[0] - a[1]).normalize_or_zero() * 0.02;
    let (a, b) = (a.map(|p| p - w), b.map(|p| p + w));
    let m = (a[0] + a[1] + b[0] + b[1]) * 0.25;
    let u = Vec3::new(0.0, -dick, 0.0);
    let p: Vec<Vec3> = [a[0], a[1], b[0], b[1]].into_iter().flat_map(|q| [q - m, q + u - m]).collect();
    if let Ok(s) = Shape::hull_from_points(&p) {
        v.push((s, Iso::at(m)));
    }
}

/// how thick a bridge's deck is; the walls or rails along its sides: how thick, how high over the way (m; a railway's has none)
pub const DECK: f64 = landstrich::bruecken::DECK as f64;
pub const BRUESTUNG: [f64; 2] = [landstrich::bruecken::BRUESTUNG[0] as f64, landstrich::bruecken::BRUESTUNG[1] as f64];

/// a parapet's body is so high over the way (m): a hand more than one sees of it, or the hull of a lorry on its springs passes over it and only its wheels meet it
const BRUST_FEST: f64 = 1.15;
/// so far from a bridge's end it has its full thickness (m; a short bridge's: a part of its length), so far beside the deck its inner face begins there: a tank that
/// comes to it round a bend, half a metre too far aside, slides along it onto the deck
const BRUST_KEIL: f64 = 3.4;
const BRUST_AUS: f64 = 0.55;

/// a piece of a bridge between two of its cross sections: the deck, along both its sides the parapets
/// (`waende`: how thick its left and its right one is at both its ends, a share; below 0: there is none).  Where one begins, at a bridge's end, beside a gap, its body
/// is as high as further on, but thin, its inner face slanting outwards, to half a metre beside the deck: a hull that comes to it is led in.  (With a low end it
/// climbed as on a ramp and hung there)
fn bruecke_stueck(a: [Vec3; 2], b: [Vec3; 2], waende: Option<[[f64; 2]; 2]>, v: &mut Vec<(Shape, Iso)>, bruest: &mut Vec<usize>) {
    deck(a, b, DECK, v);
    let Some(h) = waende else { return };
    for s in 0..2 {
        if h[s][0].max(h[s][1]) < 0.0 {
            continue;
        }
        let an = |q: [Vec3; 2], k: f64| {
            let d = q[1 - s] - q[s];
            let o = Vec3::new(0.0, BRUST_FEST, 0.0);
            let (k, d) = (clamp(k, 0.0, 1.0), d * (1.0 / d.length().max(1.0)));
            let a = q[s] + o - d * (BRUST_AUS * (1.0 - k));
            [a, a + d * (BRUESTUNG[0] * (0.10 + 0.90 * k))]
        };
        bruest.push(v.len());
        deck(an(a, h[s][0]), an(b, h[s][1]), BRUST_FEST + 0.3, v);
    }
}

/// (`bruest`: which of them are its parapets)
fn bruecke(land: Land, b: &Bruecke, luecke: Option<[f32; 2]>, v: &mut Vec<(Shape, Iso)>, bruest: &mut Vec<usize>) {
    let n = b.linie.len();
    let p = |i: usize| Vec3::new(b.linie[i].0 .0 as f64, b.linie[i].1 as f64, b.linie[i].0 .1 as f64);
    // ---- the cross section at each point, so that the pieces meet
    let halb = b.halb as f64;
    let quer = |i: usize| {
        let d = p((i + 1).min(n - 1)) - p(i.saturating_sub(1));
        let l = sqrt(d.x * d.x + d.z * d.z).max(1e-6);
        Vec3::new(-d.z / l, 0.0, d.x / l)
    };
    let schnitt = |i: usize| { let q = quer(i) * halb; [p(i) - q, p(i) + q] };
    let zwischen = |a: [Vec3; 2], b: [Vec3; 2], t: f64| [a[0].lerp(b[0], t), a[1].lerp(b[1], t)];
    let mut weit = 0.0;
    let mut orte = Vec::with_capacity(n);
    for i in 0..n {
        orte.push(weit);
        if i + 1 < n {
            let d = p(i + 1) - p(i);
            weit += sqrt(d.x * d.x + d.z * d.z);
        }
    }
    let luecke = luecke.map(|l| [l[0] as f64, l[1] as f64]);
    let waende = b.klasse.strasse();
    let br = b;
    let mut knicke: Vec<f64> = if waende { b.brustknicke(weit as f32).into_iter().map(|s| s as f64).collect() } else { Vec::new() };
    let keil = BRUST_KEIL.min(0.4 * weit).max(0.5);
    if waende && weit > 3.0 {
        knicke.extend([keil, weit - keil]);
    }
    knicke.sort_unstable_by(f64::total_cmp);
    for i in 0..n.saturating_sub(1) {
        let (a, b, wa, wb) = (schnitt(i), schnitt(i + 1), orte[i], orte[i + 1]);
        let l = wb - wa;
        if l < 0.02 {
            continue;
        }
        // (its walls come up behind its ends: a section where they are up)
        let mut teile = |v: &mut Vec<(Shape, Iso)>, von: f64, bis: f64| {
            let mut s = alloc::vec![von];
            s.extend(knicke.iter().copied().filter(|s| *s > von + 0.1 && *s < bis - 0.1));
            s.push(bis);
            for t in s.windows(2) {
                let q = |s: f64| zwischen(a, b, ((s - wa) / l).clamp(0.0, 1.0));
                // (its left side first: schnitt)
                let h = |seite: usize| [t[0], t[1]].map(|s| {
                    let hoch = br.brust(s as f32, weit as f32, seite) as f64;
                    // (none of it where another way joins; it comes up again beside that)
                    if hoch < 0.02 { -1.0 } else { (s.min(weit - s) / keil).min(if hoch < 0.2 { hoch } else { 1.0 }) }
                });
                bruecke_stueck(q(t[0]), q(t[1]), waende.then(|| [h(1), h(0)]), v, bruest);
            }
        };
        let Some([g0, g1]) = luecke else {
            teile(v, wa, wb);
            continue;
        };
        // (what is left of this piece before the gap and behind it)
        if g0 > wa + 0.1 {
            teile(v, wa, g0.min(wb));
        }
        if g1 < wb - 0.1 {
            teile(v, g1.max(wa), wb);
        }
    }
    // ---- all else that is solid of it: piers, bearings, trusses, pylons, what fell into the river (as the picture draws them: landstrich::bruecken)
    let b = Bruecke { luecke: luecke.map(|l| [l[0] as f32, l[1] as f32]), ..b.clone() };
    let teile: Vec<Kasten> = b.koerper(&|x, z| fern(Some(land), x as f64, z as f64) as f32).into_iter().filter(|k| !matches!(k.was, Teil::Fahrbahn | Teil::Bruestung)).collect();
    bloecke(&teile, v);
}

/// blocks of landstrich::bruecken as shapes
fn bloecke(k: &[Kasten], v: &mut Vec<(Shape, Iso)>) {
    let m = |v: [f32; 3]| Vec3::new(v[0] as f64, v[1] as f64, v[2] as f64);
    v.extend(k.iter().map(|k| (Shape::cuboid(m(k.halb)), Iso::new(m(k.mitte), drehung(k.achsen.map(m))))));
}

/// the turn that lays x, y and z along three ways (units, square to each other, right-handed)
pub(crate) fn drehung([x, y, z]: [Vec3; 3]) -> Quat {
    let t = x.x + y.y + z.z;
    let q = if t > 0.0 {
        let s = 2.0 * sqrt(t + 1.0);
        [(y.z - z.y) / s, (z.x - x.z) / s, (x.y - y.x) / s, 0.25 * s]
    } else if x.x > y.y && x.x > z.z {
        let s = 2.0 * sqrt(1.0 + x.x - y.y - z.z);
        [0.25 * s, (y.x + x.y) / s, (z.x + x.z) / s, (y.z - z.y) / s]
    } else if y.y > z.z {
        let s = 2.0 * sqrt(1.0 + y.y - x.x - z.z);
        [(y.x + x.y) / s, 0.25 * s, (z.y + y.z) / s, (z.x - x.z) / s]
    } else {
        let s = 2.0 * sqrt(1.0 + z.z - x.x - y.y);
        [(z.x + x.z) / s, (z.y + y.z) / s, 0.25 * s, (x.y - y.x) / s]
    };
    Quat::new(q[0], q[1], q[2], q[3]).normalize()
}

/// a tunnel: how high its ceiling is over its floor (roads, railways), how thick ceiling and walls are (m)
pub const TUNNELHOCH: [f64; 2] = [landstrich::bruecken::TUNNELHOCH[0] as f64, landstrich::bruecken::TUNNELHOCH[1] as f64];
const TUNNELWAND: f64 = landstrich::bruecken::TUNNELWAND as f64;

/// a tunnel's piece q as bodies: its floor, its ceiling, the walls beside it
fn tunnel(netz: &landstrich::netz::Netz, nr: usize, q: usize, v: &mut Vec<(Shape, Iso)>) {
    let t = &netz.tunnel[nr];
    let n = t.linie.len();
    let p = |i: usize| Vec3::new(t.linie[i].0 .0 as f64, t.linie[i].1 as f64, t.linie[i].0 .1 as f64);
    let schnitt = |i: usize, a: f64, b: f64, h: f64| {
        let d = p((i + 1).min(n - 1)) - p(i.saturating_sub(1));
        let l = sqrt(d.x * d.x + d.z * d.z).max(1e-6);
        let (r, o) = (Vec3::new(-d.z / l, 0.0, d.x / l), p(i) + Vec3::new(0.0, h, 0.0));
        [o + r * a, o + r * b]
    };
    let halb = t.halb as f64;
    let hoch = TUNNELHOCH[usize::from(!t.klasse.strasse())];
    // (its floor reaches a little out of its mouths: the ground's cells there are cut out whole)
    let vor = |i: usize, j: usize, mund: bool| { let d = p(i) - p(j); schnitt(i, -halb - TUNNELWAND, halb + TUNNELWAND, 0.0).map(|q| if mund { q + d * (1.5 / d.length().max(1e-6)) } else { q }) };
    deck(vor(q, q + 1, q == 0 && t.anfang), vor(q + 1, q, q + 2 == n && t.ende), DECK, v);
    let mut teil = |a: f64, b: f64, h: f64, dick: f64| deck(schnitt(q, a, b, h), schnitt(q + 1, a, b, h), dick, v);
    teil(-halb - TUNNELWAND, halb + TUNNELWAND, hoch + TUNNELWAND, TUNNELWAND);
    if !t.offen {
        teil(-halb - TUNNELWAND, -halb, hoch, hoch);
        teil(halb, halb + TUNNELWAND, hoch, hoch);
        return;
    }
    // (in short pieces, none where another tunnel's hollow is, or another way)
    for (a, b) in [(-halb - TUNNELWAND, -halb), (halb, halb + TUNNELWAND)] {
        let (von, bis) = (schnitt(q, a, b, hoch), schnitt(q + 1, a, b, hoch));
        let n = ((bis[0] - von[0]).length() / 2.0) as usize + 1;
        for i in 0..n {
            let an = |f: f64| [0, 1].map(|k| von[k] + (bis[k] - von[k]) * f);
            let (u, o) = (an(i as f64 / n as f64), an((i + 1) as f64 / n as f64));
            let m = (u[0] + u[1] + o[0] + o[1]) * 0.25;
            if !netz.ohne_wand(nr, (m.x as f32, m.z as f32), (m.y - hoch + 1.0) as f32) {
                deck(u, o, hoch, v);
            }
        }
    }
}

/// the land's surface goes through a tunnel there (at its mouths: between its floor and the top of its ceiling): no ground in that place
pub fn loch(t: &Tunnel, q: usize, x: f64, z: f64, tief: f64, hoch: f64) -> bool {
    let (a, b) = (t.linie[q], t.linie[q + 1]);
    let l = landstrich::lot(x as f32, z as f32, a.0 .0, a.0 .1, b.0 .0, b.0 .1);
    // (out of its mouth its floor goes on as it leans: the road there does)
    let (ex, ez) = ((b.0 .0 - a.0 .0) as f64, (b.0 .1 - a.0 .1) as f64);
    let s = ((x - a.0 .0 as f64) * ex + (z - a.0 .1 as f64) * ez) / (ex * ex + ez * ez).max(1e-6);
    let y = a.1 as f64 + (b.1 - a.1) as f64 * s;
    // (a piece further in does not reach out of the mouth, however broad the tunnel is)
    let lang = sqrt(ex * ex + ez * ez);
    if s * lang < -1.5 && !(q == 0 && t.anfang) || (s - 1.0) * lang > 1.5 && !(q + 2 == t.linie.len() && t.ende) {
        return false;
    }
    // (before its mouth lies the road; what stands up there is the hill, cut open for it)
    if hoch < y + 0.8 && (q == 0 && t.anfang && l[1] <= 0.0 || q + 2 == t.linie.len() && t.ende && l[1] >= 1.0) {
        return false;
    }
    let r = t.halb + 0.45;
    l[0] < r * r && hoch > y + 0.03 && tief < y + TUNNELHOCH[usize::from(!t.klasse.strasse())] + TUNNELWAND - 0.1
}

/// what stands at a building beside its walls: scaffolds, buttresses, a gate's arch, columns, arcades
fn beiwerk(land: Land, (a, n): (u16, u32), v: &mut Vec<(Shape, Iso)>) {
    let o = &land.0.orte[a as usize];
    let h = &o.bestand.haeuser[n as usize];
    let teile = o.bestand.teile(h);
    let [lo, hi] = crate::zerstoerung::werk::hausgrund(land, (a, n));
    for t in teile {
        let ganz = !t.hat(merkmal::ZERSTOERT) && t.dach != Dachform::Ohne;
        if h.art == Hausart::Kran || t.hat(merkmal::ZERSTOERT) || landstrich::rohbau::Stand::von(h.art, t).is_some() || !ganz && landstrich::ruinen::steht_offen(h.art, t) {
            continue;
        }
        for (k, auf) in landstrich::rohbau::geruest_am_haus(t).into_iter().enumerate().filter(|a| a.1 > 0.0) {
            geruest((o.x, o.z), &landstrich::kirchenbau::wand(t, k), auf, lo, hi, v);
        }
    }
    if matches!(h.art, Hausart::Kirche | Hausart::Kapelle | Hausart::Kloster) {
        strebepfeiler((o.x, o.z), teile, lo, hi, v);
    }
    // ---- a gate's arch, columns, arcades (landstrich::vorbau, as the picture has them)
    let tor = landstrich::vorbau::torbogen(h.art, teile).map(|b| b.kloetze()).unwrap_or_default();
    let davor = (0..teile.len()).filter_map(|i| landstrich::vorbau::vorbau(h.art, teile, i)).flat_map(|x| x.kloetze());
    for k in tor.into_iter().chain(davor) {
        let rot = Quat::from_axis_angle(Vec3::Y, physics::math::atan2(-k.u.1 as f64, k.u.0 as f64));
        let y = [hi + k.y[0] as f64, hi + k.y[1] as f64];
        v.push((Shape::cuboid(Vec3::new(k.halb[0] as f64, 0.5 * (y[1] - y[0]), k.halb[1] as f64)), Iso::new(Vec3::new((o.x + k.m.0) as f64, 0.5 * (y[0] + y[1]), (o.z + k.m.1) as f64), rot)));
    }
}

/// does a hull (its middle, how it lies, how far it reaches to its sides, up, ahead) come to what stands before a building's walls: a scaffold, a buttress, a column
pub(crate) fn beiwerk_an(land: Land, nr: (u16, u32), huelle: &Iso, weit: [f64; 3]) -> bool {
    let o = &land.0.orte[nr.0 as usize];
    let h = &o.bestand.haeuser[nr.1 as usize];
    let teile = o.bestand.teile(h);
    if !matches!(h.art, Hausart::Kirche | Hausart::Kapelle | Hausart::Kloster | Hausart::Stadttor) && !teile.iter().any(|t| t.farbe >> 4 >= 9 || t.hat(merkmal::ARKADE)) {
        return false;
    }
    let [lo, hi] = crate::zerstoerung::werk::hausgrund(land, nr);
    let mut v = Vec::new();
    for t in teile {
        if let Some(s) = landstrich::rohbau::Stand::von(h.art, t) {
            for (n, auf) in landstrich::rohbau::geruest(h.wurf, t, s).into_iter().enumerate().filter(|a| a.1 > 0.0) {
                geruest((o.x, o.z), &landstrich::kirchenbau::wand(t, n), auf, lo, hi, &mut v);
            }
        }
    }
    beiwerk(land, nr, &mut v);
    let achsen = [Vec3::X, Vec3::Y, Vec3::new(0.0, 0.0, 1.0)].map(|a| huelle.rot.rotate(a));
    v.iter().any(|(s, iso)| {
        // (the nearest place of its box to the hull's middle)
        let b = s.aabb(&Iso::IDENTITY);
        let p = iso.inverse_transform_point(huelle.pos);
        let d = iso.transform_point(Vec3::new(p.x.clamp(b.min.x, b.max.x), p.y.clamp(b.min.y, b.max.y), p.z.clamp(b.min.z, b.max.z))) - huelle.pos;
        (0..3).all(|k| d.dot(achsen[k]).abs() < weit[k])
    })
}

/// what a thing is made of, as solid shapes (`gesprengt`: a bridge blown up in this game: where its deck is gone)
fn formen(land: Land, korb: &Korb, s: Schluessel, gesprengt: Option<[f32; 2]>, bruest: &mut Vec<usize>) -> Vec<(Shape, Iso)> {
    let mut v = Vec::new();
    let l = land.0;
    let boden = |x: f32, z: f32| fern(Some(land), x as f64, z as f64);
    let (_, a, n, q) = s;
    match s.0 {
        Sorte::Haus => {
            let o = &l.orte[a as usize];
            let teile = o.bestand.teile(&o.bestand.haeuser[n as usize]);
            // (one ground for all its wings, as the picture has it)
            let (mut lo, mut hi) = (f64::MAX, f64::MIN);
            for t in teile {
                for (p, q) in [(0.0, 0.0), (1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                    let e = t.ecke(p, q);
                    let y = boden(o.x + e.0, o.z + e.1);
                    (lo, hi) = (lo.min(y), hi.max(y));
                }
            }
            let form: fn(P, &Trakt, f64, f64, &mut Vec<(Shape, Iso)>) = match o.bestand.haeuser[n as usize].art {
                Hausart::Stadion => tribuene,
                Hausart::Windmuehle => muehle,
                Hausart::Kran => kran,
                Hausart::Parkhaus => parkhaus,
                _ => trakt,
            };
            // (a crane's second wing is its jib, high over all)
            let zahl = if o.bestand.haeuser[n as usize].art == Hausart::Kran { 1 } else { usize::MAX };
            for (i, t) in teile.iter().enumerate().take(zahl) {
                let ganz = !t.hat(merkmal::ZERSTOERT) && t.dach != Dachform::Ohne;
                if let Some(s) = landstrich::rohbau::Stand::von(o.bestand.haeuser[n as usize].art, t).filter(|_| !t.hat(merkmal::ZERSTOERT)) {
                    rohbau((o.x, o.z), t, s, o.bestand.haeuser[n as usize].wurf, lo - 0.6, hi + 0.15, &mut v);
                } else if !ganz && landstrich::ruinen::steht_offen(o.bestand.haeuser[n as usize].art, t) {
                    mauerreste((o.x, o.z), &o.bestand.haeuser[n as usize], teile, i, lo - 0.6, hi + 0.15, &mut v);
                } else if ganz || !t.hat(merkmal::ZERSTOERT) {
                    let haus = &o.bestand.haeuser[n as usize];
                    let helm = matches!(haus.art, Hausart::Kirche | Hausart::Kapelle) && landstrich::kirchenbau::teil(teile, i) == landstrich::kirchenbau::Teil::Turm && landstrich::kirchenbau::helm(t) == landstrich::kirchenbau::Helm::Achteck;
                    let zaehne = t.dach == Dachform::Shed && t.dachhoch >= 0.4 && !t.hat(merkmal::RUND);
                    let rundum = mansarde_rundum(o, n as usize, teile, i);
                    if let Some((zug, seiten)) = landstrich::aufbau::tafeln::kuppel(haus, teile, i) {
                        form((o.x, o.z), &Trakt { dach: Dachform::Flach, dachhoch: 0.0, ..*t }, lo - 0.6, hi + 0.15, &mut v);
                        kuppeldach((o.x, o.z), t, hi + 0.15, &zug, seiten, &mut v);
                    } else if helm || zaehne || rundum {
                        // (its walls, then its roof as it is)
                        form((o.x, o.z), &Trakt { dach: Dachform::Flach, ..*t }, lo - 0.6, hi + 0.15, &mut v);
                        let dach = if helm { turmhelm } else if zaehne { sheddach } else { mansarddach };
                        dach((o.x, o.z), t, hi + 0.15, &mut v);
                    } else {
                        form((o.x, o.z), t, lo - 0.6, hi + 0.15, &mut v);
                    }
                }
            }
            beiwerk(land, (a, n), &mut v);
            let mut f = hohl::Formen::default();
            hohl::davor(land, (a, n), &mut f);
            v.extend(f.v);
        }
        Sorte::Zaun => {
            let o = &l.orte[a as usize];
            let z = &o.bestand.zaeune[n as usize];
            // (the piece of its stretch)
            let (p, e) = {
                let (p, i) = ((q >> 8) as usize, q & 255);
                let (a, b, zahl) = (z.punkte[p], z.punkte[p + 1], stuecke(z, p));
                let an = |i: u32| { let t = i as f32 / zahl as f32; (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t) };
                (an(i), an(i + 1))
            };
            let (dx, dz) = ((e.0 - p.0) as f64, (e.1 - p.1) as f64);
            let lang = sqrt(dx * dx + dz * dz);
            if let Some(halb) = mauer_halb(z.art, z.hoch).filter(|_| lang > 0.05) {
                // (it follows the ground, a point every 6 m as in the picture: game2 bild_land/haeuser)
                let zahl = (lang / 6.0) as i32 + 1;
                let quer = Vec3::new(-dz / lang, 0.0, dx / lang) * halb;
                // (a quay's block stands out over the water: landstrich::kai)
                let [land, see] = landstrich::kai::BLOCK.map(|v| v as f64);
                let hinaus = if z.art == Zaunart::Kaimauer { Vec3::new(dz / lang, 0.0, -dx / lang) * (0.5 * (see - land)) } else { Vec3::ZERO };
                let ort = |i: i32| { let t = i as f32 / zahl as f32; let (x, y) = (o.x + p.0 + (e.0 - p.0) * t, o.z + p.1 + (e.1 - p.1) * t); Vec3::new(x as f64, boden(x, y) + z.hoch as f64, y as f64) };
                for i in 0..zahl {
                    let (a, b) = (ort(i), ort(i + 1));
                    if z.art != Zaunart::Kaimauer {
                        deck([a - quer, a + quer], [b - quer, b + quer], z.hoch as f64 + 0.4, &mut v);
                        continue;
                    }
                    // (the stone one walks on, the railing at its edge)
                    let auf = Vec3::new(0.0, 0.19 - z.hoch as f64, 0.0);
                    let (c, d) = (a + hinaus + auf, b + hinaus + auf);
                    deck([c - quer, c + quer], [d - quer, d + quer], 4.2, &mut v);
                    if z.hoch > 1.0 {
                        let (rand, dick) = (quer * ((0.25 - 0.5 * (land + see)) / halb), quer * (0.09 / halb));
                        let (c, d) = (c + rand + Vec3::new(0.0, 1.0, 0.0), d + rand + Vec3::new(0.0, 1.0, 0.0));
                        deck([c - dick, c + dick], [d - dick, d + dick], 1.0, &mut v);
                    }
                }
            }
        }
        Sorte::Ding => {
            let o = &l.orte[a as usize];
            let d = &o.bestand.dinge[n as usize];
            if let Some((a, _, lage)) = wagen(land, o, d) {
                v.extend(autos::kasten(a).map(|f| (f, lage)));
            } else if let (Dingart::Schuettgut | Dingart::Misthaufen | Dingart::Sandhaufen | Dingart::Erdhaufen, Some([x, y, z])) = (d.art, ding_halb(d.art, d.wurf)) {
                // (a heap one drives over: it gives way under what is heavy, so its body is a little lower than what one sees)
                let m = Vec3::new((o.x + d.x) as f64, fest(land, (o.x + d.x) as f64, (o.z + d.z) as f64), (o.z + d.z) as f64);
                let ring = |r: f64, h: f64| (0..10).map(move |i| { let (s, c) = sincos(i as f64 * core::f64::consts::TAU / 10.0); Vec3::new(x * r * c, h, z * r * s) });
                let p: Vec<Vec3> = ring(1.0, -0.3).chain(ring(1.0, 0.04 * y)).chain(ring(0.55, y)).chain(ring(0.2, 2.0 * y)).collect();
                if let Ok(s) = Shape::hull_from_points(&p) {
                    v.push((s, Iso::new(m, Quat::from_axis_angle(Vec3::Y, physics::math::atan2(d.hin.0 as f64, d.hin.1 as f64)))));
                }
            } else if crate::land_technik::halb(d.art, d.wurf).is_some() {
                let lage = Iso::new(Vec3::new((o.x + d.x) as f64, dingboden(land, o, d), (o.z + d.z) as f64), Quat::from_axis_angle(Vec3::Y, physics::math::atan2(d.hin.0 as f64, d.hin.1 as f64)));
                crate::land_technik::formen(d.art, d.wurf, &mut |s, i| v.push((s, lage.mul(&i))));
            } else if let Some([x, y, z]) = ding_halb(d.art, d.wurf) {
                let m = Vec3::new((o.x + d.x) as f64, stand(land, (o.x + d.x) as f64, (o.z + d.z) as f64) + y, (o.z + d.z) as f64);
                let m = if d.art == Dingart::Steg { let h = l.wasser.spiegel(o.x + d.x + 4.0 * d.hin.0, o.z + d.z + 4.0 * d.hin.1).map_or(m.y - y, |s| s as f64); Vec3::new(m.x + 3.8 * d.hin.0 as f64, h + 0.36, m.z + 3.8 * d.hin.1 as f64) } else { m };
                v.push((Shape::cuboid(Vec3::new(x, y, z)), Iso::new(m, Quat::from_axis_angle(Vec3::Y, physics::math::atan2(d.hin.0 as f64, d.hin.1 as f64)))));
            }
        }
        Sorte::Bruecke => {
            let b = &korb.bruecken[n as usize];
            bruecke(land, b, gesprengt.or(b.luecke), &mut v, bruest);
        }
        Sorte::Tunnel => tunnel(&land.0.netz, n as usize, q as usize, &mut v),
        Sorte::Rampe => {
            let o = &l.orte[a as usize];
            let r = &o.bestand.rampen[n as usize];
            bloecke(&r.koerper((o.x, o.z), boden(o.x + r.x, o.z + r.z) as f32), &mut v);
        }
        Sorte::Baum => {}
    }
    v
}

/// (for tests) every solid thing that touches a tile, but the ground and the trunks: what it is, its shapes
pub fn alle_formen(land: Land, korb: &Korb, i: i32, k: i32) -> Vec<(String, Vec<(Shape, Iso)>)> {
    korb.auf(i, k).filter(|s| s.0 != Sorte::Baum).map(|s| {
        let o = land.0.orte.get(s.1 as usize);
        let was = match (s.0, o) {
            (Sorte::Haus, Some(o)) => {
                let h = &o.bestand.haeuser[s.2 as usize];
                let t = o.bestand.teile(h);
                let wie = if let Some(s) = t.iter().find_map(|t| landstrich::rohbau::Stand::von(h.art, t)) {
                    format!(" ({s:?})")
                } else if t.iter().any(|t| t.hat(merkmal::ZERSTOERT)) {
                    String::from(" (Ruine)")
                } else if t.iter().any(|t| landstrich::rohbau::geruest_am_haus(t).iter().any(|a| *a > 0.0)) {
                    String::from(" (Gerüst)")
                } else {
                    String::new()
                };
                format!("{:?}{wie}", h.art)
            }
            (Sorte::Zaun, Some(o)) => format!("{:?}", o.bestand.zaeune[s.2 as usize].art),
            (Sorte::Ding, Some(o)) => format!("{:?}", o.bestand.dinge[s.2 as usize].art),
            (Sorte::Bruecke, _) => format!("Brücke {:?} {:?}", korb.bruecken[s.2 as usize].klasse, korb.bruecken[s.2 as usize].art),
            _ => format!("{:?}", s.0),
        };
        (was, formen(land, korb, s, None, &mut Vec::new()))
    }).collect()
}

// ---- the tiles

/// what needs ground under it
#[derive(Clone, Copy, Debug)]
pub struct Bedarf {
    pub ort: Vec3,
    /// where it will be in the time a tile takes (m from here)
    pub weg: Vec3,
    /// so far round it and its way tiles are wanted; nearer than this they must be there in this tick (m; negative: it can do without)
    pub weit: f64,
    pub eng: f64,
}

/// a trunk of the region that fell: which, how long ago, which way it went
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landfall {
    pub stamm: Stamm,
    /// the ground at its foot
    pub y: f32,
    pub seit: f64,
    pub hin: [f64; 2],
}

struct Kachel {
    /// its ground, the wall at the region's edge, its trunks (what lies has no body)
    boden: BodyId,
    /// the ground's heights as the land has them; as they are now with rubble and craters (None: there are none)
    h: Vec<f32>,
    ist: Option<Vec<f32>>,
    /// what its places are to rubble, as far as somebody asked (land_boden/schaden.rs)
    stellen: Vec<schaden::Stelle>,
    rand: Vec<BodyId>,
    staemme: Vec<(Stamm, f32, Option<BodyId>)>,
    /// what stands on it and on others too
    was: Vec<Schluessel>,
    /// what stands there without a body and gives way: fences, lamps, signs
    lose: Vec<Schluessel>,
    bis: u64,
}

/// one that is being made: its rows so far, then what stands on it
struct Bau {
    h: Vec<f32>,
    /// the roads' surfaces at the same points (landstrich::wege: what the picture draws): how high (NAN: on the ground), so much over that (NAN: none)
    strassen: Vec<(f32, f32)>,
    bahnen: Vec<landstrich::abfragen::Gleisbett>,
    was: Vec<Schluessel>,
    lose: Vec<Schluessel>,
    staemme: Vec<Stamm>,
    /// the first of `was`, of `staemme` that has no body yet
    da: usize,
    fertig: Vec<(Stamm, f32, Option<BodyId>)>,
    bis: u64,
}

pub struct LandBoden {
    pub land: Land,
    pub korb: Arc<Korb>,
    kacheln: BTreeMap<(i32, i32), Kachel>,
    bau: BTreeMap<(i32, i32), Bau>,
    /// what is there once for several tiles: its bodies, how many tiles hold it
    gemeinsam: BTreeMap<Schluessel, (Vec<BodyId>, u32)>,
    /// bodies on their way out
    fort: Vec<BodyId>,
    uhr: u64,
    /// the trees that fell, oldest first; the places of all that lie (tenths of a metre); walls and things run over
    pub gefallen: Vec<Landfall>,
    liegt: BTreeSet<(i32, i32)>,
    platt: umgelegt::Umgelegt,
    pub rand: Arc<Rand>,
    /// what stands in the fields about the vehicles, by squares of FLUR m; what of it was run over (its place in decimetres)
    flur: BTreeMap<(i32, i32), Vec<Flurding>>,
    pub flur_um: BTreeSet<(i32, i32)>,
    /// bridges blown up in this game: which of Korb::bruecken, from where to where their decks are gone (m along them)
    pub gesprengt: BTreeMap<u32, [f32; 2]>,
    /// what became of its buildings, what lies and gapes on its ground (zerstoerung)
    pub zerstoerung: crate::zerstoerung::Zerstoerung,
    /// the buildings somebody can go into just now
    pub betreten: crate::betreten::Betreten,
    /// (schaden.rs) buildings whose bodies are to be made anew, from which tick on; whose were a moment ago
    haeuser_neu: BTreeMap<crate::zerstoerung::HausNr, u64>,
    haeuser_ruhe: BTreeMap<crate::zerstoerung::HausNr, u64>,
    /// fields of the tiles' ground that are to be looked at again, in this order
    uneben: Vec<((i32, i32), [usize; 4])>,
    /// what a damaged building's bodies are made of, in their order; whether it was a stump when the ground in it was looked at last
    kloetze: BTreeMap<crate::zerstoerung::HausNr, schaden::Kloetze>,
    haus_boden: BTreeMap<crate::zerstoerung::HausNr, bool>,
    /// what the last call of `weiter` made, counted in bodies
    gebaut: usize,
    /// where ground or bodies moved, how far round it
    geweckt: Vec<(Vec3, f64)>,
    /// by place: its hard surfaces
    hart: BTreeMap<u16, schaden::Hart>,
    /// the last piece that came down and was told (LandBoden::gelandet)
    staub_da: u32,
    /// trees that stand and are not whole any more: rubble took their crowns, fire or splinters their leaves
    pub entkront: Arc<Kahle>,
    /// by their places what splinters did to trees so far (schaden.rs `splittern`)
    wunden: BTreeMap<(i32, i32), f32>,
    /// bursts whose splinters are still to be looked at: where, the charge, how many squares are done
    splitter: VecDeque<(Vec3, f64, i32)>,
    /// buildings that burnt out: those whose trees are still to be looked at, all of them, the damage's count they are from
    versengt: (Vec<crate::zerstoerung::HausNr>, BTreeSet<crate::zerstoerung::HausNr>, u32),
    /// square metres rubble came down on, how often (as far as anything asks)
    verschuettet: BTreeMap<(i32, i32), u8>,
    /// trunks beside those the region has (a test's)
    pub gepflanzt: Vec<Stamm>,
    /// tiles made so far, those of them that had to be there at once; heights worked out
    pub gemacht: u32,
    pub sofort: u32,
    pub hoehen: u64,
    /// (measurements alone: nothing in the game reads it) a clock (µs); how long the last tick took to see what is needed, to make it, to put a
    /// tile in, to take one away
    pub messen: Option<fn() -> u64>,
    pub zeiten: [u64; 4],
    /// ... of that tick for damage: its rules, bodies, ground, what hit since the tick before, what was rammed
    pub schaden_us: [u64; 5],
    schaden_da: [u64; 2],
}

fn stelle(s: &Stamm) -> (i32, i32) {
    (ab(s.x as f64 * 10.0 + 0.5), ab(s.z as f64 * 10.0 + 0.5))
}

/// how thick a place's tree is (its radius at the ground), as the picture draws it
fn dick(hoch: f32) -> f32 {
    0.018 * hoch
}

/// fallen trees kept for the picture; each at least so long (s): it has seen it by then
const GEFALLEN: usize = 400;
const GESEHEN: f64 = 8.0;

impl LandBoden {
    pub fn neu(land: Land, korb: Arc<Korb>) -> LandBoden {
        LandBoden {
            land,
            korb,
            kacheln: BTreeMap::new(),
            bau: BTreeMap::new(),
            gemeinsam: BTreeMap::new(),
            fort: Vec::new(),
            uhr: 0,
            gefallen: Vec::new(),
            liegt: BTreeSet::new(),
            platt: Default::default(),
            rand: Arc::default(),
            flur: BTreeMap::new(),
            flur_um: BTreeSet::new(),
            gesprengt: BTreeMap::new(),
            zerstoerung: Default::default(),
            betreten: crate::betreten::Betreten { eilt: true, ..Default::default() },
            haeuser_neu: BTreeMap::new(),
            haeuser_ruhe: BTreeMap::new(),
            uneben: Vec::new(),
            kloetze: BTreeMap::new(),
            haus_boden: BTreeMap::new(),
            gebaut: 0,
            geweckt: Vec::new(),
            hart: BTreeMap::new(),
            staub_da: 0,
            entkront: Arc::new(BTreeMap::new()),
            wunden: BTreeMap::new(),
            splitter: VecDeque::new(),
            versengt: Default::default(),
            verschuettet: BTreeMap::new(),
            gepflanzt: Vec::new(),
            gemacht: 0,
            sofort: 0,
            hoehen: 0,
            messen: None,
            zeiten: [0; 4],
            schaden_us: [0; 5],
            schaden_da: [0; 2],
        }
    }

    /// the tiles that are there, those being made, the bodies on them (the grounds not counted)
    pub fn zahlen(&self) -> [usize; 3] {
        [self.kacheln.len(), self.bau.len(), self.gemeinsam.values().map(|g| g.0.len()).sum::<usize>() + self.kacheln.values().map(|k| k.staemme.iter().filter(|s| s.2.is_some()).count()).sum::<usize>()]
    }

    /// solid ground is there, everywhere nearer than `r`
    pub fn da(&self, x: f64, z: f64, r: f64) -> bool {
        (kachel(z - r)..=kachel(z + r)).all(|k| (kachel(x - r)..=kachel(x + r)).all(|i| karte_dort(i, k) || self.kacheln.contains_key(&(i, k))))
    }

    /// a tick: what is needed comes, what nobody needs goes
    pub fn tick(&mut self, sim: &mut Simulation, bedarf: &[Bedarf]) {
        self.uhr += 1;
        self.schaden_tick(sim, bedarf);
        self.betreten_tick(sim, bedarf);
        let uhr = || self.messen.map_or(0, |f| f());
        let t0 = uhr();
        let bis = self.uhr + BLEIBT;
        // ---- which tiles, how soon (the ticks until something is there, roughly: the way to it)
        let mut soll: BTreeMap<(i32, i32), f64> = BTreeMap::new();
        let mut jetzt: Vec<(i32, i32)> = Vec::new();
        for b in bedarf {
            let e = b.ort + b.weg;
            let (x0, x1) = (b.ort.x.min(e.x) - b.weit, b.ort.x.max(e.x) + b.weit);
            let (z0, z1) = (b.ort.z.min(e.z) - b.weit, b.ort.z.max(e.z) + b.weit);
            if auf_karte(x0, z0) && auf_karte(x1, z1) && x1 - x0 < 2.0 * HALB {
                continue;
            }
            let lang = sqrt(b.weg.x * b.weg.x + b.weg.z * b.weg.z).max(1e-6);
            let vor = [b.weg.x / lang, b.weg.z / lang];
            for k in kachel(z0)..=kachel(z1) {
                for i in kachel(x0)..=kachel(x1) {
                    if karte_dort(i, k) {
                        continue;
                    }
                    // (along a slanting way not the whole box: only what lies near the way)
                    let (mx, mz) = ((i as f64 + 0.5) * SEITE - b.ort.x, (k as f64 + 0.5) * SEITE - b.ort.z);
                    let t = clamp(mx * vor[0] + mz * vor[1], 0.0, lang);
                    let (qx, qz) = ((mx - vor[0] * t).abs() - 0.5 * SEITE, (mz - vor[1] * t).abs() - 0.5 * SEITE);
                    if qx > b.weit || qz > b.weit {
                        continue;
                    }
                    if let Some(q) = self.kacheln.get_mut(&(i, k)) {
                        q.bis = bis;
                        continue;
                    }
                    let nah = (mx.abs() - 0.5 * SEITE).max(mz.abs() - 0.5 * SEITE);
                    if nah < b.eng && !jetzt.contains(&(i, k)) {
                        jetzt.push((i, k));
                    }
                    let w = soll.entry((i, k)).or_insert(f64::MAX);
                    *w = w.min(nah.max(0.0));
                }
            }
        }
        let t1 = self.messen.map_or(0, |f| f());
        self.zeiten = [t1 - t0, 0, 0, 0];
        // ---- what must be there now
        for q in jetzt {
            soll.remove(&q);
            let mut b = match self.bau.remove(&q) {
                Some(b) => b,
                None => self.beginnen(q),
            };
            while !self.weiter(sim, q, &mut b, usize::MAX, usize::MAX) {}
            b.bis = bis;
            self.fertig(sim, q, b);
            self.sofort += 1;
        }
        // ---- the rest: the nearest first
        for (q, b) in self.bau.iter_mut() {
            if soll.contains_key(q) {
                b.bis = bis;
            }
        }
        let mut reihe: Vec<((i32, i32), f64)> = soll.into_iter().collect();
        reihe.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        // (one that was begun and is not wanted just now is not finished, but kept for a while)
        let (mut zeilen, mut koerper) = (REIHEN, KOERPER);
        for (q, _) in reihe {
            if zeilen == 0 || koerper == 0 {
                break;
            }
            let mut b = match self.bau.remove(&q) {
                Some(b) => b,
                None => self.beginnen(q),
            };
            b.bis = bis;
            let vorher = b.h.len() / N;
            let ganz = self.weiter(sim, q, &mut b, zeilen, koerper);
            zeilen -= (b.h.len() / N - vorher).min(zeilen);
            koerper -= self.gebaut.min(koerper);
            if ganz {
                self.fertig(sim, q, b);
            } else {
                self.bau.insert(q, b);
            }
        }
        let t2 = self.messen.map_or(0, |f| f());
        self.zeiten[1] = t2 - t1;
        // ---- what nobody needs any more (one a tick)
        if let Some(q) = self.kacheln.iter().find(|k| k.1.bis < self.uhr).map(|k| *k.0) {
            if let Some(k) = self.kacheln.remove(&q) {
                self.fort.push(k.boden);
                self.fort.extend(k.rand);
                self.fort.extend(k.staemme.iter().filter_map(|s| s.2));
                self.hergeben(&k.was);
            }
        } else if let Some(q) = self.bau.iter().find(|k| k.1.bis < self.uhr).map(|k| *k.0) {
            if let Some(b) = self.bau.remove(&q) {
                self.fort.extend(b.fertig.iter().filter_map(|s| s.2));
                let da = b.da.min(b.was.len());
                self.hergeben(&b.was[..da]);
            }
        }
        for _ in 0..RAEUMT {
            let Some(k) = self.fort.pop() else { break };
            sim.remove(k);
        }
        for f in &mut self.gefallen {
            f.seit += crate::spiel::DT;
        }
        self.platt.tick(crate::spiel::DT);
        self.zeiten[3] = self.messen.map_or(0, |f| f()) - t2;
    }

    fn hergeben(&mut self, was: &[Schluessel]) {
        for s in was {
            let weg = self.gemeinsam.get_mut(s).is_some_and(|g| { g.1 -= 1; g.1 == 0 });
            if weg {
                if let Some(g) = self.gemeinsam.remove(s) {
                    self.zerstoerung.hat_koerper(s.0 == Sorte::Haus, (s.1, s.2), false);
                    if s.0 == Sorte::Haus {
                        self.kloetze.remove(&(s.1, s.2));
                        self.betreten_vergessen((s.1, s.2));
                    }
                    self.fort.extend(g.0);
                }
            }
        }
    }

    fn beginnen(&self, (i, k): (i32, i32)) -> Bau {
        let l = self.land.0;
        let kasten = [i as f32 * SEITE as f32, k as f32 * SEITE as f32, (i + 1) as f32 * SEITE as f32, (k + 1) as f32 * SEITE as f32];
        let mut b = Bau { h: Vec::with_capacity(N * N), strassen: l.wege.feld(kasten[0], kasten[1], 1.0, N), bahnen: l.gleisbetten(kasten), was: Vec::new(), lose: Vec::new(), staemme: l.staemme(kasten), da: 0, fertig: Vec::new(), bis: 0 };
        let drin = |x: f32, z: f32| x >= kasten[0] && x < kasten[2] && z >= kasten[1] && z < kasten[3];
        b.staemme.extend(self.gepflanzt.iter().filter(|s| drin(s.x, s.z)));
        for s in self.korb.auf(i, k) {
            if s.1 == FERNE {
                b.staemme.push(self.korb.ferne[s.2 as usize]);
                continue;
            }
            let o = &l.orte[s.1 as usize];
            match s.0 {
                Sorte::Baum => {
                    let t = &o.bestand.baeume[s.2 as usize];
                    b.staemme.push(Stamm { x: o.x + t.x, z: o.z + t.z, r: dick(t.hoch), hoch: t.hoch, art: t.art });
                }
                Sorte::Zaun if { let z = &o.bestand.zaeune[s.2 as usize]; mauer_halb(z.art, z.hoch).is_none() } => b.lose.push(s),
                Sorte::Ding if { let d = &o.bestand.dinge[s.2 as usize]; ding_halb(d.art, d.wurf).is_none() && ding_haelt(d.art).is_some() } => b.lose.push(s),
                _ => b.was.push(s),
            }
        }
        b
    }

    /// on with it: so many rows, then so many bodies -> all of it is there
    fn weiter(&mut self, sim: &mut Simulation, (i, k): (i32, i32), b: &mut Bau, zeilen: usize, koerper: usize) -> bool {
        let (x0, z0) = (i as f64 * SEITE, k as f64 * SEITE);
        let mut n = 0;
        self.gebaut = 0;
        while b.h.len() < N * N && n < zeilen {
            let z = z0 + (b.h.len() / N) as f64;
            for j in 0..N {
                let x = x0 + j as f64;
                let mut h = fern(Some(self.land), x, z) as f32;
                for f in &b.bahnen {
                    if let Some(y) = f.hoehe(x as f32, z as f32) {
                        h = h.max(y);
                    }
                }
                let (y, hoch) = b.strassen[b.h.len()];
                if !hoch.is_nan() {
                    h = h.max(if y.is_nan() { h + landstrich::wege::HUB } else { y } + hoch);
                }
                b.h.push(h);
            }
            self.hoehen += N as u64;
            n += 1;
        }
        if b.h.len() < N * N {
            return false;
        }
        while self.gebaut < koerper {
            self.gebaut += 1;
            if b.da < b.was.len() {
                let s = b.was[b.da];
                b.da += 1;
                match self.gemeinsam.get_mut(&s) {
                    Some(g) => g.1 += 1,
                    None => {
                        let v = self.koerper(sim, s);
                        self.zerstoerung.hat_koerper(s.0 == Sorte::Haus, (s.1, s.2), true);
                        // (a damaged building is many)
                        self.gebaut += v.len() / 24;
                        self.gemeinsam.insert(s, (v, 1));
                        if s.0 == Sorte::Haus {
                            self.tueren_fest(sim, (s.1, s.2));
                        }
                    }
                }
            } else if let Some(&s) = b.staemme.get(b.da - b.was.len()) {
                b.da += 1;
                let y = fern(Some(self.land), s.x as f64, s.z as f64) as f32;
                let steht = !self.liegt.contains(&stelle(&s));
                b.fertig.push((s, y, if steht { stamm_koerper(sim, &s, y) } else { None }));
            } else {
                return true;
            }
        }
        b.da >= b.was.len() + b.staemme.len()
    }

    fn fertig(&mut self, sim: &mut Simulation, (i, k): (i32, i32), b: Bau) {
        let t0 = self.messen.map_or(0, |f| f());
        let rand = rand(sim, i, k, &b.h);
        let ist = self.boden_mit(i, k, &b.h);
        let boden = self.netz(i, k, &b).or_else(|| TriMesh::from_heights(N, N, 1.0, ist.as_ref().unwrap_or(&b.h).clone()).ok()).and_then(|m| sim.add(RigidBody::fixed(Shape::mesh(m), Iso::at(Vec3::new(i as f64 * SEITE, 0.0, k as f64 * SEITE))).with_layers(EBENE_WELT, u32::MAX)).ok());
        self.gemacht += 1;
        self.zeiten[2] = self.messen.map_or(0, |f| f()) - t0;
        // (a height that is none: the land has no such places)
        let Some(boden) = boden else { return };
        self.kacheln.insert((i, k), Kachel { boden, h: b.h, ist, stellen: Vec::new(), rand, staemme: b.fertig, was: b.was, lose: b.lose, bis: b.bis });
    }

    /// the ground of a tile a tunnel's mouth lies in: triangles, none where the way goes in (None: no mouth there)
    fn netz(&self, i: i32, k: i32, b: &Bau) -> Option<TriMesh> {
        let t: Vec<(&Tunnel, usize)> = b.was.iter().filter(|s| s.0 == Sorte::Tunnel).map(|s| (&self.korb.tunnel[s.2 as usize], s.3 as usize)).collect();
        if t.is_empty() {
            return None;
        }
        let (x0, z0) = (i as f64 * SEITE, k as f64 * SEITE);
        let mut ix: Vec<u32> = Vec::with_capacity(6 * (N - 1) * (N - 1));
        for c in 0..N - 1 {
            for a in 0..N - 1 {
                let e = [c * N + a, c * N + a + 1, (c + 1) * N + a, (c + 1) * N + a + 1];
                let (lo, hi) = e.iter().fold((f32::MAX, f32::MIN), |m, &q| (m.0.min(b.h[q]), m.1.max(b.h[q])));
                let (x, z) = (x0 + a as f64 + 0.5, z0 + c as f64 + 0.5);
                if !t.iter().any(|(t, q)| loch(t, *q, x, z, lo as f64, hi as f64)) {
                    let e = e.map(|q| q as u32);
                    ix.extend([e[0], e[3], e[1], e[0], e[2], e[3]]);
                }
            }
        }
        if ix.len() == 6 * (N - 1) * (N - 1) {
            return None;
        }
        let p: Vec<[f32; 3]> = b.h.iter().enumerate().map(|(q, h)| [(q % N) as f32, *h, (q / N) as f32]).collect();
        TriMesh::new(&p, &ix).ok()
    }

    /// the bodies of a thing
    fn koerper(&self, sim: &mut Simulation, s: Schluessel) -> Vec<BodyId> {
        if self.platt.contains(&s) {
            return Vec::new();
        }
        let mut bruest = Vec::new();
        if let Some(v) = self.beschaedigt(s) {
            return v.into_iter().filter_map(|(s, iso)| sim.add(RigidBody::fixed(s, iso).with_layers(EBENE_WELT, u32::MAX)).ok()).collect();
        }
        // (a parapet's stone is worn smooth: whoever scrapes along it goes on, he does not stick to it)
        formen(self.land, &self.korb, s, self.gesprengt.get(&s.2).copied(), &mut bruest).into_iter().enumerate().filter_map(|(i, (s, iso))| {
            let k = RigidBody::fixed(s, iso);
            sim.add(if bruest.contains(&i) { k.with_friction(0.02).with_layers(EBENE_WELT | EBENE_BRUEST, u32::MAX) } else { k.with_layers(EBENE_WELT, u32::MAX) }).ok()
        }).collect()
    }

    // ---- what happens to it

    /// a bridge is blown up: its deck is gone from here to there (m along it)
    pub fn sprengen(&mut self, sim: &mut Simulation, nr: u32, luecke: [f32; 2]) {
        self.gesprengt.insert(nr, luecke);
        let s = (Sorte::Bruecke, 0, nr, 0);
        if let Some(n) = self.gemeinsam.get(&s).map(|g| g.1) {
            let neu = self.koerper(sim, s);
            if let Some(g) = self.gemeinsam.insert(s, (neu, n)) {
                for k in g.0 {
                    sim.remove(k);
                }
            }
        }
    }

    /// the trunks near a place for which `f` is true (its foot's height with it): tile, number
    fn finden(&self, x: f64, z: f64, r: f64, f: impl Fn(&Stamm, f64) -> bool) -> Vec<((i32, i32), usize)> {
        let mut out = Vec::new();
        for k in kachel(z - r)..=kachel(z + r) {
            for i in kachel(x - r)..=kachel(x + r) {
                if let Some(q) = self.kacheln.get(&(i, k)) {
                    out.extend(q.staemme.iter().enumerate().filter(|(_, s)| s.2.is_some() && (s.0.x as f64 - x).abs() <= r && (s.0.z as f64 - z).abs() <= r && f(&s.0, s.1 as f64)).map(|(n, _)| ((i, k), n)));
                }
            }
        }
        out
    }

    fn faellen(&mut self, sim: &mut Simulation, (q, n): ((i32, i32), usize), hin: [f64; 2]) {
        let Some(s) = self.kacheln.get_mut(&q).and_then(|k| k.staemme.get_mut(n)) else { return };
        if let Some(k) = s.2.take() {
            sim.remove(k);
        }
        let (stamm, y) = (s.0, s.1);
        self.liegt_nun(stamm, y, hin, 0.0);
    }

    fn liegt_nun(&mut self, stamm: Stamm, y: f32, hin: [f64; 2], seit: f64) {
        self.liegt.insert(stelle(&stamm));
        let alt = (self.gefallen.len() + 1).saturating_sub(GEFALLEN);
        let alt = self.gefallen.iter().take(alt).take_while(|f| f.seit > GESEHEN).count();
        self.gefallen.drain(..alt);
        self.gefallen.push(Landfall { stamm, y, seit, hin });
    }

    /// the trees that stand within `r` where no ground is just now, with the ground at their feet (a blast far away from everybody)
    fn fern_staemme(&self, x: f64, z: f64, r: f64) -> Vec<(Stamm, f32)> {
        let l = self.land.0;
        let mut out: Vec<(Stamm, f32)> = Vec::new();
        for k in kachel(z - r)..=kachel(z + r) {
            for i in kachel(x - r)..=kachel(x + r) {
                if self.kacheln.contains_key(&(i, k)) {
                    continue;
                }
                let kasten = [(i as f64 * SEITE).max(x - r) as f32, (k as f64 * SEITE).max(z - r) as f32, ((i + 1) as f64 * SEITE).min(x + r) as f32, ((k + 1) as f64 * SEITE).min(z + r) as f32];
                let drin = |s: &Stamm| s.x >= kasten[0] && s.x < kasten[2] && s.z >= kasten[1] && s.z < kasten[3];
                let mut v = l.staemme(kasten);
                v.extend(self.gepflanzt.iter().copied().filter(&drin));
                for s in self.korb.auf(i, k) {
                    if s.1 == FERNE {
                        v.push(self.korb.ferne[s.2 as usize]);
                    } else if s.0 == Sorte::Baum {
                        let o = &l.orte[s.1 as usize];
                        let t = &o.bestand.baeume[s.2 as usize];
                        v.push(Stamm { x: o.x + t.x, z: o.z + t.z, r: dick(t.hoch), hoch: t.hoch, art: t.art });
                    }
                }
                out.extend(v.into_iter().filter(|s| drin(s) && !self.liegt.contains(&stelle(s))).map(|s| (s, fern(Some(self.land), s.x as f64, s.z as f64) as f32)));
            }
        }
        out
    }

    /// (Karte::umwerfen) a blast: the trees within `r` fall away from it -> how many
    pub fn umwerfen(&mut self, sim: &mut Simulation, x: f64, z: f64, r: f64) -> u32 {
        let alle = self.finden(x, z, r, |s, _| (s.x as f64 - x) * (s.x as f64 - x) + (s.z as f64 - z) * (s.z as f64 - z) < r * r);
        for &q in &alle {
            let s = self.kacheln[&q.0].staemme[q.1].0;
            let (dx, dz) = (s.x as f64 - x, s.z as f64 - z);
            let l = sqrt(dx * dx + dz * dz).max(1e-6);
            self.faellen(sim, q, [dx / l, dz / l]);
        }
        alle.len() as u32 + self.fern_umwerfen(x, z, r, 0.0)
    }

    /// ... those where no ground is; `seit`: so long ago (s)
    fn fern_umwerfen(&mut self, x: f64, z: f64, r: f64, seit: f64) -> u32 {
        let mut n = 0;
        for (s, y) in self.fern_staemme(x, z, r) {
            let (dx, dz) = (s.x as f64 - x, s.z as f64 - z);
            let l = sqrt(dx * dx + dz * dz);
            if l < r {
                self.liegt_nun(s, y, [dx / l.max(1e-6), dz / l.max(1e-6)], seit);
                n += 1;
            }
        }
        n
    }

    /// (Karte::unter) what a vehicle pushes down: the trees under a box on the ground, fences, lamps, signs; one as heavy as a tank garden walls
    /// and what is solid of the lesser things too -> how much of it, what that costs
    pub fn unter(&mut self, sim: &mut Simulation, m: Vec3, vorn: [f64; 2], halb: [f64; 2], v: [f64; 2], masse: f64) -> Umgefahren {
        let r = halb[0].max(halb[1]) + 1.0;
        // (a tree as thick as a man no car pushes over)
        let dick = if masse > 20_000.0 { 0.45 } else { 0.10 + 0.012 * masse / 1000.0 };
        let im_weg = |x: f64, z: f64, mehr: f64| {
            let (x, z) = (x - m.x, z - m.z);
            let (a, q) = (x * vorn[0] + z * vorn[1], x * vorn[1] - z * vorn[0]);
            a.abs() < halb[1] + 0.35 + mehr && q.abs() < halb[0] + 0.20 + mehr
        };
        let alle = self.finden(m.x, m.z, r, |s, y| (s.r as f64) < dick && im_weg(s.x as f64, s.z as f64, 0.0) && (y - m.y).abs() < 4.0);
        let l = sqrt(v[0] * v[0] + v[1] * v[1]).max(1e-6);
        for &q in &alle {
            self.faellen(sim, q, [v[0] / l, v[1] / l]);
        }
        let mut n = Umgefahren { baeume: alle.len() as u32, ..Umgefahren::default() };
        let schwer = masse > 20_000.0;
        let land = self.land.0;
        let mut platt: Vec<(Schluessel, bool, f64)> = Vec::new();
        for k in kachel(m.z - r)..=kachel(m.z + r) {
            for i in kachel(m.x - r)..=kachel(m.x + r) {
                let Some(q) = self.kacheln.get(&(i, k)) else { continue };
                for s in q.lose.iter().chain(q.was.iter().filter(|_| schwer)).filter(|s| matches!(s.0, Sorte::Zaun | Sorte::Ding) && !self.platt.contains(s)) {
                    let o = &land.orte[s.1 as usize];
                    let trifft = if s.0 == Sorte::Zaun {
                        let z = &o.bestand.zaeune[s.2 as usize];
                        let Some(e) = zaun_haelt(z) else { continue };
                        let (p, i, zahl) = ((s.3 >> 8) as usize, s.3 & 255, stuecke(z, (s.3 >> 8) as usize));
                        let (a, b) = (z.punkte[p], z.punkte[p + 1]);
                        let an = |t: f32| ((o.x + a.0 + (b.0 - a.0) * t) as f64, (o.z + a.1 + (b.1 - a.1) * t) as f64);
                        let (u, e2) = (an(i as f32 / zahl as f32), an((i + 1) as f32 / zahl as f32));
                        // (near enough at all)
                        if (0.5 * (u.0 + e2.0) - m.x).abs() > r + 3.0 || (0.5 * (u.1 + e2.1) - m.z).abs() > r + 3.0 {
                            continue;
                        }
                        let n = ((sqrt((u.0 - e2.0) * (u.0 - e2.0) + (u.1 - e2.1) * (u.1 - e2.1)) / 0.7) as usize + 1).min(24);
                        (0..=n).any(|j| { let t = j as f64 / n as f64; im_weg(u.0 + (e2.0 - u.0) * t, u.1 + (e2.1 - u.1) * t, 0.25) }).then_some((false, e * z.hoch as f64))
                    } else {
                        let d = &o.bestand.dinge[s.2 as usize];
                        let (x, z) = ((o.x + d.x) as f64, (o.z + d.z) as f64);
                        match ding_halb(d.art, d.wurf) {
                            Some(h) => {
                                let gibt = gibt(d.art);
                                // (all along it: it is met at its end, not at its middle)
                                let lang = (h[2] - h[0]).max(0.0);
                                (gibt && (-2..=2).any(|k| { let t = 0.5 * k as f64 * lang; im_weg(x + d.hin.0 as f64 * t, z + d.hin.1 as f64 * t, 0.8 * h[0].min(h[2])) })).then_some((false, 90_000.0))
                            }
                            None => ding_haelt(d.art).filter(|_| im_weg(x, z, 0.12)),
                        }
                    };
                    if let Some((kippt, e)) = trifft {
                        if !platt.iter().any(|p| p.0 == *s) {
                            platt.push((*s, kippt, e));
                        }
                    }
                }
            }
        }
        for (s, kippt, e) in platt {
            if let Some(g) = self.gemeinsam.get_mut(&s) {
                for k in g.0.drain(..) {
                    sim.remove(k);
                }
            }
            if kippt {
                let hin = self.fallrichtung(s.1, s.2, [v[0] / l, v[1] / l]);
                self.platt.faellt(s, hin, 0.0);
            } else {
                self.platt.zerbricht(s);
            }
            n.dinge += 1;
            n.energie += e;
        }
        if masse > 700.0 {
            self.am_rand(m, vorn, halb, v, masse, &mut n);
            self.in_der_flur(m, halb, &im_weg, &mut n);
        }
        n
    }

    /// which way a mast of a place falls that was pushed along `hin`: no parked car, no house lies there, or as little of them as can be; it gives way to them as
    /// little as it must.  (What lies has no body, so it would go right through them.)
    pub fn fallrichtung(&self, ort: u16, nr: u32, hin: [f64; 2]) -> [f64; 2] {
        let o = &self.land.0.orte[ort as usize];
        let d = &o.bestand.dinge[nr as usize];
        let lang = masthoehe(d.art);
        if lang < 2.4 {
            return hin;
        }
        let fuss = Vec3::new((o.x + d.x) as f64, 0.0, (o.z + d.z) as f64);
        let mut wagen: Vec<([f64; 3], Iso)> = Vec::new();
        let weit = lang + 6.0;
        for k in kachel(fuss.z - weit)..=kachel(fuss.z + weit) {
            for i in kachel(fuss.x - weit)..=kachel(fuss.x + weit) {
                for s in self.korb.auf(i, k).filter(|s| s.0 == Sorte::Ding) {
                    let o = &self.land.0.orte[s.1 as usize];
                    let d = &o.bestand.dinge[s.2 as usize];
                    if ((o.x + d.x) as f64 - fuss.x).abs() < weit && ((o.z + d.z) as f64 - fuss.z).abs() < weit {
                        wagen.extend(self::wagen(self.land, o, d).map(|(a, _, l)| (a.mass().halb, l)));
                    }
                }
            }
        }
        let auf = |r: [f64; 2]| -> i32 {
            let mut n = 0;
            let mut t = 0.8;
            while t < lang {
                let p = fuss + Vec3::new(r[0], 0.0, r[1]) * t;
                if wagen.iter().any(|(h, l)| { let q = l.inverse_transform_point(Vec3::new(p.x, l.pos.y, p.z)); q.x.abs() < h[0] + 0.15 && q.z.abs() < h[2] + 0.15 }) {
                    n += 2;
                } else if self.dach(p.x as f32, p.z as f32) > 0.0 {
                    n += 1;
                }
                t += 0.4;
            }
            n
        };
        // (a crane across its jib: along it that would stand up into the sky)
        if d.art == Dingart::Baukran {
            let q = [d.hin.1 as f64, -d.hin.0 as f64];
            let s = if q[0] * hin[0] + q[1] * hin[1] < 0.0 { -1.0 } else { 1.0 };
            let q = [s * q[0], s * q[1]];
            let anders = [-q[0], -q[1]];
            return if auf(anders) < auf(q) { anders } else { q };
        }
        let mut best = (auf(hin), hin);
        for k in 1..=12 {
            if best.0 == 0 {
                break;
            }
            for s in [1.0, -1.0] {
                let (sn, cs) = sincos(s * k as f64 * 0.17);
                let r = [hin[0] * cs - hin[1] * sn, hin[0] * sn + hin[1] * cs];
                let n = auf(r);
                if n < best.0 {
                    best = (n, r);
                }
            }
        }
        best.1
    }

    /// ... and in the fields: a pasture's fence and its gate, racks, troughs, high seats, bales
    fn in_der_flur(&mut self, m: Vec3, halb: [f64; 2], im_weg: &dyn Fn(f64, f64, f64) -> bool, n: &mut Umgefahren) {
        let land = self.land.0;
        if matches!(land.fluren.decke(m.x as f32, m.z as f32), landstrich::typen::Decke::Ort) {
            return;
        }
        // (what the vehicles have left is forgotten all at once: it is made anew where one comes)
        if self.flur.len() > 300 {
            self.flur.clear();
        }
        let r = halb[0].max(halb[1]) + 5.0;
        let nr = |v: f64, o: f64| landstrich::noise::floor_i(((v - o) / FLUR) as f32);
        for k in nr(m.z - r, NULL.1 as f64)..=nr(m.z + r, NULL.1 as f64) {
            for i in nr(m.x - r, NULL.0 as f64)..=nr(m.x + r, NULL.0 as f64) {
                let da = self.flur.entry((i, k)).or_insert_with(|| {
                    let ecke = ((NULL.0 as f64 + i as f64 * FLUR) as f32, (NULL.1 as f64 + k as f64 * FLUR) as f32);
                    let mut v = Vec::new();
                    let mut hin = |d: Flurding| if flur_haelt(d.art) > 0.0 { v.push(d) };
                    flurdinge::hohe(land, ecke, FLUR as f32, (i, k), &mut hin);
                    // (squares of the picture's own: a fence's piece lies in one of them)
                    for q in 0..16 {
                        flurdinge::niedrige(land, (ecke.0 + 50.0 * (q % 4) as f32, ecke.1 + 50.0 * (q / 4) as f32), 50.0, &mut hin);
                    }
                    v
                });
                for d in da.iter() {
                    let o = (landstrich::noise::floor_i(d.x * 10.0), landstrich::noise::floor_i(d.z * 10.0));
                    let (lang, breit) = d.halb();
                    if (d.x as f64 - m.x).abs() > r + 2.0 || (d.z as f64 - m.z).abs() > r + 2.0 || self.flur_um.contains(&o) {
                        continue;
                    }
                    let zahl = (lang / 0.6) as i32 + 1;
                    if (-zahl..=zahl).any(|q| { let t = lang * q as f32 / zahl as f32; im_weg((d.x + d.hin.0 * t) as f64, (d.z + d.hin.1 * t) as f64, breit as f64) }) {
                        self.flur_um.insert(o);
                        n.dinge += 1;
                        n.energie += flur_haelt(d.art);
                    }
                }
            }
        }
    }

    /// a guard rail that holds this vehicle: the way back from it (whoever is fast enough across it breaks it: am_rand)
    pub fn planke_haelt(&self, m: Vec3, vorn: [f64; 2], halb: [f64; 2], v: [f64; 2], masse: f64) -> Option<[f64; 2]> {
        if masse > 12_000.0 {
            return None;
        }
        let mut out = None;
        self.land.0.planken_unter((m.x as f32, m.z as f32), m.y as f32, (vorn[0] as f32, vorn[1] as f32), (halb[0] as f32, halb[1] as f32), &mut |k, nr, r| {
            let quer = [r.1 as f64, -r.0 as f64];
            let tempo = v[0] * quer[0] + v[1] * quer[1];
            if out.is_none() && 0.5 * masse * tempo * tempo < PLANKE && !self.rand.planken.contains_key(&(k, nr)) {
                let s = if tempo > 0.0 { -1.0 } else { 1.0 };
                out = Some([quer[0] * s, quer[1] * s]);
            }
        });
        out
    }

    /// ... and beside the region's roads: guard rails, posts, signs
    fn am_rand(&mut self, m: Vec3, vorn: [f64; 2], halb: [f64; 2], v: [f64; 2], masse: f64, n: &mut Umgefahren) {
        let land = self.land.0;
        let l = sqrt(v[0] * v[0] + v[1] * v[1]).max(1e-6);
        let hin = [(120.0 * v[0] / l) as i8, (120.0 * v[1] / l) as i8];
        // ---- the metres under its front (behind, if it backs)
        let s = if v[0] * vorn[0] + v[1] * vorn[1] < 0.0 { -1.0 } else { 1.0 };
        let zahl = (2.0 * halb[0] / 0.7) as i32 + 1;
        let mitte = (m.x + vorn[0] * s * halb[1], m.z + vorn[1] * s * halb[1]);
        let nah = land.nah_am_rand(mitte.0 as f32, mitte.1 as f32, halb[0] as f32 + 0.3);
        for i in (0..=zahl).filter(|_| nah) {
            let q = halb[0] * (2.0 * i as f64 / zahl as f64 - 1.0);
            let (x, z) = (m.x + vorn[0] * s * halb[1] - vorn[1] * q, m.z + vorn[1] * s * halb[1] + vorn[0] * q);
            let k = meter(x as f32, z as f32);
            if self.rand.meter.len() < METER && !self.rand.meter.contains_key(&k) && land.am_rand(x as f32, z as f32) {
                Arc::make_mut(&mut self.rand).meter.insert(k, hin);
            }
        }
        // ---- the rails
        let mut neu: Vec<((u32, u32), landstrich::typen::P)> = Vec::new();
        land.planken_unter((m.x as f32, m.z as f32), m.y as f32, (vorn[0] as f32, vorn[1] as f32), (halb[0] as f32, halb[1] as f32), &mut |k, nr, r| neu.push(((k, nr), r)));
        neu.retain(|p| !self.rand.planken.contains_key(&p.0));
        for (p, r) in neu {
            // (how fast it is across it)
            let quer = [r.1 as f64, -r.0 as f64];
            let tempo = v[0] * quer[0] + v[1] * quer[1];
            let kostet = if masse > 12_000.0 { PLANKE_SCHWER } else { PLANKE };
            if 0.5 * masse * tempo * tempo < kostet && masse <= 12_000.0 {
                continue;
            }
            Arc::make_mut(&mut self.rand).planken.insert(p, hin);
            n.dinge += 1;
            n.energie += kostet;
        }
    }

    /// (autos.rs) the cars near a place nobody touched yet: which, its kind, its colour, where it stands
    pub fn wagen_nahe(&self, m: Vec3, weit: f64) -> Vec<(autos::Nr, Wagenart, u8, Iso)> {
        self.wagen_um(m, weit, false)
    }

    /// ... `ueberall`: those too where no ground is just now (a blast far away from everybody)
    pub fn wagen_um(&self, m: Vec3, weit: f64, ueberall: bool) -> Vec<(autos::Nr, Wagenart, u8, Iso)> {
        let mut out: Vec<(autos::Nr, Wagenart, u8, Iso)> = Vec::new();
        for k in kachel(m.z - weit)..=kachel(m.z + weit) {
            for i in kachel(m.x - weit)..=kachel(m.x + weit) {
                let da = self.kacheln.get(&(i, k));
                if da.is_none() && !ueberall {
                    continue;
                }
                let fern = da.is_none().then(|| self.korb.auf(i, k).filter(|s| s.1 != FERNE));
                for s in da.into_iter().flat_map(|q| q.was.iter().copied()).chain(fern.into_iter().flatten()).filter(|s| s.0 == Sorte::Ding && !self.platt.contains(s)) {
                    let o = &self.land.0.orte[s.1 as usize];
                    let d = &o.bestand.dinge[s.2 as usize];
                    if ((o.x + d.x) as f64 - m.x).abs() < weit && ((o.z + d.z) as f64 - m.z).abs() < weit && !out.iter().any(|w| w.0 == (s.1, s.2)) {
                        out.extend(wagen(self.land, o, d).map(|(a, f, l)| ((s.1, s.2), a, f, l)));
                    }
                }
            }
        }
        out
    }

    /// ... the body one of them has as a part of its tile
    pub fn wagen_koerper(&self, nr: autos::Nr) -> Option<physics::BodyId> {
        self.gemeinsam.get(&(Sorte::Ding, nr.0, nr.1, 0)).and_then(|g| g.0.first().copied())
    }

    /// is a building there (its plan, however damaged it is)
    pub fn haus_da(&self, x: f64, z: f64) -> bool {
        crate::zerstoerung::treffer::haus_an(self.land, x, z, 0.0).is_some()
    }

    /// ... one of them is a body of its own from now on: the land has none in its place any more
    pub fn wagen_nehmen(&mut self, sim: &mut Simulation, nr: autos::Nr) {
        let s = (Sorte::Ding, nr.0, nr.1, 0);
        if let Some(g) = self.gemeinsam.get_mut(&s) {
            for k in g.0.drain(..) {
                sim.remove(k);
            }
        }
        self.platt.insert(s);
    }

    /// (Karte::krone) an aircraft meets a tree's crown: where, with which wing (0 the left; None: with its middle).  The tree falls
    pub fn krone(&mut self, sim: &mut Simulation, l: &Iso, v: Vec3) -> Option<(Vec3, Option<usize>)> {
        let alle = self.finden(l.pos.x, l.pos.z, 11.0, |s, y| y + 0.94 * s.hoch as f64 > l.pos.y + 1.6);
        let lang = sqrt(v.x * v.x + v.z * v.z).max(1e-6);
        for q in alle {
            let s = self.kacheln[&q.0].staemme[q.1].0;
            let o = Vec3::new(s.x as f64, l.pos.y + 2.0, s.z as f64);
            let p = l.inverse_transform_point(o);
            if p.z.abs() < 8.0 && p.x.abs() < 1.6 + 4.4 * clamp((4.0 - p.z) / 6.5, 0.0, 1.0) {
                self.faellen(sim, q, [v.x / lang, v.z / lang]);
                return Some((o, if p.x.abs() < 1.7 { None } else { Some(usize::from(p.x < 0.0)) }));
            }
        }
        None
    }

    /// (Karte::im_baum) a place in a tree's crown, or in its trunk
    pub fn im_baum(&self, p: Vec3) -> bool {
        !self.finden(p.x, p.z, 3.4, |s, y| {
            let k = (p.y - y) / s.hoch.max(0.5) as f64;
            let breit = if s.art.nadel() { 0.13 } else { 0.22 } * s.hoch as f64;
            let r = if !(0.0..1.0).contains(&k) { 0.0 } else if k < 0.3 { s.r as f64 } else { breit * (1.0 - k) / 0.7 };
            let (x, z) = (p.x - s.x as f64, p.z - s.z as f64);
            x * x + z * z < r * r
        })
        .is_empty()
    }

    /// (Karte::stamm) a shell met something at a place: when that was a trunk, the tree falls the way the shell went
    pub fn stamm(&mut self, sim: &mut Simulation, ort: Vec3, hin: Vec3) -> bool {
        let alle = self.finden(ort.x, ort.z, 2.0, |s, y| {
            let (dx, dz, r) = (s.x as f64 - ort.x, s.z as f64 - ort.z, s.r as f64 + 0.15);
            dx * dx + dz * dz < r * r && ort.y > y - 0.3 && ort.y < y + 4.0
        });
        let Some(&q) = alle.first() else { return false };
        let l = sqrt(hin.x * hin.x + hin.z * hin.z).max(1e-6);
        self.faellen(sim, q, [hin.x / l, hin.z / l]);
        true
    }

    /// what of the places' walls and things is down (for the picture), what is just falling
    pub fn umgelegt(&self) -> (Arc<Liste>, Vec<(u16, u32, [f64; 2], f64)>) {
        self.platt.bild()
    }

    /// is this wall or thing of a place run over: the picture's question (`zaun`: a piece of a wall, its number and the piece's: `stueck`; else a thing's)
    pub fn ist_platt(&self, ort: usize, zaun: bool, nr: usize, stueck: usize) -> bool {
        self.platt.contains(&(if zaun { Sorte::Zaun } else { Sorte::Ding }, ort as u16, nr as u32, stueck as u32))
    }

    /// everything that was run over (place, a wall or a thing, its number, a wall's piece): for the picture
    pub fn alle_platt(&self) -> Vec<(u16, bool, u32, u32)> {
        self.platt.iter().map(|s| (s.1, s.0 == Sorte::Zaun, s.2, s.3)).collect()
    }

    /// a tree of the region that stood there lies
    pub fn liegt(&self, x: f32, z: f32) -> bool {
        !self.liegt.is_empty() && self.liegt.contains(&stelle(&Stamm { x, z, r: 0.1, hoch: 1.0, art: Baumart::Buche }))
    }
}

fn stamm_koerper(sim: &mut Simulation, s: &Stamm, y: f32) -> Option<BodyId> {
    let halb = clamp(0.22 * s.hoch as f64, 0.6, 1.9);
    sim.add(RigidBody::fixed(Shape::capsule(halb, (s.r as f64).max(0.04)), Iso::at(Vec3::new(s.x as f64, y as f64 + halb - 0.2, s.z as f64))).with_layers(EBENE_WELT, u32::MAX)).ok()
}

/// the region ends in this tile: a wall over its ground
fn rand(sim: &mut Simulation, i: i32, k: i32, h: &[f32]) -> Vec<BodyId> {
    let (x0, z0) = (i as f64 * SEITE, k as f64 * SEITE);
    let (lo, hi) = h.iter().fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
    let (lo, hi) = (lo as f64 - 3.0, hi as f64 + RANDHOCH);
    let mut v = Vec::new();
    for r in [landstrich::X0 as f64 + LANDRAND, landstrich::X1 as f64 - LANDRAND] {
        if r >= x0 && r < x0 + SEITE {
            v.extend(crate::welt::kiste(sim, Vec3::new(r - 1.0, lo, z0), Vec3::new(r + 1.0, hi, z0 + SEITE)));
        }
    }
    for r in [landstrich::Z0 as f64 + LANDRAND, landstrich::Z1 as f64 - LANDRAND] {
        if r >= z0 && r < z0 + SEITE {
            v.extend(crate::welt::kiste(sim, Vec3::new(x0, lo, r - 1.0), Vec3::new(x0 + SEITE, hi, r + 1.0)));
        }
    }
    v
}

/// how far a place is beyond the line where what flies slowly turns back (x and z, with their sign; 0: inside)
pub fn hinaus(p: Vec3) -> [f64; 2] {
    let ab = |v: f64, a: f64, b: f64| (v - (b - 420.0)).max(0.0) - ((a + 420.0) - v).max(0.0);
    [ab(p.x, landstrich::X0 as f64, landstrich::X1 as f64), ab(p.z, landstrich::Z0 as f64, landstrich::Z1 as f64)]
}

/// a tile inside one of the maps
fn karte_dort(i: i32, k: i32) -> bool {
    let n = (HALB / SEITE) as i32;
    let ost = (flugplatz::OST / SEITE) as i32;
    (-n..n).contains(&k) && ((-n..n).contains(&i) || (-n..n).contains(&(i - ost)))
}
