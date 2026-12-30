// bild_land/autos/tafel -- one picture with all the small things of the cars on it: gauges, grilles, lamps as they look from afar, rims, a tyre's tread, the
// seats' middles, an engine; and a small field of one colour for each plain material (chrome, a hose, the roof's lining)
//
//   DINGE       what is on it: its name in the scripts (content/fahrzeuge/ziv_material.jfs), how large, how a part finds its place on it, who paints it
//   plaetze     where each lies (packed once, the same everywhere)
//   uv          the places of a part's points on the picture: piece by piece, each piece seen from its front
//   malen       the picture itself: colour, how rough and how much metal, normals

use alloc::vec;
use alloc::vec::Vec;

use game2_core::munster::wurf;
use landstrich::math::{atan2, cos, sin};
use physics::math::{clamp, sqrt};

/// the picture's side (texels)
pub const SEITE: usize = 1024;

/// how a part finds its place on its picture
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lage {
    /// one colour
    Punkt,
    /// each piece fills the picture, seen from its front
    Rahmen,
    /// the same, seen from behind the car: a mirror's glass
    Heck,
    /// the same, a number plate: a thin box has no front of its own, it is read from the end of the car it is on
    Schild,
    /// the same as `Rahmen`, but from the car's middle outwards: left and right are each other's mirror image
    Spiegel,
    /// the picture is so broad and high (m), its middle on the piece's
    Meter(f32, f32),
    /// a tyre's tread: the picture is one of `RILLEN` pieces round it, all of it across
    Profil,
}
/// into how many pieces a wheel's tread is cut (content/fahrzeuge/ziv_rad.jfs)
const RILLEN: f32 = 24.0;

/// a texel: its colour (sRGB), how rough, how much metal, how far it stands out (mm)
#[derive(Clone, Copy)]
pub struct P(pub [f64; 3], pub f64, pub f64, pub f64);

struct Ding {
    name: &'static str,
    b: usize,
    h: usize,
    lage: Lage,
    malt: Maler,
}
enum Maler {
    Farbe([f64; 3], f64, f64),
    /// (u to the right, v upwards, both 0 .. 1)
    Bild(fn(f64, f64) -> P),
}

const fn f(name: &'static str, c: [f64; 3], rau: f64, metall: f64) -> Ding {
    Ding { name, b: 16, h: 16, lage: Lage::Punkt, malt: Maler::Farbe(c, rau, metall) }
}
const fn b(name: &'static str, b: usize, h: usize, lage: Lage, malt: fn(f64, f64) -> P) -> Ding {
    Ding { name, b, h, lage, malt: Maler::Bild(malt) }
}

/// (the high ones first: so they pack well)
const DINGE: [Ding; 78] = [
    b("ziv_rad_fuenf", 128, 128, Lage::Rahmen, |u, v| felge(u, v, 5, 0.32, false, 0.0, [0.60, 0.62, 0.64])),
    b("ziv_rad_doppel", 128, 128, Lage::Rahmen, |u, v| felge(u, v, 5, 0.15, true, 0.0, [0.60, 0.62, 0.64])),
    b("ziv_rad_zehn", 128, 128, Lage::Rahmen, |u, v| felge(u, v, 10, 0.24, false, 0.0, [0.20, 0.21, 0.22])),
    b("ziv_rad_turbine", 128, 128, Lage::Rahmen, |u, v| felge(u, v, 9, 0.30, false, 0.35, [0.58, 0.60, 0.62])),
    b("ziv_rad_stern", 128, 128, Lage::Rahmen, |u, v| felge(u, v, 7, 0.30, false, 0.0, [0.24, 0.25, 0.265])),
    b("ziv_rad_stahl", 128, 128, Lage::Rahmen, |u, v| felge(u, v, 10, 0.50, false, 0.0, [0.56, 0.58, 0.59])),
    b("ziv_rad_kappe", 128, 128, Lage::Rahmen, kappe),
    b("ziv_sitz_mitte", 128, 128, Lage::Rahmen, polster),
    b("ziv_profil", 32, 128, Lage::Profil, profil),
    b("ziv_tacho", 256, 102, Lage::Rahmen, tacho),
    b("ziv_schirm", 128, 76, Lage::Rahmen, schirm),
    b("ziv_waben", 256, 64, Lage::Meter(0.64, 0.16), waben),
    b("ziv_lampe_fern", 128, 64, Lage::Spiegel, lampe_fern),
    b("ziv_leuchte_fern", 128, 64, Lage::Spiegel, leuchte_fern),
    b("ziv_auge_fern", 64, 64, Lage::Rahmen, auge_fern),
    b("ziv_rot", 128, 64, Lage::Meter(0.32, 0.16), |u, v| streuglas(u, v, [0.50, 0.045, 0.038])),
    b("ziv_orange", 128, 64, Lage::Meter(0.32, 0.16), |u, v| streuglas(u, v, [0.80, 0.36, 0.07])),
    b("ziv_klarglas", 128, 64, Lage::Meter(0.32, 0.16), |u, v| streuglas(u, v, [0.72, 0.74, 0.75])),
    b("ziv_spiegel", 128, 64, Lage::Heck, spiegelglas),
    b("ziv_motor", 128, 64, Lage::Rahmen, motor),
    b("ziv_kuehler", 128, 64, Lage::Rahmen, kuehler),
    b("ziv_becher", 64, 40, Lage::Rahmen, becher),
    b("ziv_radio", 128, 40, Lage::Rahmen, radio),
    b("ziv_duese", 64, 32, Lage::Rahmen, duese),
    b("ziv_tasten", 128, 20, Lage::Rahmen, tasten),
    b("ziv_taxischild", 128, 24, Lage::Rahmen, taxischild),
    f("ziv_schwarz", [0.15, 0.153, 0.157], 0.72, 0.0),
    f("ziv_schwarzglanz", [0.045, 0.048, 0.052], 0.14, 0.0),
    f("ziv_gummi", [0.15, 0.149, 0.147], 0.90, 0.0),
    f("ziv_felge", [0.62, 0.64, 0.65], 0.34, 0.75),
    f("ziv_stahl", [0.34, 0.34, 0.34], 0.50, 0.70),
    f("ziv_chrom", [0.78, 0.80, 0.81], 0.12, 1.0),
    f("ziv_licht", [0.86, 0.90, 0.92], 0.10, 0.25),
    f("ziv_lampe", [0.17, 0.185, 0.20], 0.12, 0.35),
    f("ziv_schild", [0.83, 0.83, 0.80], 0.55, 0.0),
    f("ziv_innen", [0.225, 0.228, 0.235], 0.85, 0.0),
    f("ziv_himmel", [0.50, 0.49, 0.46], 0.95, 0.0),
    f("ziv_sitz", [0.335, 0.34, 0.355], 0.95, 0.0),
    f("ziv_dunkel", [0.035, 0.035, 0.036], 0.95, 0.0),
    f("ziv_fuge", [0.02, 0.02, 0.021], 0.80, 0.0),
    f("ziv_weiss", [0.86, 0.86, 0.84], 0.45, 0.0),
    f("ziv_plane", [0.34, 0.42, 0.47], 0.80, 0.0),
    f("ziv_blech", [0.60, 0.62, 0.62], 0.42, 0.65),
    f("ziv_gelb", [0.80, 0.52, 0.06], 0.42, 0.0),
    f("ziv_holz", [0.52, 0.40, 0.27], 0.85, 0.0),
    f("ziv_warn", [0.70, 0.13, 0.09], 0.50, 0.0),
    // (glass from afar, crumbs of glass, bare metal: the picture's own)
    f("ziv_scheibe", [0.095, 0.115, 0.125], 0.08, 0.30),
    f("kruemel", [0.70, 0.80, 0.79], 0.10, 0.10),
    f("blank", [0.58, 0.58, 0.57], 0.45, 0.80),
    f("ziv_gruen", [0.16, 0.36, 0.14], 0.42, 0.0),
    f("ziv_rotbraun", [0.42, 0.13, 0.08], 0.45, 0.0),
    f("ziv_dichtung", [0.055, 0.055, 0.056], 0.75, 0.0),
    f("ziv_linse", [0.60, 0.66, 0.70], 0.04, 0.55),
    f("ziv_reflektor", [0.74, 0.76, 0.78], 0.10, 0.95),
    f("ziv_tagfahr", [0.80, 0.82, 0.83], 0.22, 0.0),
    f("ziv_felge_dunkel", [0.21, 0.22, 0.23], 0.32, 0.55),
    f("ziv_kappe", [0.58, 0.60, 0.61], 0.42, 0.25),
    f("ziv_bremse", [0.42, 0.41, 0.40], 0.42, 0.85),
    f("ziv_unterboden", [0.075, 0.073, 0.070], 0.95, 0.0),
    f("ziv_auspuff", [0.36, 0.31, 0.27], 0.60, 0.50),
    f("ziv_behaelter", [0.74, 0.73, 0.66], 0.45, 0.0),
    f("ziv_leder", [0.075, 0.076, 0.080], 0.55, 0.0),
    f("ziv_silber", [0.55, 0.57, 0.58], 0.35, 0.55),
    f("ziv_teppich", [0.235, 0.237, 0.245], 0.98, 0.0),
    f("ziv_zeiger", [0.88, 0.22, 0.07], 0.45, 0.0),
    f("ziv_taxi", [0.86, 0.76, 0.20], 0.35, 0.0),
    f("ziv_blau", [0.05, 0.13, 0.42], 0.15, 0.0),
    f("ziv_streifen", [0.12, 0.30, 0.62], 0.40, 0.0),
    f("ziv_beige", [0.46, 0.40, 0.32], 0.75, 0.0),
    f("ziv_braun", [0.23, 0.13, 0.08], 0.60, 0.0),
    f("ziv_sattel", [0.60, 0.08, 0.06], 0.40, 0.1),
    // (what has a picture of its own near by: stoffe.rs)
    f("ziv_rohstahl", [0.185, 0.155, 0.130], 0.68, 0.35),
    f("ziv_planken", [0.335, 0.275, 0.205], 0.88, 0.0),
    f("ziv_tuch", [0.140, 0.205, 0.255], 0.72, 0.0),
    f("ziv_segel", [0.660, 0.640, 0.585], 0.72, 0.0),
    f("ziv_ladung", [0.290, 0.255, 0.205], 0.95, 0.0),
    f("ziv_tau", [0.56, 0.50, 0.38], 0.95, 0.0),
    f("ziv_stroh", [0.49, 0.40, 0.225], 0.92, 0.0),
];

/// where each lies: x, y, breadth, height (texels), rows from the top
pub fn plaetze() -> Vec<[usize; 4]> {
    let (mut x, mut y, mut hoch) = (0, 0, 0);
    DINGE.iter().map(|d| {
        if x + d.b > SEITE {
            (x, y, hoch) = (0, y + hoch, 0);
        }
        let p = [x, y, d.b, d.h];
        (x, hoch) = (x + d.b, hoch.max(d.h));
        p
    }).collect()
}

pub fn nr(name: &str) -> Option<usize> {
    DINGE.iter().position(|f| f.name == name)
}

/// the middle of a thing's place
pub fn mitte(n: usize) -> [f32; 2] {
    let p = plaetze()[n];
    [(p[0] as f32 + 0.5 * p[2] as f32) / SEITE as f32, (p[1] as f32 + 0.5 * p[3] as f32) / SEITE as f32]
}

type V = [f32; 3];
fn punkt(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn kreuz(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn eins(a: V) -> V {
    let l = (sqrt(punkt(a, a) as f64) as f32).max(1e-12);
    [a[0] / l, a[1] / l, a[2] / l]
}

/// which connected piece each point belongs to (points at the same place count as one) -> a number for each, how many
pub fn stuecke(p: &[V], ix: &[u32]) -> (Vec<u32>, usize) {
    let mut ort: Vec<([i32; 3], u32)> = p.iter().enumerate().map(|(i, q)| (q.map(|v| (v * 5000.0 + if v < 0.0 { -0.5 } else { 0.5 }) as i32), i as u32)).collect();
    ort.sort_unstable();
    let mut vater: Vec<u32> = (0..p.len() as u32).collect();
    fn wurzel(v: &mut [u32], mut i: u32) -> u32 {
        while v[i as usize] != i {
            v[i as usize] = v[v[i as usize] as usize];
            i = v[i as usize];
        }
        i
    }
    let mut eint = |a: u32, b: u32| {
        let (a, b) = (wurzel(&mut vater, a), wurzel(&mut vater, b));
        if a != b {
            vater[a.max(b) as usize] = a.min(b);
        }
    };
    for w in ort.windows(2) {
        if w[0].0 == w[1].0 {
            eint(w[0].1, w[1].1);
        }
    }
    for d in ix.chunks_exact(3) {
        eint(d[0], d[1]);
        eint(d[1], d[2]);
    }
    let mut nr = vec![u32::MAX; p.len()];
    let mut n = 0;
    for i in 0..p.len() as u32 {
        let w = wurzel(&mut vater, i) as usize;
        if nr[w] == u32::MAX {
            nr[w] = n;
            n += 1;
        }
        nr[i as usize] = nr[w];
    }
    (nr, n as usize)
}

/// where on a picture of its own (0 .. 1, v downwards) each point of a part lies
pub fn rahmen(p: &[V], ix: &[u32], lage: Lage) -> Vec<[f32; 2]> {
    let (nr, n) = stuecke(p, ix);
    let (mut normal, mut flaeche) = (vec![[0.0f32; 3]; n], vec![0.0f32; n]);
    for d in ix.chunks_exact(3) {
        let [a, b, c] = [d[0], d[1], d[2]].map(|i| p[i as usize]);
        let k = kreuz([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
        let s = &mut normal[nr[d[0] as usize] as usize];
        *s = [s[0] + k[0], s[1] + k[1], s[2] + k[2]];
        flaeche[nr[d[0] as usize] as usize] += sqrt(punkt(k, k) as f64) as f32;
    }
    // (to the right and up as one sees it from its front)
    let mut mitte = vec![[0.0f32; 2]; n];
    for (q, k) in p.iter().zip(&nr) {
        let m = &mut mitte[*k as usize];
        *m = [m[0] + q[0], m[1] + q[2]];
    }
    let achsen: Vec<(V, V)> = normal.iter().zip(&flaeche).zip(&mitte).map(|((n, a), [x, z])| {
        // (what is closed all round: its faces' normals make nothing together)
        if lage == Lage::Heck || matches!(lage, Lage::Rahmen | Lage::Schild) && punkt(*n, *n) < 0.0004 * a * a {
            return ([if lage == Lage::Schild && *z > 0.0 { 1.0 } else { -1.0 }, 0.0, 0.0], [0.0, 1.0, 0.0]);
        }
        let n = eins(*n);
        let oben = if n[1].abs() > 0.8 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] };
        let mut r = eins(kreuz(oben, n));
        if lage == Lage::Spiegel && r[0] * x < 0.0 {
            r = r.map(|v| -v);
        }
        (r, if n[1].abs() > 0.8 { oben } else { eins([-n[1] * n[0], 1.0 - n[1] * n[1], -n[1] * n[2]]) })
    }).collect();
    let mut kasten = vec![[f32::MAX, f32::MIN, f32::MAX, f32::MIN]; n];
    let l: Vec<[f32; 2]> = p.iter().zip(&nr).map(|(q, k)| {
        let (r, o) = achsen[*k as usize];
        let a = [punkt(*q, r), punkt(*q, o)];
        let b = &mut kasten[*k as usize];
        *b = [b[0].min(a[0]), b[1].max(a[0]), b[2].min(a[1]), b[3].max(a[1])];
        a
    }).collect();
    l.iter().zip(&nr).map(|(a, k)| {
        let b = kasten[*k as usize];
        let u = match lage {
            Lage::Meter(m, h) => [0.5 + (a[0] - 0.5 * (b[0] + b[1])) / m, 0.5 - (a[1] - 0.5 * (b[2] + b[3])) / h],
            _ => [(a[0] - b[0]) / (b[1] - b[0]).max(1e-5), 1.0 - (a[1] - b[2]) / (b[3] - b[2]).max(1e-5)],
        };
        u.map(|v| v.clamp(0.0, 1.0))
    }).collect()
}

/// a part's places on the picture; a tread's faces get corners of their own: then points, normals and faces are new ones too
pub fn uv(ding: usize, p: &mut Vec<V>, nn: &mut Vec<V>, ix: &mut Vec<u32>) -> Vec<[f32; 2]> {
    let d = &DINGE[ding];
    let r = plaetze()[ding].map(|v| v as f32);
    // (half a texel off its edges)
    let hin = |q: [f32; 2]| [(r[0] + 0.5 + q[0] * (r[2] - 1.0)) / SEITE as f32, (r[1] + 0.5 + q[1] * (r[3] - 1.0)) / SEITE as f32];
    match d.lage {
        Lage::Punkt => vec![hin([0.5; 2]); p.len()],
        Lage::Profil => {
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for q in p.iter() {
                for k in 0..3 {
                    (lo[k], hi[k]) = (lo[k].min(q[k]), hi[k].max(q[k]));
                }
            }
            let (cy, cz) = (0.5 * (lo[1] + hi[1]), 0.5 * (lo[2] + hi[2]));
            let (mut np, mut nm, mut u, mut ni) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
            for t in ix.chunks_exact(3) {
                let e = [t[0], t[1], t[2]].map(|i| i as usize);
                let m = [1, 2].map(|k| (p[e[0]][k] + p[e[1]][k] + p[e[2]][k]) / 3.0);
                // (the piece its middle is in; its corners from there)
                let w = |y: f32, z: f32| atan2(z - cz, y - cy) / core::f32::consts::TAU * RILLEN;
                let k = { let v = w(m[0], m[1]); if v < 0.0 { v as i32 - 1 } else { v as i32 } } as f32;
                for i in e {
                    let mut a = w(p[i][1], p[i][2]) - k;
                    if a > 0.5 * RILLEN { a -= RILLEN }
                    if a < -0.5 * RILLEN { a += RILLEN }
                    np.push(p[i]);
                    nm.push(nn[i]);
                    u.push(hin([a.clamp(0.0, 1.0), ((p[i][0] - lo[0]) / (hi[0] - lo[0]).max(1e-5)).clamp(0.0, 1.0)]));
                    ni.push(ni.len() as u32);
                }
            }
            (*p, *nn, *ix) = (np, nm, ni);
            u
        }
        l => rahmen(p, ix, l).into_iter().map(hin).collect(),
    }
}

// ---- the painters

fn rausch(u: f64, v: f64, n: f64, samen: u64) -> f64 {
    let (x, y) = (u * n + 64.0, v * n + 64.0);
    let (i, k) = (x as i64, y as i64);
    let w = |t: f64| t * t * (3.0 - 2.0 * t);
    let (a, b) = (w(x - i as f64), w(y - k as f64));
    let q = |di: i64, dk: i64| wurf(i + di, k + dk, samen);
    let o = q(0, 0) + (q(1, 0) - q(0, 0)) * a;
    let t = q(0, 1) + (q(1, 1) - q(0, 1)) * a;
    o + (t - o) * b
}
fn misch(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
}
fn mal(a: [f64; 3], t: f64) -> [f64; 3] {
    a.map(|v| v * t)
}
/// 1 inside, 0 outside an edge at 0, so soft
fn innen(d: f64, weich: f64) -> f64 {
    clamp(0.5 - d / weich, 0.0, 1.0)
}
fn abstand(x: f64, y: f64) -> f64 {
    sqrt(x * x + y * y)
}
fn winkel(x: f64, y: f64) -> f64 {
    atan2(y as f32, x as f32) as f64
}
fn bruch(x: f64) -> f64 {
    let i = x as i64 as f64;
    if x < i { x - i + 1.0 } else { x - i }
}

/// a rim as one sees it from the side: n spokes so broad (a share of their part), in pairs, slanted; between them the brake in the dark
fn felge(u: f64, v: f64, n: i32, breit: f64, doppelt: bool, schraeg: f64, c: [f64; 3]) -> P {
    let (x, y) = (2.0 * u - 1.0, 2.0 * v - 1.0);
    let r = abstand(x, y);
    let w = winkel(x, y) / core::f64::consts::TAU + schraeg * (r - 0.3) * 0.25;
    let t = bruch(w * n as f64) - 0.5;
    let halb = (0.5 * breit + 0.05) * (0.75 + 0.25 / r.max(0.2)).min(1.4);
    let s = if doppelt { (t.abs() - 0.20).abs() - 0.5 * halb } else { t.abs() - halb };
    let speiche = innen(s * r, 0.05 / 2.0);
    let horn = innen((r - 0.945).abs() - 0.05, 0.03);
    let nabe = innen(r - 0.20, 0.03);
    let metall = speiche.max(horn).max(nabe);
    // (behind: the disc, darker outwards)
    let hinten = if r < 0.70 { [0.15, 0.148, 0.145] } else { [0.03; 3] };
    let kante = 1.0 - 0.25 * innen((s * r).abs() - 0.012, 0.02) - 0.18 * innen((r - 0.88).abs() - 0.02, 0.03);
    let staub = 0.10 * rausch(u, v, 9.0, 3);
    let mut f = misch(hinten, misch(mal(c, kante), [0.30, 0.27, 0.23], staub), metall);
    // (bolts, the cap)
    let q = bruch(winkel(x, y) / core::f64::consts::TAU * 5.0 + 0.5) - 0.5;
    let bolzen = innen(abstand(q * core::f64::consts::TAU / 5.0 * r, r - 0.155) - 0.022, 0.02);
    f = misch(f, [0.10; 3], bolzen.max(innen(r - 0.075, 0.02)));
    P(f, 0.42, 0.55 * metall, 4.0 * metall)
}

/// a mirror as its driver sees it: the sky, a dark line of trees, the road he came along between its verges.  No second picture is drawn for it: these are plain
/// colours in the light of the hour (dark by night), under the faint gloss of glass; metal would show the brightest sky there is, whatever it looks at
fn spiegelglas(u: f64, v: f64) -> P {
    let x = u - 0.5;
    let kante = 0.455 + 0.012 * x;
    let wald = kante + 0.030 + 0.040 * rausch(u, 0.0, 6.0, 91) + 0.022 * rausch(u, 0.0, 19.0, 92);
    let himmel = misch([0.50, 0.555, 0.60], [0.23, 0.325, 0.44], clamp((v - kante) / (1.0 - kante), 0.0, 1.0));
    let himmel = mal(himmel, 0.94 + 0.12 * rausch(1.6 * u, 4.0 * v, 3.0, 93));
    // (the road runs away to a point on the horizon)
    let t = clamp((kante - v) / kante, 0.0, 1.0);
    let rand = innen(x.abs() - (0.022 + 0.42 * t), 0.02 + 0.05 * t);
    let unten = misch(mal([0.205, 0.222, 0.150], 0.9 + 0.2 * rausch(u, 2.0 * v, 9.0, 94)), mal([0.262, 0.264, 0.270], 0.92 + 0.10 * t), rand);
    let c = misch(misch(unten, [0.100, 0.118, 0.098], innen(kante - v, 0.03)), himmel, innen(wald - v, 0.03));
    // (bevelled: a dark edge)
    let r = (0.5 - x.abs()).min(0.5 * (0.5 - (v - 0.5).abs()));
    P(mal(c, 1.0 - 0.55 * innen(r - 0.016, 0.012)), 0.10, 0.0, 0.0)
}

/// a painted steel wheel with its chrome cap
fn kappe(u: f64, v: f64) -> P {
    let (x, y) = (2.0 * u - 1.0, 2.0 * v - 1.0);
    let r = abstand(x, y);
    let q = bruch(winkel(x, y) / core::f64::consts::TAU * 12.0) - 0.5;
    let loch = innen(abstand(q * core::f64::consts::TAU / 12.0 * r, r - 0.70) - 0.055, 0.03);
    if r < 0.52 { return P(mal([0.80, 0.81, 0.82], 0.75 + 0.3 * v), 0.12, 1.0, 6.0 - 6.0 * r * r) }
    let c = misch([0.70, 0.68, 0.62], [0.78, 0.79, 0.80], innen((r - 0.93).abs() - 0.05, 0.02));
    P(misch(mal(c, 0.8 + 0.2 * innen(0.6 - r, 0.2)), [0.03; 3], loch), 0.35, if r > 0.88 { 0.8 } else { 0.1 }, 0.0)
}

fn polster(u: f64, v: f64) -> P {
    // (padded across, a seam round it, woven)
    let q = bruch(v * 6.0);
    let naht = innen((q - 0.5).abs() - 0.47, 0.03);
    let weben = 0.5 + 0.5 * sin((u * 400.0) as f32) as f64 * sin((v * 400.0) as f32) as f64;
    let rand = innen(0.04 - (0.5 - (u - 0.5).abs()).min(0.5 - (v - 0.5).abs()), 0.02);
    let c = mal([0.46, 0.47, 0.49], 0.86 + 0.14 * weben + 0.12 * (rausch(u, v, 7.0, 21) - 0.5));
    P(misch(c, [0.10; 3], (0.6 * (1.0 - naht)).max(rand)), 0.95, 0.0, 6.0 * (1.0 - 4.0 * (q - 0.5) * (q - 0.5)))
}

fn profil(u: f64, v: f64) -> P {
    // (blocks: slanted grooves, fine sipes; the shoulders apart)
    let s = (v - 0.5).abs();
    let schraeg = bruch(2.0 * u + 1.7 * s);
    let rille = if s > 0.33 { innen(0.42 - (bruch(2.0 * u + 0.3) - 0.5).abs(), 0.05) } else { innen(0.41 - (schraeg - 0.5).abs(), 0.05) };
    let lamelle = innen(0.44 - (bruch(8.0 * u + 3.0 * s) - 0.5).abs(), 0.05) * 0.5;
    let t = rille.max(lamelle);
    P(misch([0.125, 0.122, 0.118], [0.03; 3], t), 0.92, 0.0, -6.0 * t)
}

const ZIFFERN: [u16; 10] = [0b111_101_101_101_111, 0b010_110_010_010_111, 0b111_001_111_100_111, 0b111_001_011_001_111, 0b101_101_111_001_001, 0b111_100_111_001_111, 0b111_100_111_101_111, 0b111_001_010_010_010, 0b111_101_111_101_111, 0b111_101_111_001_111];

/// a number about (0, 0), each figure 3 x 5 squares of the size g (x to the right, y upwards)
fn zahl(x: f64, y: f64, g: f64, n: i32) -> bool {
    let stellen = if n >= 100 { 3 } else if n >= 10 { 2 } else { 1 };
    let (i, k) = (x / g + 2.0 * stellen as f64 - 0.5, 2.5 - y / g);
    if i < 0.0 || k < 0.0 || k >= 5.0 || i >= 4.0 * stellen as f64 { return false }
    let (s, i) = (i as i32 / 4, i as i32 % 4);
    let mut z = n;
    for _ in 0..stellen - 1 - s { z /= 10 }
    i < 3 && ZIFFERN[(z % 10) as usize] >> (14 - (k as i32 * 3 + i)) & 1 == 1
}

fn uhr(x: f64, y: f64, schritte: i32, je: i32, rot: i32) -> Option<[f64; 3]> {
    let r = abstand(x, y);
    if r > 0.056 { return None }
    if r > 0.0535 { return Some([0.42, 0.43, 0.44]) }
    // (from the lower left over the top to the lower right: 270 degrees)
    let w = 0.5 + winkel(y, x) / core::f64::consts::TAU / 0.75;
    let t = w * schritte as f64;
    let nah = (t - (t + 0.5) as i32 as f64).abs() * r * 4.71 / schritte as f64;
    let halb = (2.0 * t - (2.0 * t + 0.5) as i32 as f64).abs() * r * 2.36 / schritte as f64;
    let weiss = if (t + 0.5) as i32 >= rot { [0.85, 0.10, 0.06] } else { [0.86; 3] };
    if (-0.01..=1.01).contains(&w) && (r > 0.0445 && nah < 0.0009 || r > 0.0485 && halb < 0.0006) { return Some(weiss) }
    for k in 0..=schritte {
        let a = ((k as f64 / schritte as f64 - 0.5) * 0.75 * core::f64::consts::TAU) as f32;
        if zahl(x - 0.0365 * sin(a) as f64, y - 0.0365 * cos(a) as f64, 0.0011, k * je) { return Some([0.82; 3]) }
    }
    if r < 0.007 { return Some([0.12; 3]) }
    Some(mal([0.050, 0.053, 0.060], 1.0 + 5.0 * (r - 0.02).max(0.0)))
}

/// the instruments (0.30 x 0.12 m): how fast on the left, the engine's turns on the right, between them small lamps
fn tacho(u: f64, v: f64) -> P {
    let (x, y) = ((u - 0.5) * 0.300, (v - 0.5) * 0.120);
    let mut c = uhr(x + 0.075, y, 12, 20, 99).or_else(|| uhr(x - 0.075, y, 8, 1, 6)).unwrap_or([0.040, 0.042, 0.046]);
    if x.abs() < 0.017 && y.abs() < 0.030 {
        c = [0.03, 0.05, 0.06];
        if zahl(x, y - 0.014, 0.0014, 128) || zahl(x, y - 0.002, 0.0011, 21) { c = [0.55, 0.72, 0.75] }
        if y < -0.012 && y > -0.018 && x.abs() < 0.013 { c = if x < 0.002 { [0.45, 0.62, 0.65] } else { [0.10, 0.13, 0.14] } }
    }
    for (k, f) in [[0.10, 0.45, 0.15], [0.70, 0.45, 0.05], [0.65, 0.08, 0.05]].into_iter().enumerate() {
        if abstand(x - 0.009 * (k as f64 - 1.0), y - 0.042) < 0.0026 { c = f }
    }
    P(c, 0.25, 0.0, 0.0)
}

fn schirm(u: f64, v: f64) -> P {
    let (x, y) = (u * 1.68, v);
    let mut c = [0.050, 0.085, 0.105];
    // (a map: streets, the way; a bar below)
    for (a, b, d, breit) in [(0.35, 0.9, 0.52, 0.018), (-0.8, 0.6, 0.95, 0.012), (0.1, 1.0, 0.75, 0.010), (1.0, 0.15, 0.9, 0.012), (1.0, -0.35, 0.35, 0.009)] {
        if (a * x + b * y - d as f64).abs() < breit { c = [0.23, 0.29, 0.32] }
    }
    let weg = if x < 0.78 { 0.52 - 0.39 * x } else { 0.216 + 1.4 * (x - 0.78) };
    if (y - weg).abs() < 0.035 && y < 0.92 { c = [0.10, 0.45, 0.72] }
    if abstand(x - 0.78, y - 0.25) < 0.045 { c = [0.75, 0.80, 0.82] }
    if v < 0.13 { c = if bruch(u * 5.0) > 0.35 && bruch(u * 5.0) < 0.65 && v > 0.04 && v < 0.09 { [0.45; 3] } else { [0.03; 3] } }
    if u < 0.02 || u > 0.98 || v < 0.03 || v > 0.97 { c = [0.02; 3] }
    P(c, 0.08, 0.0, 0.0)
}

fn waben(u: f64, v: f64) -> P {
    // (hexagons 21 mm apart)
    let (x, y) = (u * 0.64 / 0.021, v * 0.16 / 0.0182);
    let k = y as i64;
    let mut d = f64::MAX;
    for dk in -1..=1i64 {
        let z = k + dk;
        let versatz = if z.rem_euclid(2) == 0 { 0.0 } else { 0.5 };
        let i = (x - versatz) as i64;
        for di in 0..=1 {
            let (a, b) = (x - versatz - (i + di) as f64, (y - z as f64 - 0.5) * 0.8667);
            // (how near its edge: the largest of the three directions)
            d = d.min(a.abs().max((0.5 * a + 0.866 * b).abs()).max((0.5 * a - 0.866 * b).abs()));
        }
    }
    let steg = innen(0.395 - d, 0.10);
    P(misch([0.010; 3], [0.095, 0.098, 0.102], steg), 0.45, 0.0, 8.0 * steg)
}

fn streuglas(u: f64, v: f64, c: [f64; 3]) -> P {
    // (small prisms; behind them a bright grid)
    let (a, b) = ((bruch(u * 26.0) - 0.5).abs(), (bruch(v * 13.0) - 0.5).abs());
    let k = 1.0 - a.max(b) * 2.0;
    P(mal(c, 0.72 + 0.5 * k), 0.10, 0.0, 1.6 * k)
}

/// a headlamp from some metres off: dark housing, two lenses in their rings, the bright line below
fn lampe_fern(u: f64, v: f64) -> P {
    let mut c = mal([0.20, 0.215, 0.23], 0.7 + 0.5 * v);
    let mut m = 0.3;
    for x in [0.27, 0.56] {
        let d = abstand((u - x) * 2.0, v - 0.55);
        c = misch(c, [0.72, 0.75, 0.78], innen((d - 0.30).abs() - 0.04, 0.05));
        c = misch(c, mal([0.42, 0.47, 0.52], 0.6 + 0.9 * v), innen(d - 0.26, 0.05));
        c = misch(c, [0.93; 3], innen(abstand((u - x) * 2.0 + 0.08, v - 0.66) - 0.05, 0.05));
        m = f64::max(m, 0.5 * innen(d - 0.3, 0.05));
    }
    let band = innen((v - 0.14 - 0.35 * (u - 0.5).max(0.0)).abs() - 0.05, 0.04).max(innen((u - 0.05).abs() - 0.025, 0.03));
    c = misch(c, [0.82, 0.84, 0.85], band);
    if u > 0.74 && (v - 0.50 - 0.5 * (u - 0.74)).abs() < 0.09 { c = [0.72, 0.36, 0.10] }
    let rand = innen(0.03 - (0.5 - (u - 0.5).abs()) * 2.0, 0.03).max(innen(0.05 - (0.5 - (v - 0.5).abs()), 0.04));
    P(misch(c, [0.05; 3], rand), 0.10, m, 0.0)
}

fn leuchte_fern(u: f64, v: f64) -> P {
    // (red above, below orange and white; between them dark seams)
    let c = if v > 0.46 { [0.52, 0.050, 0.040] } else if u < 0.38 { [0.70, 0.71, 0.71] } else if u < 0.66 { [0.78, 0.35, 0.07] } else { [0.42, 0.035, 0.030] };
    let naht = innen((v - 0.46).abs() - 0.02, 0.03).max(if v < 0.46 { innen((u - 0.38).abs() - 0.008, 0.012).max(innen((u - 0.66).abs() - 0.008, 0.012)) } else { 0.0 });
    let hell = innen((v - 0.74).abs() - 0.06, 0.06) * 0.35;
    P(misch(mal(c, 0.85 + 0.3 * rausch(u, v, 20.0, 5) + hell), [0.04; 3], naht.max(innen(0.04 - (0.5 - (v - 0.5).abs()), 0.03))), 0.12, 0.0, 0.0)
}

fn auge_fern(u: f64, v: f64) -> P {
    let r = abstand(2.0 * u - 1.0, 2.0 * v - 1.0);
    if r > 0.82 { return P([0.80, 0.81, 0.82], 0.14, 1.0, 0.0) }
    let rippe = 0.90 + 0.10 * sin((u * 90.0) as f32) as f64;
    P(mal(misch([0.70, 0.74, 0.77], [0.40, 0.43, 0.46], clamp(1.4 * (0.6 - v), 0.0, 1.0)), rippe), 0.10, 0.45, 0.0)
}

fn motor(u: f64, v: f64) -> P {
    let k = rausch(u, v, 6.0, 31);
    let rippe = innen(0.30 - (bruch(u * 14.0) - 0.5).abs(), 0.1) * if v < 0.6 { 1.0 } else { 0.0 };
    let rohr = innen((v - 0.72 - 0.05 * sin((u * 9.0) as f32) as f64).abs() - 0.05, 0.03);
    let c = misch(misch(mal([0.36, 0.36, 0.35], 0.6 + 0.6 * k), [0.10; 3], 0.7 * rippe), [0.07; 3], rohr);
    P(misch(c, [0.14, 0.11, 0.08], 0.4 * rausch(u, v, 15.0, 32)), 0.60, 0.45, 5.0 * rohr - 3.0 * rippe)
}

fn kuehler(u: f64, v: f64) -> P {
    let l = (bruch(v * 22.0) - 0.5).abs();
    let s = (bruch(u * 40.0) - 0.5).abs();
    P(mal([0.24, 0.25, 0.26], 0.4 + 0.9 * l + 0.4 * s), 0.6, 0.5, 3.0 * l)
}

fn becher(u: f64, v: f64) -> P {
    let mut t: f64 = 0.0;
    for x in [0.30, 0.72] { t = t.max(innen(abstand((u - x) * 1.6, v - 0.5) - 0.27, 0.05)) }
    P(misch([0.13, 0.133, 0.14], [0.025; 3], t), 0.7, 0.0, -9.0 * t)
}

fn radio(u: f64, v: f64) -> P {
    let mut c = [0.055, 0.057, 0.062];
    if (0.24..0.76).contains(&u) && (0.45..0.86).contains(&v) { c = if zahl((u - 0.5) * 0.18, (v - 0.65) * 0.055, 0.0022, 102) { [0.75, 0.55, 0.20] } else { [0.10, 0.075, 0.04] } }
    if v < 0.34 && v > 0.12 && (0.22..0.78).contains(&u) && (bruch((u - 0.22) / 0.56 * 6.0) - 0.5).abs() < 0.40 { c = [0.16, 0.163, 0.17] }
    for x in [0.11, 0.89] { let d = abstand((u - x) * 3.2, v - 0.5); if d < 0.26 { c = mal([0.34, 0.345, 0.35], 0.7 + 0.5 * v) } }
    P(c, 0.35, 0.0, 0.0)
}

fn duese(u: f64, v: f64) -> P {
    let rand = (0.5 - (u - 0.5).abs()).min((0.5 - (v - 0.5).abs()) * 0.5);
    if rand < 0.035 { return P([0.36, 0.37, 0.38], 0.35, 0.5, 4.0) }
    let l = bruch(v * 5.0);
    if (u - 0.5).abs() < 0.03 { return P([0.16; 3], 0.5, 0.0, 5.0) }
    P(misch([0.012; 3], [0.13, 0.132, 0.136], clamp(1.8 * l - 0.5, 0.0, 1.0)), 0.6, 0.0, 5.0 * l)
}

fn tasten(u: f64, v: f64) -> P {
    let q = bruch(u * 8.0);
    let t = innen((q - 0.5).abs() - 0.42, 0.04) * innen((v - 0.5).abs() - 0.36, 0.10);
    let bild = if (q - 0.5).abs() < 0.12 && (v - 0.5).abs() < 0.14 && wurf((u * 8.0) as i64, 0, 41) < 0.8 { 0.55 } else { 0.0 };
    P(misch([0.03; 3], misch([0.135, 0.138, 0.145], [0.8; 3], bild), t), 0.5, 0.0, 2.0 * t)
}

fn taxischild(u: f64, v: f64) -> P {
    // (four letters, 5 x 7 squares each)
    const T: [[u8; 7]; 4] = [[31, 4, 4, 4, 4, 4, 4], [14, 17, 17, 31, 17, 17, 17], [17, 17, 10, 4, 10, 17, 17], [14, 4, 4, 4, 4, 4, 14]];
    let (x, y) = ((u - 0.10) / 0.80 * 23.0, (0.92 - v) / 0.84 * 7.0);
    let i = x as i32;
    let an = (0.0..23.0).contains(&x) && (0.0..7.0).contains(&y) && i % 6 < 5 && T[(i / 6) as usize][y as usize] >> (4 - i % 6) & 1 == 1;
    P(if an { [0.05; 3] } else { [0.86, 0.76, 0.20] }, 0.35, 0.0, 0.0)
}

/// the picture: colour (sRGB), how rough and how much metal, normals; each SEITE x SEITE
pub fn malen() -> [Vec<u8>; 3] {
    let n = SEITE;
    let mut farbe = vec![255u8; n * n * 4];
    let mut glanz = vec![255u8; n * n * 4];
    let mut relief: Vec<u8> = (0..n * n).flat_map(|_| [128u8, 128, 255, 255]).collect();
    for (d, p) in DINGE.iter().zip(plaetze()) {
        // (four samples a texel)
        let bei = |x: usize, y: usize| match d.malt {
            Maler::Farbe(c, r, m) => P(c, r, m, 0.0),
            Maler::Bild(f) => {
                let mut s = P([0.0; 3], 0.0, 0.0, 0.0);
                for (a, b) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                    let q = f((x as f64 + a) / d.b as f64, 1.0 - (y as f64 + b) / d.h as f64);
                    s = P([0, 1, 2].map(|k| s.0[k] + 0.25 * clamp(q.0[k], 0.0, 1.0)), s.1 + 0.25 * q.1, s.2 + 0.25 * q.2, s.3 + 0.25 * q.3);
                }
                s
            }
        };
        let feld: Vec<P> = (0..d.b * d.h).map(|i| bei(i % d.b, i / d.b)).collect();
        // (how broad a texel is: mm; the pictures without a measure are about 0.4 m broad)
        let mm = 1000.0 * match d.lage { Lage::Meter(b, _) => b as f64, Lage::Profil => 0.085, _ => 0.4 } / d.b as f64;
        for y in 0..d.h {
            for x in 0..d.b {
                let q = feld[y * d.b + x];
                let i = ((p[1] + y) * n + p[0] + x) * 4;
                for k in 0..3 {
                    farbe[i + k] = (q.0[k] * 255.0 + 0.5) as u8;
                }
                (glanz[i + 1], glanz[i + 2]) = ((clamp(q.1, 0.0, 1.0) * 255.0) as u8, (clamp(q.2, 0.0, 1.0) * 255.0) as u8);
                let h = |x: usize, y: usize| feld[y.min(d.h - 1) * d.b + x.min(d.b - 1)].3;
                let (dx, dy) = ((h(x + 1, y) - h(x.saturating_sub(1), y)) / (2.0 * mm), (h(x, y + 1) - h(x, y.saturating_sub(1))) / (2.0 * mm));
                let l = sqrt(dx * dx + dy * dy + 1.0);
                for (k, v) in [-dx / l, dy / l, 1.0 / l].into_iter().enumerate() {
                    relief[i + k] = (clamp(0.5 + 0.5 * v, 0.0, 1.0) * 255.0 + 0.5) as u8;
                }
            }
        }
    }
    [farbe, glanz, relief]
}
