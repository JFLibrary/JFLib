//! Where the roads leave the region: some hundred metres before what drives would be slowed down and stopped by nothing one sees (the game's land_spiel.rs), the
//! road is closed: barriers across it, hedgehogs behind them, an excavator, pipes, a site hut.  Beyond it the road goes on, straight on, to the horizon.
//! Each is a place of its own among `Landstrich::orte` (OrtArt::Einzel without an Einzelart, `ist`), so that whoever draws or stands on things has it too.

use crate::netz::Netz;
use crate::orte::{Ort, OrtArt};
use crate::siedlung::geo::*;
use crate::typen::*;
use crate::Landstrich;
use alloc::string::String;
use alloc::vec::Vec;

const NAME: &str = "Baustelle";
/// so far before the region's edge (m) the first barrier stands, at least, at most
const VOR: [f32; 2] = [1000.0, 1500.0];

/// is a place such a closed road
pub fn ist(o: &Ort) -> bool {
    o.art == OrtArt::Einzel && o.einzel.is_none() && o.name == NAME
}

/// where the roads are closed: before the northern and the southern edge, off junctions, bridges, places
pub fn planen(netz: &Netz, orte: &[Ort]) -> Vec<Ort> {
    let mut v: Vec<Ort> = Vec::new();
    for (nr, s) in netz.strassen.iter().enumerate().filter(|s| s.1.klasse.strasse() && !s.1.rampe) {
        let n = s.punkte.len();
        for hinten in [false, true] {
            let an = |i: usize| if hinten { n - 1 - i } else { i };
            if s.punkte[an(0)].1.abs() < crate::Z1 {
                continue;
            }
            // (from outside inwards: the first place where one can be)
            let gut = |i: usize| {
                let k = an(i);
                let p = s.punkte[k];
                let d = crate::Z1 - p.1.abs();
                (VOR[0]..VOR[1]).contains(&d)
                    && !(k.saturating_sub(3)..(k + 4).min(n)).any(|q| s.bruecke[q] || s.tunnel[q])
                    && s.knoten.iter().all(|q| abstand(s.punkte[q.0 as usize], p) > 45.0)
                    && netz.korb.an(p.0, p.1).iter().all(|&t| { let t = &netz.stuecke[t as usize]; t.strasse as usize == nr || crate::lot(p.0, p.1, t.a.0, t.a.1, t.b.0, t.b.1)[0] > 900.0 })
                    && orte.iter().chain(&v).all(|o| abstand((o.x, o.z), p) > o.radius + 40.0)
            };
            let Some(i) = (1..n - 1).take_while(|&i| s.punkte[an(i)].1.abs() > crate::Z1 - VOR[1]).find(|&i| gut(i)) else { continue };
            let p = s.punkte[an(i)];
            let r = s.halb + 14.0;
            v.push(Ort { art: OrtArt::Einzel, x: p.0, z: p.1, radius: r, name: String::from(NAME), einfahrten: Vec::new(), zufahrten: Vec::new(), gleise: Vec::new(), bestand: Bestand::default(), einzel: None, typ: None, korb: Default::default() });
        }
    }
    v
}

/// what stands there: after everything else that stood on a road was taken away (wege/raeumen.rs)
pub fn aufstellen(l: &mut Landstrich) {
    let netz = &l.netz;
    for o in l.orte.iter_mut().filter(|o| ist(o)) {
        let m = (o.x, o.z);
        // (its road: the way out, half its width)
        let Some((hinaus, halb)) = netz.korb.an(m.0, m.1).iter().map(|&t| &netz.stuecke[t as usize]).filter(|t| t.klasse.strasse()).map(|t| (crate::lot(m.0, m.1, t.a.0, t.a.1, t.b.0, t.b.1)[0], t)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, t)| {
            let d = einheit(minus(t.b, t.a));
            (if d.1 * m.1 < 0.0 { mal(d, -1.0) } else { d }, t.halb)
        }) else { continue };
        let quer = innen(hinaus);
        let wurf = crate::noise::hash2(m.0 as i32, m.1 as i32, l.salz ^ 0x5E1);
        let mut dinge: Vec<Ding> = Vec::new();
        let mut ding = |weg: f32, ab: f32, h: P, art: Dingart, w: u32| { let p = plus(mal(hinaus, weg), mal(quer, ab)); dinge.push(Ding { x: p.0, z: p.1, hin: h, art, wurf: (wurf >> 7 ^ w) as u16 }) };
        // ---- a sign on the right some way before it, for whoever comes from inside; barriers from both edges to the middle, more of them over a motorway
        ding(-46.0, halb + 1.6, mal(hinaus, -1.0), Dingart::Schild, 1);
        let zahl = (2.0 * halb / 6.6) as i32 + 1;
        for i in 0..zahl {
            // (each has its post at one end)
            let ab = -halb - 0.2 + 2.0 * (halb + 0.2) * i as f32 / zahl as f32;
            ding(0.0, ab, mal(hinaus, 1.0), Dingart::Schranke, i as u32);
        }
        // ---- behind them what stops a tank too
        let reihe = (2.0 * halb / 1.9) as i32 + 1;
        for i in 0..reihe {
            let ab = -halb + 0.5 + (2.0 * halb - 1.0) * i as f32 / (reihe - 1).max(1) as f32;
            ding(3.4 + 0.5 * (i & 1) as f32, ab, einheit((0.3 + i as f32 * 0.37, 1.0)), Dingart::Panzersperre, i as u32);
        }
        for s in [-1.0f32, 1.0] {
            ding(2.2, s * (halb + 1.3), hinaus, Dingart::Sandsaecke, 3);
            ding(3.6, s * (halb + 3.4), hinaus, Dingart::Sandsaecke, 5);
        }
        // ---- the site: an excavator on the road, pipes, a hut and a lamp beside it
        ding(17.0, 0.35 * halb, einheit(plus(hinaus, mal(quer, 0.5))), Dingart::Bagger, 0);
        ding(12.5, -0.5 * halb, quer, Dingart::Rohre, 2);
        ding(16.5, -0.5 * halb, quer, Dingart::Rohre, 9);
        ding(24.0, -0.45 * halb, hinaus, Dingart::Kabeltrommel, 1);
        ding(23.0, 0.4 * halb, quer, Dingart::Palettenstapel, 4);
        ding(12.0, halb + 4.6, hinaus, Dingart::Container, wurf >> 9);
        ding(5.5, halb + 4.6, hinaus, Dingart::Laterne, 0);
        ding(7.6, -halb - 2.4, hinaus, Dingart::Fass, 1);
        ding(8.7, -halb - 2.2, hinaus, Dingart::Fass, 2);
        o.bestand.dinge = dinge;
    }
}
