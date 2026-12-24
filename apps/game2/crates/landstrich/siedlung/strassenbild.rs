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
            let mut v: Vec<(P, P)> = Vec::new();
            let r = w.halb + w.gruen + w.gehweg - 0.42;
            entlang(&l, 11.0, 27.0, |p, d, n| { let s = if n % 3 == 0 { -1.0 } else { 1.0 }; v.push((hin(p, innen(d), s * r), mal(innen(d), -s))) });
            for (q, h) in v {
                if bau.ja(0.5) && bau.zur_strasse_ohne(q, g) > 1.2 {
                    let a = match bau.wurf(10) { 0..=2 => Dingart::Stromkasten, 3 | 4 => Dingart::Hydrant, 5 => Dingart::Briefkasten, 6 | 7 if w.gehweg > 2.6 => Dingart::Fahrraeder, 8 => Dingart::Muelleimer, _ => Dingart::Muelltonnen };
                    bau.ding(q, h, a);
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
    for l in linien {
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

/// a fortress's moat: a band of water before its wall, bridged by a bank where a street leaves
/// (its pieces: laid when all other grounds are there)
pub fn graben(bau: &mut Bau, plan: &Plan) -> Vec<Vec<P>> {
    let mut out = Vec::new();
    if plan.c.typ != Ortstyp::Festungsstadt {
        return out;
    }
    let (Some(k), Some(w)) = (plan.kerne.first(), plan.waelle.first()) else { return out };
    let (Some(a), Some(b)) = (gleich_einruecken(k, -9.0), gleich_einruecken(k, -27.0)) else { return out };
    let ring = gleichmaessig(&zu(&b), 9.0);
    let gut = |bau: &Bau, p: P| drin(w, p) && rand_abstand(w, p) > 14.0 && bau.zur_strasse(p, 12.0) > 9.0 && (bau.a.wasser)(p.0, p.1) > 14.0 && !bau.im_haus(p, 3.0) && (bau.a.wege)(p.0, p.1) > 8.0;
    // (piece by piece: from each place of the outer edge to the inner one)
    let paare: Vec<(P, P)> = ring.iter().map(|p| {
        let mut best = (f32::MAX, *p);
        for i in 0..a.len() {
            let (d, t) = lot(*p, a[i], a[(i + 1) % a.len()]);
            if d < best.0 {
                best = (d, mi(a[i], a[(i + 1) % a.len()], t));
            }
        }
        (*p, best.1)
    }).collect();
    let mut i = 0;
    while i + 1 < paare.len() {
        let mut j = i;
        while j < paare.len() && j - i < 9 && gut(bau, paare[j].0) && gut(bau, paare[j].1) && gut(bau, mi(paare[j].0, paare[j].1, 0.5)) {
            j += 1;
        }
        if j - i > 1 {
            let p: Vec<P> = paare[i..j].iter().map(|q| q.0).chain(paare[i..j].iter().rev().map(|q| q.1)).collect();
            for q in paare[i..j].windows(2) {
                let m = mi(mi(q[0].0, q[1].1, 0.5), mi(q[1].0, q[0].1, 0.5), 0.5);
                let u = einheit(minus(q[1].0, q[0].0));
                bau.belegen(super::bau::Kiste { m, u, a: 5.0, b: 9.0, reihe: 0 });
            }
            out.push(richtig(p));
            // (the next begins where this one ends)
            i = j - 1;
        } else {
            i = j.max(i) + 1;
        }
    }
    out
}

/// where streets cross water (level crossings: wege::sohle)
pub fn kreuzungen(bau: &mut Bau, plan: &Plan) {
    for g in 0..bau.b.gassen.len() {
        let l = bau.b.gassen[g].punkte.clone();
        // (its walls stand beside the way)
        let halb = bau.b.gassen[g].halb + bau.b.gassen[g].gehweg.max(0.42);
        if bau.gassen_typ[g] == FELDWEG && halb < 1.0 {
            continue;
        }
        for t in super::plan::teile_wo(&l, 2.0, &|q| (bau.a.wasser)(q.0, q.1) < 0.6) {
            let lang = bogenmass(&t);
            if lang < 1.0 {
                continue;
            }
            // (from bank to bank and a little on)
            let s0 = an_linie(&l, t[0]).1;
            let v = stueck(&l, (s0 - 2.5).max(0.0), (s0 + lang + 2.5).min(bogenmass(&l)));
            let alt = bau.c.typ != Ortstyp::Wiederaufbau && laenge(t[0]) < 0.4 * plan.r;
            let art = match lang { x if x < 7.0 => Brueckenart::Platte, x if x < 60.0 && alt => Brueckenart::Steinbogen, x if x < 34.0 => Brueckenart::Balken, x if x < 130.0 => if bau.ja(0.4) { Brueckenart::Fachwerk } else { Brueckenart::Balken }, _ => if bau.ja(0.5) { Brueckenart::Stahlbogen } else { Brueckenart::Schraegseil } };
            bau.b.bruecken.push(Ortsbruecke { gasse: g as u32, linie: v, halb, art });
        }
    }
    let _ = zu;
}
