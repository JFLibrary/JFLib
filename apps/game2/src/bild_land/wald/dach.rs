// bild_land/wald/dach -- the woods from afar: a roof of crowns, stand by stand, each stand its kind, its height, its tone (landstrich's baeume.rs says
// what it is).  The roof wears a picture of real crowns seen from above, with their relief: the same models the trees near by are, put close
// together and drawn from straight above.  Where single trees stand (waldung.rs) it sinks into their crowns and closes the gaps between them
//
//   kronenbild   the picture of a kind: colours, normals
//   Dachbau      a square of SEITE m: a mesh per kind and tone

use alloc::vec;
use alloc::vec::Vec;

use landstrich::baeume::{bestand, Alter, Bestand};
use landstrich::typen::{Baumart, Decke, Klasse};
use physics::Vec3;

use super::super::baeume::blatt;
use super::super::baeume::wuchs::Baumnetz;
use super::super::haeuser::form::{wuerfel, wurzel};
use super::super::{am_platz, boden, offen, Welt};
use crate::bild_weite::{self as weite, Netz};

/// a square's side, the raster in it (m), finer where a road cuts through
pub const SEITE: f64 = 500.0;
const N: usize = 25;
const JE: f64 = SEITE / N as f64;
/// the picture: metres, texels a side
pub const BILD_M: f64 = 96.0;
pub const BILD_N: usize = 1024;

/// what the roof is made of
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Kronen {
    Fichten,
    Kiefern,
    Buchen,
    Eichen,
    Misch,
    Jung,
}
pub const KRONEN: [Kronen; 6] = [Kronen::Fichten, Kronen::Kiefern, Kronen::Buchen, Kronen::Eichen, Kronen::Misch, Kronen::Jung];
/// tones of each (linear, times the picture)
pub const TOENE: [[f32; 3]; 4] = [[1.0, 1.0, 1.0], [0.84, 0.89, 0.92], [1.15, 1.10, 0.90], [1.30, 1.24, 0.96]];

/// a stand's roof
pub fn art(b: &Bestand) -> (Kronen, usize) {
    use Baumart as B;
    let ton = (b.nr >> 13) as usize % 3;
    let (a, c) = (b.arten[0].0, b.arten[1]);
    match a {
        _ if b.alter <= Alter::Dickung => (Kronen::Jung, ton),
        _ if a.nadel() != c.0.nadel() && c.1 > 0.22 => (Kronen::Misch, ton),
        B::Fichte | B::Tanne => (Kronen::Fichten, if a == B::Tanne { 1 } else { ton }),
        B::Laerche => (Kronen::Kiefern, 3),
        B::Kiefer => (Kronen::Kiefern, ton),
        B::Buche | B::Linde => (Kronen::Buchen, ton),
        B::Birke => (Kronen::Eichen, 3),
        B::Erle => (Kronen::Eichen, 1),
        _ => (Kronen::Eichen, ton),
    }
}

/// a model to draw from above: its mesh, its size, its leaves' colour, its share
pub struct Muster<'a> {
    pub netz: &'a Baumnetz,
    pub gross: f32,
    pub ton: [f32; 3],
    pub teil: f32,
}

/// crowns from straight above over BILD_M x BILD_M m, coming back at the edges: `je` m from tree to tree.  -> colours (sRGB), normals
pub fn kronenbild(muster: &[Muster], je: f32, wirr: f32, salz: u32, laub: &[u8], laub_n: usize) -> (Vec<u8>, Vec<u8>) {
    // (twice as fine, then the mean of four)
    const S: usize = 2 * BILD_N;
    let mass = S as f32 / BILD_M as f32;
    let mut tief = vec![-1.0f32; S * S];
    let mut farbe = vec![[0.012f32, 0.015, 0.008]; S * S];
    let mut normal = vec![[0.0f32, 1.0, 0.0]; S * S];
    let lin: Vec<f32> = (0..256).map(|v| { let v = v as f32 / 255.0; if v <= 0.04045 { v / 12.92 } else { landstrich::math::powf((v + 0.055) / 1.055, 2.4) } }).collect();
    let n = (BILD_M as f32 / je + 0.5) as i32;
    let je = BILD_M as f32 / n as f32;
    let hoechst = muster.iter().map(|m| m.netz.laub.0.iter().map(|p| p[1]).fold(0.0, f32::max) * m.gross).fold(0.1, f32::max);
    for b in 0..n {
        for a in 0..n {
            let h = salz.wrapping_mul(977).wrapping_add((b * n + a) as u32);
            let w = |k: u32| wuerfel(h, 900 + k);
            if w(0) < 0.05 {
                continue;
            }
            let mut q = w(1);
            let Some(m) = muster.iter().find(|m| { q -= m.teil; q < 0.0 }).or(muster.first()) else { continue };
            let (x0, z0) = ((a as f32 + 0.5 + wirr * (w(2) - 0.5)) * je, (b as f32 + 0.5 + wirr * (w(3) - 0.5)) * je);
            let g = m.gross * (0.86 + 0.28 * w(4));
            let (s, c) = (landstrich::math::sin(w(5) * 6.2832), landstrich::math::cos(w(5) * 6.2832));
            let hell = 0.84 + 0.32 * w(6);
            for t in m.netz.laub.3.chunks_exact(3) {
                let e = [t[0], t[1], t[2]].map(|i| {
                    let (p, v, u) = (m.netz.laub.0[i as usize], m.netz.laub.1[i as usize], m.netz.laub.2[i as usize]);
                    ([(x0 + g * (p[0] * c - p[2] * s)) * mass, g * p[1], (z0 + g * (p[0] * s + p[2] * c)) * mass], [v[0] * c - v[2] * s, v[1], v[0] * s + v[2] * c], u)
                });
                let (p, q, r) = (e[0].0, e[1].0, e[2].0);
                let flaeche = (q[0] - p[0]) * (r[2] - p[2]) - (q[2] - p[2]) * (r[0] - p[0]);
                if flaeche.abs() < 0.5 {
                    continue;
                }
                let stufe = 1.0 - 0.105 * (e[0].2[0] as i32) as f32;
                let (lo, hi) = ([p[0].min(q[0]).min(r[0]), p[2].min(q[2]).min(r[2])], [p[0].max(q[0]).max(r[0]), p[2].max(q[2]).max(r[2])]);
                let boden = |v: f32| landstrich::noise::floor_i(v);
                for y in boden(lo[1])..=boden(hi[1]) {
                    for x in boden(lo[0])..=boden(hi[0]) {
                        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                        let u = ((q[0] - fx) * (r[2] - fy) - (q[2] - fy) * (r[0] - fx)) / flaeche;
                        let v = ((r[0] - fx) * (p[2] - fy) - (r[2] - fy) * (p[0] - fx)) / flaeche;
                        let w = 1.0 - u - v;
                        if u < 0.0 || v < 0.0 || w < 0.0 {
                            continue;
                        }
                        let i = y.rem_euclid(S as i32) as usize * S + x.rem_euclid(S as i32) as usize;
                        let hoch = u * p[1] + v * q[1] + w * r[1];
                        if hoch <= tief[i] {
                            continue;
                        }
                        let m2 = |k: usize| u * e[0].2[k] + v * e[1].2[k] + w * e[2].2[k];
                        let (tu, tv) = (m2(0), m2(1));
                        let o = ((tv * laub_n as f32) as usize).min(laub_n - 1) * laub_n + (((tu - tu as i32 as f32) * laub_n as f32) as usize).min(laub_n - 1);
                        let px = &laub[o * 4..o * 4 + 4];
                        if px[3] < 128 {
                            continue;
                        }
                        tief[i] = hoch;
                        // (what lies deep between the crowns gets less of the sky)
                        let k = stufe * hell * (0.30 + 0.70 * (hoch / hoechst).clamp(0.0, 1.0));
                        farbe[i] = core::array::from_fn(|c| lin[px[c] as usize] * m.ton[c] * k);
                        normal[i] = core::array::from_fn(|c| u * e[0].1[c] + v * e[1].1[c] + w * e[2].1[c]);
                    }
                }
            }
        }
    }
    let mut f = vec![255u8; BILD_N * BILD_N * 4];
    let mut nn = vec![255u8; BILD_N * BILD_N * 4];
    let srgb = |v: f32| if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * landstrich::math::powf(v, 1.0 / 2.4) - 0.055 };
    for y in 0..BILD_N {
        for x in 0..BILD_N {
            let (mut c, mut v) = ([0.0f32; 3], [0.0f32; 3]);
            for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let i = (2 * y + b) * S + 2 * x + a;
                let l = wurzel(normal[i].iter().map(|v| v * v).sum::<f32>()).max(1e-6);
                for q in 0..3 {
                    c[q] += 0.25 * farbe[i][q];
                    v[q] += 0.25 * normal[i][q] / l;
                }
            }
            let o = (y * BILD_N + x) * 4;
            // (right in the picture is x, up in it is -z)
            for (q, n) in [v[0], -v[2], v[1].max(0.05)].into_iter().enumerate() {
                nn[o + q] = ((n * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                f[o + q] = (srgb(c[q]).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            }
        }
    }
    (f, nn)
}

pub struct Dachbau {
    pub um: [f64; 2],
    /// so far it sinks where single trees stand (m)
    pub sinkt: f64,
    /// kind, tone, its mesh about `um`
    pub teile: Vec<(Kronen, usize, Netz)>,
}

/// how wide a road's cut through the roof is (from its middle; forest ways run under the crowns)
fn schneise(k: Klasse) -> f64 {
    match k {
        Klasse::Autobahn => 21.0,
        Klasse::Haupt => 8.0,
        Klasse::Neben => 5.6,
        Klasse::Bahn => 7.5,
        _ => 0.0,
    }
}

pub fn bauen(w: &Welt, i: i32, k: i32) -> Dachbau {
    let l = w.l;
    let e = w.ecke(0, 0);
    let e = [e[0] + i as f64 * SEITE, e[1] + k as f64 * SEITE];
    let um = [e[0] + 0.5 * SEITE, e[1] + 0.5 * SEITE];
    let mut out = Dachbau { um, sinkt: 0.0, teile: Vec::new() };
    let kasten = [e[0] as f32 - 30.0, e[1] as f32 - 30.0, (e[0] + SEITE) as f32 + 30.0, (e[1] + SEITE) as f32 + 30.0];
    let wege: Vec<([f32; 4], f32)> = l.netz.korb.kasten(kasten).into_iter().map(|n| &l.netz.stuecke[n as usize]).filter(|t| !t.tunnel && schneise(t.klasse) > 0.0).map(|t| ([t.a.0, t.a.1, t.b.0, t.b.1], schneise(t.klasse) as f32)).collect();
    // (how far a road's cut is; < 0: in it)
    let weg = |x: f64, z: f64| wege.iter().map(|(t, b)| wurzel(landstrich::lot(x as f32, z as f32, t[0], t[1], t[2], t[3])[0]) - b).fold(f32::MAX, f32::min);
    let wald = |x: f64, z: f64| -> Option<Decke> {
        let d = l.fluren.decke(x as f32, z as f32);
        (d.wald() && !am_platz(x, z) && weg(x, z) > 0.0).then_some(d)
    };
    // ---- the stands that are here: their roofs' heights at each corner of the raster
    let punkt = |a: i32, c: i32| [e[0] + a as f64 * JE, e[1] + c as f64 * JE];
    let mut da: Vec<Option<Bestand>> = Vec::with_capacity((N + 1) * (N + 1));
    for c in 0..=N as i32 {
        for a in 0..=N as i32 {
            let p = punkt(a, c);
            let d = l.fluren.decke(p[0] as f32, p[1] as f32);
            da.push((d.wald() && !am_platz(p[0], p[1])).then(|| bestand(l, p[0] as f32, p[1] as f32, d)));
        }
    }
    if da.iter().all(|d| d.is_none()) {
        return out;
    }
    let (zahl, summe) = da.iter().flatten().fold((0.0, 0.0), |s, b| (s.0 + 1.0, s.1 + b.dach() as f64));
    out.sinkt = 1.0 + 0.34 * summe / zahl;
    let hoch = |x: f64, z: f64| -> f64 {
        // (between the raster's corners as they say; a little uneven)
        let (u, v) = (((x - e[0]) / JE).clamp(0.0, N as f64 - 1e-6), ((z - e[1]) / JE).clamp(0.0, N as f64 - 1e-6));
        let (a, c) = (u as usize, v as usize);
        let (fu, fv) = (u - a as f64, v - c as f64);
        let (mut s, mut g) = (0.0, 1e-9);
        for (p, q, w) in [(0, 0, (1.0 - fu) * (1.0 - fv)), (1, 0, fu * (1.0 - fv)), (0, 1, (1.0 - fu) * fv), (1, 1, fu * fv)] {
            if let Some(b) = &da[(c + q) * (N + 1) + a + p] {
                s += w * 0.90 * b.dach() as f64;
                g += w;
            }
        }
        offen(l, x, z) + s / g * (0.94 + 0.12 * game2_core::munster::rausch(x, z, 37.0, 91))
    };
    let mut netze: Vec<(Kronen, usize, Netz)> = Vec::new();
    for c in 0..N as i32 {
        for a in 0..N as i32 {
            let m = [e[0] + (a as f64 + 0.5) * JE, e[1] + (c as f64 + 0.5) * JE];
            let ecken = [(a, c), (a + 1, c), (a + 1, c + 1), (a, c + 1)];
            if ecken.iter().all(|q| da[(q.1 as usize) * (N + 1) + q.0 as usize].is_none()) {
                continue;
            }
            // (each piece belongs to the stand its middle lies in)
            let Some(b) = da[c as usize * (N + 1) + a as usize].or(ecken.iter().find_map(|q| da[q.1 as usize * (N + 1) + q.0 as usize])) else { continue };
            let b = match l.fluren.decke(m[0] as f32, m[1] as f32) { d if d.wald() => bestand(l, m[0] as f32, m[1] as f32, d), _ => b };
            let (kr, ton) = art(&b);
            let n = match netze.iter().position(|n| n.0 == kr && n.1 == ton) {
                Some(n) => n,
                None => {
                    netze.push((kr, ton, Netz::default()));
                    netze.len() - 1
                }
            };
            let netz = &mut netze[n].2;
            // (the picture lies turned and moved in each stand: nowhere a pattern)
            let drehung = (b.nr & 0xFFFF) as f64 / 65_536.0 * core::f64::consts::TAU;
            let (s, co) = physics::math::sincos(drehung);
            let uv = |x: f64, z: f64| { let (dx, dz) = (x - b.mitte.0 as f64, z - b.mitte.1 as f64); [((dx * co + dz * s) / BILD_M) as f32, ((dz * co - dx * s) / BILD_M) as f32] };
            let fein = if weg(m[0], m[1]) < 0.75 * JE as f32 { 4 } else { 1 };
            let je = JE / fein as f64;
            for q in 0..fein * fein {
                let o = [e[0] + a as f64 * JE + (q % fein) as f64 * je, e[1] + c as f64 * JE + (q / fein) as f64 * je];
                stueck(netz, um, [o, [o[0] + je, o[1]], [o[0] + je, o[1] + je], [o[0], o[1] + je]], &|x, z| wald(x, z).is_some(), &hoch, &|x, z| boden(l, x, z), &uv);
            }
        }
    }
    for n in &mut netze {
        weite::richten(&mut n.2);
    }
    netze.retain(|n| !n.2 .3.is_empty());
    out.teile = netze;
    out
}

/// a square of the raster: the roof over what of it is wood, a wall down where the wood ends
#[allow(clippy::too_many_arguments)]
fn stueck(netz: &mut Netz, um: [f64; 2], p: [[f64; 2]; 4], wald: &dyn Fn(f64, f64) -> bool, hoch: &dyn Fn(f64, f64) -> f64, boden: &dyn Fn(f64, f64) -> f64, uv: &dyn Fn(f64, f64) -> [f32; 2]) {
    let drin = p.map(|p| wald(p[0], p[1]));
    if drin.iter().all(|d| !d) {
        return;
    }
    let mut v: Vec<[f64; 2]> = Vec::with_capacity(6);
    let mut rand: Vec<[f64; 2]> = Vec::new();
    for n in 0..4 {
        let (a, b) = (p[n], p[(n + 1) % 4]);
        if drin[n] {
            v.push(a);
        }
        if drin[n] != drin[(n + 1) % 4] {
            // (where on the edge it ends)
            let (mut s, mut t) = if drin[n] { (a, b) } else { (b, a) };
            for _ in 0..4 {
                let m = [0.5 * (s[0] + t[0]), 0.5 * (s[1] + t[1])];
                if wald(m[0], m[1]) { s = m } else { t = m }
            }
            v.push(s);
            rand.push(s);
        }
    }
    if v.len() < 3 {
        return;
    }
    let o = netz.0.len() as u32;
    for q in &v {
        let (x, z) = (q[0], q[1]);
        let d = 9.0;
        let n = Vec3::new(hoch(x - d, z) - hoch(x + d, z), 2.0 * d, hoch(x, z - d) - hoch(x, z + d)).normalize_or_zero();
        netz.0.push([(x - um[0]) as f32, hoch(x, z) as f32, (z - um[1]) as f32]);
        netz.1.push([n.x as f32, n.y as f32, n.z as f32]);
        netz.2.push(uv(x, z));
    }
    for t in 1..v.len() as u32 - 1 {
        netz.3.extend([o, o + t, o + t + 1]);
    }
    let m = v.iter().fold([0.0, 0.0], |s, q| [s[0] + q[0] / v.len() as f64, s[1] + q[1] / v.len() as f64]);
    for r in rand.chunks_exact(2) {
        let (a, b) = (r[0], r[1]);
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let lang = physics::math::sqrt(dx * dx + dz * dz).max(1e-6);
        let mut n = [dz / lang, -dx / lang];
        if n[0] * (m[0] - a[0]) + n[1] * (m[1] - a[1]) > 0.0 {
            n = [-n[0], -n[1]];
        }
        let o = netz.0.len() as u32;
        let (ua, ub) = (uv(a[0], a[1]), uv(b[0], b[1]));
        for (p, oben, u) in [(a, true, ua), (b, true, ub), (b, false, ub), (a, false, ua)] {
            let y = if oben { hoch(p[0], p[1]) } else { boden(p[0], p[1]) + 1.0 };
            let tief = if oben { 0.0 } else { (hoch(p[0], p[1]) - y) / BILD_M };
            // (its face a little out of the vertical: the leaves of a wood's edge look up)
            netz.0.push([(p[0] + if oben { 0.0 } else { 2.0 * n[0] } - um[0]) as f32, y as f32, (p[1] + if oben { 0.0 } else { 2.0 * n[1] } - um[1]) as f32]);
            netz.1.push([(0.70 * n[0]) as f32, 0.71, (0.70 * n[1]) as f32]);
            netz.2.push([u[0] + (tief * n[1]) as f32, u[1] - (tief * n[0]) as f32]);
        }
        netz.3.extend([o, o + 1, o + 2, o, o + 2, o + 3]);
    }
}

/// the twigs' picture in the size the crowns are drawn with
pub fn laub_klein(k: usize) -> (Vec<u8>, usize) {
    let mut s = blatt::stufen(blatt::N, 4, blatt::blaetter());
    (s.swap_remove(k), blatt::N >> k)
}
