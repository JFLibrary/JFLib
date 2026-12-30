//! The poles of the wires along a village's streets: where each of them stands.  The plan lays a line beside the street; here, when bridges, streets and ponds
//! are what they will be, it becomes one point a pole, and none of them stands in a deck, in water, on a carriageway or on rails: it moves along the line to
//! the bank, the wires hang from there.

use crate::orte::Ort;
use crate::siedlung::geo::{abstand, an_stelle, bogenmass};
use crate::typen::{Bruecke, Klasse, Zaunart, P};
use crate::wege::Streifen;
use crate::Landstrich;
use alloc::vec::Vec;

/// from pole to pole (m), and so much at most where one had to move or is missing
pub const JE: f32 = 34.0;
const WEIT: f32 = 66.0;

/// every line's points are its poles from here on
pub fn setzen(l: &mut Landstrich) {
    let mut orte = core::mem::take(&mut l.orte);
    for o in &mut orte {
        let nah = decks(l, o);
        let mut fort = false;
        for z in o.bestand.zaeune.iter_mut().filter(|z| z.art == Zaunart::Freileitung && z.punkte.len() > 1) {
            let ganz = bogenmass(&z.punkte);
            let zahl = ((ganz / JE + 0.5) as usize).max(1);
            let auf = |s: f32| an_stelle(&z.punkte, s.clamp(0.0, ganz)).0;
            let gut = |s: f32| (0.0..=ganz).contains(&s) && { let p = auf(s); steht(l, &nah, (o.x + p.0, o.z + p.1)) };
            let mut da: Vec<f32> = Vec::with_capacity(zahl + 1);
            for i in 0..=zahl {
                let s = ganz * i as f32 / zahl as f32;
                // (the nearest place on the line where it can stand)
                let Some(t) = (0..=32).flat_map(|k| [0.5 * k as f32, -0.5 * k as f32]).map(|d| s + d).find(|t| gut(*t)) else { continue };
                if da.last().is_none_or(|v| t > v + 8.0) {
                    da.push(t);
                }
            }
            // (over a broad water no wires hang)
            let mut teile: Vec<Vec<P>> = Vec::new();
            for (i, s) in da.iter().enumerate() {
                if i == 0 || s - da[i - 1] > WEIT {
                    teile.push(Vec::new());
                }
                if let Some(t) = teile.last_mut() {
                    t.push(auf(*s));
                }
            }
            z.punkte = teile.into_iter().max_by(|a, b| bogenmass(a).total_cmp(&bogenmass(b))).unwrap_or_default();
            fort |= z.punkte.len() < 2;
        }
        if fort {
            o.bestand.zaeune.retain(|z| z.art != Zaunart::Freileitung || z.punkte.len() > 1);
        }
    }
    l.orte = orte;
}

/// may a pole stand there: on firm ground beside what one drives on
fn steht(l: &Landstrich, decks: &[&Bruecke], p: P) -> bool {
    let auf = decks.iter().any(|b| { let r = b.halb + 0.4; b.linie.windows(2).any(|w| crate::lot(p.0, p.1, w[0].0.0, w[0].0.1, w[1].0.0, w[1].0.1)[0] < r * r) });
    let gleis = || l.netz.korb.an(p.0, p.1).iter().map(|&t| &l.netz.stuecke[t as usize]).any(|t| t.klasse == Klasse::Bahn && crate::lot(p.0, p.1, t.a.0, t.a.1, t.b.0, t.b.1)[0] < 2.6 * 2.6);
    !auf && !l.wasser.nass(p.0, p.1, 0.7) && l.wege.an(p.0, p.1).is_none_or(|s| s.was == Streifen::Bankett) && !gleis()
}

/// the bridges in and about a place
fn decks<'a>(l: &'a Landstrich, o: &Ort) -> Vec<&'a Bruecke> {
    let r = 1.2 * o.radius + 60.0;
    l.netz.bruecken.iter().chain(&l.wege.bruecken).filter(|b| b.linie.iter().any(|p| (p.0.0 - o.x).abs() < r && (p.0.1 - o.z).abs() < r)).collect()
}

/// the poles that stand where none can (wege::pruefen)
pub fn falsche(l: &Landstrich) -> Vec<(P, f32)> {
    let mut v = Vec::new();
    for o in &l.orte {
        let nah = decks(l, o);
        for z in o.bestand.zaeune.iter().filter(|z| z.art == Zaunart::Freileitung) {
            v.extend(z.punkte.iter().map(|p| (o.x + p.0, o.z + p.1)).filter(|p| !steht(l, &nah, *p)).map(|p| (p, 1.0)));
            v.extend(z.punkte.windows(2).filter(|w| abstand(w[0], w[1]) > WEIT + 1.0).map(|w| ((o.x + w[0].0, o.z + w[0].1), abstand(w[0], w[1]))));
        }
    }
    v
}
