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
        let am_rand = w.halb + 0.55;
        // ---- trees: avenues always, other streets by the town's taste, one kind to a street
        let je = if w.baum > 0.0 { w.baum } else if matches!(typ, GRUENDER | SAMMEL | WOHN) && bau.ja(gruen * if typ == GRUENDER { 0.62 } else { 0.3 }) { bau.z(12.0, 19.0) } else { 0.0 };
        if je > 0.0 {
            let art = bau.einer(&[Baumart::Linde, Baumart::Linde, Baumart::Ahorn, Baumart::Kastanie, Baumart::Esche, Baumart::Eiche, Baumart::Birke, Baumart::Pappel]);
            let hoch = bau.z(8.0, 16.0);
            let r = w.halb + (0.38 * w.gehweg).max(0.9);
            for s in [-1.0f32, 1.0] {
                let ab = 9.0 + if s > 0.0 { 0.0 } else { 0.5 * je };
                let mut v: Vec<P> = Vec::new();
                entlang(&l, ab, je, |p, d, _| v.push(hin(p, innen(d), s * r)));
                for q in v {
                    // (not in the middle of a crossing)
                    if bau.ja(0.93) && bau.zur_strasse_ohne(q, g) > 1.0 {
                        let h = hoch * bau.z(0.85, 1.1);
                        bau.strassenbaum(q, h, art);
                    }
                }
            }
        }
        if w.laterne > 0.0 {
            let mut v: Vec<(P, P)> = Vec::new();
            entlang(&l, 6.0, w.laterne, |p, d, n| { let s = if n % 2 == 0 { 1.0 } else { -1.0 }; v.push((hin(p, innen(d), s * am_rand), mal(innen(d), -s))) });
            for (q, h) in v {
                if bau.zur_strasse_ohne(q, g) > 0.3 {
                    bau.ding(q, h, Dingart::Laterne);
                }
            }
        }
        // ---- what stands before the houses of the old streets
        if matches!(typ, GESCHAEFT | MARKT | GASSE | ENGE) {
            let mut v: Vec<(P, P)> = Vec::new();
            let r = w.halb + (0.62 * w.gehweg).max(0.35);
            entlang(&l, 7.0, 10.5, |p, d, n| { let s = if n % 2 == 0 { -1.0 } else { 1.0 }; v.push((hin(p, innen(d), s * r), mal(innen(d), -s))) });
            let voll = match typ { GESCHAEFT => 0.75, MARKT => 0.6, GASSE => 0.34, _ => 0.22 };
            for (q, h) in v {
                if bau.ja(voll) && bau.zur_strasse_ohne(q, g) > 1.0 {
                    let a = match bau.wurf(12) { 0..=3 => Dingart::Bank, 4 | 5 => Dingart::Muelleimer, 6..=8 => Dingart::Sonnenschirm, 9 => Dingart::Schild, 10 => Dingart::Fass, _ => Dingart::Litfasssaeule };
                    bau.ding(q, h, a);
                }
            }
        }
        // ---- cars at the kerb
        let voll = match typ { GRUENDER => 0.34, WOHN => 0.13, SAMMEL => 0.10, GASSE => 0.04, STICH => 0.10, VILLA => 0.08, GEWERBE => 0.12, UFERSTR => 0.12, _ => 0.0 } * if gross { 1.0 } else { 0.75 };
        if voll > 0.0 {
            for s in [-1.0f32, 1.0] {
                let mut v: Vec<(P, P)> = Vec::new();
                entlang(&l, 13.0, 6.4, |p, d, _| v.push((hin(p, innen(d), s * (w.halb - 0.95)), mal(d, s))));
                for (q, h) in v {
                    if bau.ja(voll) && bau.zur_strasse_ohne(q, g) > 6.0 {
                        let art = if bau.ja(0.08) { Dingart::Lieferwagen } else { Dingart::Auto };
                        bau.ding(q, h, art);
                    }
                }
            }
        }
        if matches!(typ, HAUPT | ALLEE | RING | SAMMEL | GESCHAEFT) && lang > 190.0 && bau.ja(0.6) {
            let (p, d) = an_stelle(&l, bau.z(0.3, 0.7) * lang);
            bau.ding(hin(p, innen(d), am_rand + 0.6), aussen(d), Dingart::Haltestelle);
        }
    }
}

/// the old wall between its gates
pub fn mauern(bau: &mut Bau, plan: &Plan) {
    let c = bau.c;
    let stein = Kleid { fassade: if c.weise.alt[2] > 0.3 { Fassade::Backstein } else { Fassade::Bruchstein }, farbe: 4, dach: Dachform::Zelt, dachfarbe: c.dachfarbe(&mut bau.rng), hoch: 3.6, steil: 1.4, merkmale: 0 };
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

/// what lies along the water: quay walls, railings, boats, willows
pub fn ufer(bau: &mut Bau, plan: &Plan) {
    for l in &plan.ufer {
        let mitte = l[l.len() / 2];
        if laenge(mitte) > 1.05 * plan.r {
            continue;
        }
        // (the water lies on one side of the line)
        let (p, d) = an_stelle(l, 0.5 * bogenmass(l));
        let s = if bau.boden.wasser(hin(p, innen(d), 8.0)) < bau.boden.wasser(hin(p, innen(d), -8.0)) { 1.0f32 } else { -1.0 };
        let stadt = |q: P| laenge(q) < 0.44 * plan.r || plan.kerne.iter().any(|k| rand_abstand(k, q) < 60.0 || drin(k, q));
        let zum_wasser = plan.ufer_ab;
        if zum_wasser > 12.0 {
            for t in super::plan::teile_wo(l, 12.0, &stadt) {
                let k = daneben(&gleichmaessig(&t, 14.0), s * (zum_wasser - 2.0));
                let k: Vec<P> = k.into_iter().filter(|q| ((bau.a.wasser)(q.0, q.1) - 2.0).abs() < 3.5).collect();
                if k.len() > 2 && k.windows(2).all(|w| abstand(w[0], w[1]) < 40.0) {
                    bau.zaun(duenn(&k, 0.5), Zaunart::Kaimauer, 1.6);
                }
            }
        }
        let mut v: Vec<(P, P)> = Vec::new();
        entlang(l, 11.0, 15.0, |p, d, _| v.push((p, d)));
        for (p, d) in v {
            let n = mal(innen(d), s);
            if stadt(p) {
                if bau.ja(0.22) {
                    bau.ding(hin(p, n, 5.6), n, Dingart::Bank);
                }
            } else {
                let q = hin(p, n, bau.z(3.0, (zum_wasser - 3.0).max(3.5)));
                if bau.ja(0.55) {
                    let art = bau.einer(&[Baumart::Weide, Baumart::Erle, Baumart::Pappel, Baumart::Esche, Baumart::Weide]);
                    let h = bau.z(8.0, 16.0);
                    bau.baum(q, h, art);
                }
            }
            if zum_wasser > 12.0 && bau.ja(0.07) {
                let q = hin(p, n, zum_wasser + bau.z(2.5, 4.0));
                if (bau.a.wasser)(q.0, q.1) < -1.5 && bau.zur_strasse(q, 9.0) > 6.0 {
                    bau.ding(q, d, Dingart::Boot);
                }
            }
        }
    }
}

/// where streets cross water and tracks
pub fn kreuzungen(bau: &mut Bau, plan: &Plan) {
    for g in 0..bau.b.gassen.len() {
        let l = bau.b.gassen[g].punkte.clone();
        let halb = bau.b.gassen[g].halb + bau.b.gassen[g].gehweg;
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
        if bau.gassen_typ[g] >= KEINE {
            continue;
        }
        for s in &plan.schienen {
            for w in l.windows(2) {
                for q in s.l.windows(2) {
                    if let Some((t, _)) = schnitt(w[0], w[1], q[0], q[1]) {
                        let (p, d) = (mi(w[0], w[1], t), einheit(minus(w[1], w[0])));
                        for v in [-1.0f32, 1.0] {
                            let o = hin(hin(p, d, v * 5.5), innen(d), -v * (halb + 0.4));
                            bau.b.dinge.push(Ding { x: o.0, z: o.1, hin: mal(innen(d), v), art: Dingart::Schranke, wurf: 0 });
                        }
                    }
                }
            }
        }
    }
    let _ = zu;
}
