// landstrich/siedlung/baustelle -- where something is being built: a house on its plot in one of its stages, a frame of concrete in a gap of the town;
// round it what builders need: a hoarding with a gate, a sign, their wagon, bricks on pallets, sand, iron, planks, a skip.

use alloc::vec::Vec;

use super::geo::{hin, mal, plus};
use crate::rohbau::Stand;
use crate::typen::{Dachform, Dingart, Fassade, Grund, Hausart, Trakt, Zaunart, P};

use super::bau::Bau;
use super::haus::{Kleid, Riss};
use super::parzellen::Parzelle;

/// half a thing's ground: across, along the way it looks
fn halb(a: Dingart) -> (f32, f32) {
    match a {
        Dingart::Bauwagen => (1.3, 2.9),
        Dingart::Toilettenhaus => (0.65, 0.65),
        Dingart::Steinpalette => (0.95, 0.8),
        Dingart::Baustahl => (1.2, 2.6),
        Dingart::Schalholz => (0.75, 2.1),
        Dingart::Sandhaufen => (1.9, 1.7),
        Dingart::Erdhaufen => (3.8, 2.5),
        Dingart::Bauschild => (1.25, 0.6),
        Dingart::Schuttmulde => (1.0, 1.9),
        Dingart::Bagger => (1.4, 2.6),
        Dingart::Baukran => (2.4, 2.4),
        _ => (0.8, 0.8),
    }
}

/// things at places of the plot (across, from the front), each only where nothing else stands or lies
fn dinge(bau: &mut Bau, p: &Parzelle, haus: Option<&Trakt>, was: &[(f32, f32, Dingart, bool)]) {
    let mut da: Vec<(P, f32)> = Vec::new();
    for &(u, d, art, laengs) in was {
        let (a, b) = halb(art);
        let r = if a > b { a } else { b };
        let q = p.ort(u, d);
        // (well inside the plot, clear of the house and its scaffold, of each other)
        let (halb, tief) = (0.5 * p.breit - 0.6, p.tief - 0.6);
        let (qa, qb) = if laengs { (b, a) } else { (a, b) };
        if u.abs() + qa > halb || d - qb < 0.8 || d + qb > tief {
            continue;
        }
        if haus.is_some_and(|t| { let (x, z) = t.innen(q.0, q.1); x.abs() < 0.5 * t.breit + 1.35 + qa && z.abs() < 0.5 * t.tief + 1.35 + qb }) {
            continue;
        }
        if da.iter().any(|v| { let (x, z) = (v.0.0 - q.0, v.0.1 - q.1); x * x + z * z < (v.1 + r) * (v.1 + r) * 0.8 }) {
            continue;
        }
        da.push((q, r));
        let h = if laengs { p.u() } else { p.hin };
        bau.ding(q, h, art);
    }
}

/// a hoarding round the plot; open before the house, where lorries come in
fn bauzaun(bau: &mut Bau, p: &Parzelle, rechts: bool) {
    let s = if rechts { 1.0f32 } else { -1.0 };
    let (tor0, tor1) = (0.10 * p.breit, 0.5 * p.breit - 0.6);
    let vorn = |u: f32| plus(hin(p.vorn(), p.u(), u), mal(p.hin, -0.4));
    let halb = 0.5 * p.breit - 0.35;
    // (from the gate round the far side, the back, up to the gate again)
    let mut l = alloc::vec![vorn(s * tor0), vorn(-s * halb), p.ort(-s * halb, p.tief - 0.4), p.ort(s * halb, p.tief - 0.4), vorn(s * halb)];
    if tor1 < halb {
        l.push(vorn(s * tor1));
    }
    bau.zaun(l, Zaunart::Bauzaun, 2.0);
}

/// a plot where a house is being built
pub fn baustelle(bau: &mut Bau, p: &Parzelle) {
    // (of a wide plot only what the building needs: the rest is still the meadow it was)
    let (b, t) = (0.5 * p.breit.min(23.0), p.tief.min(33.0));
    let p = &if p.breit > 26.0 || p.tief > 38.0 {
        bau.grund(p.e.to_vec(), Grund::Wiese);
        Parzelle { e: [p.ort(-b, 0.0), p.ort(b, 0.0), p.ort(b, t), p.ort(-b, t)], breit: 2.0 * b, tief: t, ..*p }
    } else {
        *p
    };
    bau.grund(p.e.to_vec(), Grund::Lagerplatz);
    let stand = [Stand::Sohle, Stand::Waende, Stand::Decke, Stand::Decke, Stand::Dachstuhl, Stand::Dachstuhl][bau.wurf(6) as usize];
    let breit = (p.breit - 7.4).clamp(6.6, 11.0);
    let tief = bau.z(8.4, 9.8);
    let geschosse = match stand { Stand::Decke => 2, Stand::Dachstuhl => 1 + bau.wurf(2) as u8, _ => 1 };
    let k = Kleid { fassade: Fassade::Backstein, farbe: stand.in_farbe(12), dach: if stand == Stand::Dachstuhl { Dachform::Sattel } else { Dachform::Ohne }, dachfarbe: bau.wurf(8) as u8, hoch: 2.75, steil: 0.9, merkmale: 0 };
    let mut x = Riss::neu(p.haus_ort(0.0, 5.4, tief), p.hin, k);
    x.fluegel((-0.5 * breit, 0.5 * breit), (0.0, tief), geschosse);
    let da = bau.stelle(&p.e, Hausart::Wohnhaus, &x, 0, 1.0, 1.0);
    let rechts = bau.ja(0.5);
    let s = if rechts { 1.0f32 } else { -1.0 };
    let (h, t) = (0.5 * p.breit, p.tief);
    use Dingart as D;
    let haus = da.then_some(&x.t[0]);
    let hinten = 5.4 + tief;
    dinge(bau, p, haus, &[
        (-s * (h - 1.6), 1.7, D::Bauschild, false),
        (-s * (h - 1.5), 3.9, D::Toilettenhaus, false),
        (-s * 0.18 * p.breit, 2.6, D::Steinpalette, false),
        (0.02 * p.breit, 2.6, D::Steinpalette, false),
        (s * (h - 1.9), hinten + 1.0, D::Schuttmulde, false),
        (-s * (h - 2.4), hinten + 3.4, D::Bauwagen, true),
        (s * 0.10 * p.breit, hinten + 3.6, D::Sandhaufen, false),
        (s * (h - 2.6), hinten + 5.6, D::Schalholz, true),
        (-s * 0.1 * p.breit, hinten + 7.4, D::Baustahl, true),
        (s * 0.24 * p.breit, hinten + 9.0, D::Steinpalette, false),
        (-s * 0.30 * p.breit, hinten + 10.0, D::Erdhaufen, false),
        (s * (h - 1.6), 9.0, D::Steinpalette, true),
        (-s * (h - 1.3), 10.0, D::Schalholz, false),
    ]);
    if t > hinten + 9.0 && bau.ja(0.35) {
        dinge(bau, p, haus, &[(s * 0.30 * p.breit, hinten + 14.0, D::Bagger, true)]);
    }
    if t > hinten + 7.0 && p.breit > 15.0 && geschosse > 1 && bau.ja(0.3) {
        dinge(bau, p, haus, &[(0.36 * p.breit * s, hinten + 11.5, D::Baukran, false)]);
    }
    bauzaun(bau, p, rechts);
}

/// a gap in a row of a town's houses where the next one rises: a frame of concrete, its walls, or only its slab; behind it the crane
pub fn luecke(bau: &mut Bau, p: &Parzelle, geschosse: u8) {
    bau.grund(p.e.to_vec(), Grund::Lagerplatz);
    let t = p.tief;
    let stand = if p.breit > 9.0 { [Stand::Skelett, Stand::Skelett, Stand::Decke, Stand::Sohle][bau.wurf(4) as usize] } else { Stand::Waende };
    let tief = (0.55 * t).clamp(6.0, 12.5);
    let g = match stand { Stand::Skelett => geschosse.clamp(2, 6), Stand::Decke => geschosse.clamp(2, 4), _ => 1 };
    let k = Kleid { fassade: Fassade::Backstein, farbe: stand.in_farbe(12), dach: Dachform::Ohne, dachfarbe: 12, hoch: 3.0, steil: 0.0, merkmale: 0 };
    let mut haus = None;
    if p.breit > 6.0 && t > 11.0 {
        let halb = 0.5 * p.breit - 0.35;
        let mut x = Riss::neu(p.haus_ort(0.0, 1.6, tief), p.hin, k);
        x.fluegel((-halb, halb), (0.0, tief), g);
        if bau.stelle(&p.e, Hausart::Stadthaus, &x, 0, 0.0, 0.6) {
            haus = Some(x.t[0]);
        }
    }
    let hinten = if haus.is_some() { 1.6 + tief } else { 3.0 };
    use Dingart as D;
    let h = 0.5 * p.breit;
    dinge(bau, p, haus.as_ref(), &[
        (0.0, hinten + 4.6, D::Baukran, false),
        (-(h - 1.6), hinten + 3.0, D::Steinpalette, false),
        (h - 1.6, hinten + 3.0, D::Toilettenhaus, false),
        (h - 1.9, hinten + 7.0, D::Schuttmulde, false),
        (-(h - 2.5), hinten + 7.4, D::Baustahl, true),
        (0.0, hinten + 9.6, D::Bauwagen, true),
        (h - 2.6, hinten + 10.4, D::Schalholz, true),
    ]);
    bau.zaun(alloc::vec![plus(p.e[0], mal(p.hin, -0.25)), plus(p.e[1], mal(p.hin, -0.25))], Zaunart::Bauzaun, 2.0);
}
