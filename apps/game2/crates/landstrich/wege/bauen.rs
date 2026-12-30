//! How the net is put together: first what the places leave to the region (their roads out to where its own begin) and where their other ways reach
//! its roads; then every way cut at its junctions, the junctions worked out.

use super::*;
use crate::form::Feld;
use crate::netz::{Linie, Netz};
use crate::orte::Ort;
use crate::siedlung::linien;
use crate::typen::{Belag, Gasse};
use crate::wasser::Wasser;
use crate::{Landstrich, Werk};
use alloc::collections::BTreeMap;
use alloc::vec;

/// for each place where its ways meet the region's: about its middle, which junction
pub type Anschluesse = Vec<Vec<(P, u32)>>;

/// what of a place's ways cannot be: a path through under a railway's bridge where there is no room; a street over a motorway, through the cutting before
/// a tunnel.  They end before it
fn auseinander(netz: &Netz, orte: &mut [Ort], f: &Feld, w: &Wasser) {
    let muender = netz.muender();
    for o in orte.iter_mut() {
        let m = (o.x, o.z);
        let bruecken = &o.bestand.bruecken;
        let mut ohne: Vec<u32> = Vec::new();
        let muender: Vec<&crate::netz::Mund> = muender.iter().filter(|t| abstand(t.ort, m) < o.radius + 200.0).collect();
        let mut mehr: Vec<Gasse> = Vec::new();
        for (n, g) in o.bestand.gassen.iter_mut().enumerate().filter(|g| g.1.punkte.len() > 1) {
            let fuss = g.art == Gassenart::Fussweg;
            let zu = |p: P| {
                let q = plus(p, m);
                muender.iter().any(|m| m.davor(q, g.halb + g.gehweg)) || netz.korb.an(q.0, q.1).iter().any(|&t| {
                    let t = &netz.stuecke[t as usize];
                    let (d, s) = lot(q, t.a, t.b);
                    let r = t.halb + g.halb;
                    if t.klasse == Klasse::Bahn {
                        // (nor do a street's bridge and a railway's lie across each other over a river)
                        t.bruecke && d < (r + 3.0) * (r + 3.0) && w.fluss(q.0, q.1).is_some_and(|f| f[0] < 0.0 && f[2] > 2.0)
                            || fuss && t.bruecke && d < (r + 1.4) * (r + 1.4) && t.y[0] + (t.y[1] - t.y[0]) * s - 1.8 - f.spline(q.0, q.1) < 3.0
                    } else {
                        // (a path under a road's bridge needs its height too; one that meets the road at the bridge's end does not)
                        let h = t.y[0] + (t.y[1] - t.y[0]) * s - 1.8 - f.spline(q.0, q.1);
                        fuss && t.bruecke && d < (r + 1.4) * (r + 1.4) && h > -0.9 && h < 3.0 || t.klasse == Klasse::Autobahn && !t.bruecke && !t.tunnel && d < (r + g.gehweg + 9.0) * (r + g.gehweg + 9.0)
                    }
                })
            };
            // (a bridge goes as a whole)
            let ganz: Vec<&Vec<P>> = bruecken.iter().filter(|b| b.gasse == n as u32 && gleichmaessig(&b.linie, 3.0).into_iter().any(&zu)).map(|b| &b.linie).collect();
            let zu = |p: P| zu(p) || ganz.iter().any(|b| an_linie(b, p).0 < 1.0);
            if !gleichmaessig(&g.punkte, 3.0).into_iter().any(&zu) {
                continue;
            }
            let vorlage = Gasse { punkte: Vec::new(), ..g.clone() };
            let kurz = if fuss { 6.0 } else { 26.0 };
            let mut teile: Vec<Vec<P>> = crate::siedlung::plan::teile_wo(&g.punkte, 1.5, &|p| !zu(p)).into_iter().filter(|t| bogenmass(t) > kurz).collect();
            // (the part with its bridge keeps its number)
            if let Some(i) = teile.iter().position(|t| bruecken.iter().any(|b| b.gasse == n as u32 && an_linie(t, b.linie[0]).0 < 1.0)) {
                teile.swap(0, i);
            } else {
                ohne.push(n as u32);
            }
            let mut teile = teile.into_iter();
            let erster = teile.next().unwrap_or_default();
            mehr.extend(teile.map(|t| Gasse { punkte: t, ..vorlage.clone() }));
            g.punkte = erster;
        }
        o.bestand.gassen.extend(mehr);
        o.bestand.bruecken.retain(|b| !ohne.contains(&b.gasse));
    }
}

/// a place's footpath that goes over a road of the region ends there and begins anew: both get the road's junction
fn pfade_teilen(netz: &Netz, o: &mut Ort) {
    let m = (o.x, o.z);
    let mut mehr: Vec<Gasse> = Vec::new();
    for (n, g) in o.bestand.gassen.iter_mut().enumerate().filter(|g| g.1.art == Gassenart::Fussweg && g.1.punkte.len() > 1) {
        let mut teile: Vec<Vec<P>> = Vec::new();
        let mut l = vec![g.punkte[0]];
        for w in g.punkte.windows(2) {
            let (a, b) = (plus(w[0], m), plus(w[1], m));
            let mut quer: Vec<f32> = gleichmaessig(&[a, b], 50.0).iter().flat_map(|q| netz.korb.an(q.0, q.1)).map(|&t| &netz.stuecke[t as usize])
                .filter(|t| t.klasse.strasse() && t.klasse != Klasse::Autobahn && !t.bruecke && !t.tunnel).filter_map(|t| schnitt(a, b, t.a, t.b).map(|s| s.0)).collect();
            quer.sort_unstable_by(f32::total_cmp);
            for s in quer {
                let q = mi(w[0], w[1], s);
                if abstand(l[l.len() - 1], q) > 0.3 {
                    l.push(q);
                }
                if l.len() > 1 {
                    teile.push(core::mem::replace(&mut l, vec![q]));
                }
            }
            if abstand(l[l.len() - 1], w[1]) > 0.05 {
                l.push(w[1]);
            }
        }
        if teile.is_empty() {
            continue;
        }
        teile.push(l);
        let eigene: Vec<&crate::typen::Ortsbruecke> = o.bestand.bruecken.iter().filter(|b| b.gasse == n as u32).collect();
        teile.retain(|t| t.len() > 1 && (bogenmass(t) > 14.0 || eigene.iter().any(|b| an_linie(t, b.linie[0]).0 < 1.0)));
        let hat: Vec<bool> = teile.iter().map(|t| eigene.iter().any(|b| an_linie(t, b.linie[0]).0 < 1.0)).collect();
        // (bridges on several parts: their numbers cannot follow, the path stays whole)
        if hat.iter().filter(|h| **h).count() > 1 {
            continue;
        }
        if let Some(i) = hat.iter().position(|h| *h) {
            teile.swap(0, i);
        }
        let vorlage = Gasse { punkte: Vec::new(), ..g.clone() };
        let mut teile = teile.into_iter();
        g.punkte = teile.next().unwrap_or_default();
        mehr.extend(teile.map(|t| Gasse { punkte: t, ..vorlage.clone() }));
    }
    o.bestand.gassen.extend(mehr);
}

/// the places' roads out become the region's; their ways that end on one of its roads get a junction there
pub(crate) fn landwege(netz: &mut Netz, orte: &mut [Ort], f: &Feld, w: &Wasser, salz: u32) -> Anschluesse {
    auseinander(netz, orte, f, w);
    let mut an: Anschluesse = orte.iter().enumerate().map(|(nr, o)| o.einfahrten.iter().zip(netz.ein.get(nr).map_or(&[][..], |v| v)).filter(|e| e.1.1 != KEINER).map(|(p, e)| (*p, e.1)).collect()).collect();
    // (one that begins a step beside where the region's road comes in, moved off the rails there: exactly there, else both would end in nothing; so does one
    // that ends a step beside a street's corner)
    let genau = |orte: &mut [Ort], an: &Anschluesse| for (o, an) in orte.iter_mut().zip(an) {
        let crate::typen::Bestand { landwege, gassen, .. } = &mut o.bestand;
        for (l, _) in landwege.iter_mut().filter(|l| l.0.len() > 1) {
            let n = l.len();
            for i in [0, n - 1] {
                let p = l[i];
                let naechster = |v: &mut dyn Iterator<Item = P>, r: f32| v.map(|q| (abstand(p, q), q)).filter(|q| q.0 < r).min_by(|a, b| a.0.total_cmp(&b.0)).map(|q| q.1);
                let q = naechster(&mut an.iter().map(|a| a.0), 2.5).or_else(|| naechster(&mut gassen.iter().filter(|g| g.art <= Gassenart::Gasse && g.punkte.len() > 1).flat_map(|g| g.punkte.iter().copied()), 1.6));
                if let Some(q) = q {
                    l[i] = q;
                }
            }
        }
    };
    // (twice: what was cut off from its street because of the new roads' bridges gets another piece)
    for runde in 0..2 {
        let schon: Vec<Vec<(Vec<P>, Klasse)>> = if runde > 0 { orte.iter_mut().map(|o| core::mem::take(&mut o.bestand.landwege)).collect() } else { vec![Vec::new(); orte.len()] };
        super::anbindung::ergaenzen(netz, orte, &an, w, runde == 0);
        genau(orte, &an);
        orte.iter_mut().for_each(super::anbindung::haeuser_weg);
        let mut linien = Vec::new();
        for (nr, o) in orte.iter().enumerate() {
            for (l, k) in &o.bestand.landwege {
                let mut p: Vec<P> = l.iter().map(|p| (p.0 + o.x, p.1 + o.z)).collect();
                let mut knoten = Vec::new();
                for i in [0, l.len() - 1] {
                    let da = an[nr].iter().find(|a| abstand(a.0, l[i]) < 0.6).map(|a| a.1);
                    // (on a road that lies there already)
                    let da = da.or_else(|| {
                        let q = p[i];
                        let t = netz.korb.an(q.0, q.1).iter().map(|&t| netz.stuecke[t as usize]).find(|t| t.klasse.strasse() && t.klasse != Klasse::Autobahn && lot(q, t.a, t.b).0 < 1.0)?;
                        let (k, x, _) = netz.knoten_auf(t.strasse as usize, q);
                        an[nr].push((minus(x, (o.x, o.z)), k));
                        Some(k)
                    });
                    let k = da.unwrap_or_else(|| {
                        an[nr].push((l[i], netz.knoten));
                        netz.knoten += 1;
                        netz.knoten - 1
                    });
                    if let Some(a) = an[nr].iter().find(|a| a.1 == k) {
                        p[i] = plus(a.0, (o.x, o.z));
                    }
                    knoten.push((i as u32, k));
                }
                // (where it goes over a road that lies there already, level with it, both have a junction)
                let mut i = 1;
                while i < p.len() {
                    let (a, b) = (p[i - 1], p[i]);
                    let quer = netz.korb.an(a.0, a.1).iter().chain(netz.korb.an(b.0, b.1)).map(|&t| netz.stuecke[t as usize]).filter(|t| t.klasse.strasse() && t.klasse != Klasse::Autobahn && !t.bruecke && !t.tunnel)
                        .filter_map(|t| schnitt(a, b, t.a, t.b).map(|(s, _)| (s, t.strasse))).filter(|(s, _)| { let q = mi(a, b, *s); [p[0], p[p.len() - 1]].iter().all(|e| abstand(*e, q) > 12.0) && abstand(a, q) > 0.5 && abstand(b, q) > 0.5 })
                        .min_by(|x, y| x.0.total_cmp(&y.0));
                    if let Some((s, strasse)) = quer {
                        let (nr, q, _) = netz.knoten_auf(strasse as usize, mi(a, b, s));
                        if abstand(q, mi(a, b, s)) < 6.0 && knoten.iter().all(|x: &(u32, u32)| x.1 != nr) {
                            p.insert(i, q);
                            for x in knoten.iter_mut().filter(|x| x.0 >= i as u32) {
                                x.0 += 1;
                            }
                            knoten.push((i as u32, nr));
                            i += 1;
                        }
                    }
                    i += 1;
                }
                knoten.sort_unstable();
                linien.push(Linie { klasse: *k, p, knoten, gleise: 1, ..Linie::default() });
            }
        }
        if !linien.is_empty() {
            netz.anhaengen(f, w, salz, linien);
            // (these have bridges too)
            auseinander(netz, orte, f, w);
        }
        for (o, mut v) in orte.iter_mut().zip(schon) {
            v.append(&mut o.bestand.landwege);
            o.bestand.landwege = v;
        }
    }
    // (a road of the region that led to nowhere may lie on one of these now)
    let fest: alloc::collections::BTreeSet<u32> = an.iter().flatten().map(|a| a.1).collect();
    netz.enden_frei(&|k| fest.contains(&k));
    orte.iter_mut().for_each(|o| pfade_teilen(netz, o));
    // ---- what else of a place's ways ends on a road of the region
    for (nr, o) in orte.iter_mut().enumerate() {
        let m = (o.x, o.z);
        for g in &mut o.bestand.gassen {
            if g.punkte.len() < 2 {
                continue;
            }
            for hinten in [false, true] {
                let e = if hinten { g.punkte[g.punkte.len() - 1] } else { g.punkte[0] };
                if an[nr].iter().any(|a| abstand(a.0, e) < 0.6) {
                    continue;
                }
                let p = plus(e, m);
                let mut best = (f32::MAX, 0u32, p);
                for &t in netz.korb.an(p.0, p.1) {
                    let t = &netz.stuecke[t as usize];
                    if t.klasse.strasse() && t.klasse != Klasse::Autobahn && !t.bruecke && !t.tunnel {
                        let (d, s) = lot(p, t.a, t.b);
                        if d < best.0 && d < (t.halb + 3.0) * (t.halb + 3.0) {
                            best = (d, t.strasse, mi(t.a, t.b, s));
                        }
                    }
                }
                if best.0 == f32::MAX {
                    continue;
                }
                let (k, q, _) = netz.knoten_auf(best.1 as usize, best.2);
                let q = minus(q, m);
                an[nr].push((q, k));
                if abstand(q, e) > 0.05 {
                    if hinten { g.punkte.push(q) } else { g.punkte.insert(0, q) }
                }
            }
        }
    }
    netz.verzeichnen();
    an
}

fn mit_laengen(p: &[P]) -> Vec<f32> {
    let mut s = Vec::with_capacity(p.len());
    let mut l = 0.0;
    for i in 0..p.len() {
        if i > 0 {
            l += abstand(p[i], p[i - 1]);
        }
        s.push(l);
    }
    s
}

/// Two junctions of a place's streets so near to each other that their corners would run into each other become one, half way between them: a crossing with
/// four arms instead of two times three.  What is no longer than a step and leads nowhere goes
fn zusammenlegen(l: &Landstrich, kanten: &mut Vec<Kante>, orte: &mut [Option<(P, P)>], an_strassen: &mut [(u32, u32, u32)]) {
    let mut an: Vec<Vec<(u32, bool)>> = vec![Vec::new(); orte.len()];
    for (i, k) in kanten.iter().enumerate() {
        for e in 0..2 {
            if k.knoten[e] != KEINER {
                an[k.knoten[e] as usize].push((i as u32, e == 1));
            }
        }
    }
    let besucht: alloc::collections::BTreeSet<u32> = an_strassen.iter().map(|a| a.1).collect();
    let mut fort = vec![false; kanten.len()];
    let mut getan = vec![false; orte.len()];
    let mut kurz: Vec<usize> = (0..kanten.len()).filter(|&i| kanten[i].strasse() && kanten[i].lang() < 24.0).collect();
    kurz.sort_by(|&a, &b| kanten[a].lang().total_cmp(&kanten[b].lang()).then(a.cmp(&b)));
    for i in kurz {
        let k = &kanten[i];
        let [a, b] = k.knoten;
        if a == KEINER || b == KEINER || a == b || getan[a as usize] || getan[b as usize] || besucht.contains(&(i as u32)) {
            continue;
        }
        // (a stub)
        if k.lang() < 4.0 && (an[a as usize].len() == 1 || an[b as usize].len() == 1) {
            fort[i] = true;
            (getan[a as usize], getan[b as usize]) = (true, true);
            continue;
        }
        if k.ort == KEINER || !k.hoch.is_empty() {
            continue;
        }
        let seite = |n: u32| an[n as usize].iter().copied().filter(|x| x.0 as usize != i).collect::<Vec<_>>();
        let (va, vb) = (seite(a), seite(b));
        let breit = |v: &[(u32, bool)]| v.iter().map(|x| &kanten[x.0 as usize]).filter(|k| k.strasse()).map(|k| k.breit()).fold(0.0f32, f32::max);
        let zahl = va.iter().chain(&vb).filter(|x| kanten[x.0 as usize].strasse()).count();
        if va.is_empty() || vb.is_empty() || !(3..=5).contains(&zahl) || k.lang() > breit(&va) + breit(&vb) + 2.5 {
            continue;
        }
        const WEIT: f32 = 30.0;
        let gut = va.iter().chain(&vb).all(|&(j, hinten)| {
            let q = &kanten[j as usize];
            // (all of them of this place, no bridge right there, long enough to swing over)
            q.ort == k.ort && q.um == k.um && !fort[j as usize] && q.lang() > 12.0 && !q.hoch.iter().any(|h| if hinten { h[1] > q.lang() - WEIT } else { h[0] < WEIT })
        });
        if !gut {
            continue;
        }
        // ---- half way between them, or nearer to the one or the other
        let geht = |m: P| -> bool {
            // (nor a drive that comes in where the street would move away from it)
            let zufahrt = an_strassen.iter().filter(|x| va.iter().chain(&vb).any(|v| v.0 == x.1)).any(|x| orte[x.0 as usize].is_some_and(|o| o.0 == k.um && abstand(o.1, m) < WEIT));
            if zufahrt {
                return false;
            }
            // (no two of them side by side out of it)
            let wege: Vec<P> = va.iter().chain(&vb).map(|&(j, hinten)| { let q = &kanten[j as usize]; let t = (0.6 * q.lang()).min(20.0); einheit(minus(q.ort(if hinten { q.lang() - t } else { t }, 0.0), m)) }).collect();
            if (0..wege.len()).any(|x| (0..x).any(|y| skalar(wege[x], wege[y]) > 0.72)) {
                return false;
            }
            // (nor where a street would swing over into a house)
            let nah: Vec<&crate::typen::Trakt> = l.orte[k.ort as usize].bestand.trakte.iter().filter(|t| abstand((t.x, t.z), m) < 0.5 * (t.breit + t.tief) + WEIT + 14.0).collect();
            nah.is_empty() || !va.iter().chain(&vb).any(|&(j, hinten)| {
                let q = &kanten[j as usize];
                let (n, lang) = (q.punkte.len(), q.lang());
                let d = minus(m, if hinten { q.punkte[n - 1] } else { q.punkte[0] });
                let bis = WEIT.min(0.7 * lang);
                let breit = q.breit() + 0.3;
                (0..=(bis / 1.5) as i32).any(|i| {
                    let s = 1.5 * i as f32;
                    let t = (1.0 - s / bis).max(0.0);
                    let p = plus(q.ort(if hinten { lang - s } else { s }, 0.0), mal(d, t * t));
                    nah.iter().any(|h| { let d = minus(p, (h.x, h.z)); skalar(d, h.hin).abs() < 0.5 * h.tief + breit && kreuz(d, h.hin).abs() < 0.5 * h.breit + breit })
                })
            })
        };
        let Some(m) = [0.5f32, 0.25, 0.75, 0.0, 1.0].into_iter().map(|t| k.ort(t * k.lang(), 0.0)).find(|m| geht(*m)) else { continue };
        for (&(j, hinten), wo) in va.iter().map(|x| (x, a)).chain(vb.iter().map(|x| (x, b))) {
            let q = &mut kanten[j as usize];
            let (n, lang) = (q.punkte.len(), q.lang());
            let d = minus(m, if hinten { q.punkte[n - 1] } else { q.punkte[0] });
            let bis = WEIT.min(0.7 * lang);
            for (p, s) in q.punkte.iter_mut().zip(&q.s) {
                let t = (1.0 - if hinten { lang - s } else { *s } / bis).max(0.0);
                *p = plus(*p, mal(d, t * t));
            }
            q.s = mit_laengen(&q.punkte);
            // (what lies at a length on it lies as far from its other end)
            let mehr = if hinten { 0.0 } else { q.lang() - lang };
            for h in q.hoch.iter_mut().chain(&mut q.unter) {
                *h = [h[0] + mehr, h[1] + mehr];
            }
            let e = usize::from(hinten);
            debug_assert_eq!(q.knoten[e], wo);
            q.knoten[e] = a;
        }
        if let Some(o) = &mut orte[a as usize] {
            *o = (kanten[i].um, m);
        }
        fort[i] = true;
        (getan[a as usize], getan[b as usize]) = (true, true);
    }
    // ---- the others move up
    let mut neu = Vec::with_capacity(kanten.len());
    let mut n = 0u32;
    for f in &fort {
        neu.push(n);
        n += u32::from(!f);
    }
    for a in an_strassen {
        a.1 = neu[a.1 as usize];
    }
    let mut i = 0;
    kanten.retain(|_| { i += 1; !fort[i - 1] });
}

/// the region's roads in edges (their junctions: Netz's numbers)
fn der_region(netz: &Netz) -> Vec<Kante> {
    let mut out = Vec::new();
    for (nr, st) in netz.strassen.iter().enumerate().filter(|s| s.1.klasse.strasse()) {
        let (art, seite, rang) = match st.klasse {
            _ if st.rampe => (Art::Rampe, 1.1, 2),
            Klasse::Autobahn => (Art::Autobahn, 1.5, 0),
            Klasse::Haupt => (Art::Haupt, 1.5, 1),
            Klasse::Neben | Klasse::Bahn => (Art::Neben, 1.3, 3),
            Klasse::Weg => (Art::Weg, 0.9, 9),
            Klasse::Feldweg => (Art::Feldweg, 0.5, 14),
            Klasse::Waldweg => (Art::Waldweg, 0.5, 12),
        };
        let n = st.punkte.len();
        let mut teile: Vec<(usize, usize, [u32; 2])> = Vec::new();
        let mut von = (0usize, KEINER);
        let mut k: Vec<(u32, u32)> = st.knoten.clone();
        k.sort_unstable();
        for (i, nr) in k {
            let i = i as usize;
            if i == 0 {
                von = (0, nr);
                continue;
            }
            if i > von.0 {
                teile.push((von.0, i, [von.1, nr]));
            }
            von = (i, nr);
        }
        if von.0 < n - 1 {
            teile.push((von.0, n - 1, [von.1, KEINER]));
        }
        let mut anfang = 0.0;
        for (a, b, knoten) in teile {
            let punkte = st.punkte[a..=b].to_vec();
            let s = mit_laengen(&punkte);
            let mut hoch: Vec<[f32; 2]> = Vec::new();
            let mut unter: Vec<[f32; 2]> = Vec::new();
            for i in a + 1..=b {
                if st.bruecke[i - 1] && st.bruecke[i] || st.tunnel[i - 1] && st.tunnel[i] {
                    let h = [s[i - 1 - a], s[i - a]];
                    match hoch.last_mut() { Some(l) if l[1] == h[0] => l[1] = h[1], _ => hoch.push(h) }
                    if st.tunnel[i - 1] && st.tunnel[i] {
                        match unter.last_mut() { Some(l) if l[1] == h[0] => l[1] = h[1], _ => unter.push(h) }
                    }
                }
            }
            let lang = s[s.len() - 1];
            out.push(Kante {
                um: (0.0, 0.0),
                punkte,
                y: st.y[a..=b].to_vec(),
                s,
                profil: Profil { halb: st.halb, seite, ..Profil::default() },
                art,
                klasse: Some(st.klasse),
                gasse: None,
                rang,
                ort: KEINER,
                nr: nr as u32,
                anfang,
                knoten,
                ab: [0.0; 2],
                ende: [None; 2],
                quer: [None; 2],
                keil: [if a == 0 { st.keil[0] } else { 0.0 }, if b == n - 1 { st.keil[1] } else { 0.0 }],
                hoch,
                unter,
                quert: Vec::new(),
                offen: Default::default(),
                zebra: Vec::new(),
                spur: [false; 2],
                weit: 0.0,
                bahn: Vec::new(),
                gesperrt: false,
                durch: None,
            });
            anfang += lang;
        }
    }
    out
}

struct Oertlich {
    kanten: Vec<Kante>,
    /// its junctions' places; those of the region (its number), else KEINER; a drive or a path ends there on a street that goes on: of which
    /// Bestand::gassen
    knoten: Vec<(P, u32, u32)>,
}

/// a place's streets, drives, paths in edges: whatever crosses or touches has a junction there
fn eines_ortes(l: &Landstrich, nr: usize, an: &[(P, u32)]) -> Oertlich {
    let o = &l.orte[nr];
    let g = &o.bestand.gassen;
    let mut out = Oertlich { kanten: Vec::new(), knoten: Vec::new() };
    if g.is_empty() {
        return out;
    }
    // ---- the better first: what lies on one of them is that one
    let mut reihe: Vec<usize> = (0..g.len()).filter(|&i| g[i].punkte.len() > 1 && g[i].halb > 0.05).collect();
    reihe.sort_by(|&a, &b| g[a].art.cmp(&g[b].art).then(g[b].halb.total_cmp(&g[a].halb)).then(a.cmp(&b)));
    let r = g.iter().flat_map(|g| &g.punkte).fold(o.radius, |r, p| r.max(p.0.abs()).max(p.1.abs())) + 5.0;
    let mut netz = linien::Netz::neu(r);
    // (the decks of its bridges with their heights, for what goes under them)
    let decks: Vec<(&crate::typen::Ortsbruecke, crate::typen::Bruecke)> = o.bestand.bruecken.iter().filter(|b| b.linie.len() > 1).filter_map(|b| Some((b, crate::bruecken::ortsbruecke(l, o, b)?))).collect();
    for (t, &i) in reihe.iter().enumerate() {
        let w = &g[i];
        let mut p = w.punkte.clone();
        if w.art == Gassenart::Zufahrt {
            // (a drive that comes to a street where that is a bridge ends before it: nobody turns off from a deck)
            for hinten in [false, true] {
                if hinten {
                    p.reverse();
                }
                let unter = |q: P| o.bestand.bruecken.iter().filter(|b| b.gasse != i as u32 && b.linie.len() > 1).any(|b| { let (d, s) = an_linie(&b.linie, q); d < b.halb + w.halb + 2.0 && s > 0.1 && s < bogenmass(&b.linie) - 0.1 });
                let fort = p.iter().take_while(|q| unter(**q)).count();
                if fort > 0 && fort < p.len() {
                    // (as far as the first place that is free of it)
                    let (a, b) = (p[fort - 1], p[fort]);
                    let t = (1..10).map(|t| 0.1 * t as f32).find(|t| !unter(mi(a, b, *t))).unwrap_or(1.0);
                    p.drain(..fort);
                    if t < 0.95 {
                        p.insert(0, mi(a, b, t));
                    }
                } else if fort > 0 {
                    p.clear();
                }
                if hinten {
                    p.reverse();
                }
            }
            if p.len() < 2 || bogenmass(&p) < 4.0 {
                continue;
            }
        }
        if w.art >= Gassenart::Zufahrt {
            // (a drive begins at a street's edge, its middle is meant)
            for hinten in [false, true] {
                let e = if hinten { p[p.len() - 1] } else { p[0] };
                if let Some((d, k, s)) = netz.nah(e, 16.0, t as u16) && d > 0.3 {
                    let k = netz.k[k as usize];
                    let s_g = &g[reihe[k.typ as usize]];
                    let q = mi(netz.p[k.a as usize], netz.p[k.b as usize], s);
                    let deck = w.art == Gassenart::Zufahrt && o.bestand.bruecken.iter().any(|b| b.linie.len() > 1 && an_linie(&b.linie, q).0 < 1.5);
                    if d < s_g.halb + s_g.gehweg + 2.5 && s_g.art < w.art.max(Gassenart::Zufahrt) && !deck {
                        if hinten { p.push(q) } else { p.insert(0, q) }
                    }
                }
            }
        }
        // (what ends below a bridge's deck ends before it, a street with room to turn; a walk along the shore that goes on under one where nobody can stand
        // upright ends on both sides of it)
        let fuss = w.art == Gassenart::Fussweg;
        if !decks.is_empty() && (fuss || w.art <= Gassenart::Gasse) {
            let (rand, licht) = if fuss { (w.halb + 0.6, 2.4) } else { (w.halb + w.gehweg + 9.0, 4.4) };
            // (how much room there is below, where it is below one)
            let unter = |q: P| decks.iter().filter(|(b, _)| b.gasse != i as u32).filter_map(|(b, deck)| {
                let (d, s) = an_linie(&b.linie, q);
                if d > b.halb + rand || s < 0.1 || s > bogenmass(&b.linie) - 0.1 {
                    return None;
                }
                let decke = deck.an(s).1 - deck.bauhoehe();
                let boden = Some(decke - l.hoehe(q.0 + o.x, q.1 + o.z)).filter(|f| *f > 0.25);
                // (beside a brook it lies a metre over that, not on its bank)
                let bach = l.wasser.fluss(q.0 + o.x, q.1 + o.z).filter(|w| w[0] < 9.0).map(|w| decke - w[1] - 1.0);
                [boden, bach].into_iter().flatten().min_by(f32::total_cmp)
            }).min_by(f32::total_cmp);
            // (an end that lies on another street, on another path, or where the region's road comes in, is none; on a deck nothing ends)
            let lose = |e: P| !an.iter().any(|a| abstand(a.0, e) < 1.5)
                && !g.iter().enumerate().any(|(j, h)| j != i && h.punkte.len() > 1 && (fuss || h.art <= Gassenart::Gasse) && an_linie(&h.punkte, e).0 < 1.5 && !decks.iter().any(|(b, _)| b.gasse == j as u32 && an_linie(&b.linie, e).0 < 1.5));
            // ---- in steps: where it is, whether that is a corner of its own, how much room
            let mut v: Vec<(P, bool, Option<f32>)> = Vec::new();
            for (j, x) in p.windows(2).enumerate() {
                let n = (abstand(x[0], x[1]) / 0.8) as usize + 1;
                v.extend((usize::from(j > 0)..=n).map(|k| { let q = mi(x[0], x[1], k as f32 / n as f32); (q, k == 0 || k == n, unter(q)) }));
            }
            let mut fort = vec![false; v.len()];
            let mut k = 0;
            while k < v.len() {
                let bis = v[k..].iter().position(|x| x.2.is_none()).map_or(v.len(), |n| k + n);
                let frei = v[k..bis].iter().filter_map(|x| x.2).fold(f32::MAX, f32::min);
                if bis > k && (fuss && frei < licht || (fuss || frei < licht) && (k == 0 && lose(p[0]) || bis == v.len() && lose(p[p.len() - 1]))) {
                    fort[k..bis].fill(true);
                }
                k = bis.max(k + 1);
            }
            if fort.contains(&true) {
                let mut k = 0;
                while k < v.len() {
                    let bis = fort[k..].iter().position(|f| *f != fort[k]).map_or(v.len(), |n| k + n);
                    if !fort[k] {
                        let teil: Vec<P> = (k..bis).filter(|&m| v[m].1 || m == k || m + 1 == bis).map(|m| v[m].0).collect();
                        if teil.len() > 1 && bogenmass(&teil) > if fuss { 6.0 } else { 15.0 } {
                            netz.legen(&teil, t as u16);
                        }
                    }
                    k = bis;
                }
                continue;
            }
        }
        netz.legen(&p, t as u16);
    }
    // (two streets that begin a step apart on a third one, or on each other's ends: one junction)
    netz.ohne_tritte(9.0, &|t| g[reihe[t as usize]].art <= Gassenart::Gasse, &|p| an.iter().any(|a| abstand2(a.0, p) < 1.2 * 1.2));
    // ---- which corners are junctions
    let n = netz.p.len();
    // (for streets, for drives and paths: a street goes on where only these come to it)
    let strasse = |e: u32| g[reihe[netz.k[e as usize].typ as usize]].art <= Gassenart::Gasse;
    let mut nummern = [vec![KEINER; n], vec![KEINER; n]];
    // (which corner each junction of the region is: the nearest one that has a way)
    let mut der_region: Vec<u32> = vec![KEINER; n];
    for a in an {
        let nah = netz.ecken_nah(a.0, 1.2).into_iter().filter(|&i| netz.grad(i, u16::MAX) > 0).min_by(|&x, &y| abstand2(netz.p[x as usize], a.0).total_cmp(&abstand2(netz.p[y as usize], a.0)));
        if let Some(i) = nah {
            der_region[i as usize] = a.1;
        }
    }
    for i in 0..n {
        let k: Vec<u32> = netz.an(i as u32, u16::MAX).collect();
        if k.is_empty() {
            continue;
        }
        let aussen = Some(der_region[i]).filter(|a| *a != KEINER);
        let st: Vec<u32> = k.iter().copied().filter(|&e| strasse(e)).collect();
        let weiter = st.len() == 2 && netz.k[st[0] as usize].typ == netz.k[st[1] as usize].typ && aussen.is_none();
        if weiter && k.len() == 2 {
            continue;
        }
        if st.is_empty() && k.len() == 2 && netz.k[k[0] as usize].typ == netz.k[k[1] as usize].typ && aussen.is_none() {
            continue;
        }
        let nr = out.knoten.len() as u32;
        out.knoten.push((netz.p[i], aussen.unwrap_or(KEINER), if weiter { reihe[netz.k[st[0] as usize].typ as usize] as u32 } else { KEINER }));
        nummern[1][i] = nr;
        if !weiter {
            nummern[0][i] = nr;
        }
    }
    // ---- the chains between them
    let mut getan = vec![false; netz.k.len()];
    // (a line that runs back over itself is there once)
    let mut da: alloc::collections::BTreeSet<(u32, u32)> = Default::default();
    for (i, k) in netz.k.iter().enumerate() {
        getan[i] = !da.insert((k.a.min(k.b), k.a.max(k.b)));
    }
    for runde in 0..2 {
        for e in 0..netz.k.len() as u32 {
            let k = netz.k[e as usize];
            let nummer = &nummern[usize::from(!strasse(e))];
            if getan[e as usize] || runde == 0 && nummer[k.a as usize] == KEINER && nummer[k.b as usize] == KEINER {
                continue;
            }
            let start = if nummer[k.a as usize] != KEINER || runde == 1 { k.a } else { k.b };
            let mut kette = vec![start];
            let (mut m, mut e) = (start, e);
            loop {
                getan[e as usize] = true;
                m = netz.gegen(e, m);
                kette.push(m);
                if nummer[m as usize] != KEINER || m == start {
                    break;
                }
                let Some(w) = netz.an(m, u16::MAX).find(|&x| x != e && !getan[x as usize] && netz.k[x as usize].typ == k.typ) else { break };
                e = w;
            }
            // (as its street's points run: right and left stay what they were)
            let gi = reihe[k.typ as usize];
            let w = &g[gi];
            let punkte: Vec<P> = kette.iter().map(|&i| netz.p[i as usize]).collect();
            let (a, b) = (an_linie(&w.punkte, punkte[0]).1, an_linie(&w.punkte, punkte[1]).1);
            let mut knoten = [nummer[kette[0] as usize], nummer[kette[kette.len() - 1] as usize]];
            let mut punkte = punkte;
            let mut anfang = a;
            if b < a {
                punkte.reverse();
                knoten.reverse();
                anfang = an_linie(&w.punkte, punkte[0]).1;
            }
            let s = mit_laengen(&punkte);
            if s[s.len() - 1] < 0.05 {
                continue;
            }
            let art = match w.belag {
                Belag::Asphalt if w.markiert => Art::Strich,
                Belag::Asphalt => Art::Asphalt,
                Belag::Pflaster => Art::Pflaster,
                Belag::Kopfstein => Art::Kopfstein,
                Belag::Platten => Art::Platten,
                Belag::Kies => Art::Kies,
                Belag::Erde => Art::Erde,
            };
            let rang = match w.art { Gassenart::Hauptstrasse | Gassenart::Allee => 4, Gassenart::Strasse => 6, Gassenart::Gasse => 8, Gassenart::Zufahrt => 11, Gassenart::Fussweg => 13 };
            out.kanten.push(Kante {
                um: (o.x, o.z),
                punkte,
                y: Vec::new(),
                s,
                profil: Profil { halb: w.halb, seite: w.gehweg, bord: w.gehweg > 0.05, gruen: w.gruen, mitte: w.mitte, parken: w.parken },
                art,
                klasse: None,
                gasse: Some(w.art),
                rang,
                ort: nr as u32,
                nr: gi as u32,
                anfang,
                knoten,
                ab: [0.0; 2],
                ende: [None; 2],
                quer: [None; 2],
                keil: [0.0; 2],
                hoch: Vec::new(),
                unter: Vec::new(),
                quert: Vec::new(),
                offen: Default::default(),
                zebra: Vec::new(),
                spur: [false; 2],
                weit: 0.0,
                bahn: Vec::new(),
                gesperrt: false,
                durch: None,
            });
        }
    }
    // ---- over water
    for b in &o.bestand.bruecken {
        let Some(br) = crate::bruecken::ortsbruecke(l, o, b) else { continue };
        for k in out.kanten.iter_mut().filter(|k| k.nr == b.gasse || k.gasse == Some(Gassenart::Fussweg) && g[b.gasse as usize].art == Gassenart::Fussweg) {
            ueber(k, &br);
        }
    }
    out
}

/// an edge goes over a bridge: from bank to bank as high as its deck
fn ueber(k: &mut Kante, b: &crate::typen::Bruecke) {
    let n = b.linie.len();
    let p = |i: usize| minus(b.linie[i].0, k.um);
    let ((da, s0), (de, s1)) = (an_linie(&k.punkte, p(0)), an_linie(&k.punkte, p(n - 1)));
    if da > 1.0 && de > 1.0 || (s1 - s0).abs() < 1.0 {
        return;
    }
    // (a part of it, where a junction lies on it; but along it, not somewhere else)
    let linie: Vec<P> = b.linie.iter().map(|q| minus(q.0, k.um)).collect();
    if (1..4).any(|i| an_linie(&linie, k.ort(s0 + (s1 - s0) * i as f32 / 4.0, 0.0)).0 > 1.0) {
        return;
    }
    let (lo, hi) = (s0.min(s1), s0.max(s1));
    let mut neu: Vec<(f32, P)> = k.s.iter().copied().zip(k.punkte.iter().copied()).filter(|q| (q.0 - lo).abs() > 0.3 && (q.0 - hi).abs() > 0.3).collect();
    neu.extend([(lo, k.ort(lo, 0.0)), (hi, k.ort(hi, 0.0))]);
    // (where the deck bends upwards its surface does; a junction may lie on the deck, then this way has only a part of it)
    for q in linie.iter() {
        let (d, s) = an_linie(&k.punkte, *q);
        if d < 1.0 && s > lo + 0.3 && s < hi - 0.3 && neu.iter().all(|x| (x.0 - s).abs() > 0.3) {
            neu.push((s, k.ort(s, 0.0)));
        }
    }
    neu.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let alt = core::mem::take(&mut k.y);
    let alt_s = core::mem::take(&mut k.s);
    let hoehe = |m: f32| {
        let mut w = 0.0;
        for q in b.linie.windows(2) {
            let l = abstand(q[0].0, q[1].0).max(1e-4);
            if m <= w + l {
                return q[0].1 + (q[1].1 - q[0].1) * ((m - w) / l).clamp(0.0, 1.0);
            }
            w += l;
        }
        b.linie[n - 1].1
    };
    k.y = neu.iter().map(|&(s, q)| {
        if s > lo - 0.01 && s < hi + 0.01 {
            hoehe(an_linie(&linie, q).1)
        } else if alt.is_empty() {
            f32::NAN
        } else {
            alt[alt_s.partition_point(|v| *v < s - 0.01).min(alt.len() - 1)]
        }
    }).collect();
    k.punkte = neu.into_iter().map(|q| q.1).collect();
    k.s = mit_laengen(&k.punkte);
    k.hoch.push([lo, hi]);
}

/// The footbridges whose ends hang over the bank's slope: the bank falls off steeply down to the water, a path on it would drop before the deck begins.
/// Which bridge, at its last point or its first, the piece of deck it lacks as far as the ground is as high as it
pub(crate) fn stege_bis_ans_land(l: &Landstrich) -> Vec<(u32, bool, crate::typen::Bruecke)> {
    let mut v = Vec::new();
    for (nr, b) in l.wege.bruecken.iter().enumerate().filter(|b| b.1.halb < 2.5 && b.1.linie.len() > 1) {
        for ende in [false, true] {
            let n = b.linie.len();
            let ((e, y), (vor, _)) = if ende { (b.linie[n - 1], b.linie[n - 2]) } else { (b.linie[0], b.linie[1]) };
            let d = einheit(minus(e, vor));
            let da = (0..7).map(|i| 0.5 * i as f32).find(|s| { let q = hin(e, d, *s); l.hoehe(q.0, q.1) > y - HUB - 0.12 });
            if let Some(s) = da.filter(|s| *s > 0.0) {
                v.push((nr as u32, ende, crate::typen::Bruecke { linie: vec![(e, y), (hin(e, d, s + 0.3), y)], ..b.clone() }));
            }
        }
    }
    v
}

impl Wegenetz {
    /// a footbridge's deck goes on by a piece at one end, the path there lies on it (stege_bis_ans_land)
    pub(crate) fn steg_weiter(&mut self, nr: u32, ende: bool, stueck: &crate::typen::Bruecke) {
        let um = stueck.linie[0].0;
        for k in self.kanten.iter_mut().filter(|k| k.gasse == Some(Gassenart::Fussweg) && k.punkte.iter().any(|p| abstand(plus(*p, k.um), um) < 60.0)) {
            ueber(k, stueck);
        }
        let b = &mut self.bruecken[nr as usize];
        let s = abstand(um, stueck.linie[1].0);
        if ende {
            b.linie.push(stueck.linie[1]);
        } else {
            b.linie.insert(0, stueck.linie[1]);
            b.pfeiler.iter_mut().for_each(|p| *p += s);
            b.offen.iter_mut().flatten().for_each(|o| *o = o.map(|v| v + s));
            b.luecke = b.luecke.map(|l| l.map(|v| v + s));
        }
    }

    /// where two streets meet on a bridge, or theirs cross each other over the water, neither has a parapet across the other (as Netz::offen for the region's)
    fn gelaender(&mut self) {
        let kaesten: Vec<[f32; 4]> = self.kanten.iter().map(|k| { let r = k.breit() + 1.0; let b = crate::geo::kasten(&k.punkte); [b[0] + k.um.0 - r, b[1] + k.um.1 - r, b[2] + k.um.0 + r, b[3] + k.um.1 + r] }).collect();
        let korb = crate::Verzeichnis::mit(100.0, &kaesten);
        // (the edge nearest to a place: how far beside its middle, how high it lies there)
        let an = |k: &Kante, p: P| {
            let (d, s) = an_linie(&k.punkte, minus(p, k.um));
            (d, k.hoehe(s), k.breite(s)[0])
        };
        let offen: Vec<[Vec<[f32; 2]>; 2]> = self.bruecken.iter().map(|b| {
            let mut v: [Vec<[f32; 2]>; 2] = Default::default();
            let lang = b.lang();
            let (m, _, _) = b.an(0.5 * lang);
            let eigen = korb.an(m.0, m.1).iter().map(|&k| &self.kanten[k as usize]).filter(|k| k.strasse() || k.ort != KEINER).map(|k| (an(k, m).0, (k.ort, k.nr))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|q| q.1);
            let n = (lang / 0.5) as usize + 1;
            for i in 0..=n {
                let s = lang * i as f32 / n as f32;
                let (p, y, hin) = b.an(s);
                for (seite, z) in [(0, 1.0f32), (1, -1.0)] {
                    let q = plus(p, mal(innen(hin), z * (b.halb - 0.2)));
                    let da = korb.an(q.0, q.1).iter().map(|&k| &self.kanten[k as usize]).any(|k| {
                        Some((k.ort, k.nr)) != eigen && k.strasse() && { let (d, h, r) = an(k, q); d < r + 0.3 && (h - y).abs() < 1.5 }
                    });
                    if da {
                        match v[seite].last_mut() {
                            Some(o) if s - o[1] < 2.0 => o[1] = s,
                            _ => v[seite].push([s, s]),
                        }
                    }
                }
            }
            v
        }).collect();
        for (b, o) in self.bruecken.iter_mut().zip(offen) {
            b.offen = o;
        }
        // ---- a path's bridge that begins in the middle of a road begins at its edge
        let neu: Vec<Vec<(P, f32)>> = self.bruecken.iter().map(|b| {
            let mut p = b.linie.clone();
            for _ in 0..2 {
                p.reverse();
                let (Some(&(q, y)), true) = (p.last(), p.len() > 1 && b.halb < 3.2) else { continue };
                let auf = korb.an(q.0, q.1).iter().map(|&k| &self.kanten[k as usize]).filter(|k| k.strasse()).find_map(|k| {
                    let (d, s) = an_linie(&k.punkte, minus(q, k.um));
                    let r = k.breite(s)[0] + 0.3;
                    (d < r && !k.oben(s) && (k.hoehe(s) - y).abs() < 1.5).then_some((k, r))
                });
                let Some((k, r)) = auf else { continue };
                // (along it to where it has left the carriageway)
                let g = gleichmaessig(&p.iter().rev().map(|p| p.0).collect::<Vec<_>>(), 0.5);
                let Some(raus) = g.iter().copied().find(|g| an_linie(&k.punkte, minus(*g, k.um)).0 >= r) else { continue };
                let lage = an_linie(&p.iter().rev().map(|p| p.0).collect::<Vec<_>>(), raus).1;
                let ganz: f32 = p.windows(2).map(|w| abstand(w[0].0, w[1].0)).sum();
                if ganz - lage < 2.0 {
                    continue;
                }
                let mut w = 0.0;
                while p.len() > 1 {
                    let (a, c) = (p[p.len() - 1], p[p.len() - 2]);
                    let l = abstand(a.0, c.0);
                    if w + l > lage {
                        let t = (lage - w) / l.max(0.01);
                        let n = p.len() - 1;
                        p[n] = (mi(a.0, c.0, t), a.1 + (c.1 - a.1) * t);
                        break;
                    }
                    w += l;
                    p.pop();
                }
            }
            p
        }).collect();
        for (b, n) in self.bruecken.iter_mut().zip(neu) {
            // (its piers are counted from its first point)
            let um = b.linie.first().zip(n.first()).map_or(0.0, |(a, c)| abstand(a.0, c.0));
            b.linie = n;
            let lang = b.lang();
            b.pfeiler = b.pfeiler.iter().map(|s| s - um).filter(|s| *s > 1.0 && *s < lang - 1.0).collect();
            for v in b.offen.iter_mut().flatten() {
                *v = [v[0] - um, v[1] - um];
            }
        }
    }

    /// the net of a land whose places stand and whose roads have their heights
    pub(crate) fn neu(l: &Landstrich, an: &Anschluesse, werk: &Werk) -> Wegenetz {
        let mut w = Wegenetz { kanten: der_region(&l.netz), ..Wegenetz::default() };
        // ---- the junctions: the region's have their numbers, the places' new ones
        let mut orte_k: Vec<Option<(P, P)>> = vec![None; l.netz.knoten as usize];
        // (where a drive or a path meets a street that goes on: which junction, which place's which street)
        let mut an_strassen: Vec<(u32, u32, u32)> = Vec::new();
        for k in &w.kanten {
            for (i, nr) in k.knoten.iter().enumerate() {
                if *nr != KEINER {
                    orte_k[*nr as usize].get_or_insert((k.um, if i == 0 { k.punkte[0] } else { k.punkte[k.punkte.len() - 1] }));
                }
            }
        }
        for (ort, mut o) in werk.alle(l.orte.len(), &|nr| eines_ortes(l, nr, &an[nr])).into_iter().enumerate() {
            let ab = w.kanten.len() as u32;
            let nummern: Vec<u32> = o.knoten.iter().map(|k| {
                if k.1 != KEINER {
                    return k.1;
                }
                orte_k.push(None);
                orte_k.len() as u32 - 1
            }).collect();
            for k in &mut o.kanten {
                for (i, nr) in k.knoten.iter_mut().enumerate() {
                    if *nr != KEINER {
                        *nr = nummern[*nr as usize];
                        let p = if i == 0 { k.punkte[0] } else { k.punkte[k.punkte.len() - 1] };
                        // (a place's own frame is the finer one)
                        orte_k[*nr as usize] = Some((k.um, p));
                    }
                }
            }
            for (k, nr) in o.knoten.iter().zip(&nummern).filter(|k| k.0.2 != KEINER) {
                // (the edge of that street it lies on)
                let nah = o.kanten.iter().enumerate().filter(|e| e.1.nr == k.2).map(|(i, e)| (an_linie(&e.punkte, k.0), i)).min_by(|a, b| a.0.0.total_cmp(&b.0.0));
                if let Some(((_, _), i)) = nah {
                    an_strassen.push((*nr, ab + i as u32, ort as u32));
                }
            }
            w.kanten.extend(o.kanten);
        }
        zusammenlegen(l, &mut w.kanten, &mut orte_k, &mut an_strassen);
        w.knoten = orte_k.into_iter().map(|p| { let (um, p) = p.unwrap_or(((0.0, 0.0), (0.0, 0.0))); Knoten { um, p, y: f32::NAN, art: Knotenart::Ende, auf: KEINER, ampel: false, insel: 0.0, arme: Vec::new(), r: 0.0, erster: 0, zahl: 0, drei: (0, 0) } }).collect();
        for (k, e, _) in an_strassen {
            w.knoten[k as usize].auf = e;
        }
        for (i, k) in w.kanten.iter().enumerate() {
            for (e, nr) in k.knoten.iter().enumerate() {
                if *nr != KEINER {
                    w.knoten[*nr as usize].arme.push(Arm { kante: i as u32, hinten: e == 1, mit: true });
                }
            }
        }
        w.bruecken = l.ortsbruecken();
        w.kreisel(l, werk);
        w.profile(l, werk);
        w.formen(werk);
        w.absenken(l);
        w.regeln(l);
        w.zwickel_suchen(&l.netz);
        w.gelaender();
        // ---- where everything lies
        for (i, k) in w.kanten.iter().enumerate() {
            w.stuecke.extend((1..k.punkte.len()).map(|q| (i as u32, q as u32)));
        }
        w.korb = Verzeichnis::mit(50.0, &w.stuecke.iter().map(|&(i, q)| {
            let k = &w.kanten[i as usize];
            let (a, b) = (k.punkte[q as usize - 1], k.punkte[q as usize]);
            let breit = |e: Option<[f32; 2]>| e.map_or(0.0, |e| e[0] + e[1]);
            let r = (k.profil.halb + k.profil.seite).max(breit(k.ende[0])).max(breit(k.ende[1])) + 8.0;
            [k.um.0 + a.0.min(b.0) - r, k.um.1 + a.1.min(b.1) - r, k.um.0 + a.0.max(b.0) + r, k.um.1 + a.1.max(b.1) + r]
        }).collect::<Vec<_>>());
        w.knotenkorb = Verzeichnis::mit(50.0, &w.knoten.iter().map(|k| { let (x, z, r) = (k.um.0 + k.p.0, k.um.1 + k.p.1, k.r); if k.zahl == 0 { [crate::X1 + 1e5, crate::Z1 + 1e5, crate::X1 + 1e5, crate::Z1 + 1e5] } else { [x - r, z - r, x + r, z + r] } }).collect::<Vec<_>>());
        w.sohlen_verzeichnen(werk);
        for b in l.netz.bruecken.iter().filter(|b| b.luecke.is_some() && b.klasse.strasse()) {
            // (the edge that goes over its middle at that height)
            let (m, y, _) = b.an(0.5 * b.lang());
            let kante = w.korb.an(m.0, m.1).iter().map(|&t| w.stuecke[t as usize]).filter_map(|(i, q)| {
                let k = &w.kanten[i as usize];
                let (d, t) = lot(m, plus(k.punkte[q as usize - 1], k.um), plus(k.punkte[q as usize], k.um));
                let s = k.s[q as usize - 1] + (k.s[q as usize] - k.s[q as usize - 1]) * t;
                (d < 4.0 && (k.hoehe(s) - y).abs() < 1.0).then_some((d, i))
            }).min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, i)) = kante {
                w.kanten[i as usize].gesperrt = true;
            }
        }
        w.durchfahrten(l);
        w
    }

    /// every junction: who takes part, how the edges begin there, its outline
    fn formen(&mut self, werk: &Werk) {
        // (the edges of a junction in one frame: a place's streets and the region's road that goes on in one)
        struct Neu {
            art: Knotenart,
            y: f32,
            arme: Vec<Arm>,
            ab: Vec<f32>,
            ende: Vec<(Arm, Option<[f32; 2]>, Option<P>)>,
            ecken: Vec<(Vec<[f32; 3]>, Vec<[f32; 3]>, bool)>,
            eng: bool,
        }
        let w = &*self;
        // ---- a short edge between two junctions: the one that needs more of it gets more
        let raum: Vec<[f32; 2]> = {
            let mut braucht = vec![[0.0f32; 2]; w.kanten.len()];
            let kurz = |a: &Arm| w.kanten[a.kante as usize].lang() < 70.0;
            let v: Vec<Vec<(Arm, f32)>> = werk.alle(w.knoten.len(), &|n| {
                let kn = &w.knoten[n];
                let mut arme: Vec<Arm> = kn.arme.iter().copied().filter(|a| w.kanten[a.kante as usize].strasse()).collect();
                if arme.len() < 3 || kn.insel > 0.0 || !arme.iter().any(kurz) {
                    return Vec::new();
                }
                let kopien: Vec<Kante> = arme.iter().map(|a| { let k = &w.kanten[a.kante as usize]; let d = minus(k.um, kn.um); Kante { um: kn.um, punkte: k.punkte.iter().map(|p| plus(*p, d)).collect(), ..k.clone() } }).collect();
                let mut reihe: Vec<usize> = (0..arme.len()).collect();
                let blick = |i: usize| form::Blick { k: &kopien[i], hinten: arme[i].hinten };
                let winkel = |i: usize| { let d = blick(i).weg(); crate::math::atan2(d.1, d.0) };
                reihe.sort_by(|&a, &b| winkel(a).total_cmp(&winkel(b)).then(a.cmp(&b)));
                let b = form::bedarf(&reihe.iter().map(|&i| blick(i)).collect::<Vec<_>>());
                arme = reihe.iter().map(|&i| arme[i]).collect();
                arme.into_iter().zip(b).collect()
            });
            for (a, b) in v.into_iter().flatten() {
                braucht[a.kante as usize][usize::from(a.hinten)] = b;
            }
            w.kanten.iter().zip(braucht).map(|(k, b)| {
                let l = k.lang();
                if k.knoten[0] == KEINER || k.knoten[1] == KEINER {
                    return [l - 0.5; 2];
                }
                let frei = l - 0.4 - b[0] - b[1];
                if frei > 0.0 { [b[0] + 0.5 * frei, b[1] + 0.5 * frei] } else { let g = (l - 0.4).max(0.2) / (b[0] + b[1]).max(0.1); [g * b[0], g * b[1]] }
            }).collect()
        };
        let neu: Vec<Neu> = werk.alle(w.knoten.len(), &|n| {
            let kn = &w.knoten[n];
            let mut aus = Neu { art: Knotenart::Ende, y: f32::NAN, arme: kn.arme.clone(), ab: Vec::new(), ende: Vec::new(), ecken: Vec::new(), eng: false };
            if kn.arme.is_empty() {
                return aus;
            }
            // (all about this junction's frame)
            let kopien: Vec<Kante> = kn.arme.iter().map(|a| {
                let k = &w.kanten[a.kante as usize];
                if k.um == kn.um { return k.clone(); }
                let d = minus(k.um, kn.um);
                Kante { um: kn.um, punkte: k.punkte.iter().map(|p| plus(*p, d)).collect(), ..k.clone() }
            }).collect();
            let blick = |i: usize| form::Blick { k: &kopien[i], hinten: kn.arme[i].hinten };
            let strasse = |i: usize| kopien[i].strasse();
            // ---- drives and paths that come to a street end at its edge
            let auf = (kn.auf != KEINER).then(|| &w.kanten[kn.auf as usize]);
            let zahl = (0..kopien.len()).filter(|&i| strasse(i)).count();
            let fahrbar = (0..kopien.len()).filter(|&i| kopien[i].gasse != Some(Gassenart::Fussweg)).count();
            let mit = |i: usize| if auf.is_some() { false } else if zahl >= 2 { strasse(i) } else if zahl == 1 || fahrbar >= 1 { kopien[i].gasse != Some(Gassenart::Fussweg) } else { true };
            let mut reihe: Vec<usize> = (0..kopien.len()).filter(|&i| mit(i)).collect();
            let winkel = |i: usize| { let d = blick(i).weg(); crate::math::atan2(d.1, d.0) };
            reihe.sort_by(|&a, &b| winkel(a).total_cmp(&winkel(b)).then(a.cmp(&b)));
            let neben: Vec<usize> = (0..kopien.len()).filter(|&i| !mit(i)).collect();
            aus.arme = reihe.iter().map(|&i| Arm { mit: true, ..kn.arme[i] }).chain(neben.iter().map(|&i| Arm { mit: false, ..kn.arme[i] })).collect();
            let blicke: Vec<form::Blick> = reihe.iter().map(|&i| blick(i)).collect();
            // (on the ground if one of them soon is)
            let boden = blicke.iter().any(|b| (0..6).any(|t| b.y((5.0 * t as f32).min(b.k.lang())).is_nan()));
            aus.y = if boden { f32::NAN } else { blicke.first().map_or(f32::NAN, |b| b.y(0.0)) };
            aus.ab = vec![0.0; reihe.len()];
            match blicke.len() {
                0 => {}
                1 => {
                    let k = blicke[0].k;
                    let offen = !neben.is_empty() && !k.strasse();
                    if (k.strasse() || k.gasse == Some(Gassenart::Zufahrt) && false) && !offen {
                        let r = match (k.gasse, k.art) { (Some(Gassenart::Gasse), _) => 6.6, (Some(_), _) => 8.6, (None, Art::Waldweg | Art::Weg) => 7.0, _ => 8.5 };
                        aus.art = Knotenart::Wende;
                        let (ab, e) = form::wende(kn.p, &blicke[0], r, boden);
                        aus.ab[0] = ab;
                        aus.ecken.push(e);
                    }
                }
                2 => {
                    let (a, b) = (blicke[0], blicke[1]);
                    let cos = skalar(a.weg(), b.weg());
                    if cos < -0.80 {
                        // ---- they go on in each other: as wide as each other there, across the same way
                        aus.art = Knotenart::Uebergang;
                        let (pa, pb) = (a.k.profil, b.k.profil);
                        let m = [0.5 * (pa.halb + pb.halb), if pa.seite < 0.05 || pb.seite < 0.05 { 0.0 } else { 0.5 * (pa.seite + pb.seite) }];
                        let d = einheit(minus(b.richtung(0.0), a.richtung(0.0)));
                        for (i, (x, v)) in [(a, -1.0f32), (b, 1.0)].into_iter().enumerate() {
                            // (its own right: along its points)
                            let laengs = mal(d, v * if x.hinten { -1.0 } else { 1.0 });
                            let c = skalar(laengs, mal(x.richtung(0.0), if x.hinten { -1.0 } else { 1.0 })).clamp(0.6, 1.0);
                            aus.ende.push((aus.arme[i], Some(m), Some(mal(innen(laengs), 1.0 / c))));
                        }
                    }
                }
                _ => {}
            }
            if kn.insel > 0.0 {
                aus.art = Knotenart::Kreisverkehr;
                (aus.ab, aus.ecken) = form::kreisel(kn.p, &blicke, boden);
            }
            if aus.ecken.is_empty() && aus.ende.is_empty() && blicke.len() > 1 {
                aus.art = if blicke.len() == 3 { Knotenart::Einmuendung } else { Knotenart::Kreuzung };
                let platz: Vec<f32> = reihe.iter().map(|&i| raum[kn.arme[i].kante as usize][usize::from(kn.arme[i].hinten)]).collect();
                let (ab, ecken, eng) = form::formen(kn.p, &blicke, boden, &platz);
                (aus.ab, aus.ecken, aus.eng) = (ab, ecken, eng);
                if blicke.iter().all(|b| !b.k.strasse()) && form::verschlungen(&aus.ecken.iter().flat_map(|e| e.0.iter().map(|p| (p[0], p[1]))).collect::<Vec<_>>()) {
                    (aus.ab, aus.ecken) = form::plaetzchen(kn.p, &blicke, boden);
                }
            }
            // ---- how far a drive or a path keeps off: out of all that lies there
            for &i in &neben {
                let x = blick(i);
                let l = x.k.lang();
                let mut t = 0.0f32;
                let liegt = |p: P| auf.is_some_and(|y| y.punkte.windows(2).any(|w| { let r = y.profil.halb + y.profil.seite; lot(p, w[0], w[1]).0 < r * r })) || reihe.iter().any(|&j| { let y = &kopien[j]; if !y.strasse() && strasse_da(zahl) { return false; } y.punkte.windows(2).any(|w| { let r = y.profil.halb + y.profil.seite; lot(p, w[0], w[1]).0 < r * r }) });
                while t < l && liegt(x.ort(t, 0.0)) {
                    t += 0.5;
                }
                aus.ab.push(t.min(l));
            }
            aus
        });
        fn strasse_da(n: usize) -> bool { n > 0 }
        for (n, x) in neu.into_iter().enumerate() {
            for (a, ab) in x.arme.iter().zip(&x.ab) {
                self.kanten[a.kante as usize].ab[usize::from(a.hinten)] = *ab;
            }
            for (a, e, q) in x.ende {
                let k = &mut self.kanten[a.kante as usize];
                (k.ende[usize::from(a.hinten)], k.quer[usize::from(a.hinten)]) = (e, q);
            }
            let kn = &mut self.knoten[n];
            (kn.art, kn.y, kn.arme) = (x.art, x.y, x.arme);
            if kn.auf != KEINER {
                kn.art = Knotenart::Ueberweg;
            }
            if x.ecken.is_empty() {
                continue;
            }
            let ab = self.punkte.len();
            self.ecken.extend([(ab >> 16) as u16, (ab & 0xFFFF) as u16]);
            (kn.erster, kn.zahl) = (self.ecken.len() as u32, x.ecken.len() as u16);
            let mut r = 0.0f32;
            for (i, a, bord) in x.ecken {
                self.ecken.push(i.len() as u16 | if bord { 0x8000 } else { 0 });
                r = i.iter().chain(&a).map(|p| p[0] * p[0] + p[1] * p[1]).fold(r, f32::max);
                self.punkte.extend(i);
                self.punkte.extend(a);
            }
            kn.r = sqrt_fast(r) + 0.1;
            let _ = x.eng;
        }
    }

    /// where streets of some breadth meet and there is room round them: here and there a roundabout
    fn kreisel(&mut self, l: &Landstrich, werk: &Werk) {
        let w = &*self;
        let frei = form::KREISEL[0] + 4.0;
        // (whose edges are a place's: they lie one after the other)
        let mut ab: Vec<(usize, usize)> = vec![(0, 0); l.orte.len()];
        for (i, k) in w.kanten.iter().enumerate().filter(|k| k.1.ort != KEINER) {
            let e = &mut ab[k.ort as usize];
            if e.1 == 0 { e.0 = i; }
            e.1 = i + 1;
        }
        let ja = werk.alle(w.knoten.len(), &|n| {
            let kn = &w.knoten[n];
            if !(3..=5).contains(&kn.arme.len()) || kn.auf != KEINER || crate::noise::rand01(n as i32, 3, l.salz ^ 0x2E3) > 0.45 {
                return false;
            }
            let arme: Vec<form::Blick> = kn.arme.iter().map(|a| w.arm(a)).collect();
            let ort = arme[0].k.ort;
            let gut = |a: &form::Blick| a.k.ort == ort && a.k.strasse() && a.k.gasse.is_some_and(|g| g <= Gassenart::Strasse) && a.k.profil.mitte < 0.05 && a.k.lang() > 2.0 * form::KREISEL_AB + 6.0 && !(0..=6).any(|i| a.k.oben(a.s(5.0 * i as f32)));
            if ort == KEINER || !arme.iter().all(gut) || arme.iter().filter(|a| a.k.profil.halb > 4.0).count() < 2 {
                return false;
            }
            let mut winkel: Vec<f32> = arme.iter().map(|a| { let d = a.weg(); crate::math::atan2(d.1, d.0) }).collect();
            winkel.sort_unstable_by(f32::total_cmp);
            if (0..winkel.len()).any(|i| { let d = winkel[(i + 1) % winkel.len()] - winkel[i]; (if d < 0.0 { d + core::f32::consts::TAU } else { d }) < 0.95 }) {
                return false;
            }
            // (nothing else in its ring: no building, no other way, no water, no rails)
            let o = &l.orte[ort as usize];
            let p = kn.p;
            let haus = o.bestand.haeuser.iter().any(|h| abstand((h.x, h.z), p) < h.r + frei && o.bestand.teile(h).iter().any(|t| { let (u, v) = t.innen(p.0, p.1); let (a, b) = ((u.abs() - 0.5 * t.breit).max(0.0), (v.abs() - 0.5 * t.tief).max(0.0)); a * a + b * b < frei * frei }));
            let g = plus(kn.um, p);
            let fremd = w.kanten[ab[ort as usize].0..ab[ort as usize].1].iter().enumerate().any(|(i, k)| k.ort == ort && !kn.arme.iter().any(|a| a.kante as usize == ab[ort as usize].0 + i) && k.punkte.windows(2).any(|s| { let r = frei + k.profil.halb + k.profil.seite; lot(p, s[0], s[1]).0 < r * r }));
            !haus && !fremd && !l.wasser.nass(g.0, g.1, frei + 2.0) && l.netz.nah(g.0, g.1, 0.0) > frei + 4.0
        });
        for (k, ja) in self.knoten.iter_mut().zip(ja) {
            if ja {
                k.insel = form::KREISEL[1];
            }
        }
    }

    /// lights where great streets meet in a city; painted ways over the streets for those on foot
    fn regeln(&mut self, l: &Landstrich) {
        use crate::orte::OrtArt;
        for n in 0..self.knoten.len() {
            let k = &self.knoten[n];
            let arme: Vec<(Arm, f32, Option<Gassenart>, u32)> = k.arme.iter().filter(|a| a.mit).map(|a| { let e = &self.kanten[a.kante as usize]; (*a, e.profil.halb, e.gasse, e.ort) }).collect();
            if arme.len() < 3 || k.insel > 0.0 || arme.iter().any(|a| a.2.is_none()) {
                continue;
            }
            let ort = arme[0].3;
            let gross = l.orte[ort as usize].art == OrtArt::Grossstadt;
            let breit = arme.iter().filter(|a| a.1 >= 5.0 && a.2 <= Some(Gassenart::Allee)).count();
            let wurf = crate::noise::rand01(n as i32, 7, 0x2E1);
            let ampel = if gross { breit >= 3 } else { breit >= 3 && wurf < 0.5 };
            self.knoten[n].ampel = ampel;
            for (a, halb, art, _) in arme {
                // (at lights always; else where many walk, here and there)
                if halb < 3.9 || !ampel && (art > Some(Gassenart::Strasse) || crate::noise::rand01(n as i32, 11 + a.kante as i32, 0x2E2) > if gross { 0.22 } else { 0.12 }) {
                    continue;
                }
                let e = &mut self.kanten[a.kante as usize];
                let (ab, lang) = (e.ab, e.lang());
                // (where lights rule and there is green in its middle: a lane for those who turn left)
                if ampel && e.profil.mitte > 0.8 && lang - ab[0] - ab[1] > 2.6 * SPUR && !e.hoch.iter().any(|h| if a.hinten { h[1] > lang - ab[1] - SPUR } else { h[0] < ab[0] + SPUR }) {
                    e.spur[usize::from(a.hinten)] = true;
                }
                if !e.profil.bord || lang - ab[0] - ab[1] < 16.0 {
                    continue;
                }
                let t = ab[usize::from(a.hinten)] + 0.6;
                let z = if a.hinten { [lang - t - 3.2, lang - t] } else { [t, t + 3.2] };
                if !e.hoch.iter().any(|h| z[0] < h[1] && z[1] > h[0]) {
                    e.zebra.push(z);
                }
            }
        }
    }

    /// where drives and paths meet streets the kerbs are low
    fn absenken(&mut self, l: &Landstrich) {
        for n in 0..self.knoten.len() {
            let k = &self.knoten[n];
            if k.auf == KEINER {
                continue;
            }
            let (_, s) = an_linie(&self.kanten[k.auf as usize].punkte, k.p);
            let d = self.kanten[k.auf as usize].richtung(s);
            let mut neu: Vec<Quert> = Vec::new();
            for a in &k.arme {
                let b = self.arm(a);
                neu.push(Quert { s, halb: b.k.profil.halb, rechts: kreuz(d, b.weg()) > 0.0, kante: a.kante });
            }
            self.kanten[k.auf as usize].quert.extend(neu);
        }
        // (and the drives that are no more than ground: siedlung::zufahrt)
        let mut je: Vec<Vec<u32>> = vec![Vec::new(); l.orte.len()];
        for (i, k) in self.kanten.iter().enumerate().filter(|(_, k)| k.ort != KEINER && k.profil.bord) {
            je[k.ort as usize].push(i as u32);
        }
        for (o, je) in l.orte.iter().zip(je).filter(|(o, je)| !je.is_empty() && !o.bestand.fahrten.is_empty()) {
            let r = je.iter().flat_map(|&i| &self.kanten[i as usize].punkte).fold(o.radius, |r, p| r.max(p.0.abs()).max(p.1.abs())) + 5.0;
            let mut korb = linien::Raster::neu(r, 24.0);
            let mut stuecke: Vec<(u32, P, P)> = Vec::new();
            for &i in &je {
                let k = &self.kanten[i as usize];
                let h = k.breit() + 2.0;
                for w in k.punkte.windows(2) {
                    korb.ein([w[0].0.min(w[1].0) - h, w[0].1.min(w[1].1) - h, w[0].0.max(w[1].0) + h, w[0].1.max(w[1].1) + h], stuecke.len() as u32);
                    stuecke.push((i, w[0], w[1]));
                }
            }
            for f in o.bestand.fahrten.iter().filter(|f| f.strasse && f.punkte.len() > 1) {
                let p = f.punkte[f.punkte.len() - 1];
                let mut best = (f32::MAX, KEINER);
                korb.irgend([p.0, p.1, p.0, p.1], |n| {
                    let (i, a, b) = stuecke[n as usize];
                    let d = sqrt_fast(lot(p, a, b).0) - self.kanten[i as usize].breit();
                    if d < best.0 { best = (d, i); }
                    false
                });
                if best.0 < 1.5 {
                    let k = &mut self.kanten[best.1 as usize];
                    let (_, s) = an_linie(&k.punkte, p);
                    let d = k.richtung(s);
                    let q = an_stelle(&k.punkte, s).0;
                    k.quert.push(Quert { s, halb: f.halb + 0.4, rechts: kreuz(d, minus(p, q)) > 0.0, kante: KEINER });
                }
            }
        }
        for k in &mut self.kanten {
            k.quert.sort_by(|a, b| a.s.total_cmp(&b.s));
        }
    }

    /// where a slip road parts from its motorway the ground between both is paved until there is room for their verges; as far as that goes neither
    /// has one
    fn zwickel_suchen(&mut self, netz: &Netz) {
        let von: BTreeMap<u32, u32> = self.kanten.iter().enumerate().filter(|k| k.1.ort == KEINER && matches!(k.1.art, Art::Autobahn | Art::Rampe)).map(|(i, k)| (k.nr, i as u32)).collect();
        for (nr, st) in netz.strassen.iter().enumerate().filter(|s| s.1.rampe) {
            let n = st.punkte.len();
            let laengen = mit_laengen(&st.punkte);
            for hinten in [false, true] {
                let keil = st.keil[usize::from(hinten)];
                if keil <= 0.0 {
                    continue;
                }
                let mut v: Vec<[(P, f32); 2]> = Vec::new();
                // (the motorway's edge and how far along it: at the first, at the last)
                let mut auto: Option<(u32, f32, f32, bool)> = None;
                let mut rechts = false;
                let mut bis = 0.0f32;
                for q in 0..n {
                    let i = if hinten { n - 1 - q } else { q };
                    let l = if hinten { laengen[n - 1] - laengen[i] } else { laengen[i] };
                    let p = st.punkte[i];
                    let mut best = (f32::MAX, p, 0.0f32, 0.0f32, 0u32);
                    for &t in netz.korb.an(p.0, p.1) {
                        let t = &netz.stuecke[t as usize];
                        if t.klasse == Klasse::Autobahn && auto.is_none_or(|a| netz.strassen[t.strasse as usize].klasse == Klasse::Autobahn && self.kanten[a.0 as usize].nr == t.strasse) {
                            let (d, s) = lot(p, t.a, t.b);
                            if d < best.0 {
                                best = (d, mi(t.a, t.b, s), t.halb, t.y[0] + (t.y[1] - t.y[0]) * s, t.strasse);
                            }
                        }
                    }
                    if best.0 == f32::MAX {
                        break;
                    }
                    let Some(&k) = von.get(&best.4) else { break };
                    let (_, s) = an_linie(&self.kanten[k as usize].punkte, best.1);
                    let d = sqrt_fast(best.0);
                    let nach = einheit(minus(p, best.1));
                    let seite = kreuz(self.kanten[k as usize].richtung(s), nach) > 0.0;
                    let a = auto.get_or_insert((k, s, s, seite));
                    a.2 = s;
                    // (on which side of the slip road the motorway lies)
                    let weg = einheit(minus(st.punkte[(i + 1).min(n - 1)], st.punkte[i.saturating_sub(1)]));
                    rechts = kreuz(weg, mal(nach, -1.0)) > 0.0;
                    bis = l;
                    let halb = st.halb * (l / keil).min(1.0);
                    let luecke = d - best.2 - halb;
                    if l > keil {
                        if luecke <= 0.06 {
                            v.clear();
                        }
                        v.push([(hin(best.1, nach, best.2), best.3), (hin(p, nach, -halb), st.y[i])]);
                    }
                    if luecke > 3.2 {
                        break;
                    }
                }
                if v.len() > 1 {
                    self.zwickel.push(v);
                }
                if let Some((k, a, b, seite)) = auto {
                    self.kanten[k as usize].offen[usize::from(!seite)].push([a.min(b), a.max(b)]);
                    if let Some(&r) = von.get(&(nr as u32)) {
                        let lang = laengen[n - 1];
                        self.kanten[r as usize].offen[usize::from(!rechts)].push(if hinten { [lang - bis, lang] } else { [0.0, bis] });
                    }
                }
            }
        }
    }
}
