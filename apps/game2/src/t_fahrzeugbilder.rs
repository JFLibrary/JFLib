// t_fahrzeugbilder -- (the region) game2 --landstrich-bilder DIR --nur steht_..,hafen_..: what works and what swims, where it stands
//
//   steht_NAME_N         the Nth of a kind (its model's name without zivil_), from a few steps away; steht_NAME_N_luft from 35 m up, _tief 6 m, _hoch 76 m
//   hafen_N              where the most boats lie: from over the water, 14 m up; hafen_N_tief from a boat's height, hafen_N_nah along the quay, hafen_N_hoch from 60 m (--messen: its time)
//   gleis_N[_nah], see_N[_nah]   wagons with their engine, jetties at the lakes
//   baustelle_N          about a crane: from 30 m up; baustelle_N_nah from the ground
//   rohbau_N[_nah]       about a house that is being built, its walls half up: the same
//   yard_N               about a forklift: the same

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::autos::Wagenart;
use game2_core::flugplatz::Land;
use game2_core::land_boden;
use game2_core::munster::Gelaende;
use landstrich::typen::{Dachform, Dingart, Hausart};
use physics::math::sincos;
use physics::Vec3;

use crate::bilder::Studio;
use crate::t_jet_bilder::Foto;

struct Eines {
    ort: Vec3,
    art: Wagenart,
    hin: [f64; 2],
}

fn boden(land: Land, x: f64, z: f64) -> f64 {
    land.0.wasser.spiegel(x as f32, z as f32).map_or(f64::MIN, |s| s as f64).max(land_boden::fest(land, x, z))
}

/// a place to look from, `weit` away, `hoch` up: the way there is free, before it rather than behind it
fn blick(land: Land, e: &Eines, weit: f64, hoch: f64, nass: bool) -> Vec3 {
    let mut best: Option<(f64, Vec3)> = None;
    for i in 0..24 {
        let (s, c) = sincos(core::f64::consts::TAU * i as f64 / 24.0);
        let mut schlecht = 0.0;
        for k in 1..=14 {
            let t = weit * k as f64 / 12.0;
            let (x, z) = (e.ort.x + s * t, e.ort.z + c * t);
            let (h, da) = (boden(land, x, z), land.0.dach(x as f32, z as f32) as f64);
            let sicht = e.ort.y + 1.0 + (hoch - 1.0) * k as f64 / 12.0;
            schlecht += (h - sicht + 0.4).clamp(0.0, 5.0) + if da > 0.0 { 3.0 } else { 0.0 } + if nass && land.0.wasser.spiegel(x as f32, z as f32).is_none() { 1.0 } else { 0.0 };
            // (what stands about there: trees, other vehicles)
            for &n in land.0.ortskorb.an(x as f32, z as f32) {
                let o = &land.0.orte[n as usize];
                schlecht += o.bestand.baeume.iter().filter(|b| ((o.x + b.x) as f64 - x).abs() + ((o.z + b.z) as f64 - z).abs() < 3.5).count() as f64;
            }
        }
        let vor = s * e.hin[0] + c * e.hin[1];
        let wert = schlecht + 0.8 * (vor - 0.55).abs();
        let ort = Vec3::new(e.ort.x + s * weit, 0.0, e.ort.z + c * weit);
        if best.is_none_or(|b| wert < b.0) {
            best = Some((wert, ort));
        }
    }
    let o = best.map_or(e.ort, |b| b.1);
    Vec3::new(o.x, boden(land, o.x, o.z).max(e.ort.y - 0.5) + hoch, o.z)
}

pub fn lauf(st: &mut Studio, f: &mut Foto, _g: &Gelaende, land: Land) -> Result<(), String> {
    if !["steht_", "hafen_", "baustelle_", "rohbau_", "yard_", "gleis_", "see_"].iter().any(|n| f.nur.is_some_and(|l| l.iter().any(|x| x.starts_with(n)))) {
        return Ok(());
    }
    let l = land.0;
    let mut alle: Vec<Eines> = Vec::new();
    let mut je = [0usize; Wagenart::ZAHL];
    let mut andere: Vec<(Dingart, Vec3)> = Vec::new();
    for o in &l.orte {
        for d in &o.bestand.dinge {
            if let Some((art, _, lage)) = land_boden::wagen(land, o, d) {
                je[art as usize] += 1;
                alle.push(Eines { ort: lage.pos, art, hin: [d.hin.0 as f64, d.hin.1 as f64] });
            } else if matches!(d.art, Dingart::Baukran | Dingart::Container | Dingart::Schuttmulde) {
                let (x, z) = ((o.x + d.x) as f64, (o.z + d.z) as f64);
                andere.push((d.art, Vec3::new(x, boden(land, x, z), z)));
            }
        }
    }
    crate::out(&format!("  {}\n", Wagenart::ALLE.iter().map(|a| format!("{} {}", a.mass().name.trim_start_matches("zivil_"), je[*a as usize])).collect::<Vec<_>>().join(", ")));
    // ---- the kinds, each time in another place
    for a in Wagenart::ALLE {
        let name = a.mass().name.trim_start_matches("zivil_");
        let m = a.mass();
        let mut da: Vec<Vec3> = Vec::new();
        for e in alle.iter().filter(|e| e.art == a) {
            let n = da.len();
            if n >= 6 {
                break;
            }
            if da.iter().any(|d| (*d - e.ort).length() < 900.0) {
                continue;
            }
            da.push(e.ort);
            let (nah, hoch) = (format!("steht_{name}_{n}"), format!("steht_{name}_{n}_luft"));
            let gr = m.halb[2].max(1.5 * m.halb[1]);
            let ziel = e.ort + Vec3::new(0.0, 0.45 * m.halb[1], 0.0);
            if f.will(&nah) {
                f.von(st, &nah, blick(land, e, 1.9 * gr + 2.6, 0.5 * m.halb[1] + 1.4, m.tief > 0.0), ziel, 48.0)?;
            }
            if f.will(&hoch) {
                f.von(st, &hoch, blick(land, e, 24.0 + gr, 35.0, false), ziel, 40.0)?;
            }
            // (from a low pass, from a high one)
            for (name, weit, hoch, grad) in [(format!("steht_{name}_{n}_tief"), 7.5 + gr, 6.4, 55.0), (format!("steht_{name}_{n}_hoch"), 30.0, 76.0, 50.0)] {
                if f.will(&name) {
                    f.von(st, &name, blick(land, e, weit, hoch, false), ziel, grad)?;
                }
            }
        }
    }
    // ---- where most boats lie
    let boote: Vec<&Eines> = alle.iter().filter(|e| e.art.mass().tief > 0.0).collect();
    let mut wo: Vec<(usize, usize)> = boote.iter().enumerate().map(|(i, a)| (boote.iter().filter(|b| (b.ort - a.ort).length() < 42.0).count(), i)).collect();
    wo.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut da: Vec<Vec3> = Vec::new();
    for (zahl, i) in wo {
        let e = boote[i];
        if da.len() >= 8 {
            break;
        }
        if da.iter().any(|d| (*d - e.ort).length() < 1500.0) {
            continue;
        }
        let n = da.len();
        da.push(e.ort);
        for (name, weit, hoch, grad) in [(format!("hafen_{n}"), 34.0, 14.0, 60.0), (format!("hafen_{n}_tief"), 16.0, 1.9, 62.0), (format!("hafen_{n}_hoch"), 42.0, 60.0, 45.0), (format!("hafen_{n}_nah"), 9.0, 3.2, 62.0)] {
            if f.will(&name) {
                f.von(st, &name, blick(land, e, weit, hoch, true), e.ort + Vec3::new(0.0, 0.6, 0.0), grad)?;
                if crate::flag("--messen") {
                    crate::t_landstrich::messen(st, &name)?;
                }
            }
        }
        // (from the quay: the ropes)
        let name = format!("hafen_{n}_land");
        if f.will(&name) {
            let quer = Vec3::new(e.hin[1], 0.0, -e.hin[0]);
            let land = |s: f64| { let q = e.ort + quer * (s * 6.0); l.wasser.spiegel(q.x as f32, q.z as f32).is_none() };
            let s = if land(1.0) { 1.0 } else { -1.0 };
            let h = Vec3::new(e.hin[0], 0.0, e.hin[1]);
            let o = e.ort + quer * (s * (e.art.mass().halb[0] + 5.5)) + h * (e.art.mass().halb[2] + 1.0);
            f.von(st, &name, Vec3::new(o.x, boden(Land(l), o.x, o.z) + 1.7, o.z), e.ort + h * (0.45 * e.art.mass().halb[2]) + Vec3::Y * 0.9, 60.0)?;
        }
        if f.will(&format!("hafen_{n}")) {
            crate::out(&format!("  hafen_{n}: {zahl} Boote im Umkreis von 42 m bei {:.0} {:.0}\n", e.ort.x, e.ort.z));
        }
    }
    // ---- sites, yards
    let krane: Vec<Vec3> = andere.iter().filter(|a| a.0 == Dingart::Baukran).map(|a| a.1).collect();
    let stapler: Vec<Vec3> = alle.iter().filter(|e| e.art == Wagenart::Gabelstapler).map(|e| e.ort).collect();
    let loks: Vec<Vec3> = alle.iter().filter(|e| e.art == Wagenart::Lok).map(|e| e.ort).collect();
    let stege: Vec<Vec3> = l.orte.iter().filter(|o| o.name == "Bootssteg").map(|o| Vec3::new(o.x as f64, boden(land, o.x as f64, o.z as f64), o.z as f64)).collect();
    // (walls without a roof, and a digger before them)
    let rohbau: Vec<Vec3> = l.orte.iter().flat_map(|o| o.bestand.haeuser.iter().filter(|h| h.art == Hausart::Wohnhaus && o.bestand.trakte.get(h.erster as usize).is_some_and(|t| t.dach == Dachform::Ohne)).map(move |h| (o.x + h.x, o.z + h.z)))
        .filter(|p| alle.iter().any(|e| matches!(e.art, Wagenart::Bagger | Wagenart::Radbagger) && (e.ort.x - p.0 as f64).abs() < 18.0 && (e.ort.z - p.1 as f64).abs() < 18.0))
        .map(|p| Vec3::new(p.0 as f64, boden(land, p.0 as f64, p.1 as f64), p.1 as f64)).collect();
    for (was, orte) in [("baustelle", krane), ("rohbau", rohbau), ("yard", stapler), ("gleis", loks), ("see", stege)] {
        let mut da: Vec<Vec3> = Vec::new();
        for o in orte {
            if da.len() >= 8 || da.iter().any(|d| (*d - o).length() < 1500.0) {
                continue;
            }
            let n = da.len();
            da.push(o);
            let e = Eines { ort: o, art: Wagenart::Bagger, hin: [0.0, 1.0] };
            for (name, weit, hoch) in [(format!("{was}_{n}"), 26.0, 30.0), (format!("{was}_{n}_nah"), 15.0, 2.2)] {
                if f.will(&name) {
                    f.von(st, &name, blick(land, &e, weit, hoch, false), o + Vec3::new(0.0, 0.8, 0.0), 55.0)?;
                }
            }
        }
    }
    Ok(())
}
