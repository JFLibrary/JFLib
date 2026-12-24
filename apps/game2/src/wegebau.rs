// wegebau -- (wave 5) the people's ways made from the plan and the baked town (game2 --wegebau OUT --plan citymap.jfs --orte
// LINES --welt build/game2-stadt; apps/game2/tools/wege.py calls it): game2_core's wege.bin.  A tool, no part of the game
//
//   1. a raster of 25 cm over the town (and one over the hamlet): what the ground is (the plan's `ground`: pavement, lane,
//      square, path ...; on a bridge its pavements), its height and what stands on it (every triangle of the baked collision,
//      cut to each square it touches: something between 4 cm and 1.9 m above the ground blocks it)
//   2. crossings: strips of 2.5 m over a roadway from pavement to pavement, at both sides of every junction, at the tram's
//      stops and every 45 m between
//   3. how far every square is from what blocks and from ground one does not walk on: the room a person has there
//   4. nodes where the room is largest, 7 to 12 m apart, each taking the squares nearest to it on foot; two nodes whose
//      squares touch get a way: the best path between them through the middle of the free ground, then as few straight
//      pieces as keep to it.  Its points say how much room there is (wege.rs: Punkt), checked on every piece
//   5. the kerbs on the ways from the plan's own outlines: where exactly, at what slant
//   6. the places to go to: the doors and shop windows (content/leute/tueren.jfs), the plan's stops, benches, wells, special
//      buildings, free spots on the squares: each at the nearest way it reaches in a straight free line
//
// The file counts heights over the flat plan (gelaende.rs: `ueber`): every triangle of the baked town is laid back onto it by the ground's
// height under its corners.  The town's ground is cut along the same grid, so it comes out flat there, kerbs and all.
//
// Everything in fixed orders, ties to the smaller number: the same file from the same input.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use game::cellfile::{cell_path, CellData, ColliderShape, Pack};
use game2_core::daten::{Daten, Wert};
use game2_core::gelaende::Gelaende;
use game2_core::wege::{self, Netz, Punkt, Wegart, Ziel, Zielart, AUF_FAHRBAHN, AUF_FAHRWEG, LEIB, STUFE};
use physics::math::{sincos, sqrt};
use physics::{Iso, Quat, Vec3};

use crate::{arg, out};

const M: f64 = 0.25;

// what the ground is
const NICHTS: u8 = 0;
const GEHWEG: u8 = 1;
const GASSE: u8 = 2;
const PLAZA: u8 = 3;
const PLATZ: u8 = 4;
const PFAD: u8 = 5;
const FAHRBAHN: u8 = 6;
const UEBERGANG: u8 = 7;
const BRUECKE: u8 = 8;

/// so many squares of the raster to a side of one of the triangles' compartments
const FACH: usize = 4;

fn geht(k: u8) -> bool {
    !matches!(k, NICHTS | FAHRBAHN)
}

struct Feld {
    x0: f64,
    z0: f64,
    w: usize,
    h: usize,
    art: Vec<u8>,
    boden: Vec<f32>,
    /// the triangles one can stand on, and per square of FACH x FACH of the raster those that touch it: the exact height at a point
    flaechen: Vec<[[f64; 3]; 3]>,
    fach: Vec<Vec<u32>>,
    zu: Vec<bool>,
    /// metres a person's middle may move from here in any direction (negative: it may not stand here)
    frei: Vec<f32>,
}

impl Feld {
    fn neu(x0: f64, z0: f64, x1: f64, z1: f64) -> Feld {
        let (w, h) = (((x1 - x0) / M) as usize, ((z1 - z0) / M) as usize);
        Feld { x0, z0, w, h, art: vec![NICHTS; w * h], boden: vec![f32::NEG_INFINITY; w * h], flaechen: Vec::new(), fach: vec![Vec::new(); (w / FACH + 1) * (h / FACH + 1)], zu: vec![false; w * h], frei: vec![-1.0; w * h] }
    }
    fn bei(&self, x: f64, z: f64) -> Option<usize> {
        let (u, v) = ((x - self.x0) / M, (z - self.z0) / M);
        (u >= 0.0 && v >= 0.0 && u < self.w as f64 && v < self.h as f64).then(|| v as usize * self.w + u as usize)
    }
    /// the ground's height at a point itself: the triangles of the collision there (the raster knows it at its squares' middles,
    /// and beside a kerb the next one lies 15 cm lower)
    fn hoehe(&self, x: f64, z: f64) -> f64 {
        // (where the file will have it: it keeps places to a thirty-second of a metre)
        let (x, z) = (wege::gerundet(x, 0), wege::gerundet(z, 1));
        let Some(i) = self.bei(x, z) else { return 0.0 };
        let hoechst = if self.art[i] == BRUECKE { 0.65 } else { 0.1 };
        let mut y = f64::NEG_INFINITY;
        for &k in &self.fach[(i / self.w / FACH) * (self.w / FACH + 1) + i % self.w / FACH] {
            if let Some(h) = hoehe_auf(&self.flaechen[k as usize], x, z).filter(|h| *h <= hoechst) {
                y = y.max(h);
            }
        }
        if y.is_finite() {
            y
        } else if self.boden[i].is_finite() {
            self.boden[i] as f64
        } else {
            0.0
        }
    }

    fn mitte(&self, i: usize) -> (f64, f64) {
        (self.x0 + ((i % self.w) as f64 + 0.5) * M, self.z0 + ((i / self.w) as f64 + 0.5) * M)
    }
    fn frei_bei(&self, x: f64, z: f64) -> f64 {
        self.bei(x, z).map_or(-1.0, |i| self.frei[i] as f64)
    }
    /// the least room on the straight line between two points (sampled every half square)
    fn linie(&self, a: (f64, f64), b: (f64, f64)) -> f64 {
        let (dx, dz) = (b.0 - a.0, b.1 - a.1);
        let n = (sqrt(dx * dx + dz * dz) / (0.5 * M)) as usize + 1;
        (0..=n).map(|i| i as f64 / n as f64).map(|t| self.frei_bei(a.0 + dx * t, a.1 + dz * t)).fold(f64::INFINITY, f64::min)
    }
    /// every square a ring (or several: inside an odd number of them) holds the middle of
    fn ringe(&mut self, ringe: &[Vec<[f64; 2]>], mut f: impl FnMut(&mut Feld, usize)) {
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for p in ringe.iter().flatten() {
            lo = lo.min(p[1]);
            hi = hi.max(p[1]);
        }
        let r0 = (((lo - self.z0) / M - 0.5).max(0.0)) as usize;
        let r1 = (((hi - self.z0) / M + 1.0).max(0.0) as usize).min(self.h);
        let mut xs: Vec<f64> = Vec::new();
        for r in r0..r1 {
            let z = self.z0 + (r as f64 + 0.5) * M;
            xs.clear();
            for ring in ringe {
                for k in 0..ring.len() {
                    let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
                    if (a[1] <= z) != (b[1] <= z) {
                        xs.push(a[0] + (b[0] - a[0]) * (z - a[1]) / (b[1] - a[1]));
                    }
                }
            }
            xs.sort_by(|a, b| a.total_cmp(b));
            for p in xs.chunks_exact(2) {
                let c0 = ((p[0] - self.x0) / M - 0.5).max(-0.999);
                let c1 = (p[1] - self.x0) / M - 0.5;
                let mut c = (c0 + 1.0) as usize;
                while (c as f64) <= c1 && c < self.w {
                    f(self, r * self.w + c);
                    c += 1;
                }
            }
        }
    }
}

fn punkte(w: &Wert) -> Vec<[f64; 2]> {
    w.liste().unwrap_or(&[]).iter().filter_map(|p| p.zahlen::<2>()).collect()
}

fn text<'a>(w: &'a Wert, n: &str) -> &'a str {
    w.get(n).and_then(|v| v.text()).unwrap_or("")
}

fn zahl(w: &Wert, n: &str) -> f64 {
    w.get(n).and_then(|v| v.zahl()).unwrap_or(0.0)
}

/// a place along a polyline: the point and the direction there
fn entlang(p: &[[f64; 2]], s: f64) -> ([f64; 2], [f64; 2]) {
    let mut rest = s;
    for k in 1..p.len() {
        let d = [p[k][0] - p[k - 1][0], p[k][1] - p[k - 1][1]];
        let l = sqrt(d[0] * d[0] + d[1] * d[1]);
        if rest <= l || k + 1 == p.len() {
            let t = rest / l;
            return ([p[k - 1][0] + d[0] * t, p[k - 1][1] + d[1] * t], [d[0] / l, d[1] / l]);
        }
        rest -= l;
    }
    (p[0], [1.0, 0.0])
}

fn laenge(p: &[[f64; 2]]) -> f64 {
    p.windows(2).map(|q| sqrt((q[1][0] - q[0][0]) * (q[1][0] - q[0][0]) + (q[1][1] - q[0][1]) * (q[1][1] - q[0][1]))).sum()
}

/// the distance of a point to a polyline and how far along it the nearest place is
fn abstand(p: &[[f64; 2]], q: [f64; 2]) -> (f64, f64) {
    let (mut best, mut s) = ((f64::INFINITY, 0.0), 0.0);
    for k in 1..p.len() {
        let d = [p[k][0] - p[k - 1][0], p[k][1] - p[k - 1][1]];
        let l = sqrt(d[0] * d[0] + d[1] * d[1]);
        let e = [q[0] - p[k - 1][0], q[1] - p[k - 1][1]];
        let t = if l > 0.0 { ((e[0] * d[0] + e[1] * d[1]) / (l * l)).clamp(0.0, 1.0) } else { 0.0 };
        let f = [e[0] - d[0] * t, e[1] - d[1] * t];
        let a = sqrt(f[0] * f[0] + f[1] * f[1]);
        if a < best.0 {
            best = (a, s + l * t);
        }
        s += l;
    }
    best
}

/// the squared distance (in squares) of every square to the nearest one `f` marks (Felzenszwalb's lower envelopes)
fn ferne(w: usize, h: usize, f: impl Fn(usize) -> bool) -> Vec<f32> {
    const WEIT: f32 = 1e12;
    let mut d: Vec<f32> = (0..w * h).map(|i| if f(i) { 0.0 } else { WEIT }).collect();
    let n = w.max(h);
    let (mut g, mut v, mut z) = (vec![0.0f32; n], vec![0usize; n], vec![0.0f32; n + 1]);
    let mut eine = |d: &mut [f32], anfang: usize, schritt: usize, n: usize| {
        for i in 0..n {
            g[i] = d[anfang + i * schritt];
        }
        let mut k = 0usize;
        v[0] = 0;
        z[0] = f32::NEG_INFINITY;
        z[1] = f32::INFINITY;
        for q in 1..n {
            loop {
                let p = v[k];
                let s = ((g[q] + (q * q) as f32) - (g[p] + (p * p) as f32)) / (2 * (q - p)) as f32;
                if s <= z[k] && k > 0 {
                    k -= 1;
                    continue;
                }
                if s <= z[k] {
                    v[0] = q;
                    z[0] = f32::NEG_INFINITY;
                    z[1] = f32::INFINITY;
                } else {
                    k += 1;
                    v[k] = q;
                    z[k] = s;
                    z[k + 1] = f32::INFINITY;
                }
                break;
            }
        }
        let mut k = 0;
        for q in 0..n {
            while z[k + 1] < q as f32 {
                k += 1;
            }
            let a = q as f32 - v[k] as f32;
            d[anfang + q * schritt] = a * a + g[v[k]];
        }
    };
    for x in 0..w {
        eine(&mut d, x, w, h);
    }
    for r in 0..h {
        eine(&mut d, r * w, 1, w);
    }
    d
}

/// how high a triangle that looks up is over a point (None: beside it)
fn hoehe_auf(t: &[[f64; 3]; 3], x: f64, z: f64) -> Option<f64> {
    let (u, v) = ([t[1][0] - t[0][0], t[1][1] - t[0][1], t[1][2] - t[0][2]], [t[2][0] - t[0][0], t[2][1] - t[0][1], t[2][2] - t[0][2]]);
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let innen = |a: &[f64; 3], b: &[f64; 3]| (b[0] - a[0]) * (z - a[2]) - (b[2] - a[2]) * (x - a[0]);
    let (e0, e1, e2) = (innen(&t[0], &t[1]), innen(&t[1], &t[2]), innen(&t[2], &t[0]));
    ((e0 >= -1e-9 && e1 >= -1e-9 && e2 >= -1e-9) || (e0 <= 1e-9 && e1 <= 1e-9 && e2 <= 1e-9)).then(|| t[0][1] - (n[0] * (x - t[0][0]) + n[2] * (z - t[0][2])) / n[1])
}

/// a face that one can stand on (it lies flatter than 45 degrees)
fn oben(t: &[[f64; 3]; 3]) -> bool {
    let (u, v) = ([t[1][0] - t[0][0], t[1][1] - t[0][1], t[1][2] - t[0][2]], [t[2][0] - t[0][0], t[2][1] - t[0][1], t[2][2] - t[0][2]]);
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    n[1] * n[1] >= 0.5 * (n[0] * n[0] + n[2] * n[2] + n[1] * n[1])
}

/// a triangle cut to the square [x0, x0 + M] x [z0, z0 + M] -> its lowest and highest point there
fn schnitt(t: &[[f64; 3]; 3], x0: f64, z0: f64) -> Option<(f64, f64)> {
    let mut a: [[f64; 3]; 8] = [[0.0; 3]; 8];
    let mut n = 3;
    a[..3].copy_from_slice(t);
    for (achse, grenze, vz) in [(0, x0, 1.0), (0, x0 + M, -1.0), (2, z0, 1.0), (2, z0 + M, -1.0)] {
        let mut b = [[0.0; 3]; 8];
        let mut m = 0;
        for i in 0..n {
            let (p, q) = (a[i], a[(i + 1) % n]);
            let (dp, dq) = ((p[achse] - grenze) * vz, (q[achse] - grenze) * vz);
            if dp >= 0.0 && m < 8 {
                b[m] = p;
                m += 1;
            }
            if (dp >= 0.0) != (dq >= 0.0) && m < 8 {
                let t = dp / (dp - dq);
                b[m] = [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t, p[2] + (q[2] - p[2]) * t];
                m += 1;
            }
        }
        a = b;
        n = m;
        if n == 0 {
            return None;
        }
    }
    let y = a[..n].iter().map(|p| p[1]);
    Some((y.clone().fold(f64::INFINITY, f64::min), y.fold(f64::NEG_INFINITY, f64::max)))
}

/// every triangle of a cell's collision in the town's frame, its heights over the flat plan
fn dreiecke(d: &CellData, g: &Gelaende, mut f: impl FnMut(&[[f64; 3]; 3])) {
    let o = Vec3::from(d.origin());
    let flach = |p: Vec3| [p.x, g.ueber(p), p.z];
    for c in &d.colliders {
        let iso = Iso::new(o + Vec3::from(c.pos), Quat::new(c.rot[0], c.rot[1], c.rot[2], c.rot[3]));
        match &c.shape {
            ColliderShape::Mesh { positions, indices, .. } => {
                for t in indices.chunks_exact(3) {
                    f(&[0, 1, 2].map(|k| flach(iso.transform_point(Vec3::from(positions[t[k] as usize])))));
                }
            }
            ColliderShape::Box { half } => {
                let p = |i: usize| flach(iso.transform_point(Vec3::new(if i & 1 == 0 { -half[0] } else { half[0] }, if i & 2 == 0 { -half[1] } else { half[1] }, if i & 4 == 0 { -half[2] } else { half[2] })));
                for q in [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]] {
                    f(&[p(q[0]), p(q[1]), p(q[2])]);
                    f(&[p(q[0]), p(q[2]), p(q[3])]);
                }
            }
        }
    }
}

/// squares in the order of a cost, the smaller number first among equals
struct Haufen(alloc::collections::BinaryHeap<core::cmp::Reverse<(u32, u32)>>);

impl Haufen {
    fn neu() -> Haufen {
        Haufen(alloc::collections::BinaryHeap::new())
    }
    fn rein(&mut self, k: f32, i: usize) {
        self.0.push(core::cmp::Reverse((k.to_bits(), i as u32)));
    }
    fn raus(&mut self) -> Option<(f32, usize)> {
        self.0.pop().map(|r| (f32::from_bits(r.0 .0), r.0 .1 as usize))
    }
}

struct Bau {
    knoten: Vec<Punkt>,
    kanten: Vec<wege::KanteRoh>,
    ziele: Vec<(Zielart, Vec3, Vec3, f64, u16, u16, f64)>,
    namen: Vec<String>,
}

pub fn run(ziel: &str) -> i32 {
    match bauen(ziel) {
        Ok(()) => 0,
        Err(e) => {
            out(&format!("game2 --wegebau: {e}\n"));
            1
        }
    }
}

fn lies(p: &str) -> Result<String, String> {
    let b = plat::read_file(p).ok_or_else(|| format!("{p} fehlt"))?;
    String::from_utf8(b).map_err(|_| format!("{p}: kein UTF-8"))
}

fn bauen(ziel: &str) -> Result<(), String> {
    let plan = Daten::lesen(&lies(&arg("--plan").ok_or("--plan fehlt")?)?)?;
    let zeilen = lies(&arg("--orte").ok_or("--orte fehlt")?)?;
    let welt = crate::welt::ordner().ok_or("keine gebackene Welt (--welt)")?;
    let b = plat::read_file(&format!("{welt}/welt/koll/world.pack")).ok_or("welt/koll/world.pack fehlt")?;
    let pack = Pack::decode(&b).map_err(|e| format!("{e:?}"))?;
    let gelaende = Gelaende::eingebaut()?;
    let mut bau = Bau { knoten: Vec::new(), kanten: Vec::new(), ziele: Vec::new(), namen: vec![String::new()] };
    let town = plan.get("town").ok_or("der Plan: town fehlt")?;
    let mut bloecke = vec![town.get("cells").ok_or("town.cells fehlt")?.clone()];
    bloecke.extend(town.get("hamlets").and_then(|h| h.liste()).unwrap_or(&[]).iter().cloned());
    for q in &bloecke {
        let c = 128.0;
        let feld = Feld::neu(zahl(q, "i0") * c, zahl(q, "k0") * c, (zahl(q, "i1") + 1.0) * c, (zahl(q, "k1") + 1.0) * c);
        block(&mut bau, feld, &gelaende, &plan, &zeilen, &pack, &format!("{welt}/welt/koll"))?;
    }
    let ziele: Vec<Ziel> = bau.ziele.iter().map(|&(art, ort, tuer, frei, name, kante, s)| Ziel { art, kante, s, ort, hoch: ort.y, gier: 0.0, frei, tuer, name }).collect();
    let bytes = wege::schreiben(&bau.knoten, &bau.kanten, &ziele, &bau.namen);
    let n = Netz::lesen(&bytes)?;
    out(&format!("{} Knoten, {} Wege ({} Punkte, {:.1} km), {} Ziele, {} Bytes\n", n.knoten.len(), n.kanten.len(), n.punkte.len(), n.kanten.iter().map(|k| k.laenge).sum::<f64>() / 1000.0, n.ziele.len(), bytes.len()));
    if !plat::write_file(ziel, &bytes) {
        return Err(format!("{ziel} lässt sich nicht schreiben"));
    }
    Ok(())
}

/// the sills of the doors: what one can stand on in the opening of the front, as it is baked (a house stands level on its slope,
/// so its sill lies higher or lower over the pavement than its plinth is high)
/// -> x, z, how high over the flat plan (negative infinity: nothing there), the plinth's height; by x
fn schwellen(f: &Feld, g: &Gelaende, zeilen: &str, daten: &[CellData]) -> Vec<(f64, f64, f64, f64)> {
    let mut schwellen: Vec<(f64, f64, f64, f64)> = Vec::new();
    for z in zeilen.lines() {
        let t: Vec<f64> = z.split_whitespace().map(|v| v.parse::<f64>().unwrap_or(0.0)).collect();
        if z.starts_with("tuer") && t.len() >= 10 && f.bei(t[2], t[3]).is_some() {
            schwellen.push((t[2] + t[4] * 0.05, t[3] + t[5] * 0.05, f64::NEG_INFINITY, t[7]));
        }
    }
    schwellen.sort_by(|a, b| a.0.total_cmp(&b.0));
    for d in daten {
        dreiecke(d, g, |t| {
            if !oben(t) {
                return;
            }
            let (lo, hi) = (t.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min), t.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max));
            let ab = schwellen.partition_point(|s| s.0 < lo);
            for s in schwellen[ab..].iter_mut().take_while(|s| s.0 <= hi) {
                if let Some(y) = hoehe_auf(t, s.0, s.1).filter(|y| y.is_finite() && *y > -0.75 && *y < 1.35) {
                    s.2 = s.2.max(y);
                }
            }
        });
    }
    let gemessen = schwellen.iter().filter(|s| s.2.is_finite()).count();
    let ab = schwellen.iter().filter(|s| s.2.is_finite()).map(|s| (s.2 - s.3).abs());
    out(&format!("  Schwellen: {gemessen} von {} gemessen, größter Unterschied zum Sockel {:.2} m\n", schwellen.len(), ab.fold(0.0, f64::max)));
    schwellen
}

#[allow(clippy::too_many_lines)]
fn block(bau: &mut Bau, mut f: Feld, g: &Gelaende, plan: &Daten, zeilen: &str, pack: &Pack, zellen: &str) -> Result<(), String> {
    let liste = |n: &str| plan.get(n).and_then(|w| w.liste()).unwrap_or(&[]);
    let t0 = plat::time_us();
    // ---- 1. the ground of the plan
    for g in liste("ground") {
        let k = match text(g, "kind") {
            "walk" => GEHWEG,
            "lane" => GASSE,
            "plaza" => PLAZA,
            "square" => PLATZ,
            "path" => PFAD,
            "road" => FAHRBAHN,
            _ => continue,
        };
        let ringe: Vec<Vec<[f64; 2]>> = g.get("rings").and_then(|r| r.liste()).unwrap_or(&[]).iter().map(punkte).collect();
        f.ringe(&ringe, |f, i| f.art[i] = k);
    }
    for b in liste("bridges") {
        let (a, e) = (b.get("a").and_then(|v| v.zahlen::<2>()).unwrap_or_default(), b.get("b").and_then(|v| v.zahlen::<2>()).unwrap_or_default());
        let breit = zahl(b, "width");
        let d = [e[0] - a[0], e[1] - a[1]];
        let l = sqrt(d[0] * d[0] + d[1] * d[1]);
        let (d, n) = ([d[0] / l, d[1] / l], [-d[1] / l, d[0] / l]);
        // (a street's bridge: its pavements, 2 m; a footbridge whole)
        let streifen: Vec<(f64, f64, u8)> = if breit > 8.0 { vec![(-0.5 * breit, 2.0 - 0.5 * breit, BRUECKE), (0.5 * breit - 2.0, 0.5 * breit, BRUECKE), (2.0 - 0.5 * breit, 0.5 * breit - 2.0, FAHRBAHN)] } else { vec![(-0.5 * breit, 0.5 * breit, BRUECKE)] };
        for (n0, n1, art) in streifen {
            let p = |s: f64, q: f64| [a[0] + d[0] * s + n[0] * q, a[1] + d[1] * s + n[1] * q];
            f.ringe(&[vec![p(0.0, n0), p(l, n0), p(l, n1), p(0.0, n1)]], |f, i| f.art[i] = art);
        }
    }
    // ---- the baked collision: the ground's height, then what stands on it
    let mut daten = Vec::new();
    let mut summe = 0u64;
    for pc in &pack.cells {
        let (ox, oz) = (pc.id.x as f64 * 128.0, pc.id.z as f64 * 128.0);
        if ox + 160.0 < f.x0 || oz + 160.0 < f.z0 || ox - 32.0 > f.x0 + f.w as f64 * M || oz - 32.0 > f.z0 + f.h as f64 * M {
            continue;
        }
        let p = format!("{zellen}/{}", cell_path(pc.id));
        let mut d = CellData::decode(&plat::read_file(&p).ok_or_else(|| format!("{p} fehlt"))?).map_err(|e| format!("{p}: {e:?}"))?;
        d.meshes = Vec::new();
        d.instances = Vec::new();
        daten.push(d);
    }
    for phase in 0..2 {
        for d in &daten {
            dreiecke(d, g, |t| {
                let (mut lo, mut hi) = (t[0], t[0]);
                for p in &t[1..] {
                    for a in 0..3 {
                        lo[a] = lo[a].min(p[a]);
                        hi[a] = hi[a].max(p[a]);
                    }
                }
                if lo[1] > 2.6 || hi[1] < -0.6 {
                    return;
                }
                if phase == 0 {
                    summe += 1;
                }
                let c = |v: f64, o: f64, n: usize| ((v - o) / M).clamp(0.0, n as f64 - 1.0) as usize;
                if hi[0] < f.x0 || hi[2] < f.z0 {
                    return;
                }
                let (c0, c1, r0, r1) = (c(lo[0], f.x0, f.w), c(hi[0], f.x0, f.w), c(lo[2], f.z0, f.h), c(hi[2], f.z0, f.h));
                if phase == 0 {
                    // the ground: a face that looks up, its height at the square's middle
                    if !oben(t) || lo[1] > 0.65 {
                        return;
                    }
                    let nr = f.flaechen.len() as u32;
                    f.flaechen.push(*t);
                    for r in r0 / FACH..=r1 / FACH {
                        for c in c0 / FACH..=c1 / FACH {
                            f.fach[r * (f.w / FACH + 1) + c].push(nr);
                        }
                    }
                    for r in r0..=r1 {
                        for c in c0..=c1 {
                            let i = r * f.w + c;
                            if !geht(f.art[i]) && f.art[i] != FAHRBAHN {
                                continue;
                            }
                            let (x, z) = f.mitte(i);
                            if let Some(y) = hoehe_auf(t, x, z) {
                                // (the lowest storey one can stand on: nothing above 10 cm is the ground but on a bridge)
                                let hoechst = if f.art[i] == BRUECKE { 0.65 } else { 0.1 };
                                if y <= hoechst && y as f32 > f.boden[i] {
                                    f.boden[i] = y as f32;
                                }
                            }
                        }
                    }
                } else {
                    for r in r0..=r1 {
                        for c in c0..=c1 {
                            let i = r * f.w + c;
                            // (squares of other ground count as well: a wall on a yard stands at a pavement's edge)
                            if f.zu[i] {
                                continue;
                            }
                            let b = if f.boden[i].is_finite() { f.boden[i] as f64 } else { 0.0 };
                            if hi[1] <= b + 0.04 || lo[1] >= b + 1.9 {
                                continue;
                            }
                            let (x, z) = (f.x0 + c as f64 * M, f.z0 + r as f64 * M);
                            // (a kerb between two heights is no wall: what is no higher than the pavement does not block the roadway)
                            let unten = if b < -0.05 { 0.02 } else { b + 0.04 };
                            if let Some((y0, y1)) = schnitt(t, x, z) {
                                if y1 > unten && y0 < b + 1.9 {
                                    f.zu[i] = true;
                                }
                            }
                        }
                    }
                }
            });
        }
    }
    let schwellen = schwellen(&f, g, zeilen, &daten);
    drop(daten);
    out(&format!("  Raster {} x {}, {} Dreiecke bis 2,6 m, {} ms\n", f.w, f.h, summe, (plat::time_us() - t0) / 1000));
    // ---- 2. the crossings
    let strassen: Vec<(Vec<[f64; 2]>, f64, f64)> = liste("streets").iter().map(|s| (punkte(s.get("points").unwrap_or(&Wert::Nil)), zahl(s, "width"), zahl(s, "full_width"))).collect();
    let mut wege_alle: Vec<(Vec<[f64; 2]>, f64)> = strassen.iter().map(|s| (s.0.clone(), s.2)).collect();
    for n in ["lanes", "paths"] {
        wege_alle.extend(liste(n).iter().map(|s| (punkte(s.get("points").unwrap_or(&Wert::Nil)), zahl(s, "width"))));
    }
    let halte: Vec<[f64; 2]> = liste("points").iter().filter(|p| text(p, "kind") == "stop").filter_map(|p| p.get("at").and_then(|a| a.zahlen::<2>())).collect();
    let mut streifen: Vec<([f64; 2], [f64; 2], f64)> = Vec::new();
    for (si, (p, breit, voll)) in strassen.iter().enumerate() {
        if p.len() < 2 || *voll <= *breit + 0.5 {
            continue;
        }
        let l = laenge(p);
        // (a strip that can be walked: from pavement to pavement, free, the roadway between not wider than the street's)
        let passt = |f: &Feld, s: f64| -> Option<([f64; 2], [f64; 2], f64)> {
            let (q, d) = entlang(p, s);
            let n = [-d[1], d[0]];
            let mut enden = [0.0; 2];
            for (k, vz) in [(0, -1.0), (1, 1.0)] {
                // the first pavement beyond the roadway
                let mut t = 0.5 * breit - 0.6;
                let mut gut = None;
                while t < 0.5 * breit + 1.0 {
                    if f.bei(q[0] + n[0] * t * vz, q[1] + n[1] * t * vz).is_some_and(|i| matches!(f.art[i], GEHWEG | GASSE | PLATZ)) {
                        gut = Some(t);
                        break;
                    }
                    t += 0.1;
                }
                enden[k] = gut? * vz;
            }
            // half a metre beyond both kerbs free to stand, the strip itself roadway and free
            for q2 in [-0.9, -0.45, 0.0, 0.45, 0.9] {
                let mut t = enden[0] - 0.7;
                while t <= enden[1] + 0.7 {
                    let i = f.bei(q[0] + n[0] * t + d[0] * q2, q[1] + n[1] * t + d[1] * q2)?;
                    let strasse = t > enden[0] + 0.15 && t < enden[1] - 0.15;
                    if f.zu[i] || (strasse && !matches!(f.art[i], FAHRBAHN | UEBERGANG)) || (!strasse && f.art[i] == NICHTS) {
                        return None;
                    }
                    t += 0.2;
                }
            }
            Some((q, d, enden[1] - enden[0]))
        };
        // beside every junction: where another street, lane or path meets this one; at the stops
        let mut stellen: Vec<(f64, f64)> = Vec::new();
        for (wi, (w, wb)) in wege_alle.iter().enumerate() {
            if wi == si || w.len() < 2 {
                continue;
            }
            for k in 0..w.len() {
                let ende = k == 0 || k + 1 == w.len();
                let (a, s) = abstand(p, w[k]);
                if ende && a < 0.5 * voll + 1.0 {
                    stellen.push((s, 0.5 * wb));
                }
            }
            // (two that cross)
            let (mut s, mut seite) = (0.0, 0.0f64);
            let lw = laenge(w);
            while s <= lw {
                let (q, _) = entlang(w, s);
                let (a, sp) = abstand(p, q);
                let (pp, pd) = entlang(p, sp);
                let v = (q[0] - pp[0]) * -pd[1] + (q[1] - pp[1]) * pd[0];
                if a < 3.0 && seite * v < 0.0 {
                    stellen.push((sp, 0.5 * wb));
                }
                if a < 6.0 {
                    seite = v;
                } else {
                    seite = 0.0;
                }
                s += 1.0;
            }
        }
        for h in &halte {
            let (a, s) = abstand(p, *h);
            if a < 2.0 {
                stellen.push((s, 2.0));
            }
        }
        let mut belegt: Vec<f64> = Vec::new();
        stellen.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (s, halb) in stellen {
            for vz in [-1.0, 1.0] {
                let mut t = halb + 1.6;
                while t < halb + 14.0 {
                    let q = s + vz * t;
                    if q < 1.0 || q > l - 1.0 {
                        break;
                    }
                    if belegt.iter().any(|b| (b - q).abs() < 7.0) {
                        break;
                    }
                    if let Some(x) = passt(&f, q) {
                        streifen.push(x);
                        belegt.push(q);
                        break;
                    }
                    t += 0.5;
                }
            }
        }
        // and every 45 m between
        let mut q = 10.0;
        while q < l - 10.0 {
            if belegt.iter().all(|b| (b - q).abs() > 40.0) {
                if let Some(x) = passt(&f, q) {
                    streifen.push(x);
                    belegt.push(q);
                }
            }
            q += 1.0;
        }
    }
    let n_streifen = streifen.len();
    for (q, d, b) in &streifen {
        let n = [-d[1], d[0]];
        let p = |s: f64, t: f64| [q[0] + d[0] * s + n[0] * t, q[1] + d[1] * s + n[1] * t];
        let h = 0.5 * b + 0.5;
        // (the strip lies between its ends, not always in the street's middle: its rectangle a little longer, only roadway taken)
        f.ringe(&[vec![p(-1.25, -h), p(1.25, -h), p(1.25, h), p(-1.25, h)]], |f, i| {
            if f.art[i] == FAHRBAHN {
                f.art[i] = UEBERGANG;
            }
        });
    }
    // ---- 3. the room everywhere
    for i in 0..f.w * f.h {
        let soll = match f.art[i] {
            GEHWEG | GASSE | PLATZ | PFAD => 0.0,
            PLAZA | UEBERGANG => -0.15,
            _ => continue,
        };
        // (ground that is not where the plan has it: steps, a plinth; a square of the bake without a floor)
        if !f.boden[i].is_finite() || (f.boden[i] - soll as f32).abs() > 0.05 {
            f.zu[i] = f.zu[i] || (f.boden[i].is_finite() && (f.boden[i] - soll as f32).abs() > 0.05 && f.art[i] != UEBERGANG && f.art[i] != PLAZA) || !f.boden[i].is_finite();
        }
    }
    let d_zu = ferne(f.w, f.h, |i| f.zu[i]);
    let d_rand = ferne(f.w, f.h, |i| !geht(f.art[i]));
    for i in 0..f.w * f.h {
        if !geht(f.art[i]) || f.zu[i] {
            f.frei[i] = -1.0;
            continue;
        }
        let a = libm_sqrt(d_zu[i]) * M as f32 - 0.5 * M as f32 - LEIB as f32;
        let b = libm_sqrt(d_rand[i]) * M as f32 - 0.5 * M as f32 - 0.02;
        f.frei[i] = a.min(b).min(8.0);
    }
    drop(d_zu);
    drop(d_rand);
    // ---- 4. the nodes
    let gut: Vec<usize> = (0..f.w * f.h).filter(|&i| f.frei[i] >= 0.0).collect();
    let mut ordnung: Vec<(u32, usize)> = gut.iter().map(|&i| (((8.0 - f.frei[i].min(1.6)) * 10.0) as u32 * 2 + (f.art[i] == UEBERGANG) as u32 * 1000, i)).collect();
    ordnung.sort_unstable();
    let nachbarn = |i: usize, w: usize, h: usize| -> [(usize, f32); 8] {
        let (x, y) = (i % w, i / w);
        let mut o = [(usize::MAX, 0.0f32); 8];
        for (k, (dx, dy, l)) in [(1i64, 0i64, 1.0f32), (-1, 0, 1.0), (0, 1, 1.0), (0, -1, 1.0), (1, 1, 1.4142), (-1, 1, 1.4142), (1, -1, 1.4142), (-1, -1, 1.4142)].into_iter().enumerate() {
            let (a, b) = (x as i64 + dx, y as i64 + dy);
            if a >= 0 && b >= 0 && a < w as i64 && b < h as i64 {
                o[k] = ((b as usize) * w + a as usize, l * M as f32);
            }
        }
        o
    };
    let mut gedeckt = vec![false; f.w * f.h];
    let mut dist = vec![f32::INFINITY; f.w * f.h];
    let mut samen: Vec<usize> = Vec::new();
    let mut besucht: Vec<usize> = Vec::new();
    for &(_, i) in &ordnung {
        if gedeckt[i] {
            continue;
        }
        let r = 7.0 + f.frei[i].min(5.0);
        samen.push(i);
        let mut q = Haufen::neu();
        besucht.clear();
        dist[i] = 0.0;
        besucht.push(i);
        q.rein(0.0, i);
        while let Some((d, k)) = q.raus() {
            if d > dist[k] {
                continue;
            }
            gedeckt[k] = true;
            for (j, l) in nachbarn(k, f.w, f.h) {
                if j == usize::MAX || f.frei[j] < 0.0 || d + l > r || d + l >= dist[j] {
                    continue;
                }
                dist[j] = d + l;
                besucht.push(j);
                q.rein(d + l, j);
            }
        }
        for &k in &besucht {
            dist[k] = f32::INFINITY;
        }
    }
    drop(gedeckt);
    // the squares of each node: the cheapest way to it, dear where it is tight
    let mut wem = vec![u32::MAX; f.w * f.h];
    let mut vorher = vec![u32::MAX; f.w * f.h];
    let mut q = Haufen::neu();
    for (n, &i) in samen.iter().enumerate() {
        dist[i] = 0.0;
        wem[i] = n as u32;
        q.rein(0.0, i);
    }
    while let Some((d, k)) = q.raus() {
        if d > dist[k] {
            continue;
        }
        for (j, l) in nachbarn(k, f.w, f.h) {
            if j == usize::MAX || f.frei[j] < 0.0 {
                continue;
            }
            let e = d + l * (1.0 + 0.6 / (f.frei[j] + 0.15));
            if e < dist[j] {
                dist[j] = e;
                wem[j] = wem[k];
                vorher[j] = k as u32;
                q.rein(e, j);
            }
        }
    }
    // the best place where two nodes' squares touch
    let mut grenzen: BTreeMap<(u32, u32), (f32, usize, usize)> = BTreeMap::new();
    for &i in &gut {
        if wem[i] == u32::MAX {
            continue;
        }
        for (j, l) in nachbarn(i, f.w, f.h) {
            if j == usize::MAX || wem[j] == u32::MAX || wem[j] <= wem[i] {
                continue;
            }
            let k = dist[i] + dist[j] + l;
            let e = grenzen.entry((wem[i], wem[j])).or_insert((f32::INFINITY, 0, 0));
            if k < e.0 {
                *e = (k, i, j);
            }
        }
    }
    // ---- the connected parts: only what hangs together with much is kept
    let mut teil: Vec<usize> = (0..samen.len()).collect();
    fn wurzel(t: &mut [usize], mut i: usize) -> usize {
        while t[i] != i {
            t[i] = t[t[i]];
            i = t[i];
        }
        i
    }
    for &(a, b) in grenzen.keys() {
        let (a, b) = (wurzel(&mut teil, a as usize), wurzel(&mut teil, b as usize));
        teil[a.max(b)] = a.min(b);
    }
    let mut groesse = vec![0usize; samen.len()];
    for i in 0..samen.len() {
        groesse[wurzel(&mut teil, i)] += 1;
    }
    let max = groesse.iter().copied().max().unwrap_or(0);
    let mut nummer = vec![u16::MAX; samen.len()];
    let basis = bau.knoten.len();
    let tief: Vec<[[f64; 2]; 2]> = liste("ground")
        .iter()
        .filter(|g| matches!(text(g, "kind"), "road" | "plaza"))
        .flat_map(|g| g.get("rings").and_then(|r| r.liste()).unwrap_or(&[]).iter().map(punkte))
        .flat_map(|r| (0..r.len()).map(move |k| [r[k], r[(k + 1) % r.len()]]).collect::<Vec<_>>())
        .filter(|e| e.iter().any(|p| p[0] > f.x0 - 1.0 && p[1] > f.z0 - 1.0 && p[0] < f.x0 + f.w as f64 * M + 1.0 && p[1] < f.z0 + f.h as f64 * M + 1.0))
        .collect();
    let linien: Vec<Vec<[f64; 2]>> = liste("trams").iter().map(|t| punkte(t.get("points").unwrap_or(&Wert::Nil))).collect();
    let schiene = |x: f64, z: f64| linien.iter().map(|l| abstand(l, [x, z]).0).fold(f64::INFINITY, f64::min);
    let marken = |f: &Feld, x: f64, z: f64| -> u8 {
        match f.bei(x, z).map(|i| f.art[i]) {
            Some(UEBERGANG) => AUF_FAHRBAHN,
            Some(PLAZA) if schiene(x, z) < 4.0 => AUF_FAHRWEG,
            _ => 0,
        }
    };
    let mut weg_klein = 0;
    for (n, &i) in samen.iter().enumerate() {
        if groesse[wurzel(&mut teil, n)] * 20 < max {
            weg_klein += 1;
            continue;
        }
        nummer[n] = bau.knoten.len() as u16;
        let (x, z) = f.mitte(i);
        bau.knoten.push(Punkt { ort: Vec3::new(x, f.hoehe(x, z), z), frei: f.frei[i] as f64, schraege: 0.0, marken: marken(&f, x, z) });
    }
    let kanten0 = bau.kanten.len();
    for (&(a, b), &(_, i, j)) in &grenzen {
        let (na, nb) = (nummer[a as usize], nummer[b as usize]);
        if na == u16::MAX || nb == u16::MAX {
            continue;
        }
        let mut pfad = Vec::new();
        let mut k = i;
        loop {
            pfad.push(k);
            if vorher[k] == u32::MAX {
                break;
            }
            k = vorher[k] as usize;
        }
        pfad.reverse();
        let mut k = j;
        loop {
            pfad.push(k);
            if vorher[k] == u32::MAX {
                break;
            }
            k = vorher[k] as usize;
        }
        let pts = kante(&f, &pfad, &tief, &marken);
        // what it is: over a roadway, else what most of it lies on
        let mut zahl = [0usize; 9];
        for &k in &pfad {
            zahl[f.art[k] as usize] += 1;
        }
        let art = if zahl[UEBERGANG as usize] > 3 {
            Wegart::Uebergang
        } else {
            let m = [(GEHWEG, Wegart::Gehweg), (GASSE, Wegart::Gasse), (PLAZA, Wegart::Platz), (PLATZ, Wegart::Platz), (PFAD, Wegart::Pfad), (BRUECKE, Wegart::Bruecke)];
            let mut best = m[0];
            for e in m {
                if zahl[e.0 as usize] > zahl[best.0 as usize] {
                    best = e;
                }
            }
            best.1
        };
        if pts.len() > 255 {
            return Err(format!("ein Weg mit {} Punkten", pts.len()));
        }
        bau.kanten.push((na, nb, art, pts));
    }
    out(&format!("  {} Streifen über Fahrbahnen, {} Knoten ({} in kleinen Inseln weggelassen), {} Wege\n", n_streifen, bau.knoten.len() - basis, weg_klein, bau.kanten.len() - kanten0));
    let eng = bau.kanten[kanten0..].iter().filter(|k| k.3.iter().any(|p| p.frei < 0.25)).count();
    out(&format!("  {eng} Wege mit einer Stelle unter 1 m Breite\n"));
    // ---- 6. the places
    ziele(bau, &f, plan, zeilen, &schwellen, kanten0, &schiene)?;
    if let Some(d) = arg("--raster") {
        let name = format!("{d}/raster_{}.png", basis);
        let mut img = Vec::with_capacity(f.w * f.h * 4);
        for i in 0..f.w * f.h {
            let c = match f.art[i] {
                GEHWEG => [200, 200, 190],
                GASSE => [220, 200, 150],
                PLAZA => [235, 215, 170],
                PLATZ => [225, 225, 160],
                PFAD => [190, 220, 160],
                FAHRBAHN => [110, 110, 120],
                UEBERGANG => [150, 190, 230],
                BRUECKE => [220, 170, 170],
                _ => [60, 70, 60],
            };
            let c = if f.zu[i] { [c[0] / 3, c[1] / 3, c[2] / 3] } else if f.frei[i] < 0.0 && geht(f.art[i]) { [230, 120, 120] } else { c };
            img.extend_from_slice(&[c[0], c[1], c[2], 255]);
        }
        let mut punkt = |x: f64, z: f64, c: [u8; 3], r: i64| {
            if let Some(i) = f.bei(x, z) {
                let (cx, cy) = ((i % f.w) as i64, (i / f.w) as i64);
                for dy in -r..=r {
                    for dx in -r..=r {
                        let (a, b) = (cx + dx, cy + dy);
                        if a >= 0 && b >= 0 && a < f.w as i64 && b < f.h as i64 {
                            let o = (b as usize * f.w + a as usize) * 4;
                            img[o..o + 3].copy_from_slice(&c);
                        }
                    }
                }
            }
        };
        for (a, b, art, pts) in &bau.kanten[kanten0..] {
            let mut l = vec![bau.knoten[*a as usize]];
            l.extend(pts.iter().copied());
            l.push(bau.knoten[*b as usize]);
            for q in l.windows(2) {
                let d = q[1].ort - q[0].ort;
                let n = (d.length() / 0.2) as usize + 1;
                for k in 0..=n {
                    let p = q[0].ort + d * (k as f64 / n as f64);
                    punkt(p.x, p.z, if *art == Wegart::Uebergang { [0, 60, 255] } else { [20, 20, 20] }, 0);
                }
            }
        }
        for k in &bau.knoten[basis..] {
            punkt(k.ort.x, k.ort.z, [255, 0, 0], 1);
        }
        for z in &bau.ziele {
            punkt(z.1.x, z.1.z, [160, 0, 200], 1);
        }
        plat::write_file(&name, &img_png::encode(&img, f.w, f.h, f.w * 4, false));
        out(&format!("  {name}\n"));
    }
    Ok(())
}

fn libm_sqrt(v: f32) -> f32 {
    sqrt(v as f64) as f32
}

/// a path of squares as a way's inner points: as few straight pieces as keep to the free middle, the kerbs where the plan has
/// them, the room checked along every piece
fn kante(f: &Feld, pfad: &[usize], tief: &[[[f64; 2]; 2]], marken: &dyn Fn(&Feld, f64, f64) -> u8) -> Vec<Punkt> {
    let orte: Vec<(f64, f64)> = pfad.iter().map(|&i| f.mitte(i)).collect();
    let n = orte.len();
    // the pieces
    let mut wahl = vec![0usize];
    let mut a = 0;
    while a + 1 < n {
        let mut b = a + 1;
        let mut enge = f64::INFINITY;
        let mut best = b;
        while b < n {
            enge = enge.min(f.frei[pfad[b]] as f64);
            let soll = (enge * 0.8).min(1.2) - 0.02;
            if f.linie(orte[a], orte[b]) >= soll.max(0.0) {
                best = b;
            } else if b > best + 12 {
                break;
            }
            b += 1;
        }
        wahl.push(best);
        a = best;
    }
    let mut linie: Vec<(f64, f64, f64)> = wahl.iter().map(|&k| (orte[k].0, orte[k].1, f.frei[pfad[k]] as f64)).collect();
    // the room on each piece: a point more where a straight line between the ends' says more than there is
    for _ in 0..6 {
        let mut neu = vec![linie[0]];
        let mut fertig = true;
        for w in linie.windows(2) {
            let (a, b) = (w[0], w[1]);
            let l = sqrt((b.0 - a.0) * (b.0 - a.0) + (b.1 - a.1) * (b.1 - a.1));
            let m = (l / 0.125) as usize + 1;
            let mut schlimm = (0.04, 0.0);
            for k in 1..m {
                let t = k as f64 / m as f64;
                let da = f.frei_bei(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                let fehlt = a.2 + (b.2 - a.2) * t - da;
                if fehlt > schlimm.0 {
                    schlimm = (fehlt, t);
                }
            }
            if schlimm.1 > 0.0 && l > 0.6 {
                let t = schlimm.1;
                let p = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                neu.push((p.0, p.1, f.frei_bei(p.0, p.1).max(0.0)));
                fertig = false;
            }
            neu.push(b);
        }
        linie = neu;
        if fertig {
            break;
        }
    }
    // the rest: the ends give way (never the nodes, whose room belongs to other ways as well: a point beside them)
    let m = linie.len();
    for k in 0..m - 1 {
        let (a, b) = (linie[k], linie[k + 1]);
        let l = sqrt((b.0 - a.0) * (b.0 - a.0) + (b.1 - a.1) * (b.1 - a.1));
        let s = (l / 0.125) as usize + 1;
        let mut fehlt = 0.0f64;
        for j in 1..s {
            let t = j as f64 / s as f64;
            fehlt = fehlt.max(a.2 + (b.2 - a.2) * t - f.frei_bei(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t).max(0.0));
        }
        if fehlt > 0.0 {
            if k > 0 {
                linie[k].2 = (linie[k].2 - fehlt).max(0.0);
            }
            if k + 2 < m {
                linie[k + 1].2 = (linie[k + 1].2 - fehlt).max(0.0);
            }
        }
    }
    // the heights: a kerb between two points of different height, where an outline of the low ground crosses the piece
    let hoehe = |x: f64, z: f64| f.hoehe(x, z);
    let mut aus: Vec<Punkt> = Vec::new();
    for k in 0..m {
        let (x, z, frei) = linie[k];
        if k > 0 && k + 1 < m {
            aus.push(Punkt { ort: Vec3::new(x, hoehe(x, z), z), frei, schraege: 0.0, marken: marken(f, x, z) });
        }
        if k + 1 == m {
            break;
        }
        let (x1, z1, frei1) = linie[k + 1];
        let (dx, dz) = (x1 - x, z1 - z);
        let l = sqrt(dx * dx + dz * dz);
        let mut schnitte: Vec<(f64, f64)> = Vec::new();
        for e in tief {
            let (p, q) = (e[0], e[1]);
            if p[0].min(q[0]) > x.max(x1) || p[0].max(q[0]) < x.min(x1) || p[1].min(q[1]) > z.max(z1) || p[1].max(q[1]) < z.min(z1) {
                continue;
            }
            let (ex, ez) = (q[0] - p[0], q[1] - p[1]);
            let det = dx * ez - dz * ex;
            if det.abs() < 1e-9 {
                continue;
            }
            let t = ((p[0] - x) * ez - (p[1] - z) * ex) / det;
            let u = ((p[0] - x) * dz - (p[1] - z) * dx) / det;
            if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                // how far along the way the kerb runs per metre to the right of it: right of (dx, dz) is (-dz, dx) with z down
                let (lx, lz) = (dx / l, dz / l);
                let (vor, rechts) = (ex * lx + ez * lz, -ex * lz + ez * lx);
                schnitte.push((t, if rechts.abs() > 1e-6 { vor / rechts } else { 0.0 }));
            }
        }
        schnitte.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (t, schraege) in schnitte {
            let p = |t: f64| (x + dx * t, z + dz * t);
            let e = 0.3 / l;
            let (v, n) = (p((t - e).max(0.0)), p((t + e).min(1.0)));
            let (hv, hn) = (hoehe(v.0, v.1), hoehe(n.0, n.1));
            if (hv - hn).abs() < 0.08 {
                continue;
            }
            let (hx, hz) = p(t);
            let frei = frei + (frei1 - frei) * t;
            let mv = marken(f, v.0, v.1);
            let mn = marken(f, n.0, n.1);
            let runde = |h: f64| if h < -0.08 { -0.15 } else { 0.0 };
            aus.push(Punkt { ort: Vec3::new(hx, runde(hv), hz), frei, schraege, marken: mv | STUFE });
            aus.push(Punkt { ort: Vec3::new(hx, runde(hn), hz), frei, schraege, marken: mn });
        }
    }
    // what the outlines did not give (a kerb within 30 cm of a piece's end, a corner): where the raster changes its height
    let (n0, n1) = (orte[0], orte[n - 1]);
    let ende = |p: (f64, f64)| Punkt { ort: Vec3::new(p.0, hoehe(p.0, p.1), p.1), frei: f.frei_bei(p.0, p.1).max(0.0), schraege: 0.0, marken: marken(f, p.0, p.1) };
    let mut alle = vec![ende(n0)];
    alle.extend(aus);
    alle.push(ende(n1));
    let mut neu: Vec<Punkt> = Vec::new();
    for k in 0..alle.len() {
        let a = alle[k];
        if k > 0 && k + 1 < alle.len() {
            neu.push(a);
        }
        let Some(b) = alle.get(k + 1).copied() else { break };
        if a.marken & STUFE != 0 || (a.ort.y - b.ort.y).abs() < 0.08 || a.ort.y.max(b.ort.y) > 0.1 {
            continue;
        }
        let (dx, dz) = (b.ort.x - a.ort.x, b.ort.z - a.ort.z);
        let l = sqrt(dx * dx + dz * dz).max(1e-6);
        let m = (l / 0.05) as usize + 1;
        let t = (1..=m).map(|j| j as f64 / m as f64).find(|t| (hoehe(a.ort.x + dx * t, a.ort.z + dz * t) - a.ort.y).abs() > 0.08).unwrap_or(0.5);
        let (x, z) = (a.ort.x + dx * t, a.ort.z + dz * t);
        // (its slant: the outline nearest to it)
        let naechster = tief.iter().map(|e| (abstand(&e[..], [x, z]).0, e)).fold((f64::INFINITY, None), |m, e| if e.0 < m.0 { (e.0, Some(e.1)) } else { m }).1;
        let schraege = naechster.map_or(0.0, |e| {
            let (ex, ez) = (e[1][0] - e[0][0], e[1][1] - e[0][1]);
            let (vor, rechts) = ((ex * dx + ez * dz) / l, (-ex * dz + ez * dx) / l);
            if rechts.abs() > 1e-6 { vor / rechts } else { 0.0 }
        });
        let frei = a.frei + (b.frei - a.frei) * t;
        neu.push(Punkt { ort: Vec3::new(x, a.ort.y, z), frei, schraege, marken: a.marken | STUFE });
        neu.push(Punkt { ort: Vec3::new(x, b.ort.y, z), frei, schraege, marken: b.marken });
    }
    // (the plan's outline and the baked kerb are not everywhere at one place, at a corner up to half a metre apart: the step goes to
    // where the ground has it)
    for k in 0..neu.len().saturating_sub(1) {
        let (a, b) = (neu[k], neu[k + 1]);
        if (a.ort.y - b.ort.y).abs() < 0.08 || (a.ort.x - b.ort.x).abs().max((a.ort.z - b.ort.z).abs()) > 0.02 {
            continue;
        }
        let (vor, nach) = (if k == 0 { alle[0] } else { neu[k - 1] }, neu.get(k + 2).copied().unwrap_or(alle[alle.len() - 1]));
        let stuecke = [(vor.ort, a.ort), (b.ort, nach.ort)];
        let mut gefunden: Option<(f64, f64, f64)> = None;
        // (from where the ground is as high as the way says before the step: the step before this one may lie a little beside its kerb)
        let mut schon = false;
        let mut weg = -(a.ort - vor.ort).length();
        for (p, q) in stuecke {
            let l = (q - p).length();
            let m = (l / 0.02) as usize + 1;
            for j in 1..m {
                let t = j as f64 / m as f64;
                let (x, z) = (p.x + (q.x - p.x) * t, p.z + (q.z - p.z) * t);
                let wie_vorher = (hoehe(x, z) - a.ort.y).abs() < 0.08;
                schon |= wie_vorher;
                if gefunden.is_none() && schon && !wie_vorher {
                    gefunden = Some((weg + l * t, x, z));
                }
            }
            weg += l;
        }
        if let Some((_, x, z)) = gefunden.filter(|g| g.0.abs() > 0.1) {
            for i in [k, k + 1] {
                (neu[i].ort.x, neu[i].ort.z) = (x, z);
            }
        }
    }
    // (an inner point right on a kerb: up and down again at one place; one step, or none)
    let mut k = 0;
    while k < neu.len() {
        let nah = |j: usize, neu: &[Punkt]| (neu[j].ort.x - neu[k].ort.x).abs().max((neu[j].ort.z - neu[k].ort.z).abs()) < 0.08;
        let mut e = k;
        while neu[k].marken & STUFE != 0 && e + 1 < neu.len() && nah(e + 1, &neu) {
            e += 1;
        }
        if e > k + 1 {
            let (a, b) = (neu[k], neu[e]);
            neu.drain(k + 1..=e);
            if (a.ort.y - b.ort.y).abs() >= 0.08 {
                neu.insert(k + 1, Punkt { ort: Vec3::new(a.ort.x, b.ort.y, a.ort.z), ..b });
            }
        }
        k += 1;
    }
    // (a step is where the next point lies above or below)
    for k in 0..neu.len() {
        let stufe = neu.get(k + 1).is_some_and(|n| (n.ort.y - neu[k].ort.y).abs() >= 0.08 && (n.ort.x - neu[k].ort.x).abs().max((n.ort.z - neu[k].ort.z).abs()) < 0.02);
        if !stufe {
            neu[k].marken &= !STUFE;
        }
    }
    neu
}

/// the places to go to
fn ziele(bau: &mut Bau, f: &Feld, plan: &Daten, zeilen: &str, schwellen: &[(f64, f64, f64, f64)], kanten0: usize, schiene: &dyn Fn(f64, f64) -> f64) -> Result<(), String> {
    // the ways' pieces: (way, how far along, a, b)
    let mut stuecke: Vec<(u16, f64, Vec3, Vec3)> = Vec::new();
    for (n, (a, b, _, pts)) in bau.kanten.iter().enumerate().skip(kanten0) {
        let mut l = vec![bau.knoten[*a as usize].ort];
        l.extend(pts.iter().map(|p| p.ort));
        l.push(bau.knoten[*b as usize].ort);
        let mut s = 0.0;
        for q in l.windows(2) {
            let d = q[1] - q[0];
            let len = sqrt(d.x * d.x + d.z * d.z);
            if len > 1e-6 {
                stuecke.push((n as u16, s, q[0], q[1]));
            }
            s += len;
        }
    }
    let mut korb: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
    let fach = |v: f64| (anim::floor(v / 8.0)) as i32;
    for (i, (_, _, a, b)) in stuecke.iter().enumerate() {
        for x in fach(a.x.min(b.x))..=fach(a.x.max(b.x)) {
            for z in fach(a.z.min(b.z))..=fach(a.z.max(b.z)) {
                korb.entry((x, z)).or_default().push(i);
            }
        }
    }
    // the nearest way a place reaches in a straight free line
    let an = |x: f64, z: f64| -> Option<(u16, f64)> {
        let mut best: Option<(f64, u16, f64)> = None;
        for kx in fach(x) - 1..=fach(x) + 1 {
            for kz in fach(z) - 1..=fach(z) + 1 {
                for &i in korb.get(&(kx, kz)).map_or(&[][..], |v| &v[..]) {
                    let (k, s, a, b) = stuecke[i];
                    let (dx, dz) = (b.x - a.x, b.z - a.z);
                    let l = sqrt(dx * dx + dz * dz);
                    let t = (((x - a.x) * dx + (z - a.z) * dz) / (l * l)).clamp(0.0, 1.0);
                    let (px, pz) = (a.x + dx * t, a.z + dz * t);
                    let d = sqrt((px - x) * (px - x) + (pz - z) * (pz - z));
                    if best.is_none_or(|c| d < c.0 - 1e-9) && f.linie((x, z), (px, pz)) >= 0.0 {
                        best = Some((d, k, s + l * t));
                    }
                }
            }
        }
        best.map(|b| (b.1, b.2))
    };
    let schwelle = |x: f64, z: f64| schwellen[schwellen.partition_point(|s| s.0 < x - 1e-9)..].iter().take_while(|s| s.0 <= x + 1e-9).find(|s| (s.1 - z).abs() < 1e-9).map(|s| s.2).filter(|y| y.is_finite());
    let mut namen: BTreeMap<String, u16> = BTreeMap::new();
    let mut ohne = 0usize;
    let mut zahl_art: BTreeMap<u8, usize> = BTreeMap::new();
    let boden = |x: f64, z: f64| f.hoehe(x, z);
    let mut dazu = |bau: &mut Bau, art: Zielart, x: f64, z: f64, tuer: Vec3, name: &str| -> bool {
        let frei = f.frei_bei(x, z);
        if frei < 0.0 {
            return false;
        }
        let Some((k, s)) = an(x, z) else { return false };
        let nn = if name.is_empty() {
            0
        } else {
            *namen.entry(name.to_string()).or_insert_with(|| {
                bau.namen.push(name.to_string());
                (bau.namen.len() - 1) as u16
            })
        };
        bau.ziele.push((art, Vec3::new(x, boden(x, z), z), tuer, frei.min(5.0), nn, k, s));
        *zahl_art.entry(art.nummer()).or_default() += 1;
        true
    };
    // straight out from a door or window to the first free ground (`ab`: not nearer)
    let hinaus = |x: f64, z: f64, nx: f64, nz: f64, ab: f64, weit: f64| -> Option<(f64, f64)> {
        let mut d = ab;
        while d <= weit {
            let (px, pz) = (x + nx * d, z + nz * d);
            if f.frei_bei(px, pz) >= 0.0 {
                return Some((px, pz));
            }
            d += 0.05;
        }
        None
    };
    for z in zeilen.lines() {
        let t: Vec<&str> = z.split_whitespace().collect();
        let zf = |i: usize| t.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
        if t.first() == Some(&"tuer") && t.len() >= 10 {
            let (x, zz, nx, nz, breite, sockel) = (zf(2), zf(3), zf(4), zf(5), zf(6), zf(7));
            if f.bei(x, zz).is_none() {
                continue;
            }
            let art = match (t[1], t[9]) {
                ("haustuer" | "ladentuer", "inn") => Zielart::Gasthaus,
                ("haustuer", _) => Zielart::Haustuer,
                ("ladentuer", _) => Zielart::Ladentuer,
                ("werkstatt", _) => Zielart::Werkstatt,
                ("schaufenster", _) => Zielart::Schaufenster,
                // (a gate into a yard: nobody goes there yet)
                _ => continue,
            };
            let name = if matches!(art, Zielart::Haustuer) { String::new() } else { t[10..].join(" ") };
            let ab = if art == Zielart::Schaufenster { 0.75 } else { 0.35 };
            match hinaus(x, zz, nx, nz, ab, 3.2) {
                Some((px, pz)) => {
                    let blatt = if art == Zielart::Schaufenster { Vec3::new(x, 1.2, zz) } else { Vec3::new(x + nx * 0.05, schwelle(x + nx * 0.05, zz + nz * 0.05).unwrap_or(sockel), zz + nz * 0.05) };
                    if !dazu(bau, art, px, pz, blatt, &name) {
                        ohne += 1;
                    }
                    // a wide window: two can stand before it
                    if art == Zielart::Schaufenster && breite > 1.7 {
                        for vz in [-1.0, 1.0] {
                            let (qx, qz) = (px - nz * 0.75 * vz, pz + nx * 0.75 * vz);
                            dazu(bau, art, qx, qz, Vec3::new(x - nz * 0.45 * vz, 1.2, zz + nx * 0.45 * vz), &name);
                        }
                    }
                }
                None => ohne += 1,
            }
        } else if t.first() == Some(&"anker") && t.len() >= 6 {
            // anker NAME x y z gier (degrees: the look out of the door)
            let (x, y, zz, g) = (zf(2), zf(3), zf(4), zf(5));
            if f.bei(x, zz).is_none() {
                continue;
            }
            let (s, c) = sincos(g * core::f64::consts::PI / 180.0);
            let (nx, nz) = (-s, -c);
            let (art, name) = match t[1] {
                "kirche_suedportal" | "kirche_westportal" => (Zielart::Kirche, "Stadtkirche St. Martin"),
                "rathaus_portal" => (Zielart::Rathaus, "Rathaus"),
                "bahnhof_eingang" => (Zielart::Bahnhof, "Bahnhof"),
                "muehle_tuer" => (Zielart::Muehle, "Kalmemühle"),
                _ => continue,
            };
            // (a portal under an arcade or on steps: as near as the free ground comes)
            for q in [0.0, -1.1, 1.1] {
                let (ox, oz) = (x - nz * q, zz + nx * q);
                if let Some((px, pz)) = hinaus(ox, oz, nx, nz, 0.4, 9.0) {
                    if !dazu(bau, art, px, pz, Vec3::new(x + nx * 0.1, y, zz + nz * 0.1), name) && q == 0.0 {
                        out(&format!("  {name}: kein Weg davor\n"));
                    }
                }
            }
        }
    }
    let ring = |bau: &mut Bau, dazu: &mut dyn FnMut(&mut Bau, Zielart, f64, f64, Vec3, &str) -> bool, art: Zielart, at: [f64; 2], n: usize, name: &str| {
        for k in 0..n {
            let (s, c) = sincos(core::f64::consts::PI * 2.0 * (k as f64 + 0.35) / n as f64);
            if let Some((px, pz)) = hinaus(at[0], at[1], s, c, 0.6, 5.0) {
                dazu(bau, art, px + s * 0.15, pz + c * 0.15, Vec3::new(at[0], 1.0, at[1]), name);
            }
        }
    };
    let pl = |n: &str| plan.get(n).and_then(|w| w.liste()).unwrap_or(&[]);
    for p in pl("points") {
        let Some(at) = p.get("at").and_then(|a| a.zahlen::<2>()) else { continue };
        if f.bei(at[0], at[1]).is_none() {
            continue;
        }
        let name = text(p, "name");
        match text(p, "kind") {
            "fountain" => ring(bau, &mut dazu, Zielart::Brunnen, at, 9, name),
            "monument" => ring(bau, &mut dazu, Zielart::Denkmal, at, 6, name),
            "column" => ring(bau, &mut dazu, Zielart::Saeule, at, 4, ""),
            "bench" => {
                // one sits on it: the place to go to lies before it (the bench looks to -z at bearing 0: stadt_planen.jfs turns it)
                let (s, c) = sincos(zahl(p, "bearing") * core::f64::consts::PI / 180.0);
                for q in [-0.45, 0.45] {
                    let (x, z) = (at[0] + c * q, at[1] + s * q);
                    if let Some((px, pz)) = hinaus(x, z, s, -c, 0.4, 2.5) {
                        dazu(bau, Zielart::Bank, px, pz, Vec3::new(x + s * 0.02, 0.45, z - c * 0.02), "");
                    }
                }
            }
            "stop" => {
                // along the platform: free pavement at both sides of the rails, not on the roadway
                let d = {
                    let l = pl("trams").first().map(|t| punkte(t.get("points").unwrap_or(&Wert::Nil))).unwrap_or_default();
                    let (_, s) = abstand(&l, at);
                    entlang(&l, s).1
                };
                let n = [-d[1], d[0]];
                for vz in [-1.0, 1.0] {
                    for q in [-4.0, -2.7, -1.4, 0.0, 1.4, 2.7, 4.0] {
                        let mut t = 2.6;
                        while t < 9.0 {
                            let (x, z) = (at[0] + d[0] * q + n[0] * t * vz, at[1] + d[1] * q + n[1] * t * vz);
                            let gut = f.bei(x, z).is_some_and(|i| matches!(f.art[i], GEHWEG | PLAZA | BRUECKE) && f.frei[i] >= 0.1);
                            // (a step back from the kerb: the raster knows it to a quarter of a metre)
                            let eben = [(0.3, 0.0), (-0.3, 0.0), (0.0, 0.3), (0.0, -0.3)].iter().all(|(a, b)| f.bei(x + a, z + b).is_some() && (boden(x + a, z + b) - boden(x, z)).abs() < 0.03);
                            if gut && eben {
                                dazu(bau, Zielart::Haltestelle, x, z, Vec3::new(x - n[0] * t * vz, 0.0, z - n[1] * t * vz), name);
                                break;
                            }
                            t += 0.1;
                        }
                    }
                }
            }
            _ => {}
        }
    }
    for s in pl("specials") {
        // (not built yet, nor are the school and the post: a view of the place, not a door)
        if !matches!(text(s, "kind"), "castle" | "chapel") {
            continue;
        }
        let Some(fr) = s.get("front") else { continue };
        let (a, b) = (fr.get("a").and_then(|v| v.zahlen::<2>()).unwrap_or_default(), fr.get("b").and_then(|v| v.zahlen::<2>()).unwrap_or_default());
        let d = [b[0] - a[0], b[1] - a[1]];
        let l = sqrt(d[0] * d[0] + d[1] * d[1]);
        let n = [-d[1] / l, d[0] / l];
        for t in [0.3, 0.5, 0.7] {
            let (x, z) = (a[0] + d[0] * t, a[1] + d[1] * t);
            if f.bei(x, z).is_some() {
                if let Some((px, pz)) = hinaus(x, z, n[0], n[1], 0.5, 12.0) {
                    dazu(bau, Zielart::Aussicht, px, pz, Vec3::new(x, 1.6, z), text(s, "name"));
                }
            }
        }
    }
    // the water: the bridges' pavements, the path along the river
    for b in pl("bridges") {
        let (a, e) = (b.get("a").and_then(|v| v.zahlen::<2>()).unwrap_or_default(), b.get("b").and_then(|v| v.zahlen::<2>()).unwrap_or_default());
        let breit = zahl(b, "width");
        let d = [e[0] - a[0], e[1] - a[1]];
        let l = sqrt(d[0] * d[0] + d[1] * d[1]);
        let (d, n) = ([d[0] / l, d[1] / l], [-d[1] / l, d[0] / l]);
        let mut s = 4.0;
        while s < l - 3.0 {
            for vz in [-1.0, 1.0] {
                let mut t = 0.5 * breit;
                while t > 0.5 * breit - 1.6 && t > 0.0 {
                    let (x, z) = (a[0] + d[0] * s + n[0] * t * vz, a[1] + d[1] * s + n[1] * t * vz);
                    if f.frei_bei(x, z) >= 0.0 {
                        dazu(bau, Zielart::Aussicht, x, z, Vec3::new(x + n[0] * 8.0 * vz, 0.0, z + n[1] * 8.0 * vz), text(b, "name"));
                        break;
                    }
                    t -= 0.05;
                }
            }
            s += 6.0;
        }
    }
    // free spots on the squares: room for a group, off the rails and off the middle of the ways
    for s in pl("squares") {
        let ringv = punkte(s.get("ring").unwrap_or(&Wert::Nil));
        let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for p in &ringv {
            for a in 0..2 {
                lo[a] = lo[a].min(p[a]);
                hi[a] = hi[a].max(p[a]);
            }
        }
        let innen = |x: f64, z: f64| {
            let mut n = false;
            for k in 0..ringv.len() {
                let (a, b) = (ringv[k], ringv[(k + 1) % ringv.len()]);
                if (a[1] <= z) != (b[1] <= z) && x < a[0] + (b[0] - a[0]) * (z - a[1]) / (b[1] - a[1]) {
                    n = !n;
                }
            }
            n
        };
        let schritt = if text(s, "kind") == "market" { 6.0 } else { 8.0 };
        let mut k = 0u32;
        let mut z = lo[1] + 2.0;
        while z < hi[1] {
            let mut x = lo[0] + 2.0 + if k % 2 == 0 { 0.0 } else { 0.5 * schritt };
            while x < hi[0] {
                // (off the grid by a little, from the place's own numbers)
                let w = (x * 7.13 + z * 3.71).abs();
                let (px, pz) = (x + (w - anim::floor(w)) * 2.0 - 1.0, z + ((w * 1.7) - anim::floor(w * 1.7)) * 2.0 - 1.0);
                if innen(px, pz) && f.frei_bei(px, pz) >= 1.3 && schiene(px, pz) > 5.5 {
                    dazu(bau, Zielart::Treff, px, pz, Vec3::new(px, 0.0, pz + 1.0), "");
                }
                x += schritt;
            }
            z += schritt * 0.87;
            k += 1;
        }
    }
    let zahlen: Vec<String> = zahl_art.iter().map(|(a, n)| format!("{:?} {n}", wege::ZIELARTEN[*a as usize])).collect();
    out(&format!("  Ziele: {}; {ohne} Türen ohne freien Platz davor\n", zahlen.join(", ")));
    Ok(())
}
