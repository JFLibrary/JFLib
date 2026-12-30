// startplatz -- (the region) where one stands when the battle for a town begins, so that one sees the town at once (feuerauftrag.rs, Spiel::stadtgefecht)
//
//   Startplatz     at the town's edge, in the middle of it, beside the guns
//   Umsicht        how high everything about the town stands, by squares of some metres: the land, what grows on it, roofs or what is left of them,
//                  crowns.  With it a picture from a place costs some microseconds, so that thousands of places are compared
//   schau          that picture: how much of it whole and damaged houses fill
//   suchen         the best place of a kind -> where one stands, what one looks at
//
// At the edge: 80 to 250 m before the first houses, outside of what is fired at, on open ground where nothing high grows and nothing near is in the way,
// there where houses fill the most of the picture; damaged ones count more.  Where no field shows enough of the town, on the last street before it, looking in.  In the middle: on a pavement, nothing on it, no rubble, away from where the first shells come down, along the
// street.  The same town with the same damage gives the same place, on however many hands it is looked for.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::sync::Arc;
use alloc::vec::Vec;

use landstrich::typen::{Baumart, Decke, Dingart, Frucht, Gassenart};
use landstrich::wege::Streifen;
use landstrich::Werk;
use physics::math::{sincos, sqrt};
use physics::Vec3;

use crate::flugplatz::Land;
use crate::land_boden::{auf_karte, ding_halb, fest, im_land, LandBoden};
use crate::zerstoerung::{Klasse, Reste};

type P = [f64; 2];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Startplatz {
    #[default]
    Mitte,
    Rand,
    Geschuetze,
}

/// so far before the first houses one stands at the edge (m)
pub const VOR_DEN_HAEUSERN: P = [80.0, 250.0];
/// at least so far beside the places the first shells are meant for one stands in the middle (m)
pub const NEBEN_DEM_ZIEL: f64 = 120.0;
/// in the middle houses stand on both sides of him, no farther (m)
pub const ZWISCHEN_HAEUSERN: f64 = 30.0;
/// so far outside of an area that is fired at one stands at the edge (m)
const NEBEN_DEM_GEBIET: f64 = 150.0;
/// how high one's eyes are (m)
const AUGE: f64 = 1.7;
/// so far ahead nothing stands higher than one's eyes at the edge (m)
const NAH: f64 = 30.0;
/// so much of the picture houses fill at least, damaged ones where there are any, seen from a field: else one begins on the last street
const GENUG: P = [0.06, 0.035];
/// a wall nearer than that is no view of the town (m)
const WAND: f64 = 15.0;
/// in the middle of the town houses fill so much of the picture, if there is such a place: not at a bridge or a park
const DICHT: f64 = 0.14;
/// in the town: so near its middle, if there is any place (m)
const MITTEN: f64 = 480.0;
/// ... on the last street so far from a shelter, a kiosk (m)
const FREI_VON_GROSSEM: f64 = 9.0;
/// on the last street so many of a hundred houses lie ahead: the first of these for which there is a place that shows enough of the town, and enough of
/// what happened to it (parts of the picture; burnt out or fallen: broken panes and a hole here and there do not show at the first glance)
const AUSSEN: [usize; 3] = [97, 94, 88];
const STRASSE: P = [0.24, 0.13];
/// the picture: the half of its height (62 degrees), how wide it is to its height
const HALBES_BILD: f64 = 0.600_86;
const BREIT: f64 = 16.0 / 9.0;
/// ... its rows of which houses fill something: where they begin (a slope), how high one is
const ZEILEN: P = [-0.12, 0.0057];

/// what is fired at: the areas (middle, half their width), the places the first shells are meant for
pub struct Beschossen<'a> {
    pub gebiete: &'a [(P, f64)],
    pub stellen: &'a [P],
}

/// what lies there of trees, lamps, other things that fell: from its foot to its top, how wide
fn liegendes(land: Land, b: Option<&LandBoden>) -> Vec<(P, P, f64)> {
    let Some(b) = b else { return Vec::new() };
    let lang = |p: P, hin: P, l: f64| [p[0] + hin[0] * l, p[1] + hin[1] * l];
    let mut v: Vec<(P, P, f64)> = b.gefallen.iter().map(|f| { let (p, h) = ([f.stamm.x as f64, f.stamm.z as f64], f.stamm.hoch as f64); (p, lang(p, f.hin, h), 0.24 * h) }).collect();
    v.extend(b.umgelegt().0.gekippt.iter().map(|k| { let o = &land.0.orte[k.0 as usize]; let d = &o.bestand.dinge[k.1 as usize]; let p = [(o.x + d.x) as f64, (o.z + d.z) as f64]; let h = crate::land_boden::masthoehe(d.art); (p, lang(p, k.2, h), if h < 2.4 { 0.3 } else { 0.8 }) }));
    v
}

fn weit(a: P, b: P) -> f64 {
    let (x, z) = (a[0] - b[0], a[1] - b[1]);
    sqrt(x * x + z * z)
}

/// how far a place is from a straight line's piece
fn zur_strecke(p: P, a: P, b: P) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let l = d[0] * d[0] + d[1] * d[1];
    let t = if l > 0.0 { (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l).clamp(0.0, 1.0) } else { 0.0 };
    weit(p, [a[0] + d[0] * t, a[1] + d[1] * t])
}

/// the heights about a town by squares
struct Umsicht {
    von: P,
    je: f64,
    n: usize,
    boden: Vec<f32>,
    /// the top of what stands there without a gap under it: walls, a wood (as high as the ground: nothing)
    oben: Vec<f32>,
    /// a single tree's crown: from here to there one does not look through it
    krone: Vec<[f32; 2]>,
    /// what of it is a house, how high the field stands (m)
    was: Vec<Was>,
    wuchs: Vec<f32>,
}

/// what stands at a place, for the picture
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Was {
    Sonst,
    Heil,
    Loecher,
    Ruine,
}

struct Stelle {
    /// the ground with what grows on it, the top of what stands there
    boden: f32,
    oben: f32,
    was: Was,
    krone: [f32; 2],
}

/// how much of the picture (0 .. 1) houses fill: whole ones, with holes, burnt or fallen
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Anteil {
    pub heil: f64,
    pub loecher: f64,
    pub ruinen: f64,
    /// nothing near is in the way
    pub frei: bool,
}

impl Anteil {
    pub fn haeuser(&self) -> f64 {
        self.heil + self.kaputt()
    }

    pub fn kaputt(&self) -> f64 {
        self.loecher + self.ruinen
    }

    /// what it is worth to look at
    fn wert(&self) -> f64 {
        self.heil + 2.0 * self.loecher + 8.0 * self.ruinen
    }
}

/// the picture from an eye: column by column from him to the distance, what is nearer hides what is behind it; houses count from
/// `ab` on.  `an`: what stands at a place
fn schau(auge: Vec3, hin: P, spalten: usize, schritt: f64, [ab, bis]: P, an: &dyn Fn(f64, f64) -> Option<Stelle>) -> Anteil {
    let zeile = |y: f32, d: f64| (((y as f64 - auge.y) / d - ZEILEN[0]) / ZEILEN[1] + 0.5).clamp(0.0, 128.0) as u32;
    let unter = |n: u32| if n >= 128 { u128::MAX } else { (1u128 << n) - 1 };
    let (mut voll, mut frei) = ([0u32; 4], true);
    for s in 0..spalten {
        let x = ((s as f64 + 0.5) / spalten as f64 * 2.0 - 1.0) * HALBES_BILD * BREIT;
        let r = [hin[0] - hin[1] * x, hin[1] + hin[0] * x];
        let lang = sqrt(1.0 + x * x);
        let (mut zu, mut d) = (0u128, 2.5 / lang);
        while d * lang < bis && zu != u128::MAX {
            let Some(q) = an(auge.x + r[0] * d, auge.z + r[1] * d) else { break };
            let krone = q.krone[1] > q.krone[0];
            frei &= d * lang > NAH || q.boden.max(q.oben) as f64 <= auge.y && !(krone && q.krone[1] as f64 > auge.y);
            zu |= unter(zeile(q.boden, d));
            let neu = unter(zeile(q.oben, d)) & !zu;
            if d * lang > ab {
                voll[q.was as usize] += neu.count_ones();
            }
            zu |= neu;
            if krone {
                zu |= unter(zeile(q.krone[1], d)) & !unter(zeile(q.krone[0], d));
            }
            d += schritt / lang;
        }
    }
    let von = |n: u32| f64::from(n) * ZEILEN[1] / (2.0 * HALBES_BILD * spalten as f64);
    Anteil { heil: von(voll[1]), loecher: von(voll[2]), ruinen: von(voll[3]), frei }
}

/// how high a field stands (m)
fn wuchs(f: Frucht) -> f32 {
    use Frucht::*;
    match f {
        Hopfen => 6.6,
        Obstwiese => 4.0,
        Mais => 2.3,
        Wein => 2.0,
        Sonnenblumen => 1.9,
        Roggen | Raps => 1.3,
        Spargel => 1.1,
        Weizen | Gerste | Hafer => 0.9,
        Rueben | Kartoffeln | Kohl | Lavendel => 0.5,
        _ => 0.2,
    }
}

fn wuchs_an(land: Land, x: f32, z: f32) -> f32 {
    let f = &land.0.fluren;
    if f.decke(x, z) == Decke::Feld && land.0.wege.an(x, z).is_none() { f.feld(x, z).map_or(0.0, |f| wuchs(f.frucht)) } else { 0.0 }
}

/// whose walls stand there, and how
fn was_an(land: Land, b: Option<&LandBoden>, x: f64, z: f64) -> Was {
    let Some(nr) = crate::zerstoerung::treffer::haus_an(land, x, z, 0.0) else { return Was::Sonst };
    match b.and_then(|b| b.zerstoerung.haus(nr)).map_or(Klasse::Heil, |s| s.klasse) {
        Klasse::Heil => Was::Heil,
        Klasse::Loecher => Was::Loecher,
        _ => Was::Ruine,
    }
}

impl Umsicht {
    fn neu(land: Land, werk: &Werk, b: Option<&LandBoden>, liegt: &[(P, P, f64)], ort: usize, halb: f64, je: f64) -> Umsicht {
        let l = land.0;
        let o = &l.orte[ort];
        let von = [o.x as f64 - halb, o.z as f64 - halb];
        let n = (2.0 * halb / je) as usize;
        let reste: Option<Arc<Reste>> = b.map(|b| b.zerstoerung.reste());
        let zeilen = werk.alle(n, &|k| {
            (0..n).map(|i| {
                let (x, z) = (von[0] + (i as f64 + 0.5) * je, von[1] + (k as f64 + 0.5) * je);
                let y = fest(land, x, z) as f32;
                let (fx, fz) = (x as f32, z as f32);
                let haus = l.dach(fx, fz) > 0.0;
                let hoch = reste.as_ref().map_or_else(|| l.dach(fx, fz), |r| r.dach(land, fx, fz)).max(l.kronen(fx, fz));
                (y, y + hoch, if haus { was_an(land, b, x, z) } else { Was::Sonst }, if haus { 0.0 } else { wuchs_an(land, fx, fz) })
            }).collect::<Vec<_>>()
        });
        let mut u = Umsicht { von, je, n, boden: Vec::with_capacity(n * n), oben: Vec::with_capacity(n * n), krone: alloc::vec![[f32::MAX, f32::MIN]; n * n], was: Vec::with_capacity(n * n), wuchs: Vec::with_capacity(n * n) };
        for z in &zeilen {
            u.boden.extend(z.iter().map(|q| q.0));
            u.oben.extend(z.iter().map(|q| q.1));
            u.was.extend(z.iter().map(|q| q.2));
            u.wuchs.extend(z.iter().map(|q| q.3));
        }
        // ---- the trees that stand by themselves: the town's own, those along roads and fields (a wood is in `oben` already)
        // (not those that lie)
        let zelle = |p: P| ((p[0] * 4.0) as i64, (p[1] * 4.0) as i64);
        let fort: BTreeSet<(i64, i64)> = liegt.iter().map(|q| zelle(q.0)).collect();
        for b in &o.bestand.baeume {
            let p = [(o.x + b.x) as f64, (o.z + b.z) as f64];
            if !fort.contains(&zelle(p)) {
                u.baum(p, b.hoch, b.art);
            }
        }
        let kasten = 120.0;
        let m = (2.0 * halb / kasten) as usize + 1;
        let staemme = werk.alle(m * m, &|q| {
            let (x, z) = (von[0] + (q % m) as f64 * kasten, von[1] + (q / m) as f64 * kasten);
            let wald = [0.0, 0.5, 1.0].iter().all(|a| [0.0, 0.5, 1.0].iter().all(|b| l.fluren.decke((x + a * kasten) as f32, (z + b * kasten) as f32).wald()));
            if wald { Vec::new() } else { l.staemme([x as f32, z as f32, (x + kasten) as f32, (z + kasten) as f32]) }
        });
        for s in staemme.iter().flatten().filter(|s| !fort.contains(&zelle([s.x as f64, s.z as f64]))) {
            u.baum([s.x as f64, s.z as f64], s.hoch, s.art);
        }
        u
    }

    fn nr(&self, p: P) -> Option<usize> {
        let (x, z) = ((p[0] - self.von[0]) / self.je, (p[1] - self.von[1]) / self.je);
        (x >= 0.0 && z >= 0.0 && x < self.n as f64 && z < self.n as f64).then(|| z as usize * self.n + x as usize)
    }

    fn baum(&mut self, p: P, hoch: f32, art: Baumart) {
        let busch = matches!(art, Baumart::Strauch | Baumart::Hasel | Baumart::Latsche | Baumart::Wacholder);
        let r = (0.17 * hoch as f64).max(0.5 * self.je);
        let n = (r / self.je) as i32 + 1;
        for k in -n..=n {
            for i in -n..=n {
                let d = [f64::from(i) * self.je, f64::from(k) * self.je];
                if d[0] * d[0] + d[1] * d[1] > r * r {
                    continue;
                }
                if let Some(q) = self.nr([p[0] + d[0], p[1] + d[1]]) {
                    let b = self.boden[q];
                    let c = &mut self.krone[q];
                    *c = [c[0].min(b + if busch { 0.0 } else { 0.22 * hoch }), c[1].max(b + hoch)];
                }
            }
        }
    }

    /// open to the sky up to so high: no wall, no crown
    fn luftig(&self, p: P, hoch: f32) -> bool {
        self.nr(p).is_some_and(|q| self.oben[q] - self.boden[q] < 0.5 && self.krone[q][0] > self.boden[q] + hoch)
    }

    fn an(&self, x: f64, z: f64) -> Option<Stelle> {
        self.nr([x, z]).map(|q| Stelle { boden: self.boden[q] + self.wuchs[q], oben: self.oben[q], was: self.was[q], krone: self.krone[q] })
    }

    /// from an eye to a place `ziel` m away at a height one sees something, up to so far before it
    fn sieht(&self, auge: Vec3, ziel: Vec3, davor: f64) -> bool {
        let d = ziel - auge;
        let lang = sqrt(d.x * d.x + d.z * d.z);
        let n = (lang / (0.8 * self.je)) as usize + 1;
        for i in 1..n {
            let t = i as f64 / n as f64;
            if t * lang > lang - davor {
                break;
            }
            if t * lang < 2.0 {
                continue;
            }
            let p = auge + d * t;
            let Some(q) = self.nr([p.x, p.z]) else { return false };
            let y = p.y as f32;
            if y < self.oben[q] || y > self.krone[q][0] && y < self.krone[q][1] {
                return false;
            }
        }
        true
    }
}

/// a house as one looks for it from afar
struct Haus {
    /// a point of its upper part
    ort: Vec3,
    r: f64,
    wert: f64,
}

/// grows to one's hips and higher, or one does not stand in it
pub fn hoch(f: Frucht) -> bool {
    use Frucht::*;
    matches!(f, Weizen | Gerste | Roggen | Hafer | Mais | Raps | Sonnenblumen | Wein | Hopfen | Obstwiese | Spargel | Moor)
}

/// a battle was here: more than a quarter of its houses are damaged
fn beschaedigt(land: Land, b: Option<&LandBoden>, ort: usize) -> bool {
    // (more than the ruins there are in many a town without a battle)
    let n = land.0.orte[ort].bestand.haeuser.len();
    b.is_some_and(|b| (0..n).filter(|n| b.zerstoerung.haus((ort as u16, *n as u32)).is_some_and(|s| s.klasse != Klasse::Heil)).count() * 4 > n)
}

/// what the damage is worth to look at
fn wert(k: Klasse) -> f64 {
    match k {
        Klasse::Heil => 1.0,
        Klasse::Loecher => 2.5,
        _ => 6.0,
    }
}

fn haeuser(land: Land, b: Option<&LandBoden>, ort: usize) -> Vec<Haus> {
    let o = &land.0.orte[ort];
    o.bestand.haeuser.iter().enumerate().filter_map(|(n, h)| {
        let t = o.bestand.teile(h).first()?;
        let (x, z) = (o.x + t.x, o.z + t.z);
        let s = b.and_then(|b| b.zerstoerung.haus((ort as u16, n as u32)));
        let hoch = b.map_or_else(|| land.0.dach(x, z), |b| b.dach(x, z)).max(3.0);
        Some(Haus { ort: Vec3::new(x as f64, fest(land, x as f64, z as f64) + 0.75 * hoch as f64, z as f64), r: h.r as f64, wert: wert(s.map_or(Klasse::Heil, |s| s.klasse)) })
    }).collect()
}

/// the best place of a kind (None: beside the guns, or there is none); `sonne`: which way the sun stands ([0, 0]: nowhere), better at one's back: before
/// it a town is a dark line -> where one stands, what one looks at
pub fn suchen(land: Land, werk: &Werk, b: Option<&LandBoden>, ort: usize, platz: Startplatz, ziel: &Beschossen, sonne: P) -> Option<(Vec3, Vec3)> {
    let n = weit(sonne, [0.0; 2]);
    let sonne = if n > 0.05 { [sonne[0] / n, sonne[1] / n] } else { [0.0; 2] };
    match platz {
        Startplatz::Rand => rand(land, werk, b, ort, ziel, sonne).or_else(|| gehweg(land, werk, b, ort, ziel, sonne, true)),
        Startplatz::Mitte => gehweg(land, werk, b, ort, ziel, sonne, false),
        Startplatz::Geschuetze => None,
    }
}

/// nothing lies there: neither rubble nor a crater
fn eben(b: Option<&LandBoden>, p: P, bis: f64) -> bool {
    b.is_none_or(|b| [[0.0, 0.0], [1.4, 0.0], [-1.4, 0.0], [0.0, 1.4], [0.0, -1.4]].iter().all(|d| b.zerstoerung.auflage.an(p[0] + d[0], p[1] + d[1]).abs() <= bis))
}

/// no trunk so near
fn kein_stamm(land: Land, ort: usize, p: P, r: f64) -> bool {
    let o = &land.0.orte[ort];
    o.bestand.baeume.iter().all(|b| weit([(o.x + b.x) as f64, (o.z + b.z) as f64], p) > r)
        && land.0.staemme([(p[0] - r) as f32, (p[1] - r) as f32, (p[0] + r) as f32, (p[1] + r) as f32]).iter().all(|s| weit([s.x as f64, s.z as f64], p) > r)
}

fn rand(land: Land, werk: &Werk, b: Option<&LandBoden>, ort: usize, ziel: &Beschossen, sonne: P) -> Option<(Vec3, Vec3)> {
    let l = land.0;
    let o = &l.orte[ort];
    let m = [o.x as f64, o.z as f64];
    let halb = o.gebaut() as f64 + VOR_DEN_HAEUSERN[1] + 60.0;
    let liegt = liegendes(land, b);
    let u = Umsicht::neu(land, werk, b, &liegt, ort, halb, 5.0);
    let alle = haeuser(land, b, ort);
    // ---- open places so far before the first houses
    let raster = 15.0;
    let n = (2.0 * halb / raster) as usize;
    let taugt = |p: P| -> bool {
        let (x, z) = (p[0] as f32, p[1] as f32);
        let vor = alle.iter().map(|h| weit([h.ort.x, h.ort.z], p) - h.r).fold(f64::MAX, f64::min);
        (VOR_DEN_HAEUSERN[0]..=VOR_DEN_HAEUSERN[1]).contains(&vor)
            && ziel.gebiete.iter().all(|g| weit(g.0, p) > g.1 + NEBEN_DEM_GEBIET)
            && !auf_karte(p[0], p[1])
            && im_land(p[0], p[1], 400.0)
            && matches!(l.fluren.decke(x, z), Decke::Feld | Decke::Wiese | Decke::Heide)
            && l.fluren.feld(x, z).is_none_or(|f| !hoch(f.frucht))
            && l.wasser.spiegel(x, z).is_none()
            && l.wege.an(x, z).is_none()
            && l.netz.nah(x, z, 0.0) > 8.0
            && [[0.0, 0.0], [12.0, 0.0], [-12.0, 0.0], [0.0, 12.0], [0.0, -12.0]].iter().all(|d: &P| l.dach((p[0] + d[0]) as f32, (p[1] + d[1]) as f32) == 0.0)
            && [[2.0, 0.0], [-2.0, 0.0], [0.0, 2.0], [0.0, -2.0]].iter().all(|d: &P| (fest(land, p[0] + d[0], p[1] + d[1]) - fest(land, p[0], p[1])).abs() < 0.6)
    };
    let orte: Vec<P> = werk.alle(n, &|k| (0..n).map(|i| [m[0] - halb + (i as f64 + 0.5) * raster, m[1] - halb + (k as f64 + 0.5) * raster]).filter(|p| taugt(*p)).collect::<Vec<_>>()).into_iter().flatten().collect();
    // ---- what one sees from there: every place first in a coarse picture, looking at the town's middle and beside it, the best 200 in a fine one; from a
    // slope one looks over the first row
    let grund = alle.iter().map(|h| fest(land, h.ort.x, h.ort.z)).sum::<f64>() / alle.len().max(1) as f64;
    let bild = |p: P, seiten: i32, spalten: usize| -> (f64, P, Anteil) {
        let y = fest(land, p[0], p[1]);
        let auge = Vec3::new(p[0], y + AUGE, p[1]);
        let w = weit(m, p).max(1.0);
        let d = [(m[0] - p[0]) / w, (m[1] - p[1]) / w];
        let mut best = (-1.0, d, Anteil::default());
        for n in -seiten..=seiten {
            let (s, c) = sincos(f64::from(n) / f64::from(seiten) * 0.6);
            let hin = [d[0] * c - d[1] * s, d[1] * c + d[0] * s];
            let a = schau(auge, hin, spalten, 4.0, [WAND, 800.0], &|x, z| u.an(x, z));
            let g = a.wert() * gegenlicht(hin, sonne) * (1.0 + 0.02 * (y - grund).clamp(0.0, 15.0));
            if a.frei && g > best.0 {
                best = (g, hin, a);
            }
        }
        best
    };
    let mut beste: Vec<(f64, usize)> = werk.alle(orte.len(), &|n| bild(orte[n], 2, 32).0).into_iter().zip(0..).filter(|g| g.0 > 0.0).collect();
    beste.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    beste.truncate(200);
    let mut genau: Vec<((f64, P, Anteil), usize)> = werk.alle(beste.len(), &|n| bild(orte[beste[n].1], 5, 96)).into_iter().zip(beste.iter().map(|b| b.1)).filter(|g| g.0.0 > 0.0).collect();
    genau.sort_by(|a, b| b.0.0.total_cmp(&a.0.0).then(a.1.cmp(&b.1)));
    // (its squares are coarse: whether something near is in the way the land itself says)
    let (p, hin, a) = genau.into_iter().map(|g| (orte[g.1], g.0.1, g.0.2)).find(|(p, hin, _)| {
        eben(b, *p, 0.02) && kein_stamm(land, ort, *p, 4.0) && liegt.iter().all(|s| zur_strecke(*p, s.0, s.1) > s.2 + 4.0) && genau_an(land, b, ort, &liegt, *p, *hin, [WAND, NAH + 1.0]).frei
    })?;
    let kaputt = beschaedigt(land, b, ort);
    if a.haeuser() < GENUG[0] || kaputt && a.kaputt() < GENUG[1] {
        return None;
    }
    let dort = [p[0] + 200.0 * hin[0], p[1] + 200.0 * hin[1]];
    Some((Vec3::new(p[0], fest(land, p[0], p[1]) + 0.05, p[1]), Vec3::new(dort[0], fest(land, dort[0], dort[1]) + 6.0, dort[1])))
}

/// on a pavement, looking along the street: in the middle of the town, or (`aussen`) on the last street, the town before him
fn gehweg(land: Land, werk: &Werk, b: Option<&LandBoden>, ort: usize, ziel: &Beschossen, sonne: P, aussen: bool) -> Option<(Vec3, Vec3)> {
    let l = land.0;
    let o = &l.orte[ort];
    let m = [o.x as f64, o.z as f64];
    let halb = if aussen { o.gebaut() as f64 + 60.0 } else { f64::min(o.gebaut() as f64, 700.0) };
    let liegt = liegendes(land, b);
    let u = Umsicht::neu(land, werk, b, &liegt, ort, halb + 260.0, 2.0);
    let alle = haeuser(land, b, ort);
    // ---- the middle of every pavement, each some metres, with the way its street runs
    let mut stellen: Vec<(P, P)> = Vec::new();
    for g in o.bestand.gassen.iter().filter(|g| g.gehweg - g.gruen >= 1.4 && matches!(g.art, Gassenart::Hauptstrasse | Gassenart::Allee | Gassenart::Strasse | Gassenart::Gasse)) {
        let neben = (g.halb + g.gruen + 0.5 * (g.gehweg - g.gruen)) as f64;
        for s in g.punkte.windows(2) {
            let (a, e) = ([(o.x + s[0].0) as f64, (o.z + s[0].1) as f64], [(o.x + s[1].0) as f64, (o.z + s[1].1) as f64]);
            let lang = weit(a, e);
            if lang < 4.0 {
                continue;
            }
            let h = [(e[0] - a[0]) / lang, (e[1] - a[1]) / lang];
            for i in 0..(lang / 6.0) as usize + 1 {
                let t = f64::min(6.0 * i as f64 + 2.0, lang);
                for q in [-neben, neben] {
                    let p = [a[0] + h[0] * t - h[1] * q, a[1] + h[1] * t + h[0] * q];
                    if weit(p, m) < halb {
                        stellen.push((p, h));
                    }
                }
            }
        }
    }
    // (what is as large as a shelter or a kiosk hides half the street from one who stands beside it)
    let gross: Vec<P> = o.bestand.dinge.iter().filter(|d| matches!(d.art, Dingart::Haltestelle | Dingart::Litfasssaeule | Dingart::Telefonzelle) || ding_halb(d.art, d.wurf).is_some_and(|h| h[0].max(h[2]) > 0.6 && h[1] > 0.8))
        .map(|d| [(o.x + d.x) as f64, (o.z + d.z) as f64]).collect();
    let dinge: Vec<(P, f64)> = o.bestand.dinge.iter().map(|d| ([(o.x + d.x) as f64, (o.z + d.z) as f64], ding_halb(d.art, d.wurf).map_or(0.5, |h| h[0].max(h[2])))).filter(|d| weit(d.0, m) < halb + 10.0).collect();
    let zaeune: Vec<(P, P)> = o.bestand.zaeune.iter().flat_map(|z| z.punkte.windows(2)).map(|s| ([(o.x + s[0].0) as f64, (o.z + s[0].1) as f64], [(o.x + s[1].0) as f64, (o.z + s[1].1) as f64])).filter(|s| weit(s.0, m) < halb + 60.0).collect();
    let taugt = |p: P| -> bool {
        l.wege.an(p[0] as f32, p[1] as f32).is_some_and(|s| s.was == Streifen::Gehweg)
            && ziel.stellen.iter().all(|s| weit(*s, p) > NEBEN_DEM_ZIEL)
            && [[0.0, 0.0], [0.9, 0.0], [-0.9, 0.0], [0.0, 0.9], [0.0, -0.9]].iter().all(|d: &P| l.dach((p[0] + d[0]) as f32, (p[1] + d[1]) as f32) == 0.0)
            // (on the last street no shop's wall and awning beside him)
            && (!aussen || (0..8).all(|n| { let (s, c) = sincos(f64::from(n) * core::f64::consts::FRAC_PI_4); l.dach((p[0] + 3.0 * c) as f32, (p[1] + 3.0 * s) as f32) == 0.0 }))
            && (!aussen || gross.iter().all(|d| weit(*d, p) > FREI_VON_GROSSEM))
            && dinge.iter().all(|d| weit(d.0, p) > d.1 + 0.9)
            && zaeune.iter().all(|s| zur_strecke(p, s.0, s.1) > 0.9)
            // (nothing that fell lies there, no crown hangs down to his head)
            && liegt.iter().all(|s| zur_strecke(p, s.0, s.1) > s.2 + 1.5)
            && u.luftig(p, 3.0)
    };
    // (how good a place is, which way one looks)
    let kaputt = beschaedigt(land, b, ort);
    // (`voraus`: on the last street, so many of a hundred houses ahead)
    let gut = |&(p, h): &(P, P), schutt: f64, dicht: f64, voraus: usize| -> Option<(f64, P)> {
        if !taugt(p) || !eben(b, p, schutt) {
            return None;
        }
        let y = fest(land, p[0], p[1]) + AUGE;
        let auge = Vec3::new(p[0], y, p[1]);
        let nah: Vec<&Haus> = alle.iter().filter(|q| weit([q.ort.x, q.ort.z], p) < 260.0).collect();
        // (a street of the town: houses close by on both sides of it, not a quay or a bridge from where one sees many across the water)
        let seite = |s: f64| nah.iter().any(|q| { let d = [q.ort.x - p[0], q.ort.z - p[1]]; let quer = s * (d[0] * h[1] - d[1] * h[0]); quer > 0.0 && weit(d, [0.0; 2]) - q.r < ZWISCHEN_HAEUSERN && quer > 0.5 * weit(d, [0.0; 2]) });
        if !aussen && (!seite(1.0) || !seite(-1.0)) {
            return None;
        }
        [1.0, -1.0].into_iter().filter_map(|s| {
            let h = [h[0] * s, h[1] * s];
            let hin = |t: f64| { let q = [p[0] + h[0] * t, p[1] + h[1] * t]; Vec3::new(q[0], fest(land, q[0], q[1]) + AUGE, q[1]) };
            let frei = [200.0, 150.0, 110.0, 80.0, 55.0].into_iter().find(|t| u.sieht(auge, hin(*t), 0.0))?;
            let da: f64 = nah.iter().filter(|q| { let d = [q.ort.x - p[0], q.ort.z - p[1]]; (d[0] * h[0] + d[1] * h[1]) / weit(d, [0.0; 2]).max(1.0) > 0.80 && u.sieht(auge, q.ort, q.r + 1.0) }).map(|q| q.wert * f64::min(70.0 / weit([q.ort.x, q.ort.z], p).max(1.0), 1.3)).sum();
            // (houses on both sides count more than the bare road; near the middle, farther from where it hits)
            let fern = ziel.stellen.iter().map(|s| weit(*s, p)).fold(260.0, f64::min);
            // (the camera stands some metres behind him: nothing between them)
            if !u.luftig([p[0] - 3.5 * h[0], p[1] - 3.5 * h[1]], 3.4) {
                return None;
            }
            if aussen {
                // (nearly all of the town lies ahead)
                if alle.iter().filter(|q| (q.ort.x - p[0]) * h[0] + (q.ort.z - p[1]) * h[1] > 0.0).count() * 100 < alle.len() * voraus {
                    return None;
                }
                let a = schau(auge, h, 48, 1.6, [WAND, 400.0], &|x, z| u.an(x, z));
                if dicht > 0.0 && (a.haeuser() < STRASSE[0] || kaputt && a.ruinen < STRASSE[1]) {
                    return None;
                }
                return Some((a.wert() * gegenlicht(h, sonne), h));
            }
            if dicht > 0.0 {
                let a = schau(auge, h, 48, 1.6, [WAND, 400.0], &|x, z| u.an(x, z));
                if a.haeuser() < dicht || kaputt && a.ruinen < STRASSE[1] {
                    return None;
                }
            }
            Some(((da + 0.03 * frei) * (1.0 - 0.3 * (h[0] * sonne[0] + h[1] * sonne[1])) + 0.03 * fern - 0.02 * weit(p, m), h))
        }).max_by(|a, b| a.0.total_cmp(&b.0))
    };
    let mitten = [(0.03, DICHT, 0), (0.15, DICHT, 0), (0.15, 0.0, 0)];
    let strasse = [(0.03, DICHT, AUSSEN[0]), (0.03, DICHT, AUSSEN[1]), (0.03, DICHT, AUSSEN[2]), (0.15, DICHT, AUSSEN[2]), (0.15, 0.0, AUSSEN[2])];
    // (in the middle: a quarter that was in ruins long before lies farther out and shows more of them than where it is fired at)
    let (nah, fern) = (Some(MITTEN).filter(|_| !aussen), Some(f64::MAX));
    [nah, fern].into_iter().flatten().flat_map(|bis| (if aussen { &strasse[..] } else { &mitten[..] }).iter().map(move |s| (bis, *s))).find_map(|(bis, (schutt, dicht, voraus))| {
        let mut v: Vec<(f64, P, usize)> = werk.alle(stellen.len(), &|n| if weit(stellen[n].0, m) < bis { gut(&stellen[n], schutt, dicht, voraus) } else { None }).into_iter().enumerate().filter_map(|(n, g)| g.map(|g| (g.0, g.1, n))).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.2.cmp(&b.2)));
        v.into_iter().map(|g| (stellen[g.2].0, g.1)).find(|g| kein_stamm(land, ort, g.0, 1.3))
    }).map(|(p, h)| {
        // (along the street, a little towards its middle, a little up the fronts)
        let hier = Vec3::new(p[0], b.map_or_else(|| fest(land, p[0], p[1]), |b| b.hoehe(p[0], p[1])) + 0.05, p[1]);
        let dort = [p[0] + 70.0 * h[0], p[1] + 70.0 * h[1]];
        (hier, Vec3::new(dort[0], fest(land, dort[0], dort[1]) + 4.0, dort[1]))
    })
}

/// what a view is worth by where the sun stands: from the side or from behind it does not matter, against it every front is dark
fn gegenlicht(hin: P, sonne: P) -> f64 {
    1.0 - 0.6 * ((hin[0] * sonne[0] + hin[1] * sonne[1] - 0.1) / 0.6).clamp(0.0, 1.0)
}

/// (for the tests) the picture from a place
pub fn anteil(land: Land, b: Option<&LandBoden>, ort: usize, von: Vec3, blick: Vec3) -> Anteil {
    let w = weit([blick.x, blick.z], [von.x, von.z]).max(1.0);
    genau_an(land, b, ort, &liegendes(land, b), [von.x, von.z], [(blick.x - von.x) / w, (blick.z - von.z) / w], [WAND, 800.0])
}

/// the picture from a place, each metre as high as the land itself is there (no squares), with every tree
fn genau_an(land: Land, b: Option<&LandBoden>, ort: usize, liegt: &[(P, P, f64)], von: P, hin: P, [ab, bis]: P) -> Anteil {
    let (l, o) = (land.0, &land.0.orte[ort]);
    let zelle = |x: f64, z: f64| ((x / 12.0) as i64, (z / 12.0) as i64);
    let mut baeume: BTreeMap<(i64, i64), Vec<(P, f64, [f32; 2])>> = BTreeMap::new();
    let kasten = [(von[0] - bis) as f32, (von[1] - bis) as f32, (von[0] + bis) as f32, (von[1] + bis) as f32];
    for (p, h) in o.bestand.baeume.iter().map(|b| ([(o.x + b.x) as f64, (o.z + b.z) as f64], b.hoch)).chain(l.staemme(kasten).iter().map(|s| ([s.x as f64, s.z as f64], s.hoch))) {
        if weit(p, von) < bis + 5.0 && liegt.iter().all(|f| weit(f.0, p) > 0.3) {
            let (r, y) = (0.17 * h as f64, fest(land, p[0], p[1]) as f32);
            let (a, e) = (zelle(p[0] - r, p[1] - r), zelle(p[0] + r, p[1] + r));
            for i in a.0..=e.0 {
                for k in a.1..=e.1 {
                    baeume.entry((i, k)).or_default().push((p, r, [y + 0.22 * h, y + h]));
                }
            }
        }
    }
    let reste = b.map(|b| b.zerstoerung.reste());
    schau(Vec3::new(von[0], fest(land, von[0], von[1]) + AUGE, von[1]), hin, 160, 1.0, [ab, bis], &|x, z| {
        let (fx, fz) = (x as f32, z as f32);
        let y = fest(land, x, z) as f32;
        let haus = l.dach(fx, fz) > 0.0;
        let hoch = reste.as_ref().map_or_else(|| l.dach(fx, fz), |r| r.dach(land, fx, fz)).max(l.kronen(fx, fz));
        let mut krone = [f32::MAX, f32::MIN];
        for b in baeume.get(&zelle(x, z)).into_iter().flatten().filter(|b| weit(b.0, [x, z]) < b.1) {
            krone = [krone[0].min(b.2[0]), krone[1].max(b.2[1])];
        }
        Some(Stelle { boden: y + if haus { 0.0 } else { wuchs_an(land, fx, fz) }, oben: y + hoch, was: if haus { was_an(land, b, x, z) } else { Was::Sonst }, krone })
    })
}
