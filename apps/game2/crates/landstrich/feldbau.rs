//! How a field is worked: its rows run along its long side; before the ends they run into the tractor has gone along the edge, where it turns (the headland);
//! and there and between the rows are the lanes it takes again and again.  The land's map paints a field so (the game's karte/malen.rs), the plants near by
//! stand so (felder/beete.rs): both ask here.
//!
//!   beete    a field in its beds: the one between the headlands (as the field lies: seldom convex), then the headlands' (each convex)
//!   konvex   any outline in convex pieces

use crate::math::sqrt;
use crate::typen::{Frucht, P};
use crate::umriss;
use alloc::vec;
use alloc::vec::Vec;

/// how broad a headland is; how far from a field's edge the first lane's middle lies (half of what the sprayer reaches, m)
pub const VORGEWENDE: f32 = 13.2;
pub const GASSE_AB: f32 = 12.0;

/// a piece of a field whose rows run one way
#[derive(Clone, Debug)]
pub struct Beet {
    pub ecken: Vec<P>,
    pub hin: P,
    /// across its rows (z x' - x z' of a place with `hin` = (x', z')) there a lane's middle lies
    pub gasse: f32,
    pub kopf: bool,
}

/// a tractor drives over it again and again
pub fn befahren(f: Frucht) -> bool {
    f as usize <= Frucht::Rueben as usize || matches!(f, Frucht::Kartoffeln | Frucht::Sonnenblumen | Frucht::Stoppel | Frucht::Kohl)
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

fn weit(a: P, b: P) -> f32 {
    let d = minus(a, b);
    sqrt(mal(d, d))
}

/// how far across the rows a place lies
pub fn quer(hin: P, p: P) -> f32 {
    p.1 * hin.0 - p.0 * hin.1
}

struct Seite {
    a: P,
    b: P,
    r: P,
    /// (the line of its inner edge: kreuz(r, p) = c)
    c: f32,
    kopf: bool,
}

/// the field's beds (`e`: its corners from any place near it; `kopf`: it is worked as ploughland is).  The first is the one between the headlands
pub fn beete(e: &[P], hin: P, kopf: bool) -> Vec<Beet> {
    let mut ring = e.to_vec();
    if ring.len() > 2 && umriss::flaeche(&ring) < 0.0 {
        ring.reverse();
    }
    ring.dedup_by(|a, b| weit(*a, *b) < 0.05);
    let n = ring.len();
    // ---- the first lane beside the longest side the rows run along
    let mut lange = (0.0f32, 0.0f32);
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        let l = weit(a, b);
        if l > lange.0 && kreuz(minus(b, a), hin).abs() < 0.12 * l {
            lange = (l, 0.5 * (quer(hin, a) + quer(hin, b)) + if mal(minus(b, a), hin) > 0.0 { GASSE_AB } else { -GASSE_AB });
        }
    }
    let ganz = |ring: Vec<P>| vec![Beet { ecken: ring, hin, gasse: lange.1, kopf: false }];
    if n < 3 || !kopf {
        return ganz(ring);
    }
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for p in &ring {
        (lo, hi) = (lo.min(mal(*p, hin)), hi.max(mal(*p, hin)));
    }
    let flaeche = umriss::flaeche(&ring);
    if hi - lo < 95.0 || flaeche < 9_000.0 {
        return ganz(ring);
    }
    // ---- its sides: a bent one is one, and either all of it is a headland or none
    let turn = |i: usize| { let (v, m, w) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]); mal(minus(m, v), minus(w, m)) / (weit(v, m) * weit(m, w)).max(0.01) };
    let ecken: Vec<usize> = (0..n).filter(|&i| turn(i) < 0.82).collect();
    if ecken.is_empty() {
        return ganz(ring);
    }
    let mut seiten: Vec<Seite> = Vec::with_capacity(n);
    for (j, &von) in ecken.iter().enumerate() {
        let bis = ecken[(j + 1) % ecken.len()] + if j + 1 == ecken.len() { n } else { 0 };
        let (a, b) = (ring[von], ring[bis % n]);
        let l = weit(a, b);
        let quer = l > 12.0 && kreuz(minus(b, a), hin).abs() > 0.5 * l;
        for i in von..bis {
            let (a, b) = (ring[i % n], ring[(i + 1) % n]);
            let d = weit(a, b).max(0.01);
            let r = ((b.0 - a.0) / d, (b.1 - a.1) / d);
            seiten.push(Seite { a, b, r, c: kreuz(r, a) + if quer { VORGEWENDE } else { 0.0 }, kopf: quer });
        }
    }
    if !seiten.iter().any(|s| s.kopf) {
        return ganz(ring);
    }
    // ---- the inner edges meet; a side that the others leave no room for goes
    let mut da: Vec<usize> = (0..seiten.len()).collect();
    let innen = loop {
        if da.len() < 3 {
            return ganz(ring);
        }
        let k = da.len();
        let treff = |i: usize| -> P {
            let (s, t) = (&seiten[da[(i + k - 1) % k]], &seiten[da[i]]);
            let q = kreuz(s.r, t.r);
            if q.abs() > 0.03 {
                let (ns, nt) = ((-s.r.1, s.r.0), (-t.r.1, t.r.0));
                ((s.c * nt.1 - t.c * ns.1) / q, (t.c * ns.0 - s.c * nt.0) / q)
            } else {
                let d = t.c - kreuz(t.r, t.a);
                (t.a.0 - t.r.1 * d, t.a.1 + t.r.0 * d)
            }
        };
        let q: Vec<P> = (0..k).map(treff).collect();
        let Some((i, l)) = (0..k).map(|i| (i, mal(minus(q[(i + 1) % k], q[i]), seiten[da[i]].r))).min_by(|a, b| a.1.total_cmp(&b.1)) else { return ganz(ring) };
        if l < 0.2 {
            da.remove(i);
            continue;
        }
        break q;
    };
    if crate::geo::kreuzung(&innen).is_some() {
        return ganz(ring);
    }
    let mut out = vec![Beet { ecken: innen.clone(), hin, gasse: lange.1, kopf: false }];
    let k = da.len();
    let mut summe = umriss::flaeche(&innen);
    for (n, s) in seiten.iter().enumerate().filter(|s| s.1.kopf) {
        // (a side without an inner edge: a triangle up to where its neighbours meet)
        let i = da.partition_point(|m| *m < n);
        let (c, d) = if da.get(i) == Some(&n) { (innen[i], innen[(i + 1) % k]) } else { (innen[i % k], innen[i % k]) };
        let mut p = vec![s.a, s.b, d];
        if weit(c, d) > 0.05 {
            p.push(c);
        }
        let f = umriss::flaeche(&p);
        summe += f;
        if f < 0.0 {
            return ganz(ring);
        }
        if f > 0.5 {
            // (z x' - x z' grows to the left of its way as the ring runs: inwards)
            out.push(Beet { ecken: p, hin: s.r, gasse: quer(s.r, s.a) + GASSE_AB, kopf: true });
        }
    }
    // (what does not fill the field exactly is wrong somewhere: rather none)
    if (summe - flaeche).abs() > 0.004 * flaeche + 4.0 { ganz(ring) } else { out }
}

/// an outline in convex pieces of `zahl` corners at the most
pub fn konvex(e: &[P], zahl: usize) -> Vec<Vec<P>> {
    let mut ring = e.to_vec();
    if ring.len() < 3 {
        return Vec::new();
    }
    if umriss::flaeche(&ring) < 0.0 {
        ring.reverse();
    }
    let dreieck = |a: P, b: P, c: P| kreuz(minus(b, a), minus(c, b));
    // ---- triangles: ear by ear, the one that hangs on the shortest cut first
    let mut da: Vec<usize> = (0..ring.len()).collect();
    let mut teile: Vec<Vec<usize>> = Vec::new();
    while da.len() > 3 {
        let k = da.len();
        let mut best: Option<(f32, usize)> = None;
        for i in 0..k {
            let (v, m, w) = (da[(i + k - 1) % k], da[i], da[(i + 1) % k]);
            let (a, b, c) = (ring[v], ring[m], ring[w]);
            if dreieck(a, b, c) <= 0.0 || da.iter().any(|&q| q != v && q != m && q != w && dreieck(a, b, ring[q]) >= 0.0 && dreieck(b, c, ring[q]) >= 0.0 && dreieck(c, a, ring[q]) >= 0.0) {
                continue;
            }
            let l = weit(a, c);
            if best.is_none_or(|b| l < b.0) {
                best = Some((l, i));
            }
        }
        // (corners on one line are no ears: they go)
        let Some((_, i)) = best else {
            let i = (0..k).min_by(|&i, &j| { let f = |i: usize| dreieck(ring[da[(i + k - 1) % k]], ring[da[i]], ring[da[(i + 1) % k]]).abs(); f(i).total_cmp(&f(j)) }).unwrap_or(0);
            da.remove(i);
            continue;
        };
        teile.push(vec![da[(i + k - 1) % k], da[i], da[(i + 1) % k]]);
        da.remove(i);
    }
    teile.push(da);
    // ---- two that share a side become one where it stays convex
    let mut i = 0;
    while i < teile.len() {
        let mut neu = None;
        'suche: for j in i + 1..teile.len() {
            let (p, q) = (&teile[i], &teile[j]);
            if p.len() + q.len() - 2 > zahl {
                continue;
            }
            for a in 0..p.len() {
                let (u, v) = (p[a], p[(a + 1) % p.len()]);
                let Some(b) = (0..q.len()).find(|&b| q[b] == v && q[(b + 1) % q.len()] == u) else { continue };
                let r: Vec<usize> = (1..=p.len()).map(|k| p[(a + k) % p.len()]).chain((2..q.len()).map(|k| q[(b + k) % q.len()])).collect();
                let z = r.len();
                if (0..z).all(|k| dreieck(ring[r[k]], ring[r[(k + 1) % z]], ring[r[(k + 2) % z]]) > -0.02) {
                    neu = Some((j, r));
                    break 'suche;
                }
            }
        }
        match neu {
            Some((j, r)) => {
                teile[i] = r;
                teile.swap_remove(j);
            }
            None => i += 1,
        }
    }
    teile.into_iter().map(|t| t.into_iter().map(|i| ring[i]).collect::<Vec<P>>()).filter(|p| umriss::flaeche(p) > 0.5).collect()
}
