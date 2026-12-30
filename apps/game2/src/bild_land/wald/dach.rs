// bild_land/wald/dach -- the woods' roof, as high as their crowns are, stand by stand (landstrich's baeume.rs says how high): a mesh nobody sees, it throws
// the woods' far shadows (waldung.rs)
//
//   art          what a stand's crowns look like from afar (../baeume/horste.rs), gross how large a piece of it is
//   abloesung    whether its trees are still there when its pieces come
//   Dachbau      a square of SEITE m

use alloc::vec::Vec;

use landstrich::baeume::{bestand, Alter, Bestand, Wuchs};
use landstrich::typen::{Baumart, Decke, Klasse};
use physics::Vec3;

use super::super::baeume::geht;
use super::super::baeume::horste::{self, Kronen};
use super::super::haeuser::form::wurzel;
use super::super::{am_platz, boden, offen, Welt};
use crate::bild_weite::{self as weite, Netz};

/// a square's side, the raster in it (m), finer where a road cuts through
pub const SEITE: f64 = 500.0;
const N: usize = 25;
const JE: f64 = SEITE / N as f64;
/// a stand's roof
pub fn art(b: &Bestand) -> (Kronen, usize) {
    use Baumart as B;
    let ton = (b.nr >> 13) as usize % 3;
    let (a, c) = (b.arten[0].0, b.arten[1]);
    match a {
        _ if b.alter <= Alter::Dickung => (Kronen::Jung, ton),
        _ if a.nadel() != c.0.nadel() && c.1 > 0.22 => (Kronen::Misch, ton),
        B::Fichte | B::Tanne => (Kronen::Fichten, if a == B::Tanne { 1 } else { ton }),
        // (as pointed and as high as a spruce, only lighter)
        B::Laerche => (Kronen::Fichten, 3),
        B::Kiefer => (Kronen::Kiefern, ton),
        B::Buche | B::Linde => (Kronen::Buchen, ton),
        B::Birke => (Kronen::Eichen, 3),
        B::Erle => (Kronen::Eichen, 1),
        _ => (Kronen::Eichen, ton),
    }
}

/// how large a piece of it stands there against the one that was made
pub fn gross(b: &Bestand) -> f32 {
    (b.hoch / horste::mass(art(b).0).0).clamp(0.33, 2.6)
}

/// where a stand's pieces have come in whole, and which share of its trees is still there then: were it small, the stand would be a dark hole in the wood
/// from there until they come (`ALLE` and `WEIT`: ./waldung.rs)
pub fn abloesung(b: &Bestand) -> (f32, f32) {
    let ab = horste::ab(art(b).0) * gross(b);
    let wuchs = if b.alter <= Alter::Dickung { Wuchs::Jung } else { Wuchs::Bestand };
    let bis = |a: Baumart| geht(a, wuchs, b.hoch).min(if b.hoch < super::waldung::HOCH { super::waldung::ALLE } else { super::waldung::WEIT } as f32);
    (ab, b.arten.iter().filter(|a| bis(a.0) > 0.93 * ab).map(|a| a.1).sum())
}

pub struct Dachbau {
    pub um: [f64; 2],
    /// about `um`
    pub netz: Netz,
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
    let mut out = Dachbau { um, netz: Netz::default() };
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
    let hoch = |x: f64, z: f64| -> f64 {
        // (between the raster's corners as they say; a little uneven)
        let (u, v) = (((x - e[0]) / JE).clamp(0.0, N as f64 - 1e-6), ((z - e[1]) / JE).clamp(0.0, N as f64 - 1e-6));
        let (a, c) = (u as usize, v as usize);
        let (fu, fv) = (u - a as f64, v - c as f64);
        let (mut s, mut g) = (0.0, 1e-9);
        for (p, q, w) in [(0, 0, (1.0 - fu) * (1.0 - fv)), (1, 0, fu * (1.0 - fv)), (0, 1, (1.0 - fu) * fv), (1, 1, fu * fv)] {
            if let Some(b) = &da[(c + q) * (N + 1) + a + p] {
                // (well under the crowns: the ground itself is as high as they are from a kilometre on, ../mod.rs, and must not lie in its shade)
                s += w * 0.72 * b.dach() as f64;
                g += w;
            }
        }
        offen(l, x, z) + s / g * (0.94 + 0.12 * game2_core::munster::rausch(x, z, 37.0, 91))
    };
    let netz = &mut out.netz;
    for c in 0..N as i32 {
        for a in 0..N as i32 {
            let ecken = [(a, c), (a + 1, c), (a + 1, c + 1), (a, c + 1)];
            if ecken.iter().all(|q| da[(q.1 as usize) * (N + 1) + q.0 as usize].is_none()) {
                continue;
            }
            let m = [e[0] + (a as f64 + 0.5) * JE, e[1] + (c as f64 + 0.5) * JE];
            let fein = if weg(m[0], m[1]) < 0.75 * JE as f32 { 4 } else { 1 };
            let je = JE / fein as f64;
            for q in 0..fein * fein {
                let o = [e[0] + a as f64 * JE + (q % fein) as f64 * je, e[1] + c as f64 * JE + (q / fein) as f64 * je];
                stueck(netz, um, [o, [o[0] + je, o[1]], [o[0] + je, o[1] + je], [o[0], o[1] + je]], &|x, z| wald(x, z).is_some(), &hoch, &|x, z| boden(l, x, z));
            }
        }
    }
    weite::richten(netz);
    out
}

/// a square of the raster: the roof over what of it is wood, a wall down where the wood ends
#[allow(clippy::too_many_arguments)]
fn stueck(netz: &mut Netz, um: [f64; 2], p: [[f64; 2]; 4], wald: &dyn Fn(f64, f64) -> bool, hoch: &dyn Fn(f64, f64) -> f64, boden: &dyn Fn(f64, f64) -> f64) {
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
        netz.2.push([0.5, 0.5]);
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
        for (p, oben) in [(a, true), (b, true), (b, false), (a, false)] {
            let y = if oben { hoch(p[0], p[1]) } else { boden(p[0], p[1]) + 1.0 };
            // (its face a little out of the vertical: the leaves of a wood's edge look up)
            netz.0.push([(p[0] + if oben { 0.0 } else { 2.0 * n[0] } - um[0]) as f32, y as f32, (p[1] + if oben { 0.0 } else { 2.0 * n[1] } - um[1]) as f32]);
            netz.1.push([(0.70 * n[0]) as f32, 0.71, (0.70 * n[1]) as f32]);
            netz.2.push([0.5, 0.5]);
        }
        netz.3.extend([o, o + 1, o + 2, o, o + 2, o + 3]);
    }
}
