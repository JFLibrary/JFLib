// bild_land/krater_land -- holes in what is paved.  A street's mesh of a square kilometre stays as it is: the triangles over a hole are taken out of it on the card
// (Renderer::blank_indices), and what is left of them comes back cut to the hole's edge, bent as the ground was lifted round it, with a face of its courses.
//
//   Hoefe, decke   what a place is paved with: a way (Landstrich::wege), a yard, a runway (the places' grounds)
//   Schneider      a triangle cut to what is left of it: a quarter of a metre fine at the edge, whole where nothing happened
//   schnitt        an eighth of a kilometre's street meshes: which triangles go, what comes instead
//   Loecher        keeps the streets about the eye like that
//
// The edge is where the layer lies KANTE deep (schuttnetz.rs, whose floor begins there); below it the ground is the bodies' own.

use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::land_boden::fest;
use landstrich::typen::Grund;
use landstrich::wege::{Art as Wegart, Streifen};
use physics::Vec3;
use render3d::{Instance, InstanceId, MaterialId, MeshId, MeshViews, Renderer, Scene, Transform};
use rt::sync::SpinLock;

use super::erde::{Stand, Was};
use super::haeuser::kaputt::{kompakt, Kurz};
use super::haeuser::stoffe as hs;
use super::haeuser::zellen::ab;
use super::schlange::{Art, Blick, Schlange, Strom, Zeitmass};
use super::schuttnetz::{franse, netz_von, KANTE};
use super::schuttstoffe::{self as sst, Band};
use super::wege::{floor, stoffe as ws};
use super::{Stoff, Teil, Wann, Welt, KACHEL, X0, Z0};
use crate::bild_weite::Netz;

type P = (f32, f32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decke {
    Asphalt,
    /// setts, cobbles
    Steine,
    Beton,
    Platten,
}

impl Decke {
    fn band(self) -> Band {
        match self { Decke::Asphalt => Band::Asphalt, Decke::Steine => Band::Steine, Decke::Beton => Band::Beton, Decke::Platten => Band::Platten }
    }
}

fn von_grund(g: Grund) -> Option<Decke> {
    use Grund as G;
    Some(match g {
        G::Beton | G::Startbahn | G::Landeplatz | G::Vorfeld | G::Ladezone | G::Klaerbecken => Decke::Beton,
        G::Asphalt | G::Parkplatz | G::Hof | G::Exerzierplatz => Decke::Asphalt,
        G::Pflaster | G::Verbund => Decke::Steine,
        G::Platten | G::Badplatten => Decke::Platten,
        _ => return None,
    })
}

/// the places' grounds that reach into a box, the later ones over the earlier
pub struct Hoefe(Vec<(Vec<P>, [f32; 4], Option<Decke>)>);

impl Hoefe {
    pub fn neu(w: &Welt, k: [f64; 4]) -> Hoefe {
        Hoefe::aus(w.orte.kasten(k.map(|v| v as f32)).into_iter().map(|o| &w.l.orte[o as usize]), k)
    }

    pub fn aus<'a>(orte: impl Iterator<Item = &'a landstrich::orte::Ort>, k: [f64; 4]) -> Hoefe {
        let k = k.map(|v| v as f32);
        let mut v = Vec::new();
        for ort in orte {
            for f in ort.bestand.flaechen.iter().filter(|f| f.ecken.len() > 2) {
                let q = landstrich::geo::kasten(&f.ecken);
                let q = [q[0] + ort.x, q[1] + ort.z, q[2] + ort.x, q[3] + ort.z];
                if q[0] < k[2] && q[2] > k[0] && q[1] < k[3] && q[3] > k[1] {
                    v.push((f.ecken.iter().map(|p| (p.0 + ort.x, p.1 + ort.z)).collect(), q, von_grund(f.art)));
                }
            }
        }
        Hoefe(v)
    }

    pub fn an(&self, x: f32, z: f32) -> Option<Decke> {
        self.0.iter().rev().find(|(p, k, _)| {
            if x < k[0] || z < k[1] || x > k[2] || z > k[3] {
                return false;
            }
            let mut drin = false;
            for i in 0..p.len() {
                let (a, b) = (p[i], p[if i > 0 { i - 1 } else { p.len() - 1 }]);
                if (a.1 > z) != (b.1 > z) && x < (b.0 - a.0) * (z - a.1) / (b.1 - a.1) + a.0 {
                    drin = !drin;
                }
            }
            drin
        }).and_then(|f| f.2)
    }
}

/// what a way is paved with (Err: a way that is not)
pub fn weg(l: &landstrich::Landstrich, x: f64, z: f64) -> Option<Result<Decke, ()>> {
    let s = l.wege.an(x as f32, z as f32)?;
    Some(match (s.was, s.art) {
        (_, Wegart::Kies | Wegart::Erde | Wegart::Feldweg | Wegart::Waldweg) => Err(()),
        (Streifen::Gruen | Streifen::Mittelgruen | Streifen::Bankett, _) => Err(()),
        (Streifen::Gehweg, _) => Ok(Decke::Platten),
        (_, Wegart::Pflaster | Wegart::Kopfstein) => Ok(Decke::Steine),
        (_, Wegart::Platten) => Ok(Decke::Platten),
        _ => Ok(Decke::Asphalt),
    })
}

pub fn decke(w: &Welt, x: f64, z: f64, h: &Hoefe) -> Option<Decke> {
    match weg(w.l, x, z) {
        Some(d) => d.ok(),
        None => h.an(x as f32, z as f32),
    }
}

// ---- cutting

#[derive(Clone, Copy, Debug)]
pub struct Ecke {
    pub p: [f64; 3],
    pub n: [f32; 3],
    pub t: [f32; 2],
}

fn zwischen(a: &Ecke, b: &Ecke, t: f64) -> Ecke {
    let f = t as f32;
    Ecke { p: core::array::from_fn(|i| a.p[i] + (b.p[i] - a.p[i]) * t), n: core::array::from_fn(|i| a.n[i] + (b.n[i] - a.n[i]) * f), t: core::array::from_fn(|i| a.t[i] + (b.t[i] - a.t[i]) * f) }
}

/// what of a polygon lies where `d` is not below 0
fn halb(p: &[Ecke], d: &dyn Fn(&Ecke) -> f64, aus: &mut Vec<Ecke>) {
    aus.clear();
    for i in 0..p.len() {
        let (a, b) = (&p[i], &p[(i + 1) % p.len()]);
        let (u, v) = (d(a), d(b));
        if u >= 0.0 {
            aus.push(*a);
        }
        if (u >= 0.0) != (v >= 0.0) {
            aus.push(zwischen(a, b, u / (u - v)));
        }
    }
}

pub struct Schneider<'a> {
    pub w: &'a Welt,
    pub e: &'a Stand,
    pub hoefe: Hoefe,
    /// 4 m squares in which a crater is, round it: the first one's number, how many a side
    feld: (i32, i32, i32),
    da: Vec<bool>,
    pub um: [f64; 2],
    /// (hundreds of metres off) its edges in steps of half a metre, one face down instead of three
    pub grob: bool,
    pub aus: Vec<(Stoff, Netz)>,
    /// the corners there are: material, place (mm), way it faces, texture (quarters of a hundredth)
    ecken: BTreeMap<(Stoff, [i32; 3], [i32; 2], [i32; 2]), u32>,
}

const BLOCK: i32 = 4;

/// a metre of the layer that a crater made: a hole, the ground lifted round it
/// (a finger's breadth of earth lies on a street, it did not lift it: most of the ground a town's craters reach)
fn kraterig(p: super::erde::Punkt) -> bool {
    (p.a < 0 || p.a > 3 && p.schutt == 0) && p.was() == Was::Frei
}

/// the ground a crater left between the layer's metres (m)
fn tiefe(e: &Stand, x: f64, z: f64) -> f64 {
    let (i, k) = (ab(x), ab(z));
    let (a, b) = (x - i as f64, z - k as f64);
    let h = |i: i32, k: i32| { let p = e.punkt(i, k); if kraterig(p) { p.a as f64 * 0.01 } else { 0.0 } };
    (h(i, k) * (1.0 - a) + h(i + 1, k) * a) * (1.0 - b) + (h(i, k + 1) * (1.0 - a) + h(i + 1, k + 1) * a) * b
}

/// is what a place is paved with still there (not below 0).  The layer knows a value a metre: asked a hand's breadth or two beside the place, here this way,
/// there that, the edge has no straight pieces
pub fn bleibt(e: &Stand, x: f64, z: f64, salz: u32) -> f64 {
    let w = |k: u32, weit: f64| landstrich::noise::grad((x / weit) as f32, (z / weit) as f32, salz ^ k) as f64;
    let (dx, dz) = (0.34 * w(0x9A5, 0.85) + 0.13 * w(0x9A6, 0.27), 0.34 * w(0x9A7, 0.85) + 0.13 * w(0x9A8, 0.27));
    tiefe(e, x + dx, z + dz) + (KANTE + franse(x, z, salz)) as f64
}

impl<'a> Schneider<'a> {
    pub fn neu(w: &'a Welt, e: &'a Stand, k: [f64; 4], um: [f64; 2]) -> Schneider<'a> {
        let b = BLOCK as f64;
        let (i0, k0) = (ab(k[0] / b) - 1, ab(k[1] / b) - 1);
        let n = (ab(k[2] / b) - i0 + 2).max(ab(k[3] / b) - k0 + 2);
        let mut da = alloc::vec![false; (n * n) as usize];
        for q in 0..n * n {
            let (x, z) = ((i0 + q % n) * BLOCK, (k0 + q / n) * BLOCK);
            da[q as usize] = (-2..BLOCK + 2).any(|b| (-2..BLOCK + 2).any(|a| kraterig(e.punkt(x + a, z + b))));
        }
        Schneider { w, e, hoefe: Hoefe::neu(w, k), feld: (i0, k0, n), da, um, grob: false, aus: Vec::new(), ecken: BTreeMap::new() }
    }

    fn block(&self, i: i32, k: i32) -> bool {
        let (a, b, n) = (i - self.feld.0, k - self.feld.1, self.feld.2);
        a >= 0 && b >= 0 && a < n && b < n && self.da[(b * n + a) as usize]
    }

    /// does a box (metres) touch a square with a crater
    pub fn trifft(&self, k: [f64; 4]) -> bool {
        let b = BLOCK as f64;
        (ab(k[1] / b)..=ab(k[3] / b)).any(|q| (ab(k[0] / b)..=ab(k[2] / b)).any(|i| self.block(i, q)))
    }

    /// how high a surface was lifted there (below 0: it sank), whether it is still there (not below 0)
    fn an(&self, x: f64, z: f64) -> (f64, f64) {
        (tiefe(self.e, x, z).max(-(KANTE as f64) - 0.06), bleibt(self.e, x, z, self.w.l.salz))
    }

    /// a triangle as it is now.  `kante`: its edge shows what it is made of
    pub fn dreieck(&mut self, stoff: Stoff, e: [Ecke; 3], kante: bool) {
        let lo = |i: usize| e.iter().map(|q| q.p[i]).fold(f64::MAX, f64::min);
        let hi = |i: usize| e.iter().map(|q| q.p[i]).fold(f64::MIN, f64::max);
        let (x, z) = (lo(0), lo(2));
        let mut s = BLOCK as f64;
        while s < 1024.0 && (hi(0) >= (floor(x / s) + 1.0) * s || hi(2) >= (floor(z / s) + 1.0) * s) {
            s *= 2.0;
        }
        // (over a line of whole 1024 m no square has both sides of it: one piece for each)
        let (x0, z0) = (floor(x / s) * s, floor(z / s) * s);
        let (mut links, mut teil) = (Vec::new(), Vec::new());
        for a in (0..2).filter(|a| *a == 0 || hi(0) > x0 + s) {
            halb(&e, &|q| if a == 0 { x0 + s - q.p[0] } else { q.p[0] - x0 - s }, &mut links);
            for b in (0..2).filter(|b| *b == 0 || hi(2) > z0 + s) {
                halb(&links, &|q| if b == 0 { z0 + s - q.p[2] } else { q.p[2] - z0 - s }, &mut teil);
                self.quadrat(stoff, &teil, kante, x0 + a as f64 * s, z0 + b as f64 * s, s);
            }
        }
    }

    fn quadrat(&mut self, stoff: Stoff, p: &[Ecke], kante: bool, x: f64, z: f64, s: f64) {
        if p.len() < 3 {
            return;
        }
        let ruhig = if s >= BLOCK as f64 {
            !self.trifft([x + 0.01, z + 0.01, x + s - 0.01, z + s - 0.01])
        } else if s >= 1.0 {
            let (i, k, n) = (ab(x + 0.01), ab(z + 0.01), s as i32);
            !(-1..=n + 1).any(|b| (-1..=n + 1).any(|a| kraterig(self.e.punkt(i + a, k + b))))
        } else {
            false
        };
        if ruhig {
            return self.legen(stoff, p, None);
        }
        if self.fein(x, z, s) {
            let h = 0.5 * s;
            let (mut links, mut teil) = (Vec::new(), Vec::new());
            for a in 0..2 {
                let grenze = x + h;
                halb(p, &|q| if a == 0 { grenze - q.p[0] } else { q.p[0] - grenze }, &mut links);
                if links.len() < 3 || flach(&links) {
                    continue;
                }
                for b in 0..2 {
                    let grenze = z + h;
                    halb(&links, &|q| if b == 0 { grenze - q.p[2] } else { q.p[2] - grenze }, &mut teil);
                    if teil.len() >= 3 && !flach(&teil) {
                        let t = core::mem::take(&mut teil);
                        self.quadrat(stoff, &t, kante, x + a as f64 * h, z + b as f64 * h, h);
                    }
                }
            }
            return;
        }
        // ---- small enough: bent, cut
        let enger = if s > 0.25 { self.mit_nachbarn(p, x, z, s) } else { None };
        let p = enger.as_deref().unwrap_or(p);
        let werte: Vec<(f64, f64)> = p.iter().map(|q| self.an(q.p[0], q.p[2])).collect();
        if werte.iter().all(|w| w.1 < 0.0) {
            return;
        }
        let gebogen: Vec<Ecke> = p.iter().zip(&werte).map(|(q, w)| { let mut q = *q; q.p[1] += w.0; q }).collect();
        if werte.iter().all(|w| w.1 >= 0.0) {
            return self.legen(stoff, &gebogen, Some(()));
        }
        let mut bleibt = Vec::new();
        let mut rand: Vec<Ecke> = Vec::new();
        for i in 0..gebogen.len() {
            let k = (i + 1) % gebogen.len();
            let (u, v) = (werte[i].1, werte[k].1);
            if u >= 0.0 {
                bleibt.push(gebogen[i]);
            }
            if (u >= 0.0) != (v >= 0.0) {
                let q = zwischen(&gebogen[i], &gebogen[k], u / (u - v));
                bleibt.push(q);
                rand.push(q);
            }
        }
        if bleibt.len() < 3 {
            return;
        }
        self.legen(stoff, &bleibt, Some(()));
        if kante && rand.len() == 2 && p[0].n[1] > 0.5 {
            self.kante(rand[0], rand[1]);
        }
    }

    /// is a square cut on: at the edge itself down to a quarter of a metre, on what was only lifted a metre, as the layer knows it
    fn fein(&self, x: f64, z: f64, s: f64) -> bool {
        if s > 1.0 {
            true
        } else if s > 0.5 {
            let (i, k) = (ab(x + 0.01), ab(z + 0.01));
            (-1..=2).any(|b| (-1..=2).any(|a| self.e.punkt(i + a, k + b).a < 0))
        } else {
            s > 0.25 && !self.grob && [(0.0, 0.0), (s, 0.0), (0.0, s), (s, s), (0.5 * s, 0.5 * s)].iter().map(|q| self.an(x + q.0, z + q.1).1).any(|f| f < 0.11)
        }
    }

    /// a square's polygon with the corners its finer neighbours have on its edges: without them hairs of the dark below show between the two
    fn mit_nachbarn(&self, p: &[Ecke], x: f64, z: f64, s: f64) -> Option<Vec<Ecke>> {
        let halb = |x: f64, z: f64| self.fein(floor(x + 0.01), floor(z + 0.01), 1.0) && self.fein(x, z, 0.5);
        // (for each side the places along it)
        let seiten: [Vec<f64>; 4] = core::array::from_fn(|q| {
            let (hin, quer) = (if q % 2 == 0 { -0.5 } else { s }, q < 2);
            let dort = |v: f64| if quer { (x + hin, z + v) } else { (x + v, z + hin) };
            let mut v = Vec::new();
            if s > 0.5 {
                let m = dort(0.0);
                if self.fein(floor(m.0 + 0.01), floor(m.1 + 0.01), 1.0) {
                    v.extend(halb(m.0, m.1).then_some(0.25));
                    v.push(0.5);
                    let m = dort(0.5);
                    v.extend(halb(m.0, m.1).then_some(0.75));
                }
            } else {
                let m = dort(0.0);
                v.extend(halb(m.0, m.1).then_some(0.25));
            }
            v
        });
        if seiten.iter().all(|v| v.is_empty()) {
            return None;
        }
        let mut aus = Vec::with_capacity(p.len() + 4);
        for i in 0..p.len() {
            let (a, b) = (&p[i], &p[(i + 1) % p.len()]);
            aus.push(*a);
            for (q, v) in seiten.iter().enumerate() {
                let (c, l) = if q < 2 { (0, 2) } else { (2, 0) };
                let rand = [x, z][c / 2] + if q % 2 == 0 { 0.0 } else { s };
                if (a.p[c] - rand).abs() > 1e-6 || (b.p[c] - rand).abs() > 1e-6 || (a.p[l] - b.p[l]).abs() < 1e-3 {
                    continue;
                }
                let mut t: Vec<f64> = v.iter().map(|v| ([x, z][l / 2] + v - a.p[l]) / (b.p[l] - a.p[l])).filter(|t| *t > 1e-3 && *t < 1.0 - 1e-3).collect();
                t.sort_unstable_by(f64::total_cmp);
                aus.extend(t.into_iter().map(|t| zwischen(a, b, t)));
            }
        }
        Some(aus)
    }

    /// a polygon into the mesh; `gebogen`: its way it faces anew
    fn legen(&mut self, stoff: Stoff, p: &[Ecke], gebogen: Option<()>) {
        let um = self.um;
        let neigung = |q: &Ecke| -> [f32; 3] {
            if gebogen.is_none() || q.n[1] < 0.5 {
                return q.n;
            }
            let h = |x: f64, z: f64| self.an(x, z).0;
            let (dx, dz) = ((h(q.p[0] + 0.3, q.p[2]) - h(q.p[0] - 0.3, q.p[2])) / 0.6, (h(q.p[0], q.p[2] + 0.3) - h(q.p[0], q.p[2] - 0.3)) / 0.6);
            let v = Vec3::new(q.n[0] as f64 - dx, q.n[1] as f64, q.n[2] as f64 - dz).normalize_or_zero();
            [v.x as f32, v.y as f32, v.z as f32]
        };
        let n: Vec<[f32; 3]> = p.iter().map(neigung).collect();
        let m = netz_von(&mut self.aus, stoff);
        let ecken = &mut self.ecken;
        let nr: Vec<u32> = p.iter().zip(n).map(|(q, n)| {
            let o = [(q.p[0] - um[0]) as f32, q.p[1] as f32, (q.p[2] - um[1]) as f32];
            let rund = |v: f32, je: f32| ab((v * je + 0.5) as f64);
            *ecken.entry((stoff, o.map(|v| rund(v, 500.0)), [n[0], n[2]].map(|v| rund(v, 60.0)), q.t.map(|v| rund(v, 400.0)))).or_insert_with(|| {
                m.0.push(o);
                m.1.push(n);
                m.2.push(q.t);
                m.0.len() as u32 - 1
            })
        }).collect();
        for i in 1..nr.len() - 1 {
            let t = [nr[0], nr[i], nr[i + 1]];
            if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] {
                m.3.extend(t);
            }
        }
    }

    /// the face of the edge between two places of it: its courses, below them the bed that runs out into the hole
    fn kante(&mut self, a: Ecke, b: Ecke) {
        let (dx, dz) = (b.p[0] - a.p[0], b.p[2] - a.p[2]);
        let l = physics::math::sqrt(dx * dx + dz * dz);
        if l < 0.004 {
            return;
        }
        let m = [0.5 * (a.p[0] + b.p[0]), 0.5 * (a.p[2] + b.p[2])];
        // (towards the hole)
        let f = |x: f64, z: f64| self.an(x, z).1;
        let mut n = [dz / l, -dx / l];
        if f(m[0] + 0.12 * n[0], m[1] + 0.12 * n[1]) > f(m[0] - 0.12 * n[0], m[1] - 0.12 * n[1]) {
            n = [-n[0], -n[1]];
        }
        // (each corner's own way down, the same for both pieces that meet there: no gaps between them)
        let f = |x: f64, z: f64| self.an(x, z).1;
        let hinab = |q: &Ecke| -> [f64; 2] {
            let (x, z, r) = (q.p[0], q.p[2], 0.10);
            let v = [f(x - r, z) - f(x + r, z), f(x, z - r) - f(x, z + r)];
            let l = physics::math::sqrt(v[0] * v[0] + v[1] * v[1]);
            if l < 1e-6 || (v[0] * n[0] + v[1] * n[1]) < 0.25 * l { n } else { [v[0] / l, v[1] / l] }
        };
        // (one sees it from the hole)
        let (a, b) = if dz * n[0] - dx * n[1] > 0.0 { (a, b) } else { (b, a) };
        let band = decke(self.w, m[0], m[1], &self.hoefe).unwrap_or(Decke::Asphalt).band();
        let ganz = band as u8 as f64;
        let laengs = |q: &Ecke| if dx.abs() > dz.abs() { q.p[0] } else { q.p[2] } / sst::KANTENWEIT;
        // (a throw of the place itself, so that two pieces meet)
        let wurf = |q: &Ecke, k: u32| landstrich::noise::grad((q.p[0] * 3.1) as f32, (q.p[2] * 3.1) as f32, self.w.l.salz ^ k) as f64;
        let um = self.um;
        let reihe = |q: &Ecke, k: usize| -> ([f32; 3], [f32; 2]) {
            let (tief, vor) = [(0.0, 0.0), (0.115, 0.012 + 0.02 * wurf(q, 0x9E1)), (0.30, 0.13 + 0.06 * wurf(q, 0x9E2))][k];
            let hin = hinab(q);
            ([(q.p[0] + hin[0] * vor - um[0]) as f32, (q.p[1] - tief) as f32, (q.p[2] + hin[1] * vor - um[1]) as f32], [laengs(q) as f32, ((ganz + 0.012 + tief / sst::BANDHOCH) * 0.25) as f32])
        };
        let (u, v): (Vec<_>, Vec<_>) = ((0..3).map(|k| reihe(&a, k)).collect(), (0..3).map(|k| reihe(&b, k)).collect());
        let netz = netz_von(&mut self.aus, sst::KANTE);
        if self.grob {
            let nn = Vec3::new(n[0], 0.3, n[1]).normalize_or_zero();
            let o = netz.0.len() as u32;
            for q in [u[0], v[0], v[2], u[2]] {
                netz.0.push(q.0);
                netz.1.push([nn.x as f32, nn.y as f32, nn.z as f32]);
                netz.2.push(q.1);
            }
            netz.3.extend([o, o + 1, o + 2, o, o + 2, o + 3]);
            return;
        }
        for k in 0..2 {
            let steil = if k == 0 { 0.10 } else { 0.55 };
            let nn = Vec3::new(n[0], steil, n[1]).normalize_or_zero();
            let nn = [nn.x as f32, nn.y as f32, nn.z as f32];
            let o = netz.0.len() as u32;
            for q in [u[k], v[k], v[k + 1], u[k + 1]] {
                netz.0.push(q.0);
                netz.1.push(nn);
                netz.2.push(q.1);
            }
            netz.3.extend([o, o + 1, o + 2, o, o + 2, o + 3]);
        }
        // ---- the earth under them: nothing smooth shows between them and the wall of the hole
        let netz = netz_von(&mut self.aus, sst::ERDE);
        let nn = Vec3::new(n[0], 0.45, n[1]).normalize_or_zero();
        let o = netz.0.len() as u32;
        for (q, unten) in [(&u[2], 0.0f32), (&v[2], 0.0), (&v[2], 0.42), (&u[2], 0.42)] {
            netz.0.push([q.0[0], q.0[1] - unten, q.0[2]]);
            netz.1.push([nn.x as f32, nn.y as f32, nn.z as f32]);
            netz.2.push([(q.1[0] as f64 * sst::KANTENWEIT / sst::WEIT) as f32, unten / sst::WEIT as f32]);
        }
        netz.3.extend([o, o + 1, o + 2, o, o + 2, o + 3]);
    }
}

/// next to nothing of it
fn flach(p: &[Ecke]) -> bool {
    let mut s = Vec3::ZERO;
    let v = |q: &Ecke| Vec3::new(q.p[0] - p[0].p[0], q.p[1] - p[0].p[1], q.p[2] - p[0].p[2]);
    for i in 1..p.len() - 1 {
        s = s + v(&p[i]).cross(v(&p[i + 1]));
    }
    s.length() < 2e-7
}

/// what one drives on of a street's meshes: its surface, its kerbs, pavements, not what lies on it or stands beside it
pub fn fahrbahn(s: Stoff) -> bool {
    s.0 == ws::ASPHALT.0 && matches!(s, ws::ASPHALT | ws::PFLASTER | ws::KOPFSTEIN | ws::PLATTEN | ws::BORD)
}

/// paint and stains lie on a surface: they have no edge of their own
fn liegt_auf(s: Stoff) -> bool {
    matches!(s, ws::WEISS | ws::RISSE | ws::FLICKEN | ws::PFUETZE | ws::STEINRING | ws::ROTWEISS | ws::GELB)
}

/// the yard, the runway round a crater where no way's mesh lies: its surface to the edge, outwards a metre farther than it was lifted, there it ends ragged
/// (what is farther out is the land's map)
pub fn hof(s: &mut Schneider, n: (i32, i32), seite: i32) {
    let (x0, z0) = (n.0 * seite, n.1 * seite);
    // ---- which metres have to be laid anew
    let b = seite + 4;
    let nr = |i: i32, k: i32| ((k + 2) * b + i + 2) as usize;
    let mut neu = alloc::vec![false; (b * b) as usize];
    for k in -2..seite + 2 {
        for i in -2..seite + 2 {
            let (x, z) = (x0 + i, z0 + k);
            neu[nr(i, k)] = (0..=1).any(|b| (0..=1).any(|a| kraterig(s.e.punkt(x + a, z + b)))) && (-1..=2).any(|b| (-1..=2).any(|a| s.e.punkt(x + a, z + b).a < -2));
        }
    }
    if !neu.contains(&true) {
        return;
    }
    let salz = s.w.l.salz;
    let l = game2_core::flugplatz::Land(s.w.l);
    for k in 0..seite {
        for i in 0..seite {
            // (1 at a corner of what is new, 0 elsewhere)
            let rand = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|q| (-1..=0).any(|b| (-1..=0).any(|a| neu[nr(i + q.0 + a, k + q.1 + b)])) as i32 as f64);
            if rand == [0.0; 4] {
                continue;
            }
            let (x, z) = (x0 + i, z0 + k);
            let m = (x as f64 + 0.5, z as f64 + 0.5);
            if weg(s.w.l, m.0, m.1).is_some() {
                continue;
            }
            let Some(d) = s.hoefe.an(m.0 as f32, m.1 as f32) else { continue };
            let stoff = match d { Decke::Asphalt => hs::ASPHALT, Decke::Steine => hs::PFLASTER, Decke::Beton => hs::BETONPLATTE, Decke::Platten => hs::PLATTEN };
            let hoch = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|q| fest(l, (x + q.0) as f64, (z + q.1) as f64) + 0.012);
            let zwischen = |v: &[f64; 4], a: f64, b: f64| (v[0] * (1.0 - a) + v[1] * a) * (1.0 - b) + (v[3] * (1.0 - a) + v[2] * a) * b;
            let ecke = |a: f64, b: f64| {
                let (x, z) = (x as f64 + a, z as f64 + b);
                Ecke { p: [x, zwischen(&hoch, a, b), z], n: [0.0, 1.0, 0.0], t: [((x - x0 as f64) / 20.0) as f32, ((z - z0 as f64) / 20.0) as f32] }
            };
            if rand == [1.0; 4] {
                let e = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|q| ecke(q.0, q.1));
                s.dreieck(stoff, [e[0], e[2], e[1]], true);
                s.dreieck(stoff, [e[0], e[3], e[2]], true);
                continue;
            }
            // ---- its rim: thirds of a metre, cut
            const T: f64 = 1.0 / 3.0;
            let da = |q: &Ecke| {
                let g = |weit: f64, k: u32| landstrich::noise::grad((q.p[0] / weit) as f32, (q.p[2] / weit) as f32, salz ^ k) as f64;
                zwischen(&rand, q.p[0] - x as f64, q.p[2] - z as f64) - (0.5 + 0.28 * g(0.9, 0x9D1) + 0.16 * g(0.33, 0x9D2)).clamp(0.06, 0.94)
            };
            let mut p = Vec::new();
            for n in 0..9 {
                let (a, b) = ((n % 3) as f64 * T, (n / 3) as f64 * T);
                let e = [(0.0, 0.0), (T, 0.0), (T, T), (0.0, T)].map(|q| ecke(a + q.0, b + q.1));
                halb(&e, &da, &mut p);
                for i in 1..p.len().max(1) - 1 {
                    s.dreieck(stoff, [p[0], p[i + 1], p[i]], true);
                }
            }
        }
    }
}

// ---- the streets

/// a square of a kilometre's eighth: which indices of the kilometre's meshes go (by their materials), what comes instead
pub struct Schnitt {
    pub weg: Arc<Vec<(Stoff, Vec<(u32, u32)>)>>,
    pub teile: Vec<(Stoff, Netz)>,
    pub um: [f64; 2],
}

const ACHTEL: f64 = KACHEL / 8.0;

/// a mesh loses its triangles two at a time (schnitt): two that lie apart, the end of one street and the beginning of another, are no pair, the first
/// gets one without area beside it.  (One whose other half lay in another eighth of the kilometre stayed over its hole)
pub fn paarweise(m: &mut Netz) {
    let kasten = |t: &[u32]| {
        let mut k = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for i in t {
            let p = m.0[*i as usize];
            k = [k[0].min(p[0]), k[1].min(p[2]), k[2].max(p[0]), k[3].max(p[2])];
        }
        k
    };
    let mut aus = Vec::with_capacity(m.3.len() + 60);
    for t in m.3.chunks_exact(3) {
        if aus.len() % 6 == 3 {
            let (a, b) = (kasten(&aus[aus.len() - 3..]), kasten(t));
            if a[0] > b[2] + 0.1 || b[0] > a[2] + 0.1 || a[1] > b[3] + 0.1 || b[1] > a[3] + 0.1 {
                let e = aus[aus.len() - 1];
                aus.extend([e; 3]);
            }
        }
        aus.extend_from_slice(t);
    }
    m.3 = aus;
}

/// `netze`: the kilometre's as they went to the card (Welt::bauen)
/// `alt`: what is out of them already (that comes back whatever lies there now)
/// `grob`: as from far off
pub fn schnitt(w: &Welt, e: &Stand, netze: &([f64; 2], Vec<Teil>), n: (i32, i32), alt: &[(Stoff, Vec<(u32, u32)>)], grob: bool) -> Schnitt {
    let (x0, z0) = (X0 + n.0 as f64 * ACHTEL, Z0 + n.1 as f64 * ACHTEL);
    let um = [x0 + 0.5 * ACHTEL, z0 + 0.5 * ACHTEL];
    let mut s = Schneider::neu(w, e, [x0 - 18.0, z0 - 18.0, x0 + ACHTEL + 18.0, z0 + ACHTEL + 18.0], um);
    s.grob = grob;
    let mut weg = Vec::new();
    for (stoff, wann, m) in &netze.1 {
        if *wann != Wann::Nah {
            continue;
        }
        let mut v: Vec<(u32, u32)> = Vec::new();
        let fort = alt.iter().find(|a| a.0 == *stoff).map_or(&[][..], |a| &a.1);
        for (q, i) in m.3.chunks(6).enumerate() {
            // (two triangles at a time: a mesh with short indices cannot lose one alone)
            let p = |i: u32| m.0[i as usize];
            let mut k = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
            for i in i {
                let p = p(*i);
                let (x, z) = (p[0] as f64 + netze.0[0], p[2] as f64 + netze.0[1]);
                k = [k[0].min(x), k[1].min(z), k[2].max(x), k[3].max(z)];
            }
            // (what reaches out over the kilometre's edge belongs to the squares there: nobody else has its mesh)
            let rand = |v: f64, o: f64, n: i32| { let a = o + n.div_euclid(8) as f64 * KACHEL; v.clamp(a, a + KACHEL - 1e-3) };
            let (mx, mz) = (rand(0.5 * (k[0] + k[2]), X0, n.0), rand(0.5 * (k[1] + k[3]), Z0, n.1));
            if mx < x0 || mz < z0 || mx >= x0 + ACHTEL || mz >= z0 + ACHTEL {
                continue;
            }
            let von = q as u32 * 6;
            if !s.trifft(k) && !fort.iter().any(|a| a.0 <= von && von < a.0 + a.1) {
                continue;
            }
            match v.last_mut() {
                Some(l) if l.0 + l.1 == von => l.1 += i.len() as u32,
                _ => v.push((von, i.len() as u32)),
            }
            for t in i.chunks_exact(3) {
                if t[0] == t[1] || t[1] == t[2] || t[0] == t[2] {
                    continue;
                }
                let e = [t[0], t[1], t[2]].map(|i| { let q = m.0[i as usize]; Ecke { p: [q[0] as f64 + netze.0[0], q[1] as f64, q[2] as f64 + netze.0[1]], n: m.1[i as usize], t: m.2[i as usize] } });
                s.dreieck(*stoff, e, !liegt_auf(*stoff));
            }
        }
        if !v.is_empty() {
            weg.push((*stoff, v));
        }
    }
    let mut teile = core::mem::take(&mut s.aus);
    teile.retain(|t| !t.1.3.is_empty());
    Schnitt { weg: Arc::new(weg), teile, um }
}

/// the meshes as they go up, those of the edges about their square's height, 16 bytes a corner
type Fertig = Vec<(Stoff, f64, Kurz)>;

struct Platz {
    stempel: u32,
    grob: bool,
    wann: u64,
    schnitt: Schnitt,
    /// up, the kilometre's mesh it was taken out of
    teile: Vec<(MeshId, InstanceId)>,
    aus: Option<MeshId>,
}

type Vorrat = Arc<SpinLock<BTreeMap<(i32, i32), Arc<([f64; 2], Vec<Teil>)>>>>;

pub struct Loecher {
    da: BTreeMap<(i32, i32), Platz>,
    /// (the second number twice, one more: as from far off)
    strom: Strom<(u32, Schnitt, Fertig)>,
    /// the uncut meshes of kilometres with craters
    vorrat: Vorrat,
    /// (schuttnetz.rs) nothing was to do for this state from there
    ruhig: Option<(u32, [i32; 2])>,
    haelt: (u64, &'static str),
    pub punkte: usize,
}

impl Default for Loecher {
    fn default() -> Loecher {
        Loecher { da: BTreeMap::new(), strom: Strom::neu(Art::Loecher, 0), vorrat: Arc::new(SpinLock::new(BTreeMap::new())), ruhig: None, haelt: (0, ""), punkte: 0 }
    }
}

/// so far off streets have their holes (their meshes end at 480 m), so far they are kept; a square that still changes no more often than that (µs)
const WEIT: [f64; 2] = [520.0, 700.0];
const PAUSE: u64 = 250_000;
/// up to there its edges are fine, that far off they are coarse again (a quarter of a metre is a dot there)
const GROB: [f64; 2] = [230.0, 280.0];

impl Loecher {
    /// `strassen(km)`: that kilometre's meshes, if they are up
    #[allow(clippy::too_many_arguments)]
    pub fn setzen(&mut self, r: &mut Renderer, s: &mut Scene, w: &Arc<Welt>, material: &[Vec<MaterialId>], sch: &Schlange, b: &Blick, strassen: &dyn Fn((i32, i32)) -> Option<Vec<(Stoff, MeshId)>>, sofort: bool, zeit: &Zeitmass) -> gpu::Result<()> {
        let e = w.erde();
        if e.krater.is_empty() && self.da.is_empty() {
            return Ok(());
        }
        let kasten = |n: (i32, i32), r: f64| [X0 + n.0 as f64 * ACHTEL - r, Z0 + n.1 as f64 * ACHTEL - r, X0 + (n.0 + 1) as f64 * ACHTEL + r, Z0 + (n.1 + 1) as f64 * ACHTEL + r];
        let weg = |n: (i32, i32)| b.weg(X0 + n.0 as f64 * ACHTEL, Z0 + n.1 as f64 * ACHTEL, ACHTEL);
        let fort: Vec<(i32, i32)> = self.da.keys().copied().filter(|n| weg(*n) > WEIT[1]).collect();
        for n in fort {
            if let Some(p) = self.da.remove(&n) {
                self.punkte -= weg_damit(r, s, p.teile)?;
            }
        }
        let km = |n: (i32, i32)| (n.0.div_euclid(8), n.1.div_euclid(8));
        let jetzt = plat::time_us();
        // (some ten megabytes each)
        let fern = |k: &(i32, i32)| b.weg(X0 + k.0 as f64 * KACHEL, Z0 + k.1 as f64 * KACHEL, KACHEL) >= 900.0;
        if let Some(mut v) = self.vorrat.try_lock() {
            let k = v.keys().copied().find(|k| fern(k));
            let alt = k.and_then(|k| v.remove(&k));
            drop(v);
            if let Some(alt) = alt {
                sch.frei(alt);
            }
        }
        // ---- which squares: over a crater, near by
        let mut soll = Vec::new();
        let r0 = (WEIT[0] / ACHTEL) as i32 + 1;
        let (mi, mk) = (ab((b.auge.x - X0) / ACHTEL), ab((b.auge.z - Z0) / ACHTEL));
        let hier = (e.nr, [ab(b.auge.x / 16.0), ab(b.auge.z / 16.0)]);
        let ruhig = self.ruhig == Some(hier);
        let mut spaeter = false;
        for k in (mk - r0..=mk + r0).filter(|_| !ruhig) {
            for i in mi - r0..=mi + r0 {
                let n = (i, k);
                if weg(n) > WEIT[0] || !(0..8 * w.nx).contains(&i) || !(0..8 * w.nz).contains(&k) {
                    continue;
                }
                let st = e.stempel(kasten(n, 14.0));
                let grob = weg(n) > GROB[usize::from(self.da.get(&n).is_some_and(|p| !p.grob))];
                if st == 0 || self.da.get(&n).is_some_and(|p| p.stempel == st && p.grob == grob) || e.krater_in(kasten(n, 14.0)).is_empty() {
                    continue;
                }
                if self.da.get(&n).is_some_and(|p| !sofort && jetzt < p.wann + PAUSE) {
                    spaeter = true;
                    continue;
                }
                soll.push(((n.0, 2 * n.1 + i32::from(grob)), b.fehlt(X0 + i as f64 * ACHTEL, Z0 + k as f64 * ACHTEL, ACHTEL, 1.0)));
            }
        }
        self.ruhig = (soll.is_empty() && !spaeter).then_some(hier);
        let vorher: BTreeMap<(i32, i32), Arc<Vec<(Stoff, Vec<(u32, u32)>)>>> = soll.iter().filter_map(|q| { let n = (q.0.0, q.0.1.div_euclid(2)); self.da.get(&n).map(|p| (n, p.schnitt.weg.clone())) }).collect();
        let (w1, vorrat) = (w.clone(), self.vorrat.clone());
        self.strom.weiter(sch, soll, sofort, move |n| {
            let (n, grob) = ((n.0, n.1.div_euclid(2)), n.1 & 1 == 1);
            let k = (n.0.div_euclid(8), n.1.div_euclid(8));
            let da = vorrat.lock().get(&k).cloned();
            let netze = da.unwrap_or_else(|| { let v = Arc::new(w1.bauen(k.0, k.1, true)); vorrat.lock().insert(k, v.clone()); v });
            let e = w1.erde();
            let q = [X0 + n.0 as f64 * ACHTEL - 14.0, Z0 + n.1 as f64 * ACHTEL - 14.0, X0 + (n.0 + 1) as f64 * ACHTEL + 14.0, Z0 + (n.1 + 1) as f64 * ACHTEL + 14.0];
            let mut s = schnitt(&w1, &e, &netze, n, vorher.get(&n).map_or(&[][..], |v| &v[..]), grob);
            let hoch = w1.l.hoehe(s.um[0] as f32, s.um[1] as f32);
            let teile = core::mem::take(&mut s.teile).into_iter().map(|(stoff, m)| if [sst::KANTE, sst::ERDE].contains(&stoff) { (stoff, hoch as f64, kompakt(m, hoch)) } else { (stoff, 0.0, Kurz::Voll(m)) }).collect();
            (e.stempel(q), s, teile)
        });
        let suchen = plat::time_us() - jetzt;
        while (sofort || zeit.frei()) && let Some((n, (stempel, schnitt, netze))) = self.strom.warten.pop() {
            let (n, grob) = ((n.0, n.1.div_euclid(2)), n.1 & 1 == 1);
            let mut teile = Vec::new();
            for (stoff, hoch, m) in &netze {
                let (mesh, punkte) = m.hin(r)?;
                self.punkte += punkte;
                r.set_mesh_views(mesh, MeshViews { camera: true, cascades: [false; 4] })?;
                teile.push((mesh, s.add(Instance { mesh, material: material[stoff.0 as usize][stoff.1 as usize], transform: Transform::at([schnitt.um[0], *hoch, schnitt.um[1]]) })?));
            }
            let neu = Platz { stempel, grob, wann: jetzt, schnitt, teile, aus: None };
            if let Some(alt) = self.da.insert(n, neu) {
                self.punkte -= weg_damit(r, s, alt.teile)?;
            }
        }
        let netze = plat::time_us() - jetzt;
        // ---- out of the kilometre's meshes with what was replaced: again when those come anew
        for (n, p) in &mut self.da {
            let Some(v) = strassen(km(*n)).filter(|v| !v.is_empty()) else { continue };
            if p.aus == Some(v[0].1) {
                continue;
            }
            p.aus = Some(v[0].1);
            for (stoff, bereiche) in p.schnitt.weg.iter() {
                let Some((_, mesh)) = v.iter().find(|q| q.0 == *stoff) else { continue };
                for (von, zahl) in bereiche {
                    r.blank_indices(*mesh, *von, *zahl)?;
                }
            }
        }
        if !sofort {
            let ganz = plat::time_us() - jetzt;
            let am = [(suchen, "Suchen"), (netze - suchen, "Netze"), (ganz - netze, "Leeren")].into_iter().max().map_or("", |q| q.1);
            self.haelt = self.haelt.max((ganz, am));
        }
        Ok(())
    }

    /// another game: nothing is cut any more -> the kilometres whose meshes have to come anew
    pub fn leeren(&mut self, r: &mut Renderer, s: &mut Scene) -> gpu::Result<Vec<(i32, i32)>> {
        let mut km = Vec::new();
        for (n, p) in core::mem::take(&mut self.da) {
            km.push((n.0.div_euclid(8), n.1.div_euclid(8)));
            self.punkte -= weg_damit(r, s, p.teile)?;
        }
        km.sort_unstable();
        km.dedup();
        Ok(km)
    }

    pub fn wartet(&self) -> usize {
        self.strom.warten.len()
    }

    pub fn stand(&self) -> alloc::string::String {
        alloc::format!("Löcher in Straßen: {} Achtel, {} Tausend Punkte, höchstens {:.1} ms ({})", self.da.len(), self.punkte / 1000, self.haelt.0 as f64 / 1000.0, self.haelt.1)
    }
}

fn weg_damit(r: &mut Renderer, s: &mut Scene, v: Vec<(MeshId, InstanceId)>) -> gpu::Result<usize> {
    let mut n = 0;
    for (m, i) in v {
        s.remove(i)?;
        n += r.mesh_info(m).map_or(0, |i| i.vertices as usize);
        r.remove_mesh(m)?;
    }
    Ok(n)
}
