//! The standing waters of places: what a plan lays as a pond, a moat, a basin becomes a water of the land (wasser::Wasser::seen) with a bed, a level and a
//! shore, so that it is drawn, waded through and swum in as any lake.  Grounds that share an edge are one water: the pieces of a moat close to a ring round
//! an island.  The ground Grund::Teich stays in the place's list for those who ask what a ground is; nothing is painted of it.

use crate::flusslauf::{weit, P};
use crate::form::{genau, Feld};
use crate::noise::{grad, sqrt_fast};
use crate::orte::Ort;
use crate::seen::{richten, See, Seeart};
use crate::typen::{Grund, Ortstyp, Zaunart};
use crate::umriss::{flaeche, innen, ring_runden};
use crate::wasser::Wasser;
use crate::Landstrich;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// no pond where the ground about it falls by more (m): it would lie in a pit
pub const HUB: f32 = 7.0;
/// from the middle of a basin's kerb to its water (m)
const KERB: f32 = 0.42;
/// so far from a water of the land at least (m)
const FERN: f32 = 8.0;

/// the ponds, moats, basins of all places are waters of the land from here on
pub fn anlegen(w: &mut Wasser, orte: &mut [Ort], feld: &Feld, salz: u32) {
    let mut neu: Vec<See> = Vec::new();
    for o in orte.iter_mut() {
        let teiche: Vec<usize> = (0..o.bestand.flaechen.len()).filter(|&i| o.bestand.flaechen[i].art == Grund::Teich && o.bestand.flaechen[i].ecken.len() > 2).collect();
        if teiche.is_empty() {
            continue;
        }
        let ganz: Vec<Vec<P>> = teiche.iter().map(|&i| o.bestand.flaechen[i].ecken.clone()).collect();
        for (rand, inseln) in zusammen(&ganz) {
            let nr = teiche.iter().zip(&ganz).filter(|g| g.1.iter().any(|p| rand.contains(p))).map(|g| *g.0).collect::<Vec<_>>();
            let kante = o.bestand.zaeune.iter().any(|z| z.art == Zaunart::Mauer && z.hoch < 0.6 && z.punkte.len() > 3 && rand.iter().any(|p| weit(z.punkte[0], *p) < 0.6));
            let s = salz ^ (neu.len() as u32).wrapping_mul(0x9E37) ^ 0x7E1C;
            let auf = |r: Vec<P>| -> Vec<P> { r.into_iter().map(|p| (p.0 + o.x, p.1 + o.z)).collect() };
            let m2 = flaeche(&rand).abs() - inseln.iter().map(|i| flaeche(i).abs()).sum::<f32>();
            // (a long band keeps the lines it was dug along; a pond goes in and out)
            let um: f32 = (0..rand.len()).map(|i| weit(rand[i], rand[(i + 1) % rand.len()])).sum();
            // (the shortest piece of a fortress's moat is six times as long as it is broad)
            let band = !inseln.is_empty() || um * um > if o.bestand.typ == Some(Ortstyp::Festungsstadt) { 24.0 } else { 45.0 } * m2;
            let (rand, inseln) = (auf(rand), inseln.into_iter().map(auf).collect::<Vec<_>>());
            // (a basin's water ends at its kerb's inner side)
            let form = |r: &[P]| if kante { enger(r, KERB) } else { ufer(r, m2, band, s) };
            let (mut rand, inseln) = (form(&rand), inseln.iter().map(|i| form(i)).collect::<Vec<_>>());
            // (on a slope a smaller one, about its middle)
            if !band && !kante {
                let m = tiefster(&rand, &inseln);
                let mut mass = 1.0f32;
                for _ in 0..3 {
                    let h = rand.iter().map(|p| genau(feld, p.0, p.1, salz)).fold([f32::MAX, f32::MIN], |h, y| [h[0].min(y), h[1].max(y)]);
                    if h[1] - h[0] > 0.7 * HUB {
                        rand.iter_mut().for_each(|p| *p = (m.0 + 0.78 * (p.0 - m.0), m.1 + 0.78 * (p.1 - m.1)));
                        mass *= 0.78;
                    }
                }
                let m = (m.0 - o.x, m.1 - o.z);
                for &i in nr.iter().filter(|_| mass < 1.0) {
                    o.bestand.flaechen[i].ecken.iter_mut().for_each(|p| *p = (m.0 + mass * (p.0 - m.0), m.1 + mass * (p.1 - m.1)));
                }
            }
            let art = if kante { Seeart::Zierbecken } else { Seeart::Weiher };
            // (a fortress's moat lies deep between two slopes: a bridge goes level over it)
            let festung = band && o.bestand.typ == Some(Ortstyp::Festungsstadt);
            // ---- its level: the lower bank's, or a little over it behind a low rim
            let (mut lo, mut hi, mut nah) = (f32::MAX, f32::MIN, f32::MAX);
            for (x, z) in rand.iter().chain(inseln.iter().flatten()).copied().chain(davor(&rand)).chain(inseln.iter().flat_map(|i| davor(i))) {
                let h = w.bett(x, z, genau(feld, x, z, salz));
                (lo, hi) = (lo.min(h), hi.max(h));
                nah = nah.min(w.fluss(x, z).map_or(f32::MAX, |f| f[0])).min(w.see(x, z).map_or(f32::MAX, |s| s.0));
            }
            if hi - lo > HUB || nah < FERN {
                // (no room for one: a meadow)
                for i in nr {
                    o.bestand.flaechen[i].art = Grund::Wiese;
                }
                continue;
            }
            let y = if festung { lo - 1.9 } else { lo + (0.3 * (hi - lo)).min(1.5) - if kante { 0.06 } else { 0.16 } };
            let (x, z) = tiefster(&rand, &inseln);
            let mut see = See { x, z, r: 0.0, y, salz: s, art, name: String::new(), rand, inseln, flaeche: 0.0, tief: if kante { 0.9 } else if band { 2.3 } else { 1.9 }, kasten: [0.0; 4] };
            see.ring_setzen();
            richten(&mut see);
            neu.push(see);
        }
    }
    w.weiher_ein(neu);
}

/// where a street beside it was cut into the ground its water stands lower: no pond hangs over a road
pub fn senken(l: &mut crate::Landstrich) {
    let ab = l.wasser.seen.len() - l.wasser.weiher().len();
    for n in ab..l.wasser.seen.len() {
        // (its bank goes down with it, and what is cut into that: until it holds)
        for _ in 0..5 {
            let s = &l.wasser.seen[n];
            let hoch = core::iter::once(&s.rand).chain(&s.inseln).flat_map(|r| davor(r)).filter(|p| !l.wasser.nass(p.0, p.1, 0.0)).map(|p| s.y - l.hoehe(p.0, p.1)).fold(f32::MIN, f32::max);
            if hoch <= 0.0 {
                break;
            }
            l.wasser.seen[n].y -= hoch + 0.06;
        }
    }
}

/// a step outside of every edge's middle
fn davor(r: &[P]) -> Vec<P> {
    (0..r.len()).map(|i| {
        let (a, b) = (r[i], r[(i + 1) % r.len()]);
        let e = weit(a, b).max(0.01);
        (0.5 * (a.0 + b.0) + (b.1 - a.1) / e * 1.4, 0.5 * (a.1 + b.1) - (b.0 - a.0) / e * 1.4)
    }).collect()
}

/// a ring so much narrower all round
fn enger(r: &[P], um: f32) -> Vec<P> {
    let n = r.len();
    let s = if flaeche(r) > 0.0 { um } else { -um };
    let quer = |a: P, b: P| { let e = weit(a, b).max(0.01); (-(b.1 - a.1) / e, (b.0 - a.0) / e) };
    (0..n).map(|i| {
        let (u, v) = (quer(r[(i + n - 1) % n], r[i]), quer(r[i], r[(i + 1) % n]));
        let k = s / (1.0 + u.0 * v.0 + u.1 * v.1).max(0.4);
        (r[i].0 + k * (u.0 + v.0), r[i].1 + k * (u.1 + v.1))
    }).collect()
}

/// the rings of what several grounds cover together, each with its islands: an edge two of them share is none
fn zusammen(t: &[Vec<P>]) -> Vec<(Vec<P>, Vec<Vec<P>>)> {
    let mut k: Vec<(P, P)> = Vec::new();
    for r in t {
        let n = r.len();
        let vor = flaeche(r) > 0.0;
        k.extend((0..n).map(|i| if vor { (r[i], r[(i + 1) % n]) } else { (r[n - 1 - i], r[(2 * n - 2 - i) % n]) }).filter(|e| e.0 != e.1));
    }
    let mut da = vec![true; k.len()];
    for i in 0..k.len() {
        if da[i] && let Some(j) = (i + 1..k.len()).find(|&j| da[j] && k[j].0 == k[i].1 && k[j].1 == k[i].0) {
            (da[i], da[j]) = (false, false);
        }
    }
    let mut ringe: Vec<Vec<P>> = Vec::new();
    while let Some(a) = da.iter().position(|d| *d) {
        da[a] = false;
        let mut r = vec![k[a].0];
        let mut ende = k[a].1;
        while ende != r[0] {
            r.push(ende);
            let Some(n) = (0..k.len()).find(|&n| da[n] && k[n].0 == ende) else { break };
            da[n] = false;
            ende = k[n].1;
        }
        if r.len() > 2 {
            ringe.push(r);
        }
    }
    let (aussen, loecher): (Vec<Vec<P>>, Vec<Vec<P>>) = ringe.into_iter().partition(|r| flaeche(r) > 0.0);
    let mut out: Vec<(Vec<P>, Vec<Vec<P>>)> = aussen.into_iter().map(|r| (r, Vec::new())).collect();
    for l in loecher {
        if let Some(q) = out.iter_mut().find(|q| innen(&q.0, l[0].0, l[0].1)) {
            q.1.push(l);
        }
    }
    out
}

/// a shore as water makes it: points every few metres, the corners round; a pond's goes in and out
fn ufer(r: &[P], m2: f32, band: bool, salz: u32) -> Vec<P> {
    let gross = sqrt_fast(m2);
    let je = (0.11 * gross).clamp(1.4, 4.0);
    let mut v: Vec<P> = Vec::new();
    for i in 0..r.len() {
        let (a, b) = (r[i], r[(i + 1) % r.len()]);
        let n = (weit(a, b) / je) as usize + 1;
        v.extend((0..n).map(|k| { let t = k as f32 / n as f32; (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t) }));
    }
    ring_runden(&mut v, if band { 2 } else { 4 });
    if band {
        return v;
    }
    let hub = (0.045 * gross).clamp(0.2, 1.6);
    let n = v.len();
    (0..n).map(|i| {
        let (a, p, b) = (v[(i + n - 1) % n], v[i], v[(i + 1) % n]);
        let l = weit(a, b).max(0.01);
        let q = ((b.1 - a.1) / l, (a.0 - b.0) / l);
        let h = hub * (0.9 * grad(p.0 / (0.45 * gross + 4.0), p.1 / (0.45 * gross + 4.0), salz) + 0.45 * grad(p.0 / 4.7, p.1 / 4.7, salz ^ 0x31));
        (p.0 + q.0 * h, p.1 + q.1 * h)
    }).collect()
}

/// a place in it as far from its shores as one of some hundred is
fn tiefster(r: &[P], inseln: &[Vec<P>]) -> P {
    let k = r.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |k, p| [k[0].min(p.0), k[1].min(p.1), k[2].max(p.0), k[3].max(p.1)]);
    let mut best = (f32::MIN, r[0]);
    for i in 0..15 * 15 {
        let p = (k[0] + (k[2] - k[0]) * ((i % 15) as f32 + 0.5) / 15.0, k[1] + (k[3] - k[1]) * ((i / 15) as f32 + 0.5) / 15.0);
        if !innen(r, p.0, p.1) || inseln.iter().any(|i| innen(i, p.0, p.1)) {
            continue;
        }
        let d = core::iter::once(r).chain(inseln.iter().map(|i| &i[..])).flat_map(|r| (0..r.len()).map(move |i| (r[i], r[(i + 1) % r.len()]))).map(|(a, b)| crate::lot(p.0, p.1, a.0, a.1, b.0, b.1)[0]).fold(f32::MAX, f32::min);
        if d > best.0 {
            best = (d, p);
        }
    }
    best.1
}

/// what may not be with the waters of places (wege::pruefen): a name, how many at most, where and how much
pub fn pruefen(l: &Landstrich) -> Vec<(&'static str, u32, Vec<(P, f32)>)> {
    let (mut trocken, mut haengt, mut flach, mut kurz, mut leer) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let w = &l.wasser;
    for o in &l.orte {
        for f in o.bestand.flaechen.iter().filter(|f| f.art == Grund::Teich && f.ecken.len() > 2) {
            // (well within the ground a plan calls a pond there is a pond)
            let r = &f.ecken;
            let k = r.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |k, p| [k[0].min(p.0), k[1].min(p.1), k[2].max(p.0), k[3].max(p.1)]);
            let (mut da, mut weg) = (0u32, 0u32);
            for i in 0..12 * 12 {
                let p = (k[0] + (k[2] - k[0]) * ((i % 12) as f32 + 0.5) / 12.0, k[1] + (k[3] - k[1]) * ((i / 12) as f32 + 0.5) / 12.0);
                if !innen(r, p.0, p.1) || (0..r.len()).any(|i| { let (a, b) = (r[i], r[(i + 1) % r.len()]); crate::lot(p.0, p.1, a.0, a.1, b.0, b.1)[0] < 2.0 * 2.0 }) {
                    continue;
                }
                if w.weiher_nr(o.x + p.0, o.z + p.1).is_some_and(|s| s.0 < 0.0) { da += 1 } else { weg += 1 }
            }
            if weg > 0 || da == 0 && !w.weiher_nr(o.x + 0.5 * (k[0] + k[2]), o.z + 0.5 * (k[1] + k[3])).is_some_and(|s| s.0 < 0.0) {
                trocken.push(((o.x + r[0].0, o.z + r[0].1), weg as f32));
            }
        }
    }
    // (a fortress's bridges go over water, all of them)
    for o in l.orte.iter().filter(|o| o.bestand.typ == Some(Ortstyp::Festungsstadt)) {
        for b in &o.bestand.bruecken {
            // (anywhere under its deck: a path may cross at the very end of the water)
            let nass = b.linie.windows(2).any(|s| (0..=16).any(|i| {
                let (t, e) = (i as f32 / 16.0, weit(s[0], s[1]).max(0.01));
                let quer = ((s[0].1 - s[1].1) / e * (b.halb + 0.5), (s[1].0 - s[0].0) / e * (b.halb + 0.5));
                [-1.0f32, 0.0, 1.0].iter().any(|k| w.nass(o.x + s[0].0 + (s[1].0 - s[0].0) * t + k * quer.0, o.z + s[0].1 + (s[1].1 - s[0].1) * t + k * quer.1, 0.0))
            }));
            if !nass {
                leer.push(((o.x + b.linie[0].0, o.z + b.linie[0].1), 1.0));
            }
        }
    }
    for s in w.weiher() {
        let h = l.hoehe(s.x, s.z);
        if h > s.y - 0.4 {
            flach.push(((s.x, s.z), h - s.y));
        }
        // (a step outside its shore the ground lies as high as the water)
        let mut worst = (0.0f32, (s.x, s.z));
        for r in core::iter::once(&s.rand).chain(&s.inseln) {
            for p in davor(r) {
                let t = s.y - l.hoehe(p.0, p.1);
                if t > worst.0 && !w.nass(p.0, p.1, 0.0) {
                    worst = (t, p);
                }
            }
        }
        if worst.0 > 0.05 {
            haengt.push((worst.1, worst.0));
        }
        if s.tief > 2.0 && !s.inseln.iter().any(|i| i.len() > 2) && s.flaeche < 60.0 * 14.0 && l.orte.iter().any(|o| o.bestand.typ == Some(Ortstyp::Festungsstadt) && weit((o.x, o.z), (s.x, s.z)) < o.radius) {
            kurz.push(((s.x, s.z), s.flaeche / 18.0));
        }
    }
    vec![("Teichflächen in Orten, die kein Wasser sind", 0, trocken), ("Teiche, deren Wasser über den Rand steht", 0, haengt), ("Teiche ohne Tiefe", 0, flach), ("Stadtgräben in kurzen Stücken", 0, kurz), ("Brücken einer Festungsstadt über trockenem Boden", 0, leer)]
}
