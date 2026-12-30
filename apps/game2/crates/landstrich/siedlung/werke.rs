//! Works, mines, ports, the railway's grounds, the barracks.

use super::anlagen::{mittig, platz, weg_in};
use super::bau::{Bau, Kiste};
use super::geo::*;
use super::haus::*;
use super::linien::Block;
use super::parzellen::baufeld;
use super::plan::{zu, Plan};
use super::viertel::{parkplatz, riegel};
use crate::noise::smooth;
use crate::typen::*;
use alloc::vec;
use alloc::vec::Vec;

const TAU: f32 = core::f32::consts::TAU;

/// a yard: its ground, its front's middle, outwards, along the front (from left to right), its sides
struct Hof<'p> {
    p: &'p [P],
    o: P,
    h: P,
    u: P,
    lang: f32,
    tief: f32,
}

impl Hof<'_> {
    fn ort(&self, u: f32, d: f32) -> P {
        hin(hin(self.o, self.u, u), self.h, -d)
    }
}

/// the yard's own box of a site laid out by the plan (Plan::anlegen)
fn hof_von<'p>(p: &'p [P], u: P) -> Hof<'p> {
    let h = aussen(u);
    let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
    for q in p {
        let (x, y) = (skalar(*q, u), skalar(*q, h));
        lo = (lo.0.min(x), lo.1.min(y));
        hi = (hi.0.max(x), hi.1.max(y));
    }
    Hof { p, o: plus(mal(u, 0.5 * (lo.0 + hi.0)), mal(h, hi.1)), h, u, lang: hi.0 - lo.0, tief: hi.1 - lo.1 }
}

pub fn turm_haus(bau: &mut Bau, p: &[P], m: P, h: P, art: Hausart, breit: f32, hoch: f32, dach: Dachform, spitz: f32, rund: bool, f: Fassade) -> bool {
    let k = Kleid { fassade: f, farbe: farbe(&mut bau.rng), dach, dachfarbe: 12, hoch, steil: 0.0, merkmale: merkmal::FENSTERLOS };
    let mut x = Riss::neu(m, h, k);
    x.turm(0.0, 0.0, breit, hoch, dach, spitz, rund).merkmale |= merkmal::FENSTERLOS;
    bau.stelle(p, art, &x, 0, 2.0, 1.0)
}

/// rows of halls from d0 to d1 behind the front
#[allow(clippy::too_many_arguments)]
fn hallen(bau: &mut Bau, y: &Hof, d0: f32, d1: f32, breit: (f32, f32), tief: (f32, f32), gasse: f32, voll: f32, kind: u8) {
    let mut d = d0;
    while d + tief.0 < d1 {
        let t = bau.z(tief.0, tief.1).min(d1 - d);
        let mut u = -0.5 * y.lang + bau.z(4.0, 9.0);
        while u + breit.0 < 0.5 * y.lang - 3.0 {
            let b = bau.z(breit.0, breit.1).min(0.5 * y.lang - 4.0 - u);
            if bau.ja(voll) {
                for f in [1.0f32, 0.74, 0.5] {
                    let (hb, ht) = (b * f, t * if f < 0.6 { 0.7 } else { 1.0 });
                    let mut k = halle(&mut bau.rng);
                    let art = match kind {
                        0 => { k.dach = if bau.ja(0.7) { Dachform::Shed } else { Dachform::Flach }; k.fassade = if bau.ja(0.6) { Fassade::Klinker } else { Fassade::Beton }; k.hoch = 6.0; Hausart::Fabrik }
                        1 => { k.dach = Dachform::Sattel; k.steil = 0.28; k.hoch = bau.z(9.0, 15.0); k.fassade = Fassade::Blech; Hausart::Fabrik }
                        3 => { k.fassade = bau.einer(&[Fassade::Backstein, Fassade::Backstein, Fassade::Klinker, Fassade::Putz, Fassade::Beton]); k.dach = bau.einer(&[Dachform::Flach, Dachform::Sattel, Dachform::Shed, Dachform::Sattel]); k.hoch = bau.z(3.4, 4.8); Hausart::Fabrik }
                        4 => { k.dach = Dachform::Flach; k.hoch = bau.z(8.0, 12.0); Hausart::Lager }
                        _ => { k.dach = bau.einer(&[Dachform::Flach, Dachform::Flach, Dachform::Sattel, Dachform::Tonne]); Hausart::Halle }
                    };
                    let g = if kind == 3 { 2 + bau.wurf(4) as u8 } else { 1 };
                    let mut x = Riss::neu(y.ort(u + 0.5 * b, d + 0.5 * (t - ht)), y.h, k);
                    if kind == 1 && hb > 34.0 {
                        // (bays side by side, their gables to the street)
                        let n = (hb / 22.0) as i32 + 1;
                        for i in 0..n {
                            let a = -0.5 * hb + hb * i as f32 / n as f32;
                            x.mit((a, a + hb / n as f32), (0.0, ht), 1, false);
                        }
                    } else {
                        x.fluegel((-0.5 * hb, 0.5 * hb), (0.0, ht), g);
                        if bau.ja(0.4) && hb > 20.0 {
                            let q = x.fluegel((-0.5 * hb + 2.0, -0.5 * hb + 2.0 + bau.z(8.0, 0.6 * hb)), (-5.0, 0.2), 2);
                            q.hoch = 3.3;
                            q.dach = Dachform::Flach;
                            q.dachhoch = 0.0;
                            q.merkmale = merkmal::TUER;
                        }
                    }
                    // (where it does not fit as it is, a little aside: the block's edges are no rectangle)
                    let mut da = false;
                    for s in [(0.0f32, 0.0f32), (0.22, 0.0), (-0.22, 0.0), (0.0, 0.25), (0.0, -0.25)] {
                        if f == 1.0 && s != (0.0, 0.0) {
                            break;
                        }
                        let v = hin(mal(y.u, s.0 * b), y.h, s.1 * t);
                        let q = Riss { t: x.t.iter().map(|w| Trakt { x: w.x + v.0, z: w.z + v.1, ..*w }).collect(), ..Riss::neu(x.o, x.hin, x.k) };
                        let reihe = bau.neue_reihe();
                        if bau.stelle(y.p, art, &q, reihe, 4.0, 4.0) {
                            da = true;
                            break;
                        }
                    }
                    if da {
                        break;
                    }
                }
            } else {
                lager(bau, y.p, y.ort(u + 0.5 * b, d + 0.5 * t), y.u, 0.8 * b, 0.8 * t);
            }
            u += b + gasse * bau.z(0.8, 1.6);
        }
        d += t + gasse * bau.z(0.9, 1.5);
    }
}

/// a yard full of what waits there
fn lager(bau: &mut Bau, p: &[P], m: P, u: P, lang: f32, breit: f32) {
    let e = eckig(m, u, lang, breit);
    if !e.iter().all(|q| drin(p, *q)) {
        return;
    }
    bau.grund(e.to_vec(), Grund::Lagerplatz);
    let art = bau.einer(&[Dingart::Container, Dingart::Container, Dingart::Palettenstapel, Dingart::Rohre, Dingart::Kabeltrommel, Dingart::Fass, Dingart::Muellcontainer]);
    let v = innen(u);
    let (nx, ny) = ((lang / 8.0) as i32, (breit / 5.0) as i32);
    for i in 0..nx.min(12) {
        for j in 0..ny.min(6) {
            if bau.ja(0.45) {
                let q = hin(hin(m, u, (i as f32 + 0.5) * 8.0 - 0.5 * lang), v, (j as f32 + 0.5) * 5.0 - 0.5 * breit);
                bau.ding(q, u, art);
            }
        }
    }
}

fn tanks(bau: &mut Bau, p: &[P], m: P, u: P, zahl: i32, r: f32, hoch: f32) {
    let v = innen(u);
    let n = (crate::math::sqrt(zahl as f32) + 0.5) as i32;
    for i in 0..n {
        for j in 0..(zahl / n.max(1)).max(1) {
            let q = hin(hin(m, u, (i as f32 - 0.5 * (n - 1) as f32) * (2.0 * r + 5.0)), v, (j as f32 - 0.5) * (2.0 * r + 5.0));
            turm_haus(bau, p, q, v, Hausart::Tank, 2.0 * r, hoch, Dachform::Flach, 0.0, true, Fassade::Blech);
        }
    }
}

fn kesselhaus(bau: &mut Bau, y: &Hof, u: f32, d: f32) {
    let k = Kleid { fassade: Fassade::Backstein, farbe: 3, dach: Dachform::Flach, dachfarbe: 12, hoch: 14.0, steil: 0.0, merkmale: merkmal::TORE };
    let mut x = Riss::neu(y.ort(u, d), y.h, k);
    x.fluegel((-11.0, 11.0), (0.0, 15.0), 1);
    if bau.stelle(y.p, Hausart::Kraftwerk, &x, 0, 2.0, 2.0) {
        let h = bau.z(34.0, 70.0);
        for v in [(16.0f32, 7.0f32), (-16.0, 7.0), (0.0, 21.0)] {
            if turm_haus(bau, y.p, y.ort(u + v.0, d + v.1), y.h, Hausart::Schlot, 4.2, h, Dachform::Ohne, 0.0, true, Fassade::Backstein) {
                break;
            }
        }
    }
}

fn werkshof(bau: &mut Bau, y: &Hof, kind: u8) {
    let boden = bau.einer(&[Grund::Asphalt, Grund::Beton, Grund::Asphalt, Grund::Kies]);
    bau.grund(y.p.to_vec(), boden);
    // ---- the offices at the gate, the way through the yard
    let tor = bau.z(-0.3, 0.3) * y.lang;
    let halb = 3.6;
    let l: Vec<P> = [0.0f32, 0.34, 0.68, 0.96].iter().map(|t| y.ort(tor, t * y.tief)).collect();
    let l = super::plan::teile_wo(&l, 4.0, &|q| drin(y.p, q) || abstand(q, l[0]) < 1.0);
    if let Some(l) = l.first() {
        bau.zufahrt(l, halb, Belag::Asphalt, Gassenart::Zufahrt);
    }
    let s = if tor > 0.0 { -1.0f32 } else { 1.0 };
    let br = (0.34 * y.lang).clamp(16.0, 52.0);
    let g = 2 + bau.wurf(4) as u8;
    let x = kontor(&mut bau.rng, y.ort(tor + s * (0.5 * br + 9.0), 5.0), y.h, br, 14.0, g);
    bau.stelle(y.p, Hausart::Buero, &x, 0, 1.0, 2.0);
    let k = Kleid { fassade: Fassade::Klinker, farbe: 2, dach: Dachform::Flach, dachfarbe: 12, hoch: 3.0, steil: 0.0, merkmale: merkmal::TUER };
    let mut x = Riss::neu(y.ort(tor - s * 7.5, 3.0), y.h, k);
    x.fluegel((-2.6, 2.6), (0.0, 5.0), 1);
    bau.stelle(y.p, Hausart::Wache, &x, 0, 0.3, 1.0);
    let ab = 26.0f32.min(0.3 * y.tief);
    // ---- what is made there
    match kind {
        2 => {
            let (d, u) = (bau.z(0.45, 0.7) * y.tief, -s * 0.28 * y.lang);
            let (r, h) = (bau.z(5.0, 9.0), bau.z(9.0, 15.0));
            let zahl = 4 + bau.wurf(6) as i32;
            tanks(bau, y.p, y.ort(u, d), y.u, zahl, r, h);
            kesselhaus(bau, y, s * 0.3 * y.lang, 0.6 * y.tief);
            // (columns)
            for i in 0..3 {
                let h = bau.z(18.0, 38.0);
                turm_haus(bau, y.p, y.ort(s * (0.05 * y.lang + 8.0 * i as f32), 0.5 * y.tief), y.h, Hausart::Tank, 3.2, h, Dachform::Kuppel, 1.2, true, Fassade::Blech);
            }
            hallen(bau, y, ab, y.tief - 6.0, (18.0, 44.0), (14.0, 28.0), 12.0, 0.7, 5);
        }
        3 => {
            kesselhaus(bau, y, -s * 0.2 * y.lang, 0.55 * y.tief);
            for i in 0..4 {
                turm_haus(bau, y.p, y.ort(s * (0.3 * y.lang + 6.2 * i as f32), 0.62 * y.tief), y.h, Hausart::Silo, 5.8, 24.0, Dachform::Flach, 0.0, true, Fassade::Beton);
            }
            hallen(bau, y, ab, y.tief - 6.0, (20.0, 46.0), (14.0, 24.0), 11.0, 0.85, 3);
        }
        k => {
            if k != 4 && bau.ja(0.7) {
                let u = -s * bau.z(0.2, 0.36) * y.lang;
                kesselhaus(bau, y, u, 0.72 * y.tief);
            }
            let m = (y.lang / 90.0).clamp(0.6, 1.6);
            let (b, t) = match k { 1 => ((40.0 * m, 88.0 * m), (52.0 * m, 96.0 * m)), 4 => ((60.0 * m, 120.0 * m), (48.0 * m, 80.0 * m)), _ => ((34.0 * m, 72.0 * m), (28.0 * m, 60.0 * m)) };
            hallen(bau, y, ab, y.tief - 6.0, b, t, 14.0, 0.84, k);
        }
    }
    if bau.ja(0.7) {
        let (a, e) = (y.ort(tor - 5.0, 0.0), y.ort(tor + 5.0, 0.0));
        zaun_mit_tor(bau, y.p, mi(a, e, 0.5), 5.0, Zaunart::Maschen, 2.2);
    }
    let q = eckig(y.ort(tor + s * (br + 28.0), 13.0), y.u, 34.0, 16.0);
    if q.iter().all(|e| drin(y.p, *e) && !bau.im_haus(*e, 1.0)) && !bau.im_haus(mi(q[0], q[2], 0.5), 6.0) {
        parkplatz(bau, q.to_vec(), 0.5);
        let k = kasten(&q);
        bau.belegen(super::bau::Kiste { m: k.m, u: k.u, a: 0.5 * k.lang, b: 0.5 * k.kurz, reihe: 0 });
    }
    // ---- the rest of the yard: goods, lorries, heaps
    use super::betrieb::Gewerk;
    super::betrieb::hof(bau, y.p, y.u, match kind { 2 => Gewerk::Chemie, 1 => Gewerk::Huette, _ => Gewerk::Fabrik });
    bau.baeume_in(y.p, 5.0, 1);
}

/// a fence round a polygon with an opening at `tor`
fn zaun_mit_tor(bau: &mut Bau, p: &[P], tor: P, halb: f32, art: Zaunart, hoch: f32) {
    for t in super::plan::teile_wo(&zu(p), 1.5, &|q| abstand(q, tor) > halb) {
        bau.zaun(duenn(&t, 0.1), art, hoch);
    }
}

pub fn fabrik(bau: &mut Bau, b: &Block, zelle: u32) {
    let Some(p) = platz(b) else { return };
    let kind = (crate::noise::hash2(zelle as i32, 3, bau.c.salz) % 5) as u8;
    let kind = if bau.ja(0.7) { kind } else { bau.wurf(5) as u8 };
    let q = p.f.p.clone();
    // (all of the block, however it is cut: what does not fit in is left out)
    let y = hof_von(&q, p.u);
    werkshof(bau, &y, kind);
}

/// the one great works of a town
pub fn werk(bau: &mut Bau, plan: &Plan, b: &Block, u: P) {
    let Some(f) = baufeld(b) else { return };
    let y = hof_von(&f.p, u);
    bau.grund(f.p.clone(), Grund::Beton);
    // ---- tracks from the railway through the yard
    let s = if zur_bahn(plan, y.ort(-0.5 * y.lang, 0.7 * y.tief)) < zur_bahn(plan, y.ort(0.5 * y.lang, 0.7 * y.tief)) { -1.0f32 } else { 1.0 };
    for (i, d) in [0.72f32, 0.72 + 5.0 / y.tief].iter().enumerate() {
        let (a, e) = (y.ort(s * 0.5 * y.lang, d * y.tief), y.ort(-s * 0.36 * y.lang, d * y.tief));
        let mut l = if i == 0 { anschluss(bau, plan, a, mal(y.u, -s)).unwrap_or_else(|| vec![a]) } else { vec![hin(a, y.u, -s * 34.0)] };
        l.push(mi(a, e, 0.5));
        l.push(e);
        gleis(bau, l);
    }
    // (power, the main halls, the offices)
    kraft(bau, &y, 0.36 * y.lang * -s, 0.8 * y.tief, y.lang > 500.0);
    werkshof_ohne_grund(bau, &y);
}

fn werkshof_ohne_grund(bau: &mut Bau, y: &Hof) {
    let n = bau.b.flaechen.len();
    let kind = bau.einer(&[1u8, 0, 1]);
    werkshof(bau, y, kind);
    // (its ground would lie over the tracks)
    bau.b.flaechen.remove(n);
}

fn kraft(bau: &mut Bau, y: &Hof, u: f32, d: f32, gross: bool) {
    let k = Kleid { fassade: Fassade::Beton, farbe: 3, dach: Dachform::Flach, dachfarbe: 12, hoch: if gross { 34.0 } else { 20.0 }, steil: 0.0, merkmale: merkmal::FENSTERLOS };
    let g = if gross { 1.0 } else { 0.6 };
    let mut x = Riss::neu(y.ort(u, d - 18.0 * g), y.h, k);
    x.fluegel((-26.0 * g, 26.0 * g), (0.0, 24.0 * g), 1);
    let q = x.fluegel((-26.0 * g, 26.0 * g), (-14.0 * g, 0.2), 1);
    q.hoch = 16.0 * g;
    q.merkmale = merkmal::TORE;
    let reihe = bau.neue_reihe();
    if bau.stelle(y.p, Hausart::Kraftwerk, &x, reihe, 3.0, 3.0) {
        for i in 0..if gross { 3 } else { 2 } {
            let h = if gross { 110.0 } else { 62.0 };
            turm_haus(bau, y.p, x.ort((i as f32 - 0.5) * 22.0 * g, 24.0 * g + 9.0), y.h, Hausart::Schlot, 5.6, h, Dachform::Ohne, 0.0, true, Fassade::Beton);
        }
    }
}

pub fn kraftwerk(bau: &mut Bau, b: &Block) {
    let Some(p) = platz(b) else { return };
    let q = p.f.p.clone();
    let y = Hof { p: &q, o: p.o, h: p.h, u: p.u, lang: p.lang, tief: p.tief };
    bau.grund(q.clone(), Grund::Beton);
    kraft(bau, &y, 0.0, 0.5 * y.tief, true);
    // ---- cooling towers, coal, the switchyard
    let k = kasten(&q);
    let mut da = 0;
    for i in [-1i32, 1, 0, -2, 2] {
        for v in [-0.3f32, 0.3] {
            if da < 2 {
                let m = hin(hin(k.m, k.u, i as f32 * 0.22 * k.lang), innen(k.u), v * k.kurz);
                da += i32::from(turm_haus(bau, &q, m, p.h, Hausart::Kuehlturm, 42.0, 62.0, Dachform::Ohne, 0.0, true, Fassade::Beton));
            }
        }
    }
    let (hb, ht) = (0.3 * k.lang, 0.3 * k.kurz);
    for v in [(0.3f32, 0.3f32), (-0.3, 0.3), (0.3, -0.3), (-0.3, -0.3)] {
        let m = hin(hin(k.m, k.u, v.0 * k.lang), innen(k.u), v.1 * k.kurz);
        if !bau.im_haus(m, 14.0) && eckig(m, k.u, hb, ht).iter().all(|e| drin(&q, *e) && !bau.im_haus(*e, 2.0)) {
            super::versorgung::umspannwerk(bau, &eckig(m, k.u, hb.min(60.0), ht.min(44.0)));
            break;
        }
    }
    hallen(bau, &y, 8.0, y.tief - 6.0, (20.0, 40.0), (14.0, 26.0), 16.0, 0.5, 5);
    super::betrieb::hof(bau, y.p, y.u, super::betrieb::Gewerk::Zeche);
    zaun_mit_tor(bau, &q, p.o, 5.0, Zaunart::Maschen, 2.4);
}

/// behind a quay: tracks along it, a street with lamps, sheds and tall warehouses, between them what came and what goes (betrieb.rs); a block that is
/// deeper than a harbour of this town needs ends in green
pub fn hafen(bau: &mut Bau, b: &Block) {
    let Some(f) = baufeld(b) else { return };
    // ---- its side to the water
    let wasser = |s: &super::parzellen::Seite| { let m = an_stelle(&s.p, 0.5 * s.lang).0; bau.boden.wasser(m) };
    let Some(s) = f.seiten.iter().filter(|s| s.lang > 40.0).min_by(|a, b| wasser(a).total_cmp(&wasser(b))) else { return fabrik(bau, b, 0) };
    let nah = wasser(s) < 60.0;
    let u = einheit(minus(s.p[s.p.len() - 1], s.p[0]));
    let o = an_stelle(&s.p, 0.5 * s.lang).0;
    if nah {
        // (the quay with its cranes lies before the block, by the water: uferzone)
        bau.kaien.extend(super::uferzone::seite(o, aussen(u), s.lang));
    }
    let y = hof_von(&f.p, u);
    let vor = (skalar(y.o, y.h) - skalar(o, y.h)).max(0.0);
    // ---- as deep as it has to be
    let genug = vor + if bau.c.gross { 170.0 } else { 78.0 };
    let mut p = f.p.clone();
    if y.tief > genug + 26.0 {
        p = halb(&f.p, y.ort(0.0, genug), y.h);
        let rest = halb(&f.p, y.ort(0.0, genug), mal(y.h, -1.0));
        if inhalt(&p).abs() + inhalt(&rest).abs() > 1.02 * inhalt(&f.p).abs() || p.len() < 3 {
            p = f.p.clone();
        } else {
            let rest = richtig(rest);
            bau.grund(rest.clone(), Grund::Wiese);
            bau.baeume_in(&rest, 38.0, 2);
            p = richtig(p);
        }
    }
    // ---- parcels along the water, each with a surface of its own
    let zahl = ((y.lang / 74.0) as i32).max(1);
    for i in 0..zahl {
        let x = |i: i32| (i as f32 / zahl as f32 - 0.5) * (y.lang + 4.0);
        let q = halb(&halb(&p, y.ort(x(i), 0.0), y.u), y.ort(x(i + 1), 0.0), mal(y.u, -1.0));
        if q.len() > 2 {
            let g = bau.einer(&[Grund::Beton, Grund::Asphalt, Grund::Verbund, Grund::Pflaster]);
            bau.grund(q, g);
        }
    }
    let y = Hof { p: &p, tief: y.tief.min(genug), ..y };
    let mut d = 3.0 + vor;
    if nah && y.lang > 90.0 && y.tief - vor > 46.0 {
        // ---- two tracks behind the cranes, wagons on them
        for i in 0..2 {
            let v = [y.ort(-0.46 * y.lang, d + 3.0 + 4.7 * i as f32), y.ort(0.0, d + 3.0 + 4.7 * i as f32), y.ort(0.46 * y.lang, d + 3.0 + 4.7 * i as f32)];
            for t in super::plan::teile_wo(&v, 4.0, &|q| drin(&p, q) && rand_abstand(&p, q) > 2.2) {
                if bogenmass(&t) > 50.0 {
                    gleis(bau, t.clone());
                    wagen(bau, &t, 0.35, Dingart::Gueterwagen);
                }
            }
        }
        d += 11.0;
    }
    // ---- the street through it
    let l = [y.ort(-0.5 * y.lang, d + 3.4), y.ort(0.0, d + 3.4), y.ort(0.5 * y.lang, d + 3.4)];
    // (not where the bank comes into the block: along the water it would stand on piers for its whole length)
    for t in super::plan::teile_wo(&l, 4.0, &|q| drin(&p, q) && !bau.im_haus(q, 3.0) && bau.boden.wasser(q) > 5.5) {
        if bogenmass(&t) > 40.0 && y.tief - vor > 40.0 {
            bau.zufahrt(&t, 3.0, Belag::Asphalt, Gassenart::Zufahrt);
            for i in 0..(bogenmass(&t) / 28.0) as i32 {
                let (q, r) = an_stelle(&t, (i as f32 + 0.5) * 28.0);
                bau.klein(hin(q, innen(r), 3.8), aussen(r), Dingart::Laterne, 0);
            }
        }
    }
    if y.tief - vor > 40.0 {
        d += 8.6;
    }
    // ---- rows of houses and stores
    let c = bau.c;
    let mut nr = 0;
    while d + 16.0 < y.tief {
        let t = bau.z(17.0, 25.0);
        let mut v = -0.5 * y.lang + 5.0;
        while v + 16.0 < 0.5 * y.lang {
            let br = bau.z(24.0, 50.0).min(0.5 * y.lang - 4.0 - v);
            match bau.wurf(if nr == 0 { 9 } else { 7 }) {
                0 => lager(bau, y.p, y.ort(v + 0.5 * br, d + 0.5 * t), y.u, br, t),
                1 if nr > 0 => { let h = bau.z(10.0, 18.0); tanks(bau, y.p, y.ort(v + 0.5 * br, d + 0.5 * t), y.u, 2, 7.0, h); }
                2 | 3 => {
                    // (a shed: long, low, gate by gate)
                    let k = Kleid { fassade: bau.einer(&[Fassade::Blech, Fassade::Backstein, Fassade::Blech]), farbe: farbe(&mut bau.rng), dach: bau.einer(&[Dachform::Sattel, Dachform::Tonne]), dachfarbe: 12, hoch: 6.4, steil: 0.26, merkmale: merkmal::TORE };
                    let mut x = Riss::neu(y.ort(v + 0.5 * br, d), y.h, k);
                    x.fluegel((-0.5 * br, 0.5 * br), (0.0, t), 1);
                    bau.stelle(y.p, Hausart::Halle, &x, 0, 1.0, 2.0);
                }
                4 => {} // (left to what lies in the open)
                _ => {
                    let k = Kleid { fassade: if c.nord() || bau.ja(0.6) { Fassade::Backstein } else { Fassade::Beton }, farbe: farbe(&mut bau.rng), dach: bau.einer(&[Dachform::Sattel, Dachform::Flach, Dachform::Mansarde]), dachfarbe: c.dachfarbe(&mut bau.rng), hoch: 3.6, steil: 0.7, merkmale: merkmal::TORE };
                    let g = 3 + bau.wurf(4) as u8;
                    let mut x = Riss::neu(y.ort(v + 0.5 * br, d), y.h, k);
                    x.fluegel((-0.5 * br, 0.5 * br), (0.0, t.min(22.0)), g);
                    bau.stelle(y.p, Hausart::Hafenspeicher, &x, 0, 1.0, 2.0);
                }
            }
            v += br + bau.z(5.0, 14.0);
        }
        d += t + if nr % 2 == 0 { bau.z(24.0, 34.0) } else { bau.z(11.0, 15.0) };
        nr += 1;
    }
    // ---- a belt over a store for what is poured
    if y.tief - vor > 60.0 && bau.ja(0.6) {
        if let Some(q) = bau.geraet_nahe(y.p, y.ort(0.2 * y.lang, 0.6 * y.tief), y.h, Dingart::Foerderband, 1, 1.0, 1.0, 50.0) {
            let gut = 7 + bau.wurf(4) as u16;
            bau.geraet_nahe(y.p, hin(q, y.h, -19.0), y.h, Dingart::Haufen, gut, 1.0, 0.0, 12.0);
        }
    }
    super::betrieb::hof(bau, y.p, y.u, super::betrieb::Gewerk::Hafen);
}

// ---- the mine

pub fn zeche(bau: &mut Bau, plan: &Plan, b: &Block, u: P) {
    let Some(f) = baufeld(b) else { return };
    let y = hof_von(&f.p, u);
    let g = (y.lang / 270.0).clamp(0.7, 2.0);
    bau.grund(f.p.clone(), Grund::Lagerplatz);
    // ---- tracks for the coal
    let s = if zur_bahn(plan, y.ort(-0.5 * y.lang, 0.8 * y.tief)) < zur_bahn(plan, y.ort(0.5 * y.lang, 0.8 * y.tief)) { -1.0f32 } else { 1.0 };
    for i in 0..4 {
        let d = 0.80 * y.tief + 5.0 * i as f32;
        let (a, e) = (y.ort(s * 0.5 * y.lang, d), y.ort(-s * 0.42 * y.lang, d));
        let mut l = if i == 0 { anschluss(bau, plan, a, mal(y.u, -s)).unwrap_or_else(|| vec![a]) } else { vec![mi(y.ort(s * 0.5 * y.lang, d - 5.0), y.ort(s * 0.5 * y.lang, d), 0.0), hin(a, y.u, -s * 30.0)] };
        l.push(mi(a, e, 0.6));
        l.push(e);
        gleis(bau, l.clone());
        wagen(bau, &l, 0.4, Dingart::Gueterwagen);
    }
    // ---- winding towers over the shafts, their engine houses, the washery, the bathhouse
    let k = Kleid { fassade: Fassade::Klinker, farbe: 3, dach: Dachform::Flach, dachfarbe: 12, hoch: 11.0, steil: 0.0, merkmale: 0 };
    for (i, v) in [-0.16f32, 0.14].iter().enumerate() {
        let m = y.ort(v * y.lang, 0.44 * y.tief);
        let h = if i == 0 { 46.0 } else { 38.0 };
        turm_haus(bau, y.p, m, y.h, Hausart::Foerderturm, 10.5, h, Dachform::Flach, 0.0, false, Fassade::Blech);
        let mut x = Riss::neu(hin(m, y.h, 34.0), y.h, k);
        x.fluegel((-9.0, 9.0), (0.0, 14.0), 1).merkmale = merkmal::TUER;
        bau.stelle(y.p, Hausart::Fabrik, &x, 0, 1.0, 2.0);
    }
    let mut x = Riss::neu(y.ort(-0.02 * y.lang, 0.60 * y.tief), y.h, Kleid { hoch: 26.0, merkmale: merkmal::FENSTERLOS, ..k });
    x.fluegel((-19.0 * g, 19.0 * g), (0.0, 17.0), 1);
    let q = x.aufsatz((-19.0 * g, -14.0 * g), (-12.0, 0.2), 14.0, 4.0, Dachform::Flach, 0.0);
    q.merkmale = merkmal::FENSTERLOS;
    // (no hall under the bridge its belt comes in on)
    let bruecke = Bau::kiste(q, 0);
    let reihe = bau.neue_reihe();
    if bau.stelle(y.p, Hausart::Fabrik, &x, reihe, 2.0, 2.0) {
        bau.belegen(bruecke);
    }
    kraft(bau, &y, 0.36 * y.lang, 0.56 * y.tief, false);
    turm_haus(bau, y.p, y.ort(-0.38 * y.lang, 0.5 * y.tief), y.h, Hausart::Gasometer, 34.0 * g.min(1.4), 38.0, Dachform::Kuppel, 5.0, true, Fassade::Blech);
    turm_haus(bau, y.p, y.ort(0.40 * y.lang, 0.28 * y.tief), y.h, Hausart::Kuehlturm, 24.0, 30.0, Dachform::Ohne, 0.0, true, Fassade::Holz);
    let c = bau.c;
    for (v, l, ge) in [(-0.33f32, 44.0f32, 3u8), (0.02, 38.0, 2), (0.30, 34.0, 2)] {
        let mut kl = gruenderzeit(&c, &mut bau.rng);
        kl.fassade = Fassade::Backstein;
        let mut x = Riss::neu(y.ort(v * y.lang, 7.0), y.h, kl);
        x.fluegel((-0.5 * l * g, 0.5 * l * g), (0.0, 14.0), ge).merkmale |= merkmal::TUER;
        bau.stelle(y.p, Hausart::Buero, &x, 0, 1.0, 2.0);
    }
    hallen(bau, &y, 24.0, 0.78 * y.tief, (18.0, 34.0), (14.0, 24.0), 12.0, 0.5, 3);
    super::betrieb::hof(bau, y.p, y.u, super::betrieb::Gewerk::Zeche);
    zaun_mit_tor(bau, &f.p, y.ort(-0.12 * y.lang, 0.0), 5.0, Zaunart::Mauer, 2.4);
}

// ---- the railway

fn zur_bahn(plan: &Plan, p: P) -> f32 {
    plan.schienen.iter().map(|s| an_linie(&s.l, p).0).fold(f32::MAX, f32::min)
}

/// half the ground a track takes
pub const GLEIS_BREIT: f32 = 1.9;

/// a track laid: nothing stands on it
pub fn gleis(bau: &mut Bau, l: Vec<P>) {
    let l = if l.len() < 2 { l } else { bau.gleis_ohne_strassen(&l) };
    if l.len() < 2 || bogenmass(&l) < 12.0 {
        return;
    }
    for w in l.windows(2) {
        let m = mi(w[0], w[1], 0.5);
        bau.belegen(Kiste { m, u: einheit(minus(w[1], w[0])), a: 0.5 * abstand(w[0], w[1]), b: GLEIS_BREIT, reihe: 0 });
    }
    bau.b.gleise.push(l);
}

/// the ground of a yard of sidings, laid under everything from the `unten`th on: ballast under the tracks and between them where they lie close; beyond
/// them, where they run together towards the yard's ends, what grows where nobody goes: grass, birches, shrubs
pub fn gleisfeld(bau: &mut Bau, schienen: &[Vec<P>], b: &Block, unten: usize) {
    let Some(f) = baufeld(b) else { return };
    let gleise: Vec<Vec<P>> = bau.b.gleise.iter().chain(schienen).flat_map(|l| super::plan::teile_wo(l, 4.0, &|q| drin(&f.p, q))).filter(|t| t.len() > 1 && bogenmass(t) > 6.0).collect();
    let oben = bau.b.flaechen.split_off(unten);
    bau.grund(f.p.clone(), Grund::Brache);
    for t in &gleise {
        let t = duenn(t, 0.1);
        bau.grund(richtig(daneben(&t, 2.5).into_iter().chain(daneben(&t, -2.5).into_iter().rev()).collect()), Grund::Gleisschotter);
    }
    bau.b.flaechen.extend(oben);
    let k = kasten(&f.p);
    for _ in 0..(inhalt(&f.p).abs() / 60.0) as i32 {
        let q = hin(hin(k.m, k.u, bau.z(-0.5, 0.5) * k.lang), innen(k.u), bau.z(-0.5, 0.5) * k.kurz);
        if !drin(&f.p, q) || rand_abstand(&f.p, q) < 2.0 || gleise.iter().any(|t| an_linie(t, q).0 < 6.0) {
            continue;
        }
        if bau.ja(0.45) {
            let h = bau.z(4.0, 11.0);
            bau.baum(q, h, Baumart::Birke);
        } else {
            let h = bau.z(0.9, 2.4);
            bau.baum(q, h, Baumart::Strauch);
        }
    }
}

fn wagen(bau: &mut Bau, l: &[P], voll: f32, art: Dingart) {
    let ganz = bogenmass(l);
    let mut s = 20.0;
    while s < ganz - 10.0 {
        if bau.ja(voll) {
            let zahl = 2 + bau.wurf(6);
            for _ in 0..zahl {
                if s > ganz - 10.0 {
                    break;
                }
                let (p, d) = an_stelle(l, s);
                let a = if bau.ja(0.75) { art } else { bau.einer(&[Dingart::Kesselwagen, Dingart::Flachwagen, Dingart::Gueterwagen]) };
                let wurf = bau.rng.next_u64() as u16;
                // (none on a bridge)
                if [-6.0f32, 0.0, 6.0].iter().all(|w| { let q = hin(p, d, *w); (bau.a.wasser)(q.0, q.1) > 2.0 }) {
                    bau.b.dinge.push(Ding { x: p.0, z: p.1, hin: d, art: a, wurf });
                }
                s += 12.6;
            }
        }
        s += 26.0;
    }
}

/// a siding from the nearest line to the place z, where it runs in the direction d: its points up to z
fn anschluss(bau: &mut Bau, plan: &Plan, z: P, d: P) -> Option<Vec<P>> {
    anschluss_wert(bau, plan, z, d).1
}

/// the same with how bad it is (its tightest curve, 1/m, and more)
fn anschluss_wert(bau: &mut Bau, plan: &Plan, z: P, d: P) -> (f32, Option<Vec<P>>) {
    let mut best: (f32, Option<Vec<P>>) = (1.0 / 62.0, None);
    for s in &plan.schienen {
        let ganz = bogenmass(&s.l);
        let (weg, am) = an_linie(&s.l, z);
        if weg > 420.0 {
            continue;
        }
        for i in -24i32..=24 {
            let t = am + i as f32 * 20.0;
            if t < 5.0 || t > ganz - 5.0 {
                continue;
            }
            let (a, r) = an_stelle(&s.l, t);
            let r = if skalar(r, minus(z, a)) > 0.0 { r } else { mal(r, -1.0) };
            let l = abstand(a, z);
            if !(60.0..360.0).contains(&l) {
                continue;
            }
            // (a curve that leaves along the line and comes in along d)
            let (p1, p2) = (hin(a, r, 0.42 * l), hin(z, d, -0.42 * l));
            let v: Vec<P> = (0..=16).map(|i| { let t = i as f32 / 16.0; let q = 1.0 - t; plus(plus(mal(a, q * q * q), mal(p1, 3.0 * q * q * t)), plus(mal(p2, 3.0 * q * t * t), mal(z, t * t * t))) }).collect();
            let mut eng = 0.0f32;
            for w in v.windows(3) {
                let (x, y) = (minus(w[1], w[0]), minus(w[2], w[1]));
                eng = eng.max(kreuz(einheit(x), einheit(y)).abs() / (0.5 * (laenge(x) + laenge(y))).max(0.1));
                if skalar(x, y) < 0.0 {
                    eng = 1.0;
                }
            }
            let nass = v.iter().any(|q| (bau.a.wasser)(q.0, q.1) < 4.0);
            // (it keeps by the line: no siding goes through gardens for long)
            let fern = v.iter().filter(|q| an_linie(&s.l, **q).0 > 55.0 && abstand(**q, z) > 60.0).count();
            let wert = eng + 0.000012 * l + 0.0012 * fern as f32 + if nass { 1.0 } else { 0.0 };
            if wert >= best.0 {
                continue;
            }
            // (nor along a street or through a junction; across one if it must be)
            let (schlecht, quer) = bau.gleis_in_strassen(&v);
            let wert = wert + if schlecht > 0.1 { 1.0 } else { 0.0015 * quer as f32 };
            if wert < best.0 {
                best = (wert, Some(v));
            }
        }
    }
    best
}

/// a track that leaves one of `gleise` by a switch and comes to `z` running along `d`, or none: no tighter than a yard's switches are, through no house, no
/// street, no water
fn abzweig(bau: &Bau, gleise: &[Vec<P>], z: P, d: P) -> Option<Vec<P>> {
    let mut best: (f32, Option<Vec<P>>) = (1.0 / 80.0, None);
    for l in gleise {
        let ganz = bogenmass(l);
        let am = an_linie(l, z).1;
        for i in -36i32..=36 {
            let t = am + i as f32 * 7.0;
            if t < 2.0 || t > ganz - 2.0 {
                continue;
            }
            let (a, r) = an_stelle(l, t);
            let r = if skalar(r, minus(z, a)) > 0.0 { r } else { mal(r, -1.0) };
            let weit = abstand(a, z);
            if !(38.0..270.0).contains(&weit) {
                continue;
            }
            let (p1, p2) = (hin(a, r, 0.40 * weit), hin(z, d, -0.40 * weit));
            let v: Vec<P> = (0..=18).map(|i| { let t = i as f32 / 18.0; let q = 1.0 - t; plus(plus(mal(a, q * q * q), mal(p1, 3.0 * q * q * t)), plus(mal(p2, 3.0 * q * t * t), mal(z, t * t * t))) }).collect();
            let eng = v.windows(3).map(|w| { let (x, y) = (minus(w[1], w[0]), minus(w[2], w[1])); if skalar(x, y) < 0.0 { 1.0 } else { kreuz(einheit(x), einheit(y)).abs() / (0.5 * (laenge(x) + laenge(y))).max(0.1) } }).fold(0.0, f32::max);
            let wert = eng + 0.00001 * weit;
            // (nor over another of the yard's tracks)
            let frei = |v: &[P]| v.iter().all(|q| !bau.im_haus_ohne_gleise(*q, 2.6) && bau.zur_strasse(*q, 4.0) > 2.4 && (bau.a.wasser)(q.0, q.1) > 4.0)
                && v[1..].windows(2).all(|w| gleise.iter().all(|g| g.windows(2).all(|x| schnitt(w[0], w[1], x[0], x[1]).is_none())));
            if wert < best.0 && frei(&v) {
                best = (wert, Some(v));
            }
        }
    }
    best.1
}

/// what lies beside the line from one offset to another, s metres round the halt: a strip
fn streifen(l: &[P], s: f32, halb: f32, a: f32, b: f32) -> Vec<P> {
    let t = gleichmaessig(&stueck(l, s - halb, s + halb), 16.0);
    richtig(daneben(&t, a).into_iter().chain(daneben(&t, b).into_iter().rev()).collect())
}

pub fn bahnhof(bau: &mut Bau, plan: &Plan) {
    let Some(h) = plan.halt else { return };
    let l = &plan.schienen[h.schiene].l;
    let ganz = bogenmass(l);
    let gross = bau.c.gross;
    let c = bau.c;
    let n = mal(innen(h.d), h.seite);
    let (b_stadt, tief) = if gross { (21.0, 34.0) } else { (12.5, 24.0) };
    let b_hinten = h.hinten;
    // ---- tracks: [how far beside the line towards the town], how long
    let mut neben: Vec<(f32, f32)> = if gross { vec![(13.6, 1.0), (-4.7, 1.0), (-17.4, 1.0), (-22.1, 1.0)] } else { vec![(-4.7, 1.0)] };
    let mut o = if gross { -27.0 } else { -13.6 };
    while o > -b_hinten + 4.0 {
        neben.push((o, if o < -40.0 { 1.7 } else { 1.25 }));
        o -= 4.8;
    }
    let halb = 0.5 * h.lang;
    let erstes = bau.b.gleise.len();
    for (i, (ab, weit)) in neben.iter().enumerate() {
        let w = weit * (halb + 45.0);
        let (von, bis) = ((h.s - w - 120.0).max(4.0), (h.s + w + 120.0).min(ganz - 4.0));
        if bis - von < 160.0 {
            continue;
        }
        let t = gleichmaessig(&stueck(l, von, bis), 14.0);
        let lang = bogenmass(&t);
        let q = daneben(&t, 1.0);
        let ein = 0.42 * (lang - 2.0 * w.min(0.36 * lang)).max(60.0);
        let v: Vec<P> = t.iter().zip(&q).enumerate().map(|(k, (p, q))| { let s = lang * k as f32 / (t.len() - 1) as f32; let f = smooth(0.0, ein, s) * smooth(0.0, ein, lang - s); hin(*p, minus(*q, *p), ab * h.seite * f) }).collect();
        gleis(bau, v.clone());
        if *ab < -20.0 || (!gross && *ab < -10.0) {
            let voll = bau.z(0.1, 0.6);
            wagen(bau, &v, voll, Dingart::Gueterwagen);
        }
        if i == 1 && bau.ja(0.5) {
            wagen(bau, &v[v.len() / 3..], 0.3, Dingart::Kesselwagen);
        }
    }
    // ---- platforms with their roofs
    let steige: &[(f32, f32)] = if gross { &[(15.9, 20.4), (2.4, 11.2), (-7.0, -15.0)] } else { &[(2.3, 9.0), (-7.0, -11.2)] };
    for (a, b) in steige {
        bau.grund(streifen(l, h.s, halb + 20.0, a * h.seite, b * h.seite), Grund::Beton);
        let (m, br) = (0.5 * (a + b), (b - a).abs());
        let je = 26.0;
        for i in 0..((h.lang - 10.0) / je) as i32 {
            let s = h.s - 0.5 * h.lang + 5.0 + (i as f32 + 0.5) * je;
            let (p, d) = an_stelle(l, s);
            let k = Kleid { fassade: Fassade::Blech, farbe: 3, dach: Dachform::Pult, dachfarbe: 12, hoch: 0.4, steil: 0.1, merkmale: merkmal::FENSTERLOS };
            let mut x = Riss::neu(hin(p, innen(d), m * h.seite), n, k);
            // (where the line bends each is as long as the platform's inner edge leaves it)
            let ende = |s: f32, b: f32| { let (q, e) = an_stelle(l, s); skalar(minus(hin(q, innen(e), b * h.seite), x.o), x.u()) };
            let zu = [s - 0.5 * je, s + 0.5 * je].map(|s| [ende(s, m - 0.4 * br), ende(s, m + 0.4 * br)]);
            let (a, e) = if zu[0][0] < zu[1][0] { (zu[0], zu[1]) } else { (zu[1], zu[0]) };
            x.aufsatz((a[0].max(a[1]), e[0].min(e[1])), (-0.4 * br, 0.4 * br), 3.7, 0.4, Dachform::Sattel, 0.5);
            let wurf = bau.rng.next_u64() as u32;
            bau.b.haus(Hausart::Bahnsteigdach, wurf, &x.t);
            bau.belegen(Bau::kiste(&x.t[0], 0));
            if i % 2 == 0 {
                let q = hin(p, innen(d), (m + 0.2 * br) * h.seite);
                bau.ding(q, n, Dingart::Bank);
            }
        }
        for s in [-halb - 14.0, halb + 14.0] {
            let (p, d) = an_stelle(l, h.s + s);
            bau.ding(hin(p, innen(d), m * h.seite), d, Dingart::Laterne);
        }
    }
    // ---- the house: a middle with the hall and the clock, wings, a mail shed
    let mut k = gruenderzeit(&c, &mut bau.rng);
    let modern = matches!(c.typ, Ortstyp::Wiederaufbau | Ortstyp::Werkstadt) || bau.ja(0.15);
    if modern {
        k.dach = Dachform::Flach;
        k.fassade = Fassade::Beton;
    }
    // (the square's own street runs along its front)
    let vorn = b_stadt + tief - 5.2;
    let mut x = Riss::neu(hin(h.p, n, vorn), n, k);
    let (lh, t) = (h.lang * 0.92, tief - 9.2);
    let m = if gross { 21.0 } else { 9.5 };
    let q = x.mit((-m, m), (0.0, t), if gross { 3 } else { 2 }, !gross);
    q.merkmale |= merkmal::TUER | merkmal::UHR | merkmal::ZIERGIEBEL;
    q.hoch = if gross { 5.2 } else { 4.0 };
    if gross && !modern {
        q.dach = Dachform::Tonne;
        q.dachhoch = 7.0;
    }
    for s in [-1.0f32, 1.0] {
        let (a, e) = (s * (m - 0.2), s * 0.38 * lh);
        x.fluegel((a.min(e), a.max(e)), (2.0, t - 1.0), if gross { 2 } else { 1 });
        let (a, e) = (s * 0.38 * lh - s * 0.2, s * 0.5 * lh);
        x.fluegel((a.min(e), a.max(e)), (0.5, t), if gross { 3 } else { 2 }).merkmale |= merkmal::TUER;
    }
    if gross && !modern && bau.ja(0.5) {
        x.turm(-0.38 * lh, 5.0, 7.5, 34.0, Dachform::Zelt, 10.0, false).merkmale = merkmal::UHR;
    }
    let reihe = bau.neue_reihe();
    if !bau.haus(Hausart::Bahnhof, &x.t, reihe, 0.0, 0.0) {
        bau.haus(Hausart::Bahnhof, &x.t[..1], reihe, 0.0, 0.0);
    }
    let vor = richtig(eckig(hin(h.p, n, b_stadt + 0.5 * tief), h.d, h.lang, tief).to_vec());
    bau.grund(vor.clone(), Grund::Pflaster);
    super::vorplatz::ausstatten(bau, &vor, h.d, false);
    // ---- behind: the goods shed, the signal box, where engines rest
    let wo = |bau: &mut Bau, s: f32, ab: f32, r: &dyn Fn(P, P) -> Riss, art: Hausart| -> bool {
        let (p, d) = an_stelle(l, (h.s + s).clamp(5.0, ganz - 5.0));
        let x = r(hin(p, innen(d), ab * h.seite), mal(innen(d), h.seite));
        let reihe = bau.neue_reihe();
        bau.haus(art, &x.t, reihe, 0.0, 0.0)
    };
    let zi = Kleid { fassade: Fassade::Backstein, farbe: 5, dach: Dachform::Sattel, dachfarbe: 9, hoch: 5.0, steil: 0.5, merkmale: merkmal::TORE | merkmal::RAMPE };
    for s in [0.9f32, -0.9, 1.4, -1.4] {
        if wo(bau, s * halb, -b_hinten - 2.0, &|p, h| { let mut x = Riss::neu(p, h, zi); x.fluegel((-22.0, 22.0), (0.0, 11.0), 1); x }, Hausart::Gueterhalle) {
            break;
        }
    }
    // (a ramp level with the wagons' floors beside the last of the tracks: here tanks come off the train where the barracks has no siding)
    if let Some(&(ab, _)) = neben.last().filter(|t| t.0 < 0.0) {
        // (as near the station as there is room, a long one rather than a short one)
        'suche: for lang in [17.0f32, 12.0] {
            for i in 0..34 {
                let s = if i % 2 == 0 { 0.09 } else { -0.09 } * ((i + 1) / 2) as f32;
                let (p, d) = an_stelle(l, (h.s + s * halb).clamp(5.0, ganz - 5.0));
                let k = Kiste { m: hin(p, innen(d), (ab - 5.3) * h.seite), u: d, a: lang, b: 3.3, reihe: 0 };
                if bau.platz_rampe(&k, 0.0) {
                    bau.grund(eckig(k.m, d, 2.0 * lang, 6.6).to_vec(), Grund::Beton);
                    bau.belegen(k);
                    // (its slope at one end, the rest level: bodies and picture come from it)
                    let m = hin(k.m, d, 4.5);
                    bau.b.rampen.push(Rampe { x: m.0, z: m.1, hin: d, lang: 2.0 * lang - 9.0, breit: 6.6, hoch: crate::ladehof::RAMPENHOCH, auf: [9.0, 0.0] });
                    bau.laderampe = Some((hin(p, innen(d), ab * h.seite), d));
                    break 'suche;
                }
            }
        }
    }
    for s in [1.35f32, -1.35, 1.7] {
        if wo(bau, s * halb, b_stadt - 3.0, &|p, h| { let mut x = Riss::neu(p, h, Kleid { hoch: 3.4, merkmale: 0, ..zi }); x.fluegel((-4.0, 4.0), (0.0, 4.6), 2); x }, Hausart::Stellwerk) {
            break;
        }
    }
    if let Some(s0) = h.schuppen {
        // (the plan has left room for it behind the yard)
        for s in [0.0f32, 12.0, -12.0, 24.0, -24.0] {
            let (p, d) = an_stelle(l, (s0 + s).clamp(5.0, ganz - 5.0));
            let m = hin(p, innen(d), -(h.hinten + 20.0) * h.seite);
            // (stalls in a fan round the turntable)
            let nach = mal(innen(d), -h.seite);
            let zahl = 9;
            // (its table turns to a track that comes from the yard; without one there is no shed)
            let mut hof: Vec<Vec<P>> = bau.b.gleise[erstes..].to_vec();
            hof.push(l.clone());
            let ein = [1.0f32, -1.0].iter().flat_map(|z| [0.60f32, 0.45, 0.75, 0.95, 0.30].map(|w| (*z, plus(mal(d, z * crate::math::cos(w)), mal(nach, crate::math::sin(w)))))).find_map(|(z, r)| Some((z, r, abzweig(bau, &hof, hin(m, r, -12.0), r)?)));
            let Some((von, r_ein, zufahrt)) = ein else { continue };
            let mut x = Riss::neu(m, nach, zi);
            x.t.clear();
            for i in 0..zahl {
                let r = gedreht(nach, (i as f32 - 0.5 * (zahl - 1) as f32) * 0.21);
                let q = hin(m, r, 43.0);
                x.t.push(Trakt { x: q.0, z: q.1, hin: mal(r, -1.0), breit: 8.6, tief: 24.0, ab: 0.0, geschosse: 1, hoch: 6.5, dach: Dachform::Pult, dachhoch: 1.6, laengs: true, fassade: Fassade::Backstein, farbe: 5, dachfarbe: 12, merkmale: merkmal::TORE });
            }
            let reihe = bau.neue_reihe();
            if bau.haus(Hausart::Lokschuppen, &x.t, reihe, 0.0, 0.0) {
                bau.grund((0..20).map(|i| hin(m, richtung(i as f32 * TAU / 20.0), 12.0)).collect(), Grund::Beton);
                for i in (0..zahl).step_by(2) {
                    let r = gedreht(nach, (i as f32 - 0.5 * (zahl - 1) as f32) * 0.21);
                    bau.b.gleise.push(vec![hin(m, r, 12.0), hin(m, r, 31.0)]);
                }
                bau.b.gleise.push(vec![hin(m, r_ein, -12.0), hin(m, r_ein, 12.0)]);
                // (no wagon stands where the switch is)
                bau.b.dinge.retain(|q| !matches!(q.art, Dingart::Gueterwagen | Dingart::Kesselwagen | Dingart::Flachwagen) || an_linie(&zufahrt, (q.x, q.z)).0 > 8.0);
                for w in zufahrt.windows(2) {
                    bau.belegen(Kiste { m: mi(w[0], w[1], 0.5), u: einheit(minus(w[1], w[0])), a: 0.5 * abstand(w[0], w[1]), b: GLEIS_BREIT, reihe: 0 });
                }
                bau.b.gleise.push(zufahrt);
                let w = turm_haus(bau, &eckig(m, d, 160.0, 160.0), hin(m, d, 24.0 * von), d, Hausart::Wasserturm, 7.5, 19.0, Dachform::Kuppel, 3.5, true, Fassade::Backstein);
                let _ = w;
                break;
            }
        }
    }
    for s in [-halb - 60.0, halb + 60.0] {
        let (p, d) = an_stelle(l, (h.s + s).clamp(5.0, ganz - 5.0));
        bau.b.dinge.push(Ding { x: p.0 + innen(d).0 * 2.6, z: p.1 + innen(d).1 * 2.6, hin: d, art: Dingart::Signal, wurf: 0 });
    }
}

pub fn bahnhofsplatz(bau: &mut Bau, plan: &Plan, b: &Block) {
    let Some(f) = baufeld(b) else { return };
    let Some(h) = plan.halt else { return };
    let n = mal(innen(h.d), h.seite);
    let k = kasten(&f.p);
    bau.grund(f.p.clone(), Grund::Pflaster);
    let q = eckig(k.m, k.u, 0.5 * k.lang, 0.42 * k.kurz);
    bau.grund(q.to_vec(), Grund::Rasen);
    let a = bau.einer(&[Dingart::Brunnen, Dingart::Denkmal]);
    bau.ding(k.m, n, a);
    for e in q {
        bau.irgendein_baum(e, 1);
    }
    for i in 0..5 {
        let e = hin(hin(k.m, k.u, (i as f32 - 2.0) * 0.17 * k.lang), n, 0.34 * k.kurz);
        if i % 2 == 0 {
            bau.ding(e, n, Dingart::Haltestelle);
        }
        let e = hin(hin(k.m, k.u, (i as f32 - 2.0) * 5.4), n, -0.36 * k.kurz);
        if drin(&f.p, e) {
            bau.ding(e, k.u, Dingart::Auto);
        }
    }
}

// ---- soldiers

/// a barracks of old: blocks of quarters round a drill square (not the one that is taken)
pub fn kasernenblock(bau: &mut Bau, b: &Block) {
    let Some(p) = platz(b) else { return };
    let q = p.f.p.clone();
    bau.grund(q.clone(), Grund::Rasen);
    let c = bau.c;
    let mut k = gruenderzeit(&c, &mut bau.rng);
    k.dach = Dachform::Walm;
    k.steil = 0.8;
    k.fassade = Fassade::Klinker;
    let kf = kasten(&q);
    let (el, eb) = ((0.34 * kf.lang).min(64.0), (0.36 * kf.kurz).min(44.0));
    let ex = eckig(p.m, kf.u, el, eb);
    if ex.iter().all(|e| drin(&q, *e)) {
        bau.grund(ex.to_vec(), Grund::Exerzierplatz);
        bau.belegen(Kiste { m: p.m, u: kf.u, a: 0.5 * el, b: 0.5 * eb, reihe: 0 });
        for (x, y) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            bau.klein(hin(hin(p.m, kf.u, x * (0.5 * el + 1.0)), innen(kf.u), y * (0.5 * eb + 1.0)), kf.u, Dingart::Lichtmast, 1);
        }
        let art = bau.einer(&[Baumart::Linde, Baumart::Pappel, Baumart::Ahorn]);
        for s in [-1.0f32, 1.0] {
            for i in 0..(el / 9.0) as i32 {
                let q = hin(hin(p.m, kf.u, (i as f32 + 0.5) * 9.0 - 0.5 * el), innen(kf.u), s * (0.5 * eb + 3.6));
                bau.baum(q, 12.0, art);
            }
        }
    }
    bau.ding(hin(p.m, innen(kf.u), 0.5 * eb - 1.5), p.h, Dingart::Fahnenmast);
    riegel(bau, &q, kf.u, 40.0, 62.0, 15.0, &mut |bau, o, h, l| {
        let mut x = Riss::neu(o, h, k);
        x.fluegel((-0.5 * l, 0.5 * l), (0.0, 15.0), 3).merkmale |= merkmal::TUER | merkmal::GAUBEN;
        if !bau.stelle(&q, Hausart::Unterkunft, &x, 0, 4.0, 9.0) {
            // (beside the square a garage)
            let mut x = Riss::neu(o, h, Kleid { hoch: 5.0, dach: Dachform::Flach, merkmale: merkmal::TORE, ..k });
            x.fluegel((-0.25 * l, 0.25 * l), (0.0, 13.0), 1);
            bau.stelle(&q, Hausart::Fahrzeughalle, &x, 0, 4.0, 6.0);
        }
    });
    if inhalt(&q).abs() > 5.0e4 {
        super::anlagen::spielfeld(bau, &q, 100.0, 64.0, Grund::Sportplatz);
    }
    super::anlagen::gruenflaeche(bau, &q, kf.u, 4.0);
    zaun_mit_tor(bau, &q, p.o, 5.0, Zaunart::Mauer, 2.4);
    bau.baeume_in(&q, 22.0, 1);
}

/// the town's own small barracks: whoever takes its flag may begin there
pub fn kaserne(bau: &mut Bau, plan: &Plan, b: &Block, u: P) {
    let Some(f) = baufeld(b) else { return };
    let y = hof_von(&f.p, u);
    let (l, t) = (y.lang, y.tief);
    let gross = l > 240.0;
    let c = bau.c;
    bau.grund(f.p.clone(), Grund::Rasen);
    // (the halls on the railway's side, if there is one)
    let (li, re) = (zur_bahn(plan, y.ort(-0.5 * l, 0.6 * t)), zur_bahn(plan, y.ort(0.5 * l, 0.6 * t)));
    let s = if re < li { 1.0f32 } else if li < re { -1.0 } else if bau.ja(0.5) { 1.0 } else { -1.0 };
    // (u to the side where the halls are, d from the front: mirrored for half of them)
    let ort = |x: f32, d: f32| y.ort(s * x, d);
    let tor_x = -0.06 * l;
    // ---- the way in, the yard, the way round
    let hof = (0.10 * l, 0.40 * t);
    let (hb, ht) = (0.40 * l, 0.30 * t);
    let hof_q = eckig(ort(hof.0, hof.1), y.u, hb, ht);
    bau.grund(richtig(hof_q.to_vec()), Grund::Exerzierplatz);
    // (lamps at its corners, lindens along two sides; at its back bays with trailers and boxes)
    for (x, d) in [(-0.5f32, -0.5f32), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
        bau.klein(ort(hof.0 + x * (hb + 2.4), hof.1 + d * (ht + 2.4)), mal(y.h, if d > 0.0 { -1.0 } else { 1.0 }), Dingart::Lichtmast, 1);
    }
    for i in 0..(hb / 10.0) as i32 {
        bau.baum(ort(hof.0 - 0.5 * hb + 5.0 + 10.0 * i as f32, hof.1 - 0.5 * ht - 4.0), 11.0, Baumart::Linde);
    }
    {
        let n = (((hb - 6.0) / 3.7) as i32).min(14);
        let (x0, x1) = (hof.0 + 0.5 * hb - 1.0 - 3.7 * n as f32, hof.0 + 0.5 * hb - 1.0);
        let (d0, d1) = (hof.1 + 0.5 * ht - 10.2, hof.1 + 0.5 * ht - 0.8);
        bau.grund(vec![ort(x0, d0), ort(x1, d0), ort(x1, d1), ort(x0, d1)], Grund::Parkplatz);
        for i in 0..n {
            if bau.ja(0.62) {
                let a = bau.einer(&[Dingart::Anhaenger, Dingart::Container, Dingart::Anhaenger, Dingart::Lieferwagen]);
                bau.ding(ort(x0 + 3.7 * (i as f32 + 0.5), 0.5 * (d0 + d1)), y.h, a);
            }
        }
    }
    let halle_d = t - 21.0;
    bau.zufahrt(&[ort(tor_x, 0.0), ort(tor_x, 0.12 * t), ort(tor_x, 0.40 * t), ort(tor_x, halle_d - 8.0)], 3.6, Belag::Asphalt, Gassenart::Zufahrt);
    let vor_hallen = richtig(eckig(ort(0.16 * l, halle_d - 12.0), y.u, 0.58 * l, 20.0).to_vec());
    bau.grund(vor_hallen, Grund::Beton);
    // ---- where a helicopter comes down: on the side without halls, nothing near it
    let r = if gross { 27.0f32 } else { 20.0 };
    let lande = ort(-0.5 * l + r + 5.0, t - r - 6.0);
    bau.grund((0..20).map(|i| hin(lande, richtung(i as f32 * TAU / 20.0), r)).collect(), Grund::Rasen);
    bau.grund((0..20).map(|i| hin(lande, richtung(i as f32 * TAU / 20.0), 0.62 * r)).collect(), Grund::Beton);
    bau.belegen(Kiste { m: lande, u: y.u, a: r, b: r, reihe: 0 });
    // ---- the siding with its ramp along the side nearest to the railway
    let mut rampe = None;
    let bahn = zur_bahn(plan, ort(0.0, 0.5 * t));
    if bahn < 0.5 * l + 330.0 {
        // (along the back from either end, or along the side beside the halls from the front or the back: where the curve is widest)
        let mut bahnen: Vec<(P, P)> = Vec::new();
        for rand in [3.2f32, 8.0] {
            bahnen.extend([(ort(0.5 * l - 3.5, t - rand), ort(-0.02 * l, t - rand)), (ort(-0.5 * l + 3.5, t - rand), ort(0.3 * l, t - rand)), (ort(0.5 * l - rand, t - 2.0), ort(0.5 * l - rand, 0.40 * t)), (ort(0.5 * l - rand, 2.0), ort(0.5 * l - rand, 0.62 * t))]);
        }
        let mut best: (f32, Option<(P, P, Vec<P>)>) = (f32::MAX, None);
        for (a, e) in bahnen {
            let (w, v) = anschluss_wert(bau, plan, a, einheit(minus(e, a)));
            if let Some(v) = v && w < best.0 {
                best = (w, Some((a, e, v)));
            }
        }
        if let Some((a, e, mut v)) = best.1 {
            let d = einheit(minus(e, a));
            {
                v.push(mi(a, e, 0.5));
                v.push(e);
                gleis(bau, v);
                bau.b.dinge.push(Ding { x: hin(e, d, 0.8).0, z: hin(e, d, 0.8).1, hin: d, art: Dingart::Prellbock, wurf: 0 });
                // (the ramp: level with the wagons' floors, on the yard's side)
                let nach = if skalar(innen(d), minus(ort(0.0, 0.5 * t), e)) > 0.0 { innen(d) } else { aussen(d) };
                let m = hin(hin(e, d, -16.0), nach, 5.4);
                bau.grund(eckig(m, d, 34.0, 6.6).to_vec(), Grund::Beton);
                bau.belegen(Kiste { m, u: d, a: 17.0, b: 3.3, reihe: 0 });
                rampe = Some((e, d));
            }
        }
    }
    // ---- halls for vehicles at the back, places before them
    let kl = Kleid { fassade: Fassade::Klinker, farbe: 4, dach: Dachform::Pult, dachfarbe: 12, hoch: 5.4, steil: 0.2, merkmale: merkmal::TORE };
    let mut plaetze: Vec<(P, P)> = Vec::new();
    let je = 0.225 * l;
    let d_h = halle_d + if rampe.is_some_and(|r: (P, P)| skalar(r.1, y.u).abs() > 0.7) { -8.0 } else { 0.0 };
    for i in 0..2 {
        let m = 0.012 * l + i as f32 * (je + 4.0) + 0.5 * je;
        let mut x = Riss::neu(ort(m, d_h), y.h, kl);
        x.fluegel((-0.5 * je, 0.5 * je), (0.0, 13.0), 1);
        bau.stelle(&f.p, Hausart::Fahrzeughalle, &x, 0, 0.0, 1.0);
        let n = (je / 7.0) as i32;
        for k in 0..n {
            let q = ort(m + (k as f32 - 0.5 * (n - 1) as f32) * 7.0, d_h - 7.0);
            plaetze.push((q, y.h));
        }
    }
    for k in 0..4 {
        plaetze.push((ort(hof.0 - 0.5 * hb + 7.0 + 7.5 * k as f32, hof.1 - 0.5 * ht + 5.0), mal(y.h, -1.0)));
    }
    // ---- quarters, staff, guard, mess, stores
    let mut kq = if bau.ja(0.5) { gruenderzeit(&c, &mut bau.rng) } else { siedlung(&c, &mut bau.rng, 5) };
    kq.dach = Dachform::Walm;
    kq.steil = 0.7;
    kq.hoch = 3.3;
    let stelle = |bau: &mut Bau, art: Hausart, m: P, h: P, lh: f32, th: f32, g: u8, k: Kleid| -> bool {
        for f2 in [1.0f32, 0.8, 0.62] {
            let mut x = Riss::neu(m, h, k);
            x.fluegel((-0.5 * lh * f2, 0.5 * lh * f2), (0.0, th), g).merkmale |= merkmal::TUER;
            mittig(&mut x, m);
            if bau.stelle(&f.p, art, &x, 0, 0.5, 2.0) {
                return true;
            }
        }
        false
    };
    stelle(bau, Hausart::Unterkunft, ort(0.27 * l, 12.0), y.h, 0.34 * l, 13.0, 3, kq);
    stelle(bau, Hausart::Unterkunft, ort(-0.31 * l, 12.0), y.h, 0.26 * l, 13.0, 3, kq);
    let quer = mal(y.u, s);
    stelle(bau, Hausart::Unterkunft, ort(-0.5 * l + 14.0, 0.44 * t), quer, 0.26 * t, 12.5, 2, kq);
    stelle(bau, Hausart::Kommandohaus, ort(-0.21 * l, 0.40 * t), quer, 0.24 * t, 12.0, 2, kq);
    let kw = Kleid { fassade: Fassade::Klinker, farbe: 3, dach: Dachform::Zelt, dachfarbe: 9, hoch: 3.1, steil: 0.5, merkmale: merkmal::TUER };
    stelle(bau, Hausart::Wache, ort(tor_x + 9.0, 7.0), y.h, 8.0, 6.0, 1, kw);
    let kb = Kleid { fassade: Fassade::Beton, farbe: 6, dach: Dachform::Tonne, dachfarbe: 12, hoch: 2.4, steil: 0.4, merkmale: merkmal::TORE | merkmal::FENSTERLOS };
    if !stelle(bau, Hausart::Munitionsbunker, ort(0.43 * l, 0.40 * t), mal(quer, -1.0), 15.0, 9.0, 1, kb) {
        stelle(bau, Hausart::Munitionsbunker, ort(0.41 * l, 0.62 * t), mal(quer, -1.0), 12.0, 8.0, 1, kb);
    }
    turm_haus(bau, &f.p, ort(-0.08 * l, t - 12.0), y.h, Hausart::Tank, 5.0, 4.5, Dachform::Flach, 0.0, true, Fassade::Blech);
    // ---- the flag, the fence, the gate
    let fahne = ort(hof.0 + 0.5 * hb - 6.0, hof.1);
    bau.b.dinge.push(Ding { x: fahne.0, z: fahne.1, hin: y.h, art: Dingart::Fahnenmast, wurf: 0 });
    let tor = ort(tor_x, 0.0);
    zaun_mit_tor(bau, &f.p, tor, 4.6, Zaunart::Stacheldraht, 2.4);
    for q in [-1.0f32, 1.0] {
        bau.ding(ort(tor_x + q * 5.4, 1.4), y.h, Dingart::Sandsaecke);
        bau.ding(ort(tor_x + q * 7.8, -1.8), y.h, Dingart::Panzersperre);
    }
    bau.ding(ort(tor_x - 5.6, 3.2), y.h, Dingart::Wachhaus);
    bau.ding(ort(tor_x, 3.0), y.u, Dingart::Schranke);
    for (x, d) in [(0.18f32, 0.20f32), (-0.12, 0.62), (0.36, 0.66), (-0.36, 0.24)] {
        bau.ding(ort(x * l, d * t), y.h, Dingart::Laterne);
    }
    for i in 0..(l / 13.0) as i32 {
        let q = ort((i as f32 + 0.5) * 13.0 - 0.5 * l, 3.0);
        if abstand(q, tor) > 13.0 {
            let h = bau.z(9.0, 14.0);
            bau.baum(q, h, Baumart::Linde);
        }
    }
    plaetze.retain(|q| !bau.im_haus(q.0, 1.8) && drin(&f.p, q.0));
    weg_in(bau, &[ort(-0.4 * l, 0.27 * t), ort(tor_x, 0.27 * t)], 1.4, Belag::Platten);
    bau.b.kaserne = Some(Kaserne { mitte: ort(0.0, 0.5 * t), ecken: f.p.clone(), tor, hinein: mal(y.h, -1.0), fahne, plaetze, landeplatz: (lande, r), rampe });
}
