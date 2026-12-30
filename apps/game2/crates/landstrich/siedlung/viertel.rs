//! The quarters of a town: how each is cut into blocks and how each is built up.

use super::bau::Bau;
use super::charakter::Charakter;
use super::geo::*;
use super::haus::*;
use super::linien::Block;
use super::parzellen::{baufeld, Parzelle, Regel};
use super::plan::Plan;
use super::stadt::Baublock;
use super::strassen::*;
use super::teilen::{Muster, Teiler};
use crate::noise::smooth;
use crate::rng::Rng;
use crate::typen::*;
use alloc::vec;
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Viertel {
    /// not chosen yet
    Offen,
    /// the main plan has said what it is (Marke)
    Fest,
    Altstadt, Vorstadt, Gruenderzeit, Villen, Kolonie, Gartenstadt, Zeilen, Platten, Hochhaus, Reihen,
    Eigen20, Eigen50, Eigen70, Eigen90,
    Gewerbe, Industrie, Hafen, Einkauf, Campus, Klinik, Kasernen,
    Stadtpark, Gruen, Wald, Dorfkern,
    // ---- (what only some towns have: gesicht.rs)
    /// offices and towers
    City,
    /// closed blocks of one height, their corners cut in a gridded city
    Block,
    /// bars in the green that all look the same way
    Riegel,
    /// rows of small brick houses back to back
    Arbeiter,
    /// warehouses by the quay
    Speicher,
    /// great hotels in their parks
    Hotels,
    /// colleges round their lawns
    Hoefe,
}

/// a quarter of houses along its streets
pub fn wohnt(v: Viertel) -> bool {
    use Viertel::*;
    matches!(v, Altstadt | Vorstadt | Gruenderzeit | Villen | Kolonie | Gartenstadt | Reihen | Eigen20 | Eigen50 | Eigen70 | Eigen90 | Dorfkern | Block | Arbeiter)
}

fn muster(lang: f32, kurz: f32, streu: f32, bogen: f32, flucht: f32, mindest: f32, typ: [u16; 2]) -> Muster {
    Muster { lang, kurz, streu, bogen, skala: 150.0, flucht, fest: None, hang: 0.6, mindest, typ }
}

/// a quarter's streets
#[allow(clippy::too_many_arguments)]
pub fn schneiden(t: &mut Teiler, b: Block, v: Viertel, plan: &Plan, c: &Charakter, rng: &mut Rng, out: &mut Vec<Block>) {
    use Viertel::*;
    let ha = inhalt(&b.p) / 10_000.0;
    let m0 = innenpunkt_grob(&b);
    let d = laenge(m0) / plan.r;
    let gerade = c.plan;
    let korn = c.g.map_or(1.0, |g| g.korn);
    let mut m = match v {
        Altstadt => {
            let g = if c.gross { 1.16 } else { 1.0 } * korn;
            let geplant = matches!(c.typ, Ortstyp::Planstadt | Ortstyp::Festungsstadt | Ortstyp::Residenz | Ortstyp::Werkstadt);
            if matches!(c.typ, Ortstyp::Wiederaufbau) {
                muster(130.0, 94.0, 0.4, 0.05, 0.6, 34.0, [GRUENDER, GRUENDER])
            } else if c.typ == Ortstyp::Marktstrasse {
                // (deep yards: gates and barns behind each house)
                muster(170.0, 118.0, 0.5, 0.10, 0.7, 30.0, [GASSE, ENGE])
            } else if c.typ == Ortstyp::Planstadt {
                muster(78.0 * g, 78.0 * g, 0.0, 0.0, 1.0, 26.0, [if c.gross { GRUENDER } else { WOHN }, WOHN])
            } else if geplant {
                muster(92.0 * g, 68.0 * g, 0.12, 0.0, 0.95, 26.0, [if c.gross { GRUENDER } else { GASSE }, GASSE])
            } else {
                muster(94.0 * g, 57.0 * g, 0.95, 0.42, 0.25, 19.0, [GASSE, ENGE])
            }
        }
        Dorfkern => muster(100.0, 66.0, 0.9, 0.4, 0.3, 26.0, [DORFGASSE, DORFGASSE]),
        Vorstadt => muster(126.0, 80.0, 0.7, 0.25, 0.45, 30.0, [WOHN, GASSE]),
        Gruenderzeit => muster(rng.range_f32(124.0, 156.0), rng.range_f32(85.0, 105.0), 0.35, 0.10, 0.85, 34.0, [GRUENDER, GRUENDER]),
        Villen => muster(175.0, 104.0, 0.6, 0.30, 0.5, 40.0, [VILLA, VILLA]),
        City => muster(128.0, 92.0, 0.25, 0.0, 0.95, 40.0, [SAMMEL, SAMMEL]),
        Block if c.typ == Ortstyp::Blockstadt => muster(133.0, 133.0, 0.0, 0.0, 1.0, 50.0, [GRUENDER, GRUENDER]),
        Block => if c.gross { muster(136.0 * korn, 104.0 * korn, 0.15, 0.03, 0.95, 40.0, [GRUENDER, GRUENDER]) } else { muster(104.0 * korn, 80.0 * korn, 0.1, 0.03, 0.95, 34.0, [GRUENDER, WOHN]) },
        Riegel => muster(215.0 * korn, 150.0 * korn, 0.25, 0.0, 0.9, 60.0, [SAMMEL, WOHN]),
        Arbeiter => muster(rng.range_f32(150.0, 180.0), rng.range_f32(92.0, 116.0), 0.15, 0.0, 0.95, 30.0, [WOHN, GASSE]),
        Speicher => muster(150.0, 84.0, 0.2, 0.04, 0.8, 40.0, [GRUENDER, GASSE]),
        Hotels => muster(196.0, 140.0, 0.5, 0.25, 0.5, 44.0, [ALLEE, VILLA]),
        Hoefe => muster(118.0, 104.0, 0.35, 0.10, 0.6, 36.0, [GASSE, GASSE]),
        Kolonie => muster(rng.range_f32(134.0, 174.0), 72.0, 0.2, if rng.chance(0.4) { 0.3 } else { 0.0 }, 0.75, 30.0, [WOHN, WOHN]),
        Gartenstadt => muster(154.0, 80.0, 0.5, 0.45, 0.4, 32.0, [WOHN, WOHN]),
        Zeilen => muster(205.0, 135.0, 0.45, 0.18, 0.5, 44.0, [WOHN, WOHN]),
        Platten => muster(290.0, 200.0, 0.4, 0.08, 0.5, 60.0, [SAMMEL, WOHN]),
        Hochhaus => muster(280.0, 210.0, 0.4, 0.15, 0.4, 60.0, [SAMMEL, WOHN]),
        Reihen => muster(149.0, 75.0, 0.35, 0.12, 0.5, 30.0, [WOHN, WOHN]),
        Eigen20 => muster(169.0, 84.0, 0.45, 0.15, 0.65, 32.0, [WOHN, WOHN]),
        Eigen50 => muster(179.0, 80.0, 0.35, 0.15, 0.6, 32.0, [WOHN, WOHN]),
        Eigen70 => muster(194.0, 86.0, 0.6, 0.5, 0.25, 34.0, [WOHN, WOHN]),
        Eigen90 => muster(154.0, 75.0, 0.6, 0.45, 0.3, 30.0, [WOHN, STICH]),
        Gewerbe => muster(230.0, 145.0, 0.6, 0.06, 0.5, 55.0, [GEWERBE, GEWERBE]),
        Industrie => muster(440.0, 270.0, 0.6, 0.04, 0.5, 80.0, [GEWERBE, GEWERBE]),
        Hafen => muster(360.0, 190.0, 0.5, 0.05, 0.5, 70.0, [GEWERBE, GEWERBE]),
        Einkauf => muster(300.0, 210.0, 0.4, 0.05, 0.5, 60.0, [GEWERBE, GEWERBE]),
        Campus => muster(260.0, 180.0, 0.5, 0.1, 0.5, 50.0, [WOHN, WOHN]),
        Klinik => muster(420.0, 300.0, 0.3, 0.05, 0.5, 60.0, [SAMMEL, WOHN]),
        Kasernen => muster(420.0, 300.0, 0.3, 0.0, 0.5, 60.0, [SAMMEL, WOHN]),
        Gruen => muster(190.0, 125.0, 0.6, 0.2, 0.4, 45.0, [FUSS, FUSS]),
        Stadtpark | Wald | Fest | Offen => {
            out.push(b);
            return;
        }
    };
    m.bogen *= 1.0 - 0.7 * gerade;
    m.streu *= 1.0 - 0.4 * gerade;
    if let Some(u) = plan.raster && !matches!(v, Eigen70 | Eigen90 | Villen) {
        let nah = 1.0 - smooth(0.2, 0.8, d);
        let fest = match c.typ { Ortstyp::Blockstadt | Ortstyp::Planstadt | Ortstyp::Wiederaufbau | Ortstyp::Werkstadt => 6.0, _ => 1.4 * nah };
        m.fest = Some((u, if v == Altstadt { 4.0f32.max(fest) } else { fest }));
    }
    if matches!(c.typ, Ortstyp::Bergstadt | Ortstyp::Burgstadt) {
        m.hang *= 2.0;
    }
    // ---- estates of the seventies and nineties: a loop with dead ends
    if matches!(v, Eigen70 | Eigen90) && ha > 2.6 && rng.chance(0.7) {
        let tief = if v == Eigen70 { 72.0 } else { 62.0 };
        let wege = 2 + (rng.next_u64() % 2) as usize;
        if let Some((aussen_b, kern)) = t.ring(&b, tief, wege, m.typ[0], rng) {
            out.extend(aussen_b);
            let mut innen_b = Vec::new();
            t.teilen(kern, &Muster { lang: 170.0, kurz: 92.0, ..m }, &gewicht, rng, &mut innen_b);
            for mut x in innen_b {
                stiche(t, &mut x, v, rng);
                out.push(x);
            }
            return;
        }
    }
    let ab = out.len();
    t.teilen(b, &m, &gewicht, rng, out);
    if matches!(v, Eigen70 | Eigen90 | Eigen50 | Gartenstadt | Reihen) {
        for x in &mut out[ab..] {
            stiche(t, x, v, rng);
        }
    }
}

/// dead ends into blocks that are too deep for two rows of plots
fn stiche(t: &mut Teiler, b: &mut Block, v: Viertel, rng: &mut Rng) {
    let k = kasten(&b.p);
    let tief = if v == Viertel::Eigen90 { 58.0 } else { 66.0 };
    if k.kurz < tief + 30.0 {
        return;
    }
    let zahl = ((k.lang / 85.0) as i32).clamp(1, 4);
    for i in 0..zahl {
        t.stich(b, 0.62 * tief, STICH, (i as f32 + rng.range_f32(0.4, 0.6)) / zahl as f32, rng);
    }
}

fn innenpunkt_grob(b: &Block) -> P {
    super::stadt::innenpunkt(&b.p)
}

// ---- how blocks are built up

/// one front on every street
pub fn an_strassen(t: u16) -> bool {
    t < KEINE
}

pub fn in_polygon(p: &[P], r: &Riss) -> bool {
    r.t.iter().filter(|t| t.ab < 0.1).all(|t| [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].iter().all(|e| drin(p, t.ecke(0.97 * e.0, 0.97 * e.1))))
}

/// a tree of those that grow in gardens (0), yards and streets (1), parks (2)
pub fn baumart(r: &mut Rng, wo: u8) -> Baumart {
    use Baumart::*;
    const GARTEN: [Baumart; 14] = [Apfel, Apfel, Apfel, Birne, Kirsche, Kirsche, Birke, Fichte, Ahorn, Strauch, Strauch, Hasel, Linde, Eibe];
    const HOF: [Baumart; 8] = [Ahorn, Ahorn, Linde, Kastanie, Birke, Esche, Strauch, Linde];
    const PARK: [Baumart; 12] = [Linde, Buche, Eiche, Eiche, Ahorn, Kastanie, Esche, Buche, Birke, Kiefer, Laerche, Weide];
    let n = (r.next_u64() >> 21) as usize;
    match wo { 0 => GARTEN[n % GARTEN.len()], 1 => HOF[n % HOF.len()], _ => PARK[n % PARK.len()] }
}

pub fn baumhoehe(r: &mut Rng, a: Baumart) -> f32 {
    use Baumart::*;
    match a { Strauch | Hasel => r.range_f32(1.8, 3.4), Apfel | Birne | Kirsche => r.range_f32(4.0, 7.5), Eibe => r.range_f32(4.0, 8.0), Fichte | Tanne | Laerche | Kiefer => r.range_f32(8.0, 19.0), _ => r.range_f32(8.0, 19.0) }
}

impl Bau<'_> {
    pub fn irgendein_baum(&mut self, p: P, wo: u8) -> bool {
        let a = baumart(&mut self.rng, wo);
        // (what grows in a garden is cut before it is as high as the house)
        let h = baumhoehe(&mut self.rng, a) * if wo == 0 && !a.obst() { 0.62 } else { 1.0 };
        self.baum(p, h.max(1.8), a)
    }

    /// trees in a polygon, `je_ha` of them
    pub fn baeume_in(&mut self, p: &[P], je_ha: f32, wo: u8) {
        let k = kasten(p);
        let v = innen(k.u);
        let n = (je_ha * k.lang * k.kurz / 10_000.0 + self.rng.next_f32()) as u32;
        // (on open ground they stand in groups, with free space between them)
        let gruppe = if wo == 0 || k.lang * k.kurz < 900.0 { 1 } else { 4 };
        let mut i = 0;
        while i < n {
            let m = hin(hin(k.m, k.u, (self.rng.next_f32() - 0.5) * k.lang), v, (self.rng.next_f32() - 0.5) * k.kurz);
            let g = if gruppe > 1 { 2 + (self.rng.next_u64() >> 40) as u32 % (gruppe + 1) } else { 1 };
            for j in 0..g {
                let q = if j == 0 { m } else { let (w, r) = (self.rng.next_f32() * core::f32::consts::TAU, 3.5 + 6.5 * self.rng.next_f32()); hin(m, richtung(w), r) };
                if drin(p, q) {
                    self.irgendein_baum(q, wo);
                }
            }
            i += g;
        }
    }

    /// the fence before the houses of one side of a block: the same for all of it
    fn zelle_zaun(&self, seite: u16) -> Zaunart {
        [Zaunart::Hecke, Zaunart::Gelaender, Zaunart::Mauer, Zaunart::Hecke][(crate::noise::hash2(seite as i32, self.reihe as i32, self.c.salz) >> 7) as usize & 3]
    }

    /// puts a house down if it lies in the polygon and there is room
    pub fn stelle(&mut self, p: &[P], art: Hausart, r: &Riss, reihe: u32, luft: f32, haus: f32) -> bool {
        in_polygon(p, r) && self.haus(art, &r.t, reihe, luft, haus)
    }

    /// a place on a plot as four corners: from its front at d0 to d1, `rand` from its sides
    pub fn stueck_von(z: &Parzelle, d0: f32, d1: f32, rand: f32) -> Vec<P> {
        let t = |d: f32| (d / z.tief.max(1.0)).clamp(0.0, 1.0);
        let (a, b, c, d) = (mi(z.e[0], z.e[3], t(d0)), mi(z.e[1], z.e[2], t(d0)), mi(z.e[1], z.e[2], t(d1)), mi(z.e[0], z.e[3], t(d1)));
        let u = z.u();
        alloc::vec![hin(a, u, rand), hin(b, u, -rand), hin(c, u, -rand), hin(d, u, rand)]
    }
}

/// a block of closed rows: what its houses are like
#[derive(Clone, Copy)]
struct Rand {
    regel: Regel,
    geschosse: (u8, u8),
    /// a garden before the house
    vor: f32,
    luecke: f32,
    /// how many yards are green
    gruen: f32,
    alt: bool,
    /// every house as high as the next
    gleich: bool,
}

fn laden_chance(typ: u16) -> f32 {
    match typ { MARKT | GESCHAEFT => 0.94, HAUPT | MAGISTRALE => 0.72, ALLEE | RING => 0.35, SAMMEL | UFERSTR => 0.3, GRUENDER => 0.22, GASSE => 0.34, ENGE => 0.1, _ => 0.05 }
}

fn stadt_art(bau: &mut Bau, laden: bool, typ: u16) -> Hausart {
    if !laden {
        return Hausart::Stadthaus;
    }
    let w = bau.wurf(100);
    if matches!(typ, MARKT | GESCHAEFT | HAUPT | MAGISTRALE) {
        match w { 0..=9 => Hausart::Gasthof, 10..=14 => Hausart::Bank, 15..=18 => Hausart::Hotel, 19..=20 => Hausart::Post, _ => Hausart::Laden }
    } else if w < 16 { Hausart::Gasthof } else { Hausart::Laden }
}

fn randblock(bau: &mut Bau, b: &Baublock, x: &Rand) {
    use super::hofraum::{self, Raum, Sitte};
    let Some(f) = baufeld(&b.b) else { return };
    let ganz = inhalt(&f.p);
    // ---- gardens behind the houses, a green for all of them, or yards where one works
    let gaerten = bau.ja(if x.alt { 0.85 * x.gruen } else { 0.5 * x.gruen });
    let sitte = if gaerten || bau.ja(0.3 * x.gruen) { Sitte::Gruen } else if x.alt { Sitte::Alt } else { Sitte::Dicht };
    let boden = match sitte { Sitte::Gruen => Grund::Rasen, _ => bau.einer(&[Grund::Pflaster, Grund::Pflaster, Grund::Kies, if x.alt { Grund::Pflaster } else { Grund::Asphalt }]) };
    bau.grund(f.p.clone(), boden);
    let z = f.parzellen(&x.regel, &an_strassen, &mut bau.rng);
    let reihe = bau.neue_reihe();
    let block_g = if x.gleich { x.geschosse.0 as i32 + (bau.c.salz >> 9) as i32 % (x.geschosse.1 as i32 - x.geschosse.0 as i32 + 1) } else { bau.z(x.geschosse.0 as f32, x.geschosse.1 as f32 + 0.99) as i32 };
    // ---- the way in: through a house, on the longest side that has room for it; into a large block two
    let mut tore: Vec<usize> = Vec::new();
    let mut enden: Vec<P> = Vec::new();
    if ganz > 2300.0 {
        let mut wahl: Vec<(f32, usize)> = z.iter().enumerate().filter(|(_, p)| !p.ecke[0] && !p.ecke[1] && p.breit > DURCHFAHRT[0] + 4.2 && p.breit_in(12.0) > DURCHFAHRT[0] + 3.6 && p.tief > 9.0).map(|(i, p)| (p.breit.min(18.0) - 0.8 * (p.nr as f32 - 0.5 * p.von as f32).abs() - 2.5 * f32::from(rang(p.typ) == 0) + 3.0 * bau.rng.next_f32(), i)).collect();
        wahl.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, i) in wahl {
            if tore.len() < if ganz > 7500.0 { 2 } else { 1 } && tore.iter().all(|t| z[*t].seite != z[i].seite) {
                tore.push(i);
            }
        }
    }
    let mut frei: Vec<Parzelle> = Vec::new();
    let mut gebaut_an: Vec<(Parzelle, f32)> = Vec::new();
    let c = bau.c;
    for (i, p) in z.iter().enumerate() {
        let am_markt = matches!(p.typ, MARKT | GESCHAEFT | HAUPT | MAGISTRALE);
        let g = if x.gleich { block_g as u8 } else { (block_g + i32::from(am_markt) + bau.wurf(3) as i32 - 1).clamp(x.geschosse.0 as i32, x.geschosse.1 as i32 + i32::from(am_markt)) as u8 };
        let laden = bau.ja(laden_chance(p.typ));
        let art = stadt_art(bau, laden, p.typ);
        let an_ecke = p.ecke[0] || p.ecke[1];
        let d0 = if an_ecke { 0.0 } else { x.vor };
        // (the first and the last one go on to what stands round the corner)
        let weiter = (if p.nr == 0 && !p.ecke[0] { 3.5 } else { 1.6 }, if p.nr + 1 == p.von && !p.ecke[1] { 3.5 } else { 1.6 });
        if tore.contains(&i) {
            let rechts = bau.ja(0.5);
            let vorn = if x.alt { bau.z(8.5, 11.0) } else { bau.z(11.0, 12.5) }.min(p.tief - d0 - 0.2);
            if let Some(s) = bau.einpassen(p.e[0], p.e[1], d0, vorn, (DURCHFAHRT[0] + 4.0, 7.0), weiter) {
                let breit = s.breit;
                let mut r = torhaus(&c, &mut bau.rng, breit, s.tief, s.o, s.hin, g, laden && breit > 13.0, rechts, x.alt);
                // (where its drive ends no other one is near: two of them would meet in a junction between the houses)
                let u = if rechts { 0.5 * (breit - DURCHFAHRT[0]) } else { -0.5 * (breit - DURCHFAHRT[0]) };
                let ende = r.ort(u, s.tief + 5.0);
                if drin(&f.p, r.ort(u, s.tief + 9.0)) && enden.iter().all(|e| abstand(*e, ende) > 24.0) && bau.zur_strasse(ende, 9.0) > 8.9 {
                    if in_die_reihe(bau, art, &mut r, reihe) {
                        enden.push(ende);
                        bau.zufahrt(&[r.ort(u, -s.vor - 0.2), ende], 2.1, if x.alt { Belag::Kopfstein } else { Belag::Pflaster }, Gassenart::Zufahrt);
                        if d0 > 1.0 {
                            bau.grund(Bau::stueck_von(p, 0.0, d0, 0.0), Grund::Garten);
                        }
                        continue;
                    }
                }
            }
        }
        if bau.ja(x.luecke) && !p.ecke[0] && !p.ecke[1] {
            frei.push(*p);
            continue;
        }
        // (as wide as its front, up to the walls beside it)
        let vorn = if an_ecke { p.tief } else if x.alt { bau.z(8.5, 12.5) } else { bau.z(11.5, 13.5) }.min(p.tief - d0 - 0.2);
        let Some(s) = bau.einpassen(p.e[0], p.e[1], d0, vorn, (4.6, 5.5), weiter) else { continue };
        if !reihenhaus(bau, x.alt, art, &s, p.tief - s.vor - 0.2, g, laden, p.ecke, reihe) {
            continue;
        }
        if d0 > 1.0 {
            vorgarten(bau, p, d0);
        }
        gebaut_an.push((*p, d0 + 13.0));
    }
    reihe_schliessen(bau, &f, x, reihe, block_g as u8, &frei);
    // ---- behind them
    if gaerten {
        let zaun = bau.einer(&[Zaunart::Latten, Zaunart::Hecke, Zaunart::Mauer, Zaunart::Maschen]);
        for (p, ab) in &gebaut_an {
            hofraum::hofgarten(bau, p, *ab, zaun, x.alt);
        }
    }
    // ---- gaps: a small yard with a tree, cars, a wall to the street
    for p in &frei {
        luecke(bau, p, block_g as u8);
    }
    let u = f.seiten.iter().max_by(|a, b| a.lang.total_cmp(&b.lang)).map_or((1.0, 0.0), |s| einheit(minus(s.p[s.p.len() - 1], s.p[0])));
    let mut raum = Raum::neu(bau, &f.p, u, 1.0, 1.3, 0.9);
    // (a gap has its own ground and its own things: no lawn over a building site)
    for p in &frei {
        raum.nimm_vieleck(&p.e);
    }
    if gaerten {
        for (p, ab) in &gebaut_an {
            if p.tief > ab + 4.0 {
                let e = Bau::stueck_von(p, *ab - 3.0, p.tief, -0.3);
                raum.nimm_vieleck(&e);
            }
        }
    }
    hofraum::fuellen(bau, &f.p, u, sitte, &mut raum);
}

/// a house of a row put where it fits, with what of its wings the yard has room for, the wedges beside it closed
#[allow(clippy::too_many_arguments)]
fn reihenhaus(bau: &mut Bau, alt: bool, art: Hausart, s: &super::reihe::Stelle, tief: f32, g: u8, laden: bool, ecke: [bool; 2], reihe: u32) -> bool {
    let c = bau.c;
    let mut r = if alt { altstadthaus(&c, &mut bau.rng, s.breit, s.tief, tief, s.o, s.hin, g, laden) } else { mietshaus(&c, &mut bau.rng, s.breit, s.tief, tief, s.o, s.hin, g, laden, ecke) };
    bau.stutzen(&mut r, reihe);
    in_die_reihe(bau, art, &mut r, reihe)
}

/// a house of a row, the wedges beside it closed; without them if it must be, at last its front alone
fn in_die_reihe(bau: &mut Bau, art: Hausart, r: &mut Riss, reihe: u32) -> bool {
    let ohne = r.t.len();
    let beim_nachbarn = bau.keile(r, reihe);
    // (a gateway's house is two: the one beside the way and the one over it)
    let mindestens = if r.t.get(1).is_some_and(|t| t.ab > 2.0) { 2 } else { 1 };
    let da = [r.t.len(), ohne, mindestens].iter().any(|n| bau.haus(art, &r.t[..*n], reihe, 0.0, 0.0));
    if da {
        for (n, t) in beim_nachbarn {
            bau.anbauen(n, &t, reihe);
        }
    }
    da
}

/// a narrow garden between the pavement and the house: hedges or an iron fence, a bed, a path to the door
fn vorgarten(bau: &mut Bau, p: &Parzelle, d0: f32) {
    let g = if bau.ja(0.6) { Grund::Garten } else { Grund::Rasen };
    bau.grund(Bau::stueck_von(p, 0.0, d0, 0.0), g);
    bau.grund(super::hof::flecken(p, -0.8, 0.8, 0.0, d0), Grund::Pflaster);
    let art = bau.zelle_zaun(p.seite);
    let h = if art == Zaunart::Hecke { 0.9 } else { 1.0 };
    bau.zaun(alloc::vec![p.ort(-0.5 * p.breit, 0.15), p.ort(-1.0, 0.15)], art, h);
    bau.zaun(alloc::vec![p.ort(1.0, 0.15), p.ort(0.5 * p.breit, 0.15)], art, h);
}

/// a plot nobody built on
fn luecke(bau: &mut Bau, p: &Parzelle, geschosse: u8) {
    match bau.wurf(5) {
        0 | 1 => {
            let q = Bau::stueck_von(p, 1.0, p.tief.min(12.0), 0.5);
            bau.grund(p.e.to_vec(), if p.tief > 17.0 { Grund::Garten } else { Grund::Kies });
            parkplatz(bau, q, 0.6);
            if p.tief > 24.0 && p.breit > 10.0 {
                let q = Bau::stueck_von(p, 13.0, p.tief, 0.5);
                bau.grund(q.clone(), Grund::Verbund);
                super::betrieb::hof(bau, &q, p.u(), super::betrieb::Gewerk::Handwerk);
            }
        }
        2 => super::baustelle::luecke(bau, p, geschosse),
        _ => {
            // (a small green: a hedge to the street, benches under trees)
            bau.grund(p.e.to_vec(), Grund::Rasen);
            bau.grund(super::hof::flecken(p, -0.9, 0.9, 0.0, 0.6 * p.tief), Grund::Kies);
            bau.zaun(alloc::vec![p.e[0], p.ort(-1.1, 0.0)], Zaunart::Hecke, 1.0);
            bau.zaun(alloc::vec![p.ort(1.1, 0.0), p.e[1]], Zaunart::Hecke, 1.0);
            for s in [-1.0f32, 1.0] {
                bau.irgendein_baum(p.ort(s * 0.28 * p.breit, 0.3 * p.tief), 1);
                bau.ding(p.ort(s * 1.8, 0.45 * p.tief), mal(p.u(), -s), Dingart::Bank);
            }
        }
    }
}

/// where the plots left the row of houses open a house fills it, or a wall
fn reihe_schliessen(bau: &mut Bau, f: &super::parzellen::Baufeld, x: &Rand, reihe: u32, geschosse: u8, frei: &[Parzelle]) {
    for s in f.seiten.iter().filter(|s| an_strassen(s.typ) && s.lang > 8.0) {
        let zahl = (2.0 * s.lang) as i32;
        let je = s.lang / zahl as f32;
        let mut ab: Option<f32> = None;
        for i in 0..=zahl {
            let t = (i as f32 + 0.5) * je;
            let offen = i < zahl && {
                let (p, d) = an_stelle(&s.p, t);
                let q = hin(p, innen(d), 2.6 + x.vor);
                !bau.im_haus(q, 0.0) && drin(&f.p, q) && bau.zur_strasse(q, 0.9) > 0.8 && !frei.iter().any(|z| drin(&z.e, q))
            };
            match (offen, ab) {
                (true, None) => ab = Some(t - 0.5 * je),
                (false, Some(a)) => {
                    ab = None;
                    // (at a corner on to it: `einpassen` finds how far the house round it lets this one)
                    let a = if a < 4.5 { 0.0 } else { a };
                    let l = if i == zahl || s.lang - t < 4.5 { s.lang } else { t - 0.5 * je } - a;
                    if l < 0.9 {
                        continue;
                    }
                    let n = if l < 4.4 { 0 } else { ((l / if x.alt { 10.0 } else { 16.0 } + 0.6) as i32).max(1) };
                    let mut fehlt = n == 0;
                    for k in 0..n {
                        let w = l / n as f32;
                        let (p, q) = (an_stelle(&s.p, a + k as f32 * w).0, an_stelle(&s.p, a + (k + 1) as f32 * w).0);
                        let g = if x.gleich { geschosse } else { (geschosse as i32 + bau.wurf(2) as i32).clamp(x.geschosse.0 as i32, x.geschosse.1 as i32) as u8 };
                        let laden = bau.ja(laden_chance(s.typ));
                        let art = stadt_art(bau, laden, s.typ);
                        let platz = bau.einpassen(p, q, x.vor, 11.0, (4.4, 5.2), (1.2, 1.2));
                        let da = platz.is_some_and(|s| reihenhaus(bau, x.alt, art, &s, s.tief, g, laden, [false; 2], reihe));
                        fehlt |= !da;
                    }
                    if fehlt {
                        // (a wall between the houses, as long as what is still open)
                        let l = stueck(&s.p, a, a + l);
                        for t in super::plan::teile_wo(&l, 1.0, &|q| !bau.im_haus(q, 0.1)) {
                            if bogenmass(&t) > 1.0 {
                                bau.zaun(t, Zaunart::Mauer, 2.2);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

/// houses in gardens along the streets
#[derive(Clone, Copy)]
struct Garten {
    regel: Regel,
    vor: (f32, f32),
    baeume: f32,
    zaun: Zaunart,
    /// a drive with a garage
    garage: f32,
    leer: f32,
}

/// `haus(bau, plot, how far behind the front, how wide it may be)`: the house, or nothing
fn gartenblock(bau: &mut Bau, b: &Baublock, x: &Garten, haus: &mut dyn FnMut(&mut Bau, &Parzelle, f32, f32) -> Option<(Hausart, Riss)>) {
    let Some(f) = baufeld(&b.b) else { return };
    bau.grund(f.p.clone(), Grund::Garten);
    let z = f.parzellen(&x.regel, &an_strassen, &mut bau.rng);
    let vor_block = bau.z(x.vor.0, x.vor.1);
    for p in &z {
        bau.grund(p.e.to_vec(), Grund::Rasen);
        if bau.ja(x.leer) {
            if bau.ja(0.5) && p.breit > 14.0 && p.tief > 20.0 { super::baustelle::baustelle(bau, p) } else { bau.baeume_in(&p.e, 60.0, 0) }
            continue;
        }
        if matches!(p.typ, HAUPT | MAGISTRALE | ALLEE | RING) && bau.ja(0.035) && super::anlagen::tankstelle(bau, p) {
            continue;
        }
        let vor = if bau.ja(0.8) { vor_block + bau.z(-0.4, 0.4) } else { bau.z(x.vor.0, x.vor.1) };
        let vor = vor.min(0.3 * p.tief);
        // (a corner house stands off the other street too)
        let schub = if p.ecke[0] == p.ecke[1] { 0.0 } else if p.ecke[0] { 0.07 * p.breit } else { -0.07 * p.breit };
        let eng = p.breit_in(vor + 6.0).min(p.breit);
        let garage = bau.ja(x.garage) && eng > 13.5;
        let links = bau.ja(0.5);
        let platz = eng - 5.0 - if garage { 3.4 } else { 0.0 };
        let Some((art, mut r)) = haus(bau, p, vor, platz.max(7.0)) else { continue };
        let schieb = schub + if garage { if links { 1.8 } else { -1.8 } } else { 0.0 };
        for t in &mut r.t {
            let q = hin((t.x, t.z), p.u(), schieb);
            (t.x, t.z) = q;
        }
        let gut = bau.stelle(&p.e, art, &r, 0, 1.5, 1.6) || { r.t.truncate(1); bau.stelle(&p.e, art, &r, 0, 1.0, 1.2) };
        if !gut {
            // (no house fits: the neighbours' orchard)
            super::hofraum::hofgarten(bau, p, 0.5, x.zaun, false);
            bau.baeume_in(&p.e, 70.0, 0);
            continue;
        }
        let u = p.u();
        // ---- how far behind the front the house ends, where its door is
        let d_haus = r.t.iter().filter(|t| t.ab < 0.1).flat_map(|t| [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|e| -skalar(minus(t.ecke(e.0, e.1), p.vorn()), p.hin))).fold(0.0f32, f32::max);
        let tuer = skalar(minus((r.t[0].x, r.t[0].z), p.vorn()), u);
        let weg = |bau: &mut Bau, a: f32, b: f32, d: f32, g: Grund| { let (q, e) = (hin(p.vorn(), u, 0.5 * (a + b)), 0.5 * (b - a)); bau.grund(richtig(alloc::vec![hin(q, u, -e), hin(q, u, e), hin(hin(q, u, e), p.hin, -d), hin(hin(q, u, -e), p.hin, -d)]), g); };
        if vor > 2.0 {
            // (a bed under the windows, the path to the door, the bins beside it, a letter box)
            if bau.ja(0.7) {
                let s = if bau.ja(0.5) { 1.0f32 } else { -1.0 };
                let (a, b) = (tuer + s * 1.4, tuer + s * (0.5 * r.t[0].breit));
                let q = hin(hin(p.vorn(), u, 0.5 * (a + b)), p.hin, -(vor - 0.65));
                bau.grund(eckig(q, u, (b - a).abs(), 1.1).to_vec(), Grund::Garten);
                if bau.ja(0.4) {
                    bau.ding(q, p.hin, Dingart::Blumenkuebel);
                }
            }
            weg(bau, tuer - 0.75, tuer + 0.75, vor + 0.2, Grund::Pflaster);
            if bau.ja(0.55) {
                let q = hin(hin(p.vorn(), u, tuer + if links { 2.4 } else { -2.4 }), p.hin, -(vor - 0.6).min(1.6));
                bau.ding(q, p.hin, Dingart::Muelltonnen);
            }
            if bau.ja(0.3) {
                bau.baum(hin(hin(p.vorn(), u, tuer + if links { 4.4 } else { -4.4 }), p.hin, -0.5 * vor), 2.6, Baumart::Strauch);
            }
        }
        if garage {
            let s = if links { -0.5 * eng + 2.1 } else { 0.5 * eng - 2.1 };
            let d = if bau.ja(0.7) { vor + bau.z(0.0, 6.0) } else { bau.z(vor + 8.0, 0.75 * p.tief) };
            let k = Kleid { fassade: r.k.fassade, farbe: r.k.farbe, dach: if bau.ja(0.6) { Dachform::Flach } else { Dachform::Sattel }, dachfarbe: r.k.dachfarbe, hoch: 2.5, steil: 0.6, merkmale: merkmal::TORE };
            let mut g = Riss::neu(p.ort(s, d), p.hin, k);
            g.mit((-1.6, 1.6), (0.0, 5.8), 1, false);
            if bau.stelle(&p.e, Hausart::Garage, &g, 0, 0.8, 0.0) {
                let a = p.ort(s, 0.0);
                bau.grund(alloc::vec![hin(a, u, -1.5), hin(a, u, 1.5), hin(p.ort(s, d), u, 1.5), hin(p.ort(s, d), u, -1.5)], Grund::Pflaster);
                if d > 5.0 && bau.ja(0.3) {
                    bau.ding(p.ort(s, d - 2.8), p.hin, Dingart::Auto);
                }
            }
        }
        // ---- a fence to the street, hedges between the gardens
        if bau.ja(0.7) {
            let luecke = if garage { let s = if links { -0.5 * p.breit + 2.1 } else { 0.5 * p.breit - 2.1 }; Some((s - 1.8, s + 1.8)) } else { Some((tuer - 0.9, tuer + 0.9)) };
            let z_art = if bau.ja(0.7) { x.zaun } else { bau.einer(&[Zaunart::Latten, Zaunart::Hecke, Zaunart::Mauer, Zaunart::Maschen]) };
            let h = if z_art == Zaunart::Hecke { 1.3 } else { 1.0 };
            if let Some((a, e)) = luecke {
                if a + 0.5 * p.breit > 1.0 {
                    bau.zaun(alloc::vec![p.e[0], p.ort(a, 0.0)], z_art, h);
                }
                if 0.5 * p.breit - e > 1.0 {
                    bau.zaun(alloc::vec![p.ort(e, 0.0), p.e[1]], z_art, h);
                }
            }
        }
        let z_art = bau.einer(&[Zaunart::Hecke, Zaunart::Hecke, Zaunart::Maschen, Zaunart::Latten]);
        if bau.ja(0.6) {
            bau.zaun(alloc::vec![mi(p.e[1], p.e[2], 0.05), mi(p.e[1], p.e[2], ((d_haus + 0.3) / p.tief).min(1.0))], z_art, 1.3);
        }
        super::hofraum::hofgarten(bau, p, d_haus + 0.2, z_art, true);
        let n = (0.7 * x.baeume * p.breit * p.tief / 600.0 + bau.rng.next_f32()) as i32;
        for _ in 0..n {
            let d = if bau.ja(0.25) { bau.z(1.0, vor.max(1.5)) } else { bau.z(vor + 11.0, p.tief) };
            let q = p.ort(bau.z(-0.45, 0.45) * p.breit, d);
            if drin(&p.e, q) {
                bau.irgendein_baum(q, 0);
            }
        }
    }
    // ---- what lies behind all the plots
    let u = f.seiten.iter().max_by(|a, b| a.lang.total_cmp(&b.lang)).map_or((1.0, 0.0), |s| einheit(minus(s.p[s.p.len() - 1], s.p[0])));
    let mut raum = super::hofraum::Raum::neu(bau, &f.p, u, 1.0, 1.5, 0.8);
    for p in &z {
        raum.nimm_vieleck(&Bau::stueck_von(p, 0.0, p.tief, -0.8));
    }
    super::hofraum::fuellen(bau, &f.p, u, super::hofraum::Sitte::Garten, &mut raum);
}

/// bars side by side: along u, `abst` from one to the next.  `baue(bau, front's middle, outwards, length)`
pub fn riegel(bau: &mut Bau, p: &[P], u: P, abst: f32, lang: f32, tief: f32, baue: &mut dyn FnMut(&mut Bau, P, P, f32)) {
    let v = innen(u);
    let (lo, hi) = p.iter().fold((f32::MAX, f32::MIN), |s, q| (s.0.min(skalar(*q, v)), s.1.max(skalar(*q, v))));
    let zahl = ((hi - lo - tief - 4.0) / abst + 1.0) as i32;
    if zahl < 1 {
        return;
    }
    let anfang = lo + 0.5 * (hi - lo - (zahl - 1) as f32 * abst);
    for i in 0..zahl {
        let w = anfang + i as f32 * abst;
        // (where both long sides of the bar lie inside)
        let schnitte = |w: f32| {
            let mut t: Vec<f32> = Vec::new();
            for k in 0..p.len() {
                let (a, b) = (p[k], p[(k + 1) % p.len()]);
                let (x, y) = (skalar(a, v) - w, skalar(b, v) - w);
                if (x > 0.0) != (y > 0.0) {
                    t.push(skalar(mi(a, b, x / (x - y)), u));
                }
            }
            t.sort_unstable_by(f32::total_cmp);
            t
        };
        let (a, b) = (schnitte(w - 0.5 * tief - 1.0), schnitte(w + 0.5 * tief + 1.0));
        for x in a.chunks_exact(2) {
            for y in b.chunks_exact(2) {
                let (s, e) = (x[0].max(y[0]) + 3.0, x[1].min(y[1]) - 3.0);
                let l = e - s;
                if l < 20.0 {
                    continue;
                }
                let n = ((l + 12.0) / (lang + 12.0)).max(1.0) as i32;
                let je = ((l - (n - 1) as f32 * 12.0) / n as f32).min(1.25 * lang);
                let rest = l - n as f32 * je - (n - 1) as f32 * 12.0;
                for k in 0..n {
                    let m = s + 0.5 * rest + k as f32 * (je + 12.0) + 0.5 * je;
                    let o = plus(mal(u, m), mal(v, w - 0.5 * tief));
                    baue(bau, o, mal(v, -1.0), je);
                }
            }
        }
    }
}

/// rows of parked cars on a lot along u
pub fn parkplatz(bau: &mut Bau, p: Vec<P>, voll: f32) {
    bau.grund(p.clone(), Grund::Asphalt);
    super::parken::auf(bau, &p, voll, super::parken::Wozu::Hof);
}

/// slabs in the green
fn zeilenblock(bau: &mut Bau, b: &Baublock, platte: bool) {
    let Some(f) = baufeld(&b.b) else { return };
    bau.grund(f.p.clone(), Grund::Rasen);
    let k = kasten(&f.p);
    let mut r = Rng::new((b.zelle as u64) << 20 ^ bau.c.salz as u64);
    // (all of a quarter alike: their floors, their direction to the street)
    let geschosse = if platte { [5u8, 5, 6, 8, 11][(r.next_u64() >> 9) as usize % 5] } else { [3u8, 3, 4, 4, 5][(r.next_u64() >> 9) as usize % 5] };
    let quer = r.chance(0.62);
    let tief = if platte { 12.5 } else { r.range_f32(9.8, 11.8) };
    let abst = tief + geschosse as f32 * 2.8 * r.range_f32(1.25, 1.7) + 4.0;
    let lang = if platte { r.range_f32(60.0, 110.0) } else { r.range_f32(36.0, 64.0) };
    let hof = platte && r.chance(0.55) || r.chance(0.12);
    let c = bau.c;
    let mut u = if quer { innen(k.u) } else { k.u };
    let mut baue = |bau: &mut Bau, o: P, h: P, l: f32| {
        // (whole flats)
        let l = ((l / 11.0) as i32).max(2) as f32 * 11.0;
        let l = l.min(1.25 * lang);
        let x = zeile(&c, &mut bau.rng, o, h, l, tief, geschosse, platte);
        let art = if platte { Hausart::Plattenbau } else { Hausart::Zeile };
        if bau.stelle(&f.p, art, &x, 0, 2.0, 5.0) {
            let (a, e) = (x.ort(-0.5 * l - 2.0, -4.0), x.ort(0.5 * l + 2.0, -4.0));
            if drin(&f.p, a) && drin(&f.p, e) {
                bau.b.gassen.push(Gasse::weg(alloc::vec![a, e], 1.0, Belag::Platten, Gassenart::Fussweg));
                bau.gassen_typ.push(FUSS);
            }
        }
    };
    if hof && k.kurz > 90.0 {
        // ---- round a green yard: along the edges first
        if let Some(q) = gleich_einruecken(&f.p, 5.0 + 0.5 * tief) {
            for i in 0..q.len() {
                let (a, e) = (q[i], q[(i + 1) % q.len()]);
                let l = abstand(a, e);
                if l > 48.0 {
                    let d = einheit(minus(e, a));
                    let n = ((l / (1.3 * lang)) as i32).max(1);
                    for j in 0..n {
                        let je = (l - 16.0) / n as f32 - 10.0;
                        if je > 24.0 {
                            let m = hin(a, d, 8.0 + (j as f32 + 0.5) * (l - 16.0) / n as f32);
                            baue(bau, hin(m, aussen(d), 0.5 * tief), aussen(d), je);
                        }
                    }
                }
            }
            if let Some(q) = gleich_einruecken(&f.p, 40.0) && inhalt(&q) > 2500.0 {
                u = k.u;
                riegel(bau, &q, u, 1.3 * abst, lang, tief, &mut baue);
            }
        }
    } else {
        // (the first bar a little way from the street, the rest behind it)
        riegel(bau, &f.p, u, abst, lang, tief, &mut baue);
    }
    // ---- trees, a playground, bins
    let m = super::stadt::innenpunkt(&f.p);
    if !bau.im_haus(m, 7.0) && bau.ja(0.45) {
        bau.grund(eckig(m, k.u, 14.0, 11.0).to_vec(), Grund::Spielplatz);
        bau.ding(hin(m, k.u, 8.0), k.u, Dingart::Bank);
    }
    // ---- between the bars: a car park by the street, greens with washing lines, playgrounds, garages at the edge
    let mut raum = super::hofraum::Raum::neu(bau, &f.p, u, 2.0, 2.6, 1.0);
    super::hofraum::fuellen(bau, &f.p, u, super::hofraum::Sitte::Siedlung, &mut raum);
    bau.baeume_in(&f.p, if platte { 16.0 } else { 22.0 }, 1);
}

fn hochhausblock(bau: &mut Bau, b: &Baublock) {
    let Some(f) = baufeld(&b.b) else { return };
    bau.grund(f.p.clone(), Grund::Rasen);
    let k = kasten(&f.p);
    let abst = bau.z(66.0, 88.0);
    let g0 = bau.z(10.0, 20.0);
    let mut etwas = 0;
    riegel(bau, &f.p, k.u, abst, 58.0, 30.0, &mut |bau, o, h, _| {
        let g = (g0 + bau.z(-3.0, 3.5)) as u8;
        let o = hin(o, h, bau.z(-6.0, 6.0));
        let x = hochhaus(&mut bau.rng, o, h, g);
        if bau.stelle(&f.p, Hausart::Hochhaus, &x, 0, 4.0, 14.0) {
            etwas += 1;
            let q = eckig(x.ort(if etwas & 1 == 0 { 34.0 } else { -34.0 }, 8.0), x.u(), 22.0, 30.0);
            if q.iter().all(|p| drin(&f.p, *p)) && !bau.im_haus(mi(q[0], q[2], 0.5), 9.0) {
                parkplatz(bau, q.to_vec(), 0.55);
            }
        }
    });
    if etwas == 0 {
        zeilenblock(bau, b, true);
        return;
    }
    bau.baeume_in(&f.p, 34.0, 1);
}

/// works yards and halls side by side
fn gewerbeblock(bau: &mut Bau, b: &Baublock) {
    let Some(f) = baufeld(&b.b) else { return };
    bau.grund(f.p.clone(), Grund::Brache);
    let z = f.parzellen(&Regel { breit: (36.0, 82.0), tief: 92.0, mindest: 26.0, eck: None, ueber: 5.0 }, &an_strassen, &mut bau.rng);
    for p in &z {
        use super::betrieb::Gewerk;
        let art = bau.einer(&[Gewerk::Handwerk, Gewerk::Handwerk, Gewerk::Spedition, Gewerk::Spedition, Gewerk::Fabrik, Gewerk::Fabrik, Gewerk::Bauhof, Gewerk::Handel, Gewerk::Handel, Gewerk::Holz, Gewerk::Schrott]);
        let g = match art { Gewerk::Schrott | Gewerk::Holz => Grund::Lagerplatz, Gewerk::Bauhof => bau.einer(&[Grund::Kies, Grund::Beton]), Gewerk::Spedition | Gewerk::Fabrik => bau.einer(&[Grund::Asphalt, Grund::Asphalt, Grund::Beton]), _ => bau.einer(&[Grund::Asphalt, Grund::Verbund, Grund::Verbund]) };
        bau.grund(p.e.to_vec(), g);
        if rang(p.typ) <= 2 && bau.ja(0.09) && super::anlagen::tankstelle(bau, p) {
            continue;
        }
        if p.breit > 40.0 && p.tief > 38.0 && bau.ja(0.10) && super::anlagen::autohaus(bau, p) {
            continue;
        }
        // (deep enough for a row of cars and the way to it, or a strip of green alone)
        let mit_autos = p.tief > 44.0 && bau.ja(0.7);
        let vor = if mit_autos { bau.z(14.4, 17.0) } else { bau.z(5.0, 8.0) };
        let eng = p.breit_in(vor + 10.0).min(p.breit);
        let (br, ti) = ((eng - 9.0) * bau.z(0.62, 1.0), (p.tief - vor - 5.0) * bau.z(0.5, 0.98));
        let mut da = false;
        if br > 12.0 && ti > 12.0 {
            let r = if art == Gewerk::Handel && bau.ja(0.6) || bau.ja(0.08) { let g = 2 + bau.wurf(4) as u8; kontor(&mut bau.rng, p.haus_ort(0.0, vor, ti), p.hin, br.min(46.0), ti.min(40.0), g) } else { gewerbehalle(&mut bau.rng, p.haus_ort(bau_schub(eng, br), vor, ti), p.hin, br, ti) };
            let art = match art { Gewerk::Spedition => Hausart::Lager, Gewerk::Handwerk | Gewerk::Holz => Hausart::Werkstatt, Gewerk::Handel => Hausart::Laden, _ => Hausart::Halle };
            da = bau.stelle(&p.e, art, &r, 0, 3.0, 3.0) || bau.stelle(&p.e, art, &Riss { t: r.t[..1].to_vec(), ..r }, 0, 2.0, 2.0);
        }
        if !da && p.breit > 24.0 {
            // (a smaller one)
            let r = gewerbehalle(&mut bau.rng, p.haus_ort(0.0, 5.0, 0.5 * p.tief), p.hin, 0.5 * p.breit, (0.5 * p.tief).max(12.0));
            bau.stelle(&p.e, Hausart::Halle, &r, 0, 2.0, 2.0);
        }
        // ---- before it cars in their bays, a strip of green at the street; at its side and behind it what is stored
        bau.grund(Bau::stueck_von(p, 0.0, 1.8, 0.0), Grund::Rasen);
        let tor = if bau.ja(0.5) { 0.3f32 } else { -0.3 };
        bau.grund(super::hof::flecken(p, tor * p.breit - 3.2, tor * p.breit + 3.2, 0.0, 2.2), Grund::Asphalt);
        for s in [-1.0f32, 1.0] {
            let (a, b) = if s * tor > 0.0 { (0.0, tor.abs() * p.breit - 4.0) } else { (0.0, 0.46 * p.breit) };
            if b - a < 5.0 {
                continue;
            }
            if mit_autos {
                // (their backs to the green at the street, the way to them before the hall)
                let q = [p.ort(s * a, 2.2), p.ort(s * b, 2.2), p.ort(s * b, 13.4), p.ort(s * a, 13.4)];
                let m = mi(q[0], q[2], 0.5);
                super::parken::anlegen(bau, &p.e, m, p.u(), 0.5 * (b - a), 5.6, p.ort(s * 0.5 * (a + b), 40.0), 0.55, super::parken::Wozu::Hof);
            } else {
                bau.grund(richtig(alloc::vec![p.ort(s * a, 1.6), p.ort(s * b, 1.6), p.ort(s * b, vor - 1.6), p.ort(s * a, vor - 1.6)]), Grund::Rasen);
                for i in 0..((b - a) / 7.0) as i32 {
                    bau.irgendein_baum(p.ort(s * (a + 3.5 + 7.0 * i as f32), 0.5 * vor), 1);
                }
            }
        }
        let mut raum = super::hofraum::Raum::neu(bau, &p.e, p.u(), 1.0, 2.2, 1.0);
        raum.nimm_vieleck(&Bau::stueck_von(p, 0.0, vor, -1.0));
        super::betrieb::fuellen(bau, &p.e, p.u(), art, &mut raum);
        if bau.ja(0.7) {
            bau.zaun(alloc::vec![p.e[1], p.e[2], p.e[3], p.e[0]], Zaunart::Maschen, 2.0);
        }
        if bau.ja(0.4) {
            let q = p.ort(bau.z(-0.48, 0.48) * p.breit, 1.2);
            bau.irgendein_baum(q, 1);
        }
    }
}

// ---- the quarters only some towns have (gesicht.rs)

/// a block whose corners at two streets are cut: a small square opens at every crossing
fn abgekantet(bau: &mut Bau, b: &Baublock, weit: f32) -> Baublock {
    let mut q = b.b.clone();
    q.putzen();
    let n = q.p.len();
    let (mut p, mut k) = (Vec::with_capacity(n + 4), Vec::with_capacity(n + 4));
    for i in 0..n {
        let (vor, nach) = ((i + n - 1) % n, (i + 1) % n);
        let (a, e) = (minus(q.p[i], q.p[vor]), minus(q.p[nach], q.p[i]));
        let ecke = skalar(einheit(a), einheit(e)).abs() < 0.55 && kreuz(a, e) > 0.0 && laenge(a) > 4.0 * weit && laenge(e) > 4.0 * weit && q.k[vor] < KEINE && q.k[i] < KEINE;
        if ecke {
            let (x, y) = (hin(q.p[i], einheit(a), -weit), hin(q.p[i], einheit(e), weit));
            bau.grund(alloc::vec![x, q.p[i], y], Grund::Pflaster);
            p.push(x);
            k.push(if rang(q.k[vor]) <= rang(q.k[i]) { q.k[vor] } else { q.k[i] });
            p.push(y);
            k.push(q.k[i]);
        } else {
            p.push(q.p[i]);
            k.push(q.k[i]);
        }
    }
    Baublock { b: Block { p, k }, ..b.clone() }
}

/// a block of offices: closed at one height round a yard; near the middle a tower on a broad base takes all of it, or two
fn cityblock(bau: &mut Bau, b: &Baublock) {
    let Some(f) = baufeld(&b.b) else { return };
    let c = bau.c;
    let k = kasten(&f.p);
    let d = laenge(k.m) / c.kern.max(100.0);
    bau.grund(f.p.clone(), Grund::Pflaster);
    // (they stand together, some streets of them)
    let dicht = 0.85 - 0.62 * smooth(0.25, 1.05, d) + 0.5 * crate::noise::grad(k.m.0 / 260.0, k.m.1 / 260.0, c.salz ^ 0x77);
    if bau.ja(dicht.clamp(0.0, 0.8)) && k.kurz > 34.0 {
        let (nx, ny) = (((k.lang / 62.0) as i32).max(1), ((k.kurz / 74.0) as i32).max(1));
        let v = innen(k.u);
        let mut etwas = false;
        for i in 0..nx * ny {
            let (l, t) = (k.lang / nx as f32, k.kurz / ny as f32);
            let m = hin(hin(k.m, k.u, ((i % nx) as f32 + 0.5) * l - 0.5 * k.lang), v, ((i / nx) as f32 + 0.5) * t - 0.5 * k.kurz);
            let hoch = (15.0 + 22.0 * (1.0 - smooth(0.1, 0.9, d)) * bau.z(0.35, 1.0) + bau.z(0.0, 6.0)) as u8;
            // (every other one is no tower as often as not)
            let hoch = if i % 2 == 1 && bau.ja(0.5) { 6 + bau.wurf(4) as u8 } else { hoch };
            for g in [0.94f32, 0.8, 0.66, 0.5] {
                let (br, ti) = ((l - 6.0) * g, ((t - 5.0) * g).min(64.0));
                if br < 26.0 || ti < 26.0 {
                    break;
                }
                let mut x = turmhaus(&mut bau.rng, br, ti, hin(m, v, -0.5 * ti), mal(v, -1.0), hoch);
                super::anlagen::mittig(&mut x, m);
                let reihe = bau.neue_reihe();
                if bau.stelle(&f.p, Hausart::Buero, &x, reihe, 1.0, 1.0) {
                    etwas = true;
                    break;
                }
            }
        }
        if etwas {
            super::vorplatz::ausstatten(bau, &f.p, k.u, true);
            return;
        }
    }
    let g = c.g.map_or((5, 7), |g| g.alt);
    let g = g.0 + (c.salz >> 5) as u8 % (g.1 - g.0 + 1);
    let z = f.parzellen(&Regel { breit: (24.0, 46.0), tief: 44.0, mindest: 11.0, eck: Some((24.0, 17.0)), ueber: 5.0 }, &an_strassen, &mut bau.rng);
    let reihe = bau.neue_reihe();
    for p in &z {
        let laden = bau.ja(laden_chance(p.typ).max(0.5));
        let art = if laden && bau.ja(0.4) { Hausart::Laden } else { Hausart::Buero };
        let weiter = (if p.nr == 0 && !p.ecke[0] { 3.5 } else { 1.6 }, if p.nr + 1 == p.von && !p.ecke[1] { 3.5 } else { 1.6 });
        let Some(s) = bau.einpassen(p.e[0], p.e[1], 0.0, (p.tief - 0.2).min(16.5), (9.0, 8.0), weiter) else { continue };
        let mut x = buerohaus(&c, &mut bau.rng, s.breit, s.tief, p.tief - s.vor - 0.2, s.o, s.hin, g, laden);
        bau.stutzen(&mut x, reihe);
        in_die_reihe(bau, art, &mut x, reihe);
    }
    let mut raum = super::hofraum::Raum::neu(bau, &f.p, k.u, 1.0, 1.6, 1.0);
    super::hofraum::fuellen(bau, &f.p, k.u, super::hofraum::Sitte::Dicht, &mut raum);
}

/// slabs in the green, every one of the town along the same line and as high as the next; here and there a tower, a low row of shops
fn riegelblock(bau: &mut Bau, b: &Baublock) {
    let Some(f) = baufeld(&b.b) else { return };
    bau.grund(f.p.clone(), Grund::Rasen);
    let c = bau.c;
    let mut r = Rng::new((b.zelle as u64) << 20 ^ c.salz as u64 ^ 5);
    let geschosse = if c.gross { [5u8, 5, 9][(r.next_u64() >> 9) as usize % 3] } else { 4 + ((c.salz >> 7) & 1) as u8 };
    let tief = 11.5;
    let abst = tief + geschosse as f32 * 2.8 * 1.45 + 6.0;
    let lang = if geschosse > 5 { 96.0 } else { 66.0 };
    // (its long side to the south-west)
    let u = innen(c.achse);
    let p = f.p.clone();
    riegel(bau, &p, u, abst, lang, tief, &mut |bau, o, h, l| {
        let l = ((l / 11.0) as i32).max(2) as f32 * 11.0;
        let x = zeile(&c, &mut bau.rng, o, h, l.min(1.25 * lang), tief, geschosse, true);
        if bau.stelle(&p, if geschosse > 5 { Hausart::Plattenbau } else { Hausart::Zeile }, &x, 0, 2.0, 5.0) {
            let (a, e) = (x.ort(-0.5 * l - 2.0, -4.0), x.ort(0.5 * l + 2.0, -4.0));
            if drin(&p, a) && drin(&p, e) {
                bau.b.gassen.push(Gasse::weg(alloc::vec![a, e], 1.0, Belag::Platten, Gassenart::Fussweg));
                bau.gassen_typ.push(FUSS);
            }
        }
    });
    let mut raum = super::hofraum::Raum::neu(bau, &f.p, u, 2.0, 2.6, 1.0);
    super::hofraum::fuellen(bau, &f.p, u, super::hofraum::Sitte::Siedlung, &mut raum);
    bau.baeume_in(&f.p, 20.0, 1);
}

/// rows of small houses one behind the other, the first and the last with their doors on the pavement; between them narrow yards and a path
fn arbeiterblock(bau: &mut Bau, b: &Baublock) {
    let Some(f) = baufeld(&b.b) else { return };
    let mut r = Rng::new((b.zelle as u64) << 20 ^ bau.c.salz as u64 ^ 9);
    let (je, tief, g) = (r.range_f32(5.3, 6.1), 8.6, if r.chance(0.86) { 2 } else { 3 });
    let gaerten = r.chance(0.6);
    bau.grund(f.p.clone(), Grund::Garten);
    let mut vergeben: Vec<Vec<P>> = Vec::new();
    let c = bau.c;
    let k = kasten(&f.p);
    let v = innen(k.u);
    let wand = c.wand(1, &mut r);
    // (an even number of rows, back to back by twos)
    let platz = k.kurz - tief - 1.2;
    let zahl = (((platz / 23.0) as i32 + 1) / 2 * 2).max(if platz > 20.0 { 2 } else { 1 });
    let abst = if zahl > 1 { platz / (zahl - 1) as f32 } else { 0.0 };
    let lang = 8.0 * je;
    for i in 0..zahl {
        let y = -0.5 * platz + i as f32 * abst;
        let h = if i % 2 == 0 { mal(v, -1.0) } else { v };
        // (where the row lies inside the block with both its sides)
        let l = [-0.5f32, 0.5].map(|s| hin(hin(k.m, v, y), k.u, s * k.lang));
        for t in super::plan::teile_wo(&l, 4.0, &|q| [-0.5f32, 0.5].iter().all(|s| drin(&f.p, hin(q, v, s * (tief + 0.4))))) {
            let ganz = bogenmass(&t) - 1.4;
            let n = ((ganz + 6.0) / (lang + 6.0)).max(1.0) as i32;
            let stueck = (ganz - 6.0 * (n - 1) as f32) / n as f32;
            for j in 0..n {
                let m = hin(t[0], k.u, 0.7 + (j as f32 + 0.5) * stueck + 6.0 * j as f32);
                for q in [1.0f32, 0.8, 0.6, 0.4] {
                    let haeuser = (stueck * q / je) as usize;
                    if haeuser < 2 {
                        break;
                    }
                    let mut x = arbeiterzeile(&c, &mut bau.rng, hin(m, h, 0.5 * tief), h, haeuser, (stueck * q / haeuser as f32).min(1.15 * je), tief, g);
                    if let Some((f, k)) = wand {
                        x.t.iter_mut().for_each(|t| (t.fassade, t.farbe) = (f, k));
                    }
                    let reihe = bau.neue_reihe();
                    if bau.haus(Hausart::Reihenhaus, &x.t, reihe, 0.0, 1.0) {
                        break;
                    }
                }
            }
            // (a path before the doors of the inner rows, walls between the yards)
            if i % 2 == 1 && i + 1 < zahl {
                let w = hin(k.m, v, y + 0.5 * abst);
                for t in super::plan::teile_wo(&[hin(w, k.u, -0.5 * k.lang), hin(w, k.u, 0.5 * k.lang)], 4.0, &|q| drin(&f.p, q)) {
                    let (a, e) = (t[0], t[t.len() - 1]);
                    wohnweg(bau, &f.p, a, e, (abst - tief - 0.4).min(24.0));
                    vergeben.push(eckig(mi(a, e, 0.5), k.u, abstand(a, e), (abst - tief - 0.4).min(24.0)).to_vec());
                }
            }
            // (behind every two houses their plot: beds, a lawn, a paved yard)
            if i % 2 == 0 && i + 1 < zahl {
                let gt = (0.5 * (abst - tief) - 0.5).min(11.0);
                let n = ((t_lang(&t) - 1.0) / (2.0 * je)) as i32;
                for j in 0..n {
                    let x = (j as f32 + 0.5 - 0.5 * n as f32) * 2.0 * je;
                    for s in [1.0f32, -1.0] {
                        let m = hin(hin(mi(t[0], t[t.len() - 1], 0.5), k.u, x), v, if s > 0.0 { 0.5 * (tief + gt) + 0.3 } else { abst - 0.5 * (tief + gt) - 0.3 });
                        let q = eckig(m, k.u, 2.0 * je - 0.5, gt - 0.4);
                        if !q.iter().all(|e| drin(&f.p, *e)) || bau.im_haus(m, 1.0) {
                            continue;
                        }
                        let art = bau.einer(if gaerten { &[Grund::Nutzgarten, Grund::Nutzgarten, Grund::Rasen, Grund::Garten, Grund::Hof] } else { &[Grund::Rasen, Grund::Garten, Grund::Nutzgarten, Grund::Pflaster] });
                        if art != Grund::Garten {
                            bau.grund(q.to_vec(), art);
                        }
                        vergeben.push(q.to_vec());
                        if j % 2 == 1 {
                            let a = if gaerten { Zaunart::Latten } else { Zaunart::Hecke };
                            bau.zaun(vec![q[0], q[3]], a, 1.2);
                        }
                    }
                }
            }
            if i % 2 == 0 && i + 1 < zahl {
                let w = hin(k.m, v, y + 0.5 * abst);
                for t in super::plan::teile_wo(&[hin(w, k.u, -0.5 * k.lang), hin(w, k.u, 0.5 * k.lang)], 4.0, &|q| drin(&f.p, q) && !bau.im_haus(q, 1.0)) {
                    let art = bau.einer(&[Zaunart::Mauer, Zaunart::Latten, Zaunart::Hecke]);
                    bau.zaun(alloc::vec![t[0], t[t.len() - 1]], art, if art == Zaunart::Mauer { 1.7 } else { 1.3 });
                    let n = (bogenmass(&t) / 19.0) as i32;
                    for j in 0..n {
                        let q = hin(mi(t[0], t[t.len() - 1], (j as f32 + 0.5) / n as f32), v, if j % 2 == 0 { 3.0 } else { -3.0 });
                        let art = bau.einer(&[Dingart::Waescheleine, Dingart::Kompost, Dingart::Muelltonnen, Dingart::Waescheleine]);
                        if !bau.im_haus(q, 1.5) {
                            bau.ding(q, k.u, art);
                        }
                    }
                }
            }
        }
    }
    // ---- where no row runs: what else a block needs
    let mut raum = super::hofraum::Raum::neu(bau, &f.p, k.u, 1.0, 1.6, 1.0);
    for q in &vergeben {
        raum.nimm_vieleck(q);
    }
    super::hofraum::fuellen(bau, &f.p, k.u, super::hofraum::Sitte::Siedlung, &mut raum);
    bau.baeume_in(&f.p, 5.0, 0);
}

fn t_lang(t: &[P]) -> f32 {
    abstand(t[0], t[t.len() - 1])
}

/// between two rows of houses that look at each other: a lane of cobbles, gardens a few steps deep before the doors with a path to each; where there is
/// room bays beside the lane, trees between them
fn wohnweg(bau: &mut Bau, p: &[P], a: P, e: P, breit: f32) {
    let l = abstand(a, e);
    let (u, m) = (einheit(minus(e, a)), mi(a, e, 0.5));
    let v = innen(u);
    let ort = |x: f32, y: f32| hin(hin(m, u, x), v, y);
    bau.grund(eckig(m, u, l, breit).to_vec(), Grund::Garten);
    let platz = breit > 15.0;
    // (the lane keeps to one side where cars stand on the other)
    let (y0, y1) = if platz { (-0.5 * breit + 3.4, -0.5 * breit + 8.0) } else { (-1.9, 1.9) };
    bau.grund(vec![ort(-0.5 * l, y0), ort(0.5 * l, y0), ort(0.5 * l, y1), ort(-0.5 * l, y1)], Grund::Pflaster);
    let art = bau.einer(&[Baumart::Linde, Baumart::Ahorn, Baumart::Esche]);
    let n = ((l - 6.0) / 17.5) as i32;
    for i in 0..n {
        let x = (i as f32 + 0.5 - 0.5 * n as f32) * 17.5;
        let q = ort(x - 7.2, y1 + 2.4);
        let h = bau.z(8.0, 13.0);
        bau.baum(q, h, art);
        bau.ding(ort(x - 5.6, y0 - 0.7), v, if i % 2 == 0 { Dingart::Laterne } else { Dingart::Muelltonnen });
        if platz && y1 + 5.4 < 0.5 * breit {
            super::parken::anlegen(bau, p, ort(x + 1.0, y1 + 2.5), u, 5.1, 2.6, ort(x + 1.0, y0), 0.6, super::parken::Wozu::Hof);
        }
        let was = bau.einer(&[Dingart::Teppichstange, Dingart::Bank, Dingart::Fahrraeder, Dingart::Bank]);
        bau.ding(ort(x + 7.6, y1 + 1.4), v, was);
    }
    // (to the doors)
    let n = (l / 11.5) as i32;
    for i in 0..n {
        let x = (i as f32 + 0.5 - 0.5 * n as f32) * 11.5;
        for (y, z) in [(y0, -0.5 * breit), (y1, 0.5 * breit)] {
            if !(platz && y == y1) {
                bau.grund(richtig(vec![ort(x - 0.7, y), ort(x + 0.7, y), ort(x + 0.7, z), ort(x - 0.7, z)]), Grund::Platten);
            }
        }
    }
}

/// tall brick warehouses in closed rows, cobbles and goods between them
fn speicherblock(bau: &mut Bau, b: &Baublock) {
    let Some(f) = baufeld(&b.b) else { return };
    bau.grund(f.p.clone(), Grund::Pflaster);
    let c = bau.c;
    let g = if c.gross { 6 } else { 4 } + bau.wurf(2) as u8;
    let z = f.parzellen(&Regel { breit: (13.0, 19.0), tief: 31.0, mindest: 12.0, eck: Some((18.0, 18.0)), ueber: 5.0 }, &an_strassen, &mut bau.rng);
    let reihe = bau.neue_reihe();
    for p in &z {
        let Some(s) = bau.einpassen(p.e[0], p.e[1], 0.0, (p.tief - 0.2).min(30.0), (7.0, 11.0), (1.6, 1.6)) else { continue };
        let mut x = speicher(&c, &mut bau.rng, s.breit, s.tief, s.o, s.hin, g);
        in_die_reihe(bau, Hausart::Hafenspeicher, &mut x, reihe);
    }
    super::betrieb::hof(bau, &f.p, kasten(&f.p).u, super::betrieb::Gewerk::Hafen);
}

/// great hotels along the avenue, a park behind them
fn hotelblock(bau: &mut Bau, b: &Baublock) {
    let Some(f) = baufeld(&b.b) else { return };
    let c = bau.c;
    let g = c.g.map_or(4, |g| g.block.1);
    let z = f.parzellen(&Regel { breit: (56.0, 86.0), tief: 62.0, mindest: 30.0, eck: None, ueber: 5.0 }, &an_strassen, &mut bau.rng);
    let reihe = bau.neue_reihe();
    let mut da: Vec<(Hausart, Riss)> = Vec::new();
    for p in &z {
        let g = g - u8::from(bau.ja(0.3));
        let vor = 9.0f32.min(0.25 * p.tief);
        for k in [0.82f32, 0.68, 0.54, 0.42] {
            let br = p.breit.min(p.breit_in(vor + 16.0)) * k;
            if br < 22.0 {
                break;
            }
            let x = hotel(&c, &mut bau.rng, br, p.haus_ort(0.0, vor, 16.0), p.hin, g);
            if x.t.iter().all(|t| bau.platz(&Bau::kiste(t, reihe), 1.0, 7.0)) && in_polygon(&f.p, &x) {
                da.push((Hausart::Hotel, x));
                break;
            }
        }
    }
    super::anlagen::park(bau, &f.p, false);
    for (a, x) in da {
        let reihe = bau.neue_reihe();
        if bau.haus(a, &x.t, reihe, 1.0, 3.0) {
            // (flower beds and flags before it)
            let l = 0.5 * x.t[0].breit;
            bau.grund(eckig(x.ort(0.0, -4.2), x.u(), 1.6 * l, 6.0).to_vec(), Grund::Kies);
            for s in [-0.55f32, 0.55] {
                bau.grund(eckig(x.ort(s * l, -4.2), x.u(), 0.5 * l, 2.6).to_vec(), Grund::Garten);
                bau.ding(x.ort(s * l, -1.0), x.hin, Dingart::Blumenkuebel);
                bau.ding(x.ort(0.35 * s * l, -5.0), x.hin, Dingart::Sonnenschirm);
            }
        }
    }
}

/// colleges side by side, each round its own lawn
fn kollegblock(bau: &mut Bau, b: &Baublock) {
    let Some(f) = baufeld(&b.b) else { return };
    let c = bau.c;
    let k = kasten(&f.p);
    bau.grund(f.p.clone(), Grund::Rasen);
    let g = c.g.map_or(3, |g| g.alt.1);
    let zahl = ((k.lang / 66.0 + 0.5) as i32).max(1);
    let v = innen(k.u);
    // (its gate to the better street)
    let vorn = |s: f32| f.seiten.iter().filter(|q| q.typ < KEINE && skalar(aussen(einheit(minus(q.p[q.p.len() - 1], q.p[0]))), mal(v, s)) > 0.7).map(|q| q.lang - 40.0 * rang(q.typ) as f32).fold(-1.0e4f32, f32::max);
    let h = if vorn(1.0) > vorn(-1.0) { v } else { mal(v, -1.0) };
    for i in 0..zahl {
        let l = k.lang / zahl as f32;
        let m = hin(k.m, k.u, (i as f32 + 0.5) * l - 0.5 * k.lang);
        for q in [0.96f32, 0.86, 0.75, 0.63, 0.52] {
            let (br, ti) = ((l - 5.0) * q, (k.kurz - 2.0) * q);
            if br < 30.0 || ti < 30.0 {
                break;
            }
            let mut x = kolleg(&c, &mut bau.rng, br, ti.min(1.25 * br), m, h, g);
            super::anlagen::mittig(&mut x, m);
            let reihe = bau.neue_reihe();
            if bau.stelle(&f.p, Hausart::Universitaet, &x, reihe, 0.6, 2.0) {
                // (the court: a lawn between walks, a well)
                let innen_m = x.ort(0.0, 0.5 * ti.min(1.25 * br));
                bau.grund(eckig(innen_m, x.u(), br - 19.0, ti.min(1.25 * br) - 19.0).to_vec(), Grund::Kies);
                bau.grund(eckig(innen_m, x.u(), br - 26.0, ti.min(1.25 * br) - 26.0).to_vec(), Grund::Rasen);
                bau.ding(innen_m, h, Dingart::Brunnen);
                break;
            }
        }
    }
    bau.baeume_in(&f.p, 26.0, 2);
}

fn bau_schub(eng: f32, br: f32) -> f32 {
    0.25 * (eng - br - 6.0).max(0.0)
}

/// a village's field for games, a hut beside it
pub fn spielwiese(bau: &mut Bau, p: &[P], h: P, u: P) {
    let k = kasten(p);
    bau.grund(p.to_vec(), Grund::Wiese);
    let q = eckig(hin(k.m, h, -5.0), k.u, 0.86 * k.lang, 0.76 * k.kurz);
    bau.grund(q.to_vec(), Grund::Sportplatz);
    bau.belegen(super::bau::Kiste { m: hin(k.m, h, -5.0), u: k.u, a: 0.43 * k.lang, b: 0.38 * k.kurz, reihe: 0 });
    let kl = Kleid { fassade: Fassade::Putz, farbe: 3, dach: Dachform::Sattel, dachfarbe: 3, hoch: 2.8, steil: 0.5, merkmale: merkmal::TUER };
    let mut x = Riss::neu(hin(hin(k.m, h, 0.5 * k.kurz - 1.0), u, 0.2 * k.lang), h, kl);
    x.fluegel((-8.0, 8.0), (0.0, 0.12 * k.kurz), 1);
    bau.stelle(p, Hausart::Gasthof, &x, 0, 0.0, 0.5);
    bau.baeume_in(p, 30.0, 1);
}

pub fn fuellen(bau: &mut Bau, b: &Baublock) {
    use Viertel::*;
    let gross = bau.c.gross;
    let gleich = bau.c.gleich();
    let (hoch_alt, hoch_block) = bau.c.g.map_or(((2, 3), (2, 3)), |g| (g.alt, g.block));
    let zelle = Rng::new((b.zelle as u64) << 24 ^ (bau.c.salz as u64) << 1);
    let mut r = zelle.clone();
    match b.v {
        Altstadt if bau.c.typ == Ortstyp::Wiederaufbau => {
            if bau.ja(0.62) {
                let g = if gross { (4, 6) } else { (3, 4) };
                randblock(bau, b, &Rand { regel: Regel { breit: (16.0, 30.0), tief: 38.0, mindest: 9.0, eck: Some((22.0, 13.0)), ueber: 5.0 }, geschosse: g, vor: 0.0, luecke: 0.08, gruen: 0.4, alt: false, gleich });
            } else {
                zeilenblock(bau, b, false);
            }
        }
        Altstadt => {
            let (breit, tief) = match bau.c.typ { Ortstyp::Marktstrasse => ((8.0, 12.0), 62.0), _ if gleich => ((10.2, 15.8), 36.0), Ortstyp::Hafenstadt => ((6.6, 9.5), 36.0), _ => ((6.8, 12.5), 36.0) };
            randblock(bau, b, &Rand { regel: Regel { breit, tief, mindest: 6.5, eck: Some((10.5, 10.5)), ueber: 5.0 }, geschosse: hoch_alt, vor: 0.0, luecke: 0.035, gruen: 0.34, alt: true, gleich });
        }
        Vorstadt => {
            let g = if gross { (2, 3) } else { (2, hoch_alt.1.min(3)) };
            randblock(bau, b, &Rand { regel: Regel { breit: (9.0, 16.0), tief: 44.0, mindest: 8.0, eck: Some((13.0, 11.5)), ueber: 5.0 }, geschosse: g, vor: 0.0, luecke: 0.13, gruen: 0.72, alt: true, gleich });
        }
        Dorfkern => randblock(bau, b, &Rand { regel: Regel { breit: (10.6, 17.8), tief: 46.0, mindest: 10.0, eck: Some((14.0, 11.0)), ueber: 5.0 }, geschosse: (1, 2), vor: 0.0, luecke: 0.24, gruen: 0.8, alt: true, gleich: false }),
        Gruenderzeit => {
            let g = hoch_block;
            let vor = if r.chance(0.3) { r.range_f32(2.8, 4.6) } else { 0.0 };
            randblock(bau, b, &Rand { regel: Regel { breit: (13.0, 21.5), tief: 46.0, mindest: 9.5, eck: Some((16.0, 13.0)), ueber: 5.0 }, geschosse: g, vor, luecke: if gross { 0.03 } else { 0.09 }, gruen: r.range_f32(0.15, 0.6), alt: false, gleich });
        }
        Villen => {
            let x = Garten { regel: Regel { breit: (25.0, 40.0), tief: 54.0, mindest: 20.0, eck: None, ueber: 5.0 }, vor: (6.0, 12.0), baeume: 2.6, zaun: Zaunart::Mauer, garage: 0.4, leer: 0.03 };
            gartenblock(bau, b, &x, &mut |bau, p, vor, platz| {
                let c = bau.c;
                let g = (platz / 17.0).clamp(0.72, 1.12);
                Some((Hausart::Villa, villa(&c, &mut bau.rng, p.haus_ort(0.0, vor, 10.0), p.hin, g)))
            });
        }
        Kolonie | Gartenstadt => {
            // (every house of the estate from one drawing)
            let zahl = if r.chance(0.55) { 2usize } else { 4 };
            let je = r.range_f32(5.8, 7.4);
            let g = if b.v == Kolonie { 1 } else { 1 + (r.next_u64() >> 11 & 1) as u8 };
            let vor = r.range_f32(2.5, 5.5);
            let breit = zahl as f32 * je + r.range_f32(5.0, 8.5);
            let samen = r.next_u64();
            let x = Garten { regel: Regel { breit: (0.94 * breit, 1.08 * breit), tief: 44.0, mindest: 17.0, eck: None, ueber: 5.0 }, vor: (vor, vor + 0.4), baeume: 1.3, zaun: if b.v == Kolonie { Zaunart::Latten } else { Zaunart::Hecke }, garage: 0.0, leer: 0.02 };
            gartenblock(bau, b, &x, &mut |bau, p, vor, platz| {
                let c = bau.c;
                let mut s = Rng::new(samen);
                let n = if platz + 3.0 < zahl as f32 * je { zahl / 2 } else { zahl };
                Some((if n == 2 { Hausart::Doppelhaus } else { Hausart::Reihenhaus }, hausreihe(&c, &mut s, 2, p.haus_ort(0.0, vor, 10.0), p.hin, n.max(1), je, 8.6, g)))
            });
        }
        Reihen => {
            let zeit = if r.chance(0.5) { 7 } else { 9 };
            let je = r.range_f32(5.6, 7.2);
            let (g, tief) = (2 + u8::from(r.chance(0.2)), r.range_f32(9.0, 11.5));
            let x = Garten { regel: Regel { breit: (4.0 * je + 5.0, 7.0 * je + 5.0), tief: 36.0, mindest: 18.0, eck: None, ueber: 5.0 }, vor: (3.0, 6.0), baeume: 0.8, zaun: Zaunart::Hecke, garage: 0.0, leer: 0.0 };
            gartenblock(bau, b, &x, &mut |bau, p, vor, platz| {
                let c = bau.c;
                let n = ((platz + 2.0) / je) as usize;
                if n < 2 {
                    return None;
                }
                Some((Hausart::Reihenhaus, hausreihe(&c, &mut bau.rng, zeit, p.haus_ort(0.0, vor, 10.0), p.hin, n.min(8), je, tief, g)))
            });
        }
        Eigen20 | Eigen50 | Eigen70 | Eigen90 => {
            let (zeit, breit, tief, vor) = match b.v { Eigen20 => (2, (17.0, 25.0), 46.0, (3.5, 6.0)), Eigen50 => (5, (17.0, 23.0), 44.0, (4.0, 7.0)), Eigen70 => (7, (19.0, 28.0), 42.0, (4.5, 8.0)), _ => (9, (15.5, 22.0), 36.0, (3.0, 5.5)) };
            let gleich = b.v == Eigen50 && r.chance(0.4);
            let samen = r.next_u64();
            let x = Garten { regel: Regel { breit, tief, mindest: 17.0, eck: None, ueber: 5.0 }, vor, baeume: if zeit == 9 { 0.7 } else { 1.6 }, zaun: bau.einer(&[Zaunart::Latten, Zaunart::Hecke, Zaunart::Maschen]), garage: match zeit { 2 => 0.4, 5 => 0.6, _ => 0.85 }, leer: if zeit == 9 { 0.06 } else { 0.03 } };
            gartenblock(bau, b, &x, &mut |bau, p, vor, platz| {
                let c = bau.c;
                if platz > 13.5 && bau.ja(0.16) && !gleich {
                    return Some((Hausart::Doppelhaus, hausreihe(&c, &mut bau.rng, zeit, p.haus_ort(0.0, vor, 10.0), p.hin, 2, 6.6, 10.0, if zeit == 2 { 2 } else { 1 })));
                }
                if gleich {
                    let mut s = Rng::new(samen);
                    return Some((Hausart::Wohnhaus, eigenheim(&c, &mut s, zeit, p.haus_ort(0.0, vor, 10.0), p.hin, platz)));
                }
                Some((Hausart::Wohnhaus, eigenheim(&c, &mut bau.rng, zeit, p.haus_ort(0.0, vor, 10.0), p.hin, platz)))
            });
        }
        Block => {
            // (closed all round, one height, one line of eaves; a green yard)
            let ecke = if bau.c.typ == Ortstyp::Blockstadt { 15.0 } else { 0.0 };
            let b = if ecke > 0.0 { &abgekantet(bau, b, ecke) } else { b };
            let vor = if !gross && bau.zelle_ja(b.zelle, 0.3) { 3.5 } else { 0.0 };
            randblock(bau, b, &Rand { regel: Regel { breit: (13.5, 21.5), tief: 46.0, mindest: 9.5, eck: if ecke > 0.0 { None } else { Some((16.0, 13.0)) }, ueber: 5.0 }, geschosse: hoch_block, vor, luecke: 0.012, gruen: 0.75, alt: false, gleich: true });
        }
        City => cityblock(bau, b),
        Riegel => riegelblock(bau, b),
        Arbeiter => {
            // (rows need room to run: an odd corner is built up along its streets)
            let k = kasten(&b.b.p);
            if inhalt(&b.b.p) > 0.66 * k.lang * k.kurz && k.kurz > 34.0 { arbeiterblock(bau, b) } else { randblock(bau, b, &Rand { regel: Regel { breit: (10.0, 16.0), tief: 36.0, mindest: 8.0, eck: Some((13.0, 11.5)), ueber: 5.0 }, geschosse: (2, 3), vor: 0.0, luecke: 0.04, gruen: 0.6, alt: false, gleich: false }) }
        }
        Speicher => speicherblock(bau, b),
        Hotels => hotelblock(bau, b),
        Hoefe => kollegblock(bau, b),
        Zeilen => zeilenblock(bau, b, false),
        Platten => zeilenblock(bau, b, true),
        Hochhaus => hochhausblock(bau, b),
        Gewerbe => gewerbeblock(bau, b),
        _ => super::anlagen::block(bau, b),
    }
}

/// everything on its block
pub fn bebauen(bau: &mut Bau, plan: &Plan, bloecke: &mut [Baublock]) {
    super::anlagen::verteilen(bau, plan, bloecke);
    let graben = super::strassenbild::graben(bau, plan);
    // (a site the plan laid out is whole, even if a line of the plan has touched it)
    use super::plan::Marke as M;
    for (p, m, u) in &plan.marken {
        if let M::Werk | M::Zeche | M::Kaserne | M::Burg | M::Schloss = *m {
            let front = if *m == M::Kaserne { SAMMEL } else { GEWERBE };
            let k = if matches!(*m, M::Burg | M::Schloss) { alloc::vec![GRENZE; p.len()] } else { alloc::vec![front, GRENZE, GRENZE, GRENZE] };
            super::anlagen::fest(bau, plan, &Baublock { b: Block { p: p.clone(), k }, v: Viertel::Fest, zelle: 0, marke: Some((*m, *u)), anlage: None });
        }
    }
    let erste = bau.b.anlagen.len();
    for b in bloecke.iter() {
        bau.anlage(super::anlagen::anlagenart(b), b.b.p.clone());
    }
    let mut bahnhof = false;
    let unten = bau.b.flaechen.len();
    for b in bloecke.iter().filter(|b| b.v == Viertel::Fest) {
        match b.marke {
            Some((M::Werk | M::Zeche | M::Kaserne | M::Burg | M::Schloss, _)) => {}
            Some((M::Bahnhof, _)) if bahnhof => {}
            q => {
                bahnhof |= matches!(q, Some((M::Bahnhof, _)));
                super::anlagen::fest(bau, plan, b);
            }
        }
    }
    let schienen: Vec<Vec<P>> = plan.schienen.iter().map(|s| s.l.clone()).collect();
    for b in bloecke.iter().filter(|b| matches!(b.marke, Some((M::Gleis, _)))) {
        super::werke::gleisfeld(bau, &schienen, &b.b, unten);
    }
    for (nr, b) in bloecke.iter().enumerate().filter(|(_, b)| b.anlage.is_some() && b.v != Viertel::Fest) {
        let vor = bau.merken();
        super::anlagen::block(bau, b);
        if super::zweck::anders(bau, b, erste + nr, &vor) {
            continue;
        }
        // (a works that found no level ground for what it is there for is none: a green)
        if super::versorgung::ohne(&bau.b, bau.b.anlagen[erste + nr].art, &b.b.p) {
            // (with nothing of it left: a green's paths would run through its tanks)
            bau.zurueck(&vor);
            bau.b.anlagen[erste + nr].art = Anlagenart::Gruen;
            super::anlagen::wildes(bau, &b.b);
        }
    }
    for (nr, b) in bloecke.iter().enumerate().filter(|(_, b)| b.anlage.is_none() && b.v != Viertel::Fest) {
        // (what is mostly slope or shore stays green)
        if bau.boden.anteil(&b.b.p, 9.0) < 0.42 {
            super::zweck::hang(bau, b, erste + nr);
        } else {
            let vor = bau.merken();
            fuellen(bau, b);
            super::zweck::anders(bau, b, erste + nr, &vor);
        }
    }
    for p in graben {
        bau.grund(p, Grund::Teich);
    }
}
