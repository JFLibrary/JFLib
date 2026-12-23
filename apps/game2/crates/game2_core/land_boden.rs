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
// Without a region none of this exists.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::sync::Arc;
use alloc::vec::Vec;

use landstrich::abfragen::{Fahrbahn, GASSENHUB};
use landstrich::bruecken::{Kasten, Teil};
use landstrich::typen::{merkmal, Baumart, Bruecke, Dachform, Dingart, Hausart, Stamm, Trakt, Tunnel, Zaunart, P};
use landstrich::Landstrich;
use physics::math::{clamp, sincos, sqrt};
use physics::{BodyId, Iso, Quat, RigidBody, Shape, Simulation, TriMesh, Vec3};

use crate::flugplatz::{self, Land};
use crate::munster::{fern, Gelaende, HALB, PFLANZEN};
use crate::welt::EBENE_WELT;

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

/// the ground wheels roll on: the land, a road's surface over its bed
pub fn fest(land: Land, x: f64, z: f64) -> f64 {
    let h = fern(Some(land), x, z);
    land.0.fahrbahn(x as f32, z as f32).map_or(h, |y| h.max(y as f64))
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
    // (> 0: free)
    let frei = |p: Vec3| {
        if auf_karte(p.x, p.z) {
            return 30.0;
        }
        let h = p.y - fest(land, p.x, p.z);
        if h > 0.0 && h < 45.0 { h - land.0.dach(p.x as f32, p.z as f32) as f64 } else { h }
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
    // (these two are the tile's own)
    Gasse,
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

/// large things are solid: half their sizes (across, up, along the way they face: a car's length is the last), as the picture has them
/// (game2 t_land_haus.rs compares them); `wurf`: a rock's size
pub fn ding_halb(a: Dingart, wurf: u16) -> Option<[f64; 3]> {
    Some(match a {
        Dingart::Container => [1.22, 1.30, 3.05],
        Dingart::Gueterwagen | Dingart::Kesselwagen => [1.40, 1.95, 6.2],
        Dingart::Flachwagen => [1.35, 0.62, 6.2],
        Dingart::Lokomotive => [1.5, 1.95, 7.0],
        Dingart::Wachhaus => [0.7, 1.25, 0.7],
        Dingart::Denkmal => [0.9, 1.9, 0.9],
        // (a jet in a basin: only its foot)
        Dingart::Brunnen if wurf == 1 => [0.5, 0.30, 0.5],
        Dingart::Brunnen => [2.1, 0.40, 2.1],
        Dingart::Felsblock => { let g = felsgroesse(wurf) as f64; [1.15 * g, 0.50 * g, 1.0 * g] }
        Dingart::Panzersperre => [0.7, 0.6, 0.7],
        Dingart::Prellbock => [1.2, 0.62, 0.8],
        Dingart::Lieferwagen => [1.0, 1.15, 2.55],
        Dingart::Auto => [0.88, 0.70, 2.15],
        Dingart::Traktor => [1.0, 1.2, 1.65],
        Dingart::Bagger => [1.25, 1.4, 2.0],
        _ => return None,
    })
}

/// how large a rock is (times its model)
pub fn felsgroesse(wurf: u16) -> f32 {
    0.6 + (wurf & 255) as f32 / 160.0
}

/// a wall one does not drive or walk through: half its thickness
fn mauer_halb(a: Zaunart, hoch: f32) -> Option<f64> {
    match a {
        Zaunart::Stadtmauer => Some(0.7),
        Zaunart::Kaimauer => Some(0.4),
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
            for (q, g) in o.bestand.gassen.iter().enumerate() {
                for (p, w) in g.punkte.windows(2).enumerate() {
                    let (a, b, c, d) = strecke(m, w[0], w[1], g.halb + g.gehweg);
                    hin(a, b, c, d, (Sorte::Gasse, n, q as u32, p as u32));
                }
            }
            for (q, z) in o.bestand.zaeune.iter().enumerate().filter(|z| mauer_halb(z.1.art, z.1.hoch).is_some()) {
                for (p, w) in z.punkte.windows(2).enumerate() {
                    let (a, b, c, d) = strecke(m, w[0], w[1], 0.8);
                    hin(a, b, c, d, (Sorte::Zaun, n, q as u32, p as u32));
                }
            }
            for (q, d) in o.bestand.dinge.iter().enumerate() {
                if let Some(h) = ding_halb(d.art, d.wurf) {
                    let r = h[0].max(h[2]) as f32;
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

/// a windmill grows narrower upwards
fn muehle(o: P, t: &Trakt, tiefst: f64, null: f64, v: &mut Vec<(Shape, Iso)>) {
    trakt_schlank(o, t, tiefst, null, if t.hat(merkmal::RUND) { 0.68 } else { 1.0 }, v);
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
    if t.dach == Dachform::Ohne && !rund && br > 2.0 && ti > 2.0 {
        // (walls alone: one stands in between)
        for (x, z, a, b) in [(0.0, ti - 0.2, br, 0.2), (0.0, 0.2 - ti, br, 0.2), (br - 0.2, 0.0, 0.2, ti), (0.2 - br, 0.0, 0.2, ti)] {
            v.push((Shape::cuboid(Vec3::new(a, 0.5 * (traufe - fuss), b)), Iso::new(m + Vec3::new(0.0, 0.5 * (traufe + fuss), 0.0) + rot.rotate(Vec3::new(x, 0.0, z)), rot)));
        }
        return;
    }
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
                for (s, c) in [(-1.0, -0.6), (1.0, -0.6), (1.0, 0.6), (-1.0, 0.6)] {
                    hin(s * la, c * lc, traufe + 0.8 * dach);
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

/// a piece of a bridge between two of its cross sections: the deck, along both its sides the walls
fn bruecke_stueck(a: [Vec3; 2], b: [Vec3; 2], waende: bool, v: &mut Vec<(Shape, Iso)>) {
    deck(a, b, DECK, v);
    if !waende {
        return;
    }
    let hoch = Vec3::new(0.0, BRUESTUNG[1], 0.0);
    for s in 0..2 {
        let innen = |q: [Vec3; 2]| { let d = q[1 - s] - q[s]; q[s] + d * (BRUESTUNG[0] / d.length().max(1.0)) };
        deck([a[s] + hoch, innen(a) + hoch], [b[s] + hoch, innen(b) + hoch], BRUESTUNG[1] + 0.3, v);
    }
}

fn bruecke(land: Land, b: &Bruecke, luecke: Option<[f32; 2]>, v: &mut Vec<(Shape, Iso)>) {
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
    for i in 0..n.saturating_sub(1) {
        let (a, b, wa, wb) = (schnitt(i), schnitt(i + 1), orte[i], orte[i + 1]);
        let l = wb - wa;
        if l < 0.02 {
            continue;
        }
        let Some([g0, g1]) = luecke else {
            bruecke_stueck(a, b, waende, v);
            continue;
        };
        // (what is left of this piece before the gap and behind it)
        if g0 > wa + 0.1 {
            bruecke_stueck(a, zwischen(a, b, ((g0 - wa) / l).min(1.0)), waende, v);
        }
        if g1 < wb - 0.1 {
            bruecke_stueck(zwischen(a, b, ((g1 - wa) / l).max(0.0)), b, waende, v);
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
fn drehung([x, y, z]: [Vec3; 3]) -> Quat {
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
fn tunnel(t: &Tunnel, q: usize, v: &mut Vec<(Shape, Iso)>) {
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
    let mut teil = |a: f64, b: f64, h: f64, dick: f64| deck(schnitt(q, a, b, h), schnitt(q + 1, a, b, h), dick, v);
    teil(-halb - TUNNELWAND, halb + TUNNELWAND, 0.0, DECK);
    teil(-halb - TUNNELWAND, halb + TUNNELWAND, hoch + TUNNELWAND, TUNNELWAND);
    teil(-halb - TUNNELWAND, -halb, hoch, hoch);
    teil(halb, halb + TUNNELWAND, hoch, hoch);
}

/// the land's surface goes through a tunnel there (at its mouths: between its floor and the top of its ceiling): no ground in that place
pub fn loch(t: &Tunnel, q: usize, x: f64, z: f64, tief: f64, hoch: f64) -> bool {
    let (a, b) = (t.linie[q], t.linie[q + 1]);
    let l = landstrich::lot(x as f32, z as f32, a.0 .0, a.0 .1, b.0 .0, b.0 .1);
    let y = (a.1 + (b.1 - a.1) * l[1]) as f64;
    let r = t.halb + 0.45;
    l[0] < r * r && hoch > y + 0.03 && tief < y + TUNNELHOCH[usize::from(!t.klasse.strasse())] + TUNNELWAND - 0.1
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
    rand: Vec<BodyId>,
    staemme: Vec<(Stamm, f32, Option<BodyId>)>,
    /// what stands on it and on others too
    was: Vec<Schluessel>,
    bis: u64,
}

/// one that is being made: its rows so far, then what stands on it
struct Bau {
    h: Vec<f32>,
    bahnen: Vec<Fahrbahn>,
    /// streets: a, b, half their width with the pavements
    gassen: Vec<(P, P, f32)>,
    was: Vec<Schluessel>,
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
    platt: BTreeSet<Schluessel>,
    /// bridges blown up in this game: which of Korb::bruecken, from where to where their decks are gone (m along them)
    pub gesprengt: BTreeMap<u32, [f32; 2]>,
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
}

fn stelle(s: &Stamm) -> (i32, i32) {
    (ab(s.x as f64 * 10.0 + 0.5), ab(s.z as f64 * 10.0 + 0.5))
}

/// how thick a place's tree is (its radius at the ground), as the picture draws it
fn dick(hoch: f32) -> f32 {
    0.018 * hoch
}

/// fallen trees kept for the picture
const GEFALLEN: usize = 400;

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
            platt: BTreeSet::new(),
            gesprengt: BTreeMap::new(),
            gepflanzt: Vec::new(),
            gemacht: 0,
            sofort: 0,
            hoehen: 0,
            messen: None,
            zeiten: [0; 4],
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
            let vorher = (b.h.len() / N, b.da);
            let ganz = self.weiter(sim, q, &mut b, zeilen, koerper);
            zeilen -= (b.h.len() / N - vorher.0).min(zeilen);
            koerper -= (b.da - vorher.1).min(koerper);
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
        self.zeiten[3] = self.messen.map_or(0, |f| f()) - t2;
    }

    fn hergeben(&mut self, was: &[Schluessel]) {
        for s in was {
            let weg = self.gemeinsam.get_mut(s).is_some_and(|g| { g.1 -= 1; g.1 == 0 });
            if weg {
                if let Some(g) = self.gemeinsam.remove(s) {
                    self.fort.extend(g.0);
                }
            }
        }
    }

    fn beginnen(&self, (i, k): (i32, i32)) -> Bau {
        let l = self.land.0;
        let kasten = [i as f32 * SEITE as f32, k as f32 * SEITE as f32, (i + 1) as f32 * SEITE as f32, (k + 1) as f32 * SEITE as f32];
        let mut b = Bau { h: Vec::with_capacity(N * N), bahnen: l.fahrbahnen(kasten), gassen: Vec::new(), was: Vec::new(), staemme: l.staemme(kasten), da: 0, fertig: Vec::new(), bis: 0 };
        let drin = |x: f32, z: f32| x >= kasten[0] && x < kasten[2] && z >= kasten[1] && z < kasten[3];
        b.staemme.extend(self.gepflanzt.iter().filter(|s| drin(s.x, s.z)));
        for s in self.korb.auf(i, k) {
            if s.1 == FERNE {
                b.staemme.push(self.korb.ferne[s.2 as usize]);
                continue;
            }
            let o = &l.orte[s.1 as usize];
            match s.0 {
                Sorte::Gasse => {
                    let g = &o.bestand.gassen[s.2 as usize];
                    let p = |n: usize| (g.punkte[n].0 + o.x, g.punkte[n].1 + o.z);
                    b.gassen.push((p(s.3 as usize), p(s.3 as usize + 1), g.halb + g.gehweg));
                }
                Sorte::Baum => {
                    let t = &o.bestand.baeume[s.2 as usize];
                    b.staemme.push(Stamm { x: o.x + t.x, z: o.z + t.z, r: dick(t.hoch), hoch: t.hoch, art: t.art });
                }
                _ => b.was.push(s),
            }
        }
        b
    }

    /// on with it: so many rows, then so many bodies -> all of it is there
    fn weiter(&mut self, sim: &mut Simulation, (i, k): (i32, i32), b: &mut Bau, zeilen: usize, koerper: usize) -> bool {
        let (x0, z0) = (i as f64 * SEITE, k as f64 * SEITE);
        let mut n = 0;
        while b.h.len() < N * N && n < zeilen {
            let z = z0 + (b.h.len() / N) as f64;
            for j in 0..N {
                let x = x0 + j as f64;
                let mut h = fern(Some(self.land), x, z) as f32;
                let (fx, fz) = (x as f32, z as f32);
                for f in &b.bahnen {
                    if let Some(y) = f.hoehe(fx, fz) {
                        h = h.max(y);
                    }
                }
                if b.gassen.iter().any(|g| landstrich::point_segment_dist_sq(fx, fz, g.0 .0, g.0 .1, g.1 .0, g.1 .1) <= g.2 * g.2) {
                    h += GASSENHUB;
                }
                b.h.push(h);
            }
            self.hoehen += N as u64;
            n += 1;
        }
        if b.h.len() < N * N {
            return false;
        }
        for _ in 0..koerper {
            if b.da < b.was.len() {
                let s = b.was[b.da];
                b.da += 1;
                match self.gemeinsam.get_mut(&s) {
                    Some(g) => g.1 += 1,
                    None => {
                        let v = self.koerper(sim, s);
                        self.gemeinsam.insert(s, (v, 1));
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
        let boden = self.netz(i, k, &b).or_else(|| TriMesh::from_heights(N, N, 1.0, b.h).ok()).and_then(|m| sim.add(RigidBody::fixed(Shape::mesh(m), Iso::at(Vec3::new(i as f64 * SEITE, 0.0, k as f64 * SEITE))).with_layers(EBENE_WELT, u32::MAX)).ok());
        self.gemacht += 1;
        self.zeiten[2] = self.messen.map_or(0, |f| f()) - t0;
        // (a height that is none: the land has no such places)
        let Some(boden) = boden else { return };
        self.kacheln.insert((i, k), Kachel { boden, rand, staemme: b.fertig, was: b.was, bis: b.bis });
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
        let mut v = Vec::new();
        if self.platt.contains(&s) {
            return Vec::new();
        }
        let l = self.land.0;
        let boden = |x: f32, z: f32| fern(Some(self.land), x as f64, z as f64);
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
                    _ => trakt,
                };
                for t in teile {
                    form((o.x, o.z), t, lo - 0.6, hi + 0.15, &mut v);
                }
            }
            Sorte::Zaun => {
                let o = &l.orte[a as usize];
                let z = &o.bestand.zaeune[n as usize];
                let (p, e) = (z.punkte[q as usize], z.punkte[q as usize + 1]);
                let (ya, ye) = (boden(o.x + p.0, o.z + p.1), boden(o.x + e.0, o.z + e.1));
                let (dx, dz) = ((e.0 - p.0) as f64, (e.1 - p.1) as f64);
                let lang = sqrt(dx * dx + dz * dz);
                if let Some(halb) = mauer_halb(z.art, z.hoch).filter(|_| lang > 0.05) {
                    let (u, h) = (ya.min(ye) - 0.4, ya.max(ye) + z.hoch as f64);
                    let m = Vec3::new((o.x + 0.5 * (p.0 + e.0)) as f64, 0.5 * (u + h), (o.z + 0.5 * (p.1 + e.1)) as f64);
                    v.push((Shape::cuboid(Vec3::new(0.5 * lang, 0.5 * (h - u), halb)), Iso::new(m, Quat::from_axis_angle(Vec3::Y, physics::math::atan2(-dz, dx)))));
                }
            }
            Sorte::Ding => {
                let o = &l.orte[a as usize];
                let d = &o.bestand.dinge[n as usize];
                if let Some([x, y, z]) = ding_halb(d.art, d.wurf) {
                    let m = Vec3::new((o.x + d.x) as f64, boden(o.x + d.x, o.z + d.z) + y, (o.z + d.z) as f64);
                    v.push((Shape::cuboid(Vec3::new(x, y, z)), Iso::new(m, Quat::from_axis_angle(Vec3::Y, physics::math::atan2(d.hin.0 as f64, d.hin.1 as f64)))));
                }
            }
            Sorte::Bruecke => {
                let b = &self.korb.bruecken[n as usize];
                bruecke(self.land, b, self.gesprengt.get(&n).copied().or(b.luecke), &mut v);
            }
            Sorte::Tunnel => tunnel(&self.korb.tunnel[n as usize], q as usize, &mut v),
            Sorte::Rampe => {
                let o = &l.orte[a as usize];
                let r = &o.bestand.rampen[n as usize];
                bloecke(&r.koerper((o.x, o.z), boden(o.x + r.x, o.z + r.z) as f32), &mut v);
            }
            Sorte::Gasse | Sorte::Baum => {}
        }
        v.into_iter().filter_map(|(s, iso)| sim.add(RigidBody::fixed(s, iso).with_layers(EBENE_WELT, u32::MAX)).ok()).collect()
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
        self.liegt.insert(stelle(&s.0));
        if self.gefallen.len() >= GEFALLEN {
            self.gefallen.remove(0);
        }
        self.gefallen.push(Landfall { stamm: s.0, y: s.1, seit: 0.0, hin });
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
        alle.len() as u32
    }

    /// (Karte::unter) what a vehicle pushes down: the trees under a box on the ground; one as heavy as a tank garden walls, cars and lesser things
    /// too -> how many
    pub fn unter(&mut self, sim: &mut Simulation, m: Vec3, vorn: [f64; 2], halb: [f64; 2], v: [f64; 2], masse: f64) -> u32 {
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
        let mut n = alle.len() as u32;
        if masse > 20_000.0 {
            let l = self.land.0;
            let mut platt: Vec<Schluessel> = Vec::new();
            for k in kachel(m.z - r)..=kachel(m.z + r) {
                for i in kachel(m.x - r)..=kachel(m.x + r) {
                    let Some(q) = self.kacheln.get(&(i, k)) else { continue };
                    for s in q.was.iter().filter(|s| matches!(s.0, Sorte::Zaun | Sorte::Ding) && !self.platt.contains(s)) {
                        let o = &l.orte[s.1 as usize];
                        let trifft = if s.0 == Sorte::Zaun {
                            let z = &o.bestand.zaeune[s.2 as usize];
                            let (a, b) = (z.punkte[s.3 as usize], z.punkte[s.3 as usize + 1]);
                            let lang = sqrt(((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1)) as f64);
                            let n = (lang / 0.7) as usize + 1;
                            matches!(z.art, Zaunart::Mauer | Zaunart::Bruchsteinmauer) && z.hoch < 2.6 && (0..=n).any(|j| { let t = j as f32 / n as f32; im_weg((o.x + a.0 + (b.0 - a.0) * t) as f64, (o.z + a.1 + (b.1 - a.1) * t) as f64, 0.25) })
                        } else {
                            let d = &o.bestand.dinge[s.2 as usize];
                            matches!(d.art, Dingart::Auto | Dingart::Lieferwagen | Dingart::Wachhaus | Dingart::Prellbock | Dingart::Traktor) && ding_halb(d.art, d.wurf).is_some_and(|h| {
                                // (all along it: a parked car is met at its nose, not at its middle)
                                let (x, z, lang) = ((o.x + d.x) as f64, (o.z + d.z) as f64, (h[2] - h[0]).max(0.0));
                                (-2..=2).any(|k| { let t = 0.5 * k as f64 * lang; im_weg(x + d.hin.0 as f64 * t, z + d.hin.1 as f64 * t, 0.8 * h[0].min(h[2])) })
                            })
                        };
                        if trifft && !platt.contains(s) {
                            platt.push(*s);
                        }
                    }
                }
            }
            for s in platt {
                if let Some(g) = self.gemeinsam.get_mut(&s) {
                    for k in g.0.drain(..) {
                        sim.remove(k);
                    }
                }
                self.platt.insert(s);
                n += 1;
            }
        }
        n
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

    /// is this wall or thing of a place run over: the picture's question (`zaun`: a piece of a wall, its number and the piece's; else a thing's)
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
