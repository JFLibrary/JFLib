//! What a business does with its yard: before its gates a zone to load in, then piece after piece of the open ground gets a use that fits the trade (lorries
//! in their bays, rows of goods, boxes for sand and gravel, steel in racks, containers, scrap, cars, a workshop, green), with lanes between them that a
//! lorry gets through.  No yard ends before all of it is one of these or a lane.

use super::bau::{Bau, Kiste};
use super::geo::*;
use super::hofraum::{werkhof, Raum, Recht};
use super::parken::{self, Wozu};
use super::technik::{self, halb, Gut};
use crate::typen::*;
use alloc::vec::Vec;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gewerk {
    /// workshops, small trade
    Handwerk,
    Spedition,
    /// a builder's, a town's own depot: sand, kerbs, machines, a pile of salt
    Bauhof,
    Schrott,
    /// where something is made
    Fabrik,
    /// iron and steel
    Huette,
    Chemie,
    Hafen,
    Zeche,
    Holz,
    /// sand and gravel from a pit
    Kies,
    /// fire brigade, police: their cars, places to practise
    Wache,
    /// shops, offices
    Handel,
    /// a farm out in the open
    Landwirt,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Teil {
    Autos, Laster, Container, Regale, Boxen, Haufen, Stahl, Beton, Halle, Gruen, Tanks, Schrott, Holz, Buero, Muell, Kuehlung, Sieb, Uebung, Loeschteich, Stroh,
}

const TEILE: [Teil; 20] = {
    use Teil::*;
    [Autos, Laster, Container, Regale, Boxen, Haufen, Stahl, Beton, Halle, Gruen, Tanks, Schrott, Holz, Buero, Muell, Kuehlung, Sieb, Uebung, Loeschteich, Stroh]
};

/// how much a trade likes a use
fn mag(g: Gewerk, t: Teil) -> f32 {
    use Gewerk as G;
    use Teil as T;
    match t {
        T::Autos => match g { G::Landwirt => 0.25, G::Handel => 2.0, G::Wache => 1.6, G::Schrott | G::Kies | G::Zeche => 0.35, G::Hafen => 0.4, _ => 0.9 },
        T::Laster => match g { G::Landwirt => 1.5, G::Spedition => 3.0, G::Fabrik | G::Bauhof | G::Hafen => 1.0, G::Handwerk | G::Chemie | G::Huette => 0.7, G::Handel => 0.4, G::Wache => 0.5, _ => 0.4 },
        T::Container => match g { G::Hafen => 3.2, G::Spedition => 1.6, G::Fabrik | G::Chemie => 0.6, G::Schrott | G::Handwerk | G::Huette => 0.4, _ => 0.1 },
        T::Regale => match g { G::Fabrik | G::Handwerk => 1.5, G::Spedition | G::Hafen => 0.9, G::Chemie | G::Handel => 0.7, G::Bauhof | G::Huette => 0.6, G::Schrott | G::Holz | G::Zeche => 0.3, _ => 0.0 },
        T::Boxen => match g { G::Landwirt => 0.8, G::Bauhof => 2.4, G::Kies => 1.2, G::Hafen => 0.5, G::Zeche | G::Huette => 0.5, G::Handwerk | G::Fabrik => 0.18, _ => 0.0 },
        T::Haufen => match g { G::Kies => 3.0, G::Zeche => 2.2, G::Hafen | G::Huette => 0.8, G::Bauhof => 0.6, _ => 0.0 },
        T::Stahl => match g { G::Huette => 3.0, G::Fabrik => 0.7, G::Handwerk => 0.6, G::Hafen | G::Zeche => 0.4, G::Bauhof => 0.3, _ => 0.0 },
        T::Beton => match g { G::Bauhof => 1.8, G::Handwerk => 0.4, G::Hafen | G::Zeche => 0.2, _ => 0.0 },
        T::Halle => match g { G::Landwirt => 0.5, G::Handwerk | G::Holz => 0.8, G::Bauhof | G::Schrott => 0.6, G::Fabrik | G::Huette | G::Chemie | G::Hafen => 0.5, G::Zeche => 0.4, G::Spedition => 0.2, _ => 0.0 },
        T::Gruen => match g { G::Landwirt => 1.6, G::Handel => 1.6, G::Wache => 1.5, G::Fabrik | G::Chemie | G::Handwerk => 0.9, G::Schrott | G::Kies => 0.25, G::Hafen => 0.3, _ => 0.6 },
        T::Tanks => match g { G::Landwirt => 0.3, G::Chemie => 2.6, G::Fabrik => 0.45, G::Hafen | G::Huette => 0.4, G::Spedition | G::Bauhof => 0.25, _ => 0.05 },
        T::Schrott => match g { G::Schrott => 4.0, G::Huette => 0.9, G::Hafen => 0.35, G::Handwerk => 0.12, _ => 0.0 },
        T::Holz => match g { G::Landwirt => 0.7, G::Holz => 4.0, G::Handwerk => 0.4, G::Bauhof | G::Hafen => 0.25, G::Zeche => 0.4, _ => 0.0 },
        T::Buero => match g { G::Bauhof | G::Spedition | G::Schrott | G::Kies => 0.5, G::Hafen | G::Zeche | G::Huette => 0.35, G::Fabrik | G::Chemie => 0.25, _ => 0.1 },
        T::Muell => match g { G::Handel | G::Fabrik | G::Handwerk => 0.4, G::Schrott => 0.8, _ => 0.25 },
        T::Kuehlung => match g { G::Fabrik | G::Chemie => 0.45, G::Handel => 0.2, _ => 0.0 },
        T::Sieb => match g { G::Kies => 1.2, G::Zeche => 0.3, _ => 0.0 },
        T::Uebung => if g == G::Wache { 1.4 } else { 0.0 },
        T::Stroh => if g == G::Landwirt { 2.4 } else { 0.0 },
        T::Loeschteich => match g { G::Fabrik | G::Chemie | G::Huette | G::Zeche => 0.35, _ => 0.0 },
    }
}

/// the least ground a use needs (longer side, shorter side)
fn mindest(t: Teil) -> [f32; 2] {
    match t {
        Teil::Autos => [10.0, 5.2],
        Teil::Laster => [11.5, 12.0],
        Teil::Container => [8.0, 5.0],
        Teil::Boxen => [13.0, 7.4],
        Teil::Haufen => [11.0, 9.5],
        Teil::Halle => [12.5, 10.0],
        Teil::Stahl => [7.5, 6.6],
        Teil::Tanks => [9.0, 5.0],
        Teil::Schrott => [11.5, 10.0],
        Teil::Buero => [7.5, 7.2],
        Teil::Sieb => [20.0, 19.5],
        Teil::Uebung => [9.0, 8.0],
        Teil::Loeschteich => [24.0, 16.0],
        _ => [5.6, 5.6],
    }
}

/// before every gate of a hall that looks into the yard: a place to load at, hatched at its edge; a lorry stands with its back to some of them
fn ladezonen(bau: &mut Bau, p: &[P], raum: &mut Raum, g: Gewerk) {
    let k = p.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |k, q| [k[0].min(q.0), k[1].min(q.1), k[2].max(q.0), k[3].max(q.1)]);
    let mut tore: Vec<Trakt> = Vec::new();
    for h in &bau.b.haeuser {
        if h.x > k[0] && h.x < k[2] && h.z > k[1] && h.z < k[3] {
            tore.extend(bau.b.teile(h).iter().filter(|t| t.ab < 0.1 && t.merkmale & (merkmal::TORE | merkmal::RAMPE) != 0 && t.breit > 7.0 && drin(p, (t.x, t.z))).copied());
        }
    }
    for t in tore {
        let u = innen(t.hin);
        for tief in [10.5f32, 8.0, 5.5] {
            let b = (0.94 * t.breit).min(64.0);
            let m = hin((t.x, t.z), t.hin, 0.5 * t.tief + 0.5 * tief + 0.1);
            let e = eckig(m, u, b, tief);
            if !e.iter().all(|q| drin(p, *q)) || !bau.platz(&Kiste { m: hin(m, t.hin, 0.6), u, a: 0.5 * b, b: 0.5 * tief - 0.7, reihe: 0 }, -0.5, 0.0) {
                continue;
            }
            bau.grund(e.to_vec(), Grund::Ladezone);
            raum.nimm(&Recht { m, u, a: 0.5 * b, b: 0.5 * tief }, 0.6);
            if tief > 7.0 && matches!(g, Gewerk::Spedition | Gewerk::Fabrik | Gewerk::Handwerk | Gewerk::Hafen | Gewerk::Handel | Gewerk::Chemie | Gewerk::Huette) {
                let n = (b / 7.4) as i32;
                for i in 0..n {
                    if bau.ja(0.24) {
                        let q = hin(hin((t.x, t.z), t.hin, 0.5 * t.tief + 5.0), u, (i as f32 + 0.5 - 0.5 * n as f32) * 7.4);
                        let art = if tief > 9.0 && bau.ja(0.7) { Dingart::Lastwagen } else { Dingart::Lieferwagen };
                        bau.klein(q, t.hin, art, 0);
                    }
                }
            }
            break;
        }
    }
}

/// every open piece of the yard gets a use
pub fn fuellen(bau: &mut Bau, p: &[P], u: P, g: Gewerk, raum: &mut Raum) {
    ladezonen(bau, p, raum, g);
    let offen = raum.offen();
    let gasse = if offen > 2600.0 { 5.4 } else if offen > 900.0 { 3.8 } else { 2.4 };
    let mut da = [0.0f32; TEILE.len()];
    let _ = u;
    // ---- first what is large, with lanes between; then what fits into what they left; the corners last
    for (runde, (min, luft, mal)) in [([7.0f32, 9.0f32], gasse, 220usize), ([5.0, 5.6], 0.55 * gasse, 90)].into_iter().enumerate() {
        for _ in 0..mal + (offen / 90.0) as usize {
            let bis = if runde == 0 { [bau.z(10.0, 19.0), bau.z(17.0, 40.0)] } else { [bau.z(6.0, 9.5), bau.z(9.0, 16.0)] };
            let Some(r) = raum.groesstes(min, bis) else { break };
            let (l, b) = (2.0 * r.a, 2.0 * r.b);
            let w: [f32; TEILE.len()] = core::array::from_fn(|i| {
                let m = mindest(TEILE[i]);
                if l < m[0] || b < m[1] { 0.0 } else { mag(g, TEILE[i]) / (1.0 + 1.3 * da[i]) }
            });
            let mut los = bau.z(0.0, 1.0) * w.iter().sum::<f32>();
            let was = w.iter().position(|x| { los -= x; *x > 0.0 && los <= 0.0 }).unwrap_or(9);
            da[was] += (l * b / 380.0).max(0.6);
            raum.nimm(&r, luft);
            teil(bau, p, &r, TEILE[was], g);
        }
    }
    for i in 0..40 + (offen / 400.0) as u32 {
        let Some(r) = raum.groesstes([2.8, 2.8], [5.0, 7.5]) else { break };
        raum.nimm(&r, 1.6);
        ecke(bau, &r, i, g);
    }
    // ---- light over the larger ones
    if offen > 1500.0 {
        let k = kasten(p);
        let (n, m) = ((k.lang / 52.0) as i32 + 1, (k.kurz / 52.0) as i32 + 1);
        for i in 0..n * m {
            let q = hin(hin(k.m, k.u, ((i % n) as f32 + 0.5) / n as f32 * k.lang - 0.5 * k.lang), innen(k.u), ((i / n) as f32 + 0.5) / m as f32 * k.kurz - 0.5 * k.kurz);
            let art = if offen > 8000.0 { 0 } else { 1 };
            bau.geraet_nahe(p, q, k.u, Dingart::Lichtmast, art, 0.3, 0.3, 24.0);
        }
    }
}

/// things of one kind in rows on a piece of ground: `je` from one to the next, an aisle after every `n`th row
#[allow(clippy::too_many_arguments)]
fn reihen(bau: &mut Bau, r: &Recht, h: P, arten: &[(Dingart, u16)], voll: f32, nach: i32, gang: f32) {
    // (does its front look along the piece or across it)
    let laengs = skalar(h, r.u).abs() > 0.7;
    // (what one takes along its row, across it)
    let mass = |a: &(Dingart, u16)| halb(a.0, a.1).map_or((2.6, 2.6), |(x, z)| if laengs { (2.0 * z + 0.35, 2.0 * x + 0.3) } else { (2.0 * x + 0.3, 2.0 * z + 0.35) });
    let jy = arten.iter().map(|a| mass(a).1).fold(0.0f32, f32::max);
    let mut y = -r.b + 0.5 * jy + 0.2;
    let mut nr = 0;
    while y + 0.5 * jy < r.b {
        let mut x = -r.a + 0.2;
        loop {
            let a = arten[bau.wurf(arten.len() as u32) as usize];
            let (jx, _) = mass(&a);
            if x + jx > r.a {
                break;
            }
            if bau.ja(voll) {
                let q = r.ort(x + 0.5 * jx, y);
                let h = if bau.ja(0.5) { h } else { mal(h, -1.0) };
                bau.dazu(q, h, a.0, a.1);
            }
            x += jx;
        }
        nr += 1;
        y += jy + if nr % nach == 0 { gang } else { 0.0 };
    }
}

fn teil(bau: &mut Bau, p: &[P], r: &Recht, was: Teil, g: Gewerk) {
    use Dingart as D;
    let v = innen(r.u);
    let (l, b) = (2.0 * r.a, 2.0 * r.b);
    let weg = |bau: &Bau, s: f32| bau.zur_strasse(r.ort(0.0, s * (r.b + 2.0)), 30.0) + if bau.im_haus(r.ort(0.0, s * (r.b + 2.5)), 1.5) { 30.0 } else { 0.0 };
    // (its open side: where the way in is nearer)
    let s = if weg(bau, 1.0) <= weg(bau, -1.0) { 1.0f32 } else { -1.0 };
    let vorn = mal(v, s);
    match was {
        Teil::Autos => {
            parken::anlegen(bau, p, r.m, r.u, r.a, r.b, r.ort(0.0, s * 30.0), if g == Gewerk::Wache { 0.7 } else { 0.55 }, Wozu::Hof);
        }
        Teil::Laster => {
            // (bays 3.7 broad; a Parkplatz that deep is a lorries')
            let tief = b.min(13.0);
            let ort = |x: f32, y: f32| r.ort(x, s * y);
            let n = ((l - 0.4) / 3.7) as i32;
            let (x0, y0) = (-0.5 * n as f32 * 3.7, -r.b);
            bau.grund(r.ecken(), Grund::Beton);
            if g != Gewerk::Landwirt {
                bau.grund(alloc::vec![ort(x0, y0 + tief), ort(-x0, y0 + tief), ort(-x0, y0), ort(x0, y0)], Grund::Parkplatz);
            }
            for i in 0..n {
                if bau.ja(0.55) {
                    let q = ort(x0 + (i as f32 + 0.5) * 3.7, y0 + 5.2);
                    let art = match g { Gewerk::Wache => bau.einer(&[D::Lieferwagen, D::Lastwagen]), Gewerk::Bauhof => bau.einer(&[D::Lastwagen, D::Lastwagen, D::Lieferwagen, D::Anhaenger, D::Traktor]), Gewerk::Landwirt => bau.einer(&[D::Traktor, D::Anhaenger, D::Anhaenger, D::Traktor, D::Lieferwagen]), _ => bau.einer(&[D::Lastwagen, D::Lastwagen, D::Lastwagen, D::Lieferwagen, D::Anhaenger]) };
                    bau.ding(q, vorn, art);
                }
            }
        }
        Teil::Container => {
            bau.grund(r.ecken(), Grund::Beton);
            let lang = b > 13.5 && bau.ja(0.4);
            let a: &[(D, u16)] = if lang { &[(D::Containerstapel, 3), (D::Containerstapel, 4), (D::Containerstapel, 5), (D::Containerstapel, 6)] } else { &[(D::Containerstapel, 0), (D::Containerstapel, 1), (D::Containerstapel, 7), (D::Containerstapel, 8)] };
            // (their doors to the lane)
            reihen(bau, r, if lang || b < 7.0 { if b < 7.0 { r.u } else { vorn } } else { vorn }, a, 0.82, 2, 3.4);
        }
        Teil::Regale => {
            let boden = bau.einer(&[Grund::Verbund, Grund::Beton, Grund::Verbund]);
            bau.grund(r.ecken(), boden);
            let satz: &[(D, u16)] = match (g, bau.wurf(4)) {
                (Gewerk::Bauhof, _) => &[(D::Ballen, 1), (D::Ballen, 2), (D::Betonteile, 1)],
                (_, 0) => &[(D::Gitterboxen, 0), (D::Gitterboxen, 1), (D::Gitterboxen, 2)],
                (_, 1) => &[(D::Ballen, 1), (D::Ballen, 2)],
                (_, 2) => &[(D::Gitterboxen, 2), (D::Ballen, 2), (D::Gitterboxen, 0)],
                _ => &[(D::Ballen, 2), (D::Gitterboxen, 1), (D::Betonteile, 1)],
            };
            reihen(bau, r, v, satz, 0.80, 2, 2.6);
            if bau.ja(0.5) {
                bau.ding(r.ort(0.0, s * (r.b + 1.6)), r.u, D::Gabelstapler);
            }
        }
        Teil::Boxen => {
            bau.grund(r.ecken(), Grund::Beton);
            let n = (l / technik::SCHUETTBOX[0]) as i32;
            for i in 0..n {
                let gut = match g { Gewerk::Kies => bau.einer(&[Gut::Sand, Gut::Kies, Gut::Schotter]), Gewerk::Zeche | Gewerk::Huette => bau.einer(&[Gut::Kohle, Gut::Schotter, Gut::Kies]), Gewerk::Landwirt => bau.einer(&[Gut::Erde, Gut::Rinde, Gut::Erde]), Gewerk::Bauhof => [Gut::Sand, Gut::Kies, Gut::Schotter, Gut::Salz, Gut::Erde, Gut::Rinde][(i as usize + bau.wurf(2) as usize) % 6], _ => bau.einer(&[Gut::Sand, Gut::Kies, Gut::Schotter, Gut::Erde]) };
                let q = r.ort((i as f32 + 0.5 - 0.5 * n as f32) * technik::SCHUETTBOX[0], -s * (r.b - 0.5 * technik::SCHUETTBOX[1]));
                bau.eben_hin(q, vorn, D::Schuettbox, gut as u16);
            }
            if b > 12.5 && bau.ja(0.7) {
                let q = r.ort(bau.z(-0.5, 0.5) * r.a, s * (r.b - 3.0));
                bau.ding(q, r.u, D::Bagger);
            }
        }
        Teil::Haufen => {
            bau.grund(r.ecken(), if g == Gewerk::Zeche { Grund::Lagerplatz } else { Grund::Kies });
            let gut = match g { Gewerk::Zeche | Gewerk::Huette => bau.einer(&[Gut::Kohle, Gut::Kohle, Gut::Schotter]), Gewerk::Kies => bau.einer(&[Gut::Sand, Gut::Kies, Gut::Schotter]), Gewerk::Hafen => bau.einer(&[Gut::Kohle, Gut::Sand, Gut::Kies, Gut::Salz]), _ => bau.einer(&[Gut::Erde, Gut::Schotter, Gut::Sand]) };
            let gross = b > 16.4 && l > 19.0;
            let (x, _) = halb(D::Haufen, if gross { 7 } else { 0 }).unwrap_or((5.0, 5.0));
            let n = (l / (2.0 * x + 0.4)) as i32;
            for i in 0..n.max(1) {
                let q = r.ort((i as f32 + 0.5 - 0.5 * n.max(1) as f32) * (2.0 * x + 0.4), 0.0);
                bau.eben_hin(q, vorn, D::Haufen, gut as u16 + if gross { 7 } else { 0 });
            }
        }
        Teil::Stahl => {
            let boden = bau.einer(&[Grund::Verbund, Grund::Beton]);
            bau.grund(r.ecken(), boden);
            if g == Gewerk::Huette || bau.ja(0.7) { reihen(bau, r, v, &[(D::Stahllager, 0), (D::Stahllager, 0), (D::Stahllager, 1)], 0.85, 1, 2.6) } else { reihen(bau, r, r.u, &[(D::Rohre, 0), (D::Kabeltrommel, 0)], 0.85, 2, 2.4) }
        }
        Teil::Beton => {
            bau.grund(r.ecken(), Grund::Kies);
            reihen(bau, r, v, &[(D::Betonteile, 0), (D::Betonteile, 1), (D::Betonteile, 1)], 0.85, 2, 2.6);
        }
        Teil::Halle => werkhof(bau, p, r),
        Teil::Gruen => gruen(bau, r),
        Teil::Tanks => {
            bau.grund(r.ecken(), Grund::Beton);
            if b > 9.0 && bau.ja(0.7) { reihen(bau, r, v, &[(D::Kleintank, 0)], 0.9, 4, 0.0) } else { reihen(bau, r, v, &[(D::Kleintank, 1)], 0.9, 4, 0.0) }
        }
        Teil::Schrott => {
            bau.grund(r.ecken(), Grund::Lagerplatz);
            match bau.wurf(4) {
                0 | 1 => {
                    let n = (l / 11.4) as i32;
                    for i in 0..n {
                        let a = if g == Gewerk::Schrott { bau.wurf(3) as u16 } else { 0 };
                        bau.eben_hin(r.ort((i as f32 + 0.5 - 0.5 * n as f32) * 11.4, 0.0), vorn, D::Schrotthaufen, a);
                    }
                }
                _ => reihen(bau, r, r.u, &[(D::Wrackstapel, 0), (D::Wrackstapel, 0), (D::Wrackstapel, 1), (D::Reifenstapel, 1)], 0.9, 2, 3.0),
            }
        }
        Teil::Holz => {
            let boden = bau.einer(&[Grund::Kies, Grund::Lagerplatz]);
            bau.grund(r.ecken(), boden);
            if bau.ja(0.6) { reihen(bau, r, v, &[(D::Ballen, 0)], 0.88, 3, 2.8) } else {
                let n = (l / 5.4) as i32;
                for i in 0..n {
                    for k in 0..(b / 3.4) as i32 {
                        if bau.ja(0.85) {
                            bau.ding(r.ort((i as f32 + 0.5 - 0.5 * n as f32) * 5.4, -r.b + 1.8 + 3.4 * k as f32), v, D::Holzstapel);
                        }
                    }
                }
            }
        }
        Teil::Buero => {
            bau.grund(r.ecken(), Grund::Kies);
            let n = ((l / 3.3) as i32).clamp(1, 4);
            let zwei = bau.ja(0.4);
            for i in 0..n {
                let q = r.ort((i as f32 + 0.5 - 0.5 * n as f32) * if zwei { 4.9 } else { 3.1 }, -s * (r.b - 3.3));
                if !zwei || (i as f32) < l / 4.9 {
                    let art = if zwei { 1 } else if i == 0 { 0 } else { 2 * (bau.wurf(2) as u16) };
                    bau.eben_hin(q, vorn, D::Buerocontainer, art);
                }
            }
        }
        Teil::Muell => {
            bau.grund(r.ecken(), Grund::Verbund);
            for i in 0..(l / 2.6) as i32 {
                let art = bau.einer(&[D::Muellcontainer, D::Muellcontainer, D::Fass]);
                bau.ding(r.ort((i as f32 + 0.8) * 2.6 - r.a, -s * (r.b - 1.1)), vorn, art);
            }
            if b > 6.0 {
                bau.ding(r.ort(0.4 * r.a, 0.3 * s * r.b), r.u, D::Schuttmulde);
                bau.ding(r.ort(-0.4 * r.a, 0.3 * s * r.b), r.u, D::Schuttmulde);
            }
            bau.zaun(alloc::vec![r.ort(-r.a, s * r.b), r.ort(-r.a, -s * r.b), r.ort(r.a, -s * r.b), r.ort(r.a, s * r.b)], Zaunart::Mauer, 1.8);
        }
        Teil::Kuehlung => {
            bau.grund(r.ecken(), Grund::Kies);
            reihen(bau, r, v, &[(D::Kuehlaggregat, 0)], 0.95, 1, 1.0);
        }
        Teil::Sieb => {
            bau.grund(r.ecken(), Grund::Kies);
            bau.eben_hin(r.m, vorn, D::Siebanlage, 0);
            for (x, y, gut) in [(-1.0f32, 0.05f32, Gut::Sand), (1.0, 0.05, Gut::Kies)] {
                bau.klein(r.ort(x * 11.8, y), vorn, D::Haufen, gut as u16);
            }
        }
        Teil::Uebung => {
            bau.grund(r.ecken(), Grund::Beton);
            bau.eben_hin(r.ort(-0.5 * r.a, 0.0), vorn, D::Uebungsturm, 0);
            if l > 17.0 {
                bau.ding(r.ort(0.5 * r.a, 0.0), v, D::Schuttmulde);
                bau.klein(r.ort(0.75 * r.a, 0.4 * r.b), v, D::Tafel, technik::T_SPERRE);
            }
        }
        Teil::Stroh => {
            bau.grund(r.ecken(), Grund::Lagerplatz);
            let (n, m) = ((l / 3.4) as i32, (b / 3.6) as i32);
            for i in 0..n {
                for k in 0..m {
                    if bau.ja(0.8) && (m < 3 || k % 3 != 2) {
                        bau.ding(r.ort((i as f32 + 0.5 - 0.5 * n as f32) * 3.4, (k as f32 + 0.5 - 0.5 * m as f32) * 3.6), v, D::Strohballen);
                    }
                }
            }
        }
        Teil::Loeschteich => {
            bau.grund(r.ecken(), Grund::Wiese);
            let h = r.u;
            if bau.passt(p, r.m, h, D::Loeschteich, 0, 0.0, 0.0) {
                bau.eben_hin(r.m, h, D::Loeschteich, 0);
            } else {
                gruen(bau, r);
            }
        }
    }
}

/// grass, shrubs along its middle, trees
fn gruen(bau: &mut Bau, r: &Recht) {
    let g = bau.einer(&[Grund::Rasen, Grund::Wiese, Grund::Brache, Grund::Garten]);
    bau.grund(r.ecken(), g);
    let n = (4.0 * r.a * r.b / 60.0) as i32 + 1;
    for _ in 0..n.min(26) {
        let q = r.ort(bau.z(-0.88, 0.88) * r.a, bau.z(-0.8, 0.8) * r.b);
        if bau.ja(0.45) {
            let h = bau.z(1.6, 3.4);
            bau.baum(q, h, Baumart::Strauch);
        } else {
            bau.irgendein_baum(q, 1);
        }
    }
}

/// what stands in the corners that are left
fn ecke(bau: &mut Bau, r: &Recht, i: u32, g: Gewerk) {
    use Dingart as D;
    let v = innen(r.u);
    let satz: &[D] = match g {
        Gewerk::Handel | Gewerk::Wache => &[D::Muellcontainer, D::Fahrraeder, D::Bank],
        Gewerk::Schrott => &[D::Fass, D::Muellcontainer, D::Fass],
        _ => &[D::Muellcontainer, D::Fass, D::Palettenstapel, D::Kabeltrommel, D::Fass, D::Gabelstapler],
    };
    match (i + bau.wurf(3)) % 4 {
        0 | 1 if r.a * r.b > 3.0 => {
            bau.grund(r.ecken(), Grund::Brache);
            let h = bau.z(1.4, 3.0);
            bau.baum(r.m, h, Baumart::Strauch);
            if r.a > 2.6 {
                bau.irgendein_baum(r.ort(0.6 * r.a, 0.0), 1);
            }
        }
        2 => {
            let a = bau.einer(&[(D::Reifenstapel, 0u16), (D::Gitterboxen, 0), (D::Gitterboxen, 1), (D::Ballen, 2)]);
            let a = if matches!(g, Gewerk::Handel | Gewerk::Wache) { (D::Muellcontainer, 0) } else { a };
            bau.dazu(r.m, v, a.0, a.1);
        }
        _ => {
            for k in [-1.0f32, 1.0] {
                let a = bau.einer(satz);
                bau.ding(r.ort(0.5 * k * r.a, 0.0), v, a);
            }
        }
    }
}

/// the whole of a yard whose houses stand: what is open is found, then filled
pub fn hof(bau: &mut Bau, p: &[P], u: P, g: Gewerk) {
    let mut raum = Raum::neu(bau, p, u, 1.4, 2.4, 1.2);
    // (what lies there already stays: car parks, squares for a use of their own)
    for f in &bau.b.flaechen {
        if matches!(f.art, Grund::Parkplatz | Grund::Exerzierplatz | Grund::Garten | Grund::Rasen | Grund::Gleisschotter) && f.ecken.len() < 24 && drin(p, schwerpunkt(&f.ecken)) && inhalt(&f.ecken).abs() < 0.6 * inhalt(p).abs() {
            raum.nimm_vieleck(&f.ecken);
        }
    }
    fuellen(bau, p, u, g, &mut raum);
}
