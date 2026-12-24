//! What the finished land is like, for those who build on it: the soil, how wet it is, the rock, how high it lies, where woods belong; its peaks, passes
//! and views; the names of its mountains and waters.

use crate::flusslauf::{misch, weit, P};
use crate::form::{Feld, Raster, RASTER_M};
use crate::landschaft::{Form, Gestein, Plan, Stelle};
use crate::namen::Namen;
use crate::noise::{fbm, grad, sin_cos, smooth};
use crate::seen::Seeart;
use crate::wasser::{Gewaesser, Wasser};
use crate::{vom_platz, Werk, OST, RAND, X0, X1, Z0, Z1};
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// how high it lies, as what grows there sees it
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Hoehenstufe {
    /// lowland: fields, meadows, oak and hornbeam, pines on sand
    Tiefland,
    /// hills up to some 300 m: fields and beech woods
    Huegelland,
    /// up to some 650 m: beech and spruce, pastures
    Bergland,
    /// up to some 1100 m: spruce and fir, few villages
    Gebirge,
    /// up to the tree line at some 1450 m: open woods, alpine pastures
    Almen,
    /// rock, scree, short grass
    Fels,
}

impl Hoehenstufe {
    pub fn von(h: f32) -> Hoehenstufe {
        match h {
            h if h < 120.0 => Hoehenstufe::Tiefland,
            h if h < 300.0 => Hoehenstufe::Huegelland,
            h if h < 650.0 => Hoehenstufe::Bergland,
            h if h < 1100.0 => Hoehenstufe::Gebirge,
            h if h < 1450.0 => Hoehenstufe::Almen,
            _ => Hoehenstufe::Fels,
        }
    }
}

/// a place's ground
#[derive(Clone, Copy, Debug)]
pub struct Boden {
    /// 0 .. 1: sand and rock poor, loess the best
    pub guete: f32,
    /// 0 .. 1: dry .. a bog or a flood plain's meadow
    pub naesse: f32,
    pub gestein: Gestein,
    pub stufe: Hoehenstufe,
    /// 0 .. 1: how likely it is a wood where men took the better ground for fields (steep, poor, high ground; no wood above the tree line)
    pub wald: f32,
    /// 0 .. 1 each: a bog; dunes and heath; mountains
    pub moor: f32,
    pub heide: f32,
    pub berg: f32,
}

#[derive(Clone, Debug)]
pub struct Gipfel {
    pub x: f32,
    pub z: f32,
    pub y: f32,
    /// so high it stands over the saddle to the next higher one
    pub schart: f32,
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct Pass {
    pub x: f32,
    pub z: f32,
    pub y: f32,
    /// the way over it (a unit; both ways are down)
    pub hin: P,
    pub name: String,
}

/// a place with a wide view: on a peak or at the edge of a steep slope
#[derive(Clone, Copy, Debug)]
pub struct Aussicht {
    pub x: f32,
    pub z: f32,
    pub y: f32,
    /// where one looks (a unit), how far down it goes there within 500 m
    pub hin: P,
    pub tief: f32,
}

/// a landscape with a name: a range, a bog, a heath
#[derive(Clone, Debug)]
pub struct Gegend {
    pub name: String,
    pub art: Form,
    pub x: f32,
    pub z: f32,
    /// the way it runs, half as long, half as wide
    pub hin: P,
    pub l: f32,
    pub b: f32,
    /// its highest place
    pub hoch: f32,
}

pub struct Landschaft {
    pub plan: Plan,
    pub gipfel: Vec<Gipfel>,
    pub paesse: Vec<Pass>,
    pub aussichten: Vec<Aussicht>,
    pub gegenden: Vec<Gegend>,
    nx: usize,
    nz: usize,
    /// every 100 m: soil, wetness, wood, bog, heath, mountains (0 .. 255), rock
    zellen: Vec<[u8; 6]>,
    gestein: Vec<Gestein>,
    hoehen: Vec<f32>,
    /// can one walk there from the western airfield (no water between, but for rivers)
    fest: Vec<bool>,
}

crate::ablage::ablegbar!(Landschaft { plan, gipfel, paesse, aussichten, gegenden, nx, nz, zellen, gestein, hoehen, fest });

impl Landschaft {
    /// the ground at a place
    pub fn boden(&self, x: f32, z: f32) -> Boden {
        let gx = ((x - X0 + RAND) / RASTER_M).clamp(0.0, (self.nx - 1) as f32 - 0.001);
        let gz = ((z - Z0 + RAND) / RASTER_M).clamp(0.0, (self.nz - 1) as f32 - 0.001);
        let (i, j) = (gx as usize, gz as usize);
        let (u, v) = (gx - i as f32, gz - j as f32);
        let k = j * self.nx + i;
        let e = [k, k + 1, k + self.nx, k + self.nx + 1];
        let g = [(1.0 - u) * (1.0 - v), u * (1.0 - v), (1.0 - u) * v, u * v];
        let m = |q: usize| e.iter().zip(g).map(|(&k, g)| self.zellen[k][q] as f32 * g).sum::<f32>() / 255.0;
        let h = e.iter().zip(g).map(|(&k, g)| self.hoehen[k] * g).sum::<f32>();
        Boden { guete: m(0), naesse: m(1), wald: m(2), moor: m(3), heide: m(4), berg: m(5), gestein: self.gestein[e[usize::from(u > 0.5) + 2 * usize::from(v > 0.5)]], stufe: Hoehenstufe::von(h) }
    }

    /// a place (or the water round it) that no road can reach without a bridge over the sea or a lake: an island, a spit
    pub fn insel(&self, x: f32, z: f32) -> bool {
        let i = ((x - X0 + RAND) / RASTER_M + 0.5).clamp(0.0, (self.nx - 1) as f32) as usize;
        let j = ((z - Z0 + RAND) / RASTER_M + 0.5).clamp(0.0, (self.nz - 1) as f32) as usize;
        !self.fest[j * self.nx + i]
    }

    pub fn neu(plan: Plan, f: &Feld, raster: Raster, aue: &[f32], w: &mut Wasser, seed: u64, werk: &Werk) -> Landschaft {
        let (nx, nz) = (raster.nx, raster.nz);
        let salz = plan.salz;
        let hoehen: Vec<f32> = werk.alle(nz, &|j| (0..nx).map(|i| f.spline(i as f32 * RASTER_M + X0 - RAND, j as f32 * RASTER_M + Z0 - RAND)).collect::<Vec<_>>()).concat();
        let w2 = &*w;
        let zellen: Vec<([u8; 6], Gestein)> = werk.alle(nz, &|j| {
            let z = j as f32 * RASTER_M + Z0 - RAND;
            (0..nx).map(|i| {
                let x = i as f32 * RASTER_M + X0 - RAND;
                let k = j * nx + i;
                zelle(&raster.v[k], hoehen[k], f.neigung(x, z, 70.0), aue[k], x, z, w2, salz)
            }).collect::<Vec<_>>()
        }).concat();
        let gestein = zellen.iter().map(|z| z.1).collect();
        let zellen: Vec<[u8; 6]> = zellen.into_iter().map(|z| z.0).collect();
        // ---- the mainland: from the western airfield over everything that is no lake and no sea
        let trocken: Vec<bool> = werk.alle(nz, &|j| (0..nx).map(|i| w2.see(i as f32 * RASTER_M + X0 - RAND, j as f32 * RASTER_M + Z0 - RAND).is_none_or(|s| s.0 >= 0.0)).collect::<Vec<_>>()).concat();
        let mut fest = vec![false; nx * nz];
        let mut stapel = vec![raster.nr(0.0, 0.0)];
        fest[stapel[0]] = true;
        while let Some(k) = stapel.pop() {
            let (i, j) = (k % nx, k / nx);
            for (a, b) in [(i.wrapping_sub(1), j), (i + 1, j), (i, j.wrapping_sub(1)), (i, j + 1)] {
                if a < nx && b < nz && trocken[b * nx + a] && !fest[b * nx + a] {
                    fest[b * nx + a] = true;
                    stapel.push(b * nx + a);
                }
            }
        }
        let mut namen = Namen::neu(seed);
        let (gipfel, paesse) = gipfel(&hoehen, nx, nz, &raster, &mut namen);
        let aussichten = aussichten(&hoehen, nx, nz, &gipfel);
        // ---- the landscapes' names
        let mut gegenden = Vec::new();
        for s in &plan.steine {
            let mut teile: Vec<(P, f32, f32)> = match s.art {
                Form::Graben => [-1.0, 1.0].iter().map(|v| { let d = v * (s.b + 5500.0); ((s.x - s.hin.1 * d, s.z + s.hin.0 * d), 26_000.0, 5500.0) }).collect(),
                Form::Alpen => { let d = 7500.0; vec![((s.x - s.hin.1 * d, s.z + s.hin.0 * d), 40_000.0, 7500.0)] }
                Form::Stufe => { let d = 2500.0; vec![((s.x - s.hin.1 * d, s.z + s.hin.0 * d), s.l.min(32_000.0), 2500.0)] }
                Form::Bogen => { let d = s.l; vec![((s.x + s.hin.0 * d, s.z + s.hin.1 * d), 0.6 * s.l, 2.0 * s.b)] }
                _ => vec![((s.x, s.z), s.l, s.b)],
            };
            for (p, l, b) in teile.drain(..) {
                let p = (p.0.clamp(X0 + 2000.0, X1 - 2000.0), p.1.clamp(Z0 + 2000.0, Z1 - 2000.0));
                let hoch = gipfel.iter().filter(|g| weit((g.x, g.z), p) < 0.8 * l.max(b)).map(|g| g.y).fold(hoehen[raster.nr(p.0, p.1)], f32::max);
                let hin = if matches!(s.art, Form::Bogen) { (-s.hin.1, s.hin.0) } else { s.hin };
                gegenden.push(Gegend { name: namen.gegend(s.art), art: s.art, x: p.0, z: p.1, hin, l, b, hoch });
            }
        }
        // (those between the mountains too)
        for r in &plan.raeume {
            use crate::landschaft::Raumart as R;
            let art = match r.art { R::Boerde => Form::Loess, R::Gaeu | R::Huegelland => Form::Huegel, R::Waldberge => Form::Ruecken, R::Moraenen => Form::Bogen, R::Heide => Form::Duenen, R::Niederung => Form::Senke, R::Platte => Form::Rumpf };
            gegenden.push(Gegend { name: namen.gegend(art), art, x: r.x, z: r.z, hin: r.hin, l: 9000.0 * r.weit, b: 7000.0 * r.weit, hoch: hoehen[raster.nr(r.x, r.z)] });
        }
        // ---- the waters' names: every river of the plan, every stream that is long, every lake that is more than a pond
        for n in 0..w.baender.len() {
            let b = &w.baender[n];
            let lang: f32 = b.punkte.windows(2).map(|q| weit(q[0], q[1])).sum();
            let (x, z) = b.punkte[b.punkte.len() / 2];
            let berg = raster.v[raster.nr(x, z)].berg > 0.3;
            w.baender[n].name = match b.art {
                Gewaesser::Strom => namen.fluss(),
                Gewaesser::Fluss if lang > 14_000.0 => namen.fluss(),
                Gewaesser::Fluss | Gewaesser::Bach if lang > 3500.0 => namen.bach(berg),
                Gewaesser::Kanal => namen.kanal(),
                _ => continue,
            };
        }
        for s in &mut w.seen {
            if s.flaeche > 25_000.0 || matches!(s.art, Seeart::Maar | Seeart::Bergsee | Seeart::Stausee) {
                s.name = namen.see(s.art, s.flaeche > 6.0e5);
            }
        }
        Landschaft { plan, gipfel, paesse, aussichten, gegenden, nx, nz, zellen, gestein, hoehen, fest }
    }
}

#[allow(clippy::too_many_arguments)]
fn zelle(s: &Stelle, h: f32, steil: f32, aue: f32, x: f32, z: f32, w: &Wasser, salz: u32) -> ([u8; 6], Gestein) {
    let gestein = if aue > 0.5 && s.berg < 0.6 { Gestein::Schwemmland } else { s.gestein };
    let mut gut: f32 = match gestein {
        Gestein::Loess => 0.95,
        Gestein::Schwemmland => 0.68,
        Gestein::Basalt => 0.62,
        Gestein::Ton => 0.56,
        Gestein::Geschiebe => 0.55,
        Gestein::Kalk => 0.42,
        Gestein::Schiefer => 0.38,
        Gestein::Granit => 0.32,
        Gestein::Sandstein => 0.30,
        Gestein::Sand => 0.22,
        Gestein::Torf => 0.12,
    };
    gut = misch(gut, 0.95, s.loess.min(1.0) * 0.9 * (1.0 - s.berg));
    gut = misch(gut, 0.20, s.sand.min(1.0) * 0.85 * (1.0 - aue));
    gut += 0.34 * fbm(x / 9500.0, z / 9500.0, salz ^ 0xA5, 3) + 0.12 * grad(x / 2700.0, z / 2700.0, salz ^ 0xA1) + 0.05 * grad(x / 800.0, z / 800.0, salz ^ 0xA2);
    gut *= (1.0 - 0.75 * smooth(0.06, 0.28, steil)) * (1.0 - 0.8 * smooth(320.0, 950.0, h)) * (1.0 - 0.8 * s.moor);
    // ---- water stands where it is level and low
    let flach = 1.0 - smooth(0.002, 0.016, steil);
    let see = w.see(x, z).map_or(f32::MAX, |s| s.0);
    let ufer = (1.0 - smooth(30.0, 260.0, see)).max(w.fluss(x, z).map_or(0.0, |f| 1.0 - smooth(10.0, 64.0, f[0])));
    let mut nass = 0.10 + 0.18 * flach + 0.55 * ufer * (0.4 + 0.6 * flach) + 0.50 * aue * flach + 0.12 * grad(x / 1500.0, z / 1500.0, salz ^ 0xA3);
    nass = misch(nass, 0.12, 0.8 * s.sand.min(1.0) * (1.0 - ufer));
    nass = nass.max(misch(nass, 0.62 + 0.16 * grad(x / 2100.0, z / 2100.0, salz ^ 0xA6), 0.9 * s.nieder * flach));
    nass = misch(nass, 0.05, 0.8 * s.karst.min(1.0));
    nass = nass.max(0.98 * s.moor);
    // ---- woods stand on what is no good for a plough
    let heide = (s.duene / 9.0).clamp(0.0, 1.0).max(0.55 * s.sand.min(1.0)) * (1.0 - s.moor) * (1.0 - aue);
    let mut wald = smooth(0.66, 0.24, gut) * 0.80 + smooth(0.10, 0.26, steil) * 0.85 + 0.25 * smooth(380.0, 800.0, h) + 0.25 * s.berg;
    wald *= (1.0 - 0.65 * aue) * (1.0 - 0.45 * s.moor);
    wald = wald.min(1.0) * (1.0 - smooth(1330.0, 1520.0, h + 90.0 * grad(x / 900.0, z / 900.0, salz ^ 0xA4))) * (1.0 - smooth(0.85, 1.4, steil));
    let b = |v: f32| (255.0 * v.clamp(0.0, 1.0) + 0.5) as u8;
    ([b(gut), b(nass), b(wald), b(s.moor), b(heide), b(s.berg)], gestein)
}

/// peaks and the saddles between them: the land flooded from above, nodes in falling height; where two floods meet is a saddle, the lower peak's height over it
/// how much it is a mountain of its own
fn gipfel(h: &[f32], nx: usize, nz: usize, raster: &Raster, namen: &mut Namen) -> (Vec<Gipfel>, Vec<Pass>) {
    let mut folge: Vec<u32> = (0..h.len() as u32).collect();
    folge.sort_unstable_by(|&a, &b| h[b as usize].total_cmp(&h[a as usize]).then(a.cmp(&b)));
    const NICHTS: u32 = u32::MAX;
    let mut wurzel = vec![NICHTS; h.len()];
    fn finden(w: &mut [u32], mut k: u32) -> u32 {
        while w[k as usize] != k {
            w[k as usize] = w[w[k as usize] as usize];
            k = w[k as usize];
        }
        k
    }
    let mut spitzen: Vec<(f32, u32)> = Vec::new();
    let mut sattel: Vec<(f32, u32)> = Vec::new();
    for &k in &folge {
        let (i, j) = (k as i32 % nx as i32, k as i32 / nx as i32);
        wurzel[k as usize] = k;
        let mut hier = NICHTS;
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (a, b) = (i + dx, j + dz);
            if a < 0 || b < 0 || a >= nx as i32 || b >= nz as i32 {
                continue;
            }
            let m = (b * nx as i32 + a) as u32;
            if wurzel[m as usize] == NICHTS {
                continue;
            }
            let r = finden(&mut wurzel, m);
            if hier == NICHTS {
                hier = r;
                wurzel[k as usize] = r;
            } else if r != hier {
                // (the root of a flood is its highest node)
                let (hoch, tief) = if h[r as usize] > h[hier as usize] { (r, hier) } else { (hier, r) };
                let schart = h[tief as usize] - h[k as usize];
                if schart > 14.0 {
                    spitzen.push((schart, tief));
                    if schart > 38.0 {
                        sattel.push((schart, k));
                    }
                }
                wurzel[tief as usize] = hoch;
                hier = hoch;
            }
        }
    }
    if let Some(&k) = folge.first() {
        spitzen.push((h[k as usize], k));
    }
    let ort = |k: u32| (k as usize % nx, k as usize / nx);
    let lage = |k: u32| { let (i, j) = ort(k); (i as f32 * RASTER_M + X0 - RAND, j as f32 * RASTER_M + Z0 - RAND) };
    let drin = |p: P| p.0 > X0 + 300.0 && p.0 < X1 - 300.0 && p.1 > Z0 + 300.0 && p.1 < Z1 - 300.0 && vom_platz(p.0, p.1) > 4000.0;
    spitzen.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut gipfel: Vec<Gipfel> = Vec::new();
    for (schart, k) in spitzen {
        if gipfel.len() >= 220 {
            break;
        }
        let p = lage(k);
        if drin(p) && gipfel.iter().all(|g| weit((g.x, g.z), p) > 900.0) {
            let y = h[k as usize];
            gipfel.push(Gipfel { x: p.0, z: p.1, y, schart, name: namen.berg(y) });
        }
    }
    sattel.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut paesse: Vec<Pass> = Vec::new();
    for (_, k) in sattel {
        if paesse.len() >= 90 {
            break;
        }
        let p = lage(k);
        if !drin(p) || raster.v[raster.nr(p.0, p.1)].berg < 0.25 || paesse.iter().any(|q| weit((q.x, q.z), p) < 1800.0) {
            continue;
        }
        // (over it: the way on which it falls most on both sides)
        let (i, j) = ort(k);
        let mut best = (f32::MAX, (1.0, 0.0));
        for q in 0..12 {
            let (s, c) = sin_cos(q as f32 * core::f32::consts::PI / 12.0);
            let an = |d: f32| { let a = (i as f32 + c * d + 0.5).clamp(0.0, nx as f32 - 1.0) as usize; let b = (j as f32 + s * d + 0.5).clamp(0.0, nz as f32 - 1.0) as usize; h[b * nx + a] };
            let v = an(3.0) + an(-3.0) + 0.6 * (an(6.0) + an(-6.0));
            if v < best.0 {
                best = (v, (c, s));
            }
        }
        paesse.push(Pass { x: p.0, z: p.1, y: h[k as usize], hin: best.1, name: namen.pass(h[k as usize]) });
    }
    (gipfel, paesse)
}

fn aussichten(h: &[f32], nx: usize, nz: usize, gipfel: &[Gipfel]) -> Vec<Aussicht> {
    let mut wahl: Vec<Aussicht> = Vec::new();
    let an = |i: i32, j: i32| h[j.clamp(0, nz as i32 - 1) as usize * nx + i.clamp(0, nx as i32 - 1) as usize];
    for j in (36..nz as i32 - 36).step_by(2) {
        for i in (36..nx as i32 - 36).step_by(2) {
            let y = an(i, j);
            let mut best = (0.0f32, 0usize);
            for (q, (dx, dz)) in [(5, 0), (4, 4), (0, 5), (-4, 4), (-5, 0), (-4, -4), (0, -5), (4, -4)].into_iter().enumerate() {
                let t = y - an(i + dx, j + dz);
                if t > best.0 {
                    best = (t, q);
                }
            }
            if best.0 < 75.0 {
                continue;
            }
            let (dx, dz) = [(1.0, 0.0), (0.707, 0.707), (0.0, 1.0), (-0.707, 0.707), (-1.0, 0.0), (-0.707, -0.707), (0.0, -1.0), (0.707, -0.707)][best.1];
            // (nothing higher stands before it within 2.5 km)
            let frei = [10.0f32, 16.0, 25.0].iter().all(|d| an(i + (dx * d) as i32, j + (dz * d) as i32) < y - 30.0);
            let p = (i as f32 * RASTER_M + X0 - RAND, j as f32 * RASTER_M + Z0 - RAND);
            if frei && vom_platz(p.0, p.1) > 4500.0 {
                let hinten = (y - an(i - (dx * 3.0) as i32, j - (dz * 3.0) as i32)).abs();
                wahl.push(Aussicht { x: p.0, z: p.1, y, hin: (dx, dz), tief: best.0 - 0.8 * hinten });
            }
        }
    }
    for g in gipfel.iter().filter(|g| g.schart > 60.0) {
        let a = if g.x < 0.5 * OST { 1.0 } else { -1.0 };
        wahl.push(Aussicht { x: g.x, z: g.z, y: g.y, hin: (a, 0.0), tief: 130.0 + 0.4 * g.schart });
    }
    wahl.sort_by(|a, b| b.tief.total_cmp(&a.tief).then(a.x.total_cmp(&b.x)).then(a.z.total_cmp(&b.z)));
    let mut out: Vec<Aussicht> = Vec::new();
    for a in wahl {
        if out.len() >= 90 {
            break;
        }
        if out.iter().all(|b| weit((a.x, a.z), (b.x, b.z)) > 2600.0) {
            out.push(a);
        }
    }
    out
}
