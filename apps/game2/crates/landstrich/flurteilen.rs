//! A piece of open land becomes fields.  It is cut again and again, each cut from one of its sides across to another: square to what it begins and ends at,
//! as the longest sides lie, so that what is left on both sides is a block a tractor likes: broad, with right angles, a way along it.  The great cuts are
//! tracks.  What no plough can turn in, the tip between two roads that meet at a sharp angle, a strip beside a brook, is cut off and is no field.

use crate::flurnetz::{Eck, Mark, Rand};
use crate::math::sqrt;
use crate::noise::{hash2, sqrt_fast, unit};
use crate::rng::Rng;
use crate::typen::P;
use alloc::vec::Vec;

/// what a piece of land shall become
#[derive(Clone, Copy, Debug)]
pub(crate) struct Wunsch {
    /// so large a field is there (m2)
    pub ziel: f32,
    /// from so large a piece on a cut is a track (m2)
    pub weg_ab: f32,
    /// the share of its borders that are a strip of grass or a hedge
    pub rain: f32,
    /// the way the land lies
    pub achse: P,
}

/// a field, or what is left over
pub(crate) struct Teil {
    pub ecken: Vec<Eck>,
    pub wurf: u32,
    pub rest: bool,
}

#[derive(Default)]
pub(crate) struct Ergebnis {
    pub teile: Vec<Teil>,
    pub wege: Vec<(P, P)>,
}

/// narrower than this no field is (m), smaller neither (m2)
pub(crate) const SCHMAL: f32 = 46.0;
pub(crate) const KLEIN: f32 = 6000.0;

fn weit(a: P, b: P) -> f32 {
    sqrt_fast((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1))
}

fn minus(a: P, b: P) -> P {
    (a.0 - b.0, a.1 - b.1)
}

fn kreuz(a: P, b: P) -> f32 {
    a.0 * b.1 - a.1 * b.0
}

fn mal(a: P, b: P) -> f32 {
    a.0 * b.0 + a.1 * b.1
}

fn richtung(a: P, b: P) -> P {
    let l = weit(a, b).max(1e-4);
    ((b.0 - a.0) / l, (b.1 - a.1) / l)
}

pub(crate) fn flaeche(p: &[Eck]) -> f32 {
    (0..p.len()).map(|i| kreuz(p[i].p, p[(i + 1) % p.len()].p)).sum::<f32>() * 0.5
}

/// the narrowest rectangle about it with a side along one of these ways: how long, how broad, the way of its length
pub(crate) fn rechteck(p: &[Eck], wege: &[P]) -> (f32, f32, P) {
    let mut best = (f32::MAX, 1.0, 1.0, (1.0, 0.0));
    for &r in wege {
        let (mut u, mut v) = ((f32::MAX, f32::MIN), (f32::MAX, f32::MIN));
        for e in p {
            let (a, b) = (mal(e.p, r), kreuz(r, e.p));
            u = (u.0.min(a), u.1.max(a));
            v = (v.0.min(b), v.1.max(b));
        }
        let (a, b) = (u.1 - u.0, v.1 - v.0);
        if a * b < best.0 {
            best = if a >= b { (a * b, a, b, r) } else { (a * b, b, a, (-r.1, r.0)) };
        }
    }
    (best.1, best.2, best.3)
}

/// the ways its longest sides run (what bends a little counts as one side)
pub(crate) fn hauptwege(p: &[Eck], achse: P) -> Vec<P> {
    let n = p.len();
    let mut s: Vec<(f32, P)> = (0..n).map(|i| { let (a, b) = (p[i].p, p[(i + 1) % n].p); (weit(a, b), richtung(a, b)) }).collect();
    s.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
    let mut out: Vec<P> = Vec::with_capacity(5);
    for (l, r) in s {
        if out.len() >= 4 || l < 25.0 {
            break;
        }
        // (one that lies like another, or square to it, says nothing new)
        if out.iter().all(|q| kreuz(*q, r).abs() > 0.05 && mal(*q, r).abs() > 0.05) {
            out.push(r);
        }
    }
    out.push(achse);
    out
}

/// corners less than a step from the line between their neighbours go, where the side stays what it is
fn schlichten(p: &mut Vec<Eck>, tol: f32) {
    // (points that are one)
    let mut i = 0;
    while p.len() > 3 && i < p.len() {
        let k = (i + 1) % p.len();
        if weit(p[i].p, p[k].p) < 1.0 { p.remove(i); } else { i += 1; }
    }
    loop {
        let n = p.len();
        if n < 4 {
            return;
        }
        let mut best = (tol * tol, usize::MAX);
        for i in 0..n {
            let (a, c) = (p[(i + n - 1) % n], p[(i + 1) % n]);
            if a.mark != p[i].mark {
                continue;
            }
            let d = crate::lot(p[i].p.0, p[i].p.1, a.p.0, a.p.1, c.p.0, c.p.1)[0];
            if d < best.0 {
                best = (d, i);
            }
        }
        if best.1 == usize::MAX {
            return;
        }
        p.remove(best.1);
    }
}

/// from a place on side i inwards: the first side it meets, how far along that, how far away
fn strahl(p: &[Eck], i: usize, o: P, r: P) -> Option<(usize, f32, f32)> {
    let mut best: Option<(usize, f32, f32)> = None;
    for k in 0..p.len() {
        if k == i {
            continue;
        }
        let (a, b) = (minus(p[k].p, o), minus(p[(k + 1) % p.len()].p, o));
        let (ka, kb) = (kreuz(r, a), kreuz(r, b));
        if (ka > 0.0) == (kb > 0.0) {
            continue;
        }
        let t = ka / (ka - kb);
        let u = mal(r, a) + (mal(r, b) - mal(r, a)) * t;
        if u > 0.3 && best.is_none_or(|q| u < q.2) {
            best = Some((k, t, u));
        }
    }
    best
}

fn auf(p: &[Eck], i: usize, t: f32) -> P {
    let (a, b) = (p[i].p, p[(i + 1) % p.len()].p);
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

/// cut from a place on side i to one on side k: what lies to the left of the way there, what to the right
fn spalten(p: &[Eck], (i, s): (usize, f32), (k, t): (usize, f32), mark: Mark) -> [Vec<Eck>; 2] {
    let n = p.len();
    let (a, b) = (auf(p, i, s), auf(p, k, t));
    let halb = |von: P, i: usize, k: usize, bis: P| {
        let mut out = Vec::with_capacity(n + 2);
        out.push(Eck { p: von, mark: p[i].mark, knoten: false });
        let mut j = (i + 1) % n;
        loop {
            out.push(p[j]);
            if j == k {
                break;
            }
            j = (j + 1) % n;
        }
        out.push(Eck { p: bis, mark, knoten: false });
        out
    };
    // (the last corner's side leads back to the first: the cut)
    [halb(a, i, k, b), halb(b, k, i, a)]
}

fn zugang(p: &[Eck]) -> f32 {
    (0..p.len()).filter(|i| p[*i].mark.zugang()).map(|i| weit(p[i].p, p[(i + 1) % p.len()].p)).sum()
}

/// how badly a piece is formed: its shape, how far it is too small, too narrow
fn form(p: &[Eck], ziel: f32, wege: &[P]) -> f32 {
    let a = flaeche(p);
    let (lang, breit, _) = rechteck(p, wege);
    let voll = a / (lang * breit).max(1.0);
    let schlank = lang / breit.max(1.0);
    let mittel = a / lang.max(1.0);
    // (what will be cut again may still be long)
    let nah = (1.5 - 0.22 * a / ziel).clamp(0.25, 1.0);
    let x = (schlank - 1.9).max(0.0);
    let mut s = nah * if x < 3.0 { 0.55 * x } else { 1.65 + 0.22 * (x - 3.0).min(14.0) } + (1.2 + nah) * (1.0 - voll);
    if mittel < 82.0 {
        s += (82.0 - mittel) / 22.0;
    }
    if a < 0.62 * ziel {
        s += 3.0 * (0.62 - a / ziel);
    }
    if a < 1.6 * KLEIN {
        s += 1.5;
    }
    s
}

struct Schnitt {
    wert: f32,
    von: (usize, f32),
    bis: (usize, f32),
    /// how square it stands on the worse of its ends (a sine)
    steht: f32,
    /// one of its ends is on a way
    am_weg: bool,
    /// the pieces to both sides: is a way beside them
    hat: [bool; 2],
}

/// the best cut across a piece (`eng`: no end of it may stand less square than that)
fn bester(p: &[Eck], w: &Wunsch, ansatz: &[P], wurf: u32, eng: f32) -> Option<Schnitt> {
    let n = p.len();
    let a = flaeche(p);
    let wege = hauptwege(p, w.achse);
    let umfang: f32 = (0..n).map(|i| weit(p[i].p, p[(i + 1) % n].p)).sum();
    let je = (umfang / 64.0).clamp(12.0, 90.0);
    let hat_weg = zugang(p) > 14.0;
    let mut best: Option<Schnitt> = None;
    let mut pruefen = |i: usize, s: f32, nr: i32| {
        let o = auf(p, i, s);
        let r = richtung(p[i].p, p[(i + 1) % n].p);
        let innen = (-r.1, r.0);
        // ---- square to the side, or as the longest sides lie
        for (q, h) in core::iter::once(innen).chain(wege.iter().flat_map(|q| [*q, (-q.1, q.0)])).enumerate() {
            let h = if mal(h, innen) < 0.0 { (-h.0, -h.1) } else { h };
            let sa = mal(h, innen);
            if sa < eng || q > 0 && sa > 0.9998 {
                continue;
            }
            let Some((k, t, lang)) = strahl(p, i, o, h) else { continue };
            // (each cut is found from both its ends: once is enough where both are as square)
            let e = richtung(p[k].p, p[(k + 1) % n].p);
            let sb = kreuz(e, h).abs();
            if sb < eng || lang < SCHMAL {
                continue;
            }
            // (not a step beside a corner: there it would have to begin in it)
            let z = auf(p, k, t);
            let ecke = |j: usize, t: f32| { let l = weit(p[j].p, p[(j + 1) % n].p); let knick = |a: usize| { let (u, v) = (richtung(p[(a + n - 1) % n].p, p[a].p), richtung(p[a].p, p[(a + 1) % n].p)); mal(u, v) < 0.9 }; t * l < 11.0 && knick(j) || (1.0 - t) * l < 11.0 && knick((j + 1) % n) };
            if ecke(i, s) || ecke(k, t) {
                continue;
            }
            let [x, y] = spalten(p, (i, s), (k, t), Mark::neu(Rand::Grenze, 0.0));
            let (ax, ay) = (flaeche(&x), flaeche(&y));
            if ax < KLEIN || ay < KLEIN {
                continue;
            }
            let (fx, fy) = (form(&x, w.ziel, &wege), form(&y, w.ziel, &wege));
            let mut wert = 0.7 * fx.max(fy) + 0.3 * (fx + fy);
            // (in halves, or so that a whole number of fields lies to each side)
            let teil = ax.min(ay) / a;
            wert += 0.9 * (0.5 - teil);
            wert += 4.6 * ((1.0 - sa) + (1.0 - sb)) + 0.30 * lang / sqrt(a);
            // (fields lie side by side: as the longest side does, as the land does.  A few degrees beside it make a wedge)
            let schief = |q: P| 2.0 * mal(q, h).abs() * kreuz(q, h).abs();
            wert += 0.60 * schief(wege[0]) + 0.25 * schief(w.achse);
            let hat = [zugang(&x) > 14.0, zugang(&y) > 14.0];
            let am_weg = p[i].mark.zugang() || p[k].mark.zugang();
            if hat_weg && !(hat[0] && hat[1]) {
                wert += if am_weg { 0.28 } else { 1.6 };
            }
            // (a way goes on where another one ends, or well beside it)
            for q in ansatz {
                let d = weit(*q, o).min(weit(*q, z));
                if d < 2.0 { wert -= 0.30 } else if d < 34.0 { wert += 0.35 }
            }
            wert += 0.16 * unit(hash2(nr, q as i32, wurf), 1);
            if best.as_ref().is_none_or(|b| wert < b.wert) {
                best = Some(Schnitt { wert, von: (i, s), bis: (k, t), steht: sa.min(sb), am_weg, hat });
            }
        }
    };
    // ---- from places all round it
    let mut nr = 0;
    for i in 0..n {
        let l = weit(p[i].p, p[(i + 1) % n].p);
        let zahl = (l / je) as i32 + 1;
        for j in 0..zahl {
            nr += 1;
            pruefen(i, (j as f32 + 0.5) / zahl as f32, nr);
        }
    }
    // ---- from where other ways meet it
    for q in ansatz {
        for i in 0..n {
            let (a, b) = (p[i].p, p[(i + 1) % n].p);
            let d = crate::lot(q.0, q.1, a.0, a.1, b.0, b.1);
            if d[0] < 0.5 && d[1] > 0.001 && d[1] < 0.999 {
                nr += 1;
                pruefen(i, d[1], nr);
            }
        }
    }
    best
}

/// the tips where two sides meet at a sharp angle, as far as the land there is too narrow for a plough: cut off
fn spitzen(mut p: Vec<Eck>, reste: &mut Vec<Vec<Eck>>) -> Vec<Eck> {
    for _ in 0..4 {
        let n = p.len();
        let mut wo = None;
        for i in 0..n {
            let (a, o, b) = (p[(i + n - 1) % n].p, p[i].p, p[(i + 1) % n].p);
            // (what bends once more within some steps is no corner of its own: the way of its sides some 30 m on)
            let hin = |mut k: usize, vor: bool| { let mut l = 0.0; for _ in 0..n { let m = if vor { (k + 1) % n } else { (k + n - 1) % n }; l += weit(p[k].p, p[m].p); k = m; if l > 30.0 { break; } } p[k].p };
            let _ = (a, b);
            let (u, v) = (richtung(o, hin(i, false)), richtung(o, hin(i, true)));
            // (inside: from the way on turning to the way back)
            let (c, s) = (mal(u, v), kreuz(v, u));
            if s > 0.0 && c > 0.545 {
                let halb = sqrt((0.5 * (1.0 - c)).max(1e-4));
                wo = Some((i, u, v, 0.5 * SCHMAL / halb));
                break;
            }
        }
        let Some((i, u, v, d)) = wo else { break };
        // ---- where the sides are SCHMAL apart: across there
        let o = p[i].p;
        let mitte = { let m = (u.0 + v.0, u.1 + v.1); let l = sqrt(mal(m, m)).max(1e-4); (m.0 / l, m.1 / l) };
        let tief = d * mal(v, mitte);
        // (the first places from the corner on both ways that lie so deep)
        let suche = |vor: bool| {
            let mut k = i;
            for _ in 0..n {
                let m = if vor { (k + 1) % n } else { (k + n - 1) % n };
                let (x, y) = (mal(minus(p[k].p, o), mitte), mal(minus(p[m].p, o), mitte));
                if x <= tief && y > tief {
                    let t = (tief - x) / (y - x);
                    return Some(if vor { (k, t) } else { (m, 1.0 - t) });
                }
                k = m;
            }
            None
        };
        let (Some(nach), Some(vor)) = (suche(true), suche(false)) else {
            // (all of it is that narrow)
            reste.push(core::mem::take(&mut p));
            return p;
        };
        if nach.0 == vor.0 {
            break;
        }
        let [rest, feld] = {
            let mark = Mark::neu(Rand::Grenze, crate::flur::GRENZE_AB);
            // (from `vor` round the corner to `nach`, and the other way)
            spalten(&p, vor, nach, mark)
        };
        reste.push(rest);
        p = feld;
        if p.len() < 3 {
            break;
        }
    }
    p
}

/// `p`: a piece of open land, positive; `ansatz`: where other ways meet its sides
pub(crate) fn teilen(mut p: Vec<Eck>, mut ansatz: Vec<P>, samen: u32, wunsch: &dyn Fn(P) -> Wunsch) -> Ergebnis {
    let mut out = Ergebnis::default();
    schlichten(&mut p, 0.9);
    let mut wuerfel = Rng::new(samen as u64 ^ 0x6F1A_0C55);
    let mut stapel: Vec<Vec<Eck>> = Vec::new();
    stapel.push(p);
    let mut felder: Vec<Vec<Eck>> = Vec::new();
    while let Some(p) = stapel.pop() {
        let a = flaeche(&p);
        if p.len() < 3 || a < 60.0 {
            continue;
        }
        let m = p.iter().fold((0.0, 0.0), |s, e| (s.0 + e.p.0 / p.len() as f32, s.1 + e.p.1 / p.len() as f32));
        let mut w = wunsch(m);
        // (no two are of one size: most a little under what is usual, a few much larger)
        let v = wuerfel.next_f32();
        w.ziel *= 0.66 + 0.55 * v + 0.85 * v * v * v * v;
        let wege = hauptwege(&p, w.achse);
        let (lang, breit, _) = rechteck(&p, &wege);
        let schlank = lang / breit.max(1.0);
        let voll = a / (lang * breit).max(1.0);
        if a < 2.0 * KLEIN || a <= 1.35 * w.ziel && (schlank < 2.5 && voll > 0.72 || a < 0.8 * w.ziel && schlank < 3.0) {
            felder.push(p);
            continue;
        }
        let wurf = (wuerfel.next_u64() >> 17) as u32;
        let schnitt = bester(&p, &w, &ansatz, wurf, 0.90).or_else(|| bester(&p, &w, &ansatz, wurf, 0.79));
        let vorher = form(&p, w.ziel, &wege);
        // (one that makes it no better is none, unless the piece is far too large)
        let Some(s) = schnitt.filter(|s| a > 2.4 * w.ziel || s.wert < vorher + 0.75) else {
            felder.push(p);
            continue;
        };
        let hat_weg = zugang(&p) > 14.0;
        let weg = (a > w.weg_ab || hat_weg && !(s.hat[0] && s.hat[1])) && (s.am_weg || !hat_weg);
        let mark = if weg {
            Mark::neu(Rand::Feldweg, crate::flur::WEG_AB)
        } else if wuerfel.chance(w.rain) {
            Mark::neu(Rand::Rain, crate::flur::RAIN_AB)
        } else {
            Mark::neu(Rand::Grenze, crate::flur::GRENZE_AB)
        };
        let (von, bis) = (auf(&p, s.von.0, s.von.1), auf(&p, s.bis.0, s.bis.1));
        let _ = s.steht;
        if weg {
            out.wege.push((von, bis));
        }
        ansatz.push(von);
        ansatz.push(bis);
        for mut t in spalten(&p, s.von, s.bis, mark) {
            schlichten(&mut t, 0.35);
            stapel.push(t);
        }
    }
    // ---- what a plough cannot turn in is no field
    for p in felder {
        let mut reste = Vec::new();
        let p = spitzen(p, &mut reste);
        if p.len() >= 3 {
            let a = flaeche(&p);
            let (lang, breit, _) = rechteck(&p, &hauptwege(&p, (1.0, 0.0)));
            let rest = a < KLEIN || a / lang.max(1.0) < SCHMAL || breit < SCHMAL + 6.0;
            out.teile.push(Teil { ecken: p, wurf: (wuerfel.next_u64() >> 9) as u32, rest });
        }
        out.teile.extend(reste.into_iter().filter(|r| r.len() >= 3).map(|r| Teil { ecken: r, wurf: (wuerfel.next_u64() >> 9) as u32, rest: true }));
    }
    out
}

/// a piece without the ground its sides keep for themselves (a road's verge, half a track, a furrow): what is ploughed.  None if hardly anything is left
pub(crate) fn einruecken(p: &[Eck]) -> Option<Vec<P>> {
    let mut p = p.to_vec();
    schlichten(&mut p, 0.4);
    let vorher = flaeche(&p);
    // (a side: the way it runs, how far from the origin the line lies that its field ends at, its first corner)
    let n = p.len();
    let mut s: Vec<(P, f32, P)> = (0..n).map(|i| { let r = richtung(p[i].p, p[(i + 1) % n].p); (r, kreuz(r, p[i].p) + p[i].mark.ab(), p[i].p) }).collect();
    loop {
        let n = s.len();
        if n < 3 {
            return None;
        }
        // ---- each corner: where a side's line meets the one before it
        let ecke = |a: &(P, f32, P), b: &(P, f32, P)| -> [P; 2] {
            let k = kreuz(a.0, b.0);
            // (n . q = c with n = (-r.1, r.0))
            if k.abs() > 0.06 {
                let (na, nb) = ((-a.0.1, a.0.0), (-b.0.1, b.0.0));
                let q = ((a.1 * nb.1 - b.1 * na.1) / k, (b.1 * na.0 - a.1 * nb.0) / k);
                [q, q]
            } else {
                // (one goes on as the other, a step beside it)
                let zu = |t: &(P, f32, P)| { let d = t.1 - kreuz(t.0, b.2); (b.2.0 - t.0.1 * d, b.2.1 + t.0.0 * d) };
                [zu(a), zu(b)]
            }
        };
        let e: Vec<[P; 2]> = (0..n).map(|i| ecke(&s[(i + n - 1) % n], &s[i])).collect();
        // (a side the others have swallowed: the one that runs backwards most goes, then once more)
        let (i, l) = (0..n).map(|i| (i, mal(minus(e[(i + 1) % n][0], e[i][1]), s[i].0))).min_by(|a, b| a.1.total_cmp(&b.1))?;
        if l < 0.5 {
            s.remove(i);
            continue;
        }
        let mut out: Vec<P> = Vec::with_capacity(n + 4);
        for q in e {
            for q in q {
                if out.last().is_none_or(|o| weit(*o, q) > 1.2) {
                    out.push(q);
                }
            }
        }
        while out.len() > 3 && weit(out[0], out[out.len() - 1]) < 1.2 {
            out.pop();
        }
        let out = crate::geo::einfach(out);
        if out.len() < 3 {
            return None;
        }
        let a = crate::umriss::flaeche(&out);
        // (a tip drawn out far beyond the piece: sides that hardly meet)
        let k = p.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |k, q| [k[0].min(q.p.0), k[1].min(q.p.1), k[2].max(q.p.0), k[3].max(q.p.1)]);
        let drin = out.iter().all(|q| q.0 > k[0] - 1.0 && q.1 > k[1] - 1.0 && q.0 < k[2] + 1.0 && q.1 < k[3] + 1.0);
        return (out.len() >= 3 && a > 250.0 && a < vorher + 1.0 && drin).then_some(out);
    }
}
