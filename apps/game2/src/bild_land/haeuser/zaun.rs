// bild_land/haeuser/zaun -- fences, walls, hedges, the old town's wall, quays: along their line over the ground as it goes up and down

use alloc::vec::Vec;

use landstrich::typen::{Zaun, Zaunart, P};

use super::farben::{self, Fach};
use super::form::{wurzel, Bauplatz, Muster, V};
use super::stoffe::{BALKEN, BETON, BRUCH, GLATT, LAUBWERK, PUTZ, ZAUNBILD, ZIEGEL};
use super::Stufe;
use crate::bild_land::Stoff;

/// from afar what is as high as a house, in the middle what is broader than wire
pub fn da(a: Zaunart, stufe: Stufe) -> bool {
    match stufe {
        Stufe::Nah => true,
        Stufe::Weit => matches!(a, Zaunart::Stadtmauer | Zaunart::Kaimauer | Zaunart::Hecke),
        Stufe::Mittel => matches!(a, Zaunart::Freileitung | Zaunart::Stadtmauer | Zaunart::Kaimauer | Zaunart::Mauer | Zaunart::Bruchsteinmauer | Zaunart::Hecke),
        Stufe::Fern => matches!(a, Zaunart::Stadtmauer),
    }
}

/// a wall of this section along the line: half as thick, from `unten` under to `oben` over the ground
#[allow(clippy::too_many_arguments)]
fn mauer(bp: &mut Bauplatz, p: &[V], s: Stoff, m: Muster, halb: f32, unten: f32, oben: f32, deckel: Option<(Fach, f32)>) {
    let n = p.len();
    let quer = quer(p);
    let mut weg = 0.0f32;
    for i in 1..n {
        let (a, b, qa, qb) = (p[i - 1], p[i], quer[i - 1], quer[i]);
        let l = wurzel((b[0] - a[0]) * (b[0] - a[0]) + (b[2] - a[2]) * (b[2] - a[2]));
        let e = |v: V, q: P, k: f32, y: f32| [v[0] + q.0 * k, v[1] + y, v[2] + q.1 * k];
        for z in [1.0f32, -1.0] {
            let nn = [qa.0 * z, 0.0, qa.1 * z];
            bp.wand(s, m, &[e(a, qa, halb * z, -unten), e(b, qb, halb * z, -unten), e(b, qb, halb * z, oben), e(a, qa, halb * z, oben)], nn, &[[weg, 0.0], [weg + l, 0.0], [weg + l, unten + oben], [weg, unten + oben]]);
        }
        let (f, d, h) = match deckel { Some((f, d)) => (Some(f), halb + d, 0.09), None => (None, halb, 0.0) };
        // (the coping stones; from afar in a colour as the wall is)
        let (st, mu) = match (f, m) { (Some(f), Muster::Meter(_)) => (BETON, Muster::Meter(f)), (Some(f), _) => (GLATT, Muster::Farbe(f)), _ => (s, m) };
        bp.wand(st, mu, &[e(a, qa, -d, oben + h), e(b, qb, -d, oben + h), e(b, qb, d, oben + h), e(a, qa, d, oben + h)], [0.0, 1.0, 0.0], &[[weg, 0.0], [weg + l, 0.0], [weg + l, 2.0 * d], [weg, 2.0 * d]]);
        if deckel.is_some() {
            for z in [1.0f32, -1.0] {
                bp.wand(st, mu, &[e(a, qa, d * z, oben), e(b, qb, d * z, oben), e(b, qb, d * z, oben + h), e(a, qa, d * z, oben + h)], [qa.0 * z, 0.0, qa.1 * z], &[[weg, 0.0], [weg + l, 0.0], [weg + l, h], [weg, h]]);
            }
        }
        weg += l;
    }
    for (v, q, w) in [(p[0], quer[0], p[1]), (p[n - 1], quer[n - 1], p[n - 2])] {
        let d = super::form::einheit([v[0] - w[0], 0.0, v[2] - w[2]]);
        bp.wand(s, m, &[[v[0] - q.0 * halb, v[1] - unten, v[2] - q.1 * halb], [v[0] + q.0 * halb, v[1] - unten, v[2] + q.1 * halb], [v[0] + q.0 * halb, v[1] + oben, v[2] + q.1 * halb], [v[0] - q.0 * halb, v[1] + oben, v[2] - q.1 * halb]], d, &[[0.0, 0.0], [2.0 * halb, 0.0], [2.0 * halb, unten + oben], [0.0, unten + oben]]);
    }
}

/// at each point the way across the line
fn quer(p: &[V]) -> Vec<P> {
    (0..p.len()).map(|i| {
        let (a, b) = (p[i.saturating_sub(1)], p[(i + 1).min(p.len() - 1)]);
        let (x, z) = (b[0] - a[0], b[2] - a[2]);
        let l = wurzel(x * x + z * z).max(1e-5);
        (z / l, -x / l)
    }).collect()
}

/// a sheet with holes along the line: a row of the picture (0 .. 3), `je` m a repeat, from `unten` to `oben` over the ground
pub(super) fn blatt(bp: &mut Bauplatz, p: &[V], reihe: usize, je: f32, unten: f32, oben: f32) {
    let mut weg = 0.0f32;
    for w in p.windows(2) {
        let (a, b) = (w[0], w[1]);
        let l = wurzel((b[0] - a[0]) * (b[0] - a[0]) + (b[2] - a[2]) * (b[2] - a[2]));
        let n = [(b[2] - a[2]) / l.max(1e-5), 0.0, -(b[0] - a[0]) / l.max(1e-5)];
        let v = |h: f32| (reihe as f32 + 0.985 - 0.97 * h) / 4.0;
        bp.flaeche(ZAUNBILD, &[[a[0], a[1] + unten, a[2]], [b[0], b[1] + unten, b[2]], [b[0], b[1] + oben, b[2]], [a[0], a[1] + oben, a[2]]], n, &[[weg / je, v(0.0)], [(weg + l) / je, v(0.0)], [(weg + l) / je, v(1.0)], [weg / je, v(1.0)]]);
        weg += l;
    }
}

/// poles every 34 m or so, two arms with their insulators, the wires hanging between them (near by; farther out only the poles)
fn freileitung(bp: &mut Bauplatz, p: &[V], h: f32, nah: bool) {
    // (each of its points is a pole: landstrich masten.rs says where one stands)
    let zu = |a: V, b: V| { let l = wurzel((b[0] - a[0]) * (b[0] - a[0]) + (b[2] - a[2]) * (b[2] - a[2])).max(1e-3); ((b[0] - a[0]) / l, (b[2] - a[2]) / l) };
    let mast: Vec<(V, P)> = (0..p.len()).map(|i| {
        let (a, b) = (zu(p[i.max(1) - 1], p[i.max(1)]), zu(p[i.min(p.len() - 2)], p[(i + 1).min(p.len() - 1)]));
        let (x, z) = (a.0 + b.0, a.1 + b.1);
        let l = wurzel(x * x + z * z).max(1e-3);
        (p[i], (x / l, z / l))
    }).collect();
    for (o, r) in &mast {
        bp.rohr(GLATT, farben::HOLZ_DUNKEL, [o[0], o[1] - 0.3, o[2]], [o[0], o[1] + h, o[2]], [0.13, 0.09], if nah { 7 } else { 3 });
        if nah {
            let q = |x: f32, y: f32| [o[0] - r.1 * x, o[1] + y, o[2] + r.0 * x];
            bp.stab(GLATT, farben::HOLZ_DUNKEL, q(-0.75, h - 0.35), q(0.75, h - 0.35), 0.09);
            for x in [-0.65f32, 0.0, 0.65] {
                bp.rohr(GLATT, farben::WEISS, q(x, h - 0.32 + if x == 0.0 { 0.3 } else { 0.0 }), q(x, h - 0.16 + if x == 0.0 { 0.3 } else { 0.0 }), [0.045, 0.03], 5);
            }
        }
    }
    if !nah {
        return;
    }
    for w in mast.windows(2) {
        for x in [-0.65f32, 0.0, 0.65] {
            let e = |m: &(V, P)| [m.0[0] - m.1.1 * x, m.0[1] + h - if x == 0.0 { -0.14 } else { 0.16 }, m.0[2] + m.1.0 * x];
            let (a, b) = (e(&w[0]), e(&w[1]));
            let q = |t: f32| { let m = super::form::mitte(a, b, t); [m[0], m[1] - 2.6 * t * (1.0 - t), m[2]] };
            for i in 0..6 {
                bp.stab(GLATT, farben::SCHWARZ, q(i as f32 / 6.0), q((i + 1) as f32 / 6.0), 0.022);
            }
        }
    }
}

/// a net across a court: from a to c on the ground
pub fn netz(bp: &mut Bauplatz, a: V, c: V, hoch: f32) {
    blatt(bp, &[a, c], 1, 1.6, 0.0, hoch);
    pfosten(bp, &[a, c], farben::WEISS, 100.0, 0.08, hoch + 0.05);
    let e = |v: V| [v[0], v[1] + hoch, v[2]];
    bp.stab(GLATT, farben::WEISS, e(a), e(c), 0.05);
}

/// posts every `je` m along the line
fn pfosten(bp: &mut Bauplatz, p: &[V], f: Fach, je: f32, dick: f32, hoch: f32) {
    // (of wood or concrete one sees the grain; thin steel is a colour)
    let stoff = if matches!(f, farben::HOLZ | farben::HOLZ_GRAU) { BALKEN } else if f == farben::BETON { BETON } else { GLATT };
    let mut einer = |q: V, r: P| {
        if stoff == GLATT {
            bp.stab(GLATT, f, [q[0], q[1] - 0.3, q[2]], [q[0], q[1] + hoch, q[2]], dick);
        } else {
            bp.kasten(stoff, Muster::Meter(f), q, r, (r.1, -r.0), [0.5 * dick; 2], [-0.3, hoch], false);
        }
    };
    let mut richtung = (1.0, 0.0);
    let mut rest = 0.0f32;
    for w in p.windows(2) {
        let (a, b) = (w[0], w[1]);
        let l = wurzel((b[0] - a[0]) * (b[0] - a[0]) + (b[2] - a[2]) * (b[2] - a[2]));
        richtung = ((b[0] - a[0]) / l.max(1e-4), (b[2] - a[2]) / l.max(1e-4));
        let mut s = rest;
        while s < l {
            let t = s / l;
            einer(super::form::mitte(a, b, t), richtung);
            s += je;
        }
        rest = s - l;
    }
    if let Some(q) = p.last() {
        einer(*q, richtung);
    }
}

/// on a quay's face over the water (`w`: which way that looks): iron ladders down to it, rings to moor at between them
fn kaileitern(bp: &mut Bauplatz, p: &[V], w: &[P]) {
    let (mut weg, mut naechste, mut nr) = (0.0f32, 6.0f32, 0u32);
    for i in 1..p.len() {
        let (a, b) = (p[i - 1], p[i]);
        let l = wurzel((b[0] - a[0]) * (b[0] - a[0]) + (b[2] - a[2]) * (b[2] - a[2])).max(1e-4);
        let (r, aus) = (((b[0] - a[0]) / l, (b[2] - a[2]) / l), w[i]);
        while naechste < weg + l {
            let o = super::form::mitte(a, b, (naechste - weg) / l);
            let q = |x: f32, y: f32, z: f32| [o[0] + r.0 * x + aus.0 * z, o[1] + y, o[2] + r.1 * x + aus.1 * z];
            if nr.is_multiple_of(4) {
                for x in [-0.22f32, 0.22] {
                    bp.stab(GLATT, farben::STAHL_DUNKEL, q(x, -3.6, 0.12), q(x, 0.16, 0.12), 0.035);
                    bp.stab(GLATT, farben::STAHL_DUNKEL, q(x, 0.16, 0.12), q(x, 0.20, -0.35), 0.035);
                    for y in [-3.2f32, -1.6, -0.2] {
                        bp.stab(GLATT, farben::STAHL_DUNKEL, q(x, y, -0.05), q(x, y, 0.12), 0.03);
                    }
                }
                for k in 0..12 {
                    let y = -3.45 + 0.30 * k as f32;
                    bp.stab(GLATT, farben::STAHL_DUNKEL, q(-0.22, y, 0.12), q(0.22, y, 0.12), 0.024);
                }
            } else {
                // (a ring in its plate, hanging down)
                bp.kasten(GLATT, Muster::Farbe(farben::STAHL_DUNKEL), q(0.0, -0.95, 0.0), r, aus, [0.09, 0.03], [-0.09, 0.09], true);
                let ring = |t: f32| { let (s, c) = landstrich::noise::sin_cos(t * core::f32::consts::TAU / 8.0); q(0.13 * s, -1.08 + 0.13 * c, 0.06) };
                for t in 0..8 {
                    bp.stab(GLATT, farben::STAHL_DUNKEL, ring(t as f32), ring(t as f32 + 1.0), 0.026);
                }
            }
            nr += 1;
            naechste += 9.0;
        }
        weg += l;
    }
}

/// what is left of a fence or a hedge that was run over: its boards and posts lie about, its wire on the ground, the hedge is a low heap
fn liegt(bp: &mut Bauplatz, z: &Zaun, p: &[V], stufe: Stufe, wurf: u32) {
    if z.art == Zaunart::Hecke {
        for w in p.windows(2) {
            let l = wurzel((w[1][0] - w[0][0]) * (w[1][0] - w[0][0]) + (w[1][2] - w[0][2]) * (w[1][2] - w[0][2])).max(1e-4);
            let (u, q) = (((w[1][0] - w[0][0]) / l, (w[1][2] - w[0][2]) / l), ((w[1][2] - w[0][2]) / l, -(w[1][0] - w[0][0]) / l));
            bp.kasten(GLATT, Muster::Farbe(farben::HECKE), super::form::mitte(w[0], w[1], 0.5), u, q, [0.5 * l, 0.42], [-0.2, 0.16], false);
        }
    }
    if stufe != Stufe::Nah {
        return;
    }
    let (f, dick, je) = match z.art {
        Zaunart::Latten => (if wurf & 1 == 0 { farben::HOLZ_GRAU } else { farben::HOLZ }, 0.05, 5.0f32),
        Zaunart::Stacheldraht | Zaunart::Weidezaun => (farben::HOLZ_GRAU, 0.08, 0.7),
        Zaunart::Hecke => (farben::HOLZ_DUNKEL, 0.035, 3.0),
        Zaunart::Gelaender => (farben::STAHL_DUNKEL, 0.045, 2.2),
        _ => (farben::STAHL, 0.045, 1.0),
    };
    let mut n = wurf;
    for w in p.windows(2) {
        let l = wurzel((w[1][0] - w[0][0]) * (w[1][0] - w[0][0]) + (w[1][2] - w[0][2]) * (w[1][2] - w[0][2])).max(1e-4);
        let r = ((w[1][0] - w[0][0]) / l, (w[1][2] - w[0][2]) / l);
        for _ in 0..(l * je) as usize + 1 {
            n = n.wrapping_add(1);
            let g = |k: u32| super::form::wuerfel(n, k);
            let m = super::form::mitte(w[0], w[1], g(1));
            let d = g(2) * core::f32::consts::TAU;
            let (c, i) = (0.5 * z.hoch.min(1.8) * landstrich::math::cos(d), 0.5 * z.hoch.min(1.8) * landstrich::math::sin(d));
            let q = 1.3 * (g(3) + g(4) - 1.0);
            let (x, y) = (m[0] - r.1 * q, m[2] + r.0 * q);
            bp.stab(GLATT, f, [x - c, m[1] + 0.03 + 0.10 * g(5), y - i], [x + c, m[1] + 0.03 + 0.10 * g(6), y + i], dick);
        }
        // (its wire, trodden down)
        if matches!(z.art, Zaunart::Maschen | Zaunart::Stacheldraht) {
            for k in 0..3 {
                let q = 0.35 * k as f32 - 0.3;
                bp.stab(GLATT, farben::STAHL, [w[0][0] - r.1 * q, w[0][1] + 0.05, w[0][2] + r.0 * q], [w[1][0] - r.1 * q, w[1][1] + 0.05, w[1][2] + r.0 * q], 0.018);
            }
        }
    }
}

/// a wall about a yard or a garden: bricks, or plaster that nobody has painted for years (never the white of a house's front: in the sun that is a line
/// one sees from everywhere)
fn gartenmauer(wurf: u32) -> (Stoff, Fach) {
    use landstrich::typen::Fassade;
    if wurf & 1 == 0 { (ZIEGEL, farben::wand(Fassade::Backstein, (wurf >> 2) as u8, 0)) } else { (PUTZ, farben::wand(Fassade::Putz, [13, 15, 13, 3, 13, 9][(wurf >> 2) as usize % 6], 1)) }
}

/// what is left of a wall a tank went through: its stones in a low heap along the line
pub fn truemmer(bp: &mut Bauplatz, z: &Zaun, p: &[V], stufe: Stufe, wurf: u32) {
    if !matches!(z.art, Zaunart::Mauer | Zaunart::Bruchsteinmauer) {
        return liegt(bp, z, p, stufe, wurf);
    }
    let (s, f) = match z.art {
        Zaunart::Mauer => gartenmauer(wurf),
        _ => (BRUCH, farben::wand(landstrich::typen::Fassade::Bruchstein, 4, wurf)),
    };
    let mut n = wurf;
    for w in p.windows(2) {
        let (a, b) = (w[0], w[1]);
        let l = wurzel((b[0] - a[0]) * (b[0] - a[0]) + (b[2] - a[2]) * (b[2] - a[2])).max(1e-4);
        let (u, q) = (((b[0] - a[0]) / l, (b[2] - a[2]) / l), ((b[2] - a[2]) / l, -(b[0] - a[0]) / l));
        // (from farther away the heap alone)
        bp.kasten(GLATT, Muster::Farbe(f), super::form::mitte(a, b, 0.5), u, q, [0.5 * l, 0.34], [-0.4, 0.12], false);
        if stufe != Stufe::Nah {
            continue;
        }
        for _ in 0..(l * 2.6 * z.hoch.min(2.2)) as usize {
            n = n.wrapping_add(1);
            let g = |k: u32| super::form::wuerfel(n, k);
            let (t, weit) = (g(1), 0.95 * (g(2) + g(3) - 1.0));
            let m = super::form::mitte(a, b, t);
            let d = g(4) * core::f32::consts::TAU;
            let (c, i) = (landstrich::math::cos(d), landstrich::math::sin(d));
            let gross = 0.09 + 0.17 * g(5) * g(6);
            // (the farther from the line, the lower)
            let hoch = 0.10 + (0.30 - 0.26 * weit.abs()).max(0.0) * g(7);
            bp.kasten(if gross > 0.15 { s } else { GLATT }, if gross > 0.15 && s != GLATT { Muster::Meter(f) } else { Muster::Farbe(f) }, [m[0] + q.0 * weit, m[1], m[2] + q.1 * weit], (c, i), (-i, c), [1.5 * gross, gross], [-0.1, hoch], false);
        }
    }
}

/// a builders' hoarding: panels of 3.5 m, each a frame of tubes with a mesh in it, their posts in feet of concrete
fn bauzaun(bp: &mut Bauplatz, p: &[V], h: f32) {
    let weg = |a: V, b: V| wurzel((b[0] - a[0]) * (b[0] - a[0]) + (b[2] - a[2]) * (b[2] - a[2]));
    for w in p.windows(2) {
        let (a, b) = (w[0], w[1]);
        let l = weg(a, b);
        if l < 0.4 {
            continue;
        }
        let zahl = (l / 3.5 + 0.7).max(1.0) as usize;
        let u = ((b[0] - a[0]) / l, (b[2] - a[2]) / l);
        for i in 0..zahl {
            let an = |t: f32, y: f32| { let m = super::form::mitte(a, b, (i as f32 + t) / zahl as f32); [m[0], m[1] + y, m[2]] };
            let e = 0.04 * zahl as f32 / l;
            let (x0, x1) = (e, 1.0 - e);
            blatt(bp, &[an(x0, 0.0), an(x1, 0.0)], 1, 1.6, 0.16, h - 0.03);
            for x in [x0, x1] {
                bp.rohr(GLATT, farben::STAHL_HELL, an(x, 0.02), an(x, h), [0.021, 0.021], 6);
            }
            for y in [0.15, 0.5 * h, h - 0.02] {
                bp.rohr(GLATT, farben::STAHL_HELL, an(x0, y), an(x1, y), [0.017, 0.017], 5);
            }
            // (one foot under two posts)
            bp.kasten(GLATT, Muster::Farbe(farben::BETON), an(0.0, 0.0), (-u.1, u.0), u, [0.36, 0.115], [-0.05, 0.13], false);
        }
        bp.kasten(GLATT, Muster::Farbe(farben::BETON), b, (-u.1, u.0), u, [0.36, 0.115], [-0.05, 0.13], false);
    }
}

/// `p`: its line on the ground in the Bauplatz, a point every few metres
pub fn zaun(bp: &mut Bauplatz, z: &Zaun, p: &[V], stufe: Stufe, wurf: u32) {
    if p.len() < 2 {
        return;
    }
    let nah = stufe == Stufe::Nah;
    let mu = |f: Fach| if nah { Muster::Meter(f) } else { Muster::Farbe(f) };
    let st = |s: Stoff| if nah { s } else { GLATT };
    let h = z.hoch;
    match z.art {
        Zaunart::Latten => {
            let f = if wurf & 1 == 0 { farben::HOLZ_GRAU } else { farben::HOLZ };
            blatt(bp, p, 0, 2.0, 0.06, h);
            pfosten(bp, p, f, 2.0, 0.09, h + 0.05);
        }
        Zaunart::Maschen => {
            blatt(bp, p, 1, 1.6, 0.04, h);
            pfosten(bp, p, farben::TUER_GRUEN, 2.5, 0.05, h + 0.05);
        }
        Zaunart::Bauzaun => bauzaun(bp, p, h),
        Zaunart::Stacheldraht => {
            blatt(bp, p, 1, 1.6, 0.04, h - 0.35);
            blatt(bp, p, 2, 1.6, h - 0.35, h + 0.05);
            pfosten(bp, p, farben::BETON, 2.5, 0.11, h + 0.05);
        }
        Zaunart::Gelaender => {
            blatt(bp, p, 3, 1.6, 0.05, h);
            pfosten(bp, p, farben::STAHL_DUNKEL, 3.2, 0.07, h + 0.03);
        }
        Zaunart::Weidezaun => {
            pfosten(bp, p, farben::HOLZ_GRAU, 3.5, 0.11, h);
            for w in p.windows(2) {
                for k in [0.45f32, 0.88] {
                    let e = |v: V| [v[0], v[1] + k * h, v[2]];
                    bp.stab(GLATT, farben::HOLZ_GRAU, e(w[0]), e(w[1]), 0.07);
                }
            }
        }
        Zaunart::Mauer => {
            let (s, f) = gartenmauer(wurf);
            let s = st(s);
            mauer(bp, p, s, mu(f), 0.13, 0.5, h - 0.09, nah.then_some((farben::STEIN, 0.06)));
        }
        Zaunart::Bruchsteinmauer => {
            let f = farben::wand(landstrich::typen::Fassade::Bruchstein, 4, wurf);
            let halb = (0.12 + 0.12 * h).min(0.55);
            mauer(bp, p, st(BRUCH), mu(f), halb, 0.6, h - if nah { 0.09 } else { 0.0 }, nah.then_some((farben::STEIN, 0.05)));
            // ---- where a churchyard's has its gate: a pillar at each end
            let (a, b) = (p[0], p[p.len() - 1]);
            if (1.3..1.7).contains(&h) && stufe != Stufe::Fern && (a[0] - b[0]).abs() + (a[2] - b[2]).abs() > 1.0 {
                for (v, w) in [(a, p[1]), (b, p[p.len() - 2])] {
                    let d = super::form::einheit([w[0] - v[0], 0.0, w[2] - v[2]]);
                    let (u, q) = ((d[0], d[2]), (-d[2], d[0]));
                    let k = halb + 0.12;
                    bp.kasten(st(BRUCH), mu(f), v, u, q, [k, k], [-0.6, h + 0.32], !nah);
                    if nah {
                        super::bogen::fiale(bp, [v[0], v[1] + h + 0.32, v[2]], u, k + 0.02, [0.10, 0.30], (super::stoffe::WERKSTEIN, Muster::Meter(farben::STEIN)), true);
                    }
                }
            }
        }
        Zaunart::Hecke => hecke(bp, p, h, nah),
        Zaunart::Freileitung => freileitung(bp, p, h, nah),
        Zaunart::Kaimauer => {
            // (a broad block, most of it out over the water: landstrich::kai)
            let [land, see] = landstrich::kai::BLOCK;
            let w = quer(p);
            let hinaus = |m: f32, y: f32| -> Vec<V> { p.iter().zip(&w).map(|(v, q)| [v[0] + q.0 * m, v[1] + y, v[2] + q.1 * m]).collect() };
            mauer(bp, &hinaus(0.5 * (see - land), 0.0), st(BRUCH), mu(farben::STEIN), 0.5 * (land + see), 4.5, 0.10, Some((farben::STEIN, 0.08)));
            if nah {
                kaileitern(bp, &hinaus(see + 0.05, 0.0), &w);
            }
            if nah && h > 1.0 {
                let q = hinaus(see - 0.25, 0.18);
                blatt(bp, &q, 3, 1.6, 0.0, 1.0);
                pfosten(bp, &q, farben::STAHL_DUNKEL, 3.2, 0.06, 1.02);
            }
        }
        Zaunart::Stadtmauer => {
            // ---- rubble a good metre thick, a breastwork with gaps, the walk behind it
            let f = farben::wand(landstrich::typen::Fassade::Bruchstein, 4, 1);
            mauer(bp, p, st(BRUCH), mu(f), 0.75, 1.2, h, None);
            if stufe == Stufe::Fern {
                return;
            }
            let q = quer(p);
            for i in 1..p.len() {
                let (a, b) = (p[i - 1], p[i]);
                let l = wurzel((b[0] - a[0]) * (b[0] - a[0]) + (b[2] - a[2]) * (b[2] - a[2]));
                let zahl = ((l / 2.2) as usize).max(1);
                let u = ((b[0] - a[0]) / l.max(1e-4), (b[2] - a[2]) / l.max(1e-4));
                for k in 0..zahl {
                    let m = super::form::mitte(a, b, (k as f32 + 0.5) / zahl as f32);
                    for s in [1.0f32, -1.0] {
                        let o = [m[0] + q[i].0 * 0.58 * s, m[1] + h, m[2] + q[i].1 * 0.58 * s];
                        bp.kasten(st(BRUCH), mu(f), o, u, q[i], [0.68, 0.17], [0.0, 1.0], false);
                    }
                }
            }
        }
    }
}

/// a hedge: a little broader at its foot, its top not quite even
fn hecke(bp: &mut Bauplatz, p: &[V], h: f32, nah: bool) {
    let q = quer(p);
    let mut weg = 0.0f32;
    let b = (0.22 + 0.14 * h).min(0.6);
    // (one skin: at each place five points across, from the ground over the top to the ground; its light goes round it)
    const RAND: [(f32, f32, f32); 5] = [(1.0, 0.0, 0.30), (0.8, 1.0, 0.75), (0.0, 1.0, 1.0), (-0.8, 1.0, 0.75), (-1.0, 0.0, 0.30)];
    let m = bp.netz(LAUBWERK);
    let ab = m.0.len() as u32;
    let mut ringe = 0u32;
    for i in 1..p.len() {
        let (a, e) = (p[i - 1], p[i]);
        let l = wurzel((e[0] - a[0]) * (e[0] - a[0]) + (e[2] - a[2]) * (e[2] - a[2]));
        let n = if nah { ((l / 1.4) as usize).max(1) } else { 1 };
        for k in usize::from(i > 1)..=n {
            let t = k as f32 / n as f32;
            let o = super::form::mitte(a, e, t);
            let v = (q[i - 1].0 + (q[i].0 - q[i - 1].0) * t, q[i - 1].1 + (q[i].1 - q[i - 1].1) * t);
            let u = weg + t * l;
            for (r, (x, y, auf)) in RAND.into_iter().enumerate() {
                let w = 0.06 * (super::form::wuerfel((u * 3.0) as u32, 8 + r as u32) - 0.5);
                let hoch = if r == 2 { h } else if y > 0.5 { h - 0.12 } else { -0.1 };
                m.0.push([o[0] + v.0 * (x * b + w), o[1] + hoch + w, o[2] + v.1 * (x * b + w)]);
                m.1.push(super::form::einheit([v.0 * x, auf, v.1 * x]));
                m.2.push([u / 2.0, [0.0, 0.5 * h, 0.5 * h + 0.5 * b, 0.5 * h + b, h + b][r]]);
            }
            ringe += 1;
        }
        weg += l;
    }
    for r in 1..ringe {
        for k in 0..4 {
            let (a, c) = (ab + 5 * (r - 1) + k, ab + 5 * r + k);
            // (seen from outside, whichever way the line runs)
            let (x, y, z) = (m.0[a as usize], m.0[c as usize], m.0[a as usize + 1]);
            let n = super::form::kreuz(super::form::minus(y, x), super::form::minus(z, x));
            let um = super::form::punkt(n, m.1[a as usize]) + super::form::punkt(n, m.1[a as usize + 1]) < 0.0;
            m.3.extend(if um { [a, a + 1, c, c, a + 1, c + 1] } else { [a, c, a + 1, a + 1, c, c + 1] });
        }
    }
    if !nah {
        // (farther off its ends are closed with the points that are there: three pixels of leaves)
        for (r, d) in [(ab, super::form::minus(p[0], p[1])), (ab + 5 * (ringe - 1), super::form::minus(p[p.len() - 1], p[p.len() - 2]))] {
            for (a, b, c) in [(0u32, 1u32, 2u32), (0, 2, 3), (0, 3, 4)] {
                let t = [a, b, c].map(|i| m.0[(r + i) as usize]);
                let n = super::form::kreuz(super::form::minus(t[1], t[0]), super::form::minus(t[2], t[0]));
                m.3.extend(if n[0] * d[0] + n[2] * d[2] < 0.0 { [r + a, r + c, r + b] } else { [r + a, r + b, r + c] });
            }
        }
        return;
    }
    for (v, w, q) in [(p[0], p[1], q[0]), (p[p.len() - 1], p[p.len() - 2], q[p.len() - 1])] {
        let d = super::form::einheit([v[0] - w[0], 0.0, v[2] - w[2]]);
        bp.flaeche(LAUBWERK, &[[v[0] - q.0 * b, v[1] - 0.1, v[2] - q.1 * b], [v[0] + q.0 * b, v[1] - 0.1, v[2] + q.1 * b], [v[0] + q.0 * 0.8 * b, v[1] + h - 0.1, v[2] + q.1 * 0.8 * b], [v[0] - q.0 * 0.8 * b, v[1] + h - 0.1, v[2] - q.1 * 0.8 * b]], d, &[[0.0, 0.0], [b, 0.0], [b, h / 2.0], [0.0, h / 2.0]]);
    }
}
