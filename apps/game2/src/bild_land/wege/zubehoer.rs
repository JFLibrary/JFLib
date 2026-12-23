// bild_land/wege/zubehoer -- what stands beside a road (near by): guide posts, guard rails, signs; what is on it: patches, sealed cracks, puddles

use alloc::vec::Vec;

use game2_core::munster::wurf;
use physics::Vec3;

use super::bau::{balken, zug, Station};
use super::belag::Leger;
use super::linien::{Art, Linie, Punkt};
use super::stoffe as st;
use super::zeichen::{self, grosse_tafel, schild};
use crate::bild_land::feines::Zelle;
use crate::bild_land::{boden, Bau, Stoff, Wann, Welt};

const I: Wann = Wann::Immer;

fn wuerfel(li: u32, n: i64, s: u64) -> f64 {
    wurf(li as i64, n, 0x4C1 ^ s)
}

/// places along a line that lie in a piece of it: every `je` m, counted from its beginning
fn stellen(l: &Linie, q: usize, je: f64, versatz: f64, f: &mut dyn FnMut(f32, i64)) {
    let (a, e) = (l.s[q - 1] as f64, l.s[q] as f64);
    let mut n = ((a - versatz) / je) as i64;
    loop {
        let s = n as f64 * je + versatz;
        if s >= e {
            break;
        }
        if s >= a && s > 0.0 {
            f(s as f32, n);
        }
        n += 1;
    }
}

fn frei(l: &Linie, s: f32, seite: usize) -> bool {
    let nicht = |v: &[[f32; 2]], r: f32| v.iter().all(|x| s < x[0] - r || s > x[1] + r);
    nicht(&l.aus, 1.0) && nicht(&l.hoch, 0.5) && nicht(&l.offen[seite], 2.0)
}

/// how far the land falls away beside a road there
fn hang(w: &Welt, l: &Linie, s: f32, z: f64) -> f64 {
    let h = l.breite(s)[0] as f64;
    let y = l.hoehe(s) as f64;
    let p = l.ort(s, z * (h + 9.0));
    y - boden(w.l, p[0], p[1])
}

/// the piece q of a line of the region: posts, rails, what time has done to it
pub fn stueck(w: &Welt, b: &mut Bau, li: u32, q: usize) {
    let l = &w.plan.linien[li as usize];
    if l.gasse.is_some() {
        return decke(w, b, l, li, q);
    }
    let kurve = |s: f32| { let (a, c) = (l.richtung(s - 45.0), l.richtung(s + 45.0)); a[0] * c[1] - a[1] * c[0] };
    // ---- guide posts: every 50 m, in bends every 25
    if matches!(l.art, Art::Haupt | Art::Neben | Art::Autobahn | Art::Rampe) {
        stellen(l, q, 25.0, 12.0, &mut |s, n| {
            if n % 2 == 1 && kurve(s).abs() < 0.20 {
                return;
            }
            for (i, z) in [(0usize, -1.0f64), (1, 1.0)] {
                if !frei(l, s, i) {
                    continue;
                }
                let h = l.breite(s)[0] as f64 + if l.art == Art::Autobahn { 0.6 } else { 0.75 };
                let p = l.ort(s, z * h);
                let r = l.richtung(s);
                let o = Vec3::new(p[0], l.hoehe(s) as f64 - 0.12, p[1]);
                pfosten(b, o, Vec3::new(r[0], 0.0, r[1]));
            }
        });
    }
    // ---- guard rails: between a motorway's two ways, where the land falls away, before bridges
    let (a, e) = (l.s[q - 1], l.s[q]);
    if e - a < 0.5 {
        return;
    }
    let mitte = 0.5 * (a + e);
    let r = l.richtung(mitte);
    let stationen = |ab: &dyn Fn(f32) -> f64| -> Vec<Station> { [a, e].map(|s| { let p = l.ort(s, ab(s)); Station { p: Vec3::new(p[0], l.hoehe(s) as f64, p[1]), links: Vec3::new(r[1], 0.0, -r[0]), s: s as f64 } }).to_vec() };
    if l.art == Art::Autobahn && !l.oben(mitte) {
        let v = stationen(&|_| 0.0);
        for z in [-1.0, 1.0] {
            leitplanke(b, &v, z * 0.42, z);
        }
    }
    if matches!(l.art, Art::Autobahn | Art::Haupt | Art::Neben | Art::Rampe) {
        for (i, z) in [(0usize, -1.0f64), (1, 1.0)] {
            let vor_bruecke = l.hoch.iter().any(|h| mitte > h[0] - 26.0 && mitte < h[1] + 26.0);
            let tief = hang(w, l, mitte, z);
            let noetig = tief > if l.art == Art::Autobahn { 2.2 } else { 3.2 } || vor_bruecke && tief > 1.2;
            if noetig && frei(l, mitte, i) {
                leitplanke(b, &stationen(&|s| z * (l.breite(s)[0] as f64 + 0.45)), 0.0, -z);
            }
        }
        // ---- chevrons at the outside of a sharp bend
        if l.art != Art::Autobahn {
            stellen(l, q, 24.0, 6.0, &mut |s, _| {
                let k = kurve(s);
                if k.abs() < 0.62 {
                    return;
                }
                // (k > 0: it bends to the right, as x is east and z south; its outside is on the left)
                let z = if k > 0.0 { 1.0 } else { -1.0 };
                if !frei(l, s, usize::from(z > 0.0)) {
                    return;
                }
                let p = l.ort(s, z * (l.breite(s)[0] as f64 + 1.5));
                let r = l.richtung(s);
                let o = Vec3::new(p[0], boden(w.l, p[0], p[1]), p[1]);
                for v in [-1.0, 1.0] {
                    schild(b, o, Vec3::new(r[0] * v, 0.0, r[1] * v), 1.15, zeichen::KURVE, 0.34);
                }
            });
        }
    }
    decke(w, b, l, li, q);
}

/// a guide post: a slender wedge, its face towards who comes
fn pfosten(b: &mut Bau, o: Vec3, vor: Vec3) {
    let q = Vec3::new(vor.z, 0.0, -vor.x);
    let (h, d) = (1.05, 0.045);
    let e = |a: f64, c: f64, y: f64| o + vor * a + q * c + Vec3::new(0.0, y, 0.0);
    for z in [-1.0, 1.0] {
        b.viereck(st::LEITPFOSTEN, I, [e(z * d, -0.06, 0.0), e(z * d, 0.06, 0.0), e(z * d, 0.06, h), e(z * d, -0.06, h)], vor * z, [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
        b.viereck(st::LEITPFOSTEN, I, [e(-d, z * 0.06, 0.0), e(d, z * 0.06, 0.0), e(d, z * 0.06, h), e(-d, z * 0.06, h)], q * z, [[0.0, 0.0], [0.2, 0.0], [0.2, 0.6], [0.0, 0.6]]);
    }
    b.viereck(st::LEITPFOSTEN, I, [e(-d, -0.06, h), e(d, -0.06, h), e(d, 0.06, h), e(-d, 0.06, h)], Vec3::Y, [[0.0, 0.2]; 4]);
}

/// a beam of folded sheet on posts along stations, `ab` to their left; its face looks to the side `zu`
fn leitplanke(b: &mut Bau, v: &[Station], ab: f64, zu: f64) {
    let k = zu;
    let mut p = [(ab, 0.44), (ab + k * 0.08, 0.50), (ab + k * 0.08, 0.55), (ab, 0.60), (ab + k * 0.08, 0.65), (ab + k * 0.08, 0.70), (ab, 0.76)].to_vec();
    if k > 0.0 {
        p.reverse();
    }
    zug(b, st::STAHL_GRAU, I, v, &p, 2.0);
    // (its back)
    let r = if k > 0.0 { [(ab - 0.004, 0.44), (ab - 0.004, 0.76)] } else { [(ab + 0.004, 0.76), (ab + 0.004, 0.44)] };
    zug(b, st::STAHL_GRAU, I, v, &r, 2.0);
    let (a, e) = (v[0], v[v.len() - 1]);
    let l = e.s - a.s;
    let mut s = (a.s / 4.0) as i64 as f64 * 4.0;
    while s < e.s {
        if s >= a.s {
            let t = (s - a.s) / l.max(1e-6);
            let q = Station { p: a.p + (e.p - a.p) * t, links: a.links, s };
            let vor = Vec3::new(-q.links.z, 0.0, q.links.x);
            balken(b, st::STAHL_GRAU, I, q.an(ab - k * 0.06, -0.3), q.an(ab - k * 0.06, 0.70), 0.10, 0.05, vor, 1.0);
        }
        s += 4.0;
    }
}

/// patches, sealed cracks, puddles in the ruts of tracks: thin faces over the way
fn decke(w: &Welt, b: &mut Bau, l: &Linie, li: u32, q: usize) {
    // (at the near view's heights; always there, for all of this is only near by)
    let g = Leger { w, wann: Wann::Nah };
    let platte = |b: &mut Bau, stoff: Stoff, s: f32, ab: f64, lang: f64, breit: f64, hub: f64, dreh: bool| {
        let e = l.lang();
        if s as f64 - 0.5 * lang < 0.5 || s as f64 + 0.5 * lang > e as f64 - 0.5 || l.oben(s) {
            return;
        }
        let p = |t: f64, a: f64| { let s = (s as f64 + t * lang) as f32; Punkt { p: l.ort(s, ab + a * breit), y: l.hoehe(s) } };
        let n = if lang > 6.0 { 3 } else { 1 };
        let r: Vec<super::belag::Reihe> = (0..=n).map(|i| {
            let t = -0.5 + i as f64 / n as f64;
            [-0.5, 0.5].map(|a| { let p = p(t, a); let (u, v) = (a + 0.5, t + 0.5); (p.p, g.hoehe(p.p, p.y, hub), if dreh { [v, u] } else { [u, v] }) }).to_vec()
        }).collect();
        g.gitter(b, stoff, &r);
    };
    let halb = l.halb as f64;
    match l.art {
        Art::Haupt | Art::Neben | Art::Asphalt | Art::Strich | Art::Weg => {
            let alt = match l.art { Art::Haupt => 0.10, Art::Neben => 0.22, Art::Weg => 0.30, _ => 0.18 } + 0.12 * wuerfel(li, 1, 0);
            stellen(l, q, 17.0, 5.0, &mut |s, n| {
                let w = |k: u64| wuerfel(li, n, 7 + k);
                if w(0) < alt && frei(l, s, 0) && frei(l, s, 1) {
                    let (lang, breit) = (1.2 + 3.5 * w(1) * w(1), (0.9 + 1.4 * w(2)).min(halb * 0.8));
                    platte(b, st::FLICKEN, s, (w(3) - 0.5) * 2.0 * (halb - 0.5 * breit - 0.35).max(0.0), lang, breit, 0.019, w(4) < 0.5);
                } else if w(0) < 2.2 * alt && frei(l, s, 0) && frei(l, s, 1) {
                    platte(b, st::RISSE, s, (w(3) - 0.5) * 2.0 * (halb - 1.1).max(0.0), 6.0 + 9.0 * w(1), 1.6, 0.020, false);
                }
            });
        }
        Art::Feldweg | Art::Waldweg => {
            stellen(l, q, 11.0, 4.0, &mut |s, n| {
                let v = |k: u64| wuerfel(li, n, 7 + k);
                if v(0) < 0.16 {
                    let z = if v(1) < 0.5 { -1.0 } else { 1.0 };
                    platte(b, st::PFUETZE, s, z * 0.78, 1.4 + 2.6 * v(2), 0.55 + 0.35 * v(3), -0.052, v(4) < 0.5);
                }
            });
        }
        _ => {}
    }
}

/// the signs of a junction: who gives way, who goes first, where it leads
pub fn knoten(w: &Welt, b: &mut Bau, n: usize) {
    let kn = &w.plan.knoten[n];
    let haupt = &w.plan.linien[kn.arme[0].linie as usize];
    let wer = |k: i64| wurf(n as i64, k, 0x51C);
    let auf = |p: [f64; 2]| Vec3::new(p[0], boden(w.l, p[0], p[1]), p[1]);
    let land = haupt.gasse.is_none();
    for m in 2..kn.arme.len() {
        let c = &kn.arme[m];
        let l = &w.plan.linien[c.linie as usize];
        if l.rang <= haupt.rang || l.rang > 6 || haupt.rang > 5 || c.lang < 25.0 {
            continue;
        }
        let Some(q) = w.plan.muendung(n, m) else { continue };
        // ---- whoever comes in: on his right, looking at him
        let t = (q.schwelle + 2.5).max(q.ab.min(q.schwelle + 9.0));
        let s = c.s + c.hin * t;
        let r = { let r = l.richtung(s); [r[0] * c.hin as f64, r[1] * c.hin as f64] };
        // (he comes against `r`: his right is this arm's left)
        let ab = l.breite(s)[0] as f64 + if land { 1.1 } else { 0.45 };
        let p = l.ort(s, ab * c.hin as f64);
        let halt = wer(m as i64) < 0.14;
        schild(b, auf(p), Vec3::new(r[0], 0.0, r[1]), if land { 2.0 } else { 2.35 }, if halt { zeichen::HALT } else { zeichen::VORFAHRT_GEWAEHREN }, 0.42);
        // ---- out of town: boards with arrows across the way through
        if land && matches!(haupt.art, Art::Haupt | Art::Neben) && l.art != Art::Rampe {
            let a = &kn.arme[0];
            let gegen = if q.seite == 1 { -1.0 } else { 1.0 };
            let p = haupt.ort(a.s, gegen * a.hin as f64 * (haupt.halb as f64 + 1.8));
            let o = auf(p);
            for (k, z) in [(0.0, 1.0), (0.55, -1.0)] {
                let nach = Vec3::new(r[0], 0.0, r[1]);
                let zu = Vec3::new(r[1], 0.0, -r[0]) * z;
                zeichen::pfeiltafel(b, o + Vec3::new(0.0, 1.45 + k, 0.0) + zu * 0.55, nach, zu, [0.75, 0.75]);
            }
            zeichen::pfosten(b, o, 2.35);
        }
    }
    // ---- the way through: it has the right of way
    if land && haupt.rang <= 3 && kn.arme[2..].iter().any(|c| { let l = &w.plan.linien[c.linie as usize]; l.rang > haupt.rang && l.rang <= 5 && l.art != Art::Rampe }) {
        for a in &kn.arme[..2] {
            let l = &w.plan.linien[a.linie as usize];
            if a.lang < 90.0 {
                continue;
            }
            let s = a.s + a.hin * 60.0;
            let r = { let r = l.richtung(s); [r[0] * a.hin as f64, r[1] * a.hin as f64] };
            let p = l.ort(s, (l.breite(s)[0] as f64 + 1.1) * a.hin as f64);
            if !l.oben(s) {
                schild(b, auf(p), Vec3::new(r[0], 0.0, r[1]), 2.0, if haupt.art == Art::Haupt { zeichen::VORFAHRTSTRASSE } else { zeichen::VORFAHRT }, 0.42);
            }
        }
    }
    // ---- a slip road: the motorway's blue boards
    for m in 2..kn.arme.len() {
        let c = &kn.arme[m];
        let l = &w.plan.linien[c.linie as usize];
        if l.art != Art::Rampe {
            continue;
        }
        if haupt.art == Art::Autobahn {
            // (some way before it, on the motorway's right side)
            let r = l.richtung(c.s + c.hin * 6.0);
            for a in &kn.arme[..2] {
                let h = haupt.richtung(a.s + a.hin * 3.0);
                let zu = (h[0] * r[0] + h[1] * r[1]) * (a.hin * c.hin) as f64;
                if zu > 0.0 || a.lang < 120.0 {
                    continue;
                }
                let s = a.s + a.hin * 95.0;
                if haupt.oben(s) {
                    continue;
                }
                let v = { let r = haupt.richtung(s); [r[0] * a.hin as f64, r[1] * a.hin as f64] };
                let p = haupt.ort(s, (haupt.halb as f64 + 2.6) * a.hin as f64);
                grosse_tafel(b, auf(p), Vec3::new(v[0], 0.0, v[1]), 3.4, [2.4, 1.9], zeichen::AUSFAHRT);
            }
        } else {
            let s = c.s + c.hin * 16.0f32.min(0.4 * c.lang);
            let p = l.ort(s, -(l.halb as f64 + 1.2) * c.hin as f64);
            let r = l.richtung(s);
            schild(b, auf(p), Vec3::new(-r[0] * c.hin as f64, 0.0, -r[1] * c.hin as f64), 2.3, zeichen::AUTOBAHN, 0.45);
        }
    }
}

/// the pieces of lines whose middles lie in a square
pub fn in_zelle(w: &Welt, z: &Zelle, f: &mut dyn FnMut(u32, usize)) {
    let k = z.kachel();
    for &(li, q) in &w.an(k.0, k.1).wege {
        let l = &w.plan.linien[li as usize];
        let (a, c) = (l.p[q as usize - 1], l.p[q as usize]);
        if z.hat(0.5 * (a[0] + c[0]), 0.5 * (a[1] + c[1])) {
            f(li, q as usize);
        }
    }
}
