//! What must hold for yards, car parks, works and baths in every land: no paved plain without a use, every bay with a way to it, every plant with all it
//! needs, nothing large in a house, on a street or in another, no basin whose wall ends over the ground, no house at the foot of a spoil heap.

use super::geo::*;
use super::kahl;
use super::technik::{self, halb};
use crate::orte::{Ort, OrtArt};
use crate::typen::*;
use crate::Landstrich;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Debug, Default)]
pub struct Plaetze {
    /// paved, trodden or gravelled places with nothing within 10 m of their middle: how many, m² (without military bases, drill squares and rails)
    pub kahl: (usize, f32),
    pub groesste: f32,
    pub buchten: usize,
    /// rows of bays no car gets to
    pub zu: usize,
    pub anlagen: [usize; 3],
    pub geraete: usize,
    pub fehler: Vec<String>,
}

/// one stands over the other because it is meant to: the bays of a switchyard hang on one line, tower and slide end over the water
fn gehoert(a: Dingart, b: Dingart) -> bool {
    use Dingart as D;
    let paar = |x: D, y: D| (a, b) == (x, y) || (a, b) == (y, x);
    paar(D::Schaltfeld, D::Schaltfeld) || paar(D::Schaltfeld, D::Umspanner) || paar(D::Schwimmbecken, D::Sprungturm) || paar(D::Schwimmbecken, D::Wasserrutsche) || paar(D::Liegen, D::Liegen) || paar(D::Foerderband, D::Haufen) || paar(D::Lichtmast, D::Schaltfeld)
}

/// one place's bare spots, those that count
pub fn kahle(o: &Ort) -> Vec<kahl::Kahl> {
    let mut v = kahl::kahl(&o.bestand, o.radius, 10.0, false);
    v.retain(|k| !matches!(k.grund, Grund::Teich | Grund::Gleisschotter | Grund::Abraum) && o.art != OrtArt::Stuetzpunkt);
    v
}

pub fn ort(l: &Landstrich, o: &Ort, f: &mut Plaetze) {
    let b = &o.bestand;
    let wo = |m: P| format!("{} ({:.0}, {:.0})", o.name, o.x + m.0, o.z + m.1);
    for k in kahle(o) {
        f.kahl = (f.kahl.0 + 1, f.kahl.1 + k.flaeche);
        f.groesste = f.groesste.max(k.flaeche);
    }
    // ---- what is large
    let gross: Vec<(P, P, P, Dingart)> = b.dinge.iter().filter_map(|d| halb(d.art, d.wurf).map(|h| ((d.x, d.z), d.hin, h, d.art))).collect();
    f.geraete += gross.len();
    let nah = |a: P, b: P, r: f32| abstand2(a, b) < r * r;
    let haeuser: Vec<&Trakt> = b.trakte.iter().filter(|t| t.ab < 2.0).collect();
    for (i, (m, h, a, art)) in gross.iter().enumerate() {
        let r = a.0.max(a.1);
        if let Some(t) = haeuser.iter().find(|t| nah((t.x, t.z), *m, r + t.breit.max(t.tief)) && kisten(*m, innen(*h), a.0, a.1, (t.x, t.z), innen(t.hin), 0.5 * t.breit, 0.5 * t.tief, 0.35)) {
            f.fehler.push(format!("{art:?} steht in einem Haus: {}, {:.0} m", wo(*m), abstand(*m, (t.x, t.z))));
        }
        if let Some((_, _, _, e)) = gross[i + 1..].iter().find(|(n, k, c, e)| nah(*n, *m, r + c.0.max(c.1)) && !gehoert(*art, *e) && kisten(*m, innen(*h), a.0, a.1, *n, innen(*k), c.0, c.1, 0.4)) {
            f.fehler.push(format!("{art:?} steht in {e:?}: {}", wo(*m)));
        }
        if technik::oben_auf(*art) {
            let (lo, hi) = technik::proben((o.x + m.0, o.z + m.1), *h, *art, b.dinge.iter().find(|d| (d.x, d.z) == *m).map_or(0, |d| d.wurf)).map(|q| l.hoehe(q.0, q.1)).fold((f32::MAX, f32::MIN), |r, y| (r.0.min(y), r.1.max(y)));
            if hi - lo > 2.1 {
                f.fehler.push(format!("{art:?} hängt über dem Boden: {}, {:.1} m", wo(*m), hi - lo));
            }
        }
    }
    // ---- the bays: from each row 3 m on there is a way, not a wall, a basin or another row
    let reihen: Vec<&Flaeche> = b.flaechen.iter().filter(|x| x.art == Grund::Parkplatz && x.ecken.len() == 4).collect();
    for x in &reihen {
        let e = &x.ecken;
        let (lang, tief) = (abstand(e[0], e[1]), abstand(e[0], e[3]));
        f.buchten += (lang / if tief > 8.0 { 3.7 } else { super::parken::BUCHT } + 0.3) as usize;
    }
    for (nr, davor) in super::parken::zugestellt(b) {
        let e = &b.flaechen[nr].ecken;
        f.zu += 1;
        if f.zu < 6 {
            f.fehler.push(format!("Parkplätze ohne Zufahrt: {}, {:.0} m lang, davor {davor:?}", wo(mi(e[0], e[1], 0.5)), abstand(e[0], e[1])));
        }
    }
    // ---- the plants: is all there
    for a in &b.anlagen {
        let nr = match a.art { Anlagenart::Klaerwerk => 0, Anlagenart::Umspannwerk => 1, Anlagenart::Freibad => 2, _ => continue };
        f.anlagen[nr] += 1;
        if super::versorgung::ohne(b, a.art, &a.ecken) {
            f.fehler.push(format!("{:?} ohne das, wozu es da ist: {}, {:.1} ha", a.art, wo(schwerpunkt(&a.ecken)), inhalt(&a.ecken).abs() / 1.0e4));
        }
    }
    for a in b.anlagen.iter().filter(|a| a.art == Anlagenart::Halde) {
        let m = schwerpunkt(&a.ecken);
        if let Some(t) = haeuser.iter().find(|t| drin(&a.ecken, (t.x, t.z)) && rand_abstand(&a.ecken, (t.x, t.z)) > 12.0) {
            f.fehler.push(format!("ein Haus auf der Halde: {}, {:.0} m", wo(m), abstand(m, (t.x, t.z))));
        }
    }
}

/// all of a land
pub fn alles(l: &Landstrich) -> Plaetze {
    let mut f = Plaetze::default();
    for o in &l.orte {
        ort(l, o, &mut f);
    }
    f
}
