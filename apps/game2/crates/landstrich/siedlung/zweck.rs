//! No block of a town is a lawn from kerb to kerb: where hardly a house found room it is built up another way, and where that comes to nothing too it is
//! there for something: a park, allotments, a pitch, a playground, a depot.
//!
//!   anders   another way, or a purpose
//!   hang     a slope, a shore: a green with ways through it
//!   spielfelder  goals and benches
//!   ohne     blocks that are neither built on nor there for anything (a rule: pruefen)

use super::anlagen::{self, anlagenart};
use super::bau::{Bau, Merke};
use super::betrieb::Gewerk;
use super::geo::*;
use super::parzellen::baufeld;
use super::stadt::Baublock;
use super::viertel::{fuellen, Viertel};
use crate::typen::*;
use alloc::vec::Vec;

/// smaller ones need no reason (m²)
const KLEIN: f32 = 1300.0;
/// so much of its ground houses cover at least
const BEBAUT: f32 = 0.055;

/// what else may stand there
fn sonst(v: Viertel) -> &'static [Viertel] {
    use Viertel::*;
    match v {
        Arbeiter => &[Vorstadt, Eigen20],
        Zeilen | Platten | Riegel | Hochhaus => &[Reihen, Eigen50],
        Campus | Klinik | Hoefe | Hotels => &[Zeilen, Reihen, Eigen50],
        City | Block | Altstadt | Speicher => &[Gruenderzeit, Vorstadt, Eigen20],
        Gruenderzeit | Dorfkern => &[Vorstadt, Eigen20],
        Industrie | Hafen | Einkauf | Kasernen => &[Gewerbe],
        Gewerbe => &[],
        Eigen50 => &[Reihen],
        Vorstadt | Villen | Kolonie | Gartenstadt | Reihen | Eigen20 | Eigen70 | Eigen90 => &[Eigen50],
        Offen | Fest | Stadtpark | Gruen | Wald => &[],
    }
}

/// sites that are there for their houses
fn haeuser_noetig(a: Anlagenart) -> bool {
    use Anlagenart as A;
    matches!(a, A::Wohnblock | A::Zeilen | A::Hochhaus | A::City | A::Hotels | A::Speicher | A::Gewerbe | A::Schule | A::Kindergarten | A::Supermarkt | A::Theater | A::Museum | A::Feuerwehr | A::Markthalle | A::Polizei
        | A::Klinik | A::Kaufhaus | A::Parkhaus | A::Fabrik | A::Einkauf | A::Campus | A::Kasernenblock | A::Hallenbad)
}

/// a block was built on (what came since `vor`): is it enough?  If not it is built on another way or gets a purpose; `nr`: its entry in Bestand::anlagen
pub fn anders(bau: &mut Bau, b: &Baublock, nr: usize, vor: &Merke) -> bool {
    let gross = inhalt(&b.b.p).abs();
    if gross < KLEIN || !haeuser_noetig(bau.b.anlagen[nr].art) || bau.bebaut(vor) > BEBAUT * gross {
        return false;
    }
    let mut wege: Vec<Viertel> = Vec::new();
    if b.anlage.is_some() {
        wege.push(b.v);
    }
    wege.extend(sonst(b.v));
    for v in wege {
        let neu = Baublock { v, anlage: None, ..b.clone() };
        if !haeuser_noetig(anlagenart(&neu)) {
            continue;
        }
        bau.zurueck(vor);
        fuellen(bau, &neu);
        if bau.bebaut(vor) > BEBAUT * gross {
            bau.b.anlagen[nr].art = anlagenart(&neu);
            return true;
        }
    }
    bau.zurueck(vor);
    let arbeit = matches!(b.v, Viertel::Gewerbe | Viertel::Industrie | Viertel::Hafen | Viertel::Einkauf | Viertel::Speicher);
    bau.b.anlagen[nr].art = if arbeit { lager(bau, b) } else { gruen(bau, b) };
    true
}

/// a depot under the open sky: goods, bays, heaps, a fence round it
fn lager(bau: &mut Bau, b: &Baublock) -> Anlagenart {
    let Some(f) = baufeld(&b.b) else { return Anlagenart::Gruen };
    let g = bau.einer(&[Gewerk::Bauhof, Gewerk::Spedition, Gewerk::Holz, Gewerk::Schrott]);
    bau.grund(f.p.clone(), if g == Gewerk::Spedition { Grund::Beton } else { Grund::Lagerplatz });
    super::betrieb::hof(bau, &f.p, kasten(&f.p).u, g);
    bau.zaun(super::plan::zu(&f.p), Zaunart::Maschen, 1.9);
    match g {
        Gewerk::Spedition => Anlagenart::Spedition,
        Gewerk::Schrott => Anlagenart::Schrottplatz,
        Gewerk::Holz => Anlagenart::Baustoffhof,
        _ => Anlagenart::Bauhof,
    }
}

/// a face that is a piece of a river with its banks: a quarter of it lies in the water
fn im_wasser(bau: &Bau, p: &[P]) -> bool {
    let k = kasten(p);
    let v = innen(k.u);
    let (mut n, mut nass) = (0, 0);
    for i in 0..13 {
        for j in 0..9 {
            let q = hin(hin(k.m, k.u, ((i as f32 + 0.5) / 13.0 - 0.5) * k.lang), v, ((j as f32 + 0.5) / 9.0 - 0.5) * k.kurz);
            if drin(p, q) {
                n += 1;
                nass += i32::from(bau.boden.wasser(q) < 0.0);
            }
        }
    }
    4 * nass > n
}

/// its banks: a meadow with trees, nothing is laid out there
fn ufer(bau: &mut Bau, p: Vec<P>) -> Anlagenart {
    bau.grund(p.clone(), Grund::Wiese);
    bau.baeume_in(&p, 150.0, 2);
    Anlagenart::Wallgruen
}

/// a green the quarter has a use for
fn gruen(bau: &mut Bau, b: &Baublock) -> Anlagenart {
    let Some(f) = baufeld(&b.b) else { return Anlagenart::Gruen };
    if im_wasser(bau, &f.p) {
        return ufer(bau, f.p);
    }
    let (k, gross) = (kasten(&f.p), inhalt(&f.p).abs());
    let wurf = bau.z(0.0, 1.0);
    // (allotments want room for two rows of plots at their path)
    if k.kurz > 44.0 && gross > 4000.0 && wurf < 0.34 {
        let vor = bau.merken();
        anlagen::kleingarten(bau, &b.b);
        if bau.b.haeuser.len() > vor[1] + 5 {
            return Anlagenart::Kleingarten;
        }
        bau.zurueck(&vor);
    }
    if k.kurz > 62.0 && k.lang > 92.0 && wurf > 0.72 {
        let vor = bau.merken();
        anlagen::sport(bau, &b.b);
        if bau.b.flaechen[vor[0]..].iter().any(|f| f.art == Grund::Sportplatz) {
            return Anlagenart::Sport;
        }
        bau.zurueck(&vor);
    }
    let streng = bau.ja(0.3);
    anlagen::park(bau, &f.p, streng);
    if k.kurz > 24.0 {
        anlagen::spielfeld(bau, &f.p, 18.0, 13.0, Grund::Spielplatz);
    }
    Anlagenart::Park
}

/// what is mostly slope or shore: nobody builds there, one walks there
pub fn hang(bau: &mut Bau, b: &Baublock, nr: usize) {
    let Some(f) = baufeld(&b.b) else { return };
    if im_wasser(bau, &f.p) {
        bau.b.anlagen[nr].art = ufer(bau, f.p);
        return;
    }
    anlagen::park(bau, &f.p, false);
    bau.b.anlagen[nr].art = Anlagenart::Gruen;
}

/// where the goals of a pitch stand: on its lines (game2 bild_land/haeuser/plaetze), looking at each other; None: too small for two
pub fn tore(p: &[P]) -> Option<[(P, P); 2]> {
    let k = kasten(p);
    (p.len() == 4 && k.lang > 24.0 && k.kurz > 13.0).then(|| [-1.0f32, 1.0].map(|s| (hin(k.m, k.u, s * 0.47 * k.lang), mal(k.u, -s))))
}

/// is this one of the goals `spielfelder` puts up
pub fn ist_tor(d: &Ding) -> bool {
    d.art == Dingart::Leitungsmast && d.wurf == 3
}

/// is a place within a pitch, not just at its edge
pub fn auf_feld(p: &[P], q: P) -> bool {
    drin(p, q) && rand_abstand(p, q) > 0.8
}

/// what stands on a pitch goes (a school's or a park's lawn got its benches before it became one, a car may be left there): nobody plays round it
pub fn felder_frei(b: &mut Bestand) {
    let felder: Vec<Vec<P>> = b.flaechen.iter().filter(|f| f.art == Grund::Sportplatz).map(|f| f.ecken.clone()).collect();
    if felder.is_empty() {
        return;
    }
    let drauf = |q: P| felder.iter().any(|p| auf_feld(p, q));
    b.dinge.retain(|d| ist_tor(d) || !drauf((d.x, d.z)));
    b.baeume.retain(|b| !drauf((b.x, b.z)));
    b.zaeune.retain(|z| z.punkte.len() < 2 || !z.punkte.windows(2).any(|w| drauf(mi(w[0], w[1], 0.5))));
}

/// every pitch: goals, a bench or two beside it where nobody has put any
pub fn spielfelder(bau: &mut Bau) {
    felder_frei(&mut bau.b);
    for nr in 0..bau.b.flaechen.len() {
        if bau.b.flaechen[nr].art != Grund::Sportplatz {
            continue;
        }
        let p = bau.b.flaechen[nr].ecken.clone();
        let Some(t) = tore(&p) else { continue };
        let da = ist_tor;
        for (q, h) in t {
            if !bau.b.dinge.iter().any(|d| da(d) && abstand((d.x, d.z), q) < 6.0) {
                bau.b.dinge.push(Ding { x: q.0, z: q.1, hin: h, art: Dingart::Leitungsmast, wurf: 3 });
            }
        }
        let k = kasten(&p);
        let v = innen(k.u);
        for (x, s) in [(-0.16f32, 1.0f32), (0.16, 1.0), (-0.1, -1.0), (0.1, -1.0)] {
            let q = hin(hin(k.m, k.u, x * k.lang), v, s * (0.5 * k.kurz + 1.7));
            if bau.zur_wand(q, 1.5) >= 1.5 && bau.zur_strasse(q, 1.5) > 1.0 && !bau.b.dinge.iter().any(|d| (d.x - q.0).abs() + (d.z - q.1).abs() < 7.0) {
                bau.ding(q, mal(v, -s), Dingart::Bank);
            }
        }
    }
}

/// a block that is neither built on nor there for anything: its middle, how large it is, what it calls itself, how much of it is beds
#[derive(Clone, Copy, Debug)]
pub struct Leer {
    pub m: P,
    pub gross: f32,
    pub art: Anlagenart,
    pub beete: f32,
}

/// a town's blocks (over 1 500 m²) with less than 4 % houses and nothing one could go there for, and those that are beds for almost the half without being
/// allotments or a nursery
pub fn ohne(b: &Bestand) -> Vec<Leer> {
    use Anlagenart as A;
    let mut v = Vec::new();
    for x in &b.anlagen {
        let gross = inhalt(&x.ecken).abs();
        if gross < 1500.0 || !(haeuser_noetig(x.art) || matches!(x.art, A::Gruen | A::Park | A::Kleingarten | A::Sport | A::Bauhof | A::Spedition | A::Baustoffhof | A::Schrottplatz | A::Gaertnerei)) {
            continue;
        }
        let k = x.ecken.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |k, p| [k[0].min(p.0), k[1].min(p.1), k[2].max(p.0), k[3].max(p.1)]);
        let da = |p: P| p.0 > k[0] && p.1 > k[1] && p.0 < k[2] && p.1 < k[3] && drin(&x.ecken, p);
        let (mut haus, mut huetten) = (0.0f32, 0);
        for h in b.haeuser.iter().filter(|h| da((h.x, h.z))) {
            haus += b.teile(h).iter().filter(|t| t.ab < 1.0).map(|t| t.breit * t.tief).sum::<f32>();
            huetten += 1;
        }
        let (mut beete, mut zweck) = (0.0f32, 0.0f32);
        for f in b.flaechen.iter().filter(|f| f.ecken.len() > 2 && da(schwerpunkt(&f.ecken))) {
            use Grund as G;
            let i = inhalt(&f.ecken).abs();
            match f.art {
                G::Nutzgarten | G::Acker => beete += i,
                G::Rasen | G::Wiese | G::Garten | G::Brache | G::Park => {}
                _ => zweck += i,
            }
        }
        let wege: f32 = b.gassen.iter().filter(|g| g.art >= Gassenart::Zufahrt && g.punkte.first().is_some_and(|p| da(*p) || g.punkte.last().is_some_and(|p| da(*p)))).map(|g| bogenmass(&g.punkte)).sum();
        let feld = beete > 0.45 * gross && !matches!(x.art, A::Kleingarten | A::Gaertnerei) || beete > 0.45 * gross && huetten < 4;
        let leer = haus < 0.04 * gross && zweck < 0.05 * gross && wege < 0.6 * crate::noise::sqrt_fast(gross) && huetten < 6;
        if feld || leer {
            v.push(Leer { m: schwerpunkt(&x.ecken), gross, art: x.art, beete: beete / gross });
        }
    }
    v
}
