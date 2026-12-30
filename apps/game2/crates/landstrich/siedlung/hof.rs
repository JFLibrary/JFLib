//! Farms and what belongs to a village: yards of four sides, three sides, hooks, long houses, vintners' and fishermen's houses, estates.

use super::bau::Bau;
use super::charakter::Charakter;
use super::geo::*;
use super::haus::*;
use super::parzellen::Parzelle;
use super::strassen::*;
use crate::rng::Rng;
use crate::typen::*;
use alloc::vec;
use alloc::vec::Vec;

/// how a farm is laid out
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hofform {
    Vierseit, Dreiseit, Haken, Einhaus, Streu,
}

pub fn hofform(c: &Charakter, r: &mut Rng) -> Hofform {
    use Hofform::*;
    let h = c.weise.hof;
    super::charakter::waehle(r, &[(Vierseit, h[0]), (Dreiseit, h[1]), (Haken, h[2]), (Einhaus, h[3]), (Streu, h[4])])
}

fn scheune(c: &Charakter, r: &mut Rng) -> Kleid {
    let holz = c.weise.alt[5] > 0.3 || r.chance(0.4);
    Kleid {
        fassade: if holz { Fassade::Holz } else if c.weise.alt[2] > 0.3 { Fassade::Backstein } else { *[Fassade::Bruchstein, Fassade::Backstein, Fassade::Fachwerk, Fassade::Putz].get((r.next_u64() >> 9) as usize % 4).unwrap_or(&Fassade::Putz) },
        farbe: farbe(r),
        dach: if r.chance(c.weise.krueppel) { Dachform::Krueppelwalm } else { Dachform::Sattel },
        dachfarbe: c.dachfarbe(r),
        hoch: r.range_f32(4.2, 5.4),
        steil: (c.weise.steil[0] * r.range_f32(0.9, 1.05)).min(1.1),
        merkmale: merkmal::TORE,
    }
}

/// a piece of a plot: from u0 to u1, d0 to d1 as four corners, cut to what the plot has there
pub fn flecken(p: &Parzelle, u0: f32, u1: f32, d0: f32, d1: f32) -> Vec<P> {
    richtig(vec![p.ort(u0, d0), p.ort(u1, d0), p.ort(u1, d1), p.ort(u0, d1)])
}

/// a farm on its plot; false: it did not fit
pub fn bauernhof(bau: &mut Bau, p: &Parzelle, form: Hofform, vor: f32) -> bool {
    let c = bau.c;
    let b = p.breit_in(vor + 12.0).min(p.breit_in(0.0).max(0.7 * p.breit)).min(46.0);
    let t = (p.tief - vor).min(64.0);
    if b < 15.0 || t < 20.0 {
        return false;
    }
    let k = alt(&c, &mut bau.rng);
    let ks = scheune(&c, &mut bau.rng);
    let kst = Kleid { hoch: 3.2, fassade: if bau.ja(0.5) { k.fassade } else { ks.fassade }, merkmale: merkmal::TUER | merkmal::TORE, ..ks };
    let s = if bau.ja(0.5) { 1.0f32 } else { -1.0 };
    // (u mirrored: the house on the left or on the right)
    let u = |a: f32, e: f32| (( s * a).min(s * e), (s * a).max(s * e));
    let hb = 0.5 * b - 1.0;
    let g = if bau.ja(0.62) { 2 } else { 1 };
    let reihe = bau.neue_reihe();
    let o = p.haus_ort(0.0, vor, 0.7 * t);
    let ort = |x: f32, d: f32| hin(hin(o, p.u(), x), p.hin, vor - d);
    let mut haus = Riss::neu(o, p.hin, k);
    let mut stall = Riss::neu(o, p.hin, kst);
    let mut scheuer = Riss::neu(o, p.hin, ks);
    let hw = bau.z(8.5, 10.5).min(0.42 * b);
    let sw = bau.z(6.5, 9.0).min(0.34 * b);
    let bt = bau.z(9.5, 12.5);
    let hof_bis = (t - bt - 1.0).min(bau.z(24.0, 36.0));
    let mut hof = (hw - hb, hb - sw, 2.0, hof_bis);
    match form {
        Hofform::Vierseit | Hofform::Dreiseit => {
            let hl = bau.z(14.0, 20.0).min(hof_bis - 1.0);
            haus.mit(u(-hb, -hb + hw), (0.0, hl), g, false).merkmale |= merkmal::TUER | merkmal::GAUBEN;
            stall.seite(u(hb - sw, hb), (if form == Hofform::Vierseit { 0.0 } else { bau.z(1.0, 7.0) }, hof_bis - 0.5), 1, s < 0.0);
            scheuer.fluegel(u(-hb, hb), (hof_bis, hof_bis + bt), 1);
            if form == Hofform::Vierseit {
                // (the gatehouse between them)
                let q = scheuer.fluegel(u(-hb + hw + 4.6, hb - sw), (0.0, 7.0), 1);
                q.hoch = 3.4;
                q.dachhoch = 0.5 * 7.0 * ks.steil;
            }
        }
        Hofform::Haken => {
            let hl = bau.z(13.0, 19.0).min(hof_bis - 1.0);
            haus.mit(u(-hb, -hb + hw), (0.0, hl), g, false).merkmale |= merkmal::TUER;
            if hof_bis - hl > 8.0 {
                stall.mit(u(-hb, -hb + 0.85 * hw), (hl, hof_bis), 1, false);
            }
            scheuer.fluegel(u(-hb, hb), (hof_bis, hof_bis + bt), 1);
            hof.1 = hb;
        }
        Hofform::Einhaus => {
            // one roof for all: the house in front, the stable and the hay behind
            let w = bau.z(11.0, 14.5).min(0.6 * b);
            let l = bau.z(22.0, 36.0).min(t - 4.0);
            let flach = c.weise.alt[5] > 0.3;
            let quer = flach && l < b;
            if quer {
                haus.fluegel((-0.5 * l, 0.5 * l), (0.0, w), 2).merkmale |= merkmal::TUER | merkmal::BALKONE;
            } else {
                let q = haus.mit(u(-hb, -hb + w), (0.0, l), if flach { 2 } else { 1 }, false);
                q.merkmale |= merkmal::TUER | merkmal::TORE | if flach { merkmal::BALKONE } else { 0 };
                q.hoch = if flach { 2.8 } else { 3.4 };
            }
            if bau.ja(0.75) {
                let l2 = bau.z(12.0, 20.0).min(t - 6.0);
                let d = bau.z(2.0, (t - l2 - 1.0).max(3.0));
                scheuer.seite(u(hb - 9.0, hb), (d, d + l2), 1, s < 0.0);
            }
            hof = (-hb + w, hb, 0.0, l.min(26.0));
        }
        Hofform::Streu => {
            let hl = bau.z(9.0, 13.0);
            haus.fluegel(u(-hb, -hb + hl), (0.0, 9.5), g).merkmale |= merkmal::TUER;
            let d = bau.z(16.0, 22.0);
            scheuer.fluegel(u(-0.2 * b, hb), (d, d + bt), 1);
            stall.seite(u(-hb, -hb + sw), (d - 2.0, (d + 14.0).min(t - 1.0)), 1, s > 0.0);
            hof = (-hb + hl, hb, 0.0, d);
        }
    }
    let passt = |r: &Riss| r.t.is_empty() || super::viertel::in_polygon(&p.e, r);
    if !passt(&haus) || !bau.haus(Hausart::Bauernhaus, &haus.t, reihe, 0.0, 0.5) {
        return false;
    }
    let (x0, x1) = ((s * hof.0).min(s * hof.1), (s * hof.0).max(s * hof.1));
    let ground = richtig(vec![ort(x0, 0.0), ort(x1, 0.0), ort(x1, vor + hof.3), ort(x0, vor + hof.3)]);
    let art = bau.einer(&[Grund::Hof, Grund::Hof, Grund::Kies, Grund::Pflaster]);
    bau.grund(ground, art);
    for (r, a) in [(&scheuer, Hausart::Scheune), (&stall, Hausart::Stall)] {
        for t in &r.t {
            let q = Riss { t: vec![*t], ..Riss::neu(r.o, r.hin, r.k) };
            if passt(&q) {
                bau.haus(a, &q.t, reihe, 0.0, 0.5);
            }
        }
    }
    // ---- a dung heap, a tree with a bench round it in the yard's middle, cobbles before the doors, what a farm needs along its walls
    let mitte = 0.5 * s * (hof.0 + hof.1);
    let quer = 0.5 * (hof.1 - hof.0).abs();
    if quer > 4.0 {
        let l = |x0: f32, x1: f32, d0: f32, d1: f32| richtig(vec![ort(x0, d0), ort(x1, d0), ort(x1, d1), ort(x0, d1)]);
        if art != Grund::Pflaster {
            bau.grund(l(mitte - s * quer, mitte - s * (quer - 2.2), vor + 1.0, vor + 0.7 * hof.3), Grund::Pflaster);
            bau.grund(l(mitte - quer, mitte + quer, vor + hof.3 - 3.0, vor + hof.3), Grund::Pflaster);
        }
        let plaetze = [(0.55, 0.74), (-0.55, 0.74), (0.55, 0.5), (-0.55, 0.5), (0.6, 0.3), (-0.6, 0.3)].map(|(x, y)| ort(mitte + s * x * quer, vor + y * hof.3));
        // (on a slope a gate has a drive up to it, up to four metres long: rather a place that leaves room for one)
        let frei = |weit: f32| plaetze.into_iter().find(|m| !bau.im_haus(*m, 2.5) && !super::zufahrt::vor_neuem_tor(&bau.b, *m, 2.4, weit));
        if let Some(m) = frei(8.5).or_else(|| frei(4.5)) {
            bau.grund(eckig(m, p.u(), 6.0, 5.6).to_vec(), Grund::Beton);
            bau.ding(m, p.hin, Dingart::Misthaufen);
        }
        if quer > 5.5 && hof.3 > 15.0 {
            // (carts go round it)
            let q = ort(mitte, vor + 0.40 * hof.3);
            let r = (0.42 * quer).min(4.6);
            bau.rund(q, r, if bau.b.haeuser.len() % 3 == 0 { Grund::Garten } else { Grund::Rasen });
            let h = bau.z(10.0, 16.0);
            let a = bau.einer(&[Baumart::Linde, Baumart::Kastanie, Baumart::Eiche, Baumart::Birne]);
            bau.baum(q, h, a);
            bau.ding(hin(q, p.hin, 1.4), p.hin, Dingart::Bank);
            if bau.ja(0.35) {
                bau.ding(hin(q, p.u(), r + 1.4), p.hin, Dingart::Brunnen);
            }
        }
        let satz = [Dingart::Traktor, Dingart::Anhaenger, Dingart::Holzstapel, Dingart::Strohballen, Dingart::Holzstapel, Dingart::Fass, Dingart::Anhaenger, Dingart::Kompost];
        let ab = bau.wurf(8) as usize;
        for i in 0..6 {
            // (along the walls to both sides and before the barn)
            let (x, d) = match i { 0 | 1 => (-(quer - 1.7), 0.35 + 0.3 * i as f32), 2 | 3 => (quer - 1.7, 0.2 + 0.25 * (i - 2) as f32), _ => (-0.4 * quer + 0.8 * quer * (i - 4) as f32, 0.90) };
            let q = ort(mitte + s * x, vor + d * hof.3);
            if bau.ja(0.72) && !bau.im_haus(q, 1.5) {
                let h = if i < 4 { p.u() } else { p.hin };
                bau.ding(q, h, satz[(ab + i) % 8]);
            }
        }
        for (x, a) in [(-(quer - 0.9), Dingart::Bank), (-(quer - 0.9), Dingart::Blumenkuebel)] {
            let q = ort(mitte + s * x, vor + if a == Dingart::Bank { 3.2 } else { 5.4 });
            if !bau.im_haus(q, 0.5) {
                bau.ding(q, p.u(), a);
            }
        }
    }
    if bau.ja(0.12) {
        let q = ort(-s * 0.3 * b, vor + hof.3 + bt + 5.0);
        silo(bau, &p.e, q, p.hin);
    }
    hinterland(bau, p, vor + hof.3.max(hof_bis) + bt + 2.0);
    if bau.ja(0.6) {
        let (a, e) = (ort(s * hof.0, vor), ort(s * hof.1, vor));
        let m = mi(a, e, 0.5);
        let art = bau.einer(&[Zaunart::Mauer, Zaunart::Latten, Zaunart::Bruchsteinmauer]);
        if abstand(a, e) > 7.0 && form != Hofform::Vierseit {
            bau.zaun(vec![a, hin(m, einheit(minus(a, m)), 2.4)], art, 1.4);
            bau.zaun(vec![hin(m, einheit(minus(e, m)), 2.4), e], art, 1.4);
        }
    }
    true
}

pub fn silo(bau: &mut Bau, p: &[P], m: P, h: P) -> bool {
    let k = Kleid { fassade: Fassade::Blech, farbe: farbe(&mut bau.rng), dach: Dachform::Kuppel, dachfarbe: 12, hoch: 12.0, steil: 1.0, merkmale: merkmal::FENSTERLOS };
    let mut x = Riss::neu(m, h, k);
    let (d, hh) = (bau.z(4.0, 5.6), bau.z(9.0, 15.0));
    x.turm(0.0, 0.0, d, hh, Dachform::Kuppel, 1.4, true).merkmale |= merkmal::FENSTERLOS;
    bau.stelle(p, Hausart::Silo, &x, 0, 0.5, 0.5)
}

/// behind the buildings: a kitchen garden, then an orchard in rows or a meadow, each behind its fence
pub fn hinterland(bau: &mut Bau, p: &Parzelle, ab: f32) {
    use super::hofraum::{hofgarten, obstgarten, Recht};
    if p.tief < ab + 6.0 {
        return;
    }
    let teile = |a: f32, b: f32| Bau::stueck_von(p, a, b, 0.0);
    let m = if p.tief > ab + 26.0 { ab + bau.z(12.0, 20.0) } else { p.tief };
    if m < p.tief {
        // (the garden ends where the orchard begins)
        let t = m / p.tief;
        let garten = Parzelle { e: [p.e[0], p.e[1], mi(p.e[1], p.e[2], t), mi(p.e[0], p.e[3], t)], tief: m, ..*p };
        hofgarten(bau, &garten, ab, Zaunart::Latten, false);
        bau.grund(teile(m, p.tief), Grund::Wiese);
        let b = p.breit_in(m).min(p.breit_in(p.tief)) - 1.6;
        let r = Recht { m: p.ort(0.0, 0.5 * (m + p.tief)), u: p.u(), a: 0.5 * b, b: 0.5 * (p.tief - m) - 0.8 };
        let r = if r.a >= r.b { r } else { Recht { u: innen(r.u), a: r.b, b: r.a, ..r } };
        if r.b > 4.0 && bau.ja(0.62) {
            obstgarten(bau, &r);
        } else {
            bau.zaun(vec![mi(p.e[1], p.e[2], t), p.e[2], p.e[3], mi(p.e[0], p.e[3], t)], Zaunart::Weidezaun, 1.2);
        }
    } else {
        hofgarten(bau, p, ab, Zaunart::Latten, false);
    }
}

/// a house in a village that is no farm: old and small, or of any later time
pub fn dorfhaus(bau: &mut Bau, p: &Parzelle, zeit: u8) -> bool {
    let c = bau.c;
    let vor = match zeit { 1 => bau.z(0.6, 4.0), _ => bau.z(4.0, 7.0) }.min(0.3 * p.tief);
    let eng = p.breit_in(vor + 7.0).min(p.breit);
    bau.grund(p.e.to_vec(), Grund::Garten);
    let x = if zeit == 1 {
        let k = alt(&c, &mut bau.rng);
        let mut x = Riss::neu(p.haus_ort(0.0, vor, 10.0), p.hin, k);
        let giebel = bau.ja(c.weise.giebel);
        let (b, t) = if giebel { (bau.z(7.0, 9.0), bau.z(9.0, 15.0)) } else { (bau.z(9.5, 15.0), bau.z(7.0, 9.0)) };
        let b = b.min(eng - 2.0).max(5.5);
        x.mit((-0.5 * b, 0.5 * b), (0.0, t), if bau.ja(0.5) { 2 } else { 1 }, !giebel).merkmale |= merkmal::TUER | merkmal::GAUBEN;
        if bau.ja(0.4) {
            let l = bau.z(4.0, 9.0);
            let q = if giebel { x.mit((-0.42 * b, 0.42 * b), (t - 0.2, t + l), 1, false) } else { x.mit((-0.5 * b, -0.5 * b + 5.5), (t - 0.2, t + l), 1, false) };
            q.merkmale = merkmal::TORE;
        }
        x
    } else {
        eigenheim(&c, &mut bau.rng, zeit, p.haus_ort(0.0, vor, 10.0), p.hin, (eng - 5.0).max(7.0))
    };
    let ok = bau.stelle(&p.e, Hausart::Wohnhaus, &x, 0, 0.5, 1.2) || bau.stelle(&p.e, Hausart::Wohnhaus, &Riss { t: x.t[..1].to_vec(), ..Riss::neu(x.o, x.hin, x.k) }, 0, 0.3, 1.0);
    if ok {
        // (a shed or garage, a fence, trees)
        let s = if bau.ja(0.5) { 1.0f32 } else { -1.0 };
        let k = Kleid { fassade: if zeit == 1 { Fassade::Holz } else { x.k.fassade }, farbe: farbe(&mut bau.rng), dach: if bau.ja(0.7) { Dachform::Sattel } else { Dachform::Flach }, dachfarbe: x.k.dachfarbe, hoch: 2.5, steil: 0.8, merkmale: merkmal::TORE };
        let d = bau.z(vor + 2.0, (p.tief - 8.0).max(vor + 3.0));
        let mut g = Riss::neu(p.ort(s * (0.5 * p.breit_in(d + 3.0) - 2.6), d), p.hin, k);
        g.mit((-1.8, 1.8), (0.0, bau.z(5.0, 8.0)), 1, false);
        if bau.stelle(&p.e, if zeit == 1 { Hausart::Schuppen } else { Hausart::Garage }, &g, 0, 0.5, 0.8) && d < vor + 10.0 {
            bau.grund(flecken(p, s * (0.5 * p.breit_in(d) - 2.6) - 1.6, s * (0.5 * p.breit_in(d) - 2.6) + 1.6, 0.0, d), Grund::Kies);
        }
        if bau.ja(0.7) {
            let a = bau.einer(&[Zaunart::Latten, Zaunart::Latten, Zaunart::Hecke, Zaunart::Mauer]);
            bau.zaun(vec![p.e[0], p.ort(-1.2, 0.0)], a, 1.1);
            bau.zaun(vec![p.ort(1.2, 0.0), p.e[1]], a, 1.1);
        }
        // ---- the path to the door, bins, the garden behind
        let hinten = x.t.iter().filter(|t| t.ab < 0.1).flat_map(|t| [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|e| -skalar(minus(t.ecke(e.0, e.1), p.vorn()), p.hin))).fold(0.0f32, f32::max);
        if vor > 1.2 {
            bau.grund(flecken(p, -0.75, 0.75, 0.0, vor + 0.2), Grund::Pflaster);
        }
        if bau.ja(0.4) {
            bau.ding(p.ort(-s * 2.6, (vor - 0.6).max(0.9)), p.hin, if zeit == 1 { Dingart::Bank } else { Dingart::Muelltonnen });
        }
        super::hofraum::hofgarten(bau, p, hinten + 0.3, if zeit == 1 { Zaunart::Latten } else { Zaunart::Hecke }, zeit != 1);
        if bau.ja(0.5) {
            bau.irgendein_baum(p.ort(s * 0.42 * p.breit, 0.4 * vor + 0.8), 0);
        }
    }
    ok
}

/// a vintner's house in a closed street: a gate beside it, the press house across the yard
pub fn winzerhof(bau: &mut Bau, p: &Parzelle, reihe: u32) -> bool {
    let c = bau.c;
    let k = alt(&c, &mut bau.rng);
    let b = p.breit;
    if b < 8.0 || p.tief < 14.0 {
        return false;
    }
    let s = if bau.ja(0.5) { 1.0f32 } else { -1.0 };
    let u = |a: f32, e: f32| ((s * a).min(s * e), (s * a).max(s * e));
    // (up to the walls beside it, a gateway left open at one end)
    let hl = bau.z(10.0, 14.0).min(p.tief - 2.0);
    let Some(st) = bau.einpassen(p.e[0], p.e[1], 0.2, hl, (8.0, 7.0), (1.6, 1.6)) else { return false };
    let (b, hl) = (st.breit, st.tief);
    let hb = 0.5 * b;
    let hw = (b - 3.8).clamp(6.0, 12.0).min(b);
    let mut x = Riss::neu(st.o, st.hin, k);
    let giebel = hw < 9.5 && bau.ja(0.7);
    x.mit(u(-hb, -hb + hw), (0.0, hl), 2, !giebel).merkmale |= merkmal::TUER;
    let t = (p.tief - 1.0).min(30.0);
    if t > hl + 9.0 {
        let w = (0.62 * hw).max(4.5);
        // (the press house beside the wing, not behind it: its gate looks into the open yard)
        x.mit(u(-hb, -hb + w), (hl - 0.2, t), 1, false).merkmale = merkmal::TUER;
        x.fluegel(u(-hb + w - 0.2, hb), (t - 8.0, t), 1).merkmale = merkmal::TORE;
    }
    bau.stutzen(&mut x, reihe);
    if !bau.haus(Hausart::Bauernhaus, &x.t, reihe, 0.0, 0.0) && !bau.haus(Hausart::Bauernhaus, &x.t[..1], reihe, 0.0, 0.0) {
        return false;
    }
    bau.grund(richtig(vec![x.ort(s * (hw - hb), -st.vor), x.ort(s * hb, -st.vor), x.ort(s * hb, t), x.ort(s * (hw - hb), t)]), Grund::Hof);
    bau.zaun(vec![x.ort(s * (hw - hb), 0.1), x.ort(s * hb, 0.1)], Zaunart::Mauer, 2.6);
    hinterland(bau, p, t + 1.0);
    true
}

/// a farm out in the open: a house, long stables, halls, silos, a biogas plant
pub fn aussiedlerhof(bau: &mut Bau, p: &[P], o: P, h: P, lang: f32, tief: f32) {
    let u = innen(mal(h, -1.0));
    let u = if skalar(aussen(u), h) > 0.0 { u } else { mal(u, -1.0) };
    let ort = |x: f32, d: f32| hin(hin(o, u, x), h, -d);
    bau.grund(p.to_vec(), Grund::Wiese);
    let hof = eckig(ort(0.0, 0.5 * tief), u, 0.8 * lang, 0.72 * tief);
    if hof.iter().all(|q| drin(p, *q)) {
        bau.grund(hof.to_vec(), Grund::Lagerplatz);
    }
    let c = bau.c;
    let x = eigenheim(&c, &mut bau.rng, 7, ort(-0.34 * lang, 5.0), h, 14.0);
    bau.stelle(p, Hausart::Wohnhaus, &x, 0, 1.0, 1.0);
    bau.zufahrt(&[ort(-0.12 * lang, 0.0), ort(-0.12 * lang, 0.5 * tief)], 2.2, Belag::Asphalt, Gassenart::Zufahrt);
    let k = Kleid { fassade: Fassade::Blech, farbe: farbe(&mut bau.rng), dach: Dachform::Sattel, dachfarbe: 1, hoch: 4.6, steil: 0.34, merkmale: merkmal::TORE | merkmal::SOLAR };
    for (x0, d, l, t, art) in [(0.18f32, 0.30f32, 0.5f32, 18.0f32, Hausart::Stall), (0.2, 0.62, 0.46, 16.0, Hausart::Halle), (-0.28, 0.7, 0.3, 14.0, Hausart::Scheune)] {
        let mut x = Riss::neu(ort(x0 * lang, d * tief - 0.5 * t), h, k);
        let l = (l * lang).max(14.0);
        x.fluegel((-0.5 * l, 0.5 * l), (0.0, t.min(0.26 * tief)), 1);
        bau.stelle(p, art, &x, 0, 1.5, 1.5);
    }
    for i in 0..1 + bau.wurf(3) {
        silo(bau, p, ort(-0.06 * lang + 6.0 * i as f32, 0.88 * tief), h);
    }
    if bau.ja(0.3) {
        let k = Kleid { fassade: Fassade::Beton, farbe: 6, dach: Dachform::Kuppel, dachfarbe: 3, hoch: 5.0, steil: 1.0, merkmale: merkmal::FENSTERLOS };
        for i in 0..2 {
            let mut x = Riss::neu(ort((0.3 + 0.24 * i as f32) * lang - 6.0, 0.9 * tief), h, k);
            x.turm(0.0, 0.0, 15.0, 5.0, Dachform::Kuppel, 5.0, true).merkmale |= merkmal::FENSTERLOS;
            bau.stelle(p, Hausart::Biogas, &x, 0, 1.0, 1.0);
        }
    }
    // (concrete before the gates, straw, machines, silage, green: betrieb.rs)
    super::betrieb::hof(bau, if hof.iter().all(|q| drin(p, *q)) { &hof } else { p }, u, super::betrieb::Gewerk::Landwirt);
    bau.baeume_in(p, 26.0, 0);
}

/// a manor: the house before its park, a great yard with barns on three sides, `u` along the front of the site (outwards aussen(u))
pub fn gut(bau: &mut Bau, p: &[P], m: P, u: P, lang: f32, tief: f32) {
    let h = aussen(u);
    let ort = |x: f32, d: f32| hin(hin(m, u, x), h, 0.5 * tief - d);
    let c = bau.c;
    bau.grund(p.to_vec(), Grund::Park);
    // ---- the yard in front, the house behind it, the park beyond
    let (hb, ht) = (0.72 * lang, 0.44 * tief);
    let hof = eckig(ort(0.0, 0.5 * ht + 4.0), u, hb, ht);
    // (grass, a drive of gravel round a lawn with a well and limes, cobbles along the barns)
    bau.grund(hof.to_vec(), Grund::Rasen);
    let mitte = ort(0.0, 0.5 * ht + 4.0);
    bau.grund(eckig(mitte, u, 0.46 * hb + 9.0, 0.5 * ht + 9.0).to_vec(), Grund::Kies);
    bau.grund(eckig(ort(0.0, 0.14 * ht + 2.0), u, 5.6, 0.28 * ht + 4.0).to_vec(), Grund::Kies);
    bau.grund(eckig(mitte, u, 0.46 * hb, 0.5 * ht).to_vec(), Grund::Garten);
    bau.ding(mitte, h, Dingart::Brunnen);
    for (x, y) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let hh = bau.z(11.0, 16.0);
        bau.baum(hin(hin(mitte, u, 0.17 * hb * x), h, 0.17 * ht * y), hh, Baumart::Linde);
        bau.ding(hin(hin(mitte, u, 0.08 * hb * x), h, 0.12 * ht * y), mal(h, -y), Dingart::Bank);
    }
    let satz = [Dingart::Traktor, Dingart::Anhaenger, Dingart::Strohballen, Dingart::Holzstapel, Dingart::Strohballen, Dingart::Anhaenger, Dingart::Fass, Dingart::Misthaufen];
    for s in [-1.0f32, 1.0] {
        bau.grund(eckig(ort(s * (0.5 * hb - 4.0), 0.5 * ht + 4.0), u, 8.0, ht - 2.0).to_vec(), Grund::Pflaster);
        bau.grund(eckig(ort(s * (0.25 * hb + 2.0), 0.5 * ht + 4.0), u, 0.5 * hb - 8.0, 4.4).to_vec(), Grund::Kies);
        for i in 0..(ht / 7.5) as i32 {
            if bau.ja(0.62) {
                let a = satz[(i as usize + bau.wurf(3) as usize) % 8];
                let q = ort(s * (0.5 * hb - bau.z(2.6, 6.0)), 6.0 + 7.5 * i as f32);
                bau.ding(q, if i % 3 == 0 { u } else { h }, a);
            }
        }
    }
    let reihe = bau.neue_reihe();
    let ks = scheune(&c, &mut bau.rng);
    for s in [-1.0f32, 1.0] {
        let mut x = Riss::neu(m, h, ks);
        let q = ort(s * (0.5 * hb + 6.0), 0.5 * ht + 4.0);
        x.t.push(Trakt { x: q.0, z: q.1, hin: mal(u, -s), breit: ht - 4.0, tief: 12.0, ab: 0.0, geschosse: 1, hoch: ks.hoch, dach: ks.dach, dachhoch: 6.0 * ks.steil, laengs: true, fassade: ks.fassade, farbe: ks.farbe, dachfarbe: ks.dachfarbe, merkmale: merkmal::TORE });
        bau.stelle(p, if s < 0.0 { Hausart::Scheune } else { Hausart::Stall }, &x, reihe, 0.5, 0.5);
    }
    let mut k = gruenderzeit(&c, &mut bau.rng);
    k.dach = bau.einer(&[Dachform::Mansarde, Dachform::Walm, Dachform::Walm]);
    k.steil = 0.8;
    k.fassade = if c.weise.alt[2] > 0.3 { Fassade::Backstein } else { Fassade::Putz };
    let l = (0.36 * lang).clamp(22.0, 44.0);
    let mut x = Riss::neu(ort(0.0, ht + 9.0), h, k);
    x.fluegel((-0.5 * l, 0.5 * l), (0.0, 13.5), 2).merkmale |= merkmal::TUER | merkmal::GAUBEN;
    let q = x.mit((-4.5, 4.5), (-1.6, 12.0), 2, false);
    q.merkmale |= merkmal::ZIERGIEBEL | merkmal::TUER;
    q.dach = Dachform::Sattel;
    q.dachhoch = 3.6;
    if bau.ja(0.4) {
        let e = 2.0 * k.hoch;
        x.turm(0.5 * l - 2.0, 11.0, 5.0, e + 5.0, Dachform::Zelt, 5.0, true);
    }
    let reihe = bau.neue_reihe();
    bau.stelle(p, Hausart::Schloss, &x, reihe, 0.5, 1.0);
    // ---- the park: a pond, groups of old trees
    let t = ort(bau.z(-0.12, 0.12) * lang, 0.82 * tief);
    let r = 0.09 * lang;
    let teich: Vec<P> = (0..14).map(|i| { let w = i as f32 * core::f32::consts::TAU / 14.0; let d = richtung(w); hin(hin(t, u, d.0 * r * 1.5), h, d.1 * r * 0.9) }).collect();
    if teich.iter().all(|q| drin(p, *q)) {
        bau.grund(teich, Grund::Teich);
        bau.belegen(super::bau::Kiste { m: t, u, a: 1.4 * r, b: 0.9 * r, reihe: 0 });
    }
    let park: Vec<P> = halb(p, ort(0.0, ht + 24.0), mal(h, -1.0));
    if park.len() > 2 {
        bau.baeume_in(&park, 110.0, 2);
    }
    for i in 0..10 {
        let s = if i % 2 == 0 { 1.0 } else { -1.0 };
        let hh = bau.z(12.0, 18.0);
        bau.baum(ort(s * 5.5, 3.0 + 7.0 * (i / 2) as f32), hh, Baumart::Linde);
    }
    let _ = KEINE;
}
