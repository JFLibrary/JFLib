// bild_land/wege/zubehoer -- what stands beside a road (near by): guide posts, guard rails, signs, lights; what is on it: patches, sealed cracks, puddles

use alloc::vec;
use alloc::vec::Vec;

use game2_core::munster::wurf;
use physics::Vec3;

use game2_core::land_boden::{meter, Rand};
use landstrich::wege::{geraet, Art, Kante, Knotenart};

use super::bau::{balken, saeule, zug, Station};
use super::belag::{punkt, Leger};
use super::linien::{welt, V2};
use super::stoffe as st;
use super::zeichen::{self, schild};
use crate::bild_land::feines::Zelle;
use crate::bild_land::{boden, Bau, Stoff, Wann, Welt};

const I: Wann = Wann::Immer;

fn wuerfel(nr: u32, n: i64, s: u64) -> f64 {
    wurf(nr as i64, n, 0x4C1 ^ s)
}

fn v2(p: (f32, f32)) -> V2 {
    [p.0 as f64, p.1 as f64]
}

/// places along an edge that lie in a piece of it: every `je` m, counted from where its road begins
fn stellen(k: &Kante, q: usize, je: f64, versatz: f64, f: &mut dyn FnMut(f32, i64)) {
    let o = k.anfang as f64;
    let (a, e) = (k.s[q - 1] as f64 + o, k.s[q] as f64 + o);
    let mut n = ((a - versatz) / je) as i64;
    loop {
        let s = n as f64 * je + versatz;
        if s >= e {
            break;
        }
        if s >= a && s > 0.0 {
            f((s - o) as f32, n);
        }
        n += 1;
    }
}

/// what was knocked over (game2_core land_boden.rs: Rand): is there something of it at a place -> the way it was pushed
fn liegt(r: &Rand, o: Vec3) -> Option<[f64; 2]> {
    r.meter.get(&meter(o.x as f32, o.z as f32)).map(|h| [h[0] as f64 / 120.0, h[1] as f64 / 120.0])
}

/// draws what stands at a place on the ground; it lies there if somebody drove over it: turned about its foot, the way he went
pub fn oder_liegt(b: &mut Bau, r: &Rand, o: Vec3, f: impl FnOnce(&mut Bau)) {
    let Some(h) = liegt(r, o) else { return f(b) };
    let vorher: Vec<(Stoff, Wann, usize)> = b.teile.iter().map(|t| (t.0, t.1, t.2.0.len())).collect();
    f(b);
    // (not quite flat, a little to the side: each its own)
    let w = wurf((o.x * 8.0) as i64, (o.z * 8.0) as i64, 0x7E1);
    let dreh = 0.5 * (w - 0.5);
    let (s, c) = physics::math::sincos(dreh);
    let h = [h[0] * c - h[1] * s, h[1] * c + h[0] * s];
    let (si, co) = physics::math::sincos(1.50 - 0.05 * w);
    let um = [(o.x - b.um[0]) as f32, o.y as f32, (o.z - b.um[1]) as f32];
    // (about the way across it: what was up goes along h)
    let drehen = |p: [f32; 3]| {
        let (l, y) = (p[0] as f64 * h[0] + p[2] as f64 * h[1], p[1] as f64);
        let (l2, y2) = (l * co + y * si, y * co - l * si);
        [(p[0] as f64 + (l2 - l) * h[0]) as f32, y2 as f32, (p[2] as f64 + (l2 - l) * h[1]) as f32]
    };
    for t in &mut b.teile {
        let von = vorher.iter().find(|v| v.0 == t.0 && v.1 == t.1).map_or(0, |v| v.2);
        for p in &mut t.2.0[von..] {
            let q = drehen([p[0] - um[0], (p[1] - um[1]).max(-0.02), p[2] - um[2]]);
            *p = [q[0] + um[0], q[1] + um[1] + 0.05, q[2] + um[2]];
        }
        for n in &mut t.2.1[von..] {
            *n = drehen(*n);
        }
    }
}

/// the piece q of an edge: posts, rails, what time has done to it
pub fn stueck(w: &Welt, b: &mut Bau, l: &Kante, li: u32, q: usize) {
    if l.gasse.is_some() {
        return decke(w, b, l, li, q);
    }
    let rand = w.rand();
    let lang = l.lang();
    let richtung = |s: f32| v2(l.richtung(s.clamp(0.0, lang)));
    // (> 0: it bends to the right)
    let kurve = |s: f32| { let (a, c) = (richtung(s - 45.0), richtung(s + 45.0)); a[0] * c[1] - a[1] * c[0] };
    // ---- guide posts: every 50 m, in bends every 25
    if matches!(l.art, Art::Haupt | Art::Neben | Art::Autobahn | Art::Rampe) {
        stellen(l, q, 25.0, 12.0, &mut |s, n| {
            if n % 2 == 1 && kurve(s).abs() < 0.20 {
                return;
            }
            for rechts in [true, false] {
                if !geraet::frei(l, s, rechts) {
                    continue;
                }
                let h = l.breite(s)[0] + if l.art == Art::Autobahn { 0.6 } else { 0.75 };
                let p = punkt(l, s, if rechts { h } else { -h });
                let r = richtung(s);
                let o = Vec3::new(p.p[0], p.y as f64 - 0.12, p.p[1]);
                oder_liegt(b, &rand, o, |b| pfosten(b, o, Vec3::new(r[0], 0.0, r[1])));
            }
        });
    }
    // ---- guard rails: between a motorway's two ways, where the land falls away, before bridges
    let (a, e) = (l.s[q - 1], l.s[q]);
    if e - a < 0.5 {
        return;
    }
    // (section by section: one that was driven through lies on the ground)
    let da = geraet::planken(w.l, l, q);
    for (wo, ab) in [(geraet::RECHTS, 1.0f32), (geraet::LINKS, -1.0), (geraet::ZWISCHEN, 0.0)] {
        if !da[wo as usize] {
            continue;
        }
        let station = |s: f32| {
            let h = if wo == geraet::ZWISCHEN { 0.0 } else { ab * (l.breite(s)[0] + geraet::NEBEN) };
            let (p, r) = (punkt(l, s, h), richtung(0.5 * (a + e)));
            Station { p: Vec3::new(p.p[0], p.y as f64, p.p[1]), links: Vec3::new(r[1], 0.0, -r[0]), s: s as f64 }
        };
        let mut ziehen = |u: f32, o: f32, h: Option<[i8; 2]>| {
            let v = [station(u), station(o)];
            for z in if wo == geraet::ZWISCHEN { &[-1.0f64, 1.0][..] } else { &[1.0][..] } {
                let (ab, zu) = if wo == geraet::ZWISCHEN { (z * geraet::MITTE as f64, *z) } else { (0.0, ab as f64) };
                match h {
                    None => leitplanke(b, &v, ab, zu),
                    Some(h) => umgebogen(b, &v, ab, zu, [h[0] as f64 / 120.0, h[1] as f64 / 120.0]),
                }
            }
        };
        let mut von = a;
        let mut s = (a / geraet::STUECK) as u32;
        loop {
            let (u, o) = ((s as f32 * geraet::STUECK).max(a), ((s + 1) as f32 * geraet::STUECK).min(e));
            if u >= e {
                break;
            }
            if let Some(h) = rand.planken.get(&(li, s << 2 | wo)) {
                if u > von + 0.01 {
                    ziehen(von, u, None);
                }
                ziehen(u, o, Some(*h));
                von = o;
            }
            s += 1;
        }
        if e > von + 0.01 {
            ziehen(von, e, None);
        }
    }
    if matches!(l.art, Art::Autobahn | Art::Haupt | Art::Neben | Art::Rampe) {
        // ---- chevrons at the outside of a sharp bend
        if l.art != Art::Autobahn {
            stellen(l, q, 24.0, 6.0, &mut |s, _| {
                let k = kurve(s);
                if k.abs() < 0.62 {
                    return;
                }
                // (it bends to the right: its outside is on the left)
                let rechts = k < 0.0;
                if !geraet::frei(l, s, rechts) {
                    return;
                }
                let h = l.breite(s)[0] + 1.6;
                let p = punkt(l, s, if rechts { h } else { -h }).p;
                let r = richtung(s);
                let o = Vec3::new(p[0], boden(w.l, p[0], p[1]), p[1]);
                oder_liegt(b, &rand, o, |b| for v in [-1.0, 1.0] {
                    schild(b, o, Vec3::new(r[0] * v, 0.0, r[1] * v), 1.15, zeichen::KURVE, 0.34);
                });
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

/// a section somebody drove through: torn off its posts at one end, pressed to the ground between them, pushed along `hin`
fn umgebogen(b: &mut Bau, v: &[Station], ab: f64, zu: f64, hin: [f64; 2]) {
    let (a, e) = (v[0], v[v.len() - 1]);
    let w = wurf((a.p.x * 4.0) as i64, (a.p.z * 4.0) as i64, 0x7E2);
    let n = 5;
    let hin = Vec3::new(hin[0], 0.0, hin[1]);
    // (the beam lies on its back: its stations sunk, more in the middle)
    let st: Vec<Station> = (0..=n).map(|i| {
        let t = i as f64 / n as f64;
        let bauch = 4.0 * t * (1.0 - t);
        let tief = 0.27 + 0.07 * bauch + if w < 0.5 { 0.07 * t } else { 0.07 * (1.0 - t) };
        Station { p: a.p + (e.p - a.p) * t + hin * ((0.35 + 0.55 * w) * (0.35 + 0.65 * bauch)) - Vec3::new(0.0, tief, 0.0), links: a.links, s: a.s + (e.s - a.s) * t }
    }).collect();
    let mut p = [(ab, 0.44), (ab + zu * 0.12, 0.47), (ab + zu * 0.17, 0.44), (ab + zu * 0.22, 0.47), (ab + zu * 0.34, 0.45)].to_vec();
    if zu > 0.0 {
        p.reverse();
    }
    zug(b, st::STAHL_GRAU, I, &st, &p, 2.0);
    let mut hinten: Vec<(f64, f64)> = p.iter().rev().map(|q| (q.0, q.1 - 0.012)).collect();
    core::mem::swap(&mut p, &mut hinten);
    zug(b, st::STAHL_GRAU, I, &st, &p, 2.0);
    // (its post, bent over)
    let o = a.an(ab - zu * 0.06, -0.3);
    let k = a.an(ab - zu * 0.06, 0.02);
    balken(b, st::STAHL_GRAU, I, o, k, 0.10, 0.05, Vec3::new(-a.links.z, 0.0, a.links.x), 1.0);
    balken(b, st::STAHL_GRAU, I, k, k + hin * 0.62 + Vec3::new(0.0, 0.10, 0.0), 0.10, 0.05, Vec3::new(-a.links.z, 0.0, a.links.x), 1.0);
}

/// patches, sealed cracks, puddles in the ruts of tracks: thin faces over the way
fn decke(w: &Welt, b: &mut Bau, l: &Kante, li: u32, q: usize) {
    // (at the near view's heights; always there, for all of this is only near by)
    let g = Leger { w };
    // (`bild`: which part of the picture: from where to where across, along)
    let stueck = |b: &mut Bau, stoff: Stoff, s: f32, ab: f64, lang: f64, breit: f64, hub: f64, dreh: bool, bild: [f64; 4]| {
        if (s as f64 - 0.5 * lang) < l.ab[0] as f64 + 0.5 || s as f64 + 0.5 * lang > (l.lang() - l.ab[1]) as f64 - 0.5 || l.oben(s) || l.bahn.iter().any(|x| s as f64 + 0.5 * lang > x.von as f64 && (s as f64 - 0.5 * lang) < x.bis as f64) || l.zebra.iter().any(|z| s as f64 + 0.5 * lang > z[0] as f64 && (s as f64 - 0.5 * lang) < z[1] as f64) {
            return;
        }
        let p = |t: f64, a: f64| punkt(l, (s as f64 + t * lang) as f32, -(ab + a * breit) as f32);
        let n = if lang > 6.0 { 3 } else { 1 };
        let r: Vec<super::belag::Reihe> = (0..=n).map(|i| {
            let t = -0.5 + i as f64 / n as f64;
            [-0.5, 0.5].map(|a| { let p = p(t, a); let (u, v) = (bild[0] + (bild[1] - bild[0]) * (a + 0.5), bild[2] + (bild[3] - bild[2]) * (t + 0.5)); (p.p, g.hoehe(p.p, p.y, hub), if dreh { [v, u] } else { [u, v] }) }).to_vec()
        }).collect();
        g.gitter(b, stoff, &r);
    };
    let platte = |b: &mut Bau, stoff: Stoff, s: f32, ab: f64, lang: f64, breit: f64, hub: f64, dreh: bool| stueck(b, stoff, s, ab, lang, breit, hub, dreh, [0.0, 1.0, 0.0, 1.0]);
    // (from the green in the middle to the parked cars)
    let (innen, aussen) = (l.profil.mitte as f64, (l.profil.halb - l.profil.parken[0].max(l.profil.parken[1])) as f64);
    let quer = |w: f64, breit: f64| { let z = if w < 0.5 { -1.0 } else { 1.0 }; let t = (w * 2.0) - super::floor(w * 2.0); if innen < 0.05 { (w - 0.5) * 2.0 * (aussen - 0.5 * breit - 0.35).max(0.0) } else { z * (innen + 0.5 * breit + 0.3 + t * (aussen - innen - breit - 0.65).max(0.0)) } };
    match l.art {
        Art::Haupt | Art::Neben | Art::Asphalt | Art::Strich | Art::Weg => {
            let alt = match l.art { Art::Haupt => 0.10, Art::Neben => 0.22, Art::Weg => 0.30, _ => 0.18 } + 0.12 * wuerfel(li, 1, 0);
            stellen(l, q, 17.0, 5.0, &mut |s, n| {
                let w = |k: u64| wuerfel(li, n, 7 + k);
                if w(0) < alt {
                    let (lang, breit) = (1.2 + 3.5 * w(1) * w(1), (0.9 + 1.4 * w(2)).min((aussen - innen) * 0.7));
                    platte(b, st::FLICKEN, s, quer(w(3), breit), lang, breit, 0.012, w(4) < 0.5);
                } else if w(0) < 1.7 * alt {
                    // (one picture of two sealed cracks: mostly one of them alone, a part of it, the other way round, drawn out: no two look the same)
                    let teil = [[0.0, 0.5], [0.5, 1.0], [0.0, 1.0]][(w(5) * 2.4) as usize];
                    let (u, von, lang) = (if w(6) < 0.5 { teil } else { [teil[1], teil[0]] }, 0.55 * w(7), 0.35 + 0.65 * w(8));
                    let v = [von, (von + lang).min(1.0)];
                    let v = if w(9) < 0.5 { v } else { [v[1], v[0]] };
                    let breit = (teil[1] - teil[0]) * (1.1 + 1.0 * w(2));
                    stueck(b, st::RISSE, s, quer(w(3), breit), (v[1] - v[0]).abs() * (9.0 + 9.0 * w(1)), breit, 0.013, false, [u[0], u[1], v[0], v[1]]);
                }
            });
        }
        Art::Feldweg | Art::Waldweg => {
            stellen(l, q, 11.0, 4.0, &mut |s, n| {
                let v = |k: u64| wuerfel(li, n, 7 + k);
                if v(0) < 0.16 {
                    let z = if v(1) < 0.5 { -1.0 } else { 1.0 };
                    platte(b, st::PFUETZE, s, z * 0.78, 1.4 + 2.6 * v(2), 0.55 + 0.35 * v(3), -0.035, v(4) < 0.5);
                }
            });
        }
        _ => {}
    }
}

/// the signs and lights of a junction: who gives way, who goes first, where it leads
pub fn knoten(w: &Welt, b: &mut Bau, n: usize) {
    let netz = &w.l.wege;
    let kn = &netz.knoten[n];
    let rand = w.rand();
    // (a sign, or what is left of one)
    let schild = |b: &mut Bau, o: Vec3, nach: Vec3, hoch: f64, nr: usize, halb: f64| oder_liegt(b, &rand, o, |b| zeichen::schild(b, o, nach, hoch, nr, halb));
    if matches!(kn.art, Knotenart::Wende | Knotenart::Ende) {
        return;
    }
    if kn.insel > 0.0 {
        // ---- a roundabout: whoever comes in gives way
        for a in kn.arme.iter().filter(|a| a.mit) {
            let x = netz.arm(a);
            let t = landstrich::wege::form::KREISEL_AB - 1.0;
            let h = x.breite(t);
            let p = welt(x.k.um, x.ort(t, -(h[0] + 0.55)));
            let r = v2(x.richtung(t));
            schild(b, Vec3::new(p[0], game2_core::land_boden::fest(game2_core::flugplatz::Land(w.l), p[0], p[1]), p[1]), Vec3::new(r[0], 0.0, r[1]), 2.35, zeichen::VORFAHRT_GEWAEHREN, 0.42);
        }
        return;
    }
    let Some((da, db)) = netz.durch(n) else { return };
    let wer = |k: i64| wurf(n as i64, k, 0x51C);
    let auf = |p: V2| Vec3::new(p[0], boden(w.l, p[0], p[1]), p[1]);
    let haupt = netz.arm(&kn.arme[da]).k;
    let land = haupt.gasse.is_none();
    let ab = |i: usize| { let a = &kn.arme[i]; netz.kanten[a.kante as usize].ab[usize::from(a.hinten)] };
    for i in (0..kn.arme.len()).filter(|&i| kn.arme[i].mit) {
        let a = netz.arm(&kn.arme[i]);
        let k = a.k;
        let durch = i == da || i == db;
        let t = ab(i);
        if k.lang() < t + 6.0 {
            continue;
        }
        let ort = |t: f32, q: f32| welt(k.um, a.ort(t, q));
        // (out along the arm: whoever comes in looks against it, and his right is its left)
        let r = v2(a.richtung(t + 2.0));
        let r = Vec3::new(r[0], 0.0, r[1]);
        let h = a.breite(t + 2.0);
        if kn.ampel {
            // ---- lights: on a mast at the kerb, over a broad street on an arm too
            let zebra = t + 4.6;
            let p = ort(zebra, -(h[0] + 0.55));
            let o = auf(p) + Vec3::new(0.0, 0.18, 0.0);
            oder_liegt(b, &rand, o, |b| ampel(b, o, r, if k.profil.halb > 6.0 { 5.2 } else { 0.0 }, wer(7 + i as i64) < 0.5));
            continue;
        }
        if !durch && k.rang > haupt.rang && k.rang <= 6 && haupt.rang <= 5 && k.art != Art::Rampe || !durch && k.art == Art::Rampe {
            let s = (t + 1.2).min(k.lang() - 3.0);
            let q = -(h[0] + if land { 1.15 } else { 0.5 });
            let halt = wer(i as i64) < 0.14;
            schild(b, auf(ort(s, q)), r, if land { 2.0 } else { 2.35 }, if halt { zeichen::HALT } else { zeichen::VORFAHRT_GEWAEHREN }, 0.42);
        }
        // ---- the way through: it has the right of way
        if durch && land && haupt.rang <= 3 && k.lang() > 90.0 && !k.oben(60.0) && kn.arme.iter().any(|c| { let l = &netz.kanten[c.kante as usize]; c.mit && l.rang > haupt.rang && l.rang <= 5 && l.art != Art::Rampe }) {
            let s = a.s(t + 45.0);
            if !k.oben(s) {
                schild(b, auf(ort(t + 45.0, -(h[0] + 1.15))), r, 2.0, if haupt.art == Art::Haupt { zeichen::VORFAHRTSTRASSE } else { zeichen::VORFAHRT }, 0.42);
            }
        }
        // ---- a slip road: the motorway's blue boards at its mouth
        if k.art == Art::Rampe {
            let s = (t + 8.0).min(0.4 * k.lang());
            schild(b, auf(ort(s, h[0] + 1.3)), r * -1.0, 2.3, zeichen::AUTOBAHN, 0.45);
        }
    }
}

/// a set of lights on its mast: it looks along `nach`; `arm`: another one so far over the street
fn ampel(b: &mut Bau, o: Vec3, nach: Vec3, arm: f64, rot: bool) {
    let hoch = if arm > 0.0 { 5.6 } else { 3.3 };
    saeule(b, st::STAHL_GRAU, I, o - Vec3::new(0.0, 0.4, 0.0), o.y + hoch, [0.075, 0.055], 6, 1.0);
    // (over the street: to the right as one looks along `nach`)
    let quer = Vec3::new(-nach.z, 0.0, nach.x);
    let mut stellen = vec![o + Vec3::new(0.0, 2.75, 0.0) + nach * 0.17];
    if arm > 0.0 {
        balken(b, st::STAHL_GRAU, I, o + Vec3::new(0.0, hoch - 0.1, 0.0), o + quer * arm + Vec3::new(0.0, hoch + 0.15, 0.0), 0.09, 0.09, Vec3::Y, 1.0);
        stellen.push(o + quer * (arm - 0.3) + Vec3::new(0.0, hoch - 0.45, 0.0) + nach * 0.10);
    }
    for m in stellen {
        super::bau::quader(b, st::SCHWARZ, I, m, [quer, Vec3::Y, nach], [0.14, 0.44, 0.09], 1.0);
        for (i, stoff) in [(0, st::LAMPE_ROT), (1, st::GELB), (2, st::LAMPE_GRUEN)] {
            let an = i == 0 && rot || i == 2 && !rot;
            let c = m + Vec3::new(0.0, 0.28 - 0.28 * i as f64, 0.0) + nach * 0.092;
            let e = |x: f64, y: f64| c + quer * (0.09 * x) + Vec3::new(0.0, 0.09 * y, 0.0);
            b.viereck(if an { stoff } else { st::STAHL_GRAU }, I, [e(-1.0, -1.0), e(1.0, -1.0), e(1.0, 1.0), e(-1.0, 1.0)], nach, [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
        }
    }
}

/// the pieces of edges whose middles lie in a square
pub fn in_zelle(w: &Welt, z: &Zelle, f: &mut dyn FnMut(u32, usize)) {
    let k = z.kachel();
    for &(n, q) in &w.an(k.0, k.1).wege {
        let l = &w.l.wege.kanten[n as usize];
        let (a, c) = (welt(l.um, l.punkte[q as usize - 1]), welt(l.um, l.punkte[q as usize]));
        if z.hat(0.5 * (a[0] + c[0]), 0.5 * (a[1] + c[1])) {
            f(n, q as usize);
        }
    }
}
