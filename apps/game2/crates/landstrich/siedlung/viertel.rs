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
    let mut m = match v {
        Altstadt => {
            let g = if c.gross { 1.16 } else { 1.0 };
            let geplant = matches!(c.typ, Ortstyp::Planstadt | Ortstyp::Festungsstadt | Ortstyp::Residenz | Ortstyp::Werkstadt);
            if matches!(c.typ, Ortstyp::Wiederaufbau) {
                muster(125.0, 88.0, 0.4, 0.05, 0.6, 32.0, [GRUENDER, GRUENDER])
            } else if geplant {
                muster(86.0 * g, 62.0 * g, 0.12, 0.0, 0.95, 24.0, [if c.gross { GRUENDER } else { GASSE }, GASSE])
            } else {
                muster(88.0 * g, 50.0 * g, 0.95, 0.42, 0.25, 17.0, [GASSE, ENGE])
            }
        }
        Dorfkern => muster(95.0, 62.0, 0.9, 0.4, 0.3, 22.0, [DORFGASSE, DORFGASSE]),
        Vorstadt => muster(120.0, 74.0, 0.7, 0.25, 0.45, 26.0, [WOHN, GASSE]),
        Gruenderzeit => muster(rng.range_f32(118.0, 150.0), rng.range_f32(78.0, 98.0), 0.35, 0.10, 0.85, 34.0, [GRUENDER, GRUENDER]),
        Villen => muster(175.0, 104.0, 0.6, 0.30, 0.5, 40.0, [VILLA, VILLA]),
        Kolonie => muster(rng.range_f32(130.0, 170.0), 66.0, 0.2, if rng.chance(0.4) { 0.3 } else { 0.0 }, 0.75, 30.0, [WOHN, WOHN]),
        Gartenstadt => muster(150.0, 74.0, 0.5, 0.45, 0.4, 32.0, [WOHN, WOHN]),
        Zeilen => muster(205.0, 135.0, 0.45, 0.18, 0.5, 44.0, [WOHN, WOHN]),
        Platten => muster(290.0, 200.0, 0.4, 0.08, 0.5, 60.0, [SAMMEL, WOHN]),
        Hochhaus => muster(280.0, 210.0, 0.4, 0.15, 0.4, 60.0, [SAMMEL, WOHN]),
        Reihen => muster(145.0, 68.0, 0.35, 0.12, 0.5, 30.0, [WOHN, WOHN]),
        Eigen20 => muster(165.0, 78.0, 0.45, 0.15, 0.65, 32.0, [WOHN, WOHN]),
        Eigen50 => muster(175.0, 74.0, 0.35, 0.15, 0.6, 32.0, [WOHN, WOHN]),
        Eigen70 => muster(190.0, 80.0, 0.6, 0.5, 0.25, 34.0, [WOHN, WOHN]),
        Eigen90 => muster(150.0, 68.0, 0.6, 0.45, 0.3, 30.0, [WOHN, STICH]),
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
        m.fest = Some((u, if v == Altstadt { 4.0 } else { 1.4 * nah }));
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
    const GARTEN: [Baumart; 14] = [Apfel, Apfel, Birne, Kirsche, Kirsche, Birke, Fichte, Fichte, Ahorn, Strauch, Strauch, Hasel, Tanne, Eibe];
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
        let h = baumhoehe(&mut self.rng, a);
        self.baum(p, h, a)
    }

    /// trees in a polygon, `je_ha` of them
    pub fn baeume_in(&mut self, p: &[P], je_ha: f32, wo: u8) {
        let k = kasten(p);
        let v = innen(k.u);
        let n = (je_ha * k.lang * k.kurz / 10_000.0 + self.rng.next_f32()) as u32;
        for _ in 0..n {
            let q = hin(hin(k.m, k.u, (self.rng.next_f32() - 0.5) * k.lang), v, (self.rng.next_f32() - 0.5) * k.kurz);
            if drin(p, q) {
                self.irgendein_baum(q, wo);
            }
        }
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
}

fn laden_chance(typ: u16) -> f32 {
    match typ { MARKT | GESCHAEFT => 0.94, HAUPT => 0.72, ALLEE | RING => 0.35, SAMMEL | UFERSTR => 0.3, GRUENDER => 0.22, GASSE => 0.34, ENGE => 0.1, _ => 0.05 }
}

fn stadt_art(bau: &mut Bau, laden: bool, typ: u16) -> Hausart {
    if !laden {
        return Hausart::Stadthaus;
    }
    let w = bau.wurf(100);
    if matches!(typ, MARKT | GESCHAEFT | HAUPT) {
        match w { 0..=9 => Hausart::Gasthof, 10..=14 => Hausart::Bank, 15..=18 => Hausart::Hotel, 19..=20 => Hausart::Post, _ => Hausart::Laden }
    } else if w < 16 { Hausart::Gasthof } else { Hausart::Laden }
}

fn randblock(bau: &mut Bau, b: &Baublock, x: &Rand) {
    let Some(f) = baufeld(&b.b) else { return };
    let hof = if !x.alt && bau.ja(x.gruen) { Grund::Rasen } else { Grund::Hof };
    bau.grund(f.p.clone(), hof);
    let z = f.parzellen(&x.regel, &an_strassen, &mut bau.rng);
    let reihe = bau.neue_reihe();
    let block_g = bau.z(x.geschosse.0 as f32, x.geschosse.1 as f32 + 0.99) as i32;
    let mut frei: Vec<Parzelle> = Vec::new();
    for p in &z {
        if bau.ja(x.luecke) && !p.ecke[0] && !p.ecke[1] {
            frei.push(*p);
            continue;
        }
        let am_markt = matches!(p.typ, MARKT | GESCHAEFT | HAUPT);
        let g = (block_g + i32::from(am_markt) + bau.wurf(3) as i32 - 1).clamp(x.geschosse.0 as i32, x.geschosse.1 as i32 + i32::from(am_markt)) as u8;
        let laden = bau.ja(laden_chance(p.typ));
        let art = stadt_art(bau, laden, p.typ);
        let c = bau.c;
        let d0 = if p.ecke[0] || p.ecke[1] { 0.0 } else { x.vor };
        // (as wide as the plot is behind the front, too)
        let mut gebaut = false;
        for (k, schub) in [(1.0f32, 0.0f32), (0.8, 0.1), (0.8, -0.1), (0.62, 0.0), (0.5, 0.25), (0.5, -0.25)] {
            let voll = p.breit;
            let breit = voll * k;
            if breit < 4.6 {
                continue;
            }
            let o = p.haus_ort(schub * voll, d0, (if x.alt { 10.0f32 } else { 12.0 }).min(p.tief - d0));
            let tief = p.tief - d0 - 0.2;
            let r = if x.alt { altstadthaus(&c, &mut bau.rng, breit, tief, o, p.hin, g, laden) } else { mietshaus(&c, &mut bau.rng, breit, tief, o, p.hin, g, laden, p.ecke) };
            if bau.haus(art, &r.t, reihe, 0.0, 0.0) {
                gebaut = true;
                break;
            }
            // (the front wing alone)
            if bau.haus(art, &r.t[..1], reihe, 0.0, 0.0) {
                gebaut = true;
                break;
            }
        }
        if !gebaut {
            continue;
        }
        if x.vor > 1.0 && d0 > 1.0 {
            bau.grund(Bau::stueck_von(p, 0.0, d0, 0.0), Grund::Garten);
        }
        let hinter = d0 + 13.0;
        if p.tief > hinter + 7.0 {
            let garten = bau.ja(x.gruen);
            if garten {
                let g = if bau.ja(0.3) { Grund::Nutzgarten } else { Grund::Garten };
                bau.grund(Bau::stueck_von(p, hinter, p.tief, 0.0), g);
            }
            if p.tief > hinter + 13.0 && bau.ja(if x.alt { 0.4 } else { 0.34 }) {
                let (hb, ht) = (bau.z(4.0, 0.8 * p.breit.max(6.0)), bau.z(3.5, 7.0));
                let r = hofbau(&mut bau.rng, hb.min(0.9 * p.breit), ht, p.ort(0.0, p.tief - ht - 0.3), p.hin);
                let h = if bau.ja(0.5) { Hausart::Werkstatt } else { Hausart::Schuppen };
                bau.stelle(&f.p, h, &r, 0, 0.5, 0.6);
            }
            if bau.ja(if garten { 0.75 } else { 0.35 }) {
                let q = p.ort(bau.z(-0.3, 0.3) * p.breit, bau.z(hinter + 3.0, p.tief - 1.0));
                bau.irgendein_baum(q, u8::from(!garten));
            }
        }
    }
    // ---- gaps: a small yard with a tree, cars, a wall to the street
    for p in frei {
        let g = if bau.ja(0.5) { Grund::Parkplatz } else { Grund::Brache };
        bau.grund(p.e.to_vec(), g);
        if g == Grund::Parkplatz {
            for i in 0..((p.breit / 2.9) as i32).min(4) {
                if bau.ja(0.6) {
                    let q = p.ort((i as f32 + 0.5) * 2.8 - 0.5 * p.breit, 5.0);
                    bau.ding(q, p.hin, Dingart::Auto);
                }
            }
        } else {
            bau.irgendein_baum(p.ort(0.0, 0.4 * p.tief), 1);
            bau.zaun(alloc::vec![p.e[0], p.e[1]], Zaunart::Mauer, 1.8);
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
        let w = bau.wurf(10);
        bau.grund(p.e.to_vec(), match w { 0 | 1 => Grund::Nutzgarten, 2..=4 => Grund::Rasen, _ => Grund::Garten });
        if bau.ja(x.leer) {
            bau.baeume_in(&p.e, 60.0, 0);
            continue;
        }
        if matches!(p.typ, HAUPT | ALLEE | RING) && bau.ja(0.035) && super::anlagen::tankstelle(bau, p) {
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
            // (a small one for a plot that is no rectangle)
            bau.baeume_in(&p.e, 90.0, 0);
            continue;
        }
        let u = p.u();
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
        } else if bau.ja(0.35) {
            // (a shed at the back)
            let k = Kleid { fassade: Fassade::Holz, farbe: 4, dach: Dachform::Sattel, dachfarbe: 9, hoch: 2.2, steil: 0.7, merkmale: 0 };
            let s = if links { -0.5 } else { 0.5 };
            let mut g = Riss::neu(p.ort(s * (p.breit_in(p.tief - 3.0) - 4.4), p.tief - 4.2), p.hin, k);
            g.fluegel((-1.6, 1.6), (0.0, 2.6), 1);
            bau.stelle(&p.e, Hausart::Schuppen, &g, 0, 1.0, 1.0);
        }
        // ---- a fence to the street, hedges between the gardens
        if bau.ja(0.7) {
            let luecke = if garage { let s = if links { -0.5 * p.breit + 2.1 } else { 0.5 * p.breit - 2.1 }; Some((s - 1.8, s + 1.8)) } else { Some((-0.8, 0.8)) };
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
        if bau.ja(0.55) {
            let z_art = bau.einer(&[Zaunart::Hecke, Zaunart::Hecke, Zaunart::Maschen, Zaunart::Latten]);
            bau.zaun(alloc::vec![mi(p.e[1], p.e[2], 0.05), p.e[2]], z_art, 1.5);
        }
        let n = (x.baeume * p.breit * p.tief / 600.0 + bau.rng.next_f32()) as i32;
        for _ in 0..n {
            let d = if bau.ja(0.25) { bau.z(1.0, vor.max(1.5)) } else { bau.z(vor + 11.0, p.tief) };
            let q = p.ort(bau.z(-0.45, 0.45) * p.breit, d);
            if drin(&p.e, q) {
                bau.irgendein_baum(q, 0);
            }
        }
    }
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
    let k = kasten(&p);
    let v = innen(k.u);
    bau.grund(p.clone(), Grund::Parkplatz);
    let reihen = ((k.kurz / 8.2) as i32).max(1);
    let plaetze = (k.lang / 2.7) as i32;
    for r in 0..reihen {
        let y = ((r as f32 + 0.5) / reihen as f32 - 0.5) * k.kurz;
        for i in 0..plaetze {
            if bau.ja(voll) {
                let q = hin(hin(k.m, k.u, (i as f32 + 0.5) * 2.7 - 0.5 * k.lang), v, y);
                if drin(&p, q) && rand_abstand(&p, q) > 1.6 {
                    let h = if bau.ja(0.5) { v } else { mal(v, -1.0) };
                    bau.ding(q, h, Dingart::Auto);
                }
            }
        }
    }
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
                bau.b.gassen.push(Gasse { punkte: alloc::vec![a, e], halb: 1.0, gehweg: 0.0, belag: Belag::Platten, art: Gassenart::Fussweg, markiert: false });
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
    // ---- cars by the street, trees, a playground, bins
    if let Some(s) = f.seiten.iter().filter(|s| s.typ < KEINE && s.lang > 50.0).max_by(|a, b| a.lang.total_cmp(&b.lang)) {
        let d = einheit(minus(s.p[s.p.len() - 1], s.p[0]));
        for _ in 0..if platte { 3 } else { 1 } {
            let (o, _) = an_stelle(&s.p, bau.z(0.2, 0.8) * s.lang);
            let m = hin(o, innen(d), if platte { 9.5 } else { 4.0 });
            let q = eckig(m, d, if platte { 44.0 } else { 27.0 }, if platte { 16.0 } else { 6.0 });
            if q.iter().all(|p| drin(&f.p, *p)) && !q.iter().any(|p| bau.im_haus(*p, 1.5)) && !bau.im_haus(m, 2.0) {
                parkplatz(bau, q.to_vec(), 0.5);
            }
        }
    }
    let m = super::stadt::innenpunkt(&f.p);
    if !bau.im_haus(m, 7.0) && bau.ja(0.45) {
        bau.grund(eckig(m, k.u, 14.0, 11.0).to_vec(), Grund::Spielplatz);
        bau.ding(hin(m, k.u, 8.0), k.u, Dingart::Bank);
    }
    bau.baeume_in(&f.p, if platte { 26.0 } else { 38.0 }, 1);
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
        let g = bau.einer(&[Grund::Asphalt, Grund::Asphalt, Grund::Beton, Grund::Kies, Grund::Lagerplatz]);
        bau.grund(p.e.to_vec(), g);
        if rang(p.typ) <= 2 && bau.ja(0.09) && super::anlagen::tankstelle(bau, p) {
            continue;
        }
        let vor = bau.z(7.0, 17.0).min(0.3 * p.tief);
        let eng = p.breit_in(vor + 10.0).min(p.breit);
        let (br, ti) = ((eng - 9.0) * bau.z(0.62, 1.0), (p.tief - vor - 5.0) * bau.z(0.5, 0.98));
        let mut da = false;
        if br > 12.0 && ti > 12.0 {
            let r = if bau.ja(0.16) { let g = 2 + bau.wurf(4) as u8; kontor(&mut bau.rng, p.haus_ort(0.0, vor, ti), p.hin, br.min(46.0), ti.min(40.0), g) } else { gewerbehalle(&mut bau.rng, p.haus_ort(bau_schub(eng, br), vor, ti), p.hin, br, ti) };
            let art = bau.einer(&[Hausart::Halle, Hausart::Halle, Hausart::Lager, Hausart::Werkstatt, Hausart::Laden]);
            da = bau.stelle(&p.e, art, &r, 0, 3.0, 3.0) || bau.stelle(&p.e, art, &Riss { t: r.t[..1].to_vec(), ..r }, 0, 2.0, 2.0);
        }
        if !da && p.breit > 24.0 {
            // (a smaller one)
            let r = gewerbehalle(&mut bau.rng, p.haus_ort(0.0, 5.0, 0.5 * p.tief), p.hin, 0.5 * p.breit, (0.5 * p.tief).max(12.0));
            bau.stelle(&p.e, Hausart::Halle, &r, 0, 2.0, 2.0);
        }
        // ---- before it cars, at its side what is stored
        for i in 0..(p.breit / 2.9) as i32 {
            if bau.ja(0.34) {
                let q = p.ort((i as f32 + 0.5) * 2.8 - 0.5 * p.breit, 3.4);
                if bau.zur_strasse(q, 4.0) > 2.0 {
                    bau.ding(q, p.hin, Dingart::Auto);
                }
            }
        }
        for _ in 0..bau.wurf(6) {
            let q = p.ort(bau.z(-0.45, 0.45) * p.breit, bau.z(0.3, 0.95) * p.tief);
            let art = bau.einer(&[Dingart::Container, Dingart::Container, Dingart::Palettenstapel, Dingart::Lieferwagen, Dingart::Anhaenger, Dingart::Rohre, Dingart::Kabeltrommel, Dingart::Fass]);
            let h = if bau.ja(0.5) { p.hin } else { p.u() };
            if drin(&p.e, q) {
                bau.ding(q, h, art);
            }
        }
        if bau.ja(0.7) {
            bau.zaun(alloc::vec![p.e[1], p.e[2], p.e[3], p.e[0]], Zaunart::Maschen, 2.0);
        }
        if bau.ja(0.4) {
            let q = p.ort(bau.z(-0.48, 0.48) * p.breit, 1.2);
            bau.irgendein_baum(q, 1);
        }
    }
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
    let zelle = Rng::new((b.zelle as u64) << 24 ^ (bau.c.salz as u64) << 1);
    let mut r = zelle.clone();
    match b.v {
        Altstadt if bau.c.typ == Ortstyp::Wiederaufbau => {
            if bau.ja(0.62) {
                let g = if gross { (4, 6) } else { (3, 4) };
                randblock(bau, b, &Rand { regel: Regel { breit: (18.0, 34.0), tief: 38.0, mindest: 9.0, eck: Some((22.0, 13.0)), ueber: 5.0 }, geschosse: g, vor: 0.0, luecke: 0.08, gruen: 0.4, alt: false });
            } else {
                zeilenblock(bau, b, false);
            }
        }
        Altstadt => {
            let g = match (gross, bau.c.typ) { (true, _) => (3, 4), (_, Ortstyp::Kurort | Ortstyp::Zechenstadt | Ortstyp::Doerferstadt) => (2, 2), _ => (2, 3) };
            randblock(bau, b, &Rand { regel: Regel { breit: (6.8, 12.5), tief: 36.0, mindest: 6.5, eck: Some((10.5, 10.5)), ueber: 5.0 }, geschosse: g, vor: 0.0, luecke: 0.035, gruen: 0.34, alt: true });
        }
        Vorstadt => {
            let g = if gross { (2, 4) } else { (2, 3) };
            randblock(bau, b, &Rand { regel: Regel { breit: (9.0, 16.0), tief: 44.0, mindest: 8.0, eck: Some((13.0, 11.5)), ueber: 5.0 }, geschosse: g, vor: 0.0, luecke: 0.13, gruen: 0.72, alt: true });
        }
        Dorfkern => randblock(bau, b, &Rand { regel: Regel { breit: (12.0, 20.0), tief: 46.0, mindest: 10.0, eck: Some((14.0, 11.0)), ueber: 5.0 }, geschosse: (1, 2), vor: 0.0, luecke: 0.24, gruen: 0.8, alt: true }),
        Gruenderzeit => {
            let g = if gross { if r.chance(0.6) { (4, 5) } else { (3, 4) } } else { (2, 3) };
            let vor = if r.chance(0.3) { r.range_f32(2.8, 4.6) } else { 0.0 };
            randblock(bau, b, &Rand { regel: Regel { breit: (13.5, 22.0), tief: 46.0, mindest: 9.5, eck: Some((16.0, 13.0)), ueber: 5.0 }, geschosse: g, vor, luecke: if gross { 0.03 } else { 0.09 }, gruen: r.range_f32(0.15, 0.6), alt: false });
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
    // (a site the plan laid out is whole, even if a line of the plan has touched it)
    use super::plan::Marke as M;
    for (p, m, u) in &plan.marken {
        if let M::Werk | M::Zeche | M::Kaserne | M::Burg | M::Schloss = *m {
            let front = if *m == M::Kaserne { SAMMEL } else { GEWERBE };
            let k = if matches!(*m, M::Burg | M::Schloss) { alloc::vec![GRENZE; p.len()] } else { alloc::vec![front, GRENZE, GRENZE, GRENZE] };
            super::anlagen::fest(bau, plan, &Baublock { b: Block { p: p.clone(), k }, v: Viertel::Fest, zelle: 0, marke: Some((*m, *u)), anlage: None });
        }
    }
    let mut bahnhof = false;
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
    for b in bloecke.iter().filter(|b| b.anlage.is_some() && b.v != Viertel::Fest) {
        super::anlagen::block(bau, b);
    }
    for b in bloecke.iter().filter(|b| b.anlage.is_none() && b.v != Viertel::Fest) {
        // (what is mostly slope or shore stays green)
        if bau.boden.anteil(&b.b.p, 9.0) < 0.42 {
            super::anlagen::wildes(bau, &b.b);
        } else {
            fuellen(bau, b);
        }
    }
}
