// t_land_autos -- (the region) game2 --test landstrich --teil autos: what gives way in the land (game2_core autos.rs, land_boden.rs)
//
//   where the vehicles stand: none in a house, in another one, on a lane; how many of each kind
//   a battle tank over a parked one; it goes away for a kilometre and comes back: the wreck lies where it was, nobody hangs on it
//   a guard rail holds a light vehicle and gives way to a tank; a fence, a lamp fall where they were met and nowhere else
//   a shell among parked cars; the same twice gives the same

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::autos::{self, Wagenart};
use game2_core::bauart::Art;
use game2_core::flugplatz::Land;
use game2_core::land_boden;
use game2_core::munster::Gelaende;
use game2_core::spiel::{Eingabe, Spiel};
use landstrich::orte::OrtArt;
use landstrich::siedlung::geo::kisten;
use landstrich::typen::{Dingart, Zaunart};
use landstrich::wege::{geraet, Art as Wegart, Streifen};
use physics::math::sqrt;
use physics::Vec3;

use crate::t_land_boden::{boden, gier, lauf, panzer, spiel, wo};
use crate::Ctx;

const NICHTS: Eingabe = crate::t_jet::NICHTS;
const KMH: f64 = 1.0 / 3.6;

pub fn run(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    stehen(c, land);
    let mut s = spiel(g, &[(Art::Leopard, 60.0, 900.0, 0.0), (Art::Jeep, 80.0, 900.0, 0.0), (Art::Boxer, 100.0, 900.0, 0.0)])?;
    ueberfahren(c, &mut s, land)?;
    planken(c, &mut s, land)?;
    zaeune(c, &mut s, land)?;
    let a = beschossen(c, g, land)?;
    let b = beschossen(c, g, land)?;
    c.check(a == b, || format!("Autos: zwei gleiche Läufe gehen auseinander: {a:016x}, {b:016x}"));
    Ok(())
}

/// where they stand
fn stehen(c: &mut Ctx, land: Land) {
    let l = land.0;
    let mut je = [0usize; Wagenart::ZAHL];
    // (of what somebody drove here: in towns, elsewhere)
    let (mut wo, mut grau, mut alt, mut pkw) = ([[0usize; Wagenart::ZAHL]; 2], 0, 0, 0);
    let (mut haus, mut spur, mut wasser, mut trocken, mut gleich, mut alle) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), 0);
    for o in &l.orte {
        let mut v: Vec<(&landstrich::typen::Ding, Wagenart)> = o.bestand.dinge.iter().filter_map(|d| autos::von_ding(o, d).map(|a| (d, a.0))).collect();
        for (d, (a, farbe)) in o.bestand.dinge.iter().filter_map(|d| Some((d, autos::von_ding(o, d)?))) {
            if d.art == Dingart::Auto {
                wo[usize::from(!matches!(o.art, OrtArt::Stadt | OrtArt::Grossstadt))][a as usize] += 1;
                pkw += 1;
                alt += usize::from(farbe >= autos::LACKE);
                grau += usize::from(matches!(farbe % autos::LACKE, 0..=4 | 6 | 9));
            }
        }
        v.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
        for (i, (d, a)) in v.iter().enumerate() {
            alle += 1;
            je[*a as usize] += 1;
            let p = (o.x + d.x, o.z + d.z);
            let m = a.mass().halb;
            if l.dach(p.0, p.1) > 0.0 && d.art != Dingart::Wohnwagen {
                haus.push(p);
            }
            // (a boat floats, everything else stands on dry ground)
            let nass = l.wasser.spiegel(p.0, p.1).is_some_and(|y| y > l.hoehe(p.0, p.1) + 0.3);
            if a.mass().tief > 0.0 {
                if !nass {
                    trocken.push((p, a.mass().name, o.art, l.wasser.spiegel(p.0, p.1).map(|y| y - l.hoehe(p.0, p.1))));
                }
            } else {
                if nass {
                    wasser.push((p, a.mass().name));
                }
            }
            // (a bus at its stop and what broke down on a motorway's shoulder stand on a carriageway)
            let darf = matches!(d.art, Dingart::Bus | Dingart::Bagger) || landstrich::abgestellt::ist_streifen(o) || landstrich::sperren::ist(o);
            if !darf && l.wege.an(p.0, p.1).is_some_and(|s| s.was == Streifen::Fahrbahn) {
                spur.push(p);
            }
            for (e, b) in v[i + 1..].iter().take_while(|e| e.0.x < d.x + 10.0) {
                let n = b.mass().halb;
                if matches!(d.art, Dingart::Lastwagen | Dingart::Bus) || matches!(e.art, Dingart::Lastwagen | Dingart::Bus) {
                    if kisten((d.x, d.z), d.hin, m[2] as f32, m[0] as f32, (e.x, e.z), e.hin, n[2] as f32, n[0] as f32, 0.05) {
                        gleich.push((p, a.mass().name, b.mass().name));
                    }
                }
            }
        }
    }
    c.note(&format!("Anhänger nach Orten: {:?}", [OrtArt::Grossstadt, OrtArt::Stadt, OrtArt::Dorf, OrtArt::Weiler, OrtArt::Einzel, OrtArt::Stuetzpunkt].map(|a| l.orte.iter().filter(|o| o.art == a).map(|o| o.bestand.dinge.iter().filter(|d| d.art == Dingart::Anhaenger).count()).sum::<usize>())));
    c.note(&format!("{alle} stehengelassene Fahrzeuge: {}", Wagenart::ALLE.iter().map(|a| format!("{} {}", a.mass().name.trim_start_matches("zivil_"), je[*a as usize])).collect::<Vec<_>>().join(", ")));
    c.check(haus.len() * 400 < alle, || format!("{} Fahrzeuge in Häusern: {:?}", haus.len(), &haus[..haus.len().min(6)]));
    c.check(spur.is_empty(), || format!("{} Fahrzeuge auf Fahrbahnen: {:?}", spur.len(), &spur[..spur.len().min(6)]));
    c.check(gleich.is_empty(), || format!("{} Lastwagen und Busse stehen in anderen: {:?}", gleich.len(), &gleich[..gleich.len().min(6)]));
    c.check(wasser.is_empty(), || format!("{} Fahrzeuge im Wasser: {:?}", wasser.len(), &wasser[..wasser.len().min(6)]));
    c.check(trocken.is_empty(), || format!("{} Boote auf dem Trockenen: {:?}", trocken.len(), &trocken[..trocken.len().min(16)]));
    // ---- a mixture as on real streets: no kind everywhere, most of them silver, grey, black or white, some old; taxis and patrol cars only in towns
    for (n, w) in wo.iter().enumerate() {
        let summe = w.iter().sum::<usize>().max(1);
        let (viel, a) = Wagenart::ALLE.iter().map(|a| (w[*a as usize] * 100 / summe, a)).max_by_key(|q| q.0).unwrap_or((0, &Wagenart::Kompakt));
        c.check(viel <= 30, || format!("{viel} % der Autos ({}) sind {}", if n == 0 { "Städte" } else { "Dörfer" }, a.mass().name));
    }
    c.check(wo[1][Wagenart::Taxi as usize] + wo[1][Wagenart::Streifenwagen as usize] == 0, || String::from("Taxis oder Streifenwagen auf den Dörfern"));
    let (g, a) = (grau * 100 / pkw.max(1), alt * 100 / pkw.max(1));
    c.note(&format!("{pkw} Autos: {g} % grau, schwarz oder weiß, {a} % verwittert"));
    c.check((60..=80).contains(&g) && (20..=45).contains(&a), || format!("Farben: {g} % unbunt, {a} % verwittert"));
    c.check(Wagenart::ALLE.iter().all(|a| je[*a as usize] > 0), || format!("nicht jede Art kommt vor: {je:?}"));
}

/// a place, a way through it: nothing but ground along it from `a` to `b` (m)
fn frei(land: Land, p: Vec3, d: [f64; 2], a: f64, b: f64, breit: f64) -> bool {
    let mut s = a;
    while s <= b {
        for q in [-breit, 0.0, breit] {
            let (x, z) = ((p.x + d[0] * s - d[1] * q) as f32, (p.z + d[1] * s + d[0] * q) as f32);
            if land.0.dach(x, z) > 0.0 || land.0.wasser.spiegel(x, z).is_some() || (land_boden::fest(land, x as f64, z as f64) - p.y).abs() > 1.2 {
                return false;
            }
        }
        s += 1.0;
    }
    true
}

/// vehicle i before a place, on its way there -> its speed there and `nach` ticks later
fn anfahrt(s: &mut Spiel, land: Land, i: usize, p: Vec3, d: [f64; 2], weit: f64, tempo: f64, takte: u32) -> Vec<f64> {
    let von = Vec3::new(p.x - d[0] * weit, 0.0, p.z - d[1] * weit);
    let von = Vec3::new(von.x, land_boden::fest(land, von.x, von.z) + 0.12, von.z);
    s.versetzen(i, von, gier(von, [p.x, p.z]));
    s.benutzen(&format!("panzer:{i}"));
    lauf(s, 50, &NICHTS);
    if let Some(q) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(i)) {
        q.fahrt = tempo;
        let k = q.koerper;
        s.sim.set_velocity(k, Vec3::new(d[0] * tempo, 0.0, d[1] * tempo), Vec3::ZERO);
    }
    (0..takte).map(|_| {
        s.tick(&Eingabe { vor: 0.55, ..NICHTS });
        s.sim.velocity(panzer(s, i).koerper).map_or(0.0, |v| sqrt(v.0.x * v.0.x + v.0.z * v.0.z))
    }).collect()
}

fn ueberfahren(c: &mut Ctx, s: &mut Spiel, land: Land) -> Result<(), String> {
    let l = land.0;
    let stellen: Vec<(autos::Nr, Vec3, Wagenart, [f64; 2])> = l.orte.iter().enumerate().filter(|o| matches!(o.1.art, OrtArt::Stadt | OrtArt::Grossstadt)).flat_map(|(n, o)| {
        o.bestand.dinge.iter().enumerate().filter(|d| d.1.art == Dingart::Auto).filter_map(move |(i, d)| {
            let (art, _, lage) = land_boden::wagen(land, o, d)?;
            let q = [-d.hin.1 as f64, d.hin.0 as f64];
            // (alone: nobody within some metres of its way)
            let allein = o.bestand.dinge.iter().enumerate().all(|(k, e)| k == i || autos::von_ding(o, e).is_none() || { let (x, z) = ((e.x - d.x) as f64, (e.z - d.z) as f64); (x * q[1] - z * q[0]).abs() > 5.5 || (x * q[0] + z * q[1]).abs() > 30.0 });
            (art != Wagenart::Motorrad && allein && frei(land, lage.pos, q, -22.0, 26.0, 2.2)).then_some(((n as u16, i as u32), lage.pos, art, q))
        }).take(2)
    }).take(8).collect();
    // ---- the first of them that it meets with both its tracks (a kerb, a lamp may turn it aside)
    let mut gut = None;
    for (nr, ort, art, d) in stellen {
        let v = anfahrt(s, land, 0, ort, d, 14.0, 40.0 * KMH, 120);
        let Some(w) = s.autos.wagen.get(&nr) else { continue };
        let mittel = w.delle.h.iter().flatten().map(|h| *h as f64).sum::<f64>() / (autos::NX * autos::NZ) as f64;
        if mittel < 0.62 * art.mass().ganz().iter().flatten().map(|h| *h as f64).sum::<f64>() / (autos::NX * autos::NZ) as f64 {
            gut = Some((nr, ort, art, d, v, w.delle.hoechste()));
            break;
        }
    }
    let (nr, ort, art, d, v, hoch) = gut.ok_or("kein Auto allein auf einem Platz, das er ganz trifft")?;
    let (vor, min) = (v[20], v.iter().fold(f64::MAX, |a, b| a.min(*b)));
    c.note(&format!("Leopard über {} bei {:.0}, {:.0}: {:.0} -> {:.0} km/h; es ist noch {:.2} m hoch, {} berührt; alle 0,17 s: {}", art.mass().name, ort.x, ort.z, vor / KMH, min / KMH, hoch, s.autos.wagen.len(), v.iter().step_by(10).map(|v| format!("{:.0}", v / KMH)).collect::<Vec<_>>().join(" ")));
    c.check(min < 0.85 * vor && min > 0.15 * vor && v[119] > 2.0, || format!("{:.0} -> {:.0} -> {:.0} km/h", vor / KMH, min / KMH, v[119] / KMH));
    c.check(boden(s).ist_platt(nr.0 as usize, false, nr.1 as usize, 0), || String::from("das Land hat das Auto noch"));
    let lage = w_lage(s, nr);
    // ---- far away: its ground goes, it stays what it is
    let fort = Vec3::new(60.0, land_boden::fest(land, 60.0, 900.0) + 0.1, 900.0);
    for i in 0..3 {
        s.versetzen(i, fort + Vec3::new(20.0 * i as f64, 0.0, 0.0), 0.0);
    }
    lauf(s, 60 * 30, &NICHTS);
    let da = boden(s).da(ort.x, ort.z, 2.0);
    c.check(!da && (w_lage(s, nr) - lage).length() < 0.05, || format!("ohne Boden: {da}, {:.2} m weiter", (w_lage(s, nr) - lage).length()));
    // ---- a wheeled carrier over what is left of it, on the same way
    let v = anfahrt(s, land, 2, ort, d, 14.0, 25.0 * KMH, 220);
    let min = v[30..].iter().fold(f64::MAX, |a, b| a.min(*b));
    c.note(&format!("Boxer über den Rest: {:.0} -> {:.0} km/h", v[20] / KMH, min / KMH));
    c.check(v[219] > 1.5 || (wo(s, 2) - ort).length() > 6.0, || format!("der Boxer hängt am Rest: {:.1} km/h", v[219] / KMH));
    Ok(())
}

fn w_lage(s: &Spiel, nr: autos::Nr) -> Vec3 {
    s.autos.wagen.get(&nr).map_or(Vec3::ZERO, |w| w.lage.pos)
}

fn planken(c: &mut Ctx, s: &mut Spiel, land: Land) -> Result<(), String> {
    let l = land.0;
    // ---- a motorway on nearly level ground
    let (kn, m, r) = l.wege.kanten.iter().enumerate().filter(|k| k.1.art == Wegart::Autobahn && k.1.lang() > 500.0).find_map(|(n, k)| {
        (4..(k.lang() / 40.0) as i32 - 4).map(|i| 40.0 * i as f32).find_map(|t| {
            let p = k.ort(t, 0.0);
            let (x, z) = (k.um.0 + p.0, k.um.1 + p.1);
            let r = k.richtung(t);
            let o = Vec3::new(x as f64, land_boden::fest(land, x as f64, z as f64), z as f64);
            let q = [r.1 as f64, -r.0 as f64];
            let gerade = (k.richtung(t + 30.0).0 - k.richtung(t - 30.0).0).abs() < 0.01;
            let leer = l.orte.iter().filter(|o| landstrich::abgestellt::ist_streifen(o)).all(|e| (e.x - x).abs() + (e.z - z).abs() > 200.0);
            (!k.oben(t) && gerade && leer && frei(land, o, q, -13.0, 13.0, 3.0)).then_some((n as u32, o, r))
        })
    }).ok_or("keine Autobahn")?;
    let q = [r.1 as f64, -r.0 as f64];
    // ---- askew at it with a light one: it stays on its side
    let (si, co) = physics::math::sincos(0.45);
    let schraeg = [r.0 as f64 * co + q[0] * si, r.1 as f64 * co + q[1] * si];
    let v = anfahrt(s, land, 1, m, schraeg, 16.0, 45.0 * KMH, 160);
    let ab = |s: &Spiel, i: usize| { let p = wo(s, i); (p.x - m.x) * q[0] + (p.z - m.z) * q[1] };
    c.note(&format!("Wolf schräg gegen die Mittelplanke: {:.0} -> {:.0} km/h, {:.1} m neben ihr", v[20] / KMH, v[159] / KMH, ab(s, 1)));
    c.check(ab(s, 1) < 0.0, || format!("der Wolf ist durch die Leitplanke: {:.1} m", ab(s, 1)));
    c.check(boden(s).rand.planken.is_empty(), || format!("{} Stücke liegen", boden(s).rand.planken.len()));
    s.versetzen(1, Vec3::new(80.0, land_boden::fest(land, 80.0, 900.0) + 0.1, 900.0), 0.0);
    // ---- square through it with a tank
    let v = anfahrt(s, land, 0, m, q, 12.0, 40.0 * KMH, 130);
    let n = boden(s).rand.planken.keys().filter(|p| p.0 == kn && p.1 & 3 == geraet::ZWISCHEN).count();
    c.note(&format!("Leopard durch die Mittelplanke: {:.0} -> {:.0} km/h, {n} Stücke umgelegt, {} Meter am Rand", v[10] / KMH, v.iter().fold(f64::MAX, |a, b| a.min(*b)) / KMH, boden(s).rand.meter.len()));
    c.check((1..=3).contains(&n) && ab(s, 0) > 1.0, || format!("{n} Stücke, {:.1} m hinter ihr", ab(s, 0)));
    Ok(())
}

fn zaeune(c: &mut Ctx, s: &mut Spiel, land: Land) -> Result<(), String> {
    let l = land.0;
    let (ort, nr, teil, m, d, zahl) = l.orte.iter().enumerate().filter(|o| matches!(o.1.art, OrtArt::Dorf | OrtArt::Stadt)).find_map(|(n, o)| {
        o.bestand.zaeune.iter().enumerate().filter(|z| matches!(z.1.art, Zaunart::Latten | Zaunart::Maschen)).find_map(|(k, z)| {
            z.punkte.windows(2).enumerate().find_map(|(t, w)| {
                let (dx, dz) = ((w[1].0 - w[0].0) as f64, (w[1].1 - w[0].1) as f64);
                let lang = sqrt(dx * dx + dz * dz);
                let (x, z2) = ((o.x + 0.5 * (w[0].0 + w[1].0)) as f64, (o.z + 0.5 * (w[0].1 + w[1].1)) as f64);
                let m = Vec3::new(x, land_boden::fest(land, x, z2), z2);
                let d = [-dz / lang.max(1e-6), dx / lang.max(1e-6)];
                (lang > 18.0 && frei(land, m, d, -14.0, 16.0, 2.2)).then_some((n as u16, k as u32, t, m, d, land_boden::stuecke(z, t)))
            })
        })
    }).ok_or("kein Zaun")?;
    let v = anfahrt(s, land, 0, m, d, 11.0, 30.0 * KMH, 110);
    let um = (0..zahl).filter(|i| boden(s).ist_platt(ort as usize, true, nr as usize, land_boden::stueck(teil, *i) as usize)).count();
    c.note(&format!("Leopard durch einen Zaun: {um} von {zahl} Stücken liegen, {:.0} -> {:.0} km/h", v[10] / KMH, v[109] / KMH));
    c.check(um >= 1 && (um as u32) < zahl, || format!("{um} von {zahl} Stücken"));
    // ---- a lamp
    let (ort, nr, p, d) = l.orte.iter().enumerate().filter(|o| matches!(o.1.art, OrtArt::Stadt)).find_map(|(n, o)| {
        o.bestand.dinge.iter().enumerate().filter(|d| d.1.art == Dingart::Laterne).find_map(|(k, d)| {
            let (x, z) = ((o.x + d.x) as f64, (o.z + d.z) as f64);
            let p = Vec3::new(x, land_boden::fest(land, x, z), z);
            let q = [-d.hin.1 as f64, d.hin.0 as f64];
            frei(land, p, q, -14.0, 14.0, 2.2).then_some((n as u16, k as u32, p, q))
        })
    }).ok_or("keine Laterne")?;
    anfahrt(s, land, 0, p, d, 11.0, 30.0 * KMH, 110);
    let g = boden(s).umgelegt();
    c.check(g.0.gekippt.iter().any(|g| (g.0, g.1) == (ort, nr)) || g.1.iter().any(|g| (g.0, g.1) == (ort, nr) && g.3 > 0.3), || format!("die Laterne bei {:.0}, {:.0} steht noch: {g:?}", p.x, p.z));
    Ok(())
}

/// a shell bursts among parked cars, a tank drives over two of them -> the sum of all that is left
fn beschossen(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<u64, String> {
    let l = land.0;
    let ort = l.orte.iter().filter(|o| o.art == OrtArt::Grossstadt).find_map(|o| o.bestand.dinge.iter().filter(|d| d.art == Dingart::Auto).find_map(|d| {
        let n = o.bestand.dinge.iter().filter(|e| e.art == Dingart::Auto && (e.x - d.x) * (e.x - d.x) + (e.z - d.z) * (e.z - d.z) < 36.0).count();
        let (_, _, lage) = land_boden::wagen(land, o, d)?;
        (n > 3 && frei(land, lage.pos, [d.hin.0 as f64, d.hin.1 as f64], -20.0, 14.0, 2.0)).then_some((lage.pos, [d.hin.0 as f64, d.hin.1 as f64]))
    })).ok_or("kein voller Parkplatz")?;
    let mut s = spiel(g, &[(Art::Leopard, 60.0, 900.0, 0.0)])?;
    let (p, d) = ort;
    let von = Vec3::new(p.x - d[0] * 17.0, 0.0, p.z - d[1] * 17.0);
    s.versetzen(0, Vec3::new(von.x, land_boden::fest(land, von.x, von.z) + 0.12, von.z), gier(von, [p.x, p.z]));
    lauf(&mut s, 90, &NICHTS);
    {
        let Spiel { autos, sim, laute, karte, .. } = &mut s;
        autos.beschuss(sim, karte.as_mut().and_then(|k| k.land_boden.as_mut()), p + Vec3::new(1.2, 0.3, 0.4), Vec3::new(0.0, -1.0, 0.0), 9.0, 1.0, laute);
    }
    lauf(&mut s, 60, &NICHTS);
    let kaputt = s.autos.wagen.values().filter(|w| w.delle.glas != 0).count();
    let feuer = s.autos.wagen.values().filter(|w| w.delle.feuer > 0.0).count();
    lauf(&mut s, 60 * 8, &Eingabe { vor: 1.0, ..NICHTS });
    let flach = s.autos.wagen.values().filter(|w| w.delle.hoechste() < 0.8).count();
    c.note(&format!("eine Granate auf einem Parkplatz: {kaputt} Autos ohne Scheiben, {feuer} brennen; der Leopard fährt hindurch: {} berührt, {flach} niedrig, {:.0} km/h", s.autos.wagen.len(), s.sim.velocity(panzer(&s, 0).koerper).map_or(0.0, |v| v.0.length()) / KMH));
    c.check(kaputt >= 3 && feuer >= 1 && feuer < kaputt, || format!("{kaputt} kaputt, {feuer} brennen"));
    Ok(crate::t_autos::summe(&s))
}
