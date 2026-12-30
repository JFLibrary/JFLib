//! What must hold for every place where people live, as far as one sees it walking through: what is on wheels gets where it stands, no block without houses or
//! a purpose, no hedge in a wall, a goal at each end of a pitch.

use super::geo::*;
use super::linien::Raster;
use super::parken;
use super::zufahrt::{self, Ohne};
use super::zweck::{self, Leer};
use crate::aufbau::fassade::{Loch, Plan};
use crate::aufbau::Fuell;
use crate::orte::{Ort, OrtArt};
use crate::typen::*;
use crate::{Landstrich, Werk};
use alloc::vec::Vec;

/// one place's
#[derive(Clone, Debug, Default)]
pub struct Rundgang {
    /// rows of bays, gates, paved yards (a village's) cars do not get to
    pub ohne: Ohne,
    /// drives that begin at a street, those that end before its pavement
    pub fahrten: usize,
    pub zu_kurz: Vec<P>,
    /// strips of lawn between car parks side by side
    pub inseln: Vec<P>,
    /// (a town) blocks neither built on nor there for anything
    pub leer: Vec<Leer>,
    pub bloecke: usize,
    /// a fence, a hedge in a house
    pub zaun: Vec<P>,
    /// trees whose crown reaches into a wall
    pub baum: Vec<P>,
    /// pitches, those without a goal at each end
    pub felder: usize,
    pub torlos: Vec<P>,
    /// things, trees on a pitch
    pub im_spiel: Vec<P>,
    /// footpaths, those that end out in a river
    pub wege: usize,
    pub im_fluss: Vec<P>,
    /// what is no vehicle on bays
    pub sperrig: Vec<P>,
    /// a few metres of wall by themselves
    pub lose: Vec<P>,
    /// fronts that have a door and a gate, those with the one in the other (its steps would lie on the gate's ramp)
    pub mit_tor: usize,
    pub tuer_im_tor: Vec<P>,
    /// a dung heap, a stack of wood right before a gate
    pub vor_tor: Vec<P>,
    /// cemeteries: m², graves
    pub friedhof: f32,
    pub graeber: usize,
}

/// a house's wings on the ground as boxes, by squares of 24 m
struct Waende<'a> {
    r: f32,
    n: i32,
    v: Vec<Vec<u32>>,
    t: &'a [Trakt],
}

impl<'a> Waende<'a> {
    fn neu(t: &'a [Trakt], gilt: &dyn Fn(usize) -> bool) -> Waende<'a> {
        let r = t.iter().map(|t| t.x.abs().max(t.z.abs())).fold(0.0f32, f32::max) + 60.0;
        let n = (2.0 * r / 24.0) as i32 + 1;
        let mut w = Waende { r, n, v: alloc::vec![Vec::new(); (n * n) as usize], t };
        for (i, t) in t.iter().enumerate().filter(|t| t.1.ab < 1.0 && gilt(t.0)) {
            let h = 0.5 * laenge((t.breit, t.tief)) + 5.0;
            for b in w.i(t.z - h)..=w.i(t.z + h) {
                for a in w.i(t.x - h)..=w.i(t.x + h) {
                    w.v[(b * n + a) as usize].push(i as u32);
                }
            }
        }
        w
    }

    fn i(&self, x: f32) -> i32 {
        (((x + self.r) / 24.0) as i32).clamp(0, self.n - 1)
    }

    /// how far the nearest wall is (up to 5 m), how deep within one a place lies
    fn an(&self, p: P) -> (f32, f32) {
        let mut best = (5.0f32, 0.0f32);
        for n in &self.v[(self.i(p.1) * self.n + self.i(p.0)) as usize] {
            let t = &self.t[*n as usize];
            let d = minus(p, (t.x, t.z));
            let (u, v) = (skalar(d, innen(t.hin)).abs() - 0.5 * t.breit, skalar(d, t.hin).abs() - 0.5 * t.tief);
            best.0 = best.0.min(laenge((u.max(0.0), v.max(0.0))));
            best.1 = best.1.max((-u).min(-v));
        }
        best
    }
}

/// a few metres of a wall, a fence, a hedge that nothing leads on from, no house stands at: they fence in nothing (their numbers in Bestand::zaeune)
fn lose(b: &Bestand, w: &Waende, radius: f32) -> Vec<u32> {
    let mut korb = Raster::neu(1.4 * radius + 200.0, 12.0);
    let mut stuecke: Vec<(P, P, u32)> = Vec::new();
    for (n, z) in b.zaeune.iter().enumerate().filter(|z| z.1.art != Zaunart::Freileitung) {
        for s in z.punkte.windows(2) {
            korb.ein([s[0].0.min(s[1].0), s[0].1.min(s[1].1), s[0].0.max(s[1].0), s[0].1.max(s[1].1)], stuecke.len() as u32);
            stuecke.push((s[0], s[1], n as u32));
        }
    }
    let art = |a: Zaunart| matches!(a, Zaunart::Mauer | Zaunart::Bruchsteinmauer | Zaunart::Latten | Zaunart::Hecke | Zaunart::Maschen | Zaunart::Weidezaun);
    let mut v = Vec::new();
    for (n, z) in b.zaeune.iter().enumerate().filter(|(_, z)| art(z.art) && z.hoch > 0.6 && z.punkte.len() < 6 && bogenmass(&z.punkte) < 7.5) {
        let (a, e) = (z.punkte[0], z.punkte[z.punkte.len() - 1]);
        let frei = |p: P| w.an(p).0 > 0.9 && !korb.irgend([p.0 - 1.0, p.1 - 1.0, p.0 + 1.0, p.1 + 1.0], |k| { let s = &stuecke[k as usize]; s.2 != n as u32 && lot(p, s.0, s.1).0 < 1.0 });
        if abstand(a, e) > 0.5 && frei(a) && frei(e) {
            v.push(n as u32);
        }
    }
    v
}

/// the walls of what is a house (a town's gate, a ruin has its wall run into it)
fn haeuser(b: &Bestand) -> Waende<'_> {
    let mut art: Vec<Hausart> = alloc::vec![Hausart::Wohnhaus; b.trakte.len()];
    for h in &b.haeuser {
        art[h.erster as usize..h.erster as usize + h.zahl as usize].fill(h.art);
    }
    Waende::neu(&b.trakte, &|i| !matches!(art[i], Hausart::Mauerturm | Hausart::Stadttor | Hausart::Ruine))
}

/// fences, hedges that run into a house: which of Bestand::zaeune, where
fn im_haus(b: &Bestand, w: &Waende) -> Vec<(u32, P)> {
    let art = |a: Zaunart| !matches!(a, Zaunart::Freileitung | Zaunart::Stadtmauer | Zaunart::Kaimauer);
    let drin = |z: &[P]| (0..=(bogenmass(z) / 0.5) as i32).map(|i| an_stelle(z, 0.5 * i as f32).0).find(|p| w.an(*p).1 > 0.6);
    b.zaeune.iter().enumerate().filter(|z| art(z.1.art)).filter_map(|(n, z)| Some((n as u32, drin(&z.punkte)?))).collect()
}

/// the last look at every place, after everything else has moved, cut and cleared: what no car gets to any more is no car park and no gate, pieces of
/// fences that were left by themselves go
pub fn nachziehen(l: &mut Landstrich, werk: &Werk) {
    let ich: &Landstrich = l;
    let v = werk.alle(ich.orte.len(), &|n| {
        let o = &ich.orte[n];
        let ohne = if matches!(o.art, OrtArt::Grossstadt | OrtArt::Stadt | OrtArt::Dorf | OrtArt::Weiler) { zufahrt::zaehlen(&o.bestand, o.art, &zufahrt::strassen_um(ich, o)) } else { Ohne::default() };
        // (one that is gone may have been all another hung on)
        let w = Waende::neu(&o.bestand.trakte, &|_| true);
        let mut weg: Vec<u32> = im_haus(&o.bestand, &haeuser(&o.bestand)).into_iter().map(|z| z.0).collect();
        weg.extend(lose(&o.bestand, &w, o.radius));
        if !weg.is_empty() {
            let mut b = Bestand { zaeune: o.bestand.zaeune.clone(), ..Bestand::default() };
            for _ in 0..3 {
                for n in &weg {
                    b.zaeune[*n as usize].art = Zaunart::Freileitung;
                }
                weg.extend(lose(&b, &w, o.radius));
            }
        }
        (ohne, weg, zufahrt::Tore::neu(&o.bestand, Some(&|x, z| ich.hoehe(o.x + x, o.z + z))))
    });
    for (o, (ohne, weg, tore)) in l.orte.iter_mut().zip(v) {
        zufahrt::nachziehen(&mut o.bestand, &ohne);
        if !weg.is_empty() {
            let mut fort = alloc::vec![false; o.bestand.zaeune.len()];
            weg.iter().for_each(|n| fort[*n as usize] = true);
            let mut n = 0;
            o.bestand.zaeune.retain(|_| { n += 1; !fort[n - 1] });
        }
        zweck::felder_frei(&mut o.bestand);
        zufahrt::vor_toren_frei(&mut o.bestand, &tore);
    }
}

/// so near to a wall a tree may stand, beside a street (as a part of its height)
pub const KRONE: [f32; 2] = [0.19, 0.12];

pub fn ort(l: &Landstrich, o: &Ort) -> Rundgang {
    let b = &o.bestand;
    let mut r = Rundgang { ohne: zufahrt::zaehlen(b, o.art, &zufahrt::strassen_um(l, o)), inseln: zufahrt::inseln(b), ..Rundgang::default() };
    if matches!(o.art, OrtArt::Grossstadt | OrtArt::Stadt) {
        r.leer = zweck::ohne(b);
        r.bloecke = b.anlagen.len();
    }
    for f in b.fahrten.iter().filter(|f| f.strasse) {
        let p = f.punkte[f.punkte.len() - 1];
        r.fahrten += 1;
        if l.wege.an(o.x + p.0, o.z + p.1).is_none() {
            r.zu_kurz.push(p);
        }
    }
    for g in b.gassen.iter().filter(|g| g.art == Gassenart::Fussweg && g.punkte.len() > 1) {
        r.wege += 1;
        r.im_fluss.extend([g.punkte[0], g.punkte[g.punkte.len() - 1]].into_iter().filter(|p| l.wasser.nass(o.x + p.0, o.z + p.1, -3.0)));
    }
    // ---- fences and trees in walls
    let w = haeuser(b);
    r.zaun = im_haus(b, &w).into_iter().map(|z| z.1).collect();
    let strassen: Vec<(P, P, f32)> = b.gassen.iter().filter(|g| g.art != Gassenart::Fussweg).flat_map(|g| g.punkte.windows(2).map(|w| (w[0], w[1], g.halb + g.gehweg + 1.0))).collect();
    for t in &b.baeume {
        let d = w.an((t.x, t.z)).0;
        if d < KRONE[0] * t.hoch.min(20.0) && (d < KRONE[1] * t.hoch || !strassen.iter().any(|s| lot((t.x, t.z), s.0, s.1).0 < s.2 * s.2)) {
            r.baum.push((t.x, t.z));
        }
    }
    // ---- pitches, cemeteries
    for f in b.flaechen.iter().filter(|f| f.ecken.len() > 2) {
        match f.art {
            Grund::Sportplatz => {
                r.felder += 1;
                if zweck::tore(&f.ecken).is_none_or(|t| t.iter().any(|t| !b.dinge.iter().any(|d| zweck::ist_tor(d) && abstand((d.x, d.z), t.0) < 6.5))) {
                    r.torlos.push(schwerpunkt(&f.ecken));
                }
                let um = |x: f32, z: f32| zweck::auf_feld(&f.ecken, (x, z));
                r.im_spiel.extend(b.dinge.iter().filter(|d| !zweck::ist_tor(d) && um(d.x, d.z)).map(|d| (d.x, d.z)));
                r.im_spiel.extend(b.baeume.iter().filter(|t| um(t.x, t.z)).map(|t| (t.x, t.z)));
            }
            Grund::Friedhof => r.friedhof += inhalt(&f.ecken).abs(),
            _ => {}
        }
    }
    r.graeber = b.dinge.iter().filter(|d| matches!(d.art, Dingart::Grab | Dingart::Grabstein)).count();
    // ---- bays
    let reihen: Vec<(P, &[P])> = b.flaechen.iter().filter(|f| f.art == Grund::Parkplatz && f.ecken.len() > 2).map(|f| (schwerpunkt(&f.ecken), &f.ecken[..])).collect();
    for d in &b.dinge {
        if let Some((x, z)) = parken::sperrig(d) && reihen.iter().any(|(m, e)| (m.0 - d.x).abs() + (m.1 - d.z).abs() < 90.0 && parken::auf_reihe(d, x, z, e)) {
            r.sperrig.push((d.x, d.z));
        }
    }
    r.vor_tor = zufahrt::vor_toren(b, Some(&|x, z| l.hoehe(o.x + x, o.z + z)));
    // ---- a door beside the gate, not in it
    for h in &b.haeuser {
        let teile = b.teile(h);
        for (i, t) in teile.iter().enumerate().filter(|(_, t)| t.hat(merkmal::TORE) && t.hat(merkmal::TUER) && t.ab < 0.05) {
            let (p, mut v) = (Plan::von(h, teile, i), Vec::<Loch>::new());
            p.tore(0.5 * t.breit, 0.0, &|_, _| 0.0, &mut v);
            let tore = v.len();
            p.loecher(0.5 * t.breit, 0, 0, [0.0, p.hoch], &|_, _| -9.0, &mut v);
            let (tore, rest) = v.split_at(tore);
            r.mit_tor += 1;
            if rest.iter().any(|l| l.was == Fuell::Tuer && tore.iter().any(|q| q.x[0] < l.x[1] && l.x[0] < q.x[1])) {
                r.tuer_im_tor.push((t.x, t.z));
            }
        }
    }
    // ---- pieces of wall nothing leads on from
    r.lose = lose(b, &w, o.radius).into_iter().map(|n| { let z = &b.zaeune[n as usize].punkte; mi(z[0], z[z.len() - 1], 0.5) }).collect();
    r
}

/// all of them where people live, by their numbers
pub fn alles(l: &Landstrich, werk: &Werk) -> Vec<(usize, Rundgang)> {
    let n: Vec<usize> = (0..l.orte.len()).filter(|i| matches!(l.orte[*i].art, OrtArt::Grossstadt | OrtArt::Stadt | OrtArt::Dorf | OrtArt::Weiler)).collect();
    werk.alle(n.len(), &|i| (n[i], ort(l, &l.orte[n[i]])))
}
