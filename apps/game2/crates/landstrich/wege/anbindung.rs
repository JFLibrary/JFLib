//! Who hangs on the net: the way of a region's road through each place (from where it comes in to where it goes out, or to the place's middle), and whether
//! every road leads somewhere and every place is reached.

use super::*;
use crate::orte::{Ort, OrtArt};
use super::bauen::Anschluesse;
use crate::Landstrich;
use alloc::collections::{BTreeMap, BinaryHeap};
use alloc::vec;
use core::cmp::Reverse;

/// a place people live in or a base: it hangs on the net
fn bewohnt(o: &Ort) -> bool {
    matches!(o.art, OrtArt::Stuetzpunkt | OrtArt::Grossstadt | OrtArt::Stadt | OrtArt::Dorf | OrtArt::Weiler)
}

impl Wegenetz {
    /// does it go on from the junction at an edge's end (a street, a yard's drive)
    fn weiter(&self, k: usize, e: usize) -> bool {
        let nr = self.kanten[k].knoten[e];
        nr != KEINER && self.knoten[nr as usize].arme.iter().any(|a| a.kante as usize != k && self.kanten[a.kante as usize].gasse != Some(Gassenart::Fussweg))
            || nr != KEINER && self.knoten[nr as usize].auf != KEINER
    }

    /// marks the streets of each place that carry the region's roads through it (Kante::durch): a map draws them like those, signs give them the right of way
    pub(super) fn durchfahrten(&mut self, l: &Landstrich) {
        // ---- each place's junctions where roads of the region come in, the best class of them
        let mut ein: Vec<Vec<(u32, Klasse)>> = vec![Vec::new(); l.orte.len()];
        for (n, k) in self.knoten.iter().enumerate() {
            let art = |f: &dyn Fn(&Kante) -> bool| k.arme.iter().map(|a| &self.kanten[a.kante as usize]).find(|k| k.strasse() && f(k));
            let Some(ort) = art(&|k| k.ort != KEINER).map(|k| k.ort) else { continue };
            let beste = k.arme.iter().filter_map(|a| { let k = &self.kanten[a.kante as usize]; k.klasse.filter(|c| k.ort == KEINER && *c <= Klasse::Weg && *c != Klasse::Autobahn) }).min();
            if let Some(c) = beste {
                ein[ort as usize].push((n as u32, c));
            }
        }
        let mut neu: Vec<(u32, Klasse)> = Vec::new();
        let mut zeit: alloc::collections::BTreeMap<u32, (f32, u32)> = Default::default();
        for (ort, ein) in ein.iter().enumerate().filter(|e| !e.1.is_empty()) {
            let o = &l.orte[ort];
            for (i, &(von, art)) in ein.iter().enumerate() {
                // ---- the quickest ways from there over the place's own streets
                zeit.clear();
                let mut haufen = BinaryHeap::new();
                zeit.insert(von, (0.0, KEINER));
                haufen.push(Reverse((0u32, von)));
                let mut nah = (f32::MAX, von);
                while let Some(Reverse((t, k))) = haufen.pop() {
                    let da = zeit[&k].0;
                    if t > da.to_bits() {
                        continue;
                    }
                    let kn = &self.knoten[k as usize];
                    let p = plus(kn.um, kn.p);
                    let d = abstand(p, (o.x, o.z));
                    if d < nah.0 {
                        nah = (d, k);
                    }
                    for a in &kn.arme {
                        let e = &self.kanten[a.kante as usize];
                        if e.ort != ort as u32 || !e.strasse() {
                            continue;
                        }
                        let n = e.knoten[usize::from(!a.hinten)];
                        if n == KEINER {
                            continue;
                        }
                        let w = da + e.lang() * match e.gasse { Some(Gassenart::Hauptstrasse) => 1.0, Some(Gassenart::Allee) => 1.15, Some(Gassenart::Strasse) => 1.7, _ => 3.0 };
                        if zeit.get(&n).is_none_or(|z| w < z.0) {
                            zeit.insert(n, (w, a.kante));
                            haufen.push(Reverse((w.to_bits(), n)));
                        }
                    }
                }
                let mut zurueck = |mut k: u32, art: Klasse| {
                    while let Some(&(_, e)) = zeit.get(&k).filter(|z| z.1 != KEINER) {
                        neu.push((e, art));
                        let q = &self.kanten[e as usize].knoten;
                        k = if q[0] == k { q[1] } else { q[0] };
                    }
                };
                // (to every other way in, as good as the lesser of both; to the middle where there is no other)
                for &(nach, b) in ein.iter().skip(i + 1) {
                    zurueck(nach, art.max(b));
                }
                if ein.len() == 1 || i == 0 {
                    zurueck(nah.1, art);
                }
            }
        }
        for (e, art) in neu {
            let d = &mut self.kanten[e as usize].durch;
            *d = Some(d.map_or(art, |a| a.min(art)));
        }
    }
}

/// a house that stands where a place's road out goes now is none any more (where every way there led through one)
pub(super) fn haeuser_weg(o: &mut Ort) {
    let b = &o.bestand;
    let trifft = |t: &crate::typen::Trakt| b.landwege.iter().any(|(l, k)| {
        let halb = k.halb() + 1.0;
        let r = 0.5 * (t.breit + t.tief) + halb;
        an_linie(l, (t.x, t.z)).0 < r && gleichmaessig(l, 1.5).into_iter().any(|q| {
            let d = minus(q, (t.x, t.z));
            skalar(d, t.hin).abs() < 0.5 * t.tief + halb && kreuz(d, t.hin).abs() < 0.5 * t.breit + halb
        })
    });
    let fort: Vec<bool> = b.haeuser.iter().map(|h| b.trakte[h.erster as usize..h.erster as usize + h.zahl as usize].iter().any(trifft)).collect();
    // (nor is a loading ramp)
    let rampen: Vec<crate::typen::Rampe> = b.rampen.iter().filter(|t| !b.landwege.iter().any(|(l, k)| {
        let halb = k.halb() + 1.0;
        an_linie(l, (t.x, t.z)).0 < 0.5 * (t.lang + t.breit) + halb && gleichmaessig(l, 1.5).into_iter().any(|q| {
            let d = minus(q, (t.x, t.z));
            skalar(d, t.hin).abs() < 0.5 * t.lang + halb && kreuz(d, t.hin).abs() < 0.5 * t.breit + halb
        })
    })).copied().collect();
    o.bestand.rampen = rampen;
    ohne_haeuser(o, &fort);
}

/// a place without some of its houses, and their wings
pub(super) fn ohne_haeuser(o: &mut Ort, fort: &[bool]) {
    if !fort.contains(&true) {
        return;
    }
    let (alt, trakte) = (core::mem::take(&mut o.bestand.haeuser), core::mem::take(&mut o.bestand.trakte));
    let gebrannt = core::mem::take(&mut o.bestand.gebrannt);
    for (n, (mut h, _)) in alt.into_iter().zip(fort).enumerate().filter(|h| !*h.1.1) {
        let von = h.erster as usize;
        if gebrannt.binary_search(&(n as u32)).is_ok() {
            o.bestand.gebrannt.push(o.bestand.haeuser.len() as u32);
        }
        h.erster = o.bestand.trakte.len() as u32;
        o.bestand.trakte.extend_from_slice(&trakte[von..von + h.zahl as usize]);
        o.bestand.haeuser.push(h);
    }
    o.neu_verzeichnen();
}

/// what lies about a place, by squares of 32 m
struct Karos {
    x0: f32,
    z0: f32,
    nx: usize,
    v: Vec<Vec<u32>>,
}

impl Karos {
    const JE: f32 = 32.0;

    /// thing n lies within r of its middle
    fn neu(dinge: &[(P, f32)]) -> Karos {
        let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
        for &(p, r) in dinge {
            lo = (lo.0.min(p.0 - r), lo.1.min(p.1 - r));
            hi = (hi.0.max(p.0 + r), hi.1.max(p.1 + r));
        }
        if dinge.is_empty() {
            return Karos { x0: 0.0, z0: 0.0, nx: 0, v: Vec::new() };
        }
        let (nx, nz) = (((hi.0 - lo.0) / Self::JE) as usize + 1, ((hi.1 - lo.1) / Self::JE) as usize + 1);
        let mut k = Karos { x0: lo.0, z0: lo.1, nx, v: vec![Vec::new(); nx * nz] };
        for (n, &(p, r)) in dinge.iter().enumerate() {
            let i = |v: f32, o: f32| ((v - o) / Self::JE).max(0.0) as usize;
            for b in i(p.1 - r, lo.1)..=i(p.1 + r, lo.1).min(nz - 1) {
                for a in i(p.0 - r, lo.0)..=i(p.0 + r, lo.0).min(nx - 1) {
                    k.v[b * nx + a].push(n as u32);
                }
            }
        }
        k
    }

    fn an(&self, p: P) -> &[u32] {
        let (a, b) = ((p.0 - self.x0) / Self::JE, (p.1 - self.z0) / Self::JE);
        if a < 0.0 || b < 0.0 || a as usize >= self.nx { &[] } else { self.v.get(b as usize * self.nx + a as usize).map_or(&[], |v| v) }
    }
}

/// Where a road of the region comes to a place and none of the place's streets begins there, or where the place's own road out ends in nothing: the piece between
/// (Bestand::landwege), to the nearest street that can be reached without going through houses or water.  `an`: the region's junctions of each place; `erste`:
/// the places' own roads are not among the region's yet (afterwards: what one of them still lacks because a street was cut off there)
pub(super) fn ergaenzen(netz: &crate::netz::Netz, orte: &mut [Ort], an: &Anschluesse, w: &crate::wasser::Wasser, erste: bool) {
    const NAH: f32 = 1.2;
    // (how many of the region's roads meet at a junction, a road that goes on through it twice)
    let mut arme: BTreeMap<u32, u32> = BTreeMap::new();
    for s in &netz.strassen {
        for k in &s.knoten {
            *arme.entry(k.1).or_default() += if k.0 == 0 || k.0 as usize == s.punkte.len() - 1 { 1 } else { 2 };
        }
    }
    for (nr, o) in orte.iter_mut().enumerate() {
        let strasse = |g: &crate::typen::Gasse| g.art <= Gassenart::Gasse && g.punkte.len() > 1;
        if !o.bestand.gassen.iter().any(strasse) {
            continue;
        }
        // (some steps of a street that hang on no other are none: the road that ends at them goes on to a real one)
        let stummel: Vec<usize> = if erste {
            let g = &o.bestand.gassen;
            (0..g.len()).filter(|&i| strasse(&g[i]) && bogenmass(&g[i].punkte) < 14.0 && !g.iter().enumerate().any(|(j, h)| j != i && strasse(h) && g[i].punkte.iter().any(|p| an_linie(&h.punkte, *p).0 < NAH))).collect()
        } else {
            Vec::new()
        };
        stummel.into_iter().for_each(|i| o.bestand.gassen[i].punkte.clear());
        let ecke = |b: &crate::typen::Bestand, p: P| b.gassen.iter().filter(|g| strasse(g)).any(|g| g.punkte.iter().any(|q| abstand2(*q, p) < NAH * NAH));
        // ---- a place that no road came to at all: a lane from the street's end that lies nearest to a road of the region, straight there
        if erste && an[nr].is_empty() && bewohnt(o) && o.bestand.landwege.is_empty() {
            let m = (o.x, o.z);
            let enden: Vec<P> = o.bestand.gassen.iter().filter(|g| strasse(g)).flat_map(|g| [g.punkte[0], g.punkte[g.punkte.len() - 1]]).collect();
            let mut best: Option<(f32, P, P)> = None;
            for t in netz.stuecke.iter().filter(|t| t.klasse.strasse() && t.klasse <= Klasse::Weg && t.klasse != Klasse::Autobahn && !t.bruecke && !t.tunnel && !netz.strassen[t.strasse as usize].rampe && abstand(t.a, m) < o.radius + 3000.0) {
                for &e in &enden {
                    let (d, s) = lot(plus(e, m), t.a, t.b);
                    if best.is_none_or(|b| d < b.0) {
                        best = Some((d, e, minus(mi(t.a, t.b, s), m)));
                    }
                }
            }
            // (not out to an island)
            let nass = |a: P, b: P| gleichmaessig(&[a, b], 20.0).into_iter().filter(|q| w.nass(q.0 + m.0, q.1 + m.1, 0.0)).count();
            if let Some((d, e, z)) = best && d > 4.0 && nass(e, z) < 22 {
                o.bestand.landwege.push((gleichmaessig(&[e, z], 20.0), Klasse::Weg));
            }
        }
        // ---- one way there is enough: of two that lead side by side from about the same place to about the same place one goes (short pieces to the other where
        // they did not begin quite together), and what lies on others all along
        let l = &mut o.bestand.landwege;
        l.sort_by(|a, b| bogenmass(&b.0).total_cmp(&bogenmass(&a.0)));
        let mut i = 0;
        while i < l.len() {
            let (a, e) = (l[i].0[0], l[i].0[l[i].0.len() - 1]);
            const BEI: f32 = 16.0;
            let neben = |m: &[P]| gleichmaessig(&l[i].0, 4.0).into_iter().all(|p| an_linie(m, p).0 < BEI);
            let zwilling = (i + 1..l.len()).filter(|_| bogenmass(&l[i].0) > 2.5 * BEI).find_map(|j| {
                let m = &l[j].0;
                let (b, f) = (m[0], m[m.len() - 1]);
                let (b, f) = if abstand(a, b) + abstand(e, f) < abstand(a, f) + abstand(e, b) { (b, f) } else { (f, b) };
                (abstand(a, b) < BEI && abstand(e, f) < BEI && neben(m)).then_some((b, f))
            });
            let andere = |p: P, r: f32| l.iter().enumerate().any(|(j, m)| j != i && an_linie(&m.0, p).0 < r);
            if let Some((b, f)) = zwilling {
                let (_, k) = l.remove(i);
                for (p, q) in [(a, b), (e, f)] {
                    if abstand(p, q) > NAH {
                        l.push((vec![p, q], k));
                    }
                }
            } else if [a, e].iter().all(|&p| andere(p, 1.0)) && gleichmaessig(&l[i].0, 4.0).into_iter().all(|p| andere(p, 17.0)) {
                l.remove(i);
            } else {
                i += 1;
            }
        }
        // ---- two that leave the same corner side by side are one until they part: there the lesser one leaves the other
        let mut runde = 0;
        'neu: while runde < 12 {
            runde += 1;
            for i in 0..l.len() {
                for j in 0..l.len() {
                    if i == j || bogenmass(&l[j].0) > bogenmass(&l[i].0) || bogenmass(&l[j].0) < 34.0 {
                        continue;
                    }
                    for (vi, vj) in [(false, false), (false, true), (true, false), (true, true)] {
                        let gewendet = |p: &[P], um: bool| -> Vec<P> { if um { p.iter().rev().copied().collect() } else { p.to_vec() } };
                        let (a, b) = (gewendet(&l[i].0, vi), gewendet(&l[j].0, vj));
                        if abstand(a[0], b[0]) > NAH {
                            continue;
                        }
                        let lang = bogenmass(&b);
                        let mut s = 0.0;
                        while s < lang && an_linie(&a, an_stelle(&b, s).0).0 < 9.0 {
                            s += 3.0;
                        }
                        if s < 30.0 {
                            continue;
                        }
                        // (it leaves it there, not at its very end)
                        let teilt = an_linie(&a, an_stelle(&b, s.min(lang)).0).1.min(bogenmass(&a) - 12.0);
                        if teilt < 14.0 {
                            continue;
                        }
                        let x = an_stelle(&a, teilt).0;
                        let (ganz, k) = (bogenmass(&a), l[j].1);
                        let mut rest = vec![x];
                        rest.extend(gleichmaessig(&b, 5.0).into_iter().enumerate().filter(|(n, _)| *n as f32 * 5.0 > s + 12.0).map(|(_, p)| p));
                        if rest.last().is_none_or(|p| abstand(*p, b[b.len() - 1]) > 0.5) {
                            rest.push(b[b.len() - 1]);
                        }
                        let (vorn, hinten) = (stueck(&a, 0.0, teilt), stueck(&a, teilt, ganz));
                        let ki = l[i].1;
                        l[i] = (vorn, ki.min(k));
                        l[j] = (rest, k);
                        l.push((hinten, ki));
                        continue 'neu;
                    }
                }
            }
            break;
        }
        // ---- what lacks a way on: where, which way it comes, what it is
        let mut offen: Vec<(P, P, Klasse)> = Vec::new();
        for (i, &(p, k)) in an[nr].iter().enumerate() {
            if !erste && arme.get(&k).is_none_or(|z| *z != 1) {
                continue;
            }
            if ecke(&o.bestand, p) || o.bestand.landwege.iter().any(|l| [l.0[0], l.0[l.0.len() - 1]].iter().any(|q| abstand2(*q, p) < NAH * NAH)) {
                continue;
            }
            let rein = netz.ein.get(nr).and_then(|v| v.iter().find(|e| e.1 == k)).map_or(mal(einheit(p), -1.0), |e| e.0);
            offen.push((p, rein, o.zufahrten.get(i).copied().unwrap_or(Klasse::Neben).max(Klasse::Haupt)));
        }
        let mut tot: Vec<usize> = Vec::new();
        for (i, (l, k)) in o.bestand.landwege.iter().enumerate() {
            for hinten in [false, true] {
                let n = l.len();
                let (p, vor) = if hinten { (l[n - 1], l[n - 2]) } else { (l[0], l[1]) };
                let q = plus(p, (o.x, o.z));
                let da = an[nr].iter().any(|a| abstand2(a.0, p) < NAH * NAH) || ecke(&o.bestand, p)
                    || o.bestand.landwege.iter().enumerate().any(|(j, m)| j != i && m.0.iter().any(|q| abstand2(*q, p) < 1.0))
                    || netz.korb.an(q.0, q.1).iter().any(|&t| { let t = &netz.stuecke[t as usize]; t.klasse.strasse() && t.klasse != Klasse::Autobahn && lot(q, t.a, t.b).0 < 1.0 });
                // (it leads out to where no road of the region comes in any more: it is none)
                let hinaus = erste && laenge(p) > laenge(if hinten { l[0] } else { l[n - 1] }) + 20.0;
                if !da && hinaus {
                    if !offen.iter().any(|x| abstand(x.0, p) < 30.0) {
                        tot.push(i);
                    }
                } else if !da {
                    offen.push((p, einheit(minus(p, vor)), *k));
                }
            }
        }
        tot.dedup();
        for i in tot.into_iter().rev() {
            o.bestand.landwege.remove(i);
        }
        // (two roads may come in at the same place)
        let mut einmal: Vec<(P, P, Klasse)> = Vec::new();
        for x in offen {
            if einmal.iter().all(|e| abstand2(e.0, x.0) > 36.0) {
                einmal.push(x);
            }
        }
        for (p, rein, klasse) in einmal {
            // (another one that comes in right beside it has its way already: over to that)
            let bei = o.bestand.landwege.iter().flat_map(|l| [l.0[0], l.0[l.0.len() - 1]]).filter(|q| (NAH..30.0).contains(&abstand(*q, p))).min_by(|a, b| abstand2(*a, p).total_cmp(&abstand2(*b, p)));
            if let Some(q) = bei {
                o.bestand.landwege.push((vec![p, q], klasse));
                continue;
            }
            let b = &o.bestand;
            let halb = klasse.halb() + 1.0;
            let haeuser = Karos::neu(&b.trakte.iter().map(|t| ((t.x, t.z), 0.5 * (t.breit + t.tief) + 1.5 * halb)).collect::<Vec<_>>());
            let im_haus = |q: P| haeuser.an(q).iter().any(|&t| {
                let t = &b.trakte[t as usize];
                let d = minus(q, (t.x, t.z));
                skalar(d, t.hin).abs() < 0.5 * t.tief + halb && kreuz(d, t.hin).abs() < 0.5 * t.breit + halb
            });
            // ---- the cheapest place on any street: near, ahead rather than back, not through what stands there
            let mut beste: Vec<(f32, usize, P)> = Vec::new();
            let gassen: Vec<(usize, Vec<P>)> = b.gassen.iter().enumerate().filter(|g| strasse(g.1)).map(|(i, g)| (i, gleichmaessig(&g.punkte, 9.0))).collect();
            let ecken: Vec<(P, f32)> = gassen.iter().flat_map(|g| g.1.iter().map(|p| (*p, 7.0))).collect();
            let strassen = Karos::neu(&ecken);
            for (g, l) in &gassen {
                for (nr, &q) in l.iter().enumerate() {
                    let d = abstand(p, q);
                    if !(NAH..(0.75 * o.radius).max(900.0)).contains(&d) || beste.len() > 40 && d > beste[beste.len() - 1].0 {
                        continue;
                    }
                    let zurueck = 1.0 - skalar(einheit(minus(q, p)), rein);
                    let n = (d / 5.0) as usize + 1;
                    let mut kosten = d * (1.0 + 0.5 * zurueck * zurueck);
                    // (it meets that street squarely, or goes on in it from its end)
                    let laengs = skalar(einheit(minus(q, p)), einheit(minus(l[(nr + 1).min(l.len() - 1)], l[nr.saturating_sub(1)]))).abs();
                    if nr > 0 && nr + 1 < l.len() {
                        kosten += 260.0 * (laengs - 0.6).max(0.0);
                    }
                    for i in 1..n {
                        // (it is none of the best any more)
                        if beste.len() > 40 && kosten >= beste[beste.len() - 1].0 {
                            break;
                        }
                        let x = mi(p, q, i as f32 / n as f32);
                        if im_haus(x) {
                            kosten += 160.0;
                        }
                        if w.nass(x.0 + o.x, x.1 + o.z, 2.0) {
                            kosten += 40.0;
                        }
                        // (not along another one, nor over it)
                        if abstand(x, q) > 12.0 && abstand(x, p) > 8.0 && strassen.an(x).iter().any(|&s| abstand2(ecken[s as usize].0, x) < 49.0) {
                            kosten += 60.0;
                        }
                    }
                    let i = beste.partition_point(|b| b.0 <= kosten);
                    if i < 41 {
                        beste.insert(i, (kosten, *g, q));
                        beste.truncate(41);
                    }
                }
            }
            // (of the best ones the bend that really goes there: does it touch a house)
            let bogen_nach = |q: P| crate::siedlung::ordnen::weich(&[p, q], Some(rein).filter(|r| skalar(*r, minus(q, p)) > 0.3 * abstand(p, q)), None);
            let best = beste.iter().map(|&(kosten, g, q)| {
                let trifft = gleichmaessig(&bogen_nach(q), 2.5).into_iter().filter(|x| im_haus(*x)).count();
                (kosten + 90.0 * trifft as f32, g, q)
            }).min_by(|a, b| a.0.total_cmp(&b.0));
            let Some(best) = best else { continue };
            // ---- the way there; the first street or road it comes to is where it ends
            let mut ziel = Some(best.1);
            let mut q = best.2;
            let mut bogen = bogen_nach(q);
            let mut weg = 0.0f32;
            'weg: for i in 1..bogen.len() {
                let (a, c) = (bogen[i - 1], bogen[i]);
                let mut erst: Option<(f32, Option<usize>)> = None;
                let mut trifft = |t: f32, wer: Option<usize>| if weg + t * abstand(a, c) > 2.0 && erst.is_none_or(|e| t < e.0) { erst = Some((t, wer)) };
                for (g, gasse) in b.gassen.iter().enumerate().filter(|g| strasse(g.1)) {
                    for s in gasse.punkte.windows(2) {
                        if let Some((t, _)) = schnitt(a, c, s[0], s[1]) {
                            trifft(t, Some(g));
                        }
                    }
                }
                let m = (o.x, o.z);
                for &t in netz.korb.an(a.0 + o.x, a.1 + o.z) {
                    let s = &netz.stuecke[t as usize];
                    if s.klasse.strasse() && s.klasse != Klasse::Autobahn && !s.bruecke && !s.tunnel && let Some((t, _)) = schnitt(a, c, minus(s.a, m), minus(s.b, m)) {
                        trifft(t, None);
                    }
                }
                if let Some((t, wer)) = erst {
                    q = mi(a, c, t);
                    ziel = wer;
                    bogen.truncate(i);
                    bogen.push(q);
                    break 'weg;
                }
                weg += abstand(a, c);
            }
            // ---- a corner of that street there, or one more (on a road of the region Netz::knoten_auf makes it)
            if let Some(g) = ziel {
                let g = &mut o.bestand.gassen[g];
                if let Some(e) = g.punkte.iter().find(|e| abstand2(**e, q) < 9.0) {
                    q = *e;
                } else if let Some(i) = (1..g.punkte.len()).min_by(|&a, &b| lot(q, g.punkte[a - 1], g.punkte[a]).0.total_cmp(&lot(q, g.punkte[b - 1], g.punkte[b]).0)) {
                    g.punkte.insert(i, q);
                }
                if let Some(l) = bogen.last_mut() {
                    *l = q;
                }
            }
            // (what is but some steps long: the road's own last piece ends there)
            if abstand(p, q) < 14.0 && let Some(l) = o.bestand.landwege.iter_mut().map(|l| &mut l.0).find(|l| abstand2(l[l.len() - 1], p) < 0.01 || abstand2(l[0], p) < 0.01) {
                if abstand2(l[0], p) < 0.01 { l.insert(0, q) } else { l.push(q) }
                continue;
            }
            o.bestand.landwege.push((bogen, klasse));
        }
        boegen(o, netz.ein.get(nr).map_or(&[], |v| v), &an[nr], w);
    }
}

/// a place's roads out bend as widely as such a road should (siedlung/bogen.rs): from the way the region's road comes in to the way the street runs in which
/// they go on; where two of them go over into each other they are one
fn boegen(o: &mut Ort, ein: &[(P, u32)], an: &[(P, u32)], w: &crate::wasser::Wasser) {
    use crate::siedlung::bogen::{der_strasse, engster, weiten};
    const NAH: f32 = 1.2;
    let l = core::mem::take(&mut o.bestand.landwege);
    let strasse = |g: &&crate::typen::Gasse| g.art <= Gassenart::Gasse && g.punkte.len() > 1;
    let ende = |i: usize, hinten: bool| -> P { let l = &l[i].0; if hinten { l[l.len() - 1] } else { l[0] } };
    // (which way the region's road comes in there; which way the one street runs that begins there)
    let rein = |p: P| an.iter().find(|a| abstand2(a.0, p) < NAH * NAH).and_then(|a| ein.iter().find(|e| e.1 == a.1)).map(|e| e.0);
    let ecken = |p: P| o.bestand.gassen.iter().filter(strasse).flat_map(|g| g.punkte.iter().enumerate().map(move |(i, q)| (g, i, *q))).filter(|q| abstand2(q.2, p) < NAH * NAH).map(|q| (q.0, q.1)).collect::<Vec<_>>();
    let hinein = |p: P| match ecken(p)[..] {
        [(g, 0)] => Some(einheit(minus(an_stelle(&g.punkte, 6.0).0, g.punkte[0]))),
        [(g, i)] if i + 1 == g.punkte.len() => Some(einheit(minus(an_stelle(&g.punkte, bogenmass(&g.punkte) - 6.0).0, g.punkte[i]))),
        _ => None,
    };
    let weiter = |i: usize, hinten: bool| -> Option<(usize, bool)> {
        let p = ende(i, hinten);
        if rein(p).is_some() || !ecken(p).is_empty() || l.iter().any(|m| m.0[1..m.0.len() - 1].iter().any(|q| abstand2(*q, p) < 1.0)) {
            return None;
        }
        let mut da = (0..l.len()).flat_map(|j| [(j, false), (j, true)]).filter(|&(j, h)| (j, h) != (i, hinten) && abstand2(ende(j, h), p) < 1.0);
        let erster = da.next().filter(|e| e.0 != i)?;
        da.next().is_none().then_some(erster)
    };
    let haus = |q: P, halb: f32| o.bestand.trakte.iter().any(|t| {
        let d = minus(q, (t.x, t.z));
        skalar(d, t.hin).abs() < 0.5 * t.tief + halb && kreuz(d, t.hin).abs() < 0.5 * t.breit + halb
    // (nor over a loading ramp: that one lies along where it looks)
    }) || o.bestand.rampen.iter().any(|t| {
        let d = minus(q, (t.x, t.z));
        skalar(d, t.hin).abs() < 0.5 * t.lang + halb && kreuz(d, t.hin).abs() < 0.5 * t.breit + halb
    });
    let mut neu = l.clone();
    let mut getan = vec![false; l.len()];
    for anfang in 0..l.len() {
        if getan[anfang] {
            continue;
        }
        let (mut nr, mut hinten) = (anfang, false);
        for _ in 0..l.len() {
            let Some((n, h)) = weiter(nr, hinten).filter(|n| n.0 != anfang) else { break };
            (nr, hinten) = (n, !h);
        }
        let mut kette = vec![(nr, hinten)];
        getan[nr] = true;
        while let Some((n, h)) = { let (nr, r) = kette[kette.len() - 1]; weiter(nr, !r) } {
            if core::mem::replace(&mut getan[n], true) {
                break;
            }
            kette.push((n, h));
        }
        // ---- its points, three metres apart; where each of its lines ends
        let (mut p, mut soll, mut bis): (Vec<P>, Vec<f32>, Vec<usize>) = Default::default();
        for &(nr, rueck) in &kette {
            let mut q = gleichmaessig(&l[nr].0, 3.0);
            if rueck {
                q.reverse();
            }
            p.extend_from_slice(&q[usize::from(!p.is_empty())..]);
            soll.resize(p.len(), der_strasse(l[nr].1));
            bis.push(p.len() - 1);
        }
        let n = p.len();
        if n < 4 {
            continue;
        }
        let (a, e) = (p[0], p[n - 1]);
        let enden = [rein(a).or_else(|| hinein(a).map(|d| mal(d, -1.0))), rein(e).map(|d| mal(d, -1.0)).or_else(|| hinein(e))];
        if engster(&p, enden) > 0.8 * soll[0] {
            continue;
        }
        // (what else ends on it holds it there)
        let fest: Vec<bool> = (0..n).map(|i| i == 0 || i + 1 == n || !bis.contains(&i) && (0..l.len()).filter(|j| kette.iter().all(|k| k.0 != *j)).any(|j| [false, true].iter().any(|h| abstand2(ende(j, *h), p[i]) < 4.0)) || ecken(p[i]).len() > 1).collect();
        let halb = l[kette[0].0].1.halb() + 1.5;
        let nass = |q: P| w.nass(q.0 + o.x, q.1 + o.z, 2.0);
        let alt = p.clone();
        let darf = |i: usize, von: P, q: P| abstand2(q, alt[i]) < 18.0 * 18.0 && (!haus(q, halb) || haus(von, halb)) && (!nass(q) || nass(von));
        for r in [1.0f32, 0.7, 0.5] {
            p.copy_from_slice(&alt);
            weiten(&mut p, &fest, &soll.iter().map(|s| s * r).collect::<Vec<_>>(), enden, &darf);
            if engster(&p, enden) > 0.7 * r * soll[0] {
                break;
            }
        }
        if engster(&p, enden) < engster(&alt, enden) {
            continue;
        }
        let mut von = 0;
        for (&(nr, rueck), &b) in kette.iter().zip(&bis) {
            let mut q = duenn(&p[von..=b], 0.09);
            if rueck {
                q.reverse();
            }
            neu[nr].0 = q;
            von = b;
        }
    }
    o.bestand.landwege = neu;
}

/// where a road of the region from side road upwards ends in nothing (region's coordinates, its length); which villages, towns, bases no road reaches (where,
/// how large); which hamlets
#[allow(clippy::type_complexity)]
pub fn lose_enden(l: &Landstrich) -> (Vec<(P, f32)>, Vec<(P, f32)>, Vec<(P, f32)>) {
    let w = &l.wege;
    let mut enden = Vec::new();
    for (i, k) in w.kanten.iter().enumerate().filter(|k| k.1.ort == KEINER && k.1.klasse.is_some_and(|c| c <= Klasse::Neben) && k.1.art != Art::Rampe) {
        for e in 0..2 {
            let p = plus(k.um, if e == 0 { k.punkte[0] } else { k.punkte[k.punkte.len() - 1] });
            let kaserne = l.orte.iter().filter(|o| o.art == OrtArt::Platz).any(|o| abstand((o.x + crate::netz::AUSFAHRT.0, o.z + crate::netz::AUSFAHRT.1), p) < 3.0);
            // (a motorway goes on in its slip roads or beside another one)
            let auto = k.art == Art::Autobahn && w.kanten.iter().enumerate().any(|(j, o)| j != i && matches!(o.art, Art::Autobahn | Art::Rampe) && o.punkte.windows(2).any(|q| lot(p, plus(o.um, q[0]), plus(o.um, q[1])).0 < 45.0 * 45.0));
            if p.1.abs() < crate::Z1 && !kaserne && !auto && !w.weiter(i, e) {
                enden.push((p, k.lang()));
            }
        }
    }
    // ---- from the western barracks over all that wheels can roll on
    let mut da = vec![false; w.knoten.len()];
    let start = w.kanten.iter().filter(|k| k.ort == KEINER && k.strasse()).flat_map(|k| [(k.punkte[0], k.knoten[0]), (k.punkte[k.punkte.len() - 1], k.knoten[1])]).filter(|q| q.1 != KEINER).min_by(|a, b| abstand2(a.0, crate::netz::AUSFAHRT).total_cmp(&abstand2(b.0, crate::netz::AUSFAHRT)));
    let mut stapel: Vec<u32> = start.iter().map(|s| s.1).collect();
    while let Some(k) = stapel.pop() {
        if core::mem::replace(&mut da[k as usize], true) {
            continue;
        }
        let kn = &w.knoten[k as usize];
        stapel.extend(kn.arme.iter().filter(|a| w.kanten[a.kante as usize].strasse()).flat_map(|a| w.kanten[a.kante as usize].knoten).filter(|n| *n != KEINER && !da[*n as usize]));
        if kn.auf != KEINER {
            stapel.extend(w.kanten[kn.auf as usize].knoten.iter().filter(|n| **n != KEINER && !da[**n as usize]));
        }
    }
    let mut erreicht = vec![false; l.orte.len()];
    for k in w.kanten.iter().filter(|k| k.ort != KEINER && k.strasse()) {
        erreicht[k.ort as usize] |= k.knoten.iter().any(|n| *n != KEINER && da[*n as usize]);
    }
    let allein = |weiler: bool| l.orte.iter().zip(&erreicht).filter(|(o, e)| bewohnt(o) && (o.art == OrtArt::Weiler) == weiler && !**e && !l.landschaft.insel(o.x, o.z)).map(|(o, _)| ((o.x, o.z), o.radius)).collect();
    (enden, allein(false), allein(true))
}
