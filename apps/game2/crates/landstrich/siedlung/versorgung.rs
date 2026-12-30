//! What a town cannot do without and what it does for its summer: the sewage works, the switchyard, the baths, the waterworks.  Each is laid out as such a
//! place is run: a road from its gate past everything, along it what comes first; as many basins and bays as the town needs and its ground holds.  What each
//! thing takes of the ground stands in technik.rs.

use super::anlagen::{platz, weg_in};
use super::bau::{Bau, Kiste};
use super::geo::*;
use super::haus::*;
use super::linien::Block;
use super::parken::{self, Wozu};
use super::plan::zu;
use super::technik;
use crate::typen::*;
use alloc::vec::Vec;

/// a fence round a polygon with an opening of 2 `halb` at `tor`; signs on it
fn zaun(bau: &mut Bau, p: &[P], tor: P, halb: f32, art: Zaunart, hoch: f32, schild: Option<u16>) {
    for t in super::plan::teile_wo(&zu(p), 1.5, &|q| abstand(q, tor) > halb) {
        let l = duenn(&t, 0.1);
        if let Some(s) = schild {
            let ganz = bogenmass(&l);
            let n = (ganz / 24.0) as i32;
            for i in 0..n {
                let (q, d) = an_stelle(&l, (i as f32 + 0.5) * ganz / n as f32);
                let h = if drin(p, hin(q, innen(d), 1.0)) { aussen(d) } else { innen(d) };
                bau.b.dinge.push(Ding { x: hin(q, h, 0.10).0, z: hin(q, h, 0.10).1, hin: h, art: Dingart::Tafel, wurf: s });
            }
        }
        bau.zaun(l, art, hoch);
    }
}

fn kasten_haus(fassade: Fassade, farbe: u8, hoch: f32, merkmale: u16) -> Kleid {
    Kleid { fassade, farbe, dach: Dachform::Flach, dachfarbe: 12, hoch, steil: 0.0, merkmale }
}

/// a house of one box as near to `m` as there is room (h: its front)
#[allow(clippy::too_many_arguments)]
pub fn haus_nahe(bau: &mut Bau, p: &[P], m: P, h: P, k: Kleid, breit: f32, tief: f32, geschosse: u8, art: Hausart, weit: f32) -> bool {
    let u = innen(h);
    let n = (weit / 3.0) as i32;
    let mut orte: Vec<(i32, i32)> = (-n..=n).flat_map(|i| (-n..=n).map(move |k| (i, k))).filter(|q| q.0 * q.0 + q.1 * q.1 <= n * n).collect();
    orte.sort_by_key(|q| q.0 * q.0 + q.1 * q.1);
    for (i, j) in orte {
        let o = hin(hin(hin(m, u, 3.0 * i as f32), h, 3.0 * j as f32), h, 0.5 * tief);
        let mut x = Riss::neu(o, h, k);
        x.fluegel((-0.5 * breit, 0.5 * breit), (0.0, tief), geschosse);
        if bau.stelle(p, art, &x, 0, 1.2, 1.6) {
            return true;
        }
    }
    false
}

/// is it a works without what makes it one
pub fn ohne(b: &Bestand, art: Anlagenart, p: &[P]) -> bool {
    use Dingart as D;
    let hat = |a: &[D]| b.dinge.iter().rev().any(|d| a.contains(&d.art) && drin(p, (d.x, d.z)));
    match art {
        Anlagenart::Klaerwerk => !hat(&[D::Rundbecken]) || !hat(&[D::Belebung, D::Absetzbecken]),
        Anlagenart::Umspannwerk => !hat(&[D::Umspanner]),
        Anlagenart::Freibad => !hat(&[D::Schwimmbecken]),
        _ => false,
    }
}

// ---- the sewage works

/// how much of the town's water comes here: rows of basins
struct Groesse {
    rund: (usize, u16),
    belebung: (usize, u16),
    absetz: (usize, u16),
    faulturm: Option<u16>,
}

pub fn klaerwerk(bau: &mut Bau, b: &Block) {
    let Some(mut p) = platz(b) else { return };
    let mut q = p.f.p.clone();
    bau.grund(q.clone(), Grund::Wiese);
    let ha = inhalt(&q).abs() / 1.0e4;
    // (no more ground than its basins need: what is left stays meadow outside of its fence)
    let bis = match (bau.c.gross, ha) { (true, x) if x > 4.2 => [230.0f32, 190.0f32], (_, x) if x > 2.4 => [180.0, 150.0], (_, x) if x > 1.3 => [135.0, 112.0], _ => [96.0, 88.0] };
    if p.lang > bis[0] || p.tief > bis[1] {
        let (l, t) = (p.lang.min(bis[0]), p.tief.min(bis[1]));
        let o = |x: f32, d: f32| hin(hin(p.o, p.u, x), p.h, -d);
        let e = halb(&halb(&halb(&q, o(-0.5 * l, 0.0), p.u), o(0.5 * l, 0.0), mal(p.u, -1.0)), o(0.0, t), p.h);
        if e.len() > 2 && inhalt(&e).abs() > 0.6 * l * t {
            let aussen_q = q.clone();
            q = richtig(e);
            (p.lang, p.tief) = (l, t);
            for _ in 0..(inhalt(&aussen_q).abs() / 260.0) as i32 {
                let k = kasten(&aussen_q);
                let m = hin(hin(k.m, k.u, bau.z(-0.5, 0.5) * k.lang), innen(k.u), bau.z(-0.5, 0.5) * k.kurz);
                // (in groups, outside)
                if drin(&aussen_q, m) && !drin(&q, m) && crate::noise::grad(m.0 / 31.0, m.1 / 31.0, bau.c.salz ^ 0x6B) > 0.05 {
                    bau.irgendein_baum(m, 2);
                }
            }
        }
    }
    let g = match (bau.c.gross, ha) {
        (true, x) if x > 4.2 => Groesse { rund: (4, 3), belebung: (4, 2), absetz: (2, 1), faulturm: Some(1) },
        (_, x) if x > 2.4 => Groesse { rund: (3, 2), belebung: (3, 1), absetz: (2, 0), faulturm: Some(if x > 3.4 { 1 } else { 0 }) },
        (_, x) if x > 1.3 => Groesse { rund: (2, 1), belebung: (2, 1), absetz: (1, 0), faulturm: Some(0) },
        _ => Groesse { rund: (2, 0), belebung: (1, 0), absetz: (1, 0), faulturm: None },
    };
    // ---- the road: from the gate through the middle, across behind the first buildings
    let ort = |x: f32, d: f32| hin(hin(p.o, p.u, x), p.h, -d);
    let strasse = |bau: &mut Bau, l: Vec<P>| {
        for t in super::plan::teile_wo(&l, 3.0, &|e| (drin(&q, e) && rand_abstand(&q, e) > 5.0) || abstand(e, p.o) < 7.0) {
            if bogenmass(&t) > 12.0 {
                bau.zufahrt(&t, 2.3, Belag::Asphalt, Gassenart::Zufahrt);
            }
        }
    };
    strasse(bau, alloc::vec![ort(0.0, 0.0), ort(0.0, 0.3 * p.tief), ort(0.0, 0.6 * p.tief), ort(0.0, 0.93 * p.tief)]);
    let kreuz_d = (0.28 * p.tief).clamp(24.0, 44.0);
    if p.tief > 60.0 && p.lang > 60.0 {
        strasse(bau, alloc::vec![ort(-0.46 * p.lang, kreuz_d), ort(0.0, kreuz_d), ort(0.46 * p.lang, kreuz_d)]);
    }
    // ---- at the gate: the house from which it is run, cars, the screens' hall, the grit channel
    let s = if bau.ja(0.5) { 1.0f32 } else { -1.0 };
    let z = kasten_haus(Fassade::Klinker, 5, 3.2, merkmal::TUER);
    haus_nahe(bau, &q, ort(s * 15.0, 9.0), p.h, z, 18.0, 9.0, 2, Hausart::Buero, 24.0);
    let z = kasten_haus(Fassade::Klinker, 5, 5.4, merkmal::TORE);
    haus_nahe(bau, &q, ort(-s * 14.0, 11.0), p.h, z, 15.0, 10.0, 1, Hausart::Halle, 24.0);
    let mut da: Vec<(Dingart, u16, P)> = Vec::new();
    let mut hier = |bau: &mut Bau, m: P, h: P, a: Dingart, v: u16, weit: f32| {
        let o = bau.geraet_nahe(&q, m, h, a, v, 1.4, 2.6, weit).or_else(|| bau.geraet_nahe(&q, m, innen(h), a, v, 1.4, 2.6, weit));
        if let Some(o) = o {
            da.push((a, v, o));
        }
        o.is_some()
    };
    hier(bau, ort(-s * 32.0, 14.0), p.h, Dingart::Sandfang, 0, 40.0);
    // ---- the water's way through the ground: settling, air, settling again; what is large needs its place first
    let weit = 0.5 * p.lang.max(p.tief);
    let (mut n, mut v) = (0, g.rund.1);
    let r = |v: u16| technik::RUND[v as usize] + technik::WAND;
    let mut i = 0;
    while n < g.rund.0 && i < 12 {
        // (as many as there is room for, smaller ones where the large do not fit)
        let x = (i as f32 - 0.5 * (g.rund.0 as f32 - 1.0)) * (2.0 * r(v) + 5.0);
        if hier(bau, ort(x + if x.abs() < 4.0 { r(v) + 4.0 } else { 0.0 }, 0.82 * p.tief - r(v)), p.h, Dingart::Rundbecken, v, 0.6 * weit) {
            n += 1;
        } else if v > 0 {
            v -= 1;
        } else {
            break;
        }
        i += 1;
    }
    for i in 0..g.belebung.0 {
        let x = (i as f32 - 0.5 * (g.belebung.0 as f32 - 1.0)) * (technik::BELEBUNG_BREIT + 5.0);
        let d = kreuz_d + 6.0 + 0.5 * technik::BELEBUNG[g.belebung.1 as usize];
        if !hier(bau, ort(x + s * 6.0, d), p.h, Dingart::Belebung, g.belebung.1, 0.8 * weit) && g.belebung.1 > 0 {
            hier(bau, ort(x, d), p.h, Dingart::Belebung, 0, 0.8 * weit);
        }
    }
    for i in 0..g.absetz.0 {
        hier(bau, ort(-s * (34.0 + 14.0 * i as f32), kreuz_d - 4.0), p.h, Dingart::Absetzbecken, g.absetz.1, 0.8 * weit);
    }
    // (on a slope, on a narrow ground: wherever the smallest ones fit)
    let mitte = kasten(&q).m;
    let hat = |bau: &Bau, a: &[Dingart]| bau.b.dinge.iter().any(|d| a.contains(&d.art) && drin(&q, (d.x, d.z)));
    if !hat(bau, &[Dingart::Rundbecken]) {
        hier(bau, mitte, p.h, Dingart::Rundbecken, 0, 1.3 * weit);
    }
    if !hat(bau, &[Dingart::Belebung, Dingart::Absetzbecken]) && !hier(bau, mitte, p.h, Dingart::Belebung, 0, 1.3 * weit) {
        hier(bau, mitte, p.h, Dingart::Absetzbecken, 0, 1.3 * weit);
    }
    if let Some(v) = g.faulturm {
        let m = ort(s * 0.36 * p.lang, 0.55 * p.tief);
        if hier(bau, m, p.h, Dingart::Faulturm, v, 0.8 * weit) || v > 0 && hier(bau, m, p.h, Dingart::Faulturm, 0, 0.9 * weit) {
            hier(bau, ort(s * 0.40 * p.lang, 0.40 * p.tief), p.h, Dingart::Gasblase, 0, 0.8 * weit);
            hier(bau, ort(s * 0.40 * p.lang, 0.72 * p.tief), p.h, Dingart::Rundbecken, 4, 0.8 * weit);
            let z = kasten_haus(Fassade::Klinker, 5, 4.6, merkmal::TORE);
            haus_nahe(bau, &q, hin(m, p.h, 16.0), p.h, z, 14.0, 9.0, 1, Hausart::Halle, 36.0);
        }
    }
    // (where the sludge is pressed: a hall, boxes; the blowers' house by the air)
    let z = kasten_haus(Fassade::Klinker, 5, 3.6, merkmal::TUER | merkmal::FENSTERLOS);
    haus_nahe(bau, &q, ort(s * 12.0, kreuz_d + 9.0), p.h, z, 9.0, 7.0, 1, Hausart::Halle, 0.6 * weit);
    // ---- under and round the basins: what the map shows of them from afar, gravel to walk on
    for (a, v, m) in &da {
        let h = p.h;
        match a {
            Dingart::Rundbecken => {
                bau.rund(*m, r(*v) + 1.5, Grund::Kies);
                bau.rund(*m, r(*v), if *v < 4 { Grund::Klaerbecken } else { Grund::Beton });
            }
            Dingart::Belebung | Dingart::Absetzbecken => {
                let d = bau.b.dinge.iter().rev().find(|d| d.art == *a && abstand((d.x, d.z), *m) < 0.1).map_or(h, |d| d.hin);
                let (x, y) = technik::halb(*a, *v).unwrap_or((5.0, 5.0));
                bau.grund(eckig(*m, innen(d), 2.0 * x + 0.8, 2.0 * y + 0.8).to_vec(), Grund::Kies);
                bau.grund(eckig(*m, innen(d), 2.0 * x - 2.4, 2.0 * y - 2.0).to_vec(), Grund::Klaerbecken);
            }
            Dingart::Gasblase | Dingart::Faulturm => {
                let (x, y) = technik::halb(*a, *v).unwrap_or((5.0, 5.0));
                bau.grund(eckig(*m, innen(h), 2.0 * x, 2.0 * y).to_vec(), Grund::Kies);
            }
            _ => {}
        }
    }
    // ---- pipes over the ground from one to the next, paths of slabs
    for w in 0..da.len().saturating_sub(1) {
        let (a, b) = (da[w].2, da[w + 1].2);
        let d = einheit(minus(b, a));
        let mitte = mi(a, b, 0.5);
        for i in -1..=1 {
            let m = hin(mitte, d, 8.0 * i as f32);
            if abstand(a, b) > 40.0 && bau.passt(&q, m, d, Dingart::Rohrleitung, 1, 1.0, 0.4) {
                bau.hinstellen(m, d, Dingart::Rohrleitung, (w % 2) as u16);
            }
        }
        if da[w].0 != Dingart::Sandfang {
            let l: Vec<P> = [a, mi(a, b, 0.33), mi(a, b, 0.67), b].to_vec();
            for t in super::plan::teile_wo(&l, 1.5, &|e| !bau.im_haus(e, 0.9) && bau.zur_strasse(e, 3.0) > 0.4) {
                if bogenmass(&t) > 4.0 {
                    weg_in(bau, &t, 0.75, Belag::Platten);
                }
            }
        }
    }
    // ---- cars by the house, lamps along the road, shrubs along the fence
    let e = eckig(ort(s * 15.0, 20.5), p.u, 15.0, 5.2);
    if e.iter().all(|e| drin(&q, *e) && !bau.im_haus(*e, 0.4)) {
        parken::anlegen(bau, &q, ort(s * 15.0, 20.5), p.u, 7.5, 2.6, ort(s * 15.0, 40.0), 0.6, Wozu::Hof);
    }
    let mut d = 12.0;
    while d < 0.9 * p.tief {
        bau.klein(ort(3.1, d), mal(p.u, -1.0), Dingart::Laterne, 0);
        d += 26.0;
    }
    zaun(bau, &q, p.o, 4.0, Zaunart::Maschen, 2.0, Some(technik::T_VERBOTEN));
    auslauf(bau, p.m, 420.0);
    if let Some(i) = gleich_einruecken(&q, 3.0) {
        let l = zu(&i);
        let ganz = bogenmass(&l);
        let mut s = 2.0;
        while s < ganz {
            let e = an_stelle(&l, s).0;
            if abstand(e, p.o) > 9.0 && bau.ja(0.8) {
                if bau.ja(0.55) { let h = bau.z(1.8, 3.6); bau.baum(e, h, Baumart::Strauch); } else { bau.irgendein_baum(e, 2); }
            }
            s += bau.z(3.5, 9.0);
        }
    }
    bau.baeume_in(&q, 10.0, 2);
}

// ---- the switchyard

pub fn umspannwerk(bau: &mut Bau, p: &[P]) {
    use Dingart as D;
    let k = kasten(p);
    bau.grund(p.to_vec(), Grund::Wiese);
    let (fz, fv) = (technik::FELD_LANG[0], technik::FELD_LANG[1]);
    let hinten = technik::UMSPANNER_AB + 0.5 * technik::WANNE[1] + 0.8;
    let tor = mi(p[0], p[1], 0.5);
    // ---- bays side by side along the longer side, the lines to the side away from the gate; where it is deep a second row back to back with the first
    let v0 = innen(k.u);
    let h = if skalar(minus(tor, k.m), v0) > 0.0 { mal(v0, -1.0) } else { v0 };
    let tief = fz + hinten;
    let zwei = k.kurz > 2.0 * hinten - 20.0 + 10.0 + 2.0 * fv - 14.0 && k.kurz > 62.0;
    let mitte = if zwei { k.m } else { hin(k.m, h, -0.5 * (hinten - fz)) };
    let n = ((k.lang - 19.0) / technik::FELD) as i32;
    let mut felder: Vec<(P, P, u16)> = Vec::new();
    let mut baue = |bau: &mut Bau, c: P, h: P, reihe: u32| {
        let zahl = n.min(9);
        for i in 0..zahl {
            // (two that feed a transformer, the coupling, the rest lines)
            let art: u16 = match (i, zahl) { (_, 0..=2) => (i % 2) as u16, (i, z) if z >= 5 && i == z / 2 => 2, (i, _) if i % 3 == 1 => 1, _ => 0 };
            let m = hin(c, k.u, (i as f32 - 0.5 * (zahl - 1) as f32) * technik::FELD);
            let (x, vor) = (0.5 * technik::FELD, if art == 1 { hinten } else { fv });
            let boden = eckig(hin(m, h, 0.5 * (vor - fz)), k.u, 2.0 * x, vor + fz);
            if !boden.iter().all(|e| drin(p, *e)) || !bau.passt(p, m, h, D::Schaltfeld, art, 0.6, -0.4) {
                continue;
            }
            let _ = reihe;
            felder.push((m, h, art));
        }
    };
    if zwei {
        // (they share their busbars: 10 m behind each one's middle)
        baue(bau, hin(k.m, h, 10.0), h, 0);
        baue(bau, hin(k.m, h, -10.0), mal(h, -1.0), 1);
    } else if k.kurz > tief + 4.0 {
        baue(bau, mitte, h, 0);
    }
    if !felder.iter().any(|f| f.2 == 1) {
        // (no room for the open yard: one transformer behind the switch house)
        for &(m, _, art) in &felder {
            bau.belegen(Kiste { m, u: k.u, a: 0.5 * technik::FELD, b: if art == 1 { hinten } else { fv }, reihe: 0 });
        }
        let _ = bau.geraet_nahe(p, k.m, h, D::Umspanner, 1, 1.0, 1.0, 20.0).or_else(|| bau.geraet_nahe(p, k.m, k.u, D::Umspanner, 1, 0.4, 0.5, 0.5 * k.lang));
    }
    for &(m, h, art) in &felder {
        bau.b.dinge.push(Ding { x: m.0, z: m.1, hin: h, art: D::Schaltfeld, wurf: art });
        if art == 1 {
            let q = hin(m, h, technik::UMSPANNER_AB);
            bau.b.dinge.push(Ding { x: q.0, z: q.1, hin: h, art: D::Umspanner, wurf: 0 });
        }
        let vor = if art == 1 { hinten } else { fv };
        bau.belegen(Kiste { m: hin(m, h, 0.5 * (vor - fz)), u: k.u, a: 0.5 * technik::FELD, b: 0.5 * (vor + fz), reihe: 0 });
    }
    // ---- gravel under the yard and no farther; the duct with its lids along the bays, the road before them
    let mut innen_p: Option<[f32; 4]> = None;
    for &(m, h, art) in &felder {
        let vor = if art == 1 { hinten } else { fv };
        for (x, y) in [(-0.5 * technik::FELD, -fz), (0.5 * technik::FELD, vor)] {
            for x in [x, -x] {
                let q = minus(hin(hin(m, k.u, x), h, y), k.m);
                let (a, b) = (skalar(q, k.u), skalar(q, innen(k.u)));
                let r = innen_p.unwrap_or([a, b, a, b]);
                innen_p = Some([r[0].min(a), r[1].min(b), r[2].max(a), r[3].max(b)]);
            }
        }
    }
    let ort = |a: f32, b: f32| hin(hin(k.m, k.u, a), innen(k.u), b);
    let mut hof = p.to_vec();
    if let Some(r) = innen_p {
        let grund = |x0: f32, x1: f32, y0: f32, y1: f32| richtig(alloc::vec![ort(x0, y0), ort(x1, y0), ort(x1, y1), ort(x0, y1)]);
        bau.grund(grund(r[0] - 2.5, r[2] + 2.5, r[1] - 2.0, r[3] + 2.0), Grund::Kies);
        for &(m, h, _) in &felder {
            for y in [-2.1f32, 5.4] {
                bau.grund(eckig(hin(m, h, y), k.u, technik::FELD, 0.9).to_vec(), Grund::Platten);
            }
        }
        // (the road to the transformers: from the gate along the yard)
        let d = minus(tor, k.m);
        let seite = if skalar(d, innen(k.u)) > 0.0 { r[3] + 4.2 } else { r[1] - 4.2 };
        let l: Vec<P> = alloc::vec![tor, ort(skalar(d, k.u), seite), ort(if skalar(d, k.u) > 0.0 { r[0] } else { r[2] }, seite)];
        let l = super::plan::teile_wo(&l, 2.0, &|q| (drin(p, q) || abstand(q, tor) < 1.0) && !bau.im_haus(q, 2.0));
        if let Some(l) = l.first() {
            bau.zufahrt(l, 2.0, Belag::Asphalt, Gassenart::Zufahrt);
        }
        // (the fence: about the yard and the house, not about the meadow)
        let e = grund((r[0] - 17.0).max(-0.5 * k.lang + 0.5), (r[2] + 17.0).min(0.5 * k.lang - 0.5), (r[1] - 8.5).max(-0.5 * k.kurz + 0.5), (r[3] + 8.5).min(0.5 * k.kurz - 0.5));
        if e.iter().all(|q| drin(p, *q)) {
            hof = e;
        }
    }
    // ---- the switch house beside the bays
    let z = kasten_haus(Fassade::Klinker, 4, 4.0, merkmal::TUER);
    let a = innen_p.map_or(0.0, |r| r[2] + 9.0);
    haus_nahe(bau, &hof, ort(a, 0.0), k.u, z, 15.0, 7.0, 1, Hausart::Umspannwerk, 0.5 * k.lang);
    for s in [-0.42f32, 0.42] {
        bau.geraet_nahe(&hof, ort(s * k.lang, 0.36 * k.kurz), k.u, D::Lichtmast, 1, 0.3, 0.3, 26.0);
    }
    let am_zaun = zu(&hof);
    let tor = { let (_, s) = an_linie(&am_zaun, tor); an_stelle(&am_zaun, s).0 };
    zaun(bau, &hof, tor, 3.4, Zaunart::Stacheldraht, 2.4, Some(technik::T_STROM));
    for _ in 0..(k.lang * k.kurz / 260.0) as i32 {
        let q = ort(bau.z(-0.49, 0.49) * k.lang, bau.z(-0.49, 0.49) * k.kurz);
        if drin(p, q) && !drin(&hof, q) {
            let h = bau.z(2.0, 5.0);
            bau.baum(q, h, Baumart::Hasel);
        }
    }
}

// ---- the baths

pub fn freibad(bau: &mut Bau, b: &Block) {
    let Some(p) = platz(b) else { return };
    use Dingart as D;
    let q = p.f.p.clone();
    bau.grund(q.clone(), Grund::Rasen);
    let ort = |x: f32, d: f32| hin(hin(p.o, p.u, x), p.h, -d);
    // ---- the entrance: ticket windows, changing rooms, a kiosk in its wing; a large town's has a hall for the winter beside it
    let k = kasten_haus(Fassade::Putz, 1, 3.4, merkmal::TUER);
    let mut ein = ort(0.0, 16.0);
    for s in [0.0f32, 0.2, -0.2, 0.32, -0.32] {
        let mut x = Riss::neu(ort(s * p.lang, 5.0), p.h, k);
        x.fluegel((-19.0, 19.0), (0.0, 9.0), 1);
        x.fluegel((7.0, 19.0), (8.8, 20.0), 1);
        let reihe = bau.neue_reihe();
        if bau.stelle(&q, Hausart::Schwimmbad, &x, reihe, 2.0, 2.0) {
            ein = x.ort(-4.0, 10.5);
            break;
        }
    }
    if bau.c.gross && inhalt(&q).abs() > 1.4e4 {
        for s in [0.33f32, -0.33, 0.4, -0.4] {
            let mut x = Riss::neu(ort(s * p.lang, 7.0), p.h, kasten_haus(Fassade::Glas, 1, 4.0, merkmal::TUER));
            x.fluegel((-19.0, 19.0), (0.0, 24.0), 2);
            let w = x.fluegel((-19.0, 19.0), (23.8, 31.0), 1);
            (w.fassade, w.hoch, w.merkmale) = (Fassade::Klinker, 3.8, merkmal::TUER);
            let reihe = bau.neue_reihe();
            if bau.stelle(&q, Hausart::Schwimmbad, &x, reihe, 2.0, 3.0) {
                break;
            }
        }
    }
    // ---- the pools: the large one first; each where the ground is level enough, square to the front or along it
    let mitte = p.m;
    let mut becken: Vec<(D, u16, P, P)> = Vec::new();
    let mut hier = |bau: &mut Bau, m: P, h: P, a: D, v: u16, weit: f32| -> Option<(P, P)> {
        for h in [h, innen(h)] {
            if let Some(o) = bau.geraet_nahe(&q, m, h, a, v, 3.0, 4.4, weit) {
                becken.push((a, v, o, h));
                return Some((o, h));
            }
        }
        None
    };
    let weit = 0.45 * p.lang.max(p.tief);
    let gross = hier(bau, mitte, p.u, D::Schwimmbecken, 0, 0.5 * weit).or_else(|| hier(bau, mitte, p.u, D::Schwimmbecken, 1, weit));
    let nicht = hier(bau, hin(mitte, p.u, 40.0), p.u, D::Schwimmbecken, 2, weit).or_else(|| hier(bau, hin(mitte, p.u, -40.0), p.u, D::Schwimmbecken, 2, weit));
    let tief = hier(bau, hin(mitte, p.u, -44.0), p.h, D::Schwimmbecken, 3, weit);
    let klein = hier(bau, hin(mitte, p.h, 32.0), p.h, D::Planschbecken, 0, weit);
    let _ = (gross, klein);
    // (the tower stands at the end of the divers' pool, the slide at the side of the others')
    if let Some((m, h)) = tief {
        for d in [h, mal(h, -1.0), innen(h), aussen(h)] {
            let lang = if skalar(d, h).abs() > 0.5 { 0.5 * technik::BECKEN[3][1] } else { 0.5 * technik::BECKEN[3][0] };
            let o = hin(m, d, lang + 1.0);
            if drin(&q, hin(o, d, 4.0)) && !bau.im_haus(hin(o, d, 2.2), 1.6) && bau.zur_strasse(hin(o, d, 2.0), 6.0) > 3.0 {
                bau.b.dinge.push(Ding { x: hin(o, d, 0.9).0, z: hin(o, d, 0.9).1, hin: mal(d, -1.0), art: D::Sprungturm, wurf: 0 });
                bau.belegen(Kiste { m: hin(o, d, 2.0), u: innen(d), a: 4.4, b: 2.4, reihe: 0 });
                break;
            }
        }
    }
    if let Some((m, h)) = nicht {
        for d in [innen(h), aussen(h)] {
            let o = hin(m, d, 0.5 * technik::BECKEN[2][0] - 0.4);
            if drin(&q, hin(o, d, 14.0)) && !bau.im_haus(hin(o, d, 6.0), 4.0) && !bau.im_haus(hin(o, d, 11.0), 3.0) && bau.zur_strasse(hin(o, d, 8.0), 9.0) > 7.0 {
                bau.b.dinge.push(Ding { x: o.0, z: o.1, hin: mal(d, -1.0), art: D::Wasserrutsche, wurf: 0 });
                bau.belegen(Kiste { m: hin(o, d, 7.6), u: innen(d), a: 5.0, b: 6.0, reihe: 0 });
                break;
            }
        }
    }
    // ---- slabs round every pool, all together one ground; paths to the house, a basin for the feet where each comes onto the slabs
    let becken = becken;
    for (a, v, m, h) in &becken {
        let (x, y) = technik::halb(*a, *v).unwrap_or((5.0, 5.0));
        if *a == D::Planschbecken {
            bau.rund(*m, x + 2.4, Grund::Badplatten);
        } else {
            bau.grund(eckig(*m, innen(*h), 2.0 * x + 7.0, 2.0 * y + 7.0).to_vec(), Grund::Badplatten);
        }
    }
    for (a, v, m, h) in &becken {
        let (x, y) = technik::halb(*a, *v).unwrap_or((5.0, 5.0));
        // (what the map shows from afar)
        if *a == D::Planschbecken { bau.rund(*m, technik::PLANSCH, Grund::Becken) } else { bau.b.flaechen.push(Flaeche { ecken: eckig(*m, innen(*h), 2.0 * x - 1.2, 2.0 * y - 1.2).to_vec(), art: Grund::Becken }) }
        let r = if *a == D::Planschbecken { x + 1.6 } else { let d = einheit(minus(ein, *m)); (x / skalar(d, innen(*h)).abs().max(0.05)).min(y / skalar(d, *h).abs().max(0.05)) + 2.9 };
        let d = einheit(minus(ein, *m));
        let e = hin(*m, d, r);
        let l = [ein, mi(ein, e, 0.5), e];
        let frei = (1..12).all(|i| !bau.im_haus(an_stelle(&l, bogenmass(&l) * i as f32 / 12.0).0, 1.0));
        if frei && abstand(ein, e) > 6.0 {
            weg_in(bau, &l, 1.3, Belag::Platten);
            bau.klein(hin(*m, d, r + 1.6), d, D::Fussbecken, 0);
        }
        // ---- loungers and parasols along its sides
        for s in [-1.0f32, 1.0] {
            let n = (2.0 * y / 6.2) as i32;
            for i in 0..n {
                if *a == D::Planschbecken || bau.ja(0.4) {
                    continue;
                }
                let o = hin(hin(*m, *h, (i as f32 + 0.5 - 0.5 * n as f32) * 6.2), innen(*h), s * (x + 2.0));
                let aussen_h = mal(innen(*h), s);
                if drin(&q, o) && !bau.im_haus(o, 1.2) {
                    bau.klein(o, mal(aussen_h, -1.0), D::Liegen, bau.b.dinge.len() as u16 & 1);
                    if bau.ja(0.5) {
                        bau.ding(hin(o, *h, 2.4), *h, D::Sonnenschirm);
                    }
                }
            }
        }
    }
    // ---- the lawn: trees at its edge, a playground, a net, benches; a hedge and a fence round it
    let mut raum = super::hofraum::Raum::neu(bau, &q, p.u, 3.0, 5.0, 3.0);
    for (i, bis) in [[14.0f32, 20.0f32], [11.0, 20.0], [8.0, 14.0]].into_iter().enumerate() {
        let Some(r) = raum.groesstes([7.0, 9.0], bis) else { break };
        raum.nimm(&r, 6.0);
        match i {
            0 => super::hofraum::spielplatz(bau, &r),
            1 => {
                bau.grund(eckig(r.m, r.u, 1.8 * r.a, 1.7 * r.b).to_vec(), Grund::Spielplatz);
                for s in [-1.0f32, 1.0] {
                    bau.klein(r.ort(0.0, s * 0.8 * r.b), r.u, D::Teppichstange, 0);
                }
            }
            _ => {
                bau.ding(r.m, r.u, D::Tischtennis);
                bau.ding(r.ort(0.6 * r.a, 0.0), r.u, D::Picknicktisch);
            }
        }
    }
    if let Some(i) = gleich_einruecken(&q, 4.5) {
        let l = zu(&i);
        let mut s = 0.0;
        while s < bogenmass(&l) {
            let e = an_stelle(&l, s).0;
            if bau.ja(0.85) {
                bau.irgendein_baum(e, 2);
            }
            s += bau.z(7.0, 14.0);
        }
    }
    bau.baeume_in(&q, 24.0, 2);
    bau.zaun(zu(&q), Zaunart::Maschen, 2.0);
    if let Some(i) = gleich_einruecken(&q, 0.9) {
        for t in super::plan::teile_wo(&zu(&i), 2.0, &|e| abstand(e, ein) > 24.0 && !bau.im_haus(e, 0.8)) {
            bau.zaun(duenn(&t, 0.1), Zaunart::Hecke, 1.7);
        }
    }
}

// ---- the baths under a roof

/// a hall of glass over the pool, a wing of brick with the lockers; a paved place before its door, cars beside it, a lawn to lie on behind it
pub fn hallenbad(bau: &mut Bau, b: &Block) {
    let Some(p) = platz(b) else { return };
    use Dingart as D;
    let q = p.f.p.clone();
    bau.grund(q.clone(), Grund::Rasen);
    let ort = |x: f32, d: f32| hin(hin(p.o, p.u, x), p.h, -d);
    let mut da: Option<(P, f32, f32)> = None;
    'suche: for g in [1.0f32, 0.82, 0.66] {
        for (s, vor) in [(-0.16f32, 14.0f32), (0.16, 14.0), (0.0, 12.0), (-0.28, 10.0), (0.28, 10.0), (0.0, 7.0)] {
            let mut x = Riss::neu(ort(s * p.lang, vor), p.h, kasten_haus(Fassade::Klinker, 4, 3.8, merkmal::TUER));
            let (b2, t) = (21.0 * g, 26.0 * g);
            x.fluegel((-b2, b2), (0.0, 9.0), 1);
            // (the hall, over the divers' end higher)
            let h = x.fluegel((-b2, 0.42 * b2), (8.8, 8.8 + t), 1);
            (h.fassade, h.farbe, h.hoch, h.merkmale) = (Fassade::Glas, 1, 8.2, 0);
            let h = x.fluegel((0.42 * b2 - 0.2, b2), (8.8, 8.8 + t), 1);
            (h.fassade, h.farbe, h.hoch, h.merkmale) = (Fassade::Glas, 1, 11.6, 0);
            let reihe = bau.neue_reihe();
            if bau.stelle(&q, Hausart::Schwimmbad, &x, reihe, 3.0, 3.0) {
                da = Some((x.ort(0.0, 0.0), b2, t));
                break 'suche;
            }
        }
    }
    let Some((o, b2, t)) = da else { return };
    // ---- before the door
    let vor = richtig(eckig(hin(o, p.h, 4.6), p.u, 2.0 * b2, 8.6).to_vec());
    if vor.iter().all(|e| drin(&q, *e)) {
        bau.grund(vor.clone(), Grund::Verbund);
        for (x, y, a) in [(-0.7f32, 5.0f32, D::Fahrraeder), (-0.45, 5.0, D::Fahrraeder), (0.4, 5.6, D::Bank), (0.6, 5.6, D::Bank), (0.8, 6.6, D::Laterne), (-0.86, 6.6, D::Laterne)] {
            bau.ding(hin(hin(o, p.u, x * b2), p.h, y), p.h, a);
        }
    }
    bau.klein(hin(hin(o, p.u, 0.26 * b2), p.h, 7.2), p.h, D::Schild, 0);
    // (what keeps the water warm: behind the hall)
    let hinten = hin(o, p.h, -(8.8 + t + 5.0));
    bau.geraet_nahe(&q, hinten, p.u, D::Kuehlaggregat, 0, 1.0, 1.0, 14.0);
    let k = kasten(&q);
    let mut raum = super::hofraum::Raum::neu(bau, &q, p.u, 1.6, 2.6, 1.2);
    raum.nimm_vieleck(&vor);
    // ---- the car park on the largest open side; the rest a lawn with loungers, trees round it
    if let Some(r) = raum.groesstes([11.0, 20.0], [17.5, 46.0]) {
        raum.nimm(&r, 1.5);
        bau.grund(r.ecken(), Grund::Verbund);
        parken::anlegen(bau, &q, r.m, r.u, r.a, r.b, p.o, 0.6, Wozu::Oeffentlich);
    }
    for i in 0..16 {
        let m = hin(hin(hinten, p.u, bau.z(-1.0, 1.0) * b2), p.h, -bau.z(2.0, 16.0));
        if raum.offen() > 200.0 && drin(&q, m) && !bau.im_haus(m, 1.6) {
            bau.ding(m, p.h, if i % 3 == 0 { D::Sonnenschirm } else { D::Liegen });
        }
    }
    super::anlagen::gruenflaeche(bau, &q, k.u, 3.0);
}

// ---- where the water comes from

/// a hall of brick with the filters, two basins of clear water beside it, a tank with a dome, the well houses in the meadow
pub fn wasserwerk(bau: &mut Bau, b: &Block) {
    let Some(p) = platz(b) else { return };
    use Dingart as D;
    let q = p.f.p.clone();
    bau.grund(q.clone(), Grund::Wiese);
    let ort = |x: f32, d: f32| hin(hin(p.o, p.u, x), p.h, -d);
    let mut k = gruenderzeit(&bau.c.clone(), &mut bau.rng);
    (k.fassade, k.farbe, k.hoch, k.merkmale) = (Fassade::Backstein, 5, 5.6, merkmal::TUER);
    let mut halle = None;
    for (s, g) in [(0.12f32, 1.0f32), (-0.12, 1.0), (0.0, 0.8), (0.2, 0.7), (-0.2, 0.7)] {
        let mut x = Riss::neu(ort(s * p.lang, 11.0), p.h, k);
        x.fluegel((-15.0 * g, 15.0 * g), (0.0, 13.0 * g), 1).merkmale |= merkmal::ZIERGIEBEL;
        let w = x.fluegel((15.0 * g - 0.2, 25.0 * g), (2.0, 11.0 * g), 2);
        w.hoch = 3.4;
        let reihe = bau.neue_reihe();
        if bau.stelle(&q, Hausart::Halle, &x, reihe, 3.0, 3.0) {
            halle = Some(x.ort(0.0, 0.0));
            break;
        }
    }
    let Some(o) = halle else { return };
    for t in super::plan::teile_wo(&[p.o, mi(p.o, hin(o, p.h, 6.0), 0.5), hin(o, p.h, 6.0)], 2.0, &|e| (drin(&q, e) || abstand(e, p.o) < 1.0) && !bau.im_haus(e, 2.6)) {
        bau.zufahrt(&t, 2.0, Belag::Asphalt, Gassenart::Zufahrt);
    }
    bau.grund(richtig(eckig(hin(o, p.h, 5.0), p.u, 30.0, 8.6).to_vec()), Grund::Verbund);
    // ---- filters, the tank
    let weit = 0.5 * p.lang.max(p.tief);
    let hinten = ort(0.0, 0.62 * p.tief);
    for i in 0..2 {
        let m = hin(hinten, p.u, (i as f32 - 0.5) * 22.0);
        if let Some(m) = bau.geraet_nahe(&q, m, p.h, D::Absetzbecken, 2, 1.6, 2.6, weit).or_else(|| bau.geraet_nahe(&q, m, p.u, D::Absetzbecken, 2, 1.6, 2.6, weit)) {
            let d = bau.b.dinge.last().map_or(p.h, |d| d.hin);
            let (x, y) = technik::halb(D::Absetzbecken, 2).unwrap_or((5.0, 5.0));
            bau.grund(eckig(m, innen(d), 2.0 * x + 0.8, 2.0 * y + 0.8).to_vec(), Grund::Kies);
            bau.grund(eckig(m, innen(d), 2.0 * x - 2.4, 2.0 * y - 2.0).to_vec(), Grund::Klaerbecken);
        }
    }
    super::werke::turm_haus(bau, &q, ort(-0.3 * p.lang, 0.55 * p.tief), p.h, Hausart::Tank, 15.0, 6.5, Dachform::Kuppel, 2.2, true, Fassade::Beton);
    // (wells: small houses in a row, each with its path)
    for i in 0..4 {
        haus_nahe(bau, &q, ort((i as f32 - 1.5) * 0.2 * p.lang, 0.9 * p.tief), p.h, kasten_haus(Fassade::Klinker, 4, 2.4, merkmal::TUER), 3.4, 3.0, 1, Hausart::Schuppen, 9.0);
    }
    // (nobody walks here: groups of trees and shrubs in the meadow)
    for _ in 0..(inhalt(&q).abs() / 170.0) as i32 {
        let k = kasten(&q);
        let m = hin(hin(k.m, k.u, bau.z(-0.5, 0.5) * k.lang), innen(k.u), bau.z(-0.5, 0.5) * k.kurz);
        if drin(&q, m) && !bau.im_haus(m, 3.0) && crate::noise::grad(m.0 / 23.0, m.1 / 23.0, bau.c.salz ^ 0x77) > -0.02 {
            let art = bau.einer(&[Baumart::Birke, Baumart::Linde, Baumart::Strauch, Baumart::Strauch, Baumart::Esche]);
            let h = if art == Baumart::Strauch { bau.z(1.5, 3.0) } else { bau.z(8.0, 15.0) };
            bau.baum(m, h, art);
        }
    }
    zaun(bau, &q, p.o, 3.4, Zaunart::Maschen, 2.0, Some(technik::T_VERBOTEN));
    bau.baeume_in(&q, 16.0, 2);
}

// ---- where the cleaned water leaves

/// the nearest bank within `weit` of a place: a point on land a step from the water, the way to it
fn ufer(bau: &Bau, m: P, weit: f32) -> Option<(P, P)> {
    let mut best: Option<(f32, P, P)> = None;
    for i in 0..48 {
        let d = richtung(i as f32 * core::f32::consts::TAU / 48.0);
        let mut r = 0.0f32;
        while r < weit {
            let w = (bau.a.wasser)(hin(m, d, r).0, hin(m, d, r).1);
            if w < 1.4 {
                if best.is_none_or(|b| r < b.0) {
                    best = Some((r, hin(m, d, r), d));
                }
                break;
            }
            r += (0.8 * w).max(0.5);
        }
    }
    let (_, p, _) = best?;
    // (down to the water, where it falls quickest)
    let wasser = |q: P| (bau.a.wasser)(q.0, q.1);
    let g = (wasser((p.0 + 1.5, p.1)) - wasser((p.0 - 1.5, p.1)), wasser((p.0, p.1 + 1.5)) - wasser((p.0, p.1 - 1.5)));
    (laenge(g) > 0.2).then(|| (p, einheit((-g.0, -g.1))))
}

fn auslauf(bau: &mut Bau, m: P, weit: f32) {
    if let Some((p, d)) = ufer(bau, m, weit) && !bau.im_haus(p, 2.0) && bau.zur_strasse(p, 4.0) > 2.0 {
        bau.b.dinge.push(Ding { x: p.0, z: p.1, hin: d, art: Dingart::Auslauf, wurf: 0 });
    }
}
