// t_splitter -- what fire leaves of the trees of a town (game2_core land_boden/schaden.rs `splittern`)
//
//   game2 --test landstrich --teil splitter
//
// One shell: what lies, trunks without a crown, bare trees, brown ones, one after the other outwards, whole ones beyond.  Days and weeks of fire: beside
// ruins hardly one is whole, far from every burst each is; the same every time.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::feuerauftrag::{gefechtsstadt, vorkampf};
use game2_core::flugplatz::Land;
use game2_core::land_boden::Baumrest;
use game2_core::munster::{faellweite, Gelaende};
use game2_core::zerstoerung::Klasse;
use physics::Vec3;

use crate::t_land_boden::{boden, spiel};
use crate::Ctx;

fn stelle(x: f32, z: f32) -> (i32, i32) {
    let ab = |v: f32| landstrich::noise::floor_i(v * 10.0 + 0.5);
    (ab(x), ab(z))
}

pub fn run(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    einer(c, g, land)?;
    let l = land.0;
    let ort = gefechtsstadt(land).ok_or("keine Stadt")?;
    let o = &l.orte[ort];
    for zahl in [3000u32, 20_000] {
        let mut s = spiel(g, &[])?;
        let mut v = crate::app::mit_werk(&|_, _| {}, |w| vorkampf(land, w, ort, zahl));
        let (alt, bytes) = (v.orte.clone(), v.z.ablegen(1));
        let orte: Vec<(f64, f64, f64)> = v.alle.iter().zip(&v.orte).map(|(e, p)| (p.x, p.z, faellweite(e.ladung))).collect();
        let t0 = plat::time_us();
        s.umkaempft(v);
        let ms = (plat::time_us() - t0) as f64 / 1000.0;
        let liegt: alloc::collections::BTreeSet<(i32, i32)> = boden(&mut s).gefallen.iter().map(|f| stelle(f.stamm.x, f.stamm.z)).collect();
        let kahl = boden(&mut s).entkront.clone();
        // ---- the ruins, the bursts by squares of 64 m
        let ruinen: Vec<(f32, f32, f32)> = boden(&mut s).zerstoerung.haeuser().filter(|h| h.0.0 as usize == ort && h.1.klasse >= Klasse::DachWeg).map(|h| { let q = &o.bestand.haeuser[h.0.1 as usize]; (o.x + q.x, o.z + q.z, q.r) }).collect();
        // (whole, brown, bare, a trunk, down): beside a ruin; nowhere near a burst; the rest
        let mut n = [[0u32; 5]; 3];
        for t in o.bestand.baeume.iter().filter(|t| t.hoch > 3.0) {
            let (x, z) = (o.x + t.x, o.z + t.z);
            let nr = stelle(x, z);
            let was = if liegt.contains(&nr) { 4 } else { kahl.get(&nr).map_or(0, |k| match k.2 { Baumrest::Braun => 1, Baumrest::Kahl => 2, Baumrest::Stumpf => 3 }) };
            let naechster = orte.iter().map(|p| { let (a, b) = (p.0 - x as f64, p.1 - z as f64); (a * a + b * b) / (p.2 * p.2) }).fold(f64::MAX, f64::min);
            let ruine = ruinen.iter().any(|r| (r.0 - x).abs() < r.2 + 12.0 && (r.1 - z).abs() < r.2 + 12.0);
            n[if naechster > 26.0 && !ruine { 1 } else if ruine { 0 } else { 2 }][was] += 1;
        }
        c.note(&format!("nach {zahl} Einschlägen ({ms:.0} ms), Bäume heil, braun, kahl, Stamm, umgeworfen: an {} Ruinen {:?}, fern von jedem Einschlag {:?}, dazwischen {:?}", ruinen.len(), n[0], n[1], n[2]));
        let an: u32 = n[0].iter().sum();
        c.check(an > 100 && n[0][0] * 10 < an * if zahl > 10_000 { 1 } else { 3 }, || format!("nach {zahl} Einschlägen stehen an Ruinen noch {} von {an} Bäumen heil", n[0][0]));
        c.check(n[1][1..].iter().sum::<u32>() == 0, || format!("nach {zahl} Einschlägen fern von allen nicht heil: {:?}", n[1]));
        c.check(ms < 4000.0, || format!("{ms:.0} ms für {zahl} Einschläge"));
        let mut s2 = spiel(g, &[])?;
        let mut v = crate::app::mit_werk(&|_, _| {}, |w| vorkampf(land, w, ort, zahl));
        c.check(v.orte == alt, || format!("nach {zahl} Einschlägen beim zweiten Mal andere Orte: {}", v.orte.iter().zip(&alt).filter(|q| q.0 != q.1).count()));
        c.check(v.z.ablegen(1) == bytes, || format!("nach {zahl} Einschlägen beim zweiten Mal andere Schäden an den Häusern"));
        s2.umkaempft(v);
        let b = boden(&mut s2);
        let anders: Vec<_> = b.entkront.iter().filter(|t| kahl.get(t.0) != Some(t.1)).map(|t| (*t.0, t.1.2, kahl.get(t.0).map(|k| k.2))).chain(kahl.iter().filter(|t| !b.entkront.contains_key(t.0)).map(|t| (*t.0, t.1.2, None))).collect();
        let gefallen: alloc::collections::BTreeSet<(i32, i32)> = b.gefallen.iter().map(|f| stelle(f.stamm.x, f.stamm.z)).collect();
        c.check(anders.is_empty() && gefallen == liegt, || format!("nach {zahl} Einschlägen beim zweiten Mal andere Bäume: {} ({:?}), andere liegen: {:?}", anders.len(), &anders[..anders.len().min(6)], gefallen.symmetric_difference(&liegt).take(6).collect::<Vec<_>>()));
    }
    Ok(())
}

/// a wood of middling height near the middle of the land
pub fn waldstueck(land: Land) -> Option<(f64, f64)> {
    let l = land.0;
    for r in 0..60 {
        for k in -r..=r {
            for i in [-r, r] {
                let (x, z) = (landstrich::MITTE + 300.0 * i as f32, 300.0 * k as f32);
                let b = l.staemme([x - 30.0, z - 30.0, x + 30.0, z + 30.0]);
                if b.iter().filter(|s| s.hoch > 10.0).count() > 60 {
                    return Some((x as f64, z as f64));
                }
            }
        }
    }
    None
}

/// one shell of 155 mm beside the wood's trees that stand closest together: from its middle outwards
fn einer(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    let (x, z) = waldstueck(land).ok_or("kein Wald")?;
    let nr = 77;
    let ladung = game2_core::waffen::PZH_155.ladung;
    // (three times the same: a tick's shortest is its own, what else runs on this machine makes others longer.  A tick that is long each time stays long)
    let mut us = [u64::MAX; 2];
    let mut je = [u64::MAX; 240];
    let mut letztes = None;
    for _ in 0..3 {
        let mut s = spiel(g, &[])?;
        let y = boden(&mut s).hoehe(x, z);
        let ort = Vec3::new(x, y + 0.2, z);
        let sim = &mut s.sim;
        let b = s.karte.as_mut().and_then(|k| k.land_boden.as_mut()).ok_or("kein Boden")?;
        let t0 = plat::time_us();
        b.umwerfen(sim, x, z, faellweite(ladung));
        let t1 = plat::time_us();
        b.treffer(sim, ort, -Vec3::Y, ladung, nr, true);
        us = [us[0].min((t1 - t0) as u64), us[1].min((plat::time_us() - t1) as u64)];
        // (its splinters take some ticks)
        for m in &mut je {
            let t0 = plat::time_us();
            s.tick(&crate::t_jet::NICHTS);
            *m = (*m).min((plat::time_us() - t0) as u64);
        }
        letztes = Some(s);
    }
    let mut s = letztes.ok_or("kein Spiel")?;
    let wann = (0..je.len()).max_by_key(|n| je[*n]).unwrap_or(0);
    let laengster = je[wann];
    je.sort_unstable();
    c.note(&format!("umwerfen {} µs, Treffer {} µs; von 240 Takten danach der längste {laengster} µs (Takt {wann}), der mittlere {} µs", us[0], us[1], je[je.len() / 2]));
    let b = s.karte.as_mut().and_then(|k| k.land_boden.as_mut()).ok_or("kein Boden")?;
    let weg = |s: &landstrich::typen::Stamm| { let (a, b) = (s.x as f64 - x, s.z as f64 - z); physics::math::sqrt(a * a + b * b) };
    let mittel = |v: Vec<f64>| (v.len(), v.iter().sum::<f64>() / v.len().max(1) as f64, v.iter().fold(0.0f64, |a, w| a.max(*w)));
    // (what the war did elsewhere before does not count)
    let ringe: Vec<(usize, f64, f64)> = [Baumrest::Stumpf, Baumrest::Kahl, Baumrest::Braun].iter().map(|r| mittel(b.entkront.values().filter(|t| t.2 == *r).map(|t| weg(&t.0)).filter(|w| *w < 70.0).collect())).collect();
    let liegt = mittel(b.gefallen.iter().map(|f| weg(&f.stamm)).collect());
    c.note(&format!("eine 155-mm-Granate im Wald: umgeworfen {} bis {:.1} m, Stämme {} im Mittel {:.1} m, kahl {} bei {:.1} m, braun {} bei {:.1} m, bis {:.1} m", liegt.0, liegt.2, ringe[0].0, ringe[0].1, ringe[1].0, ringe[1].1, ringe[2].0, ringe[2].1, ringe[2].2));
    c.check(ringe.iter().all(|r| r.0 > 0) && ringe[0].1 < ringe[1].1 && ringe[1].1 < ringe[2].1 && liegt.2 < ringe[1].1 && ringe[2].2 < 5.0 * faellweite(ladung) + 0.1, || format!("um einen Einschlag nicht von innen nach außen: umgeworfen {liegt:?}, Stamm, kahl, braun {ringe:?}"));
    c.check(laengster < 2000, || format!("ein Takt nach der Granate dauert {laengster} µs"));
    c.check(b.entkront.keys().all(|n| !b.gefallen.iter().any(|f| stelle(f.stamm.x, f.stamm.z) == *n)), || String::from("ein Baum, den die Granate umwarf, verlor dabei seine Krone"));
    Ok(())
}
