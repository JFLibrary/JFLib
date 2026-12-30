//! How a way bends, as a long lorry finds it: how tight each bend is, how far its hind wheels leave the carriageway there when he drives in his lane, and
//! whether the bend lies right behind a bridge's end or right before the rails.  A way goes on over a junction where no other street meets it.

use super::*;
use crate::typen::{Klasse, Gassenart};
use crate::{Landstrich, Werk};
use alloc::vec;

/// a lorry of ten metres: from its front axle to the middle of the hind ones, half as broad over its tyres
const RADSTAND: f32 = 5.2;
const HALB: f32 = 1.27;
/// a bend is measured over so many metres to both sides
const ARM: f32 = 7.0;
/// as long as he is: so far a way runs straight behind a bridge's end, before the rails
pub const WAGEN: f32 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bei {
    Nichts,
    /// its middle lies within a lorry's length of a bridge's end, of rails
    Bruecke,
    Bahn,
}

#[derive(Clone, Copy, Debug)]
pub struct Bogen {
    pub ort: P,
    /// its middle's radius, how much such a street's has to be at the least
    pub r: f32,
    pub soll: f32,
    pub bei: Bei,
    /// how far a wheel gets beside the carriageway
    pub neben: f32,
    pub oertlich: bool,
    pub klasse: Option<Klasse>,
    pub gasse: Option<Gassenart>,
    /// it is a corner of a street's middle that lies in a junction (two arms of a crossing's surface)
    pub ecke: bool,
}

/// the tightest bend a way of this kind has (its middle, m): a lorry keeps his lane in it
pub fn radius_soll(k: &Kante) -> f32 {
    match (k.klasse, k.gasse) {
        (Some(Klasse::Haupt), _) => 30.0,
        (Some(Klasse::Neben), _) => 20.0,
        (Some(_), _) => 12.0,
        (_, Some(Gassenart::Hauptstrasse | Gassenart::Allee)) => 18.0,
        (_, Some(Gassenart::Strasse)) => 14.0,
        _ => 9.0,
    }
}

/// a place on a chain of edges
#[derive(Clone, Copy)]
pub(super) struct Punkt {
    pub p: P,
    halb: f32,
    /// his lane's middle, to the right as the chain runs, and against it to the left
    pub spur: [f32; 2],
    pub kante: u32,
    /// how far to the nearest bridge's end, to the nearest rails (along it)
    zur: [f32; 2],
    ecke: bool,
}

/// the streets as they go on, each edge once
pub(super) fn ketten(w: &Wegenetz) -> Vec<Vec<(u32, bool)>> {
    let gut = |k: &Kante| k.strasse() && !matches!(k.art, Art::Autobahn | Art::Rampe | Art::Feldweg | Art::Waldweg);
    let weiter = |e: u32, vor: bool| -> Option<(u32, bool)> {
        let kn = w.knoten.get(w.kanten[e as usize].knoten[usize::from(vor)] as usize)?;
        let mut a = kn.arme.iter().filter(|a| w.kanten[a.kante as usize].strasse());
        let (Some(x), Some(y), None) = (a.next(), a.next(), a.next()) else { return None };
        let z = if x.kante == e && x.hinten == vor { y } else { x };
        (z.kante != e && gut(&w.kanten[z.kante as usize])).then_some((z.kante, !z.hinten))
    };
    let mut da = vec![false; w.kanten.len()];
    let mut out = Vec::new();
    for i in 0..w.kanten.len() as u32 {
        if da[i as usize] || !gut(&w.kanten[i as usize]) {
            continue;
        }
        // (back to where it begins)
        let (mut e, mut n) = ((i, false), 0);
        while let Some(x) = weiter(e.0, e.1) {
            if x.0 == i || n > 400 {
                break;
            }
            (e, n) = (x, n + 1);
        }
        let mut v = vec![(e.0, !e.1)];
        da[e.0 as usize] = true;
        while let Some(x) = weiter(v[v.len() - 1].0, v[v.len() - 1].1).filter(|x| !da[x.0 as usize]) {
            da[x.0 as usize] = true;
            v.push(x);
        }
        out.push(v);
    }
    out
}

/// a chain's points, one each metre, about the first edge's origin
pub(super) fn linie(w: &Wegenetz, kette: &[(u32, bool)]) -> (P, Vec<Punkt>) {
    let um = w.kanten[kette[0].0 as usize].um;
    let mut v: Vec<Punkt> = Vec::new();
    for (j, &(e, vor)) in kette.iter().enumerate() {
        let k = &w.kanten[e as usize];
        let lang = k.lang();
        let z = lang as usize + 1;
        let d = minus(k.um, um);
        let enden: Vec<f32> = k.hoch.iter().filter(|h| !k.unter.iter().any(|u| u[0] < h[1] && u[1] > h[0])).flatten().copied().collect();
        for i in usize::from(j > 0)..=z {
            let t = lang * i as f32 / z as f32;
            let s = if vor { t } else { lang - t };
            let nah = |v: &mut dyn Iterator<Item = f32>| v.map(|x| (x - s).abs()).fold(f32::MAX, f32::min);
            let kn = |e: usize| k.knoten[e] != KEINER && w.knoten[k.knoten[e] as usize].zahl > 0;
            v.push(Punkt {
                p: plus(k.ort(s, 0.0), d),
                halb: k.breite(s)[0],
                spur: [k.spur(s, vor), k.spur(s, !vor)],
                kante: e,
                zur: [nah(&mut enden.iter().copied()), nah(&mut k.bahn.iter().map(|b| b.s))],
                ecke: s < k.ab[0] && kn(0) || s > lang - k.ab[1] && kn(1),
            });
        }
    }
    (um, v)
}

/// every bend tighter than its street should have, and every one in which a wheel leaves the carriageway by more than `rand`
pub fn boegen(l: &Landstrich, rand: f32, werk: &Werk) -> Vec<Bogen> {
    let w = &l.wege;
    let ketten = ketten(w);
    werk.alle(ketten.len(), &|n| {
        let (um, v) = linie(w, &ketten[n]);
        let m = v.len();
        if m < 2 * ARM as usize + 2 {
            return Vec::new();
        }
        // ---- his hind wheels, both ways
        let mut neben = vec![0.0f32; m];
        let linie = |a: usize, b: usize, p: P| (a.max(1)..b.min(m)).map(|i| lot(p, v[i - 1].p, v[i].p).0).fold(f32::MAX, f32::min);
        for r in 0..2 {
            let an = |i: usize| if r == 0 { i } else { m - 1 - i };
            let vorn = |i: usize| {
                let i = an(i);
                let d = einheit(minus(v[(i + 1).min(m - 1)].p, v[i.saturating_sub(1)].p));
                hin(v[i].p, innen(d), if r == 0 { v[i].spur[0] } else { -v[i].spur[1] })
            };
            let mut h = hin(vorn(0), einheit(minus(vorn(1), vorn(0))), -RADSTAND);
            for i in 1..m {
                let f = vorn(i);
                let d = minus(f, h);
                let u = einheit(d);
                h = hin(h, u, laenge(d) - RADSTAND);
                let j = an(i.saturating_sub(RADSTAND as usize));
                for q in [-HALB, HALB] {
                    let ab = sqrt_fast(linie(j.saturating_sub(9), j + 10, hin(h, innen(u), q))) - v[j].halb;
                    neben[j] = neben[j].max(ab);
                }
            }
        }
        // ---- its bends
        let mut out: Vec<Bogen> = Vec::new();
        let mut letzter: Option<usize> = None;
        let a = ARM as usize;
        for i in a..m - a {
            let (d, e) = (minus(v[i].p, v[i - a].p), minus(v[i + a].p, v[i].p));
            let r = ARM / crate::math::atan2(kreuz(d, e), skalar(d, e)).abs().max(1e-3);
            let k = &w.kanten[v[i].kante as usize];
            let soll = radius_soll(k);
            if r >= soll && neben[i] < rand {
                continue;
            }
            // (its beginning, its end: where the way runs straight again)
            let nah = |q: usize| (i.saturating_sub(4)..=(i + 4).min(m - 1)).map(|j| v[j].zur[q]).fold(f32::MAX, f32::min);
            let b = Bogen { ort: plus(v[i].p, um), r, soll, bei: if nah(1) < WAGEN { Bei::Bahn } else if nah(0) < WAGEN { Bei::Bruecke } else { Bei::Nichts }, neben: neben[i], oertlich: k.ort != KEINER, klasse: k.klasse, gasse: k.gasse, ecke: v[i].ecke };
            match letzter {
                Some(q) if i - q < 12 => {
                    let n = out.len() - 1;
                    let o = &mut out[n];
                    let (bei, neben) = (if o.bei == Bei::Nichts { b.bei } else { o.bei }, o.neben.max(b.neben));
                    if b.r / b.soll < o.r / o.soll {
                        *o = b;
                    }
                    (o.bei, o.neben) = (bei, neben);
                }
                _ => out.push(b),
            }
            letzter = Some(i);
        }
        out
    }).into_iter().flatten().collect()
}
