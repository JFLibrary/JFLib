//! What stands along the streets: trees, lamps, parked cars; walls with their gates, quays, bridges, level crossings.

use super::bau::Bau;
use super::geo::*;
use super::haus::{Kleid, Riss};
use super::plan::{zu, Plan};
use super::strassen::*;
use crate::typen::*;
use alloc::vec::Vec;

/// one after the other along a line: every `je` m from `ab` on
fn entlang(l: &[P], ab: f32, je: f32, mut f: impl FnMut(P, P, usize)) {
    let ganz = bogenmass(l);
    let (mut s, mut n) = (ab, 0);
    let (mut i, mut vorher) = (0usize, 0.0f32);
    while s < ganz - 0.4 * je {
        while i + 2 < l.len() && vorher + abstand(l[i], l[i + 1]) < s {
            vorher += abstand(l[i], l[i + 1]);
            i += 1;
        }
        let d = minus(l[i + 1], l[i]);
        let ld = laenge(d).max(1e-3);
        f(hin(l[i], mal(d, 1.0 / ld), s - vorher), mal(d, 1.0 / ld), n);
        s += je;
        n += 1;
    }
}

/// trees, lamps, benches, parked cars: all in their own strips of the street (from its middle: the lanes, parked cars, the kerb, green with trees or
/// trees in the pavement, where people walk, the houses).  What would stand in a junction, before a drive or on a painted way is taken away when the
/// net is there (wege::raeumen)
pub fn ausstatten(bau: &mut Bau) {
    let zahl = bau.b.gassen.len();
    let gruen = bau.c.gruen;
    let gross = bau.c.gross;
    for g in 0..zahl {
        let typ = bau.gassen_typ[g];
        if typ >= KEINE {
            continue;
        }
        let w = weg(typ);
        let l = bau.b.gassen[g].punkte.clone();
        let lang = bogenmass(&l);
        if lang < 14.0 {
            continue;
        }
        let nah = laenge(l[l.len() / 2]) < bau.a.radius;
        if !nah {
            continue;
        }
        // ---- trees: avenues always, other streets by the town's taste, one kind to a street; where the pavement is broad enough for both
        let platz = w.gruen > 1.0 || w.gehweg >= 2.5;
        let je = if !platz { 0.0 } else if w.baum > 0.0 { w.baum } else if matches!(typ, GRUENDER | SAMMEL | HAUPT) && bau.ja(gruen * if typ == GRUENDER { 0.62 } else { 0.4 }) { bau.z(12.0, 19.0) } else { 0.0 };
        if je > 0.0 {
            let art = bau.einer(&[Baumart::Linde, Baumart::Linde, Baumart::Ahorn, Baumart::Kastanie, Baumart::Esche, Baumart::Eiche, Baumart::Birke, Baumart::Pappel]);
            let hoch = bau.z(8.0, 16.0);
            let r = w.halb + if w.gruen > 1.0 { (0.5 * w.gruen).max(0.85) } else { 0.92 };
            for s in [-1.0f32, 1.0] {
                let ab = 9.0 + if s > 0.0 { 0.0 } else { 0.5 * je };
                let mut v: Vec<P> = Vec::new();
                entlang(&l, ab, je, |p, d, _| v.push(hin(p, innen(d), s * r)));
                for q in v {
                    if bau.ja(0.93) && bau.zur_strasse_ohne(q, g) > 1.0 {
                        let h = hoch * bau.z(0.85, 1.1);
                        bau.strassenbaum(q, h, art);
                    }
                }
            }
            // (and in the green between two carriageways)
            if w.mitte > 1.3 {
                let mut v: Vec<P> = Vec::new();
                entlang(&l, 14.0, 1.25 * je, |p, _, _| v.push(p));
                for q in v {
                    if bau.zur_strasse_ohne(q, g) > 8.0 {
                        let h = hoch * bau.z(0.7, 0.95);
                        bau.strassenbaum(q, h, art);
                    }
                }
            }
        }
        if w.laterne > 0.0 {
            // (a hand behind the kerb)
            let r = w.halb + 0.42;
            let mut v: Vec<(P, P)> = Vec::new();
            entlang(&l, 6.0, w.laterne, |p, d, n| { let s = if n % 2 == 0 { 1.0 } else { -1.0 }; v.push((hin(p, innen(d), s * r), mal(innen(d), -s))) });
            for (q, h) in v {
                if bau.zur_strasse_ohne(q, g) > 0.3 {
                    bau.ding(q, h, Dingart::Laterne);
                }
            }
        }
        // ---- what stands before the houses of the old streets
        if matches!(typ, GESCHAEFT | MARKT | GASSE) {
            let mut v: Vec<(P, P)> = Vec::new();
            let r = w.halb + w.gehweg - 0.45;
            entlang(&l, 7.0, 10.5, |p, d, n| { let s = if n % 2 == 0 { -1.0 } else { 1.0 }; v.push((hin(p, innen(d), s * r), mal(innen(d), -s))) });
            let voll = match typ { GESCHAEFT => 0.75, MARKT => 0.6, _ => 0.34 };
            for (q, h) in v {
                if bau.ja(voll) && bau.zur_strasse_ohne(q, g) > 1.0 {
                    let a = match bau.wurf(12) { 0..=3 if w.gehweg > 2.0 => Dingart::Bank, 4 | 5 => Dingart::Muelleimer, 6..=8 if w.gehweg > 3.0 => Dingart::Sonnenschirm, 9 => Dingart::Schild, 11 if w.gehweg > 3.0 => Dingart::Litfasssaeule, _ => Dingart::Muelleimer };
                    bau.ding(q, h, a);
                }
            }
        }
        // ---- at the back of the pavement: a letter box, a hydrant, the box of the electricity works, bicycles
        if matches!(typ, GESCHAEFT | MARKT | GRUENDER | WOHN | SAMMEL | HAUPT) && w.gehweg > 1.7 {
            let mut v: Vec<(P, P, f32)> = Vec::new();
            let r = w.halb + w.gruen + w.gehweg - 0.42;
            entlang(&l, 11.0, 27.0, |p, d, n| { let s = if n % 3 == 0 { -1.0 } else { 1.0 }; v.push((hin(p, innen(d), s * r), mal(innen(d), -s), w.parken[usize::from(s < 0.0)])) });
            for (q, h, parken) in v {
                if bau.ja(0.5) && bau.zur_strasse_ohne(q, g) > 1.2 {
                    let a = match bau.wurf(10) { 0..=2 => Dingart::Stromkasten, 3 | 4 => Dingart::Hydrant, 5 => Dingart::Briefkasten, 6 | 7 if parken > 1.9 => Dingart::Fahrraeder, 8 => Dingart::Muelleimer, _ => Dingart::Muelltonnen };
                    // (bicycles are 2.5 m long as they stand: where cars park, a little over the kerb, the pavement stays free.  A car that would stand there makes room: abgestellt.rs)
                    let rad = hin(q, h, w.gehweg - 0.42 + 0.5 * parken - 0.2);
                    match a {
                        Dingart::Fahrraeder if bau.zur_strasse_ohne(rad, g) > 6.0 => { bau.ding(rad, h, a); }
                        Dingart::Fahrraeder => {}
                        _ => { bau.ding(q, h, a); }
                    }
                }
            }
        }
        // ---- cars at the kerb, in their strip: who drives on the right parks on the right
        let voll = match typ { GRUENDER => 0.42, WOHN => 0.30, SAMMEL => 0.26, ALLEE => 0.34, _ => 0.0 } * if gross { 1.0 } else { 0.7 };
        if voll > 0.0 {
            for (i, s) in [(0usize, 1.0f32), (1, -1.0)] {
                if w.parken[i] < 1.0 {
                    continue;
                }
                let r = w.halb - 0.5 * w.parken[i];
                let mut v: Vec<(P, P)> = Vec::new();
                entlang(&l, 13.0, 6.2, |p, d, _| v.push((hin(p, innen(d), s * r), mal(d, s))));
                for (q, h) in v {
                    if bau.ja(voll) && bau.zur_strasse_ohne(q, g) > 6.0 {
                        let art = if bau.ja(0.07) { Dingart::Lieferwagen } else { Dingart::Auto };
                        bau.ding(q, h, art);
                    }
                }
            }
        }
        if matches!(typ, HAUPT | MAGISTRALE | ALLEE | RING | SAMMEL | GESCHAEFT) && lang > 190.0 && bau.ja(0.6) {
            let (p, d) = an_stelle(&l, bau.z(0.3, 0.7) * lang);
            bau.ding(hin(p, innen(d), w.halb + w.gehweg - 1.1), aussen(d), Dingart::Haltestelle);
        }
    }
}

/// the old wall between its gates
pub fn mauern(bau: &mut Bau, plan: &Plan) {
    let c = bau.c;
    let stein = Kleid { fassade: if c.nord() { Fassade::Backstein } else { Fassade::Bruchstein }, farbe: 4, dach: Dachform::Zelt, dachfarbe: c.dachfarbe(&mut bau.rng), hoch: 3.6, steil: 1.4, merkmale: 0 };
    let linien: Vec<Vec<P>> = plan.wege.iter().filter(|w| w.1 == MAUER).map(|w| w.0.clone()).collect();
    // (where a house stands on its line it ends at that one's walls)
    for l in linien.iter().flat_map(|l| super::plan::teile_wo(l, 0.5, &|q| !bau.im_haus(q, 0.75))).collect::<Vec<_>>() {
        // ---- gates: a tower on each side of the street
        let mut tore: Vec<(P, P, f32)> = Vec::new();
        for s in l.windows(2) {
            for g in 0..bau.b.gassen.len() {
                if bau.gassen_typ[g] >= KEINE {
                    continue;
                }
                let halb = bau.b.gassen[g].halb + bau.b.gassen[g].gehweg;
                for w in bau.b.gassen[g].punkte.windows(2) {
                    if let Some((t, _)) = schnitt(s[0], s[1], w[0], w[1]) {
                        let p = mi(s[0], s[1], t);
                        // (a lane that ends at the wall needs no gate)
                        let l = &bau.b.gassen[g].punkte;
                        if abstand(l[0], p) < 5.0 || abstand(l[l.len() - 1], p) < 5.0 {
                            continue;
                        }
                        if !tore.iter().any(|x| abstand(x.0, p) < 6.0) {
                            tore.push((p, einheit(minus(w[1], w[0])), halb));
                        }
                    }
                }
            }
        }
        for (p, d, halb) in &tore {
            let hoch = bau.ja(0.65);
            let mut x = Riss::neu(*p, *d, stein);
            let b = 5.4;
            for s in [-1.0f32, 1.0] {
                x.turm(s * (halb + 0.5 * b + 0.3), 0.0, b, if hoch { 15.0 } else { 9.0 }, Dachform::Zelt, 6.0, false);
            }
            let k = bau.neue_reihe();
            bau.haus(Hausart::Stadttor, &x.t, k, 0.0, 0.0);
        }
        let ganz = super::plan::teile_wo(&l, 2.0, &|q| tore.iter().all(|t| abstand(t.0, q) > t.2 + 1.5) && (bau.a.wasser)(q.0, q.1) > 2.0);
        for t in ganz {
            entlang(&t, 24.0, 52.0, |p, d, _| {
                let mut x = Riss::neu(p, innen(d), stein);
                x.turm(0.0, 0.0, 5.6, 11.0, Dachform::Zelt, 4.6, true);
                bau.haus(Hausart::Mauerturm, &x.t, 0, 0.2, 0.0);
            });
            bau.zaun(duenn(&t, 0.3), Zaunart::Stadtmauer, 6.5);
        }
    }
}

/// a fortress's moat: one band of water round its wall; a street leaves over a bridge, a road of the region or the railway over a bank between two ends of it.  It
/// is laid in pieces that share an edge (weiher.rs makes one water of them); where the ground falls too much for one level a dam parts it
pub fn graben(bau: &mut Bau, plan: &Plan) -> Vec<Vec<P>> {
    let mut out = Vec::new();
    if plan.c.typ != Ortstyp::Festungsstadt {
        return out;
    }
    let (Some(k), Some(w)) = (plan.kerne.first(), plan.waelle.first()) else { return out };
    let (Some(a), Some(b)) = (gleich_einruecken(k, -9.0), gleich_einruecken(k, -27.0)) else { return out };
    const JE: f32 = 6.0;
    // (weiher.rs: so deep under its lower bank)
    const TIEF: f32 = 1.9;
    let mut ring = gleichmaessig(&zu(&b), JE);
    ring.pop();
    let n = ring.len();
    if n < 12 {
        return out;
    }
    // (from each place of the outer edge to the inner one)
    let mut paare: Vec<(P, P)> = ring.iter().map(|p| {
        let mut best = (f32::MAX, *p);
        for i in 0..a.len() {
            let (d, t) = lot(*p, a[i], a[(i + 1) % a.len()]);
            if d < best.0 {
                best = (d, mi(a[i], a[(i + 1) % a.len()], t));
            }
        }
        (*p, best.1)
    }).collect();
    // ---- 0: free, 1: a street is there, 2: no water there (the way along a river's bank goes past its end)
    let art = |p: P| if !drin(w, p) || rand_abstand(w, p) < 14.0 || (bau.a.wasser)(p.0, p.1) < 24.0 || bau.im_haus(p, 3.0) || (bau.a.wege)(p.0, p.1) < 8.0 { 2u8 } else { u8::from(bau.zur_strasse(p, 12.0) < 9.0) };
    // (before a bastion's point, where the street round the town runs close by, it is narrower)
    let da: Vec<u8> = paare.iter_mut().map(|q| {
        let voll = art(q.0).max(art(q.1)).max(art(mi(q.0, q.1, 0.5)));
        let schmal = [0.8f32, 0.65, 0.5].map(|t| mi(q.1, q.0, t)).into_iter().find(|p| art(*p).max(art(q.1)).max(art(mi(*p, q.1, 0.5))) == 0);
        match schmal { Some(p) if voll > 0 => { q.0 = p; 0 } _ => voll }
    }).collect();
    let (mut da, paare) = (da, paare);
    // (the ground at both its edges)
    let hoch: Vec<[f32; 2]> = paare.iter().map(|q| [(bau.a.hoehe)(q.0.0, q.0.1), (bau.a.hoehe)(q.1.0, q.1.1)]).collect();
    let (tiefer, hoeher) = (|q: usize| hoch[q % n][0].min(hoch[q % n][1]), |q: usize| hoch[q % n][0].max(hoch[q % n][1]));
    // ---- a street that goes straight over it gets a bridge, one that runs along it none
    let quert = |i: usize, j: usize| bau.b.gassen.iter().any(|g| g.punkte.windows(2).any(|s| (i..j).any(|q| schnitt(paare[q % n].0, paare[(q + 1) % n].0, s[0], s[1]).is_some())) && g.punkte.windows(2).any(|s| (i..j).any(|q| schnitt(paare[q % n].1, paare[(q + 1) % n].1, s[0], s[1]).is_some())));
    let Some(ab) = da.iter().position(|d| *d != 1) else { return out };
    let mut tor = alloc::vec![false; n];
    let mut i = ab;
    while i < ab + n {
        let mut j = i;
        while j < ab + n && da[j % n] == 1 {
            j += 1;
        }
        if j > i {
            let ja = (j - i) as f32 * JE < 54.0 && quert(i.max(1) - 1, j + 1);
            (i..j).for_each(|q| (da[q % n], tor[q % n]) = (if ja { 0 } else { 2 }, ja));
        }
        i = j.max(i + 1);
    }
    // ---- one level as far as the ground lets it: where it would fall too much a dam across it, never under a gate's bridge or right beside it
    const FALL: f32 = 3.9;
    // (a ring all round: its first dam goes half way up, so that as few as can be part it)
    let (lo, hi) = ((0..n).map(tiefer).fold(f32::MAX, f32::min), (0..n).map(hoeher).fold(f32::MIN, f32::max));
    if !da.contains(&2) && hi - lo > FALL {
        let weit = |q: usize| (0.5 * (tiefer(q) + hoeher(q)) - 0.5 * (lo + hi)).abs() + if (0..5).any(|d| tor[(q + n - 2 + d) % n]) { 100.0 } else { 0.0 };
        if let Some(q) = (0..n).min_by(|a, b| weit(*a).total_cmp(&weit(*b))) {
            da[q] = 2;
        }
    }
    let ab = da.iter().position(|d| *d == 2).unwrap_or(0);
    let mut h = [f32::MAX, f32::MIN];
    let (mut i, mut damm) = (ab, ab);
    while i < ab + n {
        let k = i % n;
        if da[k] != 0 {
            h = [f32::MAX, f32::MIN];
        } else {
            h = [h[0].min(tiefer(k)), h[1].max(hoeher(k))];
            if h[1] - h[0] > FALL {
                let frei = |q: usize| (0..5).all(|d| !tor[(q + n - 2 + d) % n]);
                // (before a gate rather than behind it: there it would have fallen still more)
                let q = (damm + 1..=i).rev().take(12).chain(i..i + 9).find(|q| frei(*q)).unwrap_or(i);
                da[q % n] = 2;
                h = [f32::MAX, f32::MIN];
                (i, damm) = (q, q);
            }
        }
        i += 1;
    }
    // ---- its pieces
    let zu_da = |da: &[u8], i: usize| da[i % n] == 0 && da[(i + 1) % n] == 0;
    let ab = (0..n).find(|&i| !zu_da(&da, i)).map_or(0, |i| i + 1);
    // (a short end between two banks is filled in)
    let mut spiegel = alloc::vec![0.0f32; n];
    let mut i = ab;
    while i < ab + n {
        let j = (i..ab + n).find(|&q| !zu_da(&da, q)).unwrap_or(ab + n);
        if ((j - i) as f32) * JE < 105.0 {
            (i..=j.min(ab + n - 1)).for_each(|q| da[q % n] = 2);
        } else {
            let y = (i..=j).map(tiefer).fold(f32::MAX, f32::min) - TIEF;
            (i..j).for_each(|q| spiegel[q % n] = y);
        }
        i = j + 1;
    }
    let mut i = ab;
    while i < ab + n {
        if !zu_da(&da, i) {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < ab + n && j - i < 9 && zu_da(&da, j) {
            j += 1;
        }
        let p: Vec<P> = (i..=j).map(|q| paare[q % n].0).chain((i..=j).rev().map(|q| paare[q % n].1)).collect();
        // (with its banks, as broad as they are high: no door opens onto one; towards the wall there is room for the wall)
        for k in i..j {
            let bank = [9.0f32, 4.0].iter().enumerate().map(|(s, weit)| ((hoch[k % n][s] - spiegel[k % n]) / 0.72 + 1.0).clamp(2.5, *weit)).collect::<Vec<_>>();
            let (q, r) = (paare[k % n], paare[(k + 1) % n]);
            let halb = 0.5 * (abstand(q.0, q.1) + bank[0] + bank[1]);
            let quer = einheit(minus(q.0, q.1));
            let m = hin(mi(mi(q.0, r.1, 0.5), mi(r.0, q.1, 0.5), 0.5), quer, 0.5 * (bank[0] - bank[1]));
            bau.belegen(super::bau::Kiste { m, u: einheit(minus(r.0, q.0)), a: 0.5 * abstand(q.0, r.0).max(abstand(q.1, r.1)) + 3.0, b: halb, reihe: 0 });
        }
        out.push(richtig(p));
        i = j;
    }
    bau.graben = out.clone();
    out
}

/// a bridge's line along a street, from .. to: farther back where the water still goes under its deck's end anywhere between both edges
pub(super) fn hinter_das_ufer(bau: &Bau, l: &[P], halb: f32, von: f32, bis: f32) -> Vec<P> {
    let ganz = bogenmass(l);
    let nass = |s: f32| { let (p, d) = an_stelle(l, s); let n = (halb / 1.5) as i32 + 1; (-n..=n).any(|i| { let q = hin(p, innen(d), i as f32 / n as f32 * (halb + 0.8)); bau.ufer(q) < 1.3 }) };
    let (mut a, mut b) = (von.max(0.0), bis.min(ganz));
    for _ in 0..(16 + (2.5 * halb) as i32) {
        if a > 1.0 && nass(a) { a -= 1.0 }
        if b < ganz - 1.0 && nass(b) { b += 1.0 }
    }
    stueck(l, a, b)
}

/// one more bridge of a street that runs along l; where the one before it ends there or a few steps before, both are one
pub(super) fn neue_bruecke(bau: &mut Bau, l: &[P], b: Ortsbruecke) {
    if let Some(v) = bau.b.bruecken.last_mut().filter(|v| v.gasse == b.gasse) {
        let ende = |b: &Ortsbruecke| [b.linie[0], b.linie[b.linie.len() - 1]].map(|p| an_linie(l, p).1);
        let ([a0, a1], [b0, b1]) = (ende(v), ende(&b));
        if b0 < a1 + 4.0 && b1 > a0 {
            if b1 - b0 > a1 - a0 {
                v.art = b.art;
            }
            v.linie = stueck(l, a0.min(b0), a1.max(b1));
            v.halb = v.halb.max(b.halb);
            return;
        }
    }
    bau.b.bruecken.push(b);
}

/// a deck's half breadth: a narrow lane has a footway of a metre on both sides of its bridge, so that a tank that comes to it a little aside finds the deck and
/// not the bank; one that bends right before or behind it still more, for a lorry's rear comes along further inside (l: the lane, v: its bridge)
pub(super) fn breiter_im_bogen(l: &[P], v: &[P], halb: f32) -> f32 {
    if !(2.6..4.2).contains(&halb) || v.len() < 2 {
        return halb;
    }
    let halb = halb.max(3.9);
    let (a, b) = (an_linie(l, v[0]).1, an_linie(l, v[v.len() - 1]).1);
    let um = stueck(l, (a.min(b) - 16.0).max(0.0), (a.max(b) + 16.0).min(bogenmass(l)));
    if um.len() > 2 && super::bogen::engster(&um, [None, None]) < 18.0 { halb.max(4.4) } else { halb }
}

/// where streets cross water (level crossings: wege::sohle)
pub fn kreuzungen(bau: &mut Bau, plan: &Plan) {
    for g in 0..bau.b.gassen.len() {
        let l = bau.b.gassen[g].punkte.clone();
        // (its walls stand beside the way)
        let halb = { let g = &bau.b.gassen[g]; g.halb + g.gehweg.max(if g.halb < 2.0 { 0.62 } else { 0.42 }) };
        if bau.gassen_typ[g] == FELDWEG && halb < 1.0 {
            continue;
        }
        for t in super::plan::teile_wo(&l, 2.0, &|q| bau.ufer(q) < 0.6) {
            let lang = bogenmass(&t);
            if lang < 1.0 {
                continue;
            }
            // (from bank to bank and a little on)
            let s0 = an_linie(&l, t[0]).1;
            // (behind the bank, behind the quay's stone)
            let v = hinter_das_ufer(bau, &l, halb, s0 - 3.0, s0 + lang + 3.0);
            let alt = bau.c.typ != Ortstyp::Wiederaufbau && laenge(t[0]) < 0.4 * plan.r;
            let art = match lang { x if x < 7.0 => Brueckenart::Platte, x if x < 60.0 && alt => Brueckenart::Steinbogen, x if x < 34.0 => Brueckenart::Balken, x if x < 130.0 => if bau.ja(0.4) { Brueckenart::Fachwerk } else { Brueckenart::Balken }, _ => if bau.ja(0.5) { Brueckenart::Stahlbogen } else { Brueckenart::Schraegseil } };
            let halb = breiter_im_bogen(&l, &v, halb);
            neue_bruecke(bau, &l, Ortsbruecke { gasse: g as u32, linie: v, halb, art });
        }
    }
    let _ = zu;
}
