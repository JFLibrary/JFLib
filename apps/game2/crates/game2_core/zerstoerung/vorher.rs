// zerstoerung/vorher -- what the war did to the region before the game begins: the buildings the generator says were hit (Bestand::gebrannt)
//
//   Vorher   their damage, the rubble about them, what lies under that: the same for every game in this region, each begins with a copy
//
// They are buildings like all others, hit by shells and burnt by the same rules (treffer, tragwerk, feuer, schutt), each by itself out of its own number.  Long
// ago: nothing burns any more, no hole is left in the ground, and what lay on the ways was taken away.

use alloc::vec::Vec;

use physics::Vec3;

use super::auflage::Zelle;
use super::treffer::{haus_an, Sprengung};
use super::{wuerfel, HausNr, Klasse, Schaden, Zerstoerung};
use crate::flugplatz::Land;

/// rubble beside a way is no higher than this for each metre it lies from it (cm), a way's edge is free so far (m)
const HANG: f32 = 60.0;
const FREI: f32 = 0.3;
/// so many shells more at most until it is what it was to become
const SCHUSS: u32 = 12;

/// one of them -> its damage, the places with rubble of it
fn eines(l: Land, nr: HausNr) -> (Schaden, Vec<(i32, i32, Zelle)>, [f64; 2]) {
    let o = &l.0.orte[nr.0 as usize];
    let h = &o.bestand.haeuser[nr.1 as usize];
    let teile = o.bestand.teile(h);
    let null = super::werk::hausgrund(l, nr)[1];
    let mut z = Zerstoerung::default();
    let wurf = h.wurf;
    let w = |k: u32| wuerfel(wurf, nr.1, 0x7E11 + k);
    // ---- what it was: a few shells through its walls, its roof shot away, a fire, or all of it came down
    let ziel = match w(0) { v if v < 0.24 => Klasse::Loecher, v if v < 0.48 => Klasse::DachWeg, v if v < 0.94 => Klasse::Ausgebrannt, _ => Klasse::Stumpf };
    let flaeche: f32 = teile.iter().map(|t| t.breit * t.tief).sum();
    // (a hall, a church takes more of them than a cottage)
    let wenigstens = match ziel { Klasse::DachWeg | Klasse::Stumpf => 1, _ => 1 + (2.0 * w(1)) as u32 + ((flaeche / 300.0) as u32).min(4) };
    for k in 0..wenigstens + if wenigstens == 1 { SCHUSS } else { 0 } {
        if k >= wenigstens && z.haus(nr).is_some_and(|s| s.klasse >= ziel) {
            break;
        }
        let u = |q: u32| w(16 + 8 * k + q);
        // (a wing by its size, a place in it)
        let mut wo = u(0) * flaeche;
        let Some(t) = teile.iter().find(|t| { wo -= t.breit * t.tief; wo <= 0.0 }).or(teile.first()) else { break };
        let (mut a, mut b) = (1.6 * u(1) - 0.8, 1.6 * u(2) - 0.8);
        let hoch = t.traufe() - t.ab;
        let (ladung, h) = match ziel {
            // (at one of its walls)
            Klasse::Loecher => { if u(3) < 0.5 { a = if a < 0.0 { -0.97 } else { 0.97 } } else { b = if b < 0.0 { -0.97 } else { 0.97 } } (3.0 + 4.0 * u(4), (0.15 + 0.8 * u(5)) * hoch) }
            Klasse::DachWeg => (2.0 + 3.0 * u(4), hoch + 0.35 * t.dachhoch),
            Klasse::Ausgebrannt => (3.0 + 5.0 * u(4), hoch * (1.0 - 0.7 * u(5) * u(5)) + 0.3 * t.dachhoch),
            _ => (9.0 + 14.0 * u(4), (0.10 + 0.40 * u(5)) * hoch),
        };
        let e = t.ecke(a, b);
        z.wirken(l, Sprengung { haus: nr, ort: Vec3::new((o.x + e.0) as f64, null + (t.ab + h) as f64, (o.z + e.1) as f64), ladung, nr: wurf ^ k.wrapping_mul(0x9E37_79B9) });
        z.abwarten(l, 6000);
    }
    if ziel == Klasse::Ausgebrannt {
        z.zuenden(l, nr, wurf);
        z.abwarten(l, 6000);
    }
    z.arbeit.keys().copied().collect::<Vec<_>>().into_iter().for_each(|h| z.zurueck(h));
    let mut s = z.haeuser.remove(&nr).unwrap_or_default();
    s.brand = None;
    // ---- what it left on the ground
    let seite = super::auflage::SEITE as i32;
    let mut v = Vec::new();
    for ((i, k), (_, tafel)) in &z.auflage.kacheln {
        for (n, c) in tafel.iter().enumerate().filter(|c| c.1.schutt > 0 && c.1.hoch > 0) {
            let (x, y) = (i * seite + n as i32 % seite, k * seite + n as i32 / seite);
            let mut c = *c;
            // (in another building nothing: that one was dug out; beside a way as much as lies there without coming down on it)
            match haus_an(l, x as f64, y as f64, 0.0) {
                Some(a) if a != nr => continue,
                Some(_) => {}
                None => {
                    let hoechstens = HANG * (l.0.wege.nah(x as f32, y as f32) - FREI);
                    if hoechstens < 8.0 {
                        continue;
                    }
                    if (c.hoch as f32) > hoechstens {
                        (c.hoch, c.schutt) = (hoechstens as i16, c.schutt.min((0.1 * hoechstens) as u8 + 1));
                    }
                }
            }
            v.push((x, y, c));
        }
    }
    (s, v, [z.gefallen, 0.0])
}

impl Zerstoerung {
    /// the region as a game finds it
    pub fn vorher(l: Land, werk: &landstrich::Werk) -> Zerstoerung {
        let alle: Vec<HausNr> = l.0.orte.iter().enumerate().flat_map(|(o, q)| q.bestand.gebrannt.iter().map(move |n| (o as u16, *n))).filter(|nr| super::werk::bricht(l, *nr)).collect();
        let teile = werk.alle(alle.len(), &|n| eines(l, alle[n]));
        let mut z = Zerstoerung::default();
        for (nr, (mut s, schutt, menge)) in alle.into_iter().zip(teile) {
            z.lauf += 1;
            s.lauf = z.lauf;
            if s.klasse >= Klasse::DachWeg {
                alloc::sync::Arc::make_mut(&mut z.reste).hoch.insert(nr, s.hoch);
            }
            if s.klasse > Klasse::Heil {
                z.geformt.insert(nr);
            }
            z.haeuser.insert(nr, s);
            z.frisch.push(nr);
            z.gefallen += menge[0];
            for (x, y, c) in schutt {
                let a = z.auflage.zelle(x, y);
                z.auflage.setzen(x, y, Zelle { hoch: a.hoch.saturating_add(c.hoch).min(400), schutt: a.schutt.saturating_add(c.schutt).min(40), art: if c.schutt >= a.schutt { c.art } else { a.art } });
            }
        }
        z.auflage.neues();
        z.mauern_lauf = z.lauf;
        z.sammeln();
        z
    }
}
