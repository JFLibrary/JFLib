// t_land_schliff -- (the region) game2 --test landstrich: places where a week of playing finds what single drives miss.  Parts (--teil NAME):
//
//   auffahrt   a tank, a wheeled carrier, a lorry onto a hundred bridges and down on the other side, in the lane one drives in: none hangs on a parapet
//   haufen     over heaps of sand and dung: a tank and a carrier get over each
//   masten     which way lamps fall that a tank pushes: on no parked car, where there is any other way
//   wracks     a hundred jets come down between the houses of towns, at many speeds: what is left of each lies on the ground, not under it
//
// (wracks: --je N: every N-th only, --ab N: from this one on; auffahrt: --nr 9,24: only these; --spur: how each goes on, twice a second)

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bauart::Art;
use game2_core::flugplatz::Land;
use game2_core::land_boden;
use game2_core::munster::{self, Gelaende};
use game2_core::spiel::Spiel;
use landstrich::orte::OrtArt;
use physics::math::{atan2, sincos, sqrt};
use physics::{Quat, Vec3};

use crate::t_jet::{zeigen, NICHTS};
use crate::t_land_boden::{lauf, panzer, spiel};
use crate::Ctx;

fn zahl(n: &str, sonst: usize) -> usize {
    crate::arg(n).and_then(|v| v.parse().ok()).unwrap_or(sonst)
}

/// how far a vehicle's middle lies over the land's surface (the lower corner of its hull may well be in it by a hand)
fn ueber(s: &Spiel, g: &Gelaende, k: usize) -> f64 {
    let p = panzer(s, k);
    let m = p.lage(&s.sim).transform_point(p.bau.mitte);
    m.y - g.hoehe(m.x, m.z)
}

pub fn wracks(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    let jet = Art::ALLE.into_iter().find(|a| a.jet().is_some_and(|w| !w.schwebt) && crate::t_abwurf::ladungen(*a).is_empty()).ok_or("kein Jet")?;
    let orte: Vec<_> = land.0.orte.iter().filter(|o| matches!(o.art, OrtArt::Stadt | OrtArt::Grossstadt) && o.bestand.haeuser.len() > 200).collect();
    let (mut tief, mut lebt, mut rollt, mut n) = (Vec::new(), 0, 0, 0);
    let mut am_tiefsten = 0.0f64;
    for k in (zahl("--ab", 0)..100).step_by(zahl("--je", 1).max(1)) {
        let w = |q: u64| munster::wurf(k as i64, 31, 760 + q);
        let o = orte[(w(1) * orte.len() as f64) as usize % orte.len()];
        let h = &o.bestand.haeuser[(w(2) * o.bestand.haeuser.len() as f64) as usize % o.bestand.haeuser.len()];
        let (sn, cs) = sincos(w(3) * core::f64::consts::TAU);
        let hin = Vec3::new(sn, 0.0, cs);
        // (into the gap beside it: a little past its wall)
        let r = h.r as f64 + 6.0;
        let ziel = Vec3::new((o.x + h.x) as f64 + r * hin.z, 0.0, (o.z + h.z) as f64 - r * hin.x);
        let boden = g.hoehe(ziel.x, ziel.z);
        let tempo = [45.0, 80.0, 130.0, 200.0][k % 4];
        let von = Vec3::new(ziel.x, boden, ziel.z) - hin * 110.0 + Vec3::new(0.0, 34.0, 0.0);
        let mut s = spiel(g, &[(jet, -981.0, 420.0, 0.0)])?;
        crate::t_abwurf::in_der_luft(&mut s, 0, von, tempo)?;
        let rot = Quat::from_axis_angle(Vec3::Y, atan2(hin.x, hin.z));
        let (koerper, mitte) = { let p = panzer(&s, 0); (p.koerper, p.bau.mitte) };
        s.sim.set_iso(koerper, physics::Iso::new(von + rot.rotate(mitte), rot));
        s.sim.set_velocity(koerper, (hin - Vec3::new(0.0, 0.29, 0.0)) * tempo, Vec3::ZERO);
        let kurs = atan2(hin.x, -hin.z) * 57.3;
        for _ in 0..60 * 12 {
            if panzer(&s, 0).zerstoert() || panzer(&s, 0).schaden.struktur <= 0.0 {
                break;
            }
            zeigen(&mut s, kurs, -16.0);
            s.tick(&NICHTS);
        }
        let (mut unten, mut still) = (f64::MAX, false);
        for t in 0..70 {
            lauf(&mut s, 30, &NICHTS);
            let u = ueber(&s, g, 0);
            unten = unten.min(u);
            let v = s.sim.velocity(panzer(&s, 0).koerper).map_or(0.0, |v| v.0.length());
            if crate::flag("--spur") {
                let l = panzer(&s, 0).lage(&s.sim).pos;
                crate::out(&format!("    {k}: {:.1} {:.1} {:.1}, Mitte {u:.2} über dem Boden, {v:.2} m/s, neigt sich {:.0}\n", l.x, l.y, l.z, crate::t_panzer::neigung(&panzer(&s, 0).lage(&s.sim))));
            }
            if v < 0.3 && t > 12 {
                still = true;
                break;
            }
        }
        n += 1;
        lebt += u32::from(!panzer(&s, 0).zerstoert());
        rollt += u32::from(!still);
        am_tiefsten = am_tiefsten.min(unten);
        if unten < -0.35 {
            tief.push(format!("Nr. {k} in {} bei {:.0}, {:.0} mit {tempo:.0} m/s: {unten:.1} m unter dem Boden", o.name, ziel.x, ziel.z));
        }
    }
    c.note(&format!("{}: {n} Abstürze zwischen Häusern, {} davon unter dem Boden, {rollt} nach 35 s noch in Bewegung, {lebt} heil, am tiefsten {am_tiefsten:.2} m", jet.name(), tief.len()));
    for t in tief.iter().take(12) {
        c.note(&format!("  {t}"));
    }
    c.check(tief.is_empty(), || format!("{} von {n} Wracks sinken zwischen Häusern in den Boden", tief.len()));
    Ok(())
}

/// along these points, no faster than `tempo` -> did it get there, how long it stood, how far it leaned, where it was then
fn fahrt(g: &Arc<Gelaende>, land: Land, art: Art, weg: &[[f64; 2]], tempo: f64) -> Result<(crate::t_land_boden::Fahrt, f64), String> {
    let (a, b, z) = (weg[0], weg[1], weg[weg.len() - 1]);
    let mut s = spiel(g, &[(art, a[0], a[1], crate::t_land_boden::gier(Vec3::new(a[0], 0.0, a[1]), b))])?;
    let f = crate::t_land_boden::fahren(&mut s, g, land, Some(weg), z, tempo);
    let heil = panzer(&s, 0).schaden.struktur;
    Ok((f, heil))
}

pub fn auffahrt(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    use landstrich::wege::{Art as W, Kante};
    let w = &land.0.wege;
    // ---- every bridge on a road one drives, with the ways to both its ends (over the next junction too, straight on)
    let mut orte: Vec<(usize, [f32; 2])> = Vec::new();
    for (n, k) in w.kanten.iter().enumerate().filter(|k| k.1.strasse() && !k.1.gesperrt && !matches!(k.1.art, W::Autobahn | W::Rampe | W::Waldweg | W::Feldweg)) {
        for h in &k.hoch {
            if !k.unter.iter().any(|u| u[0] < h[1] && u[1] > h[0]) && h[1] - h[0] > 5.0 {
                orte.push((n, *h));
            }
        }
    }
    let frei = |k: &Kante| k.strasse() && !k.gesperrt && !matches!(k.art, W::Autobahn | W::Rampe | W::Waldweg | W::Feldweg);
    // (straight on over a junction: the arm that leads least aside)
    let weiter = |n: usize, vor: bool| -> Option<(u32, bool)> {
        let k = &w.kanten[n];
        let kn = w.knoten.get(k.knoten[usize::from(vor)] as usize)?;
        let r = k.richtung(if vor { k.lang() - 0.5 } else { 0.5 });
        let r = if vor { r } else { (-r.0, -r.1) };
        kn.arme.iter().filter(|a| a.kante as usize != n && a.mit && frei(&w.kanten[a.kante as usize])).map(|a| { let d = w.arm(a).weg(); (d.0 * r.0 + d.1 * r.1, a) }).filter(|a| a.0 > 0.3).max_by(|a, b| a.0.total_cmp(&b.0)).map(|a| (a.1.kante, !a.1.hinten))
    };
    // (--bei X,Z: only the one there)
    if let Some(v) = crate::arg("--bei").map(|v| v.split(',').filter_map(|v| v.parse().ok()).collect::<Vec<f32>>()).filter(|v| v.len() == 2) {
        orte.retain(|&(n, h)| { let k = &w.kanten[n]; let p = k.ort(0.5 * (h[0] + h[1]), 0.0); (k.um.0 + p.0 - v[0]).abs().max((k.um.1 + p.1 - v[1]).abs()) < 5.0 });
    }
    let je = (orte.len() / 100).max(1);
    // (who bumps against a parapet once backs up and goes on; nobody hangs there, nobody ends beside it on the bank)
    let (mut funde, mut haengt) = (Vec::new(), 0u32);
    let mut zahlen = [(0u32, 0.0f64); 3];
    let arten = [Art::Leopard, Art::Boxer, Art::LkwHx];
    let mut n = 0;
    for (i, &(k, h)) in orte.iter().step_by(je).take(100).enumerate() {
        // (--nr 9,24: only these)
        if crate::arg("--nr").is_some_and(|v| !v.split(',').any(|v| v.parse() == Ok(i))) {
            continue;
        }
        // (every other one the other way)
        let vor = i % 2 == 0;
        let e = &w.kanten[k];
        let mut route: Vec<(u32, bool)> = alloc::vec![(k as u32, vor)];
        if h[0] < 60.0 && let Some((q, r)) = weiter(k, false) {
            if vor { route.insert(0, (q, !r)) } else { route.push((q, r)) }
        }
        if e.lang() - h[1] < 60.0 && let Some((q, r)) = weiter(k, true) {
            if vor { route.push((q, r)) } else { route.insert(0, (q, !r)) }
        }
        let alle: Vec<[f64; 2]> = w.linie(&route, 5.0).into_iter().map(|p| [p.0 as f64, p.1 as f64]).collect();
        // (60 m before it to 60 m behind it)
        let m = [0.0f32, 0.25, 0.5, 0.75, 1.0].map(|t| { let p = e.ort(h[0] + (h[1] - h[0]) * t, 0.0); [(e.um.0 + p.0) as f64, (e.um.1 + p.1) as f64] });
        let r = 0.125 * (h[1] - h[0]) as f64 + 60.0;
        let nah = |p: &[f64; 2]| m.iter().any(|m| (p[0] - m[0]) * (p[0] - m[0]) + (p[1] - m[1]) * (p[1] - m[1]) < r * r);
        let (Some(a), Some(z)) = (alle.iter().position(nah), alle.iter().rposition(nah)) else { continue };
        // (he begins and ends where the road lies on the ground, not on the next bridge or below it, and not at the region's wall)
        let unten = |p: &[f64; 2]| w.an(p[0] as f32, p[1] as f32).is_some_and(|s| s.y.is_nan() || (s.y as f64 - g.hoehe(p[0], p[1])).abs() < 0.4) && land.0.netz.bruecken.iter().all(|b| b.linie.iter().all(|q| (q.0 .0 as f64 - p[0]).abs() + (q.0 .1 as f64 - p[1]).abs() > 14.0));
        let (Some(a), Some(z)) = ((0..=a).rev().take(40).find(|&i| unten(&alle[i])), (z..alle.len()).take(40).find(|&i| unten(&alle[i]))) else { continue };
        let weg = &alle[a..=z];
        // (nor where the game itself holds back who drives out of the region: land_spiel.rs)
        if weg.len() < 8 || !weg.iter().all(|p| land_boden::im_land(p[0], p[1], 150.0) && game2_core::land_spiel::draussen(Vec3::new(p[0], 0.0, p[1])).0 <= 0.0) {
            continue;
        }
        n += 1;
        for (q, art) in arten.into_iter().enumerate() {
            let (f, heil) = fahrt(g, land, art, weg, 12.0)?;
            zahlen[q] = (zahlen[q].0 + u32::from(f.da && f.steht < 2.5), zahlen[q].1.max(f.kippt));
            haengt += u32::from(!f.da || f.steht > 30.0 || f.kippt > 24.0 || heil < 0.95);
            if !f.da || f.steht >= 2.5 || f.kippt > 24.0 || heil < 0.95 {
                funde.push(format!("{} auf Nr. {i} bei {:.0}, {:.0} ({:?}, {:.0} m): da {}, steht {:.1} s, zuerst bei {:.1}, {:.1}, {:.0} Grad schief bei {:.0?}, {:.0} % heil", art.name(), m[2][0], m[2][1], e.klasse, h[1] - h[0], f.da, f.steht, f.fest_bei[0], f.fest_bei[1], f.kippt, f.kippt_bei, 100.0 * heil));
            }
        }
    }
    c.note(&format!("{} Brücken an Straßen, {n} davon gefahren: {}", orte.len(), arten.iter().zip(zahlen).map(|(a, z)| format!("{} über {}, höchstens {:.0} Grad schief", a.name(), z.0, z.1)).collect::<Vec<_>>().join("; ")));
    for f in funde.iter().take(20) {
        c.note(&format!("  {f}"));
    }
    c.check(haengt == 0 && funde.len() <= 6 && n > 80 || crate::arg("--nr").or(crate::arg("--bei")).is_some(), || format!("{} Fahrten über {n} Brücken gehen nicht glatt, {haengt} davon hängen fest, kommen nicht an oder stehen schief", funde.len()));
    Ok(())
}

pub fn haufen(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    use landstrich::typen::Dingart;
    let l = land.0;
    let mut n = [0u32; 2];
    let mut funde = Vec::new();
    for (k, was) in [Dingart::Schuettgut, Dingart::Misthaufen].into_iter().enumerate() {
        for o in &l.orte {
            for d in o.bestand.dinge.iter().filter(|d| d.art == was) {
                if n[k] >= 8 {
                    break;
                }
                let m = [(o.x + d.x) as f64, (o.z + d.z) as f64];
                // (a way over it from which nothing else keeps him)
                let frei = (0..24).map(|i| { let (s, c) = sincos(i as f64 * core::f64::consts::PI / 12.0); [s, c] }).find(|r| (-9..=9).all(|i| [-2.4f64, 0.0, 2.4].iter().all(|q| {
                    let t = 2.0 * i as f64;
                    let (x, z) = ((m[0] + r[0] * t + r[1] * q) as f32, (m[1] + r[1] * t - r[0] * q) as f32);
                    l.dach(x, z) == 0.0 && !l.wasser.nass(x, z, 1.0) && (l.hoehe(x, z) - l.hoehe(m[0] as f32, m[1] as f32)).abs() < 1.6 && o.bestand.dinge.iter().all(|e| core::ptr::eq(e, d) || (e.x + o.x - x) * (e.x + o.x - x) + (e.z + o.z - z) * (e.z + o.z - z) > 16.0)
                        && o.bestand.zaeune.iter().all(|z2| z2.punkte.windows(2).all(|w| landstrich::lot(x - o.x, z - o.z, w[0].0, w[0].1, w[1].0, w[1].1)[0] > 9.0)) && o.bestand.baeume.iter().all(|b| (b.x + o.x - x) * (b.x + o.x - x) + (b.z + o.z - z) * (b.z + o.z - z) > 9.0)
                })) && { let h = |t: f64| g.hoehe(m[0] + r[0] * t, m[1] + r[1] * t); (h(16.0) - h(-16.0)).abs() < 1.0 });
                let Some(r) = frei else { continue };
                n[k] += 1;
                for art in [Art::Leopard, Art::Boxer] {
                    let weg: Vec<[f64; 2]> = (0..=17).map(|i| { let t = -17.0 + 3.0 * i as f64; [m[0] + r[0] * t, m[1] + r[1] * t] }).collect();
                    let (f, _) = fahrt(g, land, art, &weg, 5.0)?;
                    if !f.da || f.steht > 2.0 {
                        funde.push(format!("{} über {was:?} bei {:.0}, {:.0}: da {}, steht {:.1} s, {:.0} Grad", art.name(), m[0], m[1], f.da, f.steht, f.kippt));
                    }
                }
            }
        }
    }
    c.note(&format!("über {} Haufen Schüttgut und {} Misthaufen gefahren, {} Mal nicht hinüber", n[0], n[1], funde.len()));
    for f in funde.iter().take(10) {
        c.note(&format!("  {f}"));
    }
    c.check(funde.is_empty(), || format!("{} von {} Fahrten über Haufen misslingen", funde.len(), 2 * (n[0] + n[1])));
    // (a yard's heaps have little room about them: in some lands only one lies free)
    c.check(n[0] >= 1 && n[1] >= 4 && n[0] + n[1] >= 8, || format!("nur {} Haufen Schüttgut und {} Misthaufen liegen so frei, dass man darüberfahren kann: zu wenige zum Prüfen", n[0], n[1]));
    Ok(())
}

pub fn masten(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    use landstrich::typen::Dingart;
    let l = land.0;
    let mut s = spiel(g, &[])?;
    let b = crate::t_land_boden::boden(&mut s);
    let (mut n, mut drauf, mut vorher, mut rueck) = (0, 0, 0, 0);
    for (nr, o) in l.orte.iter().enumerate().filter(|o| matches!(o.1.art, OrtArt::Stadt | OrtArt::Grossstadt)) {
        let wagen: Vec<_> = o.bestand.dinge.iter().filter_map(|d| game2_core::land_boden::wagen(land, o, d)).map(|(a, _, i)| (a.mass().halb, i)).collect();
        for (q, d) in o.bestand.dinge.iter().enumerate().filter(|d| d.1.art == Dingart::Laterne).step_by(29) {
            let f = Vec3::new((o.x + d.x) as f64, 0.0, (o.z + d.z) as f64);
            let trifft = |r: [f64; 2]| (2..=18).any(|i| { let p = f + Vec3::new(r[0], 0.0, r[1]) * (0.4 * i as f64); wagen.iter().any(|(h, l)| { let q = l.inverse_transform_point(Vec3::new(p.x, l.pos.y, p.z)); q.x.abs() < h[0] && q.z.abs() < h[2] }) });
            // (pushed towards the nearest car)
            let Some((_, w)) = wagen.iter().map(|w| ((w.1.pos.x - f.x) * (w.1.pos.x - f.x) + (w.1.pos.z - f.z) * (w.1.pos.z - f.z), w)).filter(|w| w.0 < 49.0).min_by(|a, b| a.0.total_cmp(&b.0)) else { continue };
            let (dx, dz) = (w.1.pos.x - f.x, w.1.pos.z - f.z);
            let e = sqrt(dx * dx + dz * dz).max(0.1);
            let hin = [dx / e, dz / e];
            let r = b.fallrichtung(nr as u16, q as u32, hin);
            n += 1;
            vorher += u32::from(trifft(hin));
            drauf += u32::from(trifft(r));
            rueck += u32::from(r[0] * hin[0] + r[1] * hin[1] < -0.5);
        }
    }
    c.note(&format!("{n} Laternen neben Autos auf diese zu umgefahren: {vorher} fielen geradeaus auf eines, {drauf} fallen jetzt noch darauf, {rueck} nach hinten"));
    c.check(n > 100 && drauf * 50 < n && rueck == 0, || format!("{drauf} von {n} Laternen fallen durch Autos, {rueck} dem Fahrer entgegen"));
    Ok(())
}
