// bild_land/schuttnetz -- rubble and craters near by: squares of 32 m with a surface of their own over the land, half a metre fine, that runs out into the ground;
// on it what really fell there -- bricks by themselves and in bond, plaster, beams, slabs, bent iron, clods
//
//   netz        a square's surface: rubble by what it is of, a crater's floor under the broken edge of a pavement (krater_land.rs cuts that)
//   schleier    dust and thrown earth over the streets' meshes, which hide what the land's map has of it
//   verteilen   what lies on it: which piece, where, how it leans
//   Schuttnetz  the squares about the eye, made on the queue's threads; the pieces as instances of a few dozen models
//
// Its height is the bodies' ground (Auflage, evenly between the metres) with a hand's breadth of unrest: what one sees is what wheels and feet stand on.

use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game2_core::flugplatz::Land;
use game2_core::land_boden::{auf_karte, fest};
use game2_core::zerstoerung::auflage::Schuttart;
use game2_core::zerstoerung::treffer::haus_an;
use game2_core::zerstoerung::{Belag, Klasse, Krater};
use landstrich::noise::{grad, hash2, smooth};
use physics::{Quat, Vec3};
use render3d::{Instance, InstanceId, Lod, MaterialId, MeshId, MeshViews, Renderer, Scene, Transform};

use super::erde::{Stand, Was, WURF};
use super::haeuser::form::{Bauplatz, Muster};
use super::haeuser::zellen::ab;
use super::haeuser::{farben, schutt, stoffe as hs};
use super::karte::truemmer as kt;
use super::schlange::{Art, Blick, Schlange, Strom, Zeitmass};
use super::schuttstoffe as st;
use super::{krater_land, netz_hin, Stoff, Welt};
use crate::bild_weite::Netz;

pub const SEITE: i32 = 32;
/// squares in steps of half a metre up to the first distance, of a metre up to the second (the last: gone); the pieces on them end at BROCKEN
/// Beyond it only the dust on the streets, as far as those are meshes
const WEIT: [f64; 4] = [74.0, 215.0, 500.0, 540.0];
const BROCKEN: f64 = 86.0;
/// so near the dust's and the earth's edges are worked out twice as fine
const VORN: f64 = 11.0;
/// single bricks, clods, setts no farther than this
const NAH: f64 = 48.0;
/// at most so many pieces in the scene, so many put in a picture
const ZAHL: usize = 6_000;
const JE_BILD: usize = 400;
/// a square that still changes is made no more often than that (µs)
const PAUSE: u64 = 300_000;
/// where the ground is a pavement a crater begins so deep (m): as deep as its broken edge hangs
pub const KANTE: f32 = 0.10;
/// dust ends so far before the edge (krater_land::bleibt)
const RANDLOS: f32 = 0.025;

/// a piece: which model, where, how
#[derive(Clone, Copy, Debug)]
pub struct Stueck {
    pub was: u16,
    pub ort: [f32; 3],
    pub dreh: Quat,
    pub gross: f32,
}

/// a square made: about [f64; 2]
#[derive(Default)]
pub struct Fertig {
    pub um: [f64; 2],
    pub teile: Vec<(Stoff, Netz)>,
    /// first those one still sees from fifty metres: so many
    pub stuecke: Vec<Stueck>,
    pub weithin: usize,
}

/// noise about -1 .. 1
fn rausch(x: f64, z: f64, weit: f32, salz: u32) -> f32 {
    grad(x as f32 / weit, z as f32 / weit, salz)
}

fn wurf(x: i32, z: i32, salz: u32) -> f32 {
    (hash2(x, z, salz) >> 8) as f32 * (1.0 / 16_777_216.0)
}

/// how a pavement's edge frays (m; to be added to the depth)
pub fn franse(x: f64, z: f64, salz: u32) -> f32 {
    0.050 * rausch(x, z, 0.75, salz ^ 0x9A1) + 0.035 * rausch(x, z, 0.29, salz ^ 0x9A2)
}

/// a place of the net in one of its grounds
#[derive(Clone, Copy, Default)]
struct Punkt {
    p: [f64; 3],
    /// it is part of the surface; how high rubble lies there, how deep a crater is
    an: bool,
    schutt: f32,
    tief: f32,
}

/// what the net has to know of the buildings about: the ground a place belongs to (0: outside), its floor
struct Boden<'a> {
    l: Land,
    e: &'a Stand,
    salz: u32,
    kaputt: Arc<super::haeuser::kaputt::Karte>,
}

impl Boden<'_> {
    /// 1: in a building that was hit (so far in), what lies there is in that one's own picture (haeuser/schutt.rs)
    fn grund(&self, x: f64, z: f64, tief: f32) -> u8 {
        haus_an(self.l, x, z, -tief).is_some_and(|h| self.kaputt.get(&h).is_some_and(|s| s.klasse != Klasse::Heil)) as u8
    }

    /// did the building burn that a place's rubble is of
    fn brand(&self, x: f64, z: f64) -> bool {
        haus_an(self.l, x, z, 3.5).is_some_and(|h| self.kaputt.get(&h).is_some_and(|s| s.brand.is_some()))
    }

    /// the layer between its metres, of one ground alone: what lies before a wall goes up to it
    fn an(&self, x: f64, z: f64, g: u8, wo: &dyn Fn(i32, i32) -> (u8, bool)) -> (f32, f32) {
        let (i, k) = (ab(x), ab(z));
        let (a, b) = ((x - i as f64) as f32, (z - k as f64) as f32);
        let (mut s, mut t, mut summe) = (0.0, 0.0, 0.0);
        for (q, w) in [((i, k), (1.0 - a) * (1.0 - b)), ((i + 1, k), a * (1.0 - b)), ((i, k + 1), (1.0 - a) * b), ((i + 1, k + 1), a * b)] {
            let (d, ganz) = wo(q.0, q.1);
            if d != g || ganz || w <= 0.0 {
                continue;
            }
            let p = self.e.punkt(q.0, q.1);
            let h = p.a as f32 * 0.01;
            // (earth heaped about a crater in a pavement lifts that: no rubble)
            s += w * if p.schutt > 0 || h < 0.0 { h } else { 0.0 };
            t += w * if p.schutt == 0 { h.max(0.0) } else { 0.0 };
            summe += w;
        }
        if summe < 1e-4 { (0.0, 0.0) } else { (s / summe, t / summe) }
    }
}

/// what of a polygon (its places, the values of some fields there) lies where the field `n`, times `hin`, is not below `ab` (times `hin`)
fn halb(p: &mut Vec<([f64; 2], [f32; 3])>, n: usize, ab: f32, hin: f32) {
    let alt = core::mem::take(p);
    for i in 0..alt.len() {
        let (a, b) = (alt[i], alt[(i + 1) % alt.len()]);
        let (u, v) = ((a.1[n] - ab) * hin, (b.1[n] - ab) * hin);
        if u >= 0.0 {
            p.push(a);
        }
        if (u >= 0.0) != (v >= 0.0) {
            let t = u / (u - v);
            p.push(([0, 1].map(|k| a.0[k] + (b.0[k] - a.0[k]) * t as f64), core::array::from_fn(|k| a.1[k] + (b.1[k] - a.1[k]) * t)));
        }
    }
}

/// the dust, the thrown earth on a square's streets, worked out every `je` m.  How thick it lies are lines on a map of heights: between two of them one
/// material, so that nothing of the raster is seen; at a hole it ends where the pavement does (krater_land::bleibt)
fn schleier(w: &Welt, e: &Stand, aus: &mut Fertig, n: (i32, i32), krater: &[Krater], je: f64) {
    let (x0, z0, um) = (n.0 * SEITE, n.1 * SEITE, aus.um);
    let k = [x0 as f64, z0 as f64, (x0 + SEITE) as f64, (z0 + SEITE) as f64];
    let l = Land(w.l);
    // (no way near the square: nothing to do.  Near by the earth a crater threw out lies on meadows and fields as well)
    let ueberall = je < 0.75 && !krater.is_empty();
    if !ueberall && !(0..=8).any(|b| (0..=8).any(|a| w.l.wege.an((k[0] + 4.0 * a as f64) as f32, (k[1] + 4.0 * b as f64) as f32).is_some())) {
        return;
    }
    let salz = w.l.salz;
    let rand = 8;
    let raster = kt::Raster::neu(&e.schicht, (x0 - rand, z0 - rand), (SEITE + 2 * rand) as usize, 1.0);
    let zahl = (SEITE as f64 / je) as usize;
    let breit = zahl + 1;
    let ort = |q: usize| [k[0] + (q % breit) as f64 * je, k[1] + (q / breit) as f64 * je];
    // ---- its fields: dust, earth, is the pavement there
    let mut felder: Vec<[f32; 3]> = Vec::with_capacity(breit * breit);
    for q in 0..breit * breit {
        let [x, z] = ort(q);
        let (fx, fz) = (x as f32, z as f32);
        let staub = raster.an(fx, fz)[1];
        let erde = krater.iter().map(|c| kt::auswurf(c, salz, fx, fz)).fold(0.0, f32::max);
        let grau = (0.95 * smooth(0.0, 0.5, staub) - 0.8 * erde).max(0.0);
        let welle = 0.30 * rausch(x, z, 1.9, salz ^ 0x9F1) + 0.24 * rausch(x, z, 0.8, salz ^ 0x9F2) + 0.14 * rausch(x, z, 0.37, salz ^ 0x9F3) + if je < 0.4 { 0.26 * rausch(x, z, 0.19, salz ^ 0x9F4) } else { 0.0 };
        let mit = |d: f32| d + welle * d.min(0.6) * 1.4;
        let weg = !ueberall || w.l.wege.an(fx, fz).is_some();
        // (off the ways to the net of the hole: that has its own earth)
        let da = if krater.is_empty() { 1.0 } else if weg { krater_land::bleibt(e, x, z, salz) as f32 } else { 0.10 + e.hub(x, z).min(0.0) };
        felder.push([mit(grau), mit(erde), da]);
    }
    // ---- its cells: right before the eye (a quarter of a metre) four of them are one where nothing begins or ends in them
    let mut zellen: Vec<(usize, usize)> = Vec::with_capacity(zahl * zahl);
    if je < 0.4 {
        let dick = |q: usize| { let f = &felder[q]; let n = |v: f32| st::STUFEN.iter().filter(|s| v >= **s).count(); (n(f[0]), n(f[1]), f[2] >= RANDLOS) };
        for q in 0..zahl / 2 * (zahl / 2) {
            let i = (q / (zahl / 2) * breit + q % (zahl / 2)) * 2;
            if (1..9).all(|k| dick(i + k / 3 * breit + k % 3) == dick(i)) {
                zellen.push((i, 2));
            } else {
                zellen.extend([i, i + 1, i + breit, i + breit + 1].map(|i| (i, 1)));
            }
        }
    } else {
        zellen.extend((0..zahl * zahl).map(|q| (q / zahl * breit + q % zahl, 1)));
    }
    let mut hoehe: Vec<f64> = vec![f64::NAN; breit * breit];
    for (i, sprung) in zellen {
        let ecken = [i, i + sprung, i + sprung * (breit + 1), i + sprung * breit];
        let je = je * sprung as f64;
        let groesst = |n: usize| ecken.iter().map(|q| felder[*q][n]).fold(f32::MIN, f32::max);
        if groesst(0).max(groesst(1)) < st::STUFEN[0] || groesst(2) < RANDLOS {
            continue;
        }
        let [x, z] = ort(i).map(|v| v + 0.5 * je);
        // (under rubble nobody sees it)
        let weg = w.l.wege.an(x as f32, z as f32).is_some();
        if raster.an(x as f32, z as f32)[0] > 0.75 || !weg && (!ueberall || groesst(1) < st::STUFEN[0] || haus_an(l, x, z, 0.0).is_some()) {
            continue;
        }
        for q in ecken {
            if hoehe[q].is_nan() {
                let [x, z] = ort(q);
                // (off the ways the terrain: it has a point a metre)
                let grund = if weg || !ueberall { fest(l, x, z) } else {
                    let (i, k) = (ab(x), ab(z));
                    let (a, b) = (x - i as f64, z - k as f64);
                    let h = |i: i32, k: i32| fest(l, i as f64, k as f64);
                    (h(i, k) * (1.0 - a) + h(i + 1, k) * a) * (1.0 - b) + (h(i, k + 1) * (1.0 - a) + h(i + 1, k + 1) * a) * b + 0.012
                };
                hoehe[q] = grund + (e.hub(x, z) as f64).clamp(-0.12, 0.6) + 0.022;
            }
        }
        let h = ecken.map(|q| hoehe[q]);
        // (round over its corners: the ground's own way it faces, at each of them the slope of what lies on it)
        let hub = |x: f64, z: f64| (e.hub(x, z) as f64).clamp(-0.12, 0.6);
        let auf = ecken.map(|q| { let [x, z] = ort(q); hub(x, z) });
        let g: [f64; 4] = core::array::from_fn(|q| h[q] - auf[q]);
        let (gx, gz) = ((g[1] + g[2] - g[0] - g[3]) / (2.0 * je), (g[2] + g[3] - g[0] - g[1]) / (2.0 * je));
        let neigung = ecken.map(|q| {
            let [x, z] = ort(q);
            let r = 0.45;
            [-gx - (hub(x + r, z) - hub(x - r, z)) / (2.0 * r), -gz - (hub(x, z + r) - hub(x, z - r)) / (2.0 * r)]
        });
        for (feld, erde) in [(0, false), (1, true)] {
            if !weg && !erde || groesst(feld) < st::STUFEN[0] {
                continue;
            }
            for stufe in 0..st::SCHLEIER {
                let (ab, bis) = (st::STUFEN[stufe], st::STUFEN.get(stufe + 1).copied().unwrap_or(f32::MAX));
                let mut p: Vec<([f64; 2], [f32; 3])> = ecken.iter().map(|q| (ort(*q), felder[*q])).collect();
                halb(&mut p, feld, ab, 1.0);
                if bis < f32::MAX {
                    halb(&mut p, feld, bis, -1.0);
                }
                halb(&mut p, 2, RANDLOS, 1.0);
                if p.len() < 3 {
                    continue;
                }
                let m = netz_von(&mut aus.teile, st::schleier(erde, stufe));
                let o = m.0.len() as u32;
                for (q, _) in &p {
                    let (a, b) = ((q[0] - ort(i)[0]) / je, (q[1] - ort(i)[1]) / je);
                    let y = (h[0] * (1.0 - a) + h[1] * a) * (1.0 - b) + (h[3] * (1.0 - a) + h[2] * a) * b;
                    m.0.push([(q[0] - um[0]) as f32, y as f32, (q[1] - um[1]) as f32]);
                    let n: [f64; 2] = core::array::from_fn(|c| (neigung[0][c] * (1.0 - a) + neigung[1][c] * a) * (1.0 - b) + (neigung[3][c] * (1.0 - a) + neigung[2][c] * a) * b);
                    let n = Vec3::new(n[0], 1.0, n[1]).normalize_or_zero();
                    m.1.push([n.x as f32, n.y as f32, n.z as f32]);
                    m.2.push([((q[0] - um[0]) / st::WEIT) as f32 + 8.0, ((q[1] - um[1]) / st::WEIT) as f32 + 8.0]);
                }
                for i in 1..p.len() as u32 - 1 {
                    m.3.extend([o, o + i + 1, o + i]);
                }
            }
        }
    }
}

/// a square's surface; `je`: points a metre (3: two, the dust's edges finer still; 2 near by, 1 farther off; 0: only the dust on its streets)
pub fn netz(w: &Welt, e: &Stand, n: (i32, i32), je: i32) -> Option<Fertig> {
    let (je, vorn) = (je.min(2), je > 2);
    let (x0, z0) = (n.0 * SEITE, n.1 * SEITE);
    let kasten = [x0 as f64, z0 as f64, (x0 + SEITE) as f64, (z0 + SEITE) as f64];
    if je == 0 {
        let mut aus = Fertig { um: [kasten[0] + 0.5 * SEITE as f64, kasten[1] + 0.5 * SEITE as f64], ..Fertig::default() };
        schleier(w, e, &mut aus, n, &e.krater_in(kasten), 2.0);
        return (!aus.teile.is_empty()).then_some(aus);
    }
    let l = Land(w.l);
    let salz = w.l.salz;
    // ---- where anything lies at all, a metre round it
    let m = SEITE + 8;
    let nr = |x: i32, z: i32| ((z - z0 + 4).clamp(0, m - 1) * m + (x - x0 + 4).clamp(0, m - 1)) as usize;
    let mut hat = vec![false; (m * m) as usize];
    let mut da = false;
    for k in -4..SEITE + 4 {
        for i in -4..SEITE + 4 {
            let p = e.punkt(x0 + i, z0 + k);
            hat[nr(x0 + i, z0 + k)] = p.a != 0 && p.was() != Was::Ganz;
            da |= hat[nr(x0 + i, z0 + k)] && (-1..=SEITE + 1).contains(&i) && (-1..=SEITE + 1).contains(&k);
        }
    }
    let krater = e.krater_in(kasten);
    if !da && krater.is_empty() {
        return None;
    }
    let um = [kasten[0] + 0.5 * SEITE as f64, kasten[1] + 0.5 * SEITE as f64];
    let bo = Boden { l, e, salz, kaputt: w.schaden.lock().clone() };
    let hoefe = krater_land::Hoefe::neu(w, [kasten[0] - 6.0, kasten[1] - 6.0, kasten[2] + 6.0, kasten[3] + 6.0]);
    // (which ground each metre belongs to; is it in a building that is whole; how high it is there, what it is paved with: between the metres it goes evenly,
    // as the bodies' ground does)
    let mut wo = vec![(0u8, false); (m * m) as usize];
    let mut hoehe = vec![0.0f64; (m * m) as usize];
    let mut belag = vec![None; (m * m) as usize];
    let mut brand = vec![false; (m * m) as usize];
    for k in -3..SEITE + 3 {
        for i in -3..SEITE + 3 {
            let (x, z) = (x0 + i, z0 + k);
            if (-2..=2).any(|a| (-2..=2).any(|b| hat[nr(x + a, z + b)])) {
                let (fx, fz) = (x as f64, z as f64);
                let g = bo.grund(fx, fz, 0.0);
                let haus = if g == 0 { haus_an(l, fx, fz, 0.0) } else { None };
                wo[nr(x, z)] = (g, haus.is_some_and(|h| bo.kaputt.get(&h).is_none_or(|s| s.klasse == Klasse::Heil)));
                hoehe[nr(x, z)] = fest(l, fx, fz);
                brand[nr(x, z)] = e.punkt(x, z).schutt > 0 && bo.brand(fx, fz);
                belag[nr(x, z)] = krater_land::decke(w, fx, fz, &hoefe);
            }
        }
    }
    let eben = |x: f64, z: f64| -> f64 {
        let (i, k) = (ab(x), ab(z));
        let (a, b) = (x - i as f64, z - k as f64);
        let h = |i: i32, k: i32| hoehe[nr(i, k)];
        (h(i, k) * (1.0 - a) + h(i + 1, k) * a) * (1.0 - b) + (h(i, k + 1) * (1.0 - a) + h(i + 1, k + 1) * a) * b
    };
    // (known by the metre; where that changes one looks at the place itself, else the net would end in whole metres beside a way)
    let paviert = |x: f64, z: f64| match (0..4).filter(|q| belag[nr(ab(x) + q % 2, ab(z) + q / 2)].is_some()).count() {
        0 => false,
        4 => true,
        _ => krater_land::decke(w, x, z, &hoefe).is_some(),
    };
    let mut aus = Fertig { um, ..Fertig::default() };
    let seite = (SEITE * je) as usize;
    let breit = seite + 3;
    let schritt = 1.0 / je as f64;
    let mut v = vec![Punkt::default(); breit * breit];
    let mut leer = true;
    for q in 0..breit * breit {
        let (i, k) = ((q % breit) as i32 - 1, (q / breit) as i32 - 1);
        let (gi, gk) = (x0 * je + i, z0 * je + k);
        // (no rows: each corner a little beside its place, but for those at the square's edge)
        let neben = |an: i32, s: u32| if an % (SEITE * je) == 0 { 0.0 } else { 0.56 * (wurf(gi, gk, salz ^ s) as f64 - 0.5) };
        let (x, z) = ((gi as f64 + neben(gi, 0x9A7)) * schritt, (gk as f64 + neben(gk, 0x9A8)) * schritt);
        let (i, k) = (ab(x), ab(z));
        // (a corner in the next metre too: a square without one of its four corners would leave the terrain bare)
        if !(-1..=2).any(|a| (-1..=2).any(|b| hat[nr(i + a, k + b)] && wo[nr(i + a, k + b)].0 == 0)) {
            v[q] = Punkt { p: [x, f64::NAN, z], ..Punkt::default() };
            continue;
        }
        // (under a wall it goes on a little)
        if auf_karte(x, z) || (0..=1).any(|a| (0..=1).any(|b| wo[nr(i + a, k + b)].0 > 0)) && bo.grund(x, z, 0.3) > 0 {
            v[q] = Punkt { p: [x, eben(x, z) - 0.12, z], ..Punkt::default() };
            continue;
        }
        let (a, erde) = bo.an(x, z, 0, &|i, k| wo[nr(i, k)]);
        let boden = eben(x, z);
        let rand = 0.05 * rausch(x, z, 0.8, salz ^ 0x9B1) + 0.03 * rausch(x, z, 0.33, salz ^ 0x9B2);
        let decke = (a < 0.0 || erde > 0.0) && paviert(x, z);
        // (between a hole and its wall the ground is as high as it was: earth there too)
        let kamm = || [(0.85, 0.0), (-0.85, 0.0), (0.0, 0.85), (0.0, -0.85), (0.6, 0.6), (0.6, -0.6), (-0.6, 0.6), (-0.6, -0.6)].iter().any(|d| { let (a, erde) = bo.an(x + d.0, z + d.1, 0, &|i, k| wo[nr(i, k)]); a < -0.06 || erde > 0.09 });
        let mut p = Punkt { p: [x, boden, z], ..Punkt::default() };
        if a > 0.0 {
            let unruhe = (0.05 + 0.16 * a).min(0.17) * (0.60 * rausch(x, z, 0.95, salz ^ 0x9B3) + 1.1 * (wurf(gi, gk, salz ^ 0x9B4) - 0.5));
            p.an = a + rand > 0.045;
            p.schutt = a;
            p.p[1] += if p.an { (a + unruhe).max(0.02) as f64 } else { -0.10 };
        } else if a < 0.0 || erde > 0.0 {
            let f = if decke { krater_land::bleibt(e, x, z, salz) } else { a as f64 };
            p.tief = -a;
            if decke {
                // (under the broken edge it goes on a little, deep enough that the edge shows its courses)
                p.an = f < 0.0;
                let unter = 0.13 * (1.0 - smooth(0.25, 0.75, -a)) as f64;
                // (and as high as what the burst lifted: the pavement lies on it)
                p.p[1] += erde as f64 + if p.an { a as f64 - unter + 0.03 * rausch(x, z, 0.6, salz ^ 0x9B5) as f64 } else { -0.27 };
            } else {
                let h = a + erde;
                p.an = h.abs() + 0.5 * rand > 0.03 || kamm();
                p.p[1] += if p.an { (h + if h > 0.0 { 0.035 } else { 0.0 } + (0.02 + 0.08 * h.abs().min(1.0)) * rausch(x, z, 0.7, salz ^ 0x9B5) + 0.02 * rausch(x, z, 0.3, salz ^ 0x9B6)) as f64 } else { -0.10 };
            }
        } else {
            p.an = !paviert(x, z) && kamm();
            p.p[1] += if p.an { 0.015 + 0.02 * rausch(x, z, 0.7, salz ^ 0x9B5) as f64 } else { -0.10 };
        }
        leer &= !p.an;
        v[q] = p;
    }
    if !leer {
        let pflaster = |x: f64, z: f64| belag[nr(ab(x + 0.5), ab(z + 0.5))].is_some();
        dreiecke(&mut aus, &v, breit, e, &|x, z| brand[nr(ab(x + 0.5), ab(z + 0.5))], salz, &pflaster, je > 1);
    }
    // ---- in a yard, on a runway the surface to a hole's edge
    let mut s = krater_land::Schneider::neu(w, e, kasten, um);
    if s.trifft(kasten) {
        krater_land::hof(&mut s, n, SEITE);
        aus.teile.extend(s.aus.into_iter().filter(|t| !t.1.3.is_empty()));
    }
    schleier(w, e, &mut aus, n, &krater, if vorn { 0.25 } else { schritt });
    if je > 1 {
        verteilen(w, &mut aus, n, &bo, &krater, &hoefe);
    }
    (!aus.teile.is_empty() || !aus.stuecke.is_empty()).then_some(aus)
}

/// the corners of a quad's two halves, along the one diagonal or the other
fn ecken_von(quer: bool) -> [[usize; 3]; 2] {
    if quer { [[0, 3, 1], [1, 3, 2]] } else { [[0, 2, 1], [0, 3, 2]] }
}

/// a quad where earth or gravel ends is cut into so many by so many
const FEINER: usize = 4;

/// the net's triangles, each quad of one material; near by (`fein`) that of earth and gravel ends ragged, not along the quads
#[allow(clippy::too_many_arguments)]
fn dreiecke(aus: &mut Fertig, v: &[Punkt], breit: usize, e: &Stand, brand: &dyn Fn(f64, f64) -> bool, salz: u32, decke: &dyn Fn(f64, f64) -> bool, fein: bool) {
    let um = aus.um;
    let mut nummer: BTreeMap<(Stoff, usize), u32> = BTreeMap::new();
    let da = |q: usize| !v[q].p[1].is_nan();
    // ---- what lies at a place, rubble so high, a crater so deep there
    let stoff = |x: f64, z: f64, s: f32, t: f32| -> Stoff {
        if s > t {
            // (what lies about most there; its own field frays)
            let (dx, dz) = (0.8 * rausch(x, z, 1.1, salz ^ 0x9C1), 0.8 * rausch(x, z, 1.1, salz ^ 0x9C2));
            let mut p = e.punkt(ab(x + dx as f64 + 0.5), ab(z + dz as f64 + 0.5));
            if p.schutt == 0 {
                p = e.punkt(ab(x + 0.5), ab(z + 0.5));
            }
            let hell = 0.5 + 0.8 * rausch(x, z, 3.4, salz ^ 0x9C3) + 0.35 * rausch(x, z, 1.0, salz ^ 0x9C4);
            return st::stoff(if p.schutt > 0 { p.art() } else { Schuttart::Ziegel }, brand(x, z), hell);
        }
        // (what was paved is known by the metre: that frays too)
        let n = |weit: f32, k: u32| rausch(x, z, weit, salz ^ k) as f64;
        let (dx, dz) = (0.9 * n(1.1, 0x9C6) + 0.35 * n(0.31, 0x9C7), 0.9 * n(1.1, 0x9C8) + 0.35 * n(0.31, 0x9C9));
        let tief = 0.42 + 0.12 * n(0.8, 0x9C5) + 0.07 * n(0.23, 0x9CA);
        if (t as f64) < tief && decke(x + dx, z + dz) { st::KIES } else { st::ERDE }
    };
    // (nothing lies in a corner: it goes with the others)
    let ecke = |q: usize| { let p = &v[q]; (p.schutt.max(p.tief) > 0.0).then(|| stoff(p.p[0], p.p[2], p.schutt, p.tief)) };
    let mut ecken_da: Vec<Option<Option<Stoff>>> = vec![None; v.len()];
    let normale = |q: usize| {
        let p = v[q].p;
        let h = |q: usize| if da(q) { v[q].p[1] } else { p[1] };
        let (dx, dz) = (h(q + 1) - h(q - 1), h(q + breit) - h(q - breit));
        let (wx, wz) = ((v[q + 1].p[0] - v[q - 1].p[0]).max(0.2), (v[q + breit].p[2] - v[q - breit].p[2]).max(0.2));
        Vec3::new(-dx / wx, 1.0, -dz / wz).normalize_or_zero()
    };
    for k in 1..breit - 2 {
        for i in 1..breit - 2 {
            let q = [k * breit + i, k * breit + i + 1, (k + 1) * breit + i + 1, (k + 1) * breit + i];
            if !q.iter().any(|q| v[*q].an) || !q.iter().all(|q| da(*q)) {
                continue;
            }
            let hoch = |a: usize, b: usize| (v[q[a]].p[1] - v[q[b]].p[1]).abs();
            // (along its shorter diagonal)
            let quer = hoch(0, 2) >= hoch(1, 3);
            let gewicht = |a: f64, b: f64| -> [f64; 4] {
                match (quer, a >= b, a + b <= 1.0) {
                    (false, true, _) => [1.0 - a, a - b, b, 0.0],
                    (false, false, _) => [1.0 - b, 0.0, a, b - a],
                    (true, _, true) => [1.0 - a - b, a, 0.0, b],
                    (true, _, false) => [0.0, 1.0 - b, a + b - 1.0, 1.0 - a],
                }
            };
            let an = |g: [f64; 4], f: &dyn Fn(usize) -> f64| (0..4).map(|k| g[k] * f(q[k])).sum::<f64>();
            let dort = |a: f64, b: f64| {
                let g = gewicht(a, b);
                stoff(an(g, &|q| v[q].p[0]), an(g, &|q| v[q].p[2]), an(g, &|q| v[q].schutt as f64) as f32, an(g, &|q| v[q].tief as f64) as f32)
            };
            let hier = q.map(|q| *ecken_da[q].get_or_insert_with(|| ecke(q)));
            let erster = hier.iter().flatten().next().copied();
            let lose = |s: &Stoff| *s == st::KIES || *s == st::ERDE;
            let gemischt = hier.iter().flatten().any(|s| Some(*s) != erster);
            let teile = if fein && gemischt && hier.iter().flatten().any(lose) { FEINER } else { 1 };
            let eins = if teile == 1 { Some(erster.filter(|_| !gemischt).unwrap_or_else(|| dort(0.5, 0.5))) } else { None };
            let t = 1.0 / teile as f64;
            let mut nr = |aus: &mut Fertig, stoff: Stoff, a: usize, b: usize, seite: usize| -> u32 {
                let je = FEINER / teile;
                *nummer.entry((stoff, ((k * FEINER + b * je) * breit * FEINER + i * FEINER + a * je) * 3 + seite)).or_insert_with(|| {
                    let g = gewicht(a as f64 * t, b as f64 * t);
                    let p = [0, 1, 2].map(|k| an(g, &|q| v[q].p[k]));
                    let n = (0..4).filter(|k| g[*k] > 0.0).fold(Vec3::ZERO, |n, k| n + normale(q[k]) * g[k]).normalize_or_zero();
                    let m = netz_von(&mut aus.teile, stoff);
                    m.0.push([(p[0] - um[0]) as f32, p[1] as f32, (p[2] - um[1]) as f32]);
                    m.1.push([n.x as f32, n.y as f32, n.z as f32]);
                    m.2.push(st::lage([(p[0] - um[0]) as f32, p[1] as f32, (p[2] - um[1]) as f32], seite));
                    m.0.len() as u32 - 1
                })
            };
            // (a steep piece has its picture from the side: from above it would be drawn out into stripes)
            let seiten = [0, 1].map(|n| { let [a, b, c] = ecken_von(quer)[n].map(|e: usize| Vec3::new(v[q[e]].p[0], v[q[e]].p[1], v[q[e]].p[2])); st::seite((b - a).cross(c - a)) });
            for b in 0..teile {
                for a in 0..teile {
                    for (n, d) in if quer { [[(0, 0), (0, 1), (1, 0)], [(1, 0), (0, 1), (1, 1)]] } else { [[(0, 0), (1, 1), (1, 0)], [(0, 0), (0, 1), (1, 1)]] }.into_iter().enumerate() {
                        let m = |k: fn(&(usize, usize)) -> usize| d.iter().map(k).sum::<usize>() as f64 / 3.0;
                        let s = eins.unwrap_or_else(|| dort((a as f64 + m(|d| d.0)) * t, (b as f64 + m(|d| d.1)) * t));
                        // (which of the quad's two halves a small one lies in)
                        let half = if teile == 1 { n } else { let (u, w) = ((a as f64 + m(|d| d.0)) * t, (b as f64 + m(|d| d.1)) * t); usize::from(if quer { u + w > 1.0 } else { w > u }) };
                        let n = d.map(|d| nr(aus, s, a + d.0, b + d.1, seiten[half]));
                        netz_von(&mut aus.teile, s).3.extend(n);
                    }
                }
            }
        }
    }
}

pub fn netz_von(teile: &mut Vec<(Stoff, Netz)>, s: Stoff) -> &mut Netz {
    let i = teile.iter().position(|t| t.0 == s).unwrap_or_else(|| {
        teile.push((s, Netz::default()));
        teile.len() - 1
    });
    &mut teile[i].1
}

// ---- the pieces

/// models: of each kind so many
const JE: u16 = 5;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u16)]
pub enum Modell {
    /// a square metre's handful of what lies about, by the rubble's kind
    ZiegelHaufen,
    SteinHaufen,
    BetonHaufen,
    HolzHaufen,
    BrandHaufen,
    /// a brick or two by themselves
    Ziegel,
    /// one large piece: a wall in bond, a slab with its iron, a beam, sheet metal, roof tiles
    Mauer,
    Platte,
    Balken,
    Blech,
    Dachziegel,
    Eisen,
    /// what a crater threw out: clods, stones; pieces of a street, of a runway; setts
    Kloss,
    Asphalt,
    Scholle,
    Pflasterstein,
}
const MODELLE: [Modell; 16] = [
    Modell::ZiegelHaufen, Modell::SteinHaufen, Modell::BetonHaufen, Modell::HolzHaufen, Modell::BrandHaufen, Modell::Ziegel, Modell::Mauer, Modell::Platte, Modell::Balken, Modell::Blech, Modell::Dachziegel, Modell::Eisen, Modell::Kloss,
    Modell::Asphalt, Modell::Scholle, Modell::Pflasterstein,
];

fn verteilen(w: &Welt, aus: &mut Fertig, n: (i32, i32), bo: &Boden, krater: &[Krater], hoefe: &krater_land::Hoefe) {
    let (x0, z0) = (n.0 * SEITE, n.1 * SEITE);
    let (um, e, salz, l) = (aus.um, bo.e, bo.salz, bo.l);
    // ---- the surface a piece lies on, which way that leans
    // (the ground's own height a metre apart: NAN in a building)
    let mut meter: BTreeMap<(i32, i32), f64> = BTreeMap::new();
    let mut hoch = |bo: &Boden, x: f64, z: f64| -> Option<f64> {
        let p = e.punkt(ab(x + 0.5), ab(z + 0.5));
        let boden = match p.was() {
            Was::Ganz | Was::Haus | Was::Wand => return None,
            _ => {
                let (i, k) = (ab(x), ab(z));
                let (a, b) = (x - i as f64, z - k as f64);
                let mut h = |i: i32, k: i32| *meter.entry((i, k)).or_insert_with(|| if bo.grund(i as f64, k as f64, 0.0) > 0 { f64::NAN } else { fest(l, i as f64, k as f64) });
                (h(i, k) * (1.0 - a) + h(i + 1, k) * a) * (1.0 - b) + (h(i, k + 1) * (1.0 - a) + h(i + 1, k + 1) * a) * b
            }
        };
        Some(boden + e.hub(x, z) as f64).filter(|y| !y.is_nan())
    };
    let mut legen = |bo: &Boden, was: Modell, x: f64, z: f64, s: u32, gross: f32, eben: f64| {
        let Some(y) = hoch(bo, x, z) else { return };
        let mut um4 = [y; 4];
        for (h, d) in um4.iter_mut().zip([(0.6, 0.0), (-0.6, 0.0), (0.0, 0.6), (0.0, -0.6)]) {
            let Some(q) = hoch(bo, x + d.0, z + d.1) else { return };
            *h = q;
        }
        let r = |k: u32| wurf(x0 ^ s as i32, z0 + k as i32, salz ^ 0x9D1);
        let n = Vec3::new(-(um4[0] - um4[1]) / 1.2 * eben, 1.0, -(um4[2] - um4[3]) / 1.2 * eben).normalize_or_zero();
        // (a handful of things in one plane: not where the ground bends, half of them would hang in the air over a hole's rim)
        let locker = matches!(was, Modell::Kloss | Modell::Ziegel | Modell::Pflasterstein | Modell::Asphalt);
        if n.y < 0.45 || locker && um4.chunks_exact(2).any(|h| y - 0.5 * (h[0] + h[1]) > 0.08) {
            return;
        }
        let achse = Vec3::Y.cross(n);
        let hin = Quat::from_axis_angle(if achse.length() > 1e-4 { achse.normalize_or_zero() } else { Vec3::X }, physics::math::atan2(physics::math::sqrt((1.0 - n.y * n.y).max(0.0)), n.y));
        aus.stuecke.push(Stueck { was: was as u16 * JE + (r(1) * JE as f32) as u16 % JE, ort: [(x - um[0]) as f32, y as f32, (z - um[1]) as f32], dreh: hin.mul(Quat::from_axis_angle(Vec3::Y, r(2) as f64 * core::f64::consts::TAU)), gross });
    };
    for k in 0..SEITE {
        for i in 0..SEITE {
            let (mx, mz) = (x0 + i, z0 + k);
            let p = e.punkt(mx, mz);
            let s = hash2(mx, mz, salz ^ 0x9D2);
            let r = |k: u32| wurf(s as i32 >> 3, k as i32, salz ^ 0x9D3);
            let ort = |k: u32| (mx as f64 + r(k) as f64 - 0.5, mz as f64 + r(k + 1) as f64 - 0.5);
            if matches!(p.was(), Was::Haus | Was::Wand) {
                continue;
            }
            if p.schutt == 0 || p.a <= 3 || p.was() == Was::Ganz {
                // ---- beside a heap single bricks, fewer the farther off
                let mut nah = 9.0f32;
                let mut art = Schuttart::Ziegel;
                for b in -3..=3i32 {
                    for a in -3..=3i32 {
                        let q = e.punkt(mx + a, mz + b);
                        if q.schutt > 0 && q.a > 10 && q.was() != Was::Ganz && !matches!(q.was(), Was::Haus | Was::Wand) {
                            let d = landstrich::math::sqrt((a * a + b * b) as f32) - 0.01 * q.a as f32;
                            if d < nah {
                                (nah, art) = (d, q.art());
                            }
                        }
                    }
                }
                if nah < 4.0 && p.a > -20 && r(0) < 0.75 * (1.0 - 0.24 * nah) {
                    let (x, z) = ort(1);
                    if haus_an(l, x, z, 0.1).is_none() {
                        legen(bo, if art == Schuttart::Holz && r(4) < 0.3 { Modell::Balken } else { Modell::Ziegel }, x, z, s, 0.8 + 0.4 * r(3), 1.0);
                    }
                }
                continue;
            }
            let h = p.a as f32 * 0.01;
            let brand = bo.brand(mx as f64, mz as f64);
            let (x, z) = ort(1);
            let haufen = match p.art() {
                _ if brand && r(5) < 0.7 => Modell::BrandHaufen,
                Schuttart::Ziegel => Modell::ZiegelHaufen,
                Schuttart::Stein => Modell::SteinHaufen,
                Schuttart::Beton | Schuttart::Blech => Modell::BetonHaufen,
                Schuttart::Holz => Modell::HolzHaufen,
                Schuttart::Erde => Modell::Kloss,
            };
            if r(6) < 0.45 + 0.9 * h {
                legen(bo, haufen, x, z, s, 0.8 + 0.45 * r(3), 1.0);
            }
            // ---- one of a dozen square metres has something large, on a high heap one of six
            if r(7) < 0.05 + 0.10 * h.min(1.2) && h > 0.12 {
                let (x, z) = ort(8);
                let t = r(10);
                let was = match p.art() {
                    Schuttart::Ziegel | Schuttart::Stein => if t < 0.34 { Modell::Balken } else if t < 0.66 { Modell::Mauer } else if t < 0.80 { Modell::Dachziegel } else if t < 0.90 { Modell::Blech } else { Modell::Platte },
                    Schuttart::Beton => if t < 0.52 { Modell::Platte } else if t < 0.80 { Modell::Eisen } else if t < 0.90 { Modell::Blech } else { Modell::Mauer },
                    Schuttart::Holz => if t < 0.72 { Modell::Balken } else { Modell::Dachziegel },
                    Schuttart::Blech => if t < 0.7 { Modell::Blech } else { Modell::Eisen },
                    Schuttart::Erde => Modell::Kloss,
                };
                legen(bo, was, x, z, s ^ 0x55, 0.75 + 0.55 * r(11), 0.8);
            }
        }
    }
    // ---- round craters: dense at the rim, thin farther out
    for c in krater {
        let zahl = ((9.0 + 11.0 * c.r * c.r) as u32).min(420);
        let decke = krater_land::decke(w, c.ort.x, c.ort.z, hoefe);
        for q in 0..zahl {
            let r = |k: u32| wurf(c.nr as i32 ^ (q as i32) << 9, k as i32, salz ^ 0x9D4);
            let (s, co) = physics::math::sincos(r(0) as f64 * core::f64::consts::TAU);
            // (a few in it, most on the wall round it)
            let t = r(1);
            let d = c.r as f64 * if t < 0.18 { 0.35 + 3.0 * t as f64 } else { 0.92 + (WURF - 1.0) * ((t - 0.18) / 0.82 * (0.25 + 0.75 * r(2))) as f64 };
            let (x, z) = (c.ort.x + d * co, c.ort.z + d * s);
            if x < x0 as f64 || z < z0 as f64 || x >= (x0 + SEITE) as f64 || z >= (z0 + SEITE) as f64 || haus_an(l, x, z, 0.2).is_some() || w.l.wasser.nass(x as f32, z as f32, 0.0) {
                continue;
            }
            let nah = d < 1.45 * c.r as f64;
            let was = match (c.belag, decke) {
                (Belag::Erde, _) => Modell::Kloss,
                (_, Some(krater_land::Decke::Steine)) => if r(3) < 0.72 { Modell::Pflasterstein } else { Modell::Kloss },
                (Belag::Beton, _) | (_, Some(krater_land::Decke::Beton)) => if r(3) < 0.45 { Modell::Scholle } else { Modell::Kloss },
                _ => if r(3) < 0.60 { Modell::Asphalt } else { Modell::Kloss },
            };
            let gross = (if nah { 0.75 + 0.75 * r(4) } else { 0.40 + 0.45 * r(4) }) * (0.75 + 0.10 * c.r).min(1.5);
            // (a sett is as big as it is)
            let gross = if was == Modell::Pflasterstein { 0.95 + 0.18 * r(4) } else { gross.min(1.35) };
            legen(bo, was, x, z, q ^ c.nr << 9, gross, 0.9);
        }
    }
    let klein = |q: &Stueck| matches!(MODELLE[(q.was / JE) as usize % MODELLE.len()], Modell::Ziegel | Modell::Kloss | Modell::Pflasterstein) || q.was / JE == Modell::Asphalt as u16 && q.gross < 0.8;
    aus.stuecke.sort_by_key(klein);
    aus.weithin = aus.stuecke.iter().filter(|q| !klein(q)).count();
}

/// a model's mesh: `grob` as one sees it from thirty metres on
fn modell(was: Modell, nr: u32, grob: bool) -> Vec<(Stoff, Netz)> {
    use game2_core::zerstoerung::auflage::Schuttart as A;
    use super::haeuser::form::wuerfel;
    let mut bp = Bauplatz::neu([0.0; 2]);
    let salz = (was as u32) << 8 ^ nr.wrapping_mul(0x9E37_79B9) ^ 0x51C7;
    let r = |k: u32| wuerfel(salz, k);
    let kreis = |k: u32, weit: f32| { let (s, c) = landstrich::math::sin_cos(r(k) * core::f32::consts::TAU); let d = weit * landstrich::math::sqrt(r(k + 1)); [c * d, 0.0, s * d] };
    let haufen = |bp: &mut Bauplatz, a: A, brand: bool, zahl: u32| {
        for i in 0..if grob { zahl / 3 } else { zahl } {
            schutt::brocken(bp, kreis(100 + 2 * i, 0.66), a, brand, salz ^ i.wrapping_mul(0x85EB_CA6B), if i == 0 { 0.6 } else { 0.2 });
        }
        for i in 0..if grob { 0 } else { 3 * zahl } {
            let o = kreis(300 + 2 * i, 0.80);
            schutt::korn(bp, [o[0], 0.03, o[2]], a, brand, salz ^ i.wrapping_mul(0x51ED_270B));
        }
    };
    match was {
        Modell::ZiegelHaufen => haufen(&mut bp, A::Ziegel, false, 6),
        Modell::SteinHaufen => haufen(&mut bp, A::Stein, false, 6),
        Modell::BetonHaufen => haufen(&mut bp, A::Beton, false, 6),
        Modell::HolzHaufen => haufen(&mut bp, A::Holz, false, 7),
        Modell::BrandHaufen => { haufen(&mut bp, A::Holz, true, 4); haufen(&mut bp, A::Ziegel, true, 5) }
        Modell::Ziegel => for i in 0..2 + (r(1) * 3.4) as u32 { let o = kreis(10 + 2 * i, 0.55); schutt::korn(&mut bp, [o[0], 0.03, o[2]], A::Ziegel, false, salz ^ i << 5) },
        Modell::Mauer => mauerstueck(&mut bp, salz, grob),
        Modell::Platte => platte(&mut bp, salz, grob, true),
        Modell::Balken => {
            let l = 0.9 + 1.3 * r(1);
            let c = if r(2) < 0.25 { farben::VERKOHLT } else if r(2) < 0.6 { farben::HOLZ_DUNKEL } else { farben::HOLZ_GRAU };
            bp.stab(hs::BALKEN, c, [-l, 0.03, 0.0], [l, 0.10 + 0.55 * r(3), 0.0], 0.10 + 0.08 * r(4));
            if r(5) < 0.6 {
                bp.stab(hs::BALKEN, farben::HOLZ_DUNKEL, [-0.4 * l, 0.05, -0.5], [0.5 * l, 0.16, 0.7 * l], 0.07);
            }
        }
        Modell::Blech => {
            let g = 0.5 + 0.6 * r(1);
            // (bent twice)
            let y = [0.03, 0.10 + 0.35 * r(2), 0.06 + 0.5 * r(3)];
            for i in 0..2 {
                let (a, b) = (i as f32 * g - g, i as f32 * g);
                let p = [[a, y[i], -0.45 * g], [b, y[i + 1], -0.45 * g], [b, y[i + 1], 0.45 * g], [a, y[i], 0.45 * g]];
                let n = super::haeuser::form::einheit([y[i] - y[i + 1], g, 0.0]);
                let q = [[a + 4.0, 0.4], [b + 4.0, 0.4], [b + 4.0, 0.4 + 0.9 * g], [a + 4.0, 0.4 + 0.9 * g]];
                bp.wand(hs::WELLE, Muster::Meter(if r(4) < 0.5 { farben::ROST } else { farben::STAHL_HELL }), &p, n, &q);
                bp.wand(hs::WELLE, Muster::Meter(farben::ROST), &p, n.map(|v| -v), &q);
            }
        }
        Modell::Dachziegel => for i in 0..if grob { 3 } else { 9 } {
            let o = kreis(20 + 2 * i, 0.55);
            let c = farben::dach(if nr % 2 == 0 { 1 } else { 3 }, i);
            schutt::scholle(&mut bp, [o[0], 0.05 + 0.05 * r(60 + i), o[2]], [0.11, 0.05 * (r(80 + i) - 0.5), 0.05], [-0.05, 0.04 * (r(90 + i) - 0.5), 0.17], [0.0, 0.010, 0.0], (hs::GLATT, c, c), salz ^ i << 7);
        },
        Modell::Eisen => {
            platte(&mut bp, salz, grob, false);
            for i in 0..if grob { 2 } else { 5 } {
                let (x, z) = (0.9 * (r(30 + i) - 0.5), 0.8 * (r(40 + i) - 0.5));
                // (bent as it was torn out)
                let mut p = [x, 0.05, z];
                for k in 0..3 {
                    let q = [p[0] + 0.35 * (r(50 + 7 * i + k) - 0.3), p[1] + 0.26 * (1.0 - 0.35 * k as f32) * (0.4 + r(51 + 9 * i + k)), p[2] + 0.35 * (r(53 + 5 * i + k) - 0.5)];
                    bp.stab(hs::GLATT, farben::ROST, p, q, 0.016);
                    p = q;
                }
            }
        }
        Modell::Kloss => for i in 0..if grob { 5 } else { 17 } {
            let o = kreis(20 + 2 * i, 0.62);
            let g = 0.016 + 0.062 * r(60 + i) * r(70 + i) + if i == 0 { 0.045 } else { 0.0 };
            let c = if i != 0 && r(80 + i) < 0.18 { farben::STEIN } else if r(90 + i) < 0.7 { farben::ERDREICH } else { farben::LEHM };
            klumpen(&mut bp, [o[0], 0.20 * g, o[2]], g, c, salz ^ i << 6);
        },
        Modell::Asphalt => for i in 0..if grob { 3 } else { 9 } {
            let o = kreis(20 + 2 * i, if i == 0 { 0.1 } else { 0.62 });
            let g = if i == 0 { 0.15 + 0.20 * r(1) } else { 0.035 + 0.085 * r(60 + i) };
            let (k1, k2) = (0.7 * (r(70 + i) - 0.4), 0.7 * (r(80 + i) - 0.5));
            schutt::scholle(&mut bp, [o[0], 0.03 + 0.4 * g * k1.abs(), o[2]], [g, g * k1, 0.0], [0.0, g * k2 * 0.8, 0.8 * g], [-0.032 * k1, 0.032, -0.032 * k2], (hs::BETON, farben::BITUMEN, farben::BETON_DUNKEL), salz ^ i << 7);
        },
        Modell::Scholle => for i in 0..if grob { 1 } else { 4 } {
            let o = kreis(20 + 2 * i, if i == 0 { 0.1 } else { 0.8 });
            let g = if i == 0 { 0.38 + 0.38 * r(1) } else { 0.07 + 0.14 * r(60 + i) };
            let (k1, k2) = (0.6 * (r(70 + i) - 0.4), 0.6 * (r(80 + i) - 0.5));
            let d = if i == 0 { 0.10 } else { 0.055 };
            schutt::scholle(&mut bp, [o[0], 0.05 + 0.4 * g * k1.abs(), o[2]], [g, g * k1, 0.0], [0.0, g * k2 * 0.8, 0.8 * g], [-d * k1, d, -d * k2], (hs::BETON, farben::BETON, farben::BETON_DUNKEL), salz ^ i << 7);
        },
        Modell::Pflasterstein => for i in 0..if grob { 3 } else { 9 } {
            let o = kreis(20 + 2 * i, 0.60);
            let (s, c) = landstrich::math::sin_cos(r(60 + i) * 6.28);
            let k = 0.7 * (r(70 + i) - 0.5);
            bp.kasten_schraeg(hs::BETON, if r(80 + i) < 0.45 { farben::STEIN } else if r(80 + i) < 0.8 { farben::SOCKEL } else { farben::GRAU }, [o[0], 0.045, o[2]], [0.055 * c, 0.055 * k, 0.055 * s], [-0.052 * s, 0.0, 0.052 * c], [-0.05 * k * c, 0.05, -0.05 * k * s]);
        },
    }
    hs::buendeln(bp.teile)
}

/// a lump: five sides and a top, no two alike
fn klumpen(bp: &mut Bauplatz, o: [f32; 3], g: f32, c: farben::Fach, salz: u32) {
    use super::haeuser::form::{einheit, wuerfel};
    let w = |i: u32| wuerfel(salz ^ 0x77, i);
    let p: Vec<[f32; 3]> = (0..5).map(|i| { let (s, c) = landstrich::math::sin_cos(1.2566 * i as f32 + 0.7 * w(i)); let d = g * (0.75 + 0.5 * w(10 + i)); [o[0] + c * d, o[1] - 0.25 * g + 0.2 * g * w(20 + i), o[2] + s * d] }).collect();
    let oben: Vec<[f32; 3]> = p.iter().enumerate().map(|(i, p)| [o[0] + 0.62 * (p[0] - o[0]), o[1] + g * (0.35 + 0.35 * w(30 + i as u32)), o[2] + 0.62 * (p[2] - o[2])]).collect();
    for i in 0..5 {
        let k = (i + 1) % 5;
        let n = einheit([p[i][0] + p[k][0] - 2.0 * o[0], 0.7 * g, p[i][2] + p[k][2] - 2.0 * o[2]]);
        let q = [[0.0, 0.0], [g, 0.0], [g, g], [0.0, g]].map(|q: [f32; 2]| [1.0 + 2.0 * q[0] + 9.0 * w(40 + i as u32), 1.0 + 2.0 * q[1]]);
        bp.wand(hs::TRUEMMER, Muster::Meter(c), &[p[i], p[k], oben[k], oben[i]], n, &q);
    }
    let q: Vec<[f32; 2]> = oben.iter().map(|p| [2.0 + 2.0 * (p[0] - o[0]), 2.0 + 2.0 * (p[2] - o[2])]).collect();
    bp.wand(hs::TRUEMMER, Muster::Meter(c), &oben, [0.0, 1.0, 0.0], &q);
}

/// a piece of a wall that came down in one: its bricks in bond, plaster on one side
fn mauerstueck(bp: &mut Bauplatz, salz: u32, grob: bool) {
    use super::haeuser::form::{einheit, wuerfel};
    let r = |k: u32| wuerfel(salz ^ 0x3D, k);
    let (reihen, l) = (3 + (r(1) * 5.0) as i32, 0.38 + 0.55 * r(2));
    let (k, q) = (0.55 * (r(3) - 0.35), 0.35 * (r(4) - 0.5));
    // (its frame: along the courses, across them, out of its face)
    let u = einheit([1.0, k, 0.0]);
    let v = einheit([0.0, q, 1.0]);
    let n = { let n = super::haeuser::form::kreuz(v, u); if n[1] < 0.0 { n.map(|v| -v) } else { n } };
    let ort = |a: f32, b: f32, c: f32| [0, 1, 2].map(|i| u[i] * a + v[i] * b + n[i] * c + if i == 1 { 0.10 + 0.45 * (l * u[1].abs() + 0.1 * reihen as f32 * v[1].abs()) } else { 0.0 });
    let putz = r(5) < 0.65;
    for y in 0..reihen {
        // (its ends step from course to course)
        let (a, b) = (-l + 0.24 * (r(10 + y as u32) - 0.3) + if y & 1 == 0 { 0.0 } else { 0.12 }, l + 0.24 * (r(30 + y as u32) - 0.7));
        let m = (y as f32 - 0.5 * reihen as f32) * 0.077;
        let farbe = if r(50) < 0.6 { farben::ZIEGEL_STAUB } else { farben::KAMIN };
        if grob {
            bp.kasten_schraeg(hs::ZIEGEL, farbe, ort(0.5 * (a + b), m, 0.0), u.map(|c| c * 0.5 * (b - a)), v.map(|c| c * 0.036), n.map(|c| c * 0.057));
            continue;
        }
        let mut s = a;
        while s < b - 0.05 {
            let e = (s + 0.24).min(b);
            bp.kasten_schraeg(hs::ZIEGEL, farbe, ort(0.5 * (s + e) - 0.005, m, 0.004 * r((s * 40.0) as i32 as u32 ^ y as u32)), u.map(|c| c * (0.5 * (e - s) - 0.006)), v.map(|c| c * 0.0345), n.map(|c| c * 0.057));
            s += 0.25;
        }
    }
    if putz {
        let h = 0.0385 * reihen as f32;
        schutt::scholle(bp, ort(-0.1 * l, 0.0, 0.066), u.map(|c| c * 0.86 * l), v.map(|c| c * 0.92 * h), n.map(|c| c * 0.008), (hs::PUTZ, farben::PUTZ_STAUB, farben::PUTZ_STAUB), salz ^ 0x99);
    }
}

/// a piece of a concrete slab, here and there its iron
fn platte(bp: &mut Bauplatz, salz: u32, grob: bool, eisen: bool) {
    use super::haeuser::form::wuerfel;
    let r = |k: u32| wuerfel(salz ^ 0x5E, k);
    let g = 0.42 + 0.50 * r(1);
    let (k1, k2) = (0.62 * (r(2) - 0.35), 0.4 * (r(3) - 0.5));
    let d = 0.075 + 0.03 * r(4);
    schutt::scholle(bp, [0.0, 0.06 + 0.5 * g * k1.abs(), 0.0], [g, g * k1, 0.0], [0.0, 0.7 * g * k2, 0.7 * g], [-d * k1, d, -d * k2], (hs::BETON, farben::BETON, farben::BETON_DUNKEL), salz);
    if eisen && !grob {
        for i in 0..3 {
            let z = 0.45 * g * (i as f32 - 1.0);
            let a = [0.80 * g, 0.06 + 0.5 * g * k1.abs() + 0.8 * g * k1, z];
            let b = [a[0] + 0.12 + 0.16 * r(10 + i), a[1] + 0.03 + 0.10 * r(20 + i), z + 0.08 * (r(30 + i) - 0.5)];
            bp.stab(hs::GLATT, farben::ROST, a, b, 0.014);
        }
    }
}

// ---- in the scene

struct Zelle {
    um: [f64; 2],
    teile: Vec<(MeshId, InstanceId)>,
    stuecke: Vec<Stueck>,
    weithin: usize,
    ids: Vec<InstanceId>,
    /// the ground's number it was made from (erde::Stand::stempel), in how many steps a metre, when (µs)
    stempel: u32,
    je: i32,
    wann: u64,
}

pub struct Schuttnetz {
    da: BTreeMap<(i32, i32), Zelle>,
    /// (0 steps: there is nothing to see there)
    leer: BTreeMap<(i32, i32), u32>,
    strom: Strom<(u32, i32, Option<Fertig>)>,
    warten: Vec<((i32, i32), (u32, i32, Option<Fertig>))>,
    /// each model near by, as from farther off
    modelle: Vec<(MeshId, MaterialId)>,
    /// for which state of the ground, from where it was looked through last when nothing was to do (Stand::nr, eight metres)
    ruhig: Option<(u32, [i32; 2])>,
    /// (for the measurements) the longest it held a picture up (µs)
    /// (for the measurements) the longest it held a picture up (µs), with what
    haelt: (u64, &'static str),
    pub stuecke: usize,
    pub punkte: usize,
}

impl Default for Schuttnetz {
    fn default() -> Schuttnetz {
        Schuttnetz { da: BTreeMap::new(), leer: BTreeMap::new(), strom: Strom::neu(Art::Schutt, 0), warten: Vec::new(), modelle: Vec::new(), ruhig: None, haelt: (0, ""), stuecke: 0, punkte: 0 }
    }
}

/// the models on the card, once there is something to show: `v` those that are there, it goes on until `bis` (µs) -> all of them are
pub fn modelle(r: &mut Renderer, stoffe: &[Vec<MaterialId>], v: &mut Vec<(MeshId, MaterialId)>, bis: u64) -> gpu::Result<bool> {
    for (i, m) in MODELLE.into_iter().enumerate() {
        for nr in 0..JE as u32 {
            if i * JE as usize + (nr as usize) < v.len() {
                continue;
            }
            if plat::time_us() > bis {
                return Ok(false);
            }
            let hin = |r: &mut Renderer, grob: bool| -> gpu::Result<(MeshId, MaterialId)> {
                let mut t = modell(m, nr, grob);
                let (stoff, mut n) = t.swap_remove(0);
                crate::bild_weite::richten(&mut n);
                Ok((netz_hin(r, &n)?, stoffe[stoff.0 as usize][stoff.1 as usize]))
            };
            let (nah, material) = hin(r, false)?;
            let (fern, _) = hin(r, true)?;
            // (by the share of the picture's height it takes: about 26 m, the end of the pieces)
            let r1 = r.mesh_info(nah).map_or(0.7, |i| i.radius as f32);
            let teil = |weit: f32| 2.0 * r1 / (2.0 * weit * 0.577);
            r.set_lods(nah, &[Lod { mesh: Some(fern), below: teil(26.0) }, Lod { mesh: None, below: teil(BROCKEN as f32) }])?;
            for q in [nah, fern] {
                r.set_mesh_views(q, MeshViews { camera: true, cascades: [true, true, false, false] })?;
            }
            v.push((nah, material));
        }
    }
    Ok(true)
}

pub fn lage(um: [f64; 2], q: &Stueck) -> Transform {
    let mut t = Transform::at([um[0] + q.ort[0] as f64, q.ort[1] as f64, um[1] + q.ort[2] as f64]);
    t.rot = [q.dreh.x as f32, q.dreh.y as f32, q.dreh.z as f32, q.dreh.w as f32];
    t.scale = [q.gross; 3];
    t
}

impl Zelle {
    fn weg(self, r: &mut Renderer, s: &mut Scene, punkte: &mut usize, stuecke: &mut usize) -> gpu::Result<()> {
        for (m, i) in self.teile {
            s.remove(i)?;
            *punkte -= r.mesh_info(m).map_or(0, |i| i.vertices as usize);
            r.remove_mesh(m)?;
        }
        *stuecke -= self.ids.len();
        for i in self.ids {
            s.remove(i)?;
        }
        Ok(())
    }
}

impl Schuttnetz {
    pub fn wartet(&self) -> usize {
        self.warten.len() + self.strom.warten.len()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn setzen(&mut self, r: &mut Renderer, s: &mut Scene, w: &Arc<Welt>, material: &[Vec<MaterialId>], sch: &Schlange, b: &Blick, sofort: bool, zeit: &Zeitmass) -> gpu::Result<()> {
        let e = w.erde();
        if e.tafeln.is_empty() && self.da.is_empty() {
            return Ok(());
        }
        let seite = SEITE as f64;
        let kasten = |n: (i32, i32)| [n.0 as f64 * seite, n.1 as f64 * seite, (n.0 + 1) as f64 * seite, (n.1 + 1) as f64 * seite];
        let stempel = |n: (i32, i32)| { let k = kasten(n); e.stempel([k[0] - 8.0, k[1] - 8.0, k[2] + 8.0, k[3] + 8.0]) };
        let weg = |n: (i32, i32)| b.weg(n.0 as f64 * seite, n.1 as f64 * seite, seite);
        // (dust reaches some metres farther than what it comes from)
        let leer = |n: (i32, i32)| { let k = kasten(n); !e.trifft(k, 8.0) && e.krater_in(k).is_empty() };
        let hier = (e.nr, [ab(b.auge.x / 8.0), ab(b.auge.z / 8.0)]);
        let ruhig = self.ruhig == Some(hier) && self.warten.is_empty();
        // ---- what is too far, what lies there no longer
        let fort: Vec<(i32, i32)> = self.da.keys().copied().filter(|_| !ruhig).filter(|n| weg(*n) > WEIT[3] || leer(*n)).collect();
        for n in fort {
            if let Some(z) = self.da.remove(&n) {
                z.weg(r, s, &mut self.punkte, &mut self.stuecke)?;
            }
        }
        self.leer.retain(|n, _| weg(*n) < WEIT[3]);
        let jetzt = plat::time_us();
        // ---- what is wanted: every square over a tile near by whose ground changed, or that comes nearer
        let mut soll: Vec<((i32, i32), f32)> = Vec::new();
        let r0 = (WEIT[2] / seite) as i32 + 1;
        let (mi, mk) = (ab(b.auge.x / seite), ab(b.auge.z / seite));
        let mut spaeter = false;
        for k in (mk - r0..=mk + r0).filter(|_| !ruhig) {
            for i in mi - r0..=mi + r0 {
                let n = (i, k);
                let d = weg(n);
                if d > WEIT[2] {
                    continue;
                }
                let st = stempel(n);
                if leer(n) || self.leer.get(&n) == Some(&st) {
                    continue;
                }
                // (it keeps its half metres a while)
                let alt = self.da.get(&n);
                let je = if d < VORN * if alt.is_some_and(|z| z.je == 3) { 1.4 } else { 1.0 } { 3 } else if d < WEIT[0] * if alt.is_some_and(|z| z.je >= 2) { 1.18 } else { 1.0 } { 2 } else if d < WEIT[1] * if alt.is_some_and(|z| z.je == 1) { 1.12 } else { 1.0 } { 1 } else { 0 };
                if alt.is_some_and(|z| z.stempel == st && z.je == je) {
                    continue;
                }
                if alt.is_some_and(|z| !sofort && jetzt < z.wann + PAUSE) || self.warten.iter().any(|q| q.0 == n) {
                    spaeter = true;
                    continue;
                }
                soll.push(((i, k * 4 + je), b.fehlt(n.0 as f64 * seite, n.1 as f64 * seite, seite, if alt.is_some() { 0.6 } else { 1.2 })));
            }
        }
        self.ruhig = (soll.is_empty() && !spaeter).then_some(hier);
        let w1 = w.clone();
        self.strom.weiter(sch, soll, sofort, move |n| {
            let (z, je) = ((n.0, n.1.div_euclid(4)), n.1.rem_euclid(4));
            let e = w1.erde();
            let k = [(z.0 * SEITE) as f64 - 8.0, (z.1 * SEITE) as f64 - 8.0, ((z.0 + 1) * SEITE) as f64 + 8.0, ((z.1 + 1) * SEITE) as f64 + 8.0];
            (e.stempel(k), je, netz(&w1, &e, z, je))
        });
        self.warten.extend(self.strom.warten.drain(..).map(|(n, f)| ((n.0, n.1.div_euclid(4)), f)));
        // (a few in each picture: all at once held one up)
        if self.modelle.len() < MODELLE.len() * JE as usize && !modelle(r, material, &mut self.modelle, if sofort { u64::MAX } else { jetzt + 1500 })? {
            self.haelt = self.haelt.max((plat::time_us() - jetzt, "Modelle"));
            return Ok(());
        }
        let suchen = plat::time_us() - jetzt;
        // ---- up with them, the nearest first, at most four in a picture
        self.warten.sort_by(|a, b| weg(b.0).total_cmp(&weg(a.0)));
        let mut zahl = 0;
        while (sofort || zahl < 4 && zeit.frei()) && let Some((n, (st, je, f))) = self.warten.pop() {
            zahl += 1;
            let mut alt = self.da.remove(&n);
            if let Some(f) = f.filter(|_| weg(n) < WEIT[3]) {
                let mut teile = Vec::new();
                for (stoff, m) in &f.teile {
                    let mesh = netz_hin(r, m)?;
                    self.punkte += m.0.len();
                    // (it is as good as the ground: its shadow on itself is in its relief)
                    r.set_mesh_views(mesh, MeshViews { camera: true, cascades: [true, true, false, false] })?;
                    teile.push((mesh, s.add(Instance { mesh, material: material[stoff.0 as usize][stoff.1 as usize], transform: Transform::at([f.um[0], 0.0, f.um[1]]) })?));
                }
                self.da.insert(n, Zelle { um: f.um, teile, stuecke: f.stuecke, weithin: f.weithin, ids: Vec::new(), stempel: st, je, wann: jetzt });
            } else {
                self.leer.insert(n, st);
            }
            // (the pieces go over in the same picture: the very same ones where nothing but the distance changed)
            let neu = self.da.get_mut(&n);
            if let (Some(z), Some(a)) = (&neu, &mut alt) && z.stempel == a.stempel && z.stuecke.len() == a.stuecke.len() {
                let ids = core::mem::take(&mut a.ids);
                if let Some(z) = neu {
                    z.ids = ids;
                }
            }
            if let Some(a) = alt {
                let mut rest = JE_BILD.max(a.ids.len());
                a.weg(r, s, &mut self.punkte, &mut self.stuecke)?;
                if let Some(z) = self.da.get_mut(&n) {
                    stuecke(s, &self.modelle, z, weg(n) < NAH, &mut rest, &mut self.stuecke)?;
                }
            }
        }
        let netze = plat::time_us() - jetzt;
        // ---- what lies on them: near by, as many as a picture bears
        let mut rest = if sofort { usize::MAX } else { JE_BILD };
        let mut nah: Vec<((i32, i32), f64)> = self.da.iter().map(|(n, _)| (*n, weg(*n))).collect();
        nah.sort_unstable_by(|a, b| a.1.total_cmp(&b.1));
        for (n, d) in nah {
            let Some(z) = self.da.get_mut(&n) else { continue };
            // (what lies about by itself goes first when one walks away)
            while d > 1.25 * NAH && z.ids.len() > z.weithin && let Some(i) = z.ids.pop() {
                s.remove(i)?;
                self.stuecke -= 1;
            }
            if d < BROCKEN && self.stuecke < ZAHL {
                stuecke(s, &self.modelle, z, d < NAH, &mut rest, &mut self.stuecke)?;
            } else if d > 1.12 * BROCKEN && !z.ids.is_empty() {
                self.stuecke -= z.ids.len();
                for i in z.ids.drain(..) {
                    s.remove(i)?;
                }
            }
        }
        if !sofort {
            let ganz = plat::time_us() - jetzt;
            let am = [(suchen, "Suchen"), (netze - suchen, "Netze"), (ganz - netze, "Brocken")].into_iter().max().map_or("", |q| q.1);
            self.haelt = self.haelt.max((ganz, am));
        }
        Ok(())
    }

    pub fn stand(&self) -> alloc::string::String {
        alloc::format!("Schutt: {} Flächen, {} Tausend Punkte, {} Brocken, hielt ein Bild höchstens {:.1} ms auf ({})", self.da.len(), self.punkte / 1000, self.stuecke, self.haelt.0 as f64 / 1000.0, self.haelt.1)
    }
}

fn stuecke(s: &mut Scene, modelle: &[(MeshId, MaterialId)], z: &mut Zelle, alle: bool, rest: &mut usize, zahl: &mut usize) -> gpu::Result<()> {
    while z.ids.len() < if alle { z.stuecke.len() } else { z.weithin } && *rest > 0 && *zahl < ZAHL {
        let q = z.stuecke[z.ids.len()];
        let (mesh, material) = modelle[q.was as usize % modelle.len()];
        z.ids.push(s.add(Instance { mesh, material, transform: lage(z.um, &q) })?);
        *rest -= 1;
        *zahl += 1;
    }
    Ok(())
}
