//! Car parks: rows of bays with aisles between them, trees in what is left out between the bays, planted strips where two rows stand back to back, lamps,
//! signs, what belongs to a shop's.  `Grund::Parkplatz` is always one row: its first side is the one one drives in from, its bays lie side by side along it
//! (game2 bild_land/haeuser/plaetze paints their lines from that); one that is SONDER broad is for who cannot walk far.

use super::bau::{Bau, Kiste};
use super::geo::*;
use super::technik::{self, halb};
use crate::typen::*;
use alloc::vec::Vec;

/// a bay: broad, long; one for a wheelchair; the aisle between two rows
pub const BUCHT: f32 = 2.5;
pub const TIEF: f32 = 5.0;
pub const SONDER: f32 = 3.5;
pub const GASSE: f32 = 6.0;
/// a planted strip between two rows, what is left out for a tree
const STREIFEN: f32 = 1.8;
const INSEL: f32 = 2.0;

/// what else a car park has
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wozu {
    /// a few cars in a yard
    Hof,
    /// before a shop: trolleys, bays for those who cannot walk far, one that charges
    Laden,
    /// one pays: a machine, a sign
    Oeffentlich,
}

/// a car park on a box (its middle, along its longer side, half sides), all of it inside `rand`; `zu`: from there one comes.  How many bays it has
#[allow(clippy::too_many_arguments)]
pub fn anlegen(bau: &mut Bau, rand: &[P], m: P, u: P, a: f32, b: f32, zu: P, voll: f32, wozu: Wozu) -> usize {
    let (u, a, b) = if a >= b { (u, a, b) } else { (innen(u), b, a) };
    let (lang, kurz) = (2.0 * a, 2.0 * b);
    let v = { let v = innen(u); if skalar(minus(zu, m), v) >= 0.0 { v } else { mal(v, -1.0) } };
    // ---- the rows across the box from the side one comes from: where each begins, which way it is open (-1: towards that side)
    let mut reihen: Vec<(f32, f32)> = Vec::new();
    let mut streifen: Vec<(f32, f32)> = Vec::new();
    let voll_breit = 2.0 * TIEF + GASSE;
    if kurz < TIEF - 0.05 || lang < 2.0 * BUCHT {
        return 0;
    }
    if kurz < TIEF + GASSE - 0.6 {
        // (one row at the back; it is reached from in front of the box)
        reihen.push((kurz - TIEF, -1.0));
    } else if kurz < voll_breit - 0.5 {
        reihen.push((kurz - TIEF, -1.0));
    } else {
        let n = ((kurz + STREIFEN) / (voll_breit + STREIFEN)) as i32;
        let uebrig = kurz - n as f32 * voll_breit;
        let noch = uebrig - n as f32 * STREIFEN >= TIEF + GASSE - 0.6;
        let zahl = n - 1 + i32::from(noch);
        let s = if zahl > 0 { ((uebrig - if noch { TIEF + GASSE } else { 0.0 }) / zahl as f32).clamp(0.0, 4.0) } else { 0.0 };
        let mut y = 0.0;
        for i in 0..n {
            reihen.push((y, 1.0));
            reihen.push((y + TIEF + GASSE, -1.0));
            y += voll_breit;
            if i + 1 < n || noch {
                streifen.push((y, y + s));
                y += s;
            }
        }
        if noch {
            reihen.push((y, 1.0));
        }
    }
    let ort = |x: f32, y: f32| hin(hin(m, u, x - a), v, b - y);
    // (with several aisles one drives round their ends)
    let quer = if reihen.len() > 2 && lang > 26.0 { 5.6 } else { 0.0 };
    let (von, bis) = (quer, lang - quer);
    let frei = |bau: &Bau, x: f32, y: f32| {
        let q = ort(x, y);
        drin(rand, q) && rand_abstand(rand, q) > 1.3 && !bau.im_haus(q, 1.4) && bau.zur_strasse(q, 2.0) > 1.0 && (bau.a.wasser)(q.0, q.1) > 3.0 && (bau.a.wege)(q.0, q.1) > 1.5
    };
    let mut plaetze = 0;
    let mut nr = 0;
    for (reihe, &(y, offen)) in reihen.iter().enumerate() {
        let hinten = |t: f32| if offen > 0.0 { y + t } else { y + TIEF - t };
        let innere = streifen.iter().any(|s| (s.0 - y - TIEF).abs() < 0.1 || (s.1 - y).abs() < 0.1);
        // ---- how many bays from one tree to the next
        let je = 6 + (bau.wurf(3) as usize) * 2;
        let mut x = von + 0.5 * ((bis - von) - (((bis - von) / BUCHT) as i32) as f32 * BUCHT).max(0.0);
        let mut lauf: Vec<f32> = Vec::new();
        let ende = |bau: &mut Bau, lauf: &mut Vec<f32>, plaetze: &mut usize, nr: &mut usize| {
            if lauf.len() < 2 {
                lauf.clear();
                return;
            }
            let (x0, x1) = (lauf[0], lauf[lauf.len() - 1] + BUCHT);
            // (its first side: where one drives in)
            let p = alloc::vec![ort(x0, hinten(TIEF)), ort(x1, hinten(TIEF)), ort(x1, hinten(0.0)), ort(x0, hinten(0.0))];
            bau.grund(p, Grund::Parkplatz);
            for x in lauf.iter() {
                let c = ort(x + 0.5 * BUCHT + bau.z(-0.12, 0.12), hinten(2.45 + bau.z(0.0, 0.25)));
                *nr += 1;
                if bau.ja(voll) {
                    let h = if bau.ja(0.72) { offen } else { -offen };
                    let wurf = bau.rng.next_u64() as u16;
                    bau.b.dinge.push(Ding { x: c.0, z: c.1, hin: mal(v, h), art: Dingart::Auto, wurf });
                }
            }
            *plaetze += lauf.len();
            let q = ort(0.5 * (x0 + x1), hinten(0.5 * TIEF));
            bau.belegen(Kiste { m: q, u, a: 0.5 * (x1 - x0), b: 0.5 * TIEF, reihe: 0 });
            lauf.clear();
        };
        // ---- the first of the row by the door, or by the way in, are broad: for wheelchairs, before a shop one where a car is charged
        if reihe + 1 == reihen.len() && wozu != Wozu::Hof && lang > 22.0 {
            for i in 0..2 {
                let c = ort(x + 0.5 * SONDER, hinten(0.5 * TIEF));
                let e = eckig(c, u, SONDER, TIEF);
                // (nothing before it either: one gets in)
                let vor = Kiste { m: ort(x + 0.5 * SONDER, hinten(TIEF + 3.0)), u, a: 1.4, b: 1.6, reihe: 0 };
                if !e.iter().all(|q| drin(rand, *q) && !bau.im_haus(*q, 0.1)) || bau.im_haus(vor.m, 0.6) || !bau.platz(&vor, -99.0, 0.0) {
                    break;
                }
                bau.grund(alloc::vec![ort(x, hinten(TIEF)), ort(x + SONDER, hinten(TIEF)), ort(x + SONDER, hinten(0.0)), ort(x, hinten(0.0))], Grund::Parkplatz);
                bau.belegen(Kiste { m: c, u, a: 0.5 * SONDER, b: 0.5 * TIEF, reihe: 0 });
                let laden = i == 1 && wozu == Wozu::Laden;
                let h = mal(v, offen);
                bau.klein(ort(x + 0.5 * SONDER, hinten(-0.3)), h, Dingart::Tafel, if laden { technik::T_LADEN } else { technik::T_ROLLSTUHL });
                if laden {
                    bau.klein(ort(x + SONDER - 0.3, hinten(-0.35)), h, Dingart::Ladesaeule, 0);
                }
                if bau.ja(0.4) {
                    let wurf = bau.rng.next_u64() as u16;
                    bau.b.dinge.push(Ding { x: c.0, z: c.1, hin: mal(h, -1.0), art: Dingart::Auto, wurf });
                }
                plaetze += 1;
                x += SONDER;
            }
        }
        let mut wagen = wozu != Wozu::Laden || reihe % 2 == 1;
        while x + BUCHT <= bis + 0.05 {
            let gut = [(0.1f32, 0.6f32), (BUCHT - 0.1, 0.6), (0.1, TIEF - 0.4), (BUCHT - 0.1, TIEF - 0.4)].iter().all(|q| { let q = ort(x + q.0, hinten(q.1)); drin(rand, q) && !bau.im_haus(q, 0.25) }) && frei(bau, x + 0.5 * BUCHT, hinten(0.5 * TIEF)) && {
                // (nothing before it: one gets in)
                let q = ort(x + 0.5 * BUCHT, hinten(TIEF + 3.0));
                !bau.im_haus(q, 0.6) && bau.platz(&Kiste { m: q, u, a: 0.9, b: 1.6, reihe: 0 }, -99.0, 0.0)
            };
            if gut {
                lauf.push(x);
                x += BUCHT;
                // ---- a tree in a bed of its own between two of them
                if lauf.len() >= je && x + INSEL + 3.0 * BUCHT < bis {
                    ende(bau, &mut lauf, &mut plaetze, &mut nr);
                    if wagen {
                        insel(bau, u, ort(x + 0.5 * INSEL, hinten(0.5 * TIEF)));
                        x += INSEL;
                    } else {
                        // (or the trolleys' shelter)
                        let (a, _) = halb(Dingart::Wagenbox, 0).unwrap_or((1.4, 2.7));
                        bau.hinstellen(ort(x + a + 0.1, hinten(0.5 * TIEF)), mal(v, offen), Dingart::Wagenbox, 0);
                        x += 2.0 * a + 0.2;
                        wagen = true;
                    }
                }
            } else {
                ende(bau, &mut lauf, &mut plaetze, &mut nr);
                x += 0.5 * BUCHT;
            }
        }
        ende(bau, &mut lauf, &mut plaetze, &mut nr);
        // (at its back a hedge, where nothing else ends it)
        if !innere && offen < 0.0 && wozu != Wozu::Oeffentlich && bau.ja(0.7) {
            let (p, q) = (ort(von + 0.5, hinten(-0.5)), ort(bis - 0.5, hinten(-0.5)));
            if drin(rand, p) && drin(rand, q) && !bau.im_haus(p, 0.5) && !bau.im_haus(q, 0.5) && !bau.im_haus(mi(p, q, 0.5), 0.5) {
                bau.zaun(alloc::vec![p, q], Zaunart::Hecke, 1.0);
            }
        }
    }
    // ---- between rows that stand back to back: green, trees, lamps
    for &(y0, y1) in streifen.iter().filter(|s| s.1 - s.0 > 0.8) {
        let p = alloc::vec![ort(von, y0), ort(bis, y0), ort(bis, y1), ort(von, y1)];
        if p.iter().all(|q| drin(rand, *q) && !bau.im_haus(*q, 0.5)) {
            bau.grund(richtig(p), Grund::Garten);
            let n = ((bis - von) / 7.5) as i32;
            for i in 0..n {
                let q = ort(von + (i as f32 + 0.5) * (bis - von) / n as f32, 0.5 * (y0 + y1));
                if i % 4 == 2 {
                    bau.klein(q, u, Dingart::Laterne, 0);
                } else {
                    let h = bau.z(5.5, 8.5);
                    baum(bau, q, h);
                }
            }
        }
    }
    if plaetze == 0 {
        return 0;
    }
    // ---- lamps along a park of one aisle; the sign, the machine
    if streifen.is_empty() && lang > 18.0 {
        for i in 0..(lang / 22.0) as i32 {
            bau.klein(ort((i as f32 + 0.5) * 22.0, kurz + 0.35), mal(v, 1.0), Dingart::Laterne, 0);
        }
    }
    if wozu == Wozu::Oeffentlich {
        bau.klein(ort(0.8, -0.5), v, Dingart::Parkautomat, 0);
    }
    if wozu != Wozu::Hof || plaetze > 24 {
        bau.klein(ort(lang - 0.8, -0.5), v, Dingart::Tafel, if wozu == Wozu::Oeffentlich { technik::T_TARIF } else { technik::T_PARKEN });
    }
    plaetze
}

/// a tree in a bed as long as a bay
fn insel(bau: &mut Bau, u: P, m: P) {
    bau.grund(eckig(m, u, INSEL - 0.25, TIEF - 0.5).to_vec(), Grund::Garten);
    let h = bau.z(6.0, 9.0);
    if !baum(bau, m, h) {
        bau.klein(m, u, Dingart::Laterne, 0);
    }
    bau.belegen(Kiste { m, u, a: 0.5 * INSEL, b: 0.5 * TIEF, reihe: 0 });
}

fn baum(bau: &mut Bau, m: P, h: f32) -> bool {
    let art = bau.einer(&[Baumart::Ahorn, Baumart::Linde, Baumart::Ahorn, Baumart::Birke, Baumart::Esche]);
    if (bau.a.wasser)(m.0, m.1) < 1.5 || bau.im_haus(m, 1.2) {
        return false;
    }
    bau.b.baeume.push(Baum { x: m.0, z: m.1, hoch: h, art });
    true
}

/// a car park on a polygon that is about a box; one comes from where the nearest street is
pub fn auf(bau: &mut Bau, p: &[P], voll: f32, wozu: Wozu) -> usize {
    let k = kasten(p);
    let v = innen(k.u);
    let weit = |s: f32| bau.zur_strasse(hin(k.m, v, s * 0.5 * k.kurz), 60.0) + if bau.im_haus(hin(k.m, v, s * (0.5 * k.kurz + 3.0)), 2.0) { 40.0 } else { 0.0 };
    let s = if weit(1.0) <= weit(-1.0) { 1.0 } else { -1.0 };
    anlegen(bau, p, k.m, k.u, 0.5 * k.lang, 0.5 * k.kurz, hin(k.m, v, s * k.kurz), voll, wozu)
}

/// what stands where one would drive into a row of bays
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Davor {
    Haus,
    Ding(Dingart),
    Reihe,
}

/// a row's first side is where one drives in: is more than half of the 3 m before it built over?  `weg`: rows that are none any more
fn davor(b: &Bestand, nr: usize, weg: &[usize]) -> Option<Davor> {
    let e = &b.flaechen[nr].ecken;
    let (lang, v) = (abstand(e[0], e[1]), einheit(minus(e[0], e[3])));
    let m = hin(mi(e[0], e[1], 0.5), v, 3.0);
    let r = 0.5 * lang + 1.0;
    let nah = |p: P, um: f32| abstand2(p, m) < (r + um) * (r + um);
    let haeuser: Vec<&Trakt> = b.trakte.iter().filter(|t| t.ab < 2.0 && nah((t.x, t.z), 0.5 * (t.breit + t.tief))).collect();
    let dinge: Vec<(&Ding, P)> = b.dinge.iter().filter_map(|d| halb(d.art, d.wurf).map(|h| (d, h))).filter(|(d, h)| nah((d.x, d.z), h.0 + h.1)).collect();
    let reihen: Vec<&Flaeche> = b.flaechen.iter().enumerate().filter(|(i, x)| *i != nr && x.art == Grund::Parkplatz && x.ecken.len() == 4 && !weg.contains(i) && nah(mi(x.ecken[0], x.ecken[2], 0.5), 0.5 * abstand(x.ecken[0], x.ecken[2]))).map(|x| x.1).collect();
    let steht = |q: P| -> Option<Davor> {
        if haeuser.iter().any(|t| { let i = t.innen(q.0, q.1); i.0.abs() < 0.5 * t.breit && i.1.abs() < 0.5 * t.tief }) {
            return Some(Davor::Haus);
        }
        if let Some((d, _)) = dinge.iter().find(|(d, h)| { let w = minus(q, (d.x, d.z)); skalar(w, d.hin).abs() < h.1 && skalar(w, innen(d.hin)).abs() < h.0 }) {
            return Some(Davor::Ding(d.art));
        }
        reihen.iter().any(|x| drin(&x.ecken, q)).then_some(Davor::Reihe)
    };
    let n = (lang / 5.0) as i32 + 1;
    let v: Vec<Davor> = (0..n).filter_map(|i| steht(hin(mi(e[0], e[1], (i as f32 + 0.5) / n as f32), v, 3.0))).collect();
    if v.len() * 2 > n as usize { v.first().copied() } else { None }
}

/// the rows of a place nobody can drive into, and why: which ground, what stands before it.  Of two that close each other one is enough
pub fn zugestellt(b: &Bestand) -> Vec<(usize, Davor)> {
    let mut v: Vec<(usize, Davor)> = Vec::new();
    let mut weg: Vec<usize> = Vec::new();
    for nr in 0..b.flaechen.len() {
        if b.flaechen[nr].art == Grund::Parkplatz && b.flaechen[nr].ecken.len() == 4 && let Some(d) = davor(b, nr, &weg) {
            v.push((nr, d));
            weg.push(nr);
        }
    }
    v
}

/// houses and rows that came later may close a row that was laid before them: it is planted, its cars and signs go
pub fn raeumen(b: &mut Bestand) {
    for (nr, _) in zugestellt(b) {
        let Bestand { flaechen, dinge, .. } = b;
        flaechen[nr].art = Grund::Garten;
        let e = &flaechen[nr].ecken;
        dinge.retain(|d| match d.art {
            Dingart::Auto | Dingart::Lieferwagen | Dingart::Lastwagen | Dingart::Bus => !drin(e, (d.x, d.z)),
            Dingart::Tafel | Dingart::Ladesaeule => !drin(e, (d.x, d.z)) && rand_abstand(e, (d.x, d.z)) > 0.6,
            _ => true,
        });
    }
    // ---- what is no car does not stand on bays: a sea container, a heap, a machine
    let Bestand { flaechen, dinge, .. } = b;
    let reihen: Vec<([f32; 4], &[P])> = flaechen.iter().filter(|f| f.art == Grund::Parkplatz && f.ecken.len() > 2).map(|f| (f.ecken.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |k, p| [k[0].min(p.0), k[1].min(p.1), k[2].max(p.0), k[3].max(p.1)]), &f.ecken[..])).collect();
    dinge.retain(|d| {
        let Some((x, z)) = sperrig(d) else { return true };
        let r = laenge((x, z));
        !reihen.iter().any(|(k, e)| d.x > k[0] - r && d.z > k[1] - r && d.x < k[2] + r && d.z < k[3] + r && auf_reihe(d, x, z, e))
    });
}

/// a thing that would be in the way on a bay: half its sides
pub fn sperrig(d: &Ding) -> Option<(f32, f32)> {
    use Dingart as D;
    match d.art {
        D::Auto | D::Lieferwagen | D::Lastwagen | D::Bus | D::Traktor | D::Anhaenger | D::Wagenbox | D::Parkschranke | D::Schranke => None,
        D::Container => Some((1.3, 3.1)),
        D::Schuettgut => Some((3.0, 3.0)),
        a => super::technik::halb(a, d.wurf).filter(|h| h.0.min(h.1) > 0.7),
    }
}

/// does it lie on a row of bays (a hand's breadth of it does not matter)
pub fn auf_reihe(d: &Ding, x: f32, z: f32, e: &[P]) -> bool {
    let q = eckig((d.x, d.z), innen(d.hin), 2.0 * (x - 0.2), 2.0 * (z - 0.2));
    drin(e, (d.x, d.z)) || (0..4).any(|i| drin(e, q[i]) || drin(e, mi(q[i], q[(i + 1) % 4], 0.5))) || e.iter().any(|p| drin(&q, *p))
}
