// t_malen -- places as pictures without a graphics card: game2 --malen DIR --landstrich SEED [--rundgang with its switches | --blicke NAME:x,z,h,x,z,h;..]
// [--res 960x540]
//
// The buildings' own meshes and pictures (bild_land/haeuser) over the painted ground (bild_land/karte), one sun with its shadows, a plain sky: no air, no
// grass, trees as balls.  It says whether a wall is where it should be and how it is painted while the card has other work; what the game looks like only
// the game says.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use physics::Vec3;
use rt::sync::SpinLock;

use crate::bild_land::haeuser::{baeume, dinge, modelle, stoffe, zellen};
use crate::bild_land::karte::{farben::Toene, malen as karte, probe};
use crate::bild_land::{Stoffbild, Welt, STOFFE};
use crate::out;

type F3 = [f32; 3];
const SONNE: F3 = [0.4995, 0.5495, 0.6694];
/// materials of their own: the ground; a tree's crown (its colour in the pictures' places of its first two corners)
const BODEN: u16 = u16::MAX;
const KRONE: u16 = u16::MAX - 1;
/// a shadow map's side
const SN: usize = 3072;

fn sqrt(v: f32) -> f32 {
    landstrich::math::sqrt(v)
}
fn dot(a: F3, b: F3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn kreuz(a: F3, b: F3) -> F3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn einheit(a: F3) -> F3 {
    let l = sqrt(dot(a, a)).max(1e-9);
    a.map(|v| v / l)
}
fn lin(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { landstrich::math::powf((v + 0.055) / 1.055, 2.4) }
}
fn ganz(v: f32) -> i32 {
    let i = v as i32;
    if i as f32 > v { i - 1 } else { i }
}

/// the whole number below
fn unter(v: f64) -> f64 {
    let i = v as i64 as f64;
    if i > v { i - 1.0 } else { i }
}

/// a texture with its smaller ones, linear
struct Bild {
    stufen: Vec<(usize, Vec<[f32; 4]>)>,
}

impl Bild {
    fn neu(n: usize, rgba: &[u8], srgb: bool) -> Bild {
        let tafel: Vec<f32> = (0..=255u8).map(|b| { let v = b as f32 / 255.0; if srgb { lin(v) } else { v } }).collect();
        let mut v = vec![(n, rgba.chunks_exact(4).map(|p| [tafel[p[0] as usize], tafel[p[1] as usize], tafel[p[2] as usize], p[3] as f32 / 255.0]).collect::<Vec<_>>())];
        while v[v.len() - 1].0 > 1 {
            let (n, a) = &v[v.len() - 1];
            let h = n / 2;
            let b = (0..h * h).map(|i| { let (x, y) = (2 * (i % h), 2 * (i / h)); core::array::from_fn(|k| 0.25 * (a[y * n + x][k] + a[y * n + x + 1][k] + a[(y + 1) * n + x][k] + a[(y + 1) * n + x + 1][k])) }).collect();
            v.push((h, b));
        }
        Bild { stufen: v }
    }

    fn an(&self, uv: [f32; 2], stufe: f32) -> [f32; 4] {
        let (n, p) = &self.stufen[(stufe.max(0.0) as usize).min(self.stufen.len() - 1)];
        let (x, y) = (uv[0] * *n as f32 - 0.5, uv[1] * *n as f32 - 0.5);
        let (i, k) = (ganz(x), ganz(y));
        let (a, b) = (x - i as f32, y - k as f32);
        let q = |i: i32, k: i32| p[k.rem_euclid(*n as i32) as usize * n + i.rem_euclid(*n as i32) as usize];
        let (c, d, e, f) = (q(i, k), q(i + 1, k), q(i, k + 1), q(i + 1, k + 1));
        core::array::from_fn(|j| (c[j] * (1.0 - a) + d[j] * a) * (1.0 - b) + (e[j] * (1.0 - a) + f[j] * a) * b)
    }
}

struct Stoff {
    bild: Option<usize>,
    farbe: F3,
    maske: bool,
    misch: bool,
    /// a window or a picture of storeys: glass where it is open (dark, no room)
    glas: bool,
    /// colour, normals, how often, how strong, where it fades
    fein: Option<(Bild, Bild, f32, f32, [f32; 2])>,
}

type Kachel = alloc::sync::Arc<karte::Bild>;

struct Alles {
    w: Welt,
    toene: Toene,
    bilder: Vec<Bild>,
    /// (module, number)
    stoffe: BTreeMap<(u8, u8), Stoff>,
    kacheln: SpinLock<BTreeMap<(u8, i64, i64), Kachel>>,
}

/// a triangle in the scene: its corners about the eye, normals, pictures' places, its material
#[derive(Clone, Copy)]
struct Dreieck {
    p: [F3; 3],
    n: [F3; 3],
    uv: [[f32; 2]; 3],
    stoff: u16,
}

fn laden(l: &'static landstrich::Landstrich) -> Alles {
    let v = SpinLock::new(Vec::new());
    let _ = plat::parallel_for(4, &|n, _| {
        let m = [0usize, 3, 5, 6][n];
        let t = STOFFE[m]();
        v.lock().push((m as u8, t));
    });
    let mut v = core::mem::take(&mut *v.lock());
    v.sort_by_key(|v| v.0);
    let (mut bilder, mut stoffe) = (Vec::new(), BTreeMap::new());
    for (m, liste) in v {
        let mut da: Vec<Option<usize>> = Vec::new();
        for (i, t) in liste.into_iter().enumerate() {
            let t: Stoffbild = t;
            let b = match t.gleich {
                Some(k) => da[k],
                None if t.n > 0 => {
                    bilder.push(Bild::neu(t.n, &t.rgba, true));
                    Some(bilder.len() - 1)
                }
                None => None,
            };
            da.push(b);
            let fein = t.fein.map(|f| (Bild::neu(f.n, &f.farbe, false), Bild::neu(f.n, &f.normal, false), f.mal, f.stark, f.bis));
            stoffe.insert((m, i as u8), Stoff { bild: b, farbe: t.farbe, maske: t.maske, misch: t.misch, glas: t.raeume.is_some(), fein });
        }
    }
    Alles { w: Welt::neu(l), toene: probe::toene(), bilder, stoffe, kacheln: SpinLock::new(BTreeMap::new()) }
}

pub fn lauf(dir: &str) -> i32 {
    let dir = dir.trim_end_matches(['/', '\\']);
    let seed = crate::arg("--landstrich").and_then(|s| s.parse().ok()).unwrap_or(crate::app::SAMEN);
    let l = crate::app::landstrich(seed).0;
    let t0 = plat::time_us();
    let a = laden(l);
    out(&format!("  bereit nach {:.1} s\n", (plat::time_us() - t0) as f64 / 1e6));
    let mut alle: Vec<(String, Vec3, Vec3, f64)> = Vec::new();
    if let Some(b) = crate::arg("--blicke") {
        let hoch = |x: f64, z: f64, y: f64| Vec3::new(x, l.hoehe(x as f32, z as f32) as f64 + y, z);
        for b in b.split(';') {
            let Some((name, z)) = b.split_once(':') else { continue };
            let z: Vec<f64> = z.split(',').filter_map(|z| z.parse().ok()).collect();
            if let [x, z, h, u, v, w] = z[..] {
                alle.push((String::from(name), hoch(x, z, h), hoch(u, v, w), 60.0));
            }
        }
    }
    if crate::flag("--rundgang") {
        alle.extend(crate::t_rundgang::ansichten(l));
    }
    let (b, h) = crate::arg("--res").and_then(|r| r.split_once('x').and_then(|(a, b)| Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?)))).unwrap_or((960, 540));
    let mut fehler = 0;
    for (name, von, nach, fov) in alle {
        let t = plat::time_us();
        let px = bild(&a, von, nach, fov, b, h);
        fehler += i32::from(!crate::bilder::speichern(dir, &name, &px, b as u32, h as u32));
        out(&format!("  {name}: {:.1} s\n", (plat::time_us() - t) as f64 / 1e6));
    }
    fehler
}

/// a camera or the sun: from the scene to picture places and a depth (the larger the nearer); `parallel`: the sun
struct Sicht {
    r: [F3; 3],
    f: f32,
    b: usize,
    h: usize,
    parallel: bool,
}

const FERN: f32 = 20_000.0;

impl Sicht {
    fn an(&self, p: F3) -> F3 {
        let q = [dot(p, self.r[0]), dot(p, self.r[1]), dot(p, self.r[2])];
        if self.parallel {
            return [0.5 * self.b as f32 + q[0] * self.f, 0.5 * self.h as f32 - q[1] * self.f, FERN - q[2]];
        }
        [0.5 * self.b as f32 + q[0] * self.f / q[2], 0.5 * self.h as f32 - q[1] * self.f / q[2], 1.0 / q[2]]
    }

    fn zurueck(&self, x: f32, y: f32, z: f32) -> F3 {
        let c = if self.parallel { FERN - z } else { 1.0 / z };
        let m = if self.parallel { 1.0 } else { c };
        let (a, b) = ((x - 0.5 * self.b as f32) / self.f * m, (0.5 * self.h as f32 - y) / self.f * m);
        core::array::from_fn(|k| self.r[0][k] * a + self.r[1][k] * b + self.r[2][k] * c)
    }

    /// a triangle's corners in the picture, cut 0.15 m before the eye -> how many
    fn ecken(&self, p: &[F3; 3], w: &mut [F3; 4]) -> usize {
        if self.parallel {
            for i in 0..3 {
                w[i] = self.an(p[i]);
            }
            return 3;
        }
        let d = p.map(|p| dot(p, self.r[2]) - 0.15);
        let mut n = 0;
        for i in 0..3 {
            let j = (i + 1) % 3;
            if d[i] >= 0.0 {
                w[n] = self.an(p[i]);
                n += 1;
            }
            if (d[i] >= 0.0) != (d[j] >= 0.0) && n < 4 {
                let t = d[i] / (d[i] - d[j]);
                w[n] = self.an(core::array::from_fn(|k| p[i][k] + (p[j][k] - p[i][k]) * t));
                n += 1;
            }
        }
        n
    }
}

/// for each place the nearest triangle (its number + 1), its depth
struct Tiefe {
    z: Vec<f32>,
    wer: Vec<u32>,
}

/// all triangles into a picture: `mag` 0 leaves one out, 2 asks `loch` whether there is a hole at a place
fn rastern(s: &Sicht, v: &[Dreieck], mag: &(dyn Fn(&Dreieck) -> u8 + Sync), loch: &(dyn Fn(&Dreieck, F3) -> bool + Sync)) -> Tiefe {
    const REIHEN: usize = 24;
    const TEILE: usize = 32;
    let bloecke = s.h.div_ceil(REIHEN);
    // ---- which triangle touches which strip
    let je = v.len().div_ceil(TEILE).max(1);
    let listen: SpinLock<Vec<(usize, Vec<Vec<u32>>)>> = SpinLock::new(Vec::new());
    let _ = plat::parallel_for(TEILE, &|t, _| {
        let mut l: Vec<Vec<u32>> = vec![Vec::new(); bloecke];
        for i in (t * je).min(v.len())..((t + 1) * je).min(v.len()) {
            let mut w = [[0.0; 3]; 4];
            if mag(&v[i]) == 0 {
                continue;
            }
            let n = s.ecken(&v[i].p, &mut w);
            if n < 3 {
                continue;
            }
            let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            for q in &w[..n] {
                (x0, y0, x1, y1) = (x0.min(q[0]), y0.min(q[1]), x1.max(q[0]), y1.max(q[1]));
            }
            if x1 < 0.0 || y1 < 0.0 || x0 > s.b as f32 || y0 > s.h as f32 {
                continue;
            }
            let bis = (y1.min(s.h as f32 - 1.0) as usize / REIHEN).min(bloecke - 1);
            for b in &mut l[y0.max(0.0) as usize / REIHEN..=bis] {
                b.push(i as u32);
            }
        }
        listen.lock().push((t, l));
    });
    let mut listen = core::mem::take(&mut *listen.lock());
    listen.sort_by_key(|l| l.0);
    let fertig = SpinLock::new(Vec::new());
    let _ = plat::parallel_for(bloecke, &|b, _| {
        let (ya, ye) = (b * REIHEN, ((b + 1) * REIHEN).min(s.h));
        let mut z = vec![0.0f32; s.b * (ye - ya)];
        let mut wer = vec![0u32; s.b * (ye - ya)];
        for i in listen.iter().flat_map(|l| &l.1[b]) {
            let d = &v[*i as usize];
            let maske = mag(d) == 2;
            let mut w = [[0.0; 3]; 4];
            let n = s.ecken(&d.p, &mut w);
            for k in 1..n.max(1) - 1 {
                let (a, b1, c) = (w[0], w[k], w[k + 1]);
                let g = (b1[0] - a[0]) * (c[1] - a[1]) - (b1[1] - a[1]) * (c[0] - a[0]);
                if g.abs() < 1e-7 {
                    continue;
                }
                let grenze = |lo: f32, hi: f32, von: usize, bis: usize| -> (usize, usize) { let a = ganz(lo.max(-1e6)).max(von as i32); let e = (ganz(hi.min(1e6)) + 1).min(bis as i32); (a as usize, e.max(a) as usize) };
                let (y0, y1) = grenze(a[1].min(b1[1]).min(c[1]), a[1].max(b1[1]).max(c[1]), ya, ye);
                let (x0, x1) = grenze(a[0].min(b1[0]).min(c[0]), a[0].max(b1[0]).max(c[0]), 0, s.b);
                for y in y0..y1 {
                    let py = y as f32 + 0.5;
                    for x in x0..x1 {
                        let px = x as f32 + 0.5;
                        let u = ((px - a[0]) * (c[1] - a[1]) - (py - a[1]) * (c[0] - a[0])) / g;
                        let t = ((b1[0] - a[0]) * (py - a[1]) - (b1[1] - a[1]) * (px - a[0])) / g;
                        if u < 0.0 || t < 0.0 || u + t > 1.0 {
                            continue;
                        }
                        let tiefe = a[2] + (b1[2] - a[2]) * u + (c[2] - a[2]) * t;
                        let o = (y - ya) * s.b + x;
                        if tiefe > z[o] && !(maske && loch(d, s.zurueck(px, py, tiefe))) {
                            (z[o], wer[o]) = (tiefe, i + 1);
                        }
                    }
                }
            }
        }
        fertig.lock().push((b, z, wer));
    });
    let mut f = core::mem::take(&mut *fertig.lock());
    f.sort_by_key(|f| f.0);
    let mut t = Tiefe { z: Vec::with_capacity(s.b * s.h), wer: Vec::with_capacity(s.b * s.h) };
    for (_, z, w) in f {
        t.z.extend(z);
        t.wer.extend(w);
    }
    t
}

/// a place in a triangle as shares of its corners
fn anteile(d: &Dreieck, p: F3) -> F3 {
    let m = |a: F3, b: F3| -> F3 { core::array::from_fn(|k| a[k] - b[k]) };
    let (e, f, q) = (m(d.p[1], d.p[0]), m(d.p[2], d.p[0]), m(p, d.p[0]));
    let (ee, ef, ff, qe, qf) = (dot(e, e), dot(e, f), dot(f, f), dot(q, e), dot(q, f));
    let g = (ee * ff - ef * ef).max(1e-12);
    let (u, v) = ((ff * qe - ef * qf) / g, (ee * qf - ef * qe) / g);
    [1.0 - u - v, u, v]
}

fn uv_an(d: &Dreieck, p: F3) -> [f32; 2] {
    let q = anteile(d, p);
    [0, 1].map(|k| q[0] * d.uv[0][k] + q[1] * d.uv[1][k] + q[2] * d.uv[2][k])
}

fn boden(l: &landstrich::Landstrich, o: [f64; 3], v: &mut Vec<Dreieck>) {
    let hoehe = |x: f64, z: f64| l.wasser.spiegel(x as f32, z as f32).map_or(f32::MIN, |s| s).max(l.hoehe(x as f32, z as f32)) as f64;
    let mut innen = 0.0f64;
    for (je, weit) in [(1.0f64, 48.0f64), (4.0, 240.0), (20.0, 1500.0)] {
        let n = (weit / je) as i64;
        let (ox, oz) = (unter(o[0] / je) * je, unter(o[2] / je) * je);
        let gitter: SpinLock<Vec<(usize, Vec<F3>)>> = SpinLock::new(Vec::new());
        let _ = plat::parallel_for((2 * n + 1) as usize, &|k, _| {
            let z = oz + (k as i64 - n) as f64 * je;
            let r = (-n..=n).map(|i| { let x = ox + i as f64 * je; [(x - o[0]) as f32, (hoehe(x, z) - o[1]) as f32, (z - o[2]) as f32] }).collect();
            gitter.lock().push((k, r));
        });
        let mut g = core::mem::take(&mut *gitter.lock());
        g.sort_by_key(|g| g.0);
        for k in 0..2 * n as usize {
            for i in 0..2 * n as usize {
                let (p, q, r, s) = (g[k].1[i], g[k].1[i + 1], g[k + 1].1[i + 1], g[k + 1].1[i]);
                let drin = |p: F3| p[0].abs().max(p[2].abs()) < innen as f32;
                if drin(p) && drin(r) && drin(q) && drin(s) {
                    continue;
                }
                for t in [[p, q, r], [p, r, s]] {
                    v.push(Dreieck { p: t, n: [[0.0, 1.0, 0.0]; 3], uv: [[0.0; 2]; 3], stoff: BODEN });
                }
            }
        }
        innen = weit - 1.5 * je;
    }
}

/// a tree as a ball on its trunk
fn krone(v: &mut Vec<Dreieck>, art: landstrich::typen::Baumart, o: F3, hoch: f32) {
    let g = baeume::gestalt(art);
    let (r, ab) = (0.9 * g.breit * hoch, if art.nadel() { 0.08 } else { 0.24 });
    let f = g.fern.map(|c| lin(c as f32));
    const N: usize = 10;
    const K: usize = 5;
    let e = |i: usize, k: usize| -> (F3, F3) {
        let (a, b) = (i as f32 * core::f32::consts::TAU / N as f32, k as f32 / K as f32);
        // (a cone for what has needles)
        let br = if art.nadel() { 1.0 - b } else { landstrich::math::sin(core::f32::consts::PI * (0.06 + 0.94 * b)) };
        let (c, s) = (landstrich::math::cos(a), landstrich::math::sin(a));
        ([o[0] + r * br * c, o[1] + hoch * (ab + (1.0 - ab) * b), o[2] + r * br * s], einheit([c, 2.0 * (b - 0.4), s]))
    };
    for i in 0..N {
        for k in 0..K {
            for t in [[e(i, k), e(i + 1, k), e(i + 1, k + 1)], [e(i, k), e(i + 1, k + 1), e(i, k + 1)]] {
                v.push(Dreieck { p: t.map(|t| t.0), n: t.map(|t| t.1), uv: [[f[0], f[1]], [f[2], 0.0], [0.0; 2]], stoff: KRONE });
            }
        }
    }
    for i in 0..4 {
        let w = |i: usize| { let a = i as f32 * core::f32::consts::FRAC_PI_2; [0.02 * hoch * landstrich::math::cos(a), 0.0, 0.02 * hoch * landstrich::math::sin(a)] };
        let (a, b) = (w(i), w(i + 1));
        let p = |q: F3, y: f32| [o[0] + q[0], o[1] + y, o[2] + q[2]];
        for t in [[p(a, 0.0), p(b, 0.0), p(b, 0.4 * hoch)], [p(a, 0.0), p(b, 0.4 * hoch), p(a, 0.4 * hoch)]] {
            v.push(Dreieck { p: t, n: [einheit([a[0] + b[0], 0.0, a[2] + b[2]]); 3], uv: [[0.09, 0.07], [0.05, 0.0], [0.0; 2]], stoff: KRONE });
        }
    }
}

fn bild(a: &Alles, von: Vec3, nach: Vec3, fov: f64, b: usize, h: usize) -> Vec<u8> {
    let o = [von.x, von.y, von.z];
    let nr: BTreeMap<(u8, u8), u16> = a.stoffe.keys().enumerate().map(|(i, k)| (*k, i as u16)).collect();
    let st: Vec<&Stoff> = a.stoffe.values().collect();
    let mut v: Vec<Dreieck> = Vec::new();
    boden(a.w.l, o, &mut v);
    // ---- which squares are near, which kilometres
    let seite = 1000.0 / zellen::TEILE as f64;
    let e0 = a.w.ecke(0, 0);
    let ab = |v: f64, g: f64| unter(v / g) as i32;
    let weg = |x: f64, z: f64, g: f64| { let d = |p: f64, q: f64| (q - p).max(p - q - g).max(0.0); let (dx, dz) = (d(o[0], x), d(o[2], z)); physics::math::sqrt(dx * dx + dz * dz) };
    let felder = |g: f64, r: f64, nx: i32, nz: i32| -> Vec<(i32, i32)> {
        let mut f = Vec::new();
        for k in ab(o[2] - r - e0[1], g).max(0)..=ab(o[2] + r - e0[1], g).min(nz - 1) {
            for i in ab(o[0] - r - e0[0], g).max(0)..=ab(o[0] + r - e0[0], g).min(nx - 1) {
                if weg(e0[0] + i as f64 * g, e0[1] + k as f64 * g, g) < r {
                    f.push((i, k));
                }
            }
        }
        f
    };
    let nah = felder(seite, 170.0, a.w.nx * zellen::TEILE, a.w.nz * zellen::TEILE);
    let km = felder(1000.0, 1300.0, a.w.nx, a.w.nz);
    type Zelle = ([f64; 2], Vec<zellen::Teil>, Vec<modelle::Stelle>);
    let zz: SpinLock<Vec<Zelle>> = SpinLock::new(Vec::new());
    let _ = plat::parallel_for(nah.len() + km.len(), &|n, _| {
        if n < nah.len() {
            let c = zellen::nah_malen(&a.w, nah[n]);
            zz.lock().push(c);
            return;
        }
        let (i, k) = km[n - nah.len()];
        for (z, um, teile, stellen) in zellen::mitte_malen(&a.w, i, k) {
            // (where the near one stands the middle one is not, but its trees and cars are)
            let teile = if nah.contains(&z) { Vec::new() } else { teile };
            zz.lock().push((um, teile, stellen));
        }
    });
    let mut dingnetze: BTreeMap<(u8, u8), Vec<zellen::Teil>> = BTreeMap::new();
    for (um, teile, stellen) in &*zz.lock() {
        let d = [(um[0] - o[0]) as f32, -o[1] as f32, (um[1] - o[2]) as f32];
        for (s, m) in teile {
            let Some(&eins) = nr.get(&(s.0, s.1)) else { continue };
            // (in a bundle of materials a normal's length says which one: stoffe::buendeln)
            let teil = |n: F3| if *s != stoffe::BAU { eins } else {
                let (mut l, mut k) = (dot(n, n), 0usize);
                while l > 4.0 && k + 1 < stoffe::FAMILIE.len() { l /= 16.0; k += 1; }
                let f = stoffe::FAMILIE[k];
                nr.get(&(f.0, f.1)).copied().unwrap_or(eins)
            };
            v.extend(m.3.chunks_exact(3).map(|t| { let i = [t[0] as usize, t[1] as usize, t[2] as usize]; let stoff = teil(m.1[i[0]]); Dreieck { p: i.map(|i| core::array::from_fn(|k| m.0[i][k] + d[k])), n: i.map(|i| einheit(m.1[i])), uv: i.map(|i| m.2[i]), stoff } }));
        }
        for s in stellen {
            let p: F3 = core::array::from_fn(|k| s.ort[k] + d[k]);
            if s.ist_baum() {
                let art = baeume::ARTEN[(s.was.0 - modelle::BAUM) as usize];
                krone(&mut v, art, p, s.gross * baeume::gestalt(art).hoch);
            } else if dot(p, p) < 420.0 * 420.0 {
                // (this tool has no baked models: a car is the plain one of its size)
                let auto = |n: usize| if game2_core::autos::Wagenart::ALLE[n].mass().gross { (landstrich::typen::Dingart::Lieferwagen, 0) } else { (landstrich::typen::Dingart::Auto, 1) };
                let (art, wurf) = if s.was.0 >= modelle::AUTO { auto((s.was.0 - modelle::AUTO) as usize) } else { (modelle::DINGE[s.was.0 as usize], s.was.1 as usize) };
                let m = dingnetze.entry(s.was).or_insert_with(|| dinge::modell(art, wurf).nah);
                let dreh = |q: F3| [q[0] * s.hin.1 + q[2] * s.hin.0, q[1], q[2] * s.hin.1 - q[0] * s.hin.0];
                for (stoff, n) in m.iter() {
                    let Some(&stoff) = nr.get(&(stoff.0, stoff.1)) else { continue };
                    v.extend(n.3.chunks_exact(3).map(|t| { let i = [t[0] as usize, t[1] as usize, t[2] as usize]; Dreieck { p: i.map(|i| { let q = dreh(n.0[i]); core::array::from_fn(|k| q[k] * s.gross + p[k]) }), n: i.map(|i| dreh(n.1[i])), uv: i.map(|i| n.2[i]), stoff } }));
                }
            }
        }
    }
    // ---- the eye, the sun: its map reaches over what is before the eye
    let vorn = einheit([(nach.x - von.x) as f32, (nach.y - von.y) as f32, (nach.z - von.z) as f32]);
    let rechts = einheit(if vorn[1].abs() > 0.99 { [1.0, 0.0, 0.0] } else { kreuz(vorn, [0.0, 1.0, 0.0]) });
    let halb = (fov * core::f64::consts::PI / 360.0) as f32;
    let auge = Sicht { r: [rechts, kreuz(rechts, vorn), vorn], f: 0.5 * h as f32 * landstrich::math::cos(halb) / landstrich::math::sin(halb), b, h, parallel: false };
    let d = [(nach.x - von.x) as f32, (nach.y - von.y) as f32, (nach.z - von.z) as f32];
    let weit = (1.3 * sqrt(dot(d, d))).clamp(70.0, 330.0);
    let mitte: F3 = vorn.map(|v| v * 0.62 * weit);
    let sr = einheit(kreuz(SONNE, [0.0, 1.0, 0.0]));
    let sonne = Sicht { r: [sr, kreuz(sr, SONNE), SONNE.map(|v| -v)], f: SN as f32 / (2.0 * weit), b: SN, h: SN, parallel: true };
    let mag = |d: &Dreieck| if d.stoff >= KRONE { 1 } else if st[d.stoff as usize].misch { 0 } else if st[d.stoff as usize].maske { 2 } else { 1 };
    let loch = |d: &Dreieck, p: F3| st[d.stoff as usize].bild.is_some_and(|t| a.bilder[t].an(uv_an(d, p), 0.0)[3] < 0.5);
    let schatten = {
        let v: Vec<Dreieck> = v.iter().map(|d| Dreieck { p: d.p.map(|p| core::array::from_fn(|k| p[k] - mitte[k])), ..*d }).collect();
        rastern(&sonne, &v, &mag, &loch)
    };
    let gesehen = rastern(&auge, &v, &mag, &loch);
    let spuren = rastern(&auge, &v, &|d| u8::from(d.stoff < KRONE && st[d.stoff as usize].misch), &loch);
    // ---- the ground's tiles that are seen
    const JE: [f64; 4] = [0.0625, 0.25, 1.0, 4.0];
    let kachel = |p: F3| {
        let w = sqrt(dot(p, p));
        let s = if w < 26.0 { 0 } else if w < 80.0 { 1 } else if w < 300.0 { 2 } else { 3u8 };
        let g = JE[s as usize] * 128.0;
        let (x, z) = ((p[0] as f64 + o[0]) / g, (p[2] as f64 + o[2]) / g);
        let (i, k) = (unter(x), unter(z));
        ((s, i as i64, k as i64), (((x - i) * 128.0) as usize).min(127), (((z - k) * 128.0) as usize).min(127))
    };
    let ort = |i: usize, z: f32| auge.zurueck((i % b) as f32 + 0.5, (i / b) as f32 + 0.5, z);
    let mut fehlt: Vec<(u8, i64, i64)> = (0..b * h).filter(|&i| gesehen.wer[i] > 0 && v[gesehen.wer[i] as usize - 1].stoff == BODEN).map(|i| kachel(ort(i, gesehen.z[i])).0).collect();
    fehlt.sort_unstable();
    fehlt.dedup();
    {
        let da = a.kacheln.lock();
        fehlt.retain(|k| !da.contains_key(k));
    }
    let _ = plat::parallel_for(fehlt.len(), &|n, _| {
        let (s, i, k) = fehlt[n];
        let t = karte::malen(&a.w, &a.toene, JE[s as usize], [i, k]);
        a.kacheln.lock().insert((s, i, k), alloc::sync::Arc::new(t));
    });
    // ---- light
    let im_licht = |p: F3, n: F3| -> f32 {
        let q = sonne.an(core::array::from_fn(|k| p[k] - mitte[k] + 0.06 * n[k]));
        [(-0.7f32, -0.7f32), (0.7, -0.7), (0.7, 0.7), (-0.7, 0.7)].into_iter().map(|(dx, dy)| {
            let (x, y) = (q[0] + dx, q[1] + dy);
            if x < 0.0 || y < 0.0 || x >= SN as f32 || y >= SN as f32 || schatten.z[y as usize * SN + x as usize] < q[2] + 0.12 { 0.25 } else { 0.0 }
        }).sum()
    };
    let licht = |c: F3, n: F3, p: F3| -> F3 {
        let s = dot(n, SONNE).max(0.0);
        let s = if s > 0.0 { s * im_licht(p, n) } else { 0.0 };
        let himmel = 0.55 + 0.45 * n[1];
        // (some of the sun's light comes back from the ground)
        let boden = 0.16 * (0.5 - 0.5 * n[1]) + 0.05;
        core::array::from_fn(|k| c[k] * (2.3 * s * [1.02f32, 0.96, 0.84][k] + 1.15 * himmel * [0.30f32, 0.36, 0.46][k] + boden))
    };
    let faerben = |d: &Dreieck, p: F3, weit: f32| -> ([f32; 4], F3) {
        let q = anteile(d, p);
        let n = einheit(core::array::from_fn(|k| q[0] * d.n[0][k] + q[1] * d.n[1][k] + q[2] * d.n[2][k]));
        if d.stoff == KRONE {
            return ([d.uv[0][0], d.uv[0][1], d.uv[1][0], 1.0], n);
        }
        let s = st[d.stoff as usize];
        let uv = uv_an(d, p);
        // (how many texels a pixel covers: from the triangle's own scale)
        let (e, f): (F3, F3) = (core::array::from_fn(|k| d.p[1][k] - d.p[0][k]), core::array::from_fn(|k| d.p[2][k] - d.p[0][k]));
        let welt = kreuz(e, f);
        let (du, dv) = ([d.uv[1][0] - d.uv[0][0], d.uv[1][1] - d.uv[0][1]], [d.uv[2][0] - d.uv[0][0], d.uv[2][1] - d.uv[0][1]]);
        let dichte = sqrt((du[0] * dv[1] - du[1] * dv[0]).abs() / sqrt(dot(welt, welt)).max(1e-9));
        let fuss = weit / auge.f / sqrt((dot(n, p).abs() / weit.max(0.01)).max(0.08));
        let stufe = |n: usize, mal: f32| { let mut t = dichte * n as f32 * mal * fuss; let mut l = 0.0; while t > 1.0 { t *= 0.5; l += 1.0; } if l > 0.0 { l - 1.0 + t } else { 0.0 } };
        let mut c = s.bild.map_or([1.0; 4], |t| a.bilder[t].an(uv, stufe(a.bilder[t].stufen[0].0, 1.0)));
        for k in 0..3 {
            c[k] *= s.farbe[k];
        }
        if s.glas {
            for k in 0..3 {
                c[k] += (1.0 - c[3]).max(0.0) * [0.035f32, 0.045, 0.06][k];
            }
            c[3] = 1.0;
        }
        let mut nn = n;
        if let Some((farbe, normal, mal, stark, bis)) = &s.fein {
            let da = stark * (1.0 - ((weit - bis[0]) / (bis[1] - bis[0])).clamp(0.0, 1.0));
            if da > 0.0 {
                let u = [uv[0] * mal, uv[1] * mal];
                let l = stufe(farbe.stufen[0].0, *mal);
                let (f, m) = (farbe.an(u, l), normal.an(u, l));
                for k in 0..3 {
                    c[k] *= 1.0 + da * (2.0 * f[k] - 1.0);
                }
                let t = if n[1].abs() > 0.95 { [1.0, 0.0, 0.0] } else { einheit(kreuz([0.0, 1.0, 0.0], n)) };
                let q = kreuz(n, t);
                nn = einheit(core::array::from_fn(|k| n[k] + da * (t[k] * (2.0 * m[0] - 1.0) + q[k] * (2.0 * m[1] - 1.0))));
            }
        }
        (c, nn)
    };
    let zeilen: SpinLock<Vec<(usize, Vec<u8>)>> = SpinLock::new(Vec::new());
    let kacheln = a.kacheln.lock().clone();
    let _ = plat::parallel_for(h, &|y, _| {
        let mut r = vec![255u8; b * 4];
        let mut letzte: Option<((u8, i64, i64), Kachel)> = None;
        for x in 0..b {
            let i = y * b + x;
            let richtung = einheit(ort(i, 1.0));
            let t = (richtung[1] * 1.6).clamp(0.0, 1.0);
            let himmel: F3 = [0.62 - 0.44 * t, 0.74 - 0.38 * t, 0.92 - 0.18 * t];
            let mut c = himmel;
            if gesehen.wer[i] > 0 {
                let d = &v[gesehen.wer[i] as usize - 1];
                let p = ort(i, gesehen.z[i]);
                let weit = sqrt(dot(p, p));
                if d.stoff == BODEN {
                    let (k, tx, tz) = kachel(p);
                    if letzte.as_ref().is_none_or(|l| l.0 != k) {
                        letzte = kacheln.get(&k).map(|t| (k, t.clone()));
                    }
                    let (f, m) = letzte.as_ref().map_or(([0.2; 4], [0.0; 4]), |l| (l.1.farbe[tz * 128 + tx], l.1.form[tz * 128 + tx]));
                    let (x, z) = ((p[0] as f64 + o[0]) as f32, (p[2] as f64 + o[2]) as f32);
                    c = if a.w.l.wasser.spiegel(x, z).is_some() {
                        // (water: a little of its own, the more of the sky the flatter one looks)
                        let s = 0.15 + 0.6 * landstrich::math::powf(1.0 + p[1] / weit, 3.0);
                        core::array::from_fn(|k| [0.02f32, 0.05, 0.06][k] * (1.0 - s) + 0.6 * [0.45f32, 0.6, 0.85][k] * s)
                    } else {
                        licht([f[0], f[1], f[2]], einheit([m[0], sqrt((1.0 - m[0] * m[0] - m[1] * m[1]).max(0.01)), m[1]]), p)
                    };
                } else {
                    let (f, mut n) = faerben(d, p, weit);
                    if dot(n, p) > 0.0 && d.stoff != KRONE && st[d.stoff as usize].maske {
                        n = n.map(|v| -v);
                    }
                    c = licht([f[0], f[1], f[2]], n, p);
                }
                if spuren.wer[i] > 0 && spuren.z[i] > gesehen.z[i] {
                    let d = &v[spuren.wer[i] as usize - 1];
                    let p = ort(i, spuren.z[i]);
                    let (f, n) = faerben(d, p, sqrt(dot(p, p)));
                    let g = licht([f[0], f[1], f[2]], n, p);
                    c = core::array::from_fn(|k| c[k] * (1.0 - f[3]) + g[k] * f[3]);
                }
                let dunst = 1.0 - landstrich::math::exp(-weit / 5200.0);
                c = core::array::from_fn(|k| c[k] * (1.0 - dunst) + himmel[k] * dunst);
            }
            for k in 0..3 {
                let v = (c[k] * 0.95).clamp(0.0, 1.0);
                let e = if v <= 0.0031308 { v * 12.92 } else { 1.055 * landstrich::math::powf(v, 1.0 / 2.4) - 0.055 };
                r[4 * x + 2 - k] = (e * 255.0 + 0.5) as u8;
            }
        }
        zeilen.lock().push((y, r));
    });
    let mut px = vec![255u8; b * h * 4];
    for (y, r) in &*zeilen.lock() {
        px[y * b * 4..(y + 1) * b * 4].copy_from_slice(r);
    }
    px
}
