// bild_land/wege/tunnel -- ways through mountains: the portals, the tubes with their lamps, pavements, tracks
//
// The hollow is as the crate says (landstrich::bruecken TUNNELHOCH, Tunnel::halb).  The ground is left out where it would stand before a mouth:
// `loecher` says where (render3d's TerrainHole).  What light there is inside is painted: no sky shines into it.

use alloc::vec::Vec;

use landstrich::bruecken::TUNNELWAND;
use landstrich::typen::{Klasse, Tunnel};
use physics::math::{max, min, sincos, sqrt};
use physics::Vec3;
use render3d::TerrainHole;

use super::bau::{deckel, haut, zug, Station};
use super::stoffe::{self as st, lang};
use crate::bild_land::{boden, Bau, Stoff, Wann, Welt};

const I: Wann = Wann::Immer;
/// a lamp every so many metres: the painted light's repeat
pub const LAMPE: f64 = 12.0;
/// the tube begins so far before its first point, the portal's face lies there
const VOR: f64 = 0.9;

/// a tunnel's stations: how far along, where its floor is, which way is left
fn stationen(t: &Tunnel) -> Vec<Station> {
    let p: Vec<Vec3> = t.linie.iter().map(|q| Vec3::new(q.0 .0 as f64, q.1 as f64, q.0 .1 as f64)).collect();
    let n = p.len();
    let mut s = 0.0;
    let mut v: Vec<Station> = (0..n).map(|i| {
        if i > 0 {
            s += (p[i] - p[i - 1]).length();
        }
        let d = p[(i + 1).min(n - 1)] - p[i.saturating_sub(1)];
        let l = sqrt(d.x * d.x + d.z * d.z).max(1e-6);
        Station { p: p[i], links: Vec3::new(d.z / l, 0.0, -d.x / l), s }
    }).collect();
    // (out to the portals' faces)
    if t.anfang {
        let d = (p[0] - p[1]).normalize_or_zero();
        v[0].p = v[0].p + d * VOR;
        v[0].s -= VOR;
    }
    if t.ende {
        let d = (p[n - 1] - p[n - 2]).normalize_or_zero();
        v[n - 1].p = v[n - 1].p + d * VOR;
        v[n - 1].s += VOR;
    }
    v
}

/// the hollow's outline from its right foot over the top to its left one (to the left, up)
fn umriss(t: &Tunnel) -> Vec<(f64, f64)> {
    let (h, b) = (t.hoch() as f64, t.halb as f64);
    if t.gewoelbt() {
        // (walls, then a vault up to the full height)
        let k = t.kaempfer() as f64;
        let mut v = alloc::vec![(-b, 0.0), (-b, k)];
        const N: usize = 9;
        for i in 1..N {
            let (s, c) = sincos(core::f64::consts::PI * i as f64 / N as f64);
            v.push((-b * c, k + (h - k) * s));
        }
        v.extend([(b, k), (b, 0.0)]);
        v
    } else {
        alloc::vec![(-b, 0.0), (-b, h - 0.6), (-b + 0.6, h), (b - 0.6, h), (b, h - 0.6), (b, 0.0)]
    }
}

fn schienen(t: &Tunnel) -> bool {
    t.klasse == Klasse::Bahn
}

/// `nr`: of Netz::tunnel
pub fn bauen(w: &Welt, b: &mut Bau, nr: usize) {
    let netz = &w.l.netz;
    let t = &netz.tunnel[nr];
    let mut v = stationen(t);
    // (where another one runs into it in the mountain neither has a wall in the other's hollow: short pieces there)
    let offen = |p: Vec3| t.offen && netz.ohne_wand(nr, (p.x as f32, p.z as f32), p.y as f32);
    if t.offen {
        let grob = core::mem::take(&mut v);
        for p in grob.windows(2) {
            let (a, c) = (p[0], p[1]);
            let m = (a.p + c.p) * 0.5 + Vec3::new(0.0, 1.0, 0.0);
            let r = t.halb as f64;
            let nah = [-r, 0.0, r].iter().any(|z| [a.p + Vec3::Y, m, c.p + Vec3::Y].iter().any(|q| offen(*q + a.links * *z)));
            let n = if nah { ((c.s - a.s) / 1.5) as usize + 1 } else { 1 };
            for i in 0..n {
                let f = i as f64 / n as f64;
                v.push(Station { p: a.p + (c.p - a.p) * f, links: (a.links + (c.links - a.links) * f).normalize_or_zero(), s: a.s + (c.s - a.s) * f });
            }
        }
        v.extend(grob.last().copied());
    }
    let halb = t.halb as f64;
    let fahr = halb - 0.9;
    let auto = t.klasse == Klasse::Autobahn;
    // ---- the way
    let strasse = match t.klasse { Klasse::Autobahn => st::TUNNEL_AUTOBAHN, Klasse::Haupt => st::TUNNEL_HAUPT, Klasse::Bahn => st::TUNNEL_GLEIS, _ => st::TUNNEL_NEBEN };
    let je = lang(strasse);
    for p in v.windows(2) {
        let mut strich = |x: [f64; 2], u: [f64; 2]| {
            let e = [p[0].an(x[0], 0.012), p[0].an(x[1], 0.012), p[1].an(x[1], 0.012), p[1].an(x[0], 0.012)];
            b.viereck(strasse, I, e, Vec3::Y, [[u[0], p[0].s / je], [u[1], p[0].s / je], [u[1], p[1].s / je], [u[0], p[1].s / je]]);
        };
        if schienen(t) && fahr > 4.0 {
            // (two tracks: each its half)
            let c = super::schienen::ZWEI;
            strich([-fahr, 0.0], [0.5 - (fahr - c) / 5.2, 0.5 + c / 5.2]);
            strich([0.0, fahr], [0.5 - c / 5.2, 0.5 + (fahr - c) / 5.2]);
        } else {
            strich([-fahr, fahr], [0.0, 1.0]);
        }
    }
    // ---- a pavement on each side; along it a pale kerb
    let k = 0.16;
    for (ab, schnitt) in [(-0.5 * (halb + fahr), [(-halb, k), (-fahr, k), (-fahr, 0.0)]), (0.5 * (halb + fahr), [(fahr, 0.0), (fahr, k), (halb, k)])] {
        let mut da: Vec<Station> = Vec::new();
        for p in v.windows(2) {
            if offen((p[0].an(ab, 0.4) + p[1].an(ab, 0.4)) * 0.5) {
                zug(b, st::TUNNELBETON, I, &core::mem::take(&mut da), &schnitt, LAMPE);
                continue;
            }
            if da.is_empty() {
                da.push(p[0]);
            }
            da.push(p[1]);
        }
        zug(b, st::TUNNELBETON, I, &da, &schnitt, LAMPE);
    }
    // ---- the hollow, seen from inside; its picture: once round the section, along it a lamp's repeat
    let u = umriss(t);
    let stoff = if t.gewoelbt() { st::TUNNELSTEIN } else { st::TUNNELWAND };
    innen(b, stoff, &v, &u, [0.0, 1.0], &offen);
    if auto {
        // (a wall between its two ways)
        let h = t.hoch() as f64;
        // (as high in the picture as the tube's own walls)
        let k = h / u.windows(2).map(|w| { let (x, y) = (w[1].0 - w[0].0, w[1].1 - w[0].1); sqrt(x * x + y * y) }).sum::<f64>();
        for z in [-1.0, 1.0] {
            innen(b, st::TUNNELWAND, &v, &if z > 0.0 { [(0.35, 0.0), (0.35, h)] } else { [(-0.35, h), (-0.35, 0.0)] }, if z > 0.0 { [0.0, k] } else { [1.0 - k, 1.0] }, &|_| false);
        }
        for (i, z) in [(0, -1.0), (v.len() - 1, 1.0)] {
            if if i == 0 { t.anfang } else { t.ende } {
                deckel(b, st::BETON, I, &v[i], vor(&v, i) * z, &[(0.35, 0.0), (0.35, h), (-0.35, h), (-0.35, 0.0)], 6.0);
            }
        }
    }
    // ---- lamps under the roof
    let ganz = v[v.len() - 1].s;
    let mut s = 0.5 * LAMPE;
    let mut i = 1;
    while s < ganz {
        while i + 1 < v.len() && v[i].s < s {
            i += 1;
        }
        let (a, e) = (v[i - 1], v[i]);
        let f = ((s - a.s) / (e.s - a.s).max(1e-6)).clamp(0.0, 1.0);
        let q = Station { p: a.p + (e.p - a.p) * f, links: a.links, s };
        let r = vor(&v, i);
        let h = t.hoch() as f64;
        let reihen: &[f64] = if auto { &[-8.2, 8.2] } else if schienen(t) { &[1.0] } else { &[0.0] };
        for ab in reihen {
            // (a railway's lamps hang at one wall)
            let m = if schienen(t) { q.an(halb - 0.12, 3.0) } else { q.an(*ab, h - 0.22) };
            if offen(m) {
                continue;
            }
            let (l, br) = if schienen(t) { (0.22, 0.05) } else { (0.75, 0.16) };
            super::bau::quader(b, st::LICHT, I, m, [r, Vec3::Y, q.links], [l, if schienen(t) { 0.12 } else { 0.05 }, br], 1.0);
        }
        s += LAMPE;
    }
    // ---- its portals
    for (da, i, z) in [(t.anfang, 0usize, -1.0f64), (t.ende, v.len() - 1, 1.0)] {
        if da {
            portal(w, b, t, &v[i], vor(&v, i) * z, &u);
        }
    }
}

fn vor(v: &[Station], i: usize) -> Vec3 {
    let l = v[i].links;
    Vec3::new(-l.z, 0.0, l.x)
}

/// the inside of an outline along the stations; `bild`: which part of the section's picture it has; `weg`: nothing is there
fn innen(b: &mut Bau, stoff: Stoff, v: &[Station], u: &[(f64, f64)], bild: [f64; 2], weg: &dyn Fn(Vec3) -> bool) {
    let umfang: f64 = u.windows(2).map(|w| { let (x, y) = (w[1].0 - w[0].0, w[1].1 - w[0].1); sqrt(x * x + y * y) }).sum();
    let mut l = 0.0;
    for w in u.windows(2) {
        let (x, y) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
        let d = sqrt(x * x + y * y);
        for p in v.windows(2) {
            let e = [p[0].an(w[0].0, w[0].1), p[1].an(w[0].0, w[0].1), p[1].an(w[1].0, w[1].1), p[0].an(w[1].0, w[1].1)];
            if weg((e[0] + e[1] + e[2] + e[3]) * 0.25) {
                continue;
            }
            // (towards the middle: to the right of the outline's way as it goes from the right foot over the top)
            let n = (p[0].links * y + Vec3::new(0.0, -x, 0.0)).normalize_or_zero();
            let (a, c) = (bild[0] + (bild[1] - bild[0]) * l / umfang, bild[0] + (bild[1] - bild[0]) * (l + d) / umfang);
            b.viereck(stoff, I, e, n, [[a, p[0].s / LAMPE], [a, p[1].s / LAMPE], [c, p[1].s / LAMPE], [c, p[0].s / LAMPE]]);
        }
        l += d;
    }
}

/// a mouth: a wall across the cutting with the hollow in it, a coping, wings along the cutting's sides
fn portal(w: &Welt, b: &mut Bau, t: &Tunnel, q: &Station, aus: Vec3, u: &[(f64, f64)]) {
    let (h, halb) = (t.hoch() as f64, t.halb as f64);
    let stein = t.gewoelbt();
    let stoff = if stein { st::STEIN } else { st::BETON };
    let je = if stein { 4.0 } else { 6.0 };
    // (as broad as the cutting is open there, as high as the hill stands over it)
    let hang = |ab: f64, d: f64| { let p = q.an(ab, 0.0) - aus * d; boden(w.l, p.x, p.z) - q.p.y };
    let breit = halb + max(2.4, 0.24 * halb);
    let mut oben = h + TUNNELWAND as f64 + 0.7;
    for ab in [-breit, 0.0, breit] {
        oben = max(oben, min(hang(ab, 3.0) + 0.9, h + 6.5));
    }
    let dick = 0.85;
    let nach = |ab: f64, y: f64, d: f64| q.an(ab, y) + aus * d;
    // ---- its face: from the hollow's outline out to the wall's edges
    let face = |b: &mut Bau, e: [(f64, f64); 4], d: f64, stoff: Stoff, je: f64| b.viereck(stoff, I, e.map(|p| nach(p.0, p.1, d)), aus, e.map(|p| [p.0 / je, p.1 / je]));
    let tief = -1.2;
    for z in [-1.0, 1.0] {
        face(b, [(z * halb, tief), (z * breit, tief), (z * breit, oben), (z * halb, oben)], 0.0, stoff, je);
    }
    for k in u.windows(2) {
        if k[0].0 != k[1].0 {
            face(b, [k[0], k[1], (k[1].0, oben), (k[0].0, oben)], 0.0, stoff, je);
        }
    }
    // ---- a ring of dressed stones, or a plain frame, round it
    let ring = if stein { 0.6 } else { 0.35 };
    let (mut i, mut a): (Vec<Vec3>, Vec<Vec3>) = (Vec::new(), Vec::new());
    let m = (0.0, 0.45 * h);
    for p in u {
        let (x, y) = (p.0 - m.0, p.1 - m.1);
        let l = sqrt(x * x + y * y).max(1e-6);
        i.push(nach(p.0, p.1, 0.09));
        a.push(if p.1 < 0.1 { nach(p.0 + ring * p.0.signum(), p.1, 0.09) } else { nach(p.0 + ring * x / l * 1.15, p.1 + ring * y / l * 1.15, 0.09) });
    }
    haut(b, if stein { st::STEINRING } else { st::BETON }, I, &i, &a, |_| aus, 2.2);
    let tiefer: Vec<Vec3> = i.iter().map(|p| *p - aus * 0.5).collect();
    haut(b, stoff, I, &tiefer, &i, |p| { let d = nach(m.0, m.1, 0.0) - p; let d = d - aus * d.dot(aus); d.normalize_or_zero() }, je);
    // ---- the coping, the wall's top and sides
    let kappe = [Station { p: nach(-breit - 0.15, 0.0, 0.0), links: aus * -1.0, s: 0.0 }, Station { p: nach(breit + 0.15, 0.0, 0.0), links: aus * -1.0, s: 2.0 * breit + 0.3 }];
    zug(b, stoff, I, &kappe, &[(-0.16, oben - 0.42), (-0.16, oben), (dick, oben), (dick, oben - 0.42), (-0.16, oben - 0.42)], je);
    for z in [-1.0, 1.0] {
        let e = [nach(z * breit, tief, 0.0), nach(z * breit, tief, -dick), nach(z * breit, oben, -dick), nach(z * breit, oben, 0.0)];
        b.viereck(stoff, I, e, q.links * z, [[0.0, 0.0], [dick / je, 0.0], [dick / je, oben / je], [0.0, oben / je]]);
        b.viereck(stoff, I, [nach(z * (breit + 0.15), oben - 0.42, 0.16), nach(z * (breit + 0.15), oben - 0.42, -dick), nach(z * (breit + 0.15), oben, -dick), nach(z * (breit + 0.15), oben, 0.16)], q.links * z, [[0.0, 0.0], [0.25, 0.0], [0.25, 0.1], [0.0, 0.1]]);
    }
    // ---- wings: along the cutting, lower and lower
    for z in [-1.0, 1.0] {
        let l = 12.0;
        const N: usize = 5;
        let (mut unten, mut o) = (Vec::new(), Vec::new());
        for i in 0..=N {
            let f = i as f64 / N as f64;
            // (a little outwards as it goes)
            let ab = z * (breit - 0.2 + 1.6 * f);
            let p = nach(ab + z * 0.9, 0.0, l * f);
            let berg = boden(w.l, p.x, p.z) - q.p.y + 0.35;
            unten.push(nach(ab, tief, l * f));
            o.push(nach(ab, (oben - 0.42 + (0.6 - oben) * f).min(max(berg, 0.5)), l * f));
        }
        haut(b, stoff, I, &unten, &o, |_| q.links * -z, je);
        let hinten: Vec<Vec3> = o.iter().map(|p| *p + q.links * (z * 0.5)).collect();
        haut(b, stoff, I, &o, &hinten, |_| Vec3::Y, je);
    }
}

/// the boxes in which the ground before a mouth is left out
pub fn loch(t: &Tunnel, ende: bool) -> TerrainHole {
    let n = t.linie.len();
    let (a, c) = if ende { (t.linie[n - 1], t.linie[n - 2]) } else { (t.linie[0], t.linie[1]) };
    let hin = Vec3::new((c.0 .0 - a.0 .0) as f64, 0.0, (c.0 .1 - a.0 .1) as f64).normalize_or_zero();
    let quer = Vec3::new(-hin.z, 0.0, hin.x);
    let h = t.hoch() as f64 + 0.35;
    // (the hill's face is as steep as the ground's cells let it be: some metres before and behind the mouth)
    let m = Vec3::new(a.0 .0 as f64, a.1 as f64 + 0.02 + 0.5 * h, a.0 .1 as f64) + hin * 2.0;
    TerrainHole { middle: [m.x, m.y, m.z], axes: [hin.to_array(), [0.0, 1.0, 0.0], quer.to_array()], half: [10.0, 0.5 * h, t.halb as f64 + 0.4] }
}

/// every box of a tunnel in which the ground is left out: its mouths, and where on its way the land lies lower than its roof (a hollow over it)
fn loecher_von(l: &'static landstrich::Landstrich, t: &Tunnel, v: &mut Vec<TerrainHole>) {
    for (da, ende) in [(t.anfang, false), (t.ende, true)] {
        if da {
            v.push(loch(t, ende));
        }
    }
    let ganz: f64 = t.linie.windows(2).map(|p| { let d = [(p[1].0 .0 - p[0].0 .0) as f64, (p[1].0 .1 - p[0].0 .1) as f64]; sqrt(d[0] * d[0] + d[1] * d[1]) }).sum();
    let mut s = 0.0;
    let h = t.hoch() as f64 + TUNNELWAND as f64;
    // (pieces of at most 12 m: a box follows a bend)
    for p in t.linie.windows(2) {
        let (a, c) = (Vec3::new(p[0].0 .0 as f64, p[0].1 as f64, p[0].0 .1 as f64), Vec3::new(p[1].0 .0 as f64, p[1].1 as f64, p[1].0 .1 as f64));
        let e = (c - a).length();
        let n = (e / 12.0) as usize + 1;
        let hin = Vec3::new(c.x - a.x, 0.0, c.z - a.z).normalize_or_zero();
        let quer = Vec3::new(-hin.z, 0.0, hin.x);
        for i in 0..n {
            let f = (i as f64 + 0.5) / n as f64;
            let m = a + (c - a) * f;
            let d = s + e * f;
            // (the mouths' own boxes reach 12 m in)
            if t.anfang && d < 6.0 || t.ende && ganz - d < 6.0 {
                continue;
            }
            let durch = [-1.0, 0.0, 1.0].iter().any(|q| [-0.5, 0.0, 0.5].iter().any(|k| { let o = m + quer * (q * t.halb as f64) + (c - a) * (k / n as f64); let g = boden(l, o.x, o.z); g < m.y + h && g > m.y - 0.3 }));
            if durch {
                v.push(TerrainHole { middle: [m.x, m.y + 0.02 + 0.5 * h, m.z], axes: [hin.to_array(), [0.0, 1.0, 0.0], quer.to_array()], half: [0.5 * e / n as f64 + 1.0, 0.5 * h, t.halb as f64 + 0.4] });
            }
        }
        s += e;
    }
}

/// all of the region's (Welt::tunnelloecher)
pub fn alle_loecher(l: &'static landstrich::Landstrich) -> Vec<TerrainHole> {
    let mut v = Vec::new();
    for t in &l.netz.tunnel {
        loecher_von(l, t, &mut v);
    }
    v
}

/// those near a place, the nearest first, as many as a scene takes
pub fn loecher(w: &Welt, auge: Vec3) -> Vec<TerrainHole> {
    let d = |h: &TerrainHole| { let (x, z) = (h.middle[0] - auge.x, h.middle[2] - auge.z); x * x + z * z };
    let mut v: Vec<&TerrainHole> = w.tunnelloecher.iter().filter(|h| d(h) < 2200.0 * 2200.0).collect();
    v.sort_unstable_by(|a, b| d(a).total_cmp(&d(b)));
    v.into_iter().take(8).copied().collect()
}
