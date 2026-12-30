// t_land_boden -- (the region) game2 --test landstrich: its solid ground (game2_core land_boden.rs), driven, walked, landed on.  Parts (--teil NAME):
//
//   kachel     a tile's ground is the land's height, neighbours meet without a step, so do the airfields' maps and the land; houses, trunks and
//              bridges are where the land says; what it costs to make one
//   quer       a battle tank and a wheeled carrier 20 km across country: they never stop at a tile's edge, never fall through
//   strasse    the same on its roads, 40 km through three towns, over its bridges
//   landen     a large transport on a field, to a stop, off again; a jet that flies into a house, a wood, the ground at full speed; a helicopter
//              down beside a village and up again
//   abwurf     a car and a tank out of that transport onto a meadow: they stand there and drive
//   schlag     shells and a bomb outside the maps burst on the ground and on a roof, the ground is black there, trunks fall; a pilot comes down
//              under his parachute, stays there and walks
//   wald       a tank through a dense wood (a tree every 6 m): it gets on, leaves a lane, what a tick costs; a lorry on a ride between them
//   fuss       the player in the region on foot: against a house, over a bridge, through a stream and across a river; out of a vehicle and into it
//   tunnel     every tunnel's mouths are open, its floor carries, the mountain over it too; a tank and a lorry drive through
//   bruecke    a bridge layer over a stream and over the gap of a broken bridge, a battle tank over both
//   kaserne    the barracks: each on level dry ground; taken on foot and in a vehicle, not by one who leaves or while an opponent is near; a game
//              begins at one that was taken; what waits at the east airfield, off from there
//   rand       the region's edge: a tank stops at it, a helicopter turns back before it
//   kosten     what a tick costs with all the vehicles there are: on the training area without a region and with one, across country, into a city
//   gleich     the same twice gives the same, to the last bit
//   autos      t_land_autos.rs: the cars that were left behind, guard rails, fences, lamps
//   einsteigen, wagenstrasse, wagenacker, wagensteil, wagenwasser, wagenschutt   t_land_fahren.rs: into those cars, and off
//   wagenhalle  t_hallen.rs: with them through gates, into garages, workshops and halls, and out again

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bauart::Art;
use game2_core::flugplatz::{Land, OST};
use game2_core::land_boden::{self, Bedarf, SEITE};
use game2_core::munster::{self, Gelaende};
use game2_core::panzer::Panzer;
use game2_core::spiel::{Eingabe, Spiel, DT};
use landstrich::netz::Klasse;
use physics::math::{atan2, sincos, sqrt};
use physics::{Filter, Vec3};

use crate::Ctx;

const NICHTS: Eingabe = crate::t_jet::NICHTS;

/// is a part asked for (--teil NAME,NAME; -NAME,NAME: all but these; None: all of them)
pub fn dabei(teil: Option<&str>, n: &str) -> bool {
    let Some(t) = teil else { return true };
    let ohne = t.strip_prefix('-');
    ohne.unwrap_or(t).split(',').any(|t| t == n) != ohne.is_some()
}

/// is piece `n` of the part `gruppe` asked for: by its own name or by the part's
pub fn stueck(teil: Option<&str>, gruppe: &str, n: &str) -> bool {
    match teil {
        Some(t) if !t.starts_with('-') => dabei(teil, n) || dabei(teil, gruppe),
        _ => dabei(teil, n) && dabei(teil, gruppe),
    }
}

/// `teil`: only these parts (None: all of them)
pub fn run(c: &mut Ctx, g: &Arc<Gelaende>, teil: Option<&str>) {
    let Some(land) = g.land else { return };
    let mut lauf = |n: &str, f: &mut dyn FnMut(&mut Ctx) -> Result<(), String>| {
        if dabei(teil, n) {
            let t0 = plat::time_us();
            if let Err(e) = f(c) {
                c.check(false, || format!("{n}: {e}"));
            }
            c.note(&format!("({n}: {:.1} s)", (plat::time_us() - t0) as f64 / 1e6));
        }
    };
    lauf("kachel", &mut |c| kachel(c, g, land));
    lauf("quer", &mut |c| quer(c, g, land));
    lauf("strasse", &mut |c| strasse(c, g, land));
    lauf("damm", &mut |c| damm(c, g, land));
    lauf("landen", &mut |c| landen(c, g, land));
    lauf("lager", &mut |c| landen_lager(c, g, land));
    lauf("abwurf", &mut |c| abwurf(c, g, land));
    lauf("schlag", &mut |c| schlag(c, g, land));
    lauf("wald", &mut |c| wald(c, g, land));
    lauf("fuss", &mut |c| fuss(c, g, land));
    lauf("tunnel", &mut |c| tunnel(c, g, land));
    lauf("bruecke", &mut |c| bruecke(c, g, land));
    lauf("kaserne", &mut |c| kaserne(c, g, land));
    lauf("bahn", &mut |c| bahn(c, g));
    lauf("rand", &mut |c| rand(c, g));
    lauf("kosten", &mut |c| kosten(c, g, land));
    lauf("gleich", &mut |c| gleich(c, g, land));
    lauf("autos", &mut |c| crate::t_land_autos::run(c, g, land));
    lauf("einsteigen", &mut |c| crate::t_land_fahren::einsteigen(c, g, land));
    lauf("wagenstrasse", &mut |c| crate::t_land_fahren::strasse(c, g, land));
    lauf("wagenacker", &mut |c| crate::t_land_fahren::acker(c, g, land));
    lauf("wagensteil", &mut |c| crate::t_land_fahren::steil(c, g, land));
    lauf("wagenwasser", &mut |c| crate::t_land_fahren::wasser(c, g, land));
    lauf("wagenhalle", &mut |c| crate::t_hallen::zivil(c, g, land));
    lauf("wagenschutt", &mut |c| crate::t_land_fahren::schutt(c, g, land));
    lauf("auffahrt", &mut |c| crate::t_land_schliff::auffahrt(c, g, land));
    lauf("haufen", &mut |c| crate::t_land_schliff::haufen(c, g, land));
    lauf("masten", &mut |c| crate::t_land_schliff::masten(c, g, land));
    lauf("wracks", &mut |c| crate::t_land_schliff::wracks(c, g, land));
}


/// the region with these vehicles alone (their place, their yaw), settled, the player in the first
pub fn spiel(g: &Arc<Gelaende>, wer: &[(Art, f64, f64, f64)]) -> Result<Spiel, String> {
    let orte = game2_core::orte::Orte::eingebaut()?;
    let mut s = Spiel::munster(&orte, Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), g.clone())?;
    for &(a, x, z, gier) in wer {
        let o = (Vec3::new(x, g.hoehe(x, z) + 0.05, z), gier);
        s.panzer_dazu(a, o, o);
    }
    if !wer.is_empty() {
        s.benutzen("panzer:0");
    }
    lauf(&mut s, 60, &NICHTS);
    Ok(s)
}

pub fn lauf(s: &mut Spiel, n: u32, e: &Eingabe) {
    for _ in 0..n {
        s.tick(e);
    }
}

pub fn panzer(s: &Spiel, k: usize) -> &Panzer {
    s.gefecht.as_ref().and_then(|g| g.panzer.get(k)).unwrap_or_else(|| unreachable!())
}

pub fn wo(s: &Spiel, k: usize) -> Vec3 {
    panzer(s, k).lage(&s.sim).pos
}

/// the yaw towards a place
pub(crate) fn gier(von: Vec3, nach: [f64; 2]) -> f64 {
    atan2(-(nach[0] - von.x), -(nach[1] - von.z))
}

pub(crate) fn boden(s: &mut Spiel) -> &mut land_boden::LandBoden {
    s.karte.as_mut().and_then(|k| k.land_boden.as_mut()).unwrap_or_else(|| unreachable!())
}

fn kachel(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    let l = land.0;
    if let Some(o) = crate::arg("--bei") {
        let v: Vec<f64> = o.split(',').filter_map(|x| x.parse().ok()).collect();
        let (x, z) = (v[0], v[1]);
        for st in &l.netz.strassen {
            for (i, w) in st.punkte.windows(2).enumerate() {
                if ((w[0].0 as f64 - x).abs()).max((w[0].1 as f64 - z).abs()) < 40.0 {
                    let d = landstrich::math::sqrt((w[1].0 - w[0].0) * (w[1].0 - w[0].0) + (w[1].1 - w[0].1) * (w[1].1 - w[0].1));
                    crate::out(&format!("  {:?}{} {i}: {:.1} {:.1} y {:.2} -> {:.2}, {:.0} %, Brücke {}, Boden {:.2}\n", st.klasse, if st.rampe { " Rampe" } else { "" }, w[0].0, w[0].1, st.y[i], st.y[i + 1], 100.0 * (st.y[i + 1] - st.y[i]) / d, st.bruecke[i], l.hoehe(w[0].0, w[0].1)));
                }
            }
        }
        for o in l.orte.iter().filter(|o| ((o.x as f64 - x).abs()).max((o.z as f64 - z).abs()) < o.radius as f64 + 60.0) {
            crate::out(&format!("  {} {:?}, Mitte {:.0} {:.0}, Radius {:.0}\n", o.name, o.art, o.x, o.z, o.radius));
        }
        return Ok(());
    }
    let t0 = plat::time_us();
    let mut s = spiel(g, &[])?;
    let t1 = plat::time_us();
    c.note(&format!("ein Spiel im Land beginnt in {:.0} ms; {} Dinge im Verzeichnis, {} Brücken", (t1 - t0) as f64 / 1e3, g.land_korb.as_ref().map_or(0, |k| k.zahl()), g.land_korb.as_ref().map_or(0, |k| k.bruecken.len())));
    // ---- places of every kind: open land, a city, a village, a river, a road, the edges of the maps
    let mut orte: Vec<(f64, f64)> = (0..40).map(|k| { let w = |n: u64| munster::wurf(k, 5, 500 + n); (2000.0 + 84_000.0 * w(1), -26_000.0 + 52_000.0 * w(2)) }).collect();
    let offen = orte.len();
    orte.extend(l.orte.iter().filter(|o| o.art != landstrich::orte::OrtArt::Platz).step_by(97).map(|o| (o.x as f64, o.z as f64)));
    orte.extend(l.wasser.baeche.iter().step_by(l.wasser.baeche.len() / 8 + 1).map(|b| { let p = b.punkte[b.punkte.len() / 2]; (p.0 as f64, p.1 as f64) }));
    orte.extend([(1290.0, 300.0), (-1290.0, -700.0), (200.0, 1290.0), (-300.0, -1290.0), (OST - 1290.0, 500.0), (OST + 200.0, 1290.0), (930.0, 1285.0), (1135.0, -1285.0)]);
    let filter = Filter::mask(game2_core::welt::EBENE_WELT);
    let (mut schief, mut dauer, mut schlimmste, mut haeuser, mut dach) = (0.0f64, 0u64, 0u64, 0u32, 0.0f64);
    let mut falsch: Vec<String> = Vec::new();
    for (n, &(x, z)) in orte.iter().enumerate() {
        let Spiel { karte, sim, .. } = &mut s;
        let b = karte.as_mut().and_then(|k| k.land_boden.as_mut()).ok_or("kein Boden")?;
        let vorher = b.gemacht;
        let t = plat::time_us();
        b.tick(sim, &[Bedarf { ort: Vec3::new(x, 0.0, z), weg: Vec3::ZERO, weit: 30.0, eng: 30.0 }]);
        let us = (plat::time_us() - t) as u64;
        let neu = (b.gemacht - vorher).max(1) as u64;
        dauer += us / neu;
        schlimmste = schlimmste.max(us / neu);
        c.check(b.da(x, z, 29.0), || format!("bei {x:.0}, {z:.0} fehlt der Boden"));
        // ---- the ground there against the land's own height; a roof where a house is
        for k in 0..60 {
            let w = |q: u64| munster::wurf(k, n as i64, 700 + q);
            let (px, pz) = (x + 56.0 * (w(1) - 0.5), z + 56.0 * (w(2) - 0.5));
            let h = g.hoehe(px, pz);
            let Some((_, t)) = sim.world().ray_cast(Vec3::new(px, h + 200.0, pz), -Vec3::Y, 400.0, &filter) else {
                c.check(false, || format!("bei {px:.1}, {pz:.1} trägt nichts"));
                continue;
            };
            // (a ruin, a house that burnt down once has no roof: one stands in it)
            let ruine = l.orte.iter().filter(|o| (o.x as f64 - px).abs().max((o.z as f64 - pz).abs()) < o.radius as f64 + 100.0).any(|o| o.haeuser_bei(px as f32, pz as f32).iter().any(|h| { let h = &o.bestand.haeuser[*h as usize]; h.art == landstrich::typen::Hausart::Ruine || o.bestand.teile(h).iter().any(|t| landstrich::ruinen::steht_offen(h.art, t)) }));
            // (inside the walls by a hand at least)
            let innen = [(0.3, 0.0), (-0.3, 0.0), (0.0, 0.3), (0.0, -0.3)].iter().all(|q| l.dach((px + q.0) as f32, (pz + q.1) as f32) > 0.5);
            let auf = if ruine || !innen { 0.0 } else { l.dach(px as f32, pz as f32) as f64 };
            let d = t.point.y - h;
            if auf > 0.5 {
                haeuser += 1;
                // (the ridge at most, the eaves at least)
                let um = (d - auf - 2.0).max(if d < 1.5 { 9.0 } else { 0.0 });
                dach = dach.max(um);
                if um >= 3.0 {
                    let arten: Vec<_> = l.orte.iter().filter(|o| (o.x as f64 - px).abs().max((o.z as f64 - pz).abs()) < o.radius as f64 + 100.0).flat_map(|o| o.haeuser_bei(px as f32, pz as f32).iter().map(|h| o.bestand.haeuser[*h as usize].art)).collect();
                    falsch.push(format!("{px:.1}, {pz:.1}: {d:.1} m hoch statt {auf:.1} ({arten:?})"));
                }
            } else if n < offen && !ruine && l.dach(px as f32, pz as f32) == 0.0 {
                schief = schief.max(d.abs().min(3.0) * f64::from(u8::from(d < 0.6)));
            }
        }
    }
    c.check(schief < 0.35, || format!("der Boden weicht {schief:.2} m von der Höhe des Landes ab"));
    c.check(haeuser > 20 && dach < 3.0, || format!("{haeuser} Dächer getroffen, um {dach:.1} m falsch: {}", falsch.join("; ")));
    c.note(&format!("eine Kachel mit allem darauf: {:.2} ms im Mittel, {:.2} ms die teuerste", dauer as f64 / orte.len() as f64 / 1e3, schlimmste as f64 / 1e3));
    // ---- every bridge carries: its deck where the region draws it, nothing over its gap
    let korb = g.land_korb.clone().ok_or("kein Verzeichnis")?;
    let (mut falsch, mut fehlt, mut zu) = (0u32, Vec::new(), Vec::new());
    for (nr, br) in korb.bruecken.iter().enumerate() {
        let m = br.linie[br.linie.len() / 2].0;
        if !land_boden::im_land(m.0 as f64, m.1 as f64, 80.0) || land_boden::auf_karte(m.0 as f64, m.1 as f64) {
            continue;
        }
        let Spiel { karte, sim, .. } = &mut s;
        let b = karte.as_mut().and_then(|k| k.land_boden.as_mut()).ok_or("kein Boden")?;
        b.tick(sim, &[Bedarf { ort: Vec3::new(m.0 as f64, 0.0, m.1 as f64), weg: Vec3::ZERO, weit: 10.0, eng: 10.0 }]);
        let mut weit = 0.0f64;
        for w in br.linie.windows(2) {
            let l = sqrt(((w[1].0 .0 - w[0].0 .0) * (w[1].0 .0 - w[0].0 .0) + (w[1].0 .1 - w[0].0 .1) * (w[1].0 .1 - w[0].0 .1)) as f64);
            let (x, z, y) = (0.5 * (w[0].0 .0 + w[1].0 .0) as f64, 0.5 * (w[0].0 .1 + w[1].0 .1) as f64, 0.5 * (w[0].1 + w[1].1) as f64);
            let d = weit + 0.5 * l;
            weit += l;
            // (another way may cross close over it or under it: every surface there counts)
            let mut v = Vec::new();
            sim.world().ray_cast_all(Vec3::new(x, y + 2.0, z), -Vec3::Y, 2.6, &filter, &mut v);
            let da = |um: f64| v.iter().any(|(_, h)| (h.point.y - y).abs() < um);
            match br.luecke {
                Some([a, e]) if d > a as f64 - 0.3 && d < e as f64 + 0.3 => {}
                _ if !da(0.12) => {
                    falsch += 1;
                    if fehlt.last() != Some(&nr) {
                        fehlt.push(nr);
                    }
                }
                _ => {}
            }
        }
        // (in the middle of its gap: at its edges what has fallen hangs from what still stands; over a ditch the pieces lie as high as the deck was)
        if let Some([a, e]) = br.luecke {
            let (p, y, _) = br.an(0.5 * (a + e));
            let mut v = Vec::new();
            sim.world().ray_cast_all(Vec3::new(p.0 as f64, y as f64 + 2.0, p.1 as f64), -Vec3::Y, 2.6, &filter, &mut v);
            if v.iter().any(|(_, h)| (h.point.y - y as f64).abs() < 0.05) && land_boden::fest(land, p.0 as f64, p.1 as f64) < y as f64 - 1.3 {
                c.note(&format!("  über der Lücke von Nr. {nr} ({:?}, {:?}, {:.0} m, halb {:.1}, {a:.1} bis {e:.1}) liegt bei {:.1}, {:.1} auf {y:.2} etwas; Boden {:.2}", br.klasse, br.art, br.lang(), br.halb, p.0, p.1, land_boden::fest(land, p.0 as f64, p.1 as f64)));
                zu.push(nr);
            }
        }
    }
    c.check(fehlt.is_empty(), || format!("{falsch} Stücke von {} Brücken tragen nicht (Nr. {:?} ..)", fehlt.len(), &fehlt[..fehlt.len().min(8)]));
    zu.dedup();
    c.check(zu.is_empty(), || format!("über den Lücken der Brücken {zu:?} liegt eine zweite"));
    for &nr in fehlt.iter().take(3) {
        let br = &korb.bruecken[nr];
        c.note(&format!("  Nr. {nr}: {:?}, {:.0} m, halb {:.1}, {:?}", br.klasse, br.lang(), br.halb, br.linie));
    }
    // ---- a row of heights, what a tick does at most
    let t = plat::time_us();
    let mut sum = 0.0;
    for k in 0..20_000 {
        let w = |n: u64| munster::wurf(k / 200, 9, 800 + n);
        sum += munster::fern(Some(land), 3000.0 + 80_000.0 * w(1) + (k % 200) as f64, -25_000.0 + 50_000.0 * w(2));
    }
    c.note(&format!("eine Höhe des Landes: {:.2} µs ({:.0})", (plat::time_us() - t) as f64 / 20_000.0, sum / 20_000.0));
    // ---- the road out of the barracks: no steeper than a lorry climbs, nothing in its way, its end
    let weg = munster::runden(&munster::AUSFAHRT);
    let (mut steil, mut lang) = (0.0f64, 0.0);
    for w in weg.windows(2) {
        let l = sqrt((w[1][0] - w[0][0]) * (w[1][0] - w[0][0]) + (w[1][1] - w[0][1]) * (w[1][1] - w[0][1]));
        steil = steil.max((g.hoehe(w[1][0], w[1][1]) - g.hoehe(w[0][0], w[0][1])).abs() / l.max(1.0));
        lang += l;
        let baum = g.baeume.iter().find(|b| (b.ort.x - w[0][0]).abs() < 4.6 && (b.ort.z - w[0][1]).abs() < 4.6 && sqrt((b.ort.x - w[0][0]) * (b.ort.x - w[0][0]) + (b.ort.z - w[0][1]) * (b.ort.z - w[0][1])) < 4.4);
        c.check(baum.is_none(), || format!("auf der Ausfahrt steht bei {w:.0?} ein Baum oder ein Zaun: {baum:?}"));
    }
    let e = munster::AUSFAHRT[munster::AUSFAHRT.len() - 1];
    c.note(&format!("die Ausfahrt: {lang:.0} m, höchstens {:.0} % steil, endet bei {:.0}, {:.0} auf {:.2} m", 100.0 * steil, e[0], e[1], g.hoehe(e[0], e[1])));
    c.check(steil < 0.16, || format!("die Ausfahrt ist {:.0} % steil", 100.0 * steil));
    // ---- the region's road goes on from there, at both barracks, its bed right under it, as a road is steep
    for ost in [0.0, OST] {
        let st = land.0.netz.strassen.iter().find(|s| s.punkte.last().is_some_and(|p| (p.0 as f64 - ost - e[0]).abs() < 0.5 && (p.1 as f64 - e[1]).abs() < 0.5)).ok_or("keine Straße ab der Ausfahrt")?;
        let (mut tief, mut steil, mut lang) = (0.0f64, 0.0f64, 0.0);
        for (i, w) in st.punkte.windows(2).enumerate().filter(|(_, w)| w[0].1 < 2500.0) {
            let l = sqrt(((w[1].0 - w[0].0) * (w[1].0 - w[0].0) + (w[1].1 - w[0].1) * (w[1].1 - w[0].1)) as f64);
            lang += l;
            steil = steil.max((st.y[i + 1] - st.y[i]).abs() as f64 / l.max(1.0));
            tief = tief.max((g.hoehe(w[0].0 as f64, w[0].1 as f64 + 0.02) - st.y[i] as f64).abs());
        }
        c.note(&format!("vom Rand der Karte bei x {ost:.0} an: {lang:.0} m, höchstens {:.0} % steil, bis {tief:.2} m neben dem Boden", 100.0 * steil));
        c.check(lang > 600.0 && steil < 0.10 && tief < 0.3, || format!("die Straße zur Kaserne bei {ost:.0}: {lang:.0} m, {:.0} % steil, {tief:.2} m neben dem Boden", 100.0 * steil));
    }
    // ---- no step where a map ends, where tiles meet
    let mut stufe = 0.0f64;
    let mut wo = [0.0; 2];
    for ost in [0.0, OST] {
        for k in -1270..1270 {
            for q in [[ost + 1280.0, k as f64], [ost - 1280.0, k as f64], [ost + k as f64, 1280.0], [ost + k as f64, -1280.0]] {
                let hin = [if (q[0] - ost).abs() > 1279.5 { (q[0] - ost).signum() } else { 0.0 }, if q[1].abs() > 1279.5 { q[1].signum() } else { 0.0 }];
                let (a, b, m) = (g.hoehe(q[0] - 1.0 * hin[0], q[1] - 1.0 * hin[1]), g.hoehe(q[0] + 1.0 * hin[0], q[1] + 1.0 * hin[1]), g.hoehe(q[0] - 0.01 * hin[0], q[1] - 0.01 * hin[1]));
                let d = (0.5 * (a + b) - m).abs();
                if d > stufe {
                    (stufe, wo) = (d, q);
                }
            }
        }
    }
    c.check(stufe < 0.4, || format!("am Rand der Karte ist bei {wo:?} eine Stufe von {stufe:.2} m"));
    c.note(&format!("am Rand der Karten höchstens {stufe:.2} m Stufe (bei {:.0}, {:.0})", wo[0], wo[1]));
    // ---- all of it goes again
    let Spiel { karte, sim, .. } = &mut s;
    let b = karte.as_mut().and_then(|k| k.land_boden.as_mut()).ok_or("kein Boden")?;
    for _ in 0..3000 {
        b.tick(sim, &[]);
    }
    let z = b.zahlen();
    c.check(z == [0; 3], || format!("es bleibt etwas liegen: {z:?}"));
    Ok(())
}

// ---- driving

/// what a driver looks at ahead of him: how bad it is to go that way (steep, wet, a house, a tree)
fn schlecht(g: &Gelaende, land: Land, o: Vec3, kurs: f64, weit: f64) -> f64 {
    let (s, c) = sincos(kurs);
    let mut schlecht = 0.0;
    let mut alt = o.y;
    let n = (weit / 5.0) as usize;
    for k in 1..=n {
        let d = 5.0 * k as f64;
        let (x, z) = (o.x - s * d, o.z - c * d);
        let h = g.hoehe(x, z);
        let steil = (h - alt).abs() / 5.0;
        alt = h;
        let nah = 1.0 - 0.7 * k as f64 / n as f64;
        let mut hier = (steil - 0.22).max(0.0) * 12.0 + 0.3 * steil;
        if g.wasser(x, z) > 0.3 {
            hier += 8.0;
        }
        for (a, b) in [(-3.5, 0.0), (3.5, 0.0), (0.0, 0.0)] {
            let (px, pz) = (x + c * a - s * b, z - s * a - c * b);
            if land.0.dach(px as f32, pz as f32) > 0.0 {
                hier += 9.0;
            }
        }
        schlecht += hier * nah;
    }
    schlecht
}

/// what a drive showed
#[derive(Default, Debug)]
pub struct Fahrt {
    pub weg: f64,
    pub zeit: f64,
    /// it stood though it wanted on (s), how far under or over the ground it was at worst, how tilted (degrees)
    pub steht: f64,
    pub unter: f64,
    pub kippt: f64,
    pub kippt_bei: [f64; 3],
    pub da: bool,
    /// ticks: the mean, the worst (µs)
    pub takt: f64,
    pub schlimmster: u64,
    /// all but one of a thousand are shorter (µs)
    pub tausend: u32,
    /// its last place; where it stood for a second the first time
    pub ende: [f64; 2],
    pub fest_bei: [f64; 2],
}

/// (--spur) the cars about a place
fn autos_bei(s: &Spiel, o: Vec3) {
    for (n, w) in s.autos.wagen.iter().filter(|w| (w.1.lage.pos - o).length() < 9.0) {
        crate::out(&format!("  {n:?} {} {:.2} m hoch, {:.1?}, neigt sich {:.0} Grad, wach {}\n", w.art.mass().name, w.delle.hoechste(), w.lage.inverse_transform_point(o).to_array(), crate::t_panzer::neigung(&w.lage), w.wach));
    }
}

/// what a car's driver does about one that stands in his lane, a bus at its stop: he goes round it, on the left if there is room -> how far aside of where he is
/// now (m, to the right), is anything in the way or beside him.  (A tank's rolls over it)
fn vorbei(s: &mut Spiel, hin: [f64; 2]) -> (f64, bool) {
    let p = panzer(s, 0);
    let (l, halb, koerper) = (p.lage(&s.sim), p.bau.halb, p.koerper);
    let v = p.tempo(&s.sim).abs();
    let weit = halb.z + 7.0 + 0.8 * v;
    let d = Vec3::new(hin[0] - l.pos.x, 0.0, hin[1] - l.pos.z).normalize_or_zero();
    let quer = Vec3::new(-d.z, 0.0, d.x);
    let mut da: Vec<(physics::Iso, [f64; 3])> = boden(s).wagen_um(l.pos, weit + 9.0, true).into_iter().filter(|w| !s.autos.wagen.contains_key(&w.0)).map(|w| (w.3, w.1.mass().halb)).collect();
    da.extend(s.autos.wagen.values().filter(|w| w.gefahren.is_none() && w.koerper() != Some(koerper) && (w.lage.pos - l.pos).length() < weit + 9.0).map(|w| (w.lage, w.art.mass().halb)));
    // (from where to where they stand across his way)
    let da: Vec<[f64; 2]> = da.into_iter().filter_map(|(w, h)| {
        let ecken = [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]].map(|e| { let q = w.transform_point(Vec3::new(e[0] * h[0], 0.0, e[1] * h[2])) - l.pos; [q.dot(d), q.dot(quer)] });
        let von = |k: usize| ecken.iter().fold((f64::MAX, f64::MIN), |a, e| (a.0.min(e[k]), a.1.max(e[k])));
        let (a, b) = (von(0), von(1));
        (a.1 > -halb.z - 0.5 && a.0 < weit).then_some([b.0, b.1])
    }).collect();
    let platz = halb.x + 0.45;
    let frei = |ab: f64| da.iter().all(|b| ab + platz < b[0] + 0.01 || ab - platz > b[1] - 0.01);
    if frei(0.0) {
        return (0.0, da.iter().any(|b| b[0] < platz + 0.25 && b[1] > -platz - 0.25));
    }
    let wand = Filter::mask(game2_core::welt::EBENE_WELT);
    let offen = |ab: f64| [-1.0, 1.0].iter().all(|q| {
        let von = l.pos + Vec3::Y * 0.8 + quer * (ab + q * platz);
        s.sim.world().ray_cast(von, d, weit, &wand).is_none()
    });
    let mut wahl: Vec<f64> = da.iter().flat_map(|b| [b[0] - platz, b[1] + platz]).filter(|ab| (-7.0..5.0).contains(ab) && frei(*ab)).collect();
    wahl.sort_by(|a, b| (a.abs() + 1.5 * f64::from(*a > 0.0)).total_cmp(&(b.abs() + 1.5 * f64::from(*b > 0.0))));
    (wahl.iter().copied().find(|ab| offen(*ab)).or(wahl.first().copied()).unwrap_or(0.0), true)
}

/// the player's vehicle to a place, no faster than `tempo`; `folgen`: along these points, else as the land lets it
pub fn fahren(s: &mut Spiel, g: &Gelaende, land: Land, folgen: Option<&[[f64; 2]]>, ziel: [f64; 2], tempo: f64) -> Fahrt {
    let mut f = Fahrt::default();
    let mut kurs = panzer(s, 0).richtung(&s.sim);
    let mut n = 0usize;
    let mut alt = wo(s, 0);
    let mut zurueck = 0u32;
    let mut fest = 0u32;
    let mut merkt = 0.0f64;
    let mut eng = false;
    // (round a parked car: how far aside, is there one)
    let mut weicht = (0.0f64, false);
    let mut dellen = 0;
    // (how often he was stuck about the same place)
    let mut wieder = (0u32, Vec3::ZERO);
    let filter = Filter::mask(game2_core::welt::EBENE_WELT);
    let (mut takte, mut summe) = (0u32, 0u64);
    let mut alle: Vec<u32> = Vec::new();
    boden(s).messen = Some(|| plat::time_us() as u64);
    // (an hour; for a long way so much longer)
    // (a few steps: a minute and what they take)
    let hoechstens = folgen.map_or(3600.0, |p| if p.len() < 120 { 60.0 + 3.0 * p.len() as f64 } else { (p.len() as f64 * 6.0 / 6.5).max(3600.0) }) as u32 * 60;
    // (over a bridge he goes slowly: its walls are near)
    let auf_bruecke: Vec<bool> = folgen.map_or(Vec::new(), |p| {
        let enden: Vec<[f64; 2]> = land.0.bruecken().iter().flat_map(|b| b.linie.iter().map(|q| [q.0 .0 as f64, q.0 .1 as f64])).collect();
        p.iter().map(|q| enden.iter().any(|e| (e[0] - q[0]).abs() < 4.0 && (e[1] - q[1]).abs() < 4.0)).collect()
    });
    while takte < hoechstens {
        let l = panzer(s, 0).lage(&s.sim);
        let v = panzer(s, 0).tempo(&s.sim);
        let mut bis = tempo;
        let hin = match folgen {
            Some(p) => {
                // (the point that lies a little ahead of him; near a bridge not so far, or he cuts the corner before its parapet)
                eng = auf_bruecke[n.saturating_sub(3)..(n + 5).min(p.len())].iter().any(|b| *b);
                let vor = if eng { 6.0 + 0.40 * v.abs() } else { 9.0 + 0.55 * v.abs() };
                while n + 1 < p.len() && { let d = [p[n][0] - l.pos.x, p[n][1] - l.pos.z]; d[0] * d[0] + d[1] * d[1] < vor * vor } {
                    n += 1;
                }
                // (slower before a bend: as fast as it lets him, the brake in time)
                let (mut weit, mut j) = (0.0f64, n);
                if auf_bruecke[n.saturating_sub(2)..(n + 8).min(p.len())].iter().any(|b| *b) {
                    bis = bis.min(7.0);
                }
                // (a hundred metres before a bridge he slows down unless he keeps to the middle: who comes there weaving misses its end)
                if auf_bruecke[n..(n + 20).min(p.len())].iter().any(|b| *b) {
                    let quer = p[n.saturating_sub(5)..(n + 1).min(p.len())].windows(2).map(|w| {
                        let (d, o) = ([w[1][0] - w[0][0], w[1][1] - w[0][1]], [l.pos.x - w[0][0], l.pos.z - w[0][1]]);
                        let t = ((o[0] * d[0] + o[1] * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-6)).clamp(0.0, 1.0);
                        let e = [o[0] - t * d[0], o[1] - t * d[1]];
                        sqrt(e[0] * e[0] + e[1] * e[1])
                    });
                    if quer.fold(f64::MAX, f64::min) > 1.2 {
                        bis = bis.min(6.0);
                    }
                }
                while j + 2 < p.len() && weit < 110.0 {
                    let v = |a: [f64; 2], b: [f64; 2]| gier(Vec3::new(a[0], 0.0, a[1]), b);
                    let l = |a: [f64; 2], b: [f64; 2]| sqrt((b[0] - a[0]) * (b[0] - a[0]) + (b[1] - a[1]) * (b[1] - a[1]));
                    let (l0, l1) = (l(p[j], p[j + 1]), l(p[j + 1], p[j + 2]));
                    let k = game::camera::wrap_angle(v(p[j + 1], p[j + 2]) - v(p[j], p[j + 1])).abs();
                    let radius = 0.5 * (l0 + l1).max(6.0) / k.max(1e-3);
                    let v2 = (2.8 * radius).max(12.0);
                    bis = bis.min(sqrt(v2 + 2.0 * 1.8 * (weit - 8.0).max(0.0)));
                    weit += l0;
                    j += 1;
                }
                p[n]
            }
            None => ziel,
        };
        let d = [ziel[0] - l.pos.x, ziel[1] - l.pos.z];
        if d[0] * d[0] + d[1] * d[1] < 400.0 {
            f.da = true;
            break;
        }
        if folgen.is_none() && takte.is_multiple_of(20) {
            // ---- which way: towards the place, round what is in it
            let nach = gier(l.pos, hin);
            let mut best = (f64::MAX, nach);
            for k in -9..=9 {
                let w = nach + 0.17 * k as f64;
                let q = schlecht(g, land, l.pos, w, 90.0) + 0.10 * (k as f64).abs() + 0.5 * game::camera::wrap_angle(w - kurs).abs();
                if q < best.0 {
                    best = (q, w);
                }
            }
            kurs = best.1;
            if best.0 > 6.0 {
                bis = 5.0;
            }
        } else if folgen.is_some() {
            kurs = gier(l.pos, hin);
            if panzer(s, 0).zivil.is_some() {
                if takte.is_multiple_of(6) {
                    weicht = vorbei(s, hin);
                }
                if weicht.1 {
                    bis = bis.min(6.0);
                    let d = Vec3::new(hin[0] - l.pos.x, 0.0, hin[1] - l.pos.z).normalize_or_zero();
                    kurs = gier(l.pos, [l.pos.x + 9.0 * d.x - weicht.0 * d.z, l.pos.z + 9.0 * d.z + weicht.0 * d.x]);
                }
            }
        }
        // (what a bend needs all the time the hand learns: it stays on its side of the road)
        let mut ab = game::camera::wrap_angle(kurs - panzer(s, 0).richtung(&s.sim));
        if folgen.is_some() {
            merkt = (merkt + 1.6 * ab * DT).clamp(-0.4, 0.4) * if ab.abs() > 0.6 { 0.0 } else { 1.0 };
            ab += merkt;
        }
        if ab.abs() > 0.5 {
            bis = bis.min(5.0);
        }
        // (a car's driver turns the wheel as far as the arc to that point needs: a hand that learns throws a lorry and trailer from one side to the other)
        let mut hand = -2.6 * ab;
        if folgen.is_some() && panzer(s, 0).zivil.is_some() {
            let p = panzer(s, 0);
            let weit = if weicht.1 { sqrt(81.0 + weicht.0 * weicht.0) } else { sqrt((hin[0] - l.pos.x) * (hin[0] - l.pos.x) + (hin[1] - l.pos.z) * (hin[1] - l.pos.z)) };
            let ab = game::camera::wrap_angle(kurs - p.richtung(&s.sim)).clamp(-1.5, 1.5);
            hand = -1.2 * physics::math::atan2(2.0 * p.bau.radstand() * sincos(ab).0, weit.max(4.0)) / p.einschlag(v).max(0.02);
        }
        // (stuck: back a little and another way)
        let e = if zurueck > 0 {
            zurueck -= 1;
            // (from a bridge's end straight back: beside it the bank falls away; if that does not help, aside)
            Eingabe { vor: -1.0, seite: if eng && wieder.0 < 2 { 0.0 } else if (takte / 400) % 2 == 0 { 0.7 } else { -0.7 }, ..NICHTS }
        } else {
            Eingabe { vor: if v < bis { 1.0 } else if v > bis + 2.0 { -0.6 } else { 0.0 }, seite: hand.clamp(-1.0, 1.0), ..NICHTS }
        };
        let t = plat::time_us();
        s.tick(&e);
        let us = (plat::time_us() - t) as u64;
        summe += us;
        f.schlimmster = f.schlimmster.max(us);
        alle.push(us as u32);
        if us > 3000 && crate::flag("--lange-takte") {
            let b = boden(s);
            crate::out(&format!("  Takt {takte}: {us} µs, {} gemacht, {:?}, {:?}\n", b.gemacht, b.zahlen(), b.zeiten));
        }
        takte += 1;
        let o = wo(s, 0);
        // (--spur: where it got a dent, beside what)
        if crate::flag("--spur") && let Some(k) = panzer(s, 0).zivil.as_ref().map(|z| z.nr) {
            let n = s.autos.wagen.get(&k).map_or(0, |w| w.delle.stoesse);
            if n != dellen {
                dellen = n;
                crate::out(&format!("  eine Delle nach {:.2} km bei {:.1} {:.1} {:.1}, vorher {v:.1} m/s, es will nach {hin:.1?}\n", f.weg / 1000.0, o.x, o.y, o.z));
                autos_bei(s, o);
                let p = panzer(s, 0);
                let (l, h) = (p.lage(&s.sim), p.bau.halb);
                let mut nah = Vec::new();
                s.sim.world().overlap(&physics::Shape::cuboid(Vec3::new(h.x + 0.5, 0.45, h.z + 0.8)), &l.mul(&physics::Iso::at(Vec3::new(0.0, 0.95, p.bau.mitte.z))), &Filter::mask(u32::MAX).excluding(p.koerper), &mut nah);
                let nah: Vec<String> = nah.iter().filter_map(|k| s.sim.world().body(*k)).map(|b| format!("{} (Ebene {}) bei {:.1?}", match &b.shape { physics::Shape::Mesh(_) => "Netz", physics::Shape::Hull(_) => "Hülle", physics::Shape::Capsule { .. } => "Kapsel", physics::Shape::Box { .. } => "Kasten", physics::Shape::Sphere { .. } => "Kugel" }, b.layers, l.inverse_transform_point(b.iso.pos).to_array())).collect();
                crate::out(&format!("    neben ihm: {nah:?}; {}\n", crate::t_land_fahren::worin(s)));
            }
        }
        // (--um X,Z: how he drives near a place, twice a second)
        if takte.is_multiple_of(10) && crate::arg("--um").is_some_and(|u| { let v: Vec<f64> = u.split(',').filter_map(|v| v.parse().ok()).collect(); v.len() == 2 && (o.x - v[0]).abs() < 70.0 && (o.z - v[1]).abs() < 70.0 }) {
            let r = panzer(s, 0).richtung(&s.sim);
            let (sn, cs) = sincos(r);
            crate::out(&format!("  {:.1} s: {:.1} {:.1}, schaut {:.2} {:.2}, {v:.1} m/s (soll {bis:.1}), Punkt {n} bei {:.1} {:.1}, zurück {zurueck}\n", takte as f64 * DT, o.x, o.z, -sn, -cs, hin[0], hin[1]));
            if let Some(q) = &panzer(s, 0).zivil {
                let p = panzer(s, 0);
                let l = p.lage(&s.sim);
                let d = s.autos.wagen.get(&q.nr).map(|w| w.delle.clone());
                crate::out(&format!("    Räder {:.1} m/s, Gang {}, Gas {:.1}, Bremse {:.1}, {:?}, Lenkung {:.2}, zur Seite {:.0} Grad, Nase {:.0} Grad, Reifen {:b}, Teile {:?}, {} Dellen\n", p.fahrt, q.gang, q.gas, q.tritt, q.boden, p.lenk, 57.3 * l.rot.rotate(Vec3::X).y, 57.3 * l.rot.rotate(Vec3::Z).y, p.schaden.reifen, p.schaden.teile, d.map_or(0, |d| d.stoesse)));
            }
        }
        f.weg += sqrt((o.x - alt.x) * (o.x - alt.x) + (o.z - alt.z) * (o.z - alt.z));
        alt = o;
        // (who scrapes along a parapet at a snail's pace is as stuck as who stands)
        let langsam = panzer(s, 0).tempo(&s.sim).abs();
        if (langsam < 0.3 || langsam < 0.6 && bis > 2.0) && zurueck == 0 {
            f.steht += DT;
            fest += 1;
            if crate::flag("--spur") && (f.steht / 10.0) as u32 != ((f.steht - DT) / 10.0) as u32 {
                crate::out(&format!("  schon {:.0} s gestanden, bei {:.1} {:.1} nach {:.1} km, fest {fest}\n", f.steht, o.x, o.z, f.weg / 1000.0));
            }
            if fest == 60 && f.fest_bei == [0.0; 2] {
                f.fest_bei = [o.x, o.z];
            }
            // (--spur: what holds him there)
            if fest == 170 && crate::flag("--spur") {
                let p = panzer(s, 0).lage(&s.sim);
                for q in [-0.4, 0.0, 0.4] {
                    let (v, r) = (p.rot.rotate(Vec3::Z), p.rot.rotate(Vec3::X));
                    let z: Vec<String> = (-20..=20).map(|k| { let o = p.pos + v * (0.15 * k as f64) + r * q; s.sim.world().ray_cast(Vec3::new(o.x, p.pos.y + 2.5, o.z), -Vec3::Y, 6.0, &filter).map_or(String::from("-"), |(b, h)| format!("{:.0}{}", 100.0 * (2.5 - h.t), s.sim.world().body(b).map_or("?", |b| if matches!(b.shape, physics::Shape::Mesh(_)) { "" } else { "k" }))) }).collect();
                    crate::out(&format!("  der Boden längs, alle 15 cm (cm über ihm, k: kein Netz), {q} m daneben: {}\n", z.join(" ")));
                }
                let ziel = folgen.map_or(ziel, |p| p[n]);
                let strahl = |o: Vec3, r: Vec3| s.sim.world().ray_cast(o, r, 12.0, &filter).map_or(99.0, |(_, h)| h.t);
                let (v, q) = (p.rot.rotate(Vec3::Z), p.rot.rotate(Vec3::X));
                let von = |hoch: f64, quer: f64| p.pos + Vec3::Y * hoch + q * quer;
                let vorn: Vec<String> = [0.3, 0.8, 1.4].iter().map(|h| format!("{:.1} {:.1} {:.1}", strahl(von(*h, -1.4), v), strahl(von(*h, 0.0), v), strahl(von(*h, 1.4), v))).collect();
                autos_bei(s, wo(s, 0));
                if let Some(korb) = &g.land_korb {
                    let w = |o: Vec3, r: Vec3| crate::t_land_waende::wer(land, korb, o, r, 8.0);
                    let zeile: Vec<String> = (-5..=5).map(|a| (-5..=5).map(|b| { let q = p.pos + v * a as f64 + von(0.0, b as f64) - p.pos; let t = s.sim.world().ray_cast(Vec3::new(q.x, p.pos.y + 6.0, q.z), -Vec3::Y, 30.0, &filter); format!("{:.1}{}", p.pos.y + 6.0 - t.map_or(99.0, |t| t.1.t) - g.hoehe(q.x, q.z), t.and_then(|t| s.sim.world().body(t.0)).map_or(' ', |b| match &b.shape { physics::Shape::Mesh(_) => '_', physics::Shape::Hull(_) => 'h', physics::Shape::Capsule { .. } => 'c', physics::Shape::Box { .. } => 'b', physics::Shape::Sphere { .. } => 's' })) }).collect::<Vec<_>>().join(" ")).collect();
                    crate::out(&format!("  über dem Boden, jeder Meter, die Zeilen nach vorn:\n    {}\n", zeile.join("\n    ")));
                    crate::out(&format!("  vor ihm {}, {}, {}, unter ihm {}, {}\n", w(von(0.3, -1.4), v), w(von(0.3, 0.0), v), w(von(0.3, 1.4), v), w(von(1.0, 0.0), Vec3::Y * -1.0), w(von(1.0, 0.0) + v * 2.5, Vec3::Y * -1.0)));
                }
                crate::out(&format!("  steht nach {:.1} km bei {:.1} {:.1} auf {:.2} (Boden {:.2}, Straße {:?}), schaut {:.2} {:.2} {:.2}, will nach {:.1} {:.1} (Punkt {n}); vorn frei {vorn:?}, seitlich {:.1} {:.1}\n", f.weg / 1000.0, p.pos.x, p.pos.z, p.pos.y, g.hoehe(p.pos.x, p.pos.z), land.0.fahrbahn(p.pos.x as f32, p.pos.z as f32), v.x, v.y, v.z, ziel[0], ziel[1], strahl(von(0.6, 0.0), q), strahl(von(0.6, 0.0), q * -1.0)));
            }
            if fest > 180 {
                (zurueck, fest) = (150, 0);
                wieder = (if (o - wieder.1).length() < 15.0 { wieder.0 + 1 } else { 0 }, o);
            }
        } else {
            fest = 0;
        }
        // ---- on the ground? (what carries it is under its middle, or a deck; never far under it)
        if takte.is_multiple_of(10) {
            let unten = s.sim.world().ray_cast(o + Vec3::new(0.0, 2.0, 0.0), -Vec3::Y, 60.0, &filter).map_or(-60.0, |(_, h)| 2.0 - h.t);
            f.unter = f.unter.max(if unten > 0.9 { unten } else { -unten - 1.6 });
            let kippt = physics::math::atan2(sqrt((1.0 - l.rot.rotate(Vec3::Y).y.powi_2()).max(0.0)), l.rot.rotate(Vec3::Y).y) * 57.3;
            // (--spur: what lies under him where he leans that far)
            if kippt > 24.0 && kippt > f.kippt && crate::flag("--spur") {
                let zeile: Vec<String> = (-3..=3).map(|a| (-3..=3).map(|b| { let (x, z) = (o.x + 2.0 * b as f64, o.z + 2.0 * a as f64); let t = s.sim.world().ray_cast(Vec3::new(x, o.y + 6.0, z), -Vec3::Y, 30.0, &filter).map_or(99.0, |(_, h)| h.t); format!("{:.1}/{:.1}", o.y + 6.0 - t, g.hoehe(x, z)) }).collect::<Vec<_>>().join(" ")).collect();
                autos_bei(s, o);
                crate::out(&format!("  schief {kippt:.0} Grad bei {:.1} {:.1} {:.1} nach {:.1} km, {:.1} m/s; Körper/Boden:\n    {}\n", o.x, o.y, o.z, f.weg / 1000.0, panzer(s, 0).tempo(&s.sim), zeile.join("\n    ")));
            }
            if kippt > f.kippt {
                (f.kippt, f.kippt_bei) = (kippt, [o.x, o.y, o.z]);
            }
        }
        if panzer(s, 0).zerstoert() || o.y < -100.0 {
            break;
        }
    }
    let o = wo(s, 0);
    f.ende = [o.x, o.z];
    f.zeit = takte as f64 * DT;
    f.takt = summe as f64 / takte.max(1) as f64;
    alle.sort_unstable();
    f.tausend = alle.get(alle.len() * 999 / 1000).copied().unwrap_or(0);
    f
}

trait Quadrat {
    fn powi_2(self) -> f64;
}

impl Quadrat for f64 {
    fn powi_2(self) -> f64 {
        self * self
    }
}

fn erzaehlen(c: &mut Ctx, wer: &str, f: &Fahrt, s: &mut Spiel) {
    if !f.da {
        // (what stands where it ended)
        let Some(l) = s.karte.as_ref().and_then(|k| k.gelaende.land) else { return };
        for o in l.0.orte.iter().filter(|o| (o.x as f64 - f.ende[0]).abs() < o.radius as f64 + 50.0 && (o.z as f64 - f.ende[1]).abs() < o.radius as f64 + 50.0) {
            let nah = |x: f32, z: f32, r: f64| ((o.x + x) as f64 - f.ende[0]).abs() < r && ((o.z + z) as f64 - f.ende[1]).abs() < r;
            for h in o.bestand.haeuser.iter().filter(|h| nah(h.x, h.z, 14.0 + h.r as f64)) {
                c.note(&format!("  {}: {:?} bei {:.0}, {:.0} (r {:.0}), {:.1} m von der Straße", o.name, h.art, o.x + h.x, o.z + h.z, h.r, l.0.netz.nah(o.x + h.x, o.z + h.z, 0.0)));
            }
            for d in o.bestand.dinge.iter().filter(|d| nah(d.x, d.z, 12.0)) {
                c.note(&format!("  {}: {:?} bei {:.0}, {:.0}, {:.1} m von der Straße", o.name, d.art, o.x + d.x, o.z + d.z, l.0.netz.nah(o.x + d.x, o.z + d.z, 0.0)));
            }
            for z in o.bestand.zaeune.iter().filter(|z| z.punkte.iter().any(|p| nah(p.0, p.1, 12.0))) {
                c.note(&format!("  {}: {:?} {:.1} m hoch", o.name, z.art, z.hoch));
            }
        }
        for b in l.0.bruecken().iter().filter(|b| b.linie.iter().any(|p| (p.0 .0 as f64 - f.ende[0]).abs() < 60.0 && (p.0 .1 as f64 - f.ende[1]).abs() < 60.0)) {
            c.note(&format!("  {:?}brücke {:?}, {:.0} m, Lücke {:?}, von {:?}", b.klasse, b.art, b.lang(), b.luecke, b.linie[0]));
        }
        let (x, z) = (f.ende[0], f.ende[1]);
        c.note(&format!("  Boden {:.1}, Wasser {:?}, Straße {:?}", l.0.hoehe(x as f32, z as f32), l.0.wasser.spiegel(x as f32, z as f32), l.0.fahrbahn(x as f32, z as f32)));
    }
    let b = boden(s);
    let z = b.zahlen();
    let (gemacht, sofort) = (b.gemacht, b.sofort);
    c.note(&format!("{wer}: {:.1} km in {:.0} s ({:.0} km/h), {:.0} s gestanden (zuerst bei {:.0?}), höchstens {:.0} Grad schief (bei {:.0?}); Takt {:.0} µs im Mittel, {:.1} ms der längste von tausend, {:.1} ms der längste; {gemacht} Kacheln ({sofort} sofort), am Ende {z:?}", f.weg / 1000.0, f.zeit, 3.6 * f.weg / f.zeit.max(1.0), f.steht, f.fest_bei, f.kippt, f.kippt_bei, f.takt, f.tausend as f64 / 1e3, f.schlimmster as f64 / 1e3));
    c.check(f.da, || format!("{wer} kommt nicht an: nach {:.1} km bei {:.0}, {:.0}", f.weg / 1000.0, f.ende[0], f.ende[1]));
    c.check(f.unter < 1.2, || format!("{wer} ist {:.1} m neben dem Boden", f.unter));
    c.check(f.steht < 0.03 * f.zeit + 20.0, || format!("{wer} steht {:.0} s fest", f.steht));
}

/// a way across country: over squares of 40 m where a vehicle gets through (dry or shallow, no steeper than it climbs, no house), over a road's
/// bridge where there is one
fn plan(g: &Gelaende, land: Land, von: [f64; 2], nach: [f64; 2], strasse: f64) -> Vec<[f64; 2]> {
    const M: f64 = 40.0;
    let (x0, z0) = (von[0].min(nach[0]) - 4000.0, von[1].min(nach[1]) - 4000.0);
    let (nx, nz) = (((von[0].max(nach[0]) + 4000.0 - x0) / M) as i32, ((von[1].max(nach[1]) + 4000.0 - z0) / M) as i32);
    let ort = |k: i32| [x0 + (k % nx) as f64 * M, z0 + (k / nx) as f64 * M];
    let nr = |p: [f64; 2]| ((p[1] - z0) / M + 0.5) as i32 * nx + ((p[0] - x0) / M + 0.5) as i32;
    let geht = |a: [f64; 2], b: [f64; 2]| -> Option<f64> {
        let l = sqrt((b[0] - a[0]) * (b[0] - a[0]) + (b[1] - a[1]) * (b[1] - a[1]));
        let n = (l / 4.0) as i32 + 1;
        let (mut alt, mut teuer) = (None, 0.0);
        for k in 0..=n {
            let t = k as f64 / n as f64;
            let (x, z) = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
            let h = g.hoehe(x, z);
            if g.wasser(x, z) > 0.6 || land.0.dach(x as f32, z as f32) > 0.0 {
                return None;
            }
            let steil = alt.map_or(0.0, |v: f64| (h - v).abs() / (l / n as f64));
            if steil > 0.45 {
                return None;
            }
            teuer += 1.0 + 6.0 * steil;
            alt = Some(h);
        }
        Some(l * teuer / (n + 1) as f64)
    };
    let (start, ziel) = (nr(von), nr(nach));
    let mut weit: BTreeMap<i32, (f64, i32)> = BTreeMap::new();
    let mut haufen = alloc::collections::BinaryHeap::new();
    let rest = |k: i32| { let p = ort(k); sqrt((p[0] - nach[0]) * (p[0] - nach[0]) + (p[1] - nach[1]) * (p[1] - nach[1])) };
    weit.insert(start, (0.0, start));
    haufen.push(core::cmp::Reverse((rest(start) as u64, start)));
    // (its bridges: from one end straight to the other)
    let bruecken: Vec<[[f64; 2]; 2]> = if strasse > 0.0 { g.land_korb.as_ref().map_or(Vec::new(), |k| k.bruecken.iter().filter(|b| b.luecke.is_none()).map(|b| [b.linie[0].0, b.linie[b.linie.len() - 1].0].map(|p| [p.0 as f64, p.1 as f64])).collect()) } else { Vec::new() };
    while let Some(core::cmp::Reverse((_, k))) = haufen.pop() {
        if k == ziel {
            break;
        }
        let (d, _) = weit[&k];
        let mut nachbarn: Vec<(i32, f64)> = Vec::new();
        for (dx, dz) in [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)] {
            let (i, j) = (k % nx + dx, k / nx + dz);
            if i > 0 && j > 0 && i < nx - 1 && j < nz - 1 {
                if let Some(l) = geht(ort(k), ort(j * nx + i)) {
                    nachbarn.push((j * nx + i, l));
                }
            }
        }
        for (o, l) in nachbarn {
            if weit.get(&o).is_none_or(|w| d + l < w.0) {
                weit.insert(o, (d + l, k));
                haufen.push(core::cmp::Reverse(((d + l + rest(o)) as u64, o)));
            }
        }
    }
    let _ = bruecken;
    if !weit.contains_key(&ziel) {
        return Vec::new();
    }
    let mut weg = alloc::vec![nach];
    let mut k = ziel;
    while k != start {
        weg.push(ort(k));
        k = weit[&k].1;
    }
    weg.push(von);
    weg.reverse();
    weg
}

fn quer(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    // (out of the park, over the map's edge, on to a place 20 km to the south-east)
    let von = munster::AUSFAHRT[munster::AUSFAHRT.len() - 1];
    let (mut nach, mut weg) = ([0.0; 2], Vec::new());
    for z in [[-4500.0, 18_500.0], [4000.0, 19_500.0], [-4800.0, -17_500.0], [500.0, 20_000.0]] {
        weg = plan(g, land, von, z, 0.0);
        if !weg.is_empty() {
            nach = z;
            break;
        }
    }
    c.check(!weg.is_empty(), || String::from("quer durchs Land führt kein Weg nach Süden oder Norden"));
    // (from the barracks' gate out)
    let mut hinaus = munster::runden(&munster::AUSFAHRT);
    let von = hinaus[0];
    hinaus.extend(weg);
    let weg = hinaus;
    let Some(&erst) = weg.get(3) else { return Ok(()) };
    for (art, tempo) in [(Art::Leopard, 14.0), (Art::Boxer, 14.0)] {
        let mut s = spiel(g, &[(art, von[0], von[1], gier(Vec3::new(von[0], 0.0, von[1]), erst))])?;
        let f = fahren(&mut s, g, land, Some(&weg), nach, tempo);
        erzaehlen(c, art.name(), &f, &mut s);
    }
    Ok(())
}

/// up a motorway's bank from the field, over both its ways, down on the other side: a tank, a wheeled one, a lorry at fifty places each
fn damm(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    let l = land.0;
    let weit = 46.0f64;
    let mut orte: Vec<([f64; 2], [f64; 2], f64)> = Vec::new();
    for k in l.wege.kanten.iter().filter(|k| k.art == landstrich::wege::Art::Autobahn) {
        let mut s = 300.0;
        while s < k.lang() - 300.0 {
            let (m, r) = (k.ort(s, 0.0), k.richtung(s));
            let (m, q) = ([(k.um.0 + m.0) as f64, (k.um.1 + m.1) as f64], [-r.1 as f64, r.0 as f64]);
            let da = s;
            s += 430.0;
            // (a bank to climb, nothing else there: open ground on both sides, dry, no bridge, no wood, no other way)
            let hoch = k.hoehe(da) as f64 - 0.5 * [-weit, weit].map(|d| g.hoehe(m[0] + q[0] * d, m[1] + q[1] * d)).iter().sum::<f64>();
            let frei = (-26..=26).all(|i| {
                let (x, z) = (m[0] + q[0] * 2.0 * i as f64, m[1] + q[1] * 2.0 * i as f64);
                let (fx, fz) = (x as f32, z as f32);
                g.wasser(x, z) <= 0.0 && l.dach(fx, fz) == 0.0 && !l.fluren.decke(fx, fz).wald() && l.kronen(fx, fz) == 0.0
                    && l.netz.korb.an(fx, fz).iter().all(|&t| { let t = &l.netz.stuecke[t as usize]; t.klasse == landstrich::typen::Klasse::Autobahn && !t.bruecke && !t.tunnel })
            });
            if hoch > 1.2 && hoch < 5.0 && frei && land_boden::im_land(m[0], m[1], 300.0) && !land_boden::auf_karte(m[0], m[1]) {
                orte.push((m, q, hoch));
            }
        }
    }
    let je = (orte.len() / 50).max(1);
    let wahl: Vec<_> = orte.iter().step_by(je).take(50).copied().collect();
    c.check(wahl.len() >= 30, || format!("nur {} Stellen am Autobahndamm", wahl.len()));
    let arten = [Art::Leopard, Art::Boxer, Art::LkwHx];
    let mut funde: Vec<String> = Vec::new();
    let mut zahlen = [(0u32, 0.0f64, 0.0f64); 3];
    for (n, &(m, q, hoch)) in wahl.iter().enumerate() {
        for (a, &art) in arten.iter().enumerate() {
            let an = |d: f64| [m[0] + q[0] * d, m[1] + q[1] * d];
            let (von, nach) = if n % 2 == 0 { (an(-weit), an(weit + 22.0)) } else { (an(weit), an(-weit - 22.0)) };
            let mut s = spiel(g, &[(art, von[0], von[1], gier(Vec3::new(von[0], 0.0, von[1]), nach))])?;
            let punkte: Vec<[f64; 2]> = (0..=19).map(|i| { let t = i as f64 / 19.0; [von[0] + (nach[0] - von[0]) * t, von[1] + (nach[1] - von[1]) * t] }).collect();
            let f = fahren(&mut s, g, land, Some(&punkte), nach, 9.0);
            let heil = panzer(&s, 0).schaden.struktur;
            let z = &mut zahlen[a];
            (z.0, z.1, z.2) = (z.0 + u32::from(f.da), z.1.max(f.kippt), z.2.max(f.zeit));
            if !f.da || f.steht > 1.5 || heil < 0.99 {
                funde.push(format!("{} bei {:.0}, {:.0} ({hoch:.1} m hoch): da {}, steht {:.1} s, {:.0} % heil", art.name(), m[0], m[1], f.da, f.steht, 100.0 * heil));
            }
        }
    }
    for (a, z) in arten.iter().zip(zahlen) {
        c.note(&format!("{}: über den Autobahndamm an {} von {} Stellen, höchstens {:.0} Grad geneigt, {:.0} s", a.name(), z.0, wahl.len(), z.1, z.2));
    }
    for f in funde.iter().take(12) {
        c.note(&format!("  {f}"));
    }
    c.check(funde.is_empty(), || format!("an {} Stellen kommt ein Fahrzeug nicht glatt über den Autobahndamm", funde.len()));
    Ok(())
}

/// the way over the roads and streets through these places in turn, in the lane one drives in, a point every some metres
pub fn route(land: Land, orte: &[[f64; 2]]) -> Vec<[f64; 2]> {
    use landstrich::wege::Art as A;
    let w = &land.0.wege;
    let frei = |k: &landstrich::wege::Kante| k.strasse() && !matches!(k.art, A::Autobahn | A::Rampe | A::Feldweg | A::Waldweg);
    let mut alle: Vec<(u32, bool)> = Vec::new();
    for t in orte.windows(2) {
        let p = |q: [f64; 2]| (q[0] as f32, q[1] as f32);
        let mut v = w.route(p(t[0]), p(t[1]), &frei);
        if v.is_empty() {
            return Vec::new();
        }
        // (no turning round on the spot in the town between two legs: a street that one came and the next would go back is not driven at all.  Left in one of them
        // the line jumped from one of its ends to the other, straight through the houses)
        while let (Some(&a), Some(&b)) = (alle.last(), v.first()) && a.0 == b.0 {
            alle.pop();
            if a.1 == b.1 {
                break;
            }
            v.remove(0);
        }
        alle.extend(v);
    }
    w.linie(&alle, 6.0).into_iter().map(|p| [p.0 as f64, p.1 as f64]).collect()
}

fn strasse(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    let laenge = |w: &[[f64; 2]]| -> f64 { w.windows(2).map(|w| sqrt((w[1][0] - w[0][0]) * (w[1][0] - w[0][0]) + (w[1][1] - w[0][1]) * (w[1][1] - w[0][1]))).sum() };
    // (from one of the large towns through two others into a fourth: some forty kilometres)
    let st: Vec<[f64; 2]> = land.0.orte.iter().filter(|o| matches!(o.art, landstrich::orte::OrtArt::Stadt | landstrich::orte::OrtArt::Grossstadt)).map(|o| [o.x as f64, o.z as f64]).collect();
    let mut weg = Vec::new();
    'alle: for a in &st {
        let mut kette = alloc::vec![*a];
        while kette.len() < 4 {
            let l = kette[kette.len() - 1];
            let nach = st.iter().filter(|b| !kette.contains(b)).min_by(|x, y| { let d = |q: &[f64; 2]| (laenge(&[l, *q]) - 11_500.0).abs(); d(x).total_cmp(&d(y)) });
            let Some(b) = nach else { break };
            kette.push(*b);
        }
        let w = route(land, &kette);
        if (laenge(&w) - 42_000.0).abs() < (laenge(&weg) - 42_000.0).abs() {
            weg = w;
            if (38_000.0..48_000.0).contains(&laenge(&weg)) {
                break 'alle;
            }
        }
    }
    let lang = laenge(&weg);
    c.note(&format!("{lang:.0} m Straße von {:.0?} nach {:.0?}", weg.first(), weg.last()));
    c.check(lang > 36_000.0, || format!("die Straßen führen nur {lang:.0} m weit"));
    // (all of the line lies on the streets: it jumps nowhere through a block)
    let daneben = weg.windows(2).flat_map(|w| { let n = (laenge(w) / 2.0) as i32 + 1; (0..n).map(move |i| { let t = i as f64 / n as f64; [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t] }) }).map(|p| (land.0.wege.nah(p[0] as f32, p[1] as f32), p)).fold((0.0f32, [0.0; 2]), |a, b| if b.0 > a.0 { b } else { a });
    c.check(daneben.0 < 3.0, || format!("die Linie der Fahrt verlässt die Straße um {:.0} m bei {:.0?}", daneben.0, daneben.1));
    if weg.len() < 3 {
        return Err(String::from("kein Weg"));
    }
    // (--wer NAME: only that one)
    for (art, tempo) in [(Art::Leopard, 17.0), (Art::Boxer, 22.0)].into_iter().filter(|a| crate::arg("--wer").is_none_or(|w| a.0.datei() == w)) {
        // (--punkte A,B: only that part of the way)
        let teil = crate::arg("--punkte").map(|p| p.split(',').filter_map(|v| v.parse::<usize>().ok()).collect::<Vec<_>>()).filter(|p| p.len() == 2 && p[0] + 2 < p[1] && p[1] < weg.len());
        let weg = teil.map_or(weg.clone(), |p| weg[p[0]..=p[1]].to_vec());
        if let Some(v) = crate::arg("--um").map(|u| u.split(',').filter_map(|v| v.parse::<f64>().ok()).collect::<Vec<_>>()).filter(|v| v.len() == 2) {
            crate::out(&format!("  Punkte dort: {}\n", weg.iter().enumerate().filter(|p| (p.1[0] - v[0]).abs() < 70.0 && (p.1[1] - v[1]).abs() < 70.0).map(|p| format!("{}:{:.0},{:.0}", p.0, p.1[0], p.1[1])).collect::<Vec<_>>().join(" ")));
        }
        let (a, b, z) = (weg[0], weg[2], weg[weg.len() - 1]);
        let mut s = spiel(g, &[(art, a[0], a[1], gier(Vec3::new(a[0], 0.0, a[1]), b))])?;
        let f = fahren(&mut s, g, land, Some(&weg), z, tempo);
        erzaehlen(c, &format!("{} auf der Straße", art.name()), &f, &mut s);
    }
    Ok(())
}

// ---- from the air

/// open even land: the middle of a strip `lang` x `breit` that lies along north and south, no steeper than `steil` over its length, no bump in it
/// larger than `rauh` (m from the even line), dry, no wood, no house, no road
pub fn feld(g: &Gelaende, land: Land, lang: f64, breit: f64, steil: f64, rauh: f64, nr: usize) -> Option<[f64; 2]> {
    let mut ab = 0;
    (0..=nr).map(|_| naechstes_feld(g, land, lang, breit, steil, rauh, &mut ab)).last().flatten()
}

/// the next such field from the throw `ab` on
fn naechstes_feld(g: &Gelaende, land: Land, lang: f64, breit: f64, steil: f64, rauh: f64, ab: &mut i64) -> Option<[f64; 2]> {
    let l = land.0;
    while *ab < 200_000 {
        let k = *ab;
        *ab += 1;
        let w = |q: u64| munster::wurf(k, 21, 940 + q);
        let (x, z) = (6000.0 + 76_000.0 * w(1), -24_000.0 + 48_000.0 * w(2));
        let (a, b) = (g.hoehe(x, z - 0.5 * lang), g.hoehe(x, z + 0.5 * lang));
        if (a - b).abs() > steil * lang {
            continue;
        }
        let gut = (0..=(lang / 20.0) as i32).all(|i| {
            [-0.5, -0.25, 0.0, 0.25, 0.5].iter().all(|q| {
                let (px, pz) = (x + q * breit, z - 0.5 * lang + 20.0 * i as f64);
                let (fx, fz) = (px as f32, pz as f32);
                let soll = a + (b - a) * (i as f64 * 20.0 / lang);
                (g.hoehe(px, pz) - soll).abs() < rauh && g.wasser(px, pz) <= 0.0 && l.kronen(fx, fz) == 0.0 && l.dach(fx, fz) == 0.0 && l.netz.nah(fx, fz, 0.0) > 6.0
            })
        });
        // (nor a tree by itself, a hedge)
        if gut && l.staemme([(x - 0.5 * breit) as f32, (z - 0.5 * lang) as f32, (x + 0.5 * breit) as f32, (z + 0.5 * lang) as f32]).is_empty() {
            return Some([x, z]);
        }
    }
    None
}

/// the player's plane in the air `vor` metres south of a place, on its glide path to it, looking north
fn anflug(s: &mut Spiel, nr: usize, ort: Vec3, vor: f64, tempo: f64) -> Result<(), String> {
    crate::t_abwurf::in_der_luft(s, nr, Vec3::new(ort.x, ort.y + 0.0524 * vor, ort.z + vor), tempo)
}

/// the transports come down on the lesser bases' short runways and stop on them
fn landen_lager(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    use crate::t_jet::{j, v, zeigen};
    let bahnen = land.0.landebahnen();
    c.check(bahnen.len() == 4, || format!("{} Landebahnen", bahnen.len()));
    // ---- all four: level, dry, nothing on them
    for b in &bahnen {
        let (a, e) = (b.enden[0], b.enden[1]);
        let (mut uneben, mut im_weg) = (0.0f64, 0);
        for i in 0..=115 {
            for q in -2..=2 {
                let (t, s) = (i as f32 / 115.0, q as f32 * 0.45 * b.halb);
                let l = landstrich::math::sqrt((e.0 - a.0) * (e.0 - a.0) + (e.1 - a.1) * (e.1 - a.1));
                let (x, z) = (a.0 + (e.0 - a.0) * t - (e.1 - a.1) / l * s, a.1 + (e.1 - a.1) * t + (e.0 - a.0) / l * s);
                uneben = uneben.max((g.hoehe(x as f64, z as f64) - b.y as f64).abs());
                im_weg += u32::from(land.0.dach(x, z) > 0.0 || land.0.kronen(x, z) > 0.0 || g.wasser(x as f64, z as f64) > 0.0 || land.0.netz.nah(x, z, 0.0) < 3.0);
            }
        }
        c.check(uneben < 1.5 && im_weg == 0, || format!("die Bahn von {} ist {uneben:.1} m uneben, an {im_weg} Stellen steht etwas", land.0.orte[b.ort].name));
    }
    for (b, art) in bahnen.iter().step_by(3).zip([Art::A400M, Art::C160]) {
        let y = b.y as f64;
        let [a, e] = b.enden.map(|q| Vec3::new(q.0 as f64, y, q.1 as f64));
        let hin = (e - a).normalize_or_zero();
        let rechts = hin.cross(Vec3::Y);
        let kurs = atan2(hin.x, -hin.z) * 57.3;
        let mut s = spiel(g, &[(art, -960.0, 190.0, 0.0)])?;
        let (vor, tempo) = (3400.0, 78.0);
        let o = a - hin * vor + Vec3::new(0.0, 0.0524 * vor, 0.0);
        crate::t_abwurf::in_der_luft(&mut s, 0, o, tempo)?;
        let rot = physics::Quat::from_axis_angle(Vec3::Y, atan2(-hin.x, -hin.z) + core::f64::consts::PI);
        let (koerper, mitte) = { let p = panzer(&s, 0); (p.koerper, p.bau.mitte) };
        s.sim.set_iso(koerper, physics::Iso::new(o + rot.rotate(mitte), rot));
        s.sim.set_velocity(koerper, hin * tempo, Vec3::ZERO);
        zeigen(&mut s, kurs, 0.0);
        s.tick(&Eingabe { arbeit: true, ..NICHTS });
        let ort = |s: &Spiel| { let d = panzer(s, 0).lage(&s.sim).pos - a; (d.dot(hin), d.dot(rechts), d.y) };
        let mut k = 0;
        while !j(&s).boden && k < 60 * 120 && !panzer(&s, 0).zerstoert() {
            let (laengs, quer, hoch) = ort(&s);
            let soll = (-laengs - 60.0) * 0.0524;
            zeigen(&mut s, kurs - atan2(quer, 400.0) * 57.3, atan2(soll - hoch, 400.0) * 57.3);
            let schnell = v(&s).length();
            s.tick(&Eingabe { vor: if schnell > 68.0 { -1.0 } else if schnell < 63.0 { 1.0 } else { 0.0 }, ..NICHTS });
            k += 1;
        }
        let (auf, _, _) = ort(&s);
        let t = v(&s).length();
        let mut rollt = 0;
        while v(&s).length() > 0.3 && rollt < 60 * 60 {
            let (_, quer, _) = ort(&s);
            zeigen(&mut s, kurs - atan2(quer, 120.0) * 57.3, 0.0);
            s.tick(&Eingabe { bremse: rollt > 20, vor: -1.0, ..NICHTS });
            rollt += 1;
        }
        let (steht, quer, _) = ort(&s);
        let heil = panzer(&s, 0).schaden.struktur;
        c.note(&format!("{} auf {}: setzt {auf:.0} m hinter der Schwelle mit {t:.0} m/s auf, steht nach {steht:.0} von 1150 m, {quer:.0} m neben der Mitte, zu {:.0} % heil", art.name(), land.0.orte[b.ort].name, 100.0 * heil));
        c.check(heil > 0.97 && auf > -30.0 && steht < 1150.0 && quer.abs() < 14.0 && v(&s).length() < 0.5, || format!("{} landet nicht auf {}: aufgesetzt bei {auf:.0} m, steht bei {steht:.0} m, {quer:.0} m daneben, {:.0} %", art.name(), land.0.orte[b.ort].name, 100.0 * heil));
    }
    Ok(())
}

fn landen(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    use crate::t_jet::{haltung, j, v, zeigen};
    let n = "A400M";
    // (one with a free way in from the south, the way out too: no wood before it that is higher than the glide path, no hedge right
    // before it; so broad that it may turn round on it and begin beside its middle)
    let frei = |p: &[f64; 2]| (0..120).all(|i| { let d = 25.0 * i as f64; [-30.0, 0.0, 30.0].iter().all(|q| { let (x, z) = (p[0] + q, p[1] + 850.0 + d); let boden = g.hoehe(p[0], p[1] + 650.0); land_boden::hindernis(land, x, z) < boden + 0.5 + (0.030 * (d - 200.0)).max(0.0) + if d < 200.0 { 1.0 } else { 0.0 } }) });
    let mut ab = 0;
    let Some([x, z]) = core::iter::from_fn(|| naechstes_feld(g, land, 1700.0, 110.0, 0.012, 2.4, &mut ab)).find(|p| frei(p) && land.0.staemme([p[0] as f32 - 45.0, p[1] as f32 + 850.0, p[0] as f32 + 45.0, p[1] as f32 + 1400.0]).is_empty()) else { return Err(String::from("kein ebenes Feld im ganzen Land")) };
    let schwelle = Vec3::new(x, g.hoehe(x, z + 650.0), z + 650.0);
    // (it begins beside the runway, then it is in the air)
    let mut s = spiel(g, &[(Art::A400M, -960.0, 190.0, 0.0)])?;
    boden(&mut s).messen = Some(|| plat::time_us() as u64);
    anflug(&mut s, 0, schwelle, 4200.0, 88.0)?;
    s.tick(&Eingabe { arbeit: true, ..NICHTS });
    let (mut k, mut auf, mut hart, mut kacheln) = (0, 0.0, 0.0f64, 0u64);
    while !j(&s).boden && k < 60 * 120 && !panzer(&s, 0).zerstoert() {
        let l = panzer(&s, 0).lage(&s.sim).pos;
        let soll = schwelle.y + (l.z - schwelle.z - 400.0) * 0.0524;
        let quer = atan2(x - l.x, 400.0) * 57.3;
        zeigen(&mut s, quer, atan2(soll - l.y, 400.0) * 57.3);
        auf = v(&s).y;
        s.tick(&NICHTS);
        kacheln = kacheln.max(boden(&mut s).zeiten.iter().sum());
        k += 1;
    }
    let o = panzer(&s, 0).lage(&s.sim).pos;
    let t = v(&s).length();
    let mut rollt = 0;
    while v(&s).length() > 0.3 && rollt < 60 * 60 {
        hart = hart.max(panzer(&s, 0).flug.as_ref().map_or(0.0, |f| f.aufprall));
        zeigen(&mut s, 0.0, 0.0);
        s.tick(&Eingabe { bremse: rollt > 40, vor: -1.0, ..NICHTS });
        rollt += 1;
    }
    let e = panzer(&s, 0).lage(&s.sim);
    let weg = (e.pos - o).length();
    let (gemacht, sofort) = { let b = boden(&mut s); (b.gemacht, b.sofort) };
    c.note(&format!("{n} auf dem Feld bei {x:.0}, {z:.0}: setzt mit {t:.0} m/s und {:.1} m/s Sinken auf ({hart:.1}), rollt {weg:.0} m, zu {:.0} % heil; {} Kacheln ({} sofort), der Boden höchstens {:.2} ms je Takt", -auf, 100.0 * panzer(&s, 0).schaden.struktur, gemacht, sofort, kacheln as f64 / 1e3));
    c.check(panzer(&s, 0).schaden.struktur > 0.97 && v(&s).length() < 0.5 && weg < 1400.0, || format!("{n}: die Landung auf dem Feld misslingt: {:.0} %, {:.1} m/s, {weg:.0} m", 100.0 * panzer(&s, 0).schaden.struktur, v(&s).length()));
    c.check((e.pos.y - g.hoehe(e.pos.x, e.pos.z)).abs() < 0.6, || format!("{n} steht {:.2} m über dem Boden", e.pos.y - g.hoehe(e.pos.x, e.pos.z)));
    c.check(s.panzer_aussteigen(), || format!("{n}: auf dem Feld kann man nicht aussteigen"));
    lauf(&mut s, 60 * 12, &NICHTS);
    s.benutzen("panzer:0");
    lauf(&mut s, 60, &NICHTS);
    // ---- round where it has room, then off again to the south
    for _ in 0..60 * 90 {
        let h = haltung(&panzer(&s, 0).lage(&s.sim));
        if game::camera::wrap_angle((h[0] - 180.0) / 57.3).abs() < 0.04 {
            break;
        }
        zeigen(&mut s, 180.0, 0.0);
        let t = v(&s).length();
        s.tick(&Eingabe { vor: if t < 4.5 && j(&s).hebel < 0.35 { 1.0 } else if t > 6.0 { -1.0 } else { 0.0 }, ..NICHTS });
    }
    let o = panzer(&s, 0).lage(&s.sim).pos;
    let mut k = 0;
    while (panzer(&s, 0).lage(&s.sim).pos.y < o.y + 150.0) && k < 60 * 90 && !panzer(&s, 0).zerstoert() {
        let hoch = if v(&s).length() > 66.0 { 8.0 } else { 0.0 };
        zeigen(&mut s, 180.0, hoch);
        s.tick(&Eingabe { vor: 1.0, ..NICHTS });
        k += 1;
    }
    let l = panzer(&s, 0).lage(&s.sim).pos;
    c.note(&format!("{n} hebt wieder ab: {:.0} m hoch nach {:.0} s, {:.0} m weiter", l.y - o.y, k as f64 * DT, (l - o).length()));
    c.check(l.y > o.y + 140.0 && panzer(&s, 0).schaden.struktur > 0.97, || format!("{n} kommt vom Feld nicht wieder weg: {:.0} m hoch, {:.0} %", l.y - o.y, 100.0 * panzer(&s, 0).schaden.struktur));
    // ---- a jet flies into things: where it ends it lies, on the ground
    let jet = Art::ALLE.into_iter().find(|a| a.jet().is_some_and(|w| !w.schwebt) && crate::t_abwurf::ladungen(*a).is_empty()).ok_or("kein Jet")?;
    let ort = l_ort(land, landstrich::orte::OrtArt::Stadt, 2);
    let wald = (0..4000).map(|k| [8000.0 + 70_000.0 * munster::wurf(k, 1, 77), -20_000.0 + 40_000.0 * munster::wurf(k, 2, 77)]).find(|p| (-6..=6).all(|i| land.0.kronen(p[0] as f32, (p[1] + 40.0 * i as f64) as f32) > 0.0)).ok_or("kein Wald")?;
    for (was, x, z, h, tempo) in [("den Boden", x, z, 60.0, 260.0), ("den Wald", wald[0], wald[1], 60.0, 90.0), ("die Stadt", ort[0], ort[1], 40.0, 200.0)] {
        let mut s = spiel(g, &[(jet, -981.0, 420.0, 0.0)])?;
        crate::t_abwurf::in_der_luft(&mut s, 0, Vec3::new(x, g.hoehe(x, z) + h, z), tempo)?;
        for _ in 0..60 * 30 {
            if panzer(&s, 0).zerstoert() || panzer(&s, 0).schaden.struktur <= 0.0 {
                break;
            }
            zeigen(&mut s, 0.0, -14.0);
            s.tick(&NICHTS);
        }
        // (until it lies still; from a roof it may slide for a while)
        for _ in 0..4 {
            // (--spur: how it goes on from there, twice a second)
            if crate::flag("--spur") {
                for _ in 0..24 {
                    let (l, v) = (panzer(&s, 0).lage(&s.sim).pos, s.sim.velocity(panzer(&s, 0).koerper).map_or(Vec3::ZERO, |v| v.0));
                    crate::out(&format!("    {was}: {:.1} {:.1} {:.1}, {:.1} über dem Boden, {:.1} {:.1} {:.1} m/s\n", l.x, l.y, l.z, l.y - g.hoehe(l.x, l.z), v.x, v.y, v.z));
                    lauf(&mut s, 30, &NICHTS);
                }
            } else {
                lauf(&mut s, 60 * 12, &NICHTS);
            }
            if s.sim.velocity(panzer(&s, 0).koerper).map_or(0.0, |v| v.0.length()) < 0.5 {
                break;
            }
        }
        let l = panzer(&s, 0).lage(&s.sim).pos;
        let ueber = l.y - g.hoehe(l.x, l.z);
        c.note(&format!("{} in {was}: es liegt {ueber:.1} m über dem Boden, {:.2} m/s", jet.name(), s.sim.velocity(panzer(&s, 0).koerper).map_or(0.0, |v| v.0.length())));
        c.check(panzer(&s, 0).zerstoert(), || format!("{} fliegt durch {was}", jet.name()));
        let tempo = s.sim.velocity(panzer(&s, 0).koerper).map_or(0.0, |v| v.0.length());
        c.check(ueber > -2.0 && ueber < 25.0 && tempo < 0.5, || format!("{} liegt nach {was} {ueber:.1} m über dem Boden", jet.name()));
    }
    // ---- a helicopter: down beside a village, up again, low over its roofs
    let heli = Art::ALLE.into_iter().find(|a| a.fliegt() && a.jet().is_none()).ok_or("kein Hubschrauber")?;
    let [x, z] = feld(g, land, 60.0, 60.0, 0.03, 0.8, 3).ok_or("keine Wiese")?;
    let mut s = spiel(g, &[(heli, x, z, 0.0)])?;
    let h0 = wo(&s, 0).y;
    lauf(&mut s, 60 * 12, &Eingabe { bremse: true, ..NICHTS });
    let hoch = wo(&s, 0).y - h0;
    lauf(&mut s, 60 * 20, &Eingabe { vor: 1.0, ..NICHTS });
    let mut lief = 0;
    while panzer(&s, 0).flug.as_ref().is_some_and(|f| f.luft) && lief < 60 * 90 {
        s.tick(&Eingabe { sinken: true, ..NICHTS });
        lief += 1;
    }
    let l = wo(&s, 0);
    c.note(&format!("{}: {hoch:.0} m hoch, setzt {:.0} m weiter nach {:.0} s auf, zu {:.0} % heil", heli.name(), sqrt((l.x - x) * (l.x - x) + (l.z - z) * (l.z - z)), lief as f64 * DT, 100.0 * panzer(&s, 0).schaden.struktur));
    c.check(hoch > 20.0 && lief < 60 * 90 && panzer(&s, 0).schaden.struktur > 0.9 && (l.y - g.hoehe(l.x, l.z)).abs() < 12.0, || format!("{}: hoch {hoch:.0} m, unten nach {lief} Takten, {:.1} m über dem Boden", heli.name(), l.y - g.hoehe(l.x, l.z)));
    Ok(())
}

fn l_ort(land: Land, art: landstrich::orte::OrtArt, n: usize) -> [f64; 2] {
    land.0.orte.iter().filter(|o| o.art == art).nth(n).map_or([0.0; 2], |o| [o.x as f64, o.z as f64])
}

/// by train: from the west yard's ramp to the farthest town, there every ramp's place is free and level, not to a town an opponent holds
fn bahn(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = spiel(g, &[(Art::Leopard, 0.0, 0.0, 0.0)])?;
    let halte = s.karte.as_ref().and_then(|k| k.bahn.as_ref()).ok_or("keine Bahn")?.halte.clone();
    let staedte = s.karte.as_ref().and_then(|k| k.kasernen.as_ref()).map_or(0, |k| k.liste.len());
    let hof = halte.iter().position(|h| h.kaserne == s.karte.as_ref().and_then(|k| k.kasernen.as_ref()).and_then(|k| k.liste.iter().position(|q| q.haupt && q.seite == Some(0))).unwrap_or(usize::MAX)).ok_or("kein Verladebahnhof im Westen")?;
    c.check(halte.len() * 10 >= staedte * 8, || format!("nur {} Verladerampen für {staedte} Kasernen", halte.len()));
    // ---- onto the yard's ramp by its own tracks: from the place before it up to its level part
    s.benutzen("panzer:0");
    let h = &halte[hof];
    let hinauf = Vec3::new(h.von.x + h.bis.x - 2.0 * h.platz.x, 0.0, h.von.z + h.bis.z - 2.0 * h.platz.z);
    s.versetzen(0, h.platz + Vec3::new(0.0, 0.05, 0.0), physics::math::atan2(-hinauf.x, -hinauf.z));
    lauf(&mut s, 60, &NICHTS);
    let unten = wo(&s, 0).y;
    let mut n = 0;
    while wo(&s, 0).y < unten + 1.0 && n < 60 * 30 {
        let v = panzer(&s, 0).tempo(&s.sim);
        s.tick(&Eingabe { vor: if v < 2.0 { 0.6 } else { 0.0 }, ..NICHTS });
        n += 1;
    }
    lauf(&mut s, 90, &Eingabe { bremse: true, ..NICHTS });
    let ziele = s.bahn_ziele();
    let hier = s.karte.as_ref().and_then(|k| k.bahn.as_ref()).and_then(|b| b.hier);
    c.check(hier == Some(hof), || format!("auf der Rampe des Verladebahnhofs ({:.1} m hoch gefahren in {:.0} s) weiß die Bahn nichts vom Leopard: {hier:?}", wo(&s, 0).y - unten, n as f64 * DT));
    // (not to what the opponent holds)
    let offen = halte.iter().filter(|h| s.karte.as_ref().and_then(|k| k.kasernen.as_ref()).and_then(|k| k.liste.get(h.kaserne)).is_some_and(|k| k.seite != Some(1))).count();
    c.check(ziele.len() + 2 >= offen && ziele.len() < halte.len(), || format!("die Bahn fährt nur zu {} von {offen} Rampen ({} im ganzen)", ziele.len(), halte.len()));
    let Some(&(fern, km)) = ziele.last() else { return Ok(()) };
    c.check(s.bahn_fahren(fern), || String::from("der Zug fährt nicht ab"));
    lauf(&mut s, 60 * 6, &NICHTS);
    let o = wo(&s, 0);
    let weit = |a: Vec3, b: Vec3| sqrt((a.x - b.x) * (a.x - b.x) + (a.z - b.z) * (a.z - b.z));
    c.note(&format!("mit der Bahn {km:.0} km nach {}: {:.1} m neben dem Platz, {:.2} m über dem Boden", halte[fern].name, weit(o, halte[fern].platz), o.y - land_boden::fest(g.land.ok_or("kein Land")?, o.x, o.z)));
    c.check(weit(o, halte[fern].platz) < 1.0 && s.karte.as_ref().and_then(|k| k.bahn.as_ref()).is_some_and(|b| b.fahrt.is_none()), || format!("der Leopard steht nach der Fahrt bei {o:?} statt {:?}", halte[fern].platz));
    // ---- every other place too: level, nothing in it
    let mut schlecht = Vec::new();
    for h in &halte {
        s.versetzen(0, h.platz + Vec3::new(0.0, 0.05, 0.0), h.gier);
        lauf(&mut s, 50, &NICHTS);
        let l = panzer(&s, 0).lage(&s.sim);
        let kippt = l.rot.rotate(Vec3::Y).y.clamp(-1.0, 1.0);
        let vor = weit(l.pos, h.platz);
        lauf(&mut s, 120, &Eingabe { vor: 0.7, ..NICHTS });
        let gefahren = weit(wo(&s, 0), l.pos);
        if vor > 0.8 || kippt < 0.97 || gefahren < 1.5 {
            schlecht.push(format!("{} ({:.0}, {:.0}): {vor:.1} m verschoben, {:.2} aufrecht, {gefahren:.1} m vor", h.name, h.platz.x, h.platz.z, kippt));
        }
    }
    c.note(&format!("{} Verladerampen, {} Plätze davor schlecht {}", halte.len(), schlecht.len(), schlecht.iter().take(4).cloned().collect::<Vec<_>>().join("; ")));
    c.check(schlecht.len() * 12 <= halte.len(), || format!("{} Plätze an Rampen sind nicht frei: {:?}", schlecht.len(), &schlecht[..schlecht.len().min(5)]));
    Ok(())
}

fn abwurf(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    let [x, z] = feld(g, land, 700.0, 300.0, 0.02, 4.0, 0).ok_or("keine Wiese")?;
    let y = g.hoehe(x, z);
    for was in [Some(Art::Jeep), crate::t_abwurf::ladungen(Art::A400M).into_iter().find(|a| *a != Art::Jeep && !a.gezogen())].into_iter().flatten() {
        let mut s = spiel(g, &[(Art::A400M, -960.0, 190.0, 0.0), (was, -960.0, 260.0, 0.0)])?;
        let tempo = crate::t_abwurf::reise(Art::A400M);
        let (_, wer) = crate::t_abwurf::beladen(&mut s, Art::A400M, &[was], Vec3::new(x, y + 320.0, z + 2300.0), tempo)?;
        let k = *wer.first().ok_or("nichts geladen")?;
        c.check(crate::t_abwurf::auf(&mut s), || String::from("die Rampe geht nicht auf"));
        let mut los = 0;
        for i in 0..60 * 70 {
            let o = wo(&s, 0);
            crate::t_jet::zeigen(&mut s, 0.0, ((y + 320.0 - o.y) * 0.05).clamp(-4.0, 4.0));
            let v = s.gefecht.as_ref().and_then(|g| g.schirme.vorschau);
            let jetzt = los == 0 && v.is_some_and(|v| v.drin && v.ort.z < z + 10.0);
            if jetzt {
                los = i;
            }
            let gas = crate::t_abwurf::halten(&s, tempo);
            s.tick(&Eingabe { feuer: jetzt, vor: gas, ..NICHTS });
            if los > 0 && i > los + 60 && s.gefecht.as_ref().is_some_and(|g| !g.schirme.haelt(g.panzer[k].koerper)) {
                break;
            }
        }
        lauf(&mut s, 120, &NICHTS);
        let l = wo(&s, k);
        let weit = sqrt((l.x - x) * (l.x - x) + (l.z - z) * (l.z - z));
        c.note(&format!("{} aus 320 m: {weit:.0} m neben der Mitte der Wiese, {:.2} m über dem Boden, zu {:.0} % heil", was.name(), l.y - g.hoehe(l.x, l.z), 100.0 * panzer(&s, k).schaden.struktur));
        c.check(los > 0 && weit < 160.0 && (l.y - g.hoehe(l.x, l.z)).abs() < 0.8 && panzer(&s, k).schaden.struktur > 0.95, || format!("{}: Abwurf misslungen ({los}), {weit:.0} m daneben, {:.1} m über dem Boden", was.name(), l.y - g.hoehe(l.x, l.z)));
        // ---- and it drives
        s.benutzen("panzer:0");
        if let Some(g) = s.gefecht.as_mut() {
            g.mein = k;
        }
        s.benutzen(&format!("panzer:{k}"));
        lauf(&mut s, 30, &NICHTS);
        lauf(&mut s, 60 * 10, &Eingabe { vor: 1.0, ..NICHTS });
        let m = wo(&s, k);
        let fuhr = sqrt((m.x - l.x) * (m.x - l.x) + (m.z - l.z) * (m.z - l.z));
        c.check(fuhr > 30.0, || format!("{} fährt nach dem Abwurf nur {fuhr:.0} m", was.name()));
    }
    Ok(())
}

fn schlag(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    use game2_core::gefecht::Was;
    // ---- a tank fires over open land: its shell meets the ground far beyond the tiles, its place is black
    let [x, z] = feld(g, land, 500.0, 60.0, 0.03, 3.0, 1).ok_or("keine Wiese")?;
    let mut s = spiel(g, &[(Art::Leopard, x, z + 200.0, 0.0)])?;
    let schuss = |s: &mut Spiel, von: Vec3, nach: Vec3| -> Option<Vec3> {
        let vorher = s.gefecht.as_ref().and_then(|g| g.vorfaelle.last()).map_or(0, |v| v.nr);
        if let Some(gf) = s.gefecht.as_mut() {
            let w = gf.panzer[0].bau.w.waffen.iter().copied().find(|w| w.spreng > 0.0 && w.ladung > 0.5);
            let w = w.unwrap_or(game2_core::waffen::Waffe { spreng: 6.0, ladung: 2.3, scharf: 0.0, ..gf.panzer[0].bau.w.waffen[0] });
            gf.abfeuern(w, von, (nach - von).normalize_or_zero() * w.v0.max(200.0), true, None);
        }
        for _ in 0..60 * 8 {
            s.tick(&NICHTS);
            let v = s.gefecht.as_ref().and_then(|g| g.vorfaelle.iter().find(|v| v.nr > vorher && matches!(v.was, Was::Sprengung | Was::Einschlag | Was::Wasser)));
            if let Some(v) = v {
                return Some(v.ort);
            }
        }
        None
    };
    let von = wo(&s, 0) + Vec3::new(0.0, 3.0, 0.0);
    let fern = Vec3::new(x, g.hoehe(x, z - 500.0), z - 500.0);
    match schuss(&mut s, von + Vec3::new(0.0, 0.0, -6.0), fern) {
        Some(p) => {
            let d = p.y - g.hoehe(p.x, p.z);
            c.note(&format!("eine Granate schlägt {:.0} m weit ein, {d:.2} m über dem Boden", (p - von).length()));
            c.check(d.abs() < 0.9 && (p - von).length() > 100.0, || format!("die Granate platzt {d:.1} m über dem Boden, {:.0} m weit", (p - von).length()));
        }
        None => {
            c.check(false, || String::from("die Granate fliegt durch das Land"));
        }
    }
    lauf(&mut s, 5, &NICHTS);
    c.check(s.karte.as_ref().is_some_and(|k| k.braende.iter().any(|b| b.beton && b.ort.x > 1500.0)), || String::from("der Einschlag im Land hinterlässt nichts Schwarzes"));
    // ---- a house far from everybody
    let ort = l_ort(land, landstrich::orte::OrtArt::Stadt, 1);
    let o = land.0.orte.iter().find(|o| o.x as f64 == ort[0] && o.z as f64 == ort[1]).ok_or("kein Ort")?;
    let haus = o.bestand.haeuser.iter().max_by(|a, b| a.r.total_cmp(&b.r)).ok_or("kein Haus")?;
    let t = o.bestand.teile(haus)[0];
    let (hx, hz) = ((o.x + t.x) as f64, (o.z + t.z) as f64);
    let auf = Vec3::new(hx, g.hoehe(hx, hz) + 0.5 * t.traufe() as f64, hz);
    if let Some(p) = schuss(&mut s, auf + Vec3::new(260.0, 130.0, 40.0), auf) {
        let d = p.y - g.hoehe(p.x, p.z);
        c.check(d > 1.0 && (p - auf).length() < 60.0, || format!("die Granate trifft kein Dach: {d:.1} m über dem Boden, {:.0} m daneben", (p - auf).length()));
    } else {
        c.check(false, || format!("die Granate fliegt durch die Stadt: {:?} in {} bei {hx:.0}, {hz:.0}, Teil {t:?}", haus.art, o.name));
    }
    // ---- trunks: a tank pushes them over, a blast fells them, a car is stopped by them
    for (art, faellt) in [(Art::Leopard, true), (Art::Jeep, false)] {
        let mut s = spiel(g, &[(art, x, z + 200.0, 0.0)])?;
        for k in -8..=8 {
            boden(&mut s).gepflanzt.push(landstrich::typen::Stamm { x: (x + 1.4 * k as f64) as f32, z: (z + 130.0) as f32, r: 0.2, hoch: 17.0, art: landstrich::typen::Baumart::Buche });
        }
        // (the tiles again, with them)
        lauf(&mut s, 5, &NICHTS);
        let k = panzer(&s, 0).koerper;
        let Spiel { karte, sim, .. } = &mut s;
        let b = karte.as_mut().and_then(|k| k.land_boden.as_mut()).ok_or("kein Boden")?;
        sim.set_gravity_scale(k, 0.0);
        for _ in 0..1000 {
            b.tick(sim, &[]);
        }
        lauf(&mut s, 60 * 14, &Eingabe { vor: 1.0, ..NICHTS });
        let d = wo(&s, 0).z - (z + 130.0);
        let n = boden(&mut s).gefallen.len();
        c.check((d < -10.0) == faellt && (n > 0) == faellt, || format!("{}: {n} Bäume gefallen, es steht {d:.0} m vor der Reihe", art.name()));
        if faellt {
            let q = Vec3::new(x + 8.0, g.hoehe(x, z + 130.0) + 0.3, z + 131.0);
            let Spiel { karte, sim, .. } = &mut s;
            let k = karte.as_mut().ok_or("keine Karte")?;
            let m = k.einschlag(sim, q, 40.0, 7, true);
            c.check(m > 0, || String::from("eine Sprengung fällt keinen Baum"));
        }
    }
    // ---- out of a jet: down under the parachute, he stays where he is
    let jet = Art::ALLE.into_iter().find(|a| a.jet().is_some_and(|w| !w.schwebt) && crate::t_abwurf::ladungen(*a).is_empty()).ok_or("kein Jet")?;
    let mut s = spiel(g, &[(jet, -981.0, 420.0, 0.0)])?;
    crate::t_abwurf::in_der_luft(&mut s, 0, Vec3::new(x, g.hoehe(x, z) + 300.0, z + 300.0), 150.0)?;
    lauf(&mut s, 5, &NICHTS);
    s.schleudern();
    let mut t = 0;
    while s.schirm.is_some() && t < 60 * 200 {
        s.tick(&NICHTS);
        t += 1;
    }
    lauf(&mut s, 120, &NICHTS);
    let p = s.figur.position;
    let h = p.y - g.hoehe(p.x, p.z);
    c.note(&format!("mit dem Schleudersitz aus 300 m: nach {:.0} s unten, {h:.2} m über dem Boden", t as f64 * DT));
    c.check(s.schirm.is_none() && p.x > 3000.0 && h.abs() < 0.4 && s.figur.grounded, || format!("der Pilot steht bei {p:?}, {h:.1} m über dem Boden"));
    lauf(&mut s, 60 * 10, &Eingabe { vor: 1.0, ..NICHTS });
    let q = s.figur.position;
    let ging = sqrt((q.x - p.x) * (q.x - p.x) + (q.z - p.z) * (q.z - p.z));
    c.check(ging > 9.0 && (q.y - g.hoehe(q.x, q.z)).abs() < 0.5, || format!("er geht {ging:.1} m in 10 s"));
    Ok(())
}

fn tunnel(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    let netz = &land.0.netz;
    c.note(&format!("{} Tunnel, davon {} für Straßen", netz.tunnel.len(), netz.tunnel.iter().filter(|t| t.klasse.strasse()).count()));
    let filter = Filter::mask(game2_core::welt::EBENE_WELT);
    let mut s = spiel(g, &[])?;
    let ort = |p: ((f32, f32), f32), h: f64| Vec3::new(p.0 .0 as f64, p.1 as f64 + h, p.0 .1 as f64);
    // ---- the way with each tunnel: its points from 40 m before the first mouth to 40 m behind the last
    let weg = |t: &landstrich::typen::Tunnel| {
        let (a, e) = (t.linie[0].0, t.linie[t.linie.len() - 1].0);
        netz.strassen.iter().filter(|q| q.klasse == t.klasse).find_map(|q| {
            let i = q.punkte.iter().position(|p| *p == a)?;
            let k = q.punkte.iter().rposition(|p| *p == e)?;
            let (i, k) = (i.saturating_sub(6), (k + 6).min(q.punkte.len() - 1));
            Some((i..=k).map(|n| (q.punkte[n], q.y[n])).collect::<Vec<_>>())
        })
    };
    let (mut zu, mut leer, mut berg, mut hoch) = (Vec::new(), 0u32, 0u32, 0u32);
    for (nr, t) in netz.tunnel.iter().enumerate() {
        let Some(w) = weg(t) else { continue };
        for (q, p) in w.windows(2).enumerate() {
            let (a, b) = (ort(p[0], 1.6), ort(p[1], 1.6));
            if !land_boden::im_land(a.x, a.z, 90.0) || !land_boden::im_land(b.x, b.z, 90.0) || land_boden::auf_karte(a.x, a.z) {
                continue;
            }
            let Spiel { karte, sim, .. } = &mut s;
            let bo = karte.as_mut().and_then(|k| k.land_boden.as_mut()).ok_or("kein Boden")?;
            bo.tick(sim, &[Bedarf { ort: a, weg: Vec3::ZERO, weit: 12.0, eng: 12.0 }]);
            // (along its middle and near both its walls, a lorry high)
            let d = b - a;
            let l = d.length().max(0.01);
            let quer = Vec3::new(-d.z / l, 0.0, d.x / l);
            for (seite, h) in [(0.0, 0.0), (1.0, 0.0), (-1.0, 0.0), (0.0, 2.6)] {
                let o = a + quer * (seite * (t.halb as f64 - 1.3)) + Vec3::new(0.0, h, 0.0);
                if let Some((_, h)) = sim.world().ray_cast(o, d * (1.0 / l), l, &filter) {
                    if zu.last().is_none_or(|z: &(usize, usize, f64, f64)| z.0 != nr) {
                        zu.push((nr, q, h.point.x, h.point.z));
                        if let Some(korb) = &g.land_korb {
                            c.note(&format!("  Nr. {nr}, Stück {q}, Seite {seite}: {} bei {:.0}, {:.1}, {:.0}", crate::t_land_waende::wer(land, korb, o, d * (1.0 / l), l), h.point.x, h.point.y, h.point.z));
                        }
                    }
                }
            }
            let fehlt = sim.world().ray_cast(a, -Vec3::Y, 2.2, &filter).is_none();
            if fehlt && leer.is_multiple_of(9) {
                c.note(&format!("  Nr. {nr} {:?}, Stück {q} von {}, bei {:.0}, {:.0}: Weg auf {:.1}, Land auf {:.1}, da {}, darunter {:?}", t.klasse, w.len(), a.x, a.z, a.y - 1.6, g.hoehe(a.x, a.z), bo.da(a.x, a.z, 3.0), sim.world().ray_cast(a, -Vec3::Y, 60.0, &filter).map(|h| h.1.point.y)));
            }
            leer += u32::from(fehlt);
        }
        // (its middle: the mountain over it carries, the ceiling is there)
        let m = ort(t.linie[t.linie.len() / 2], 1.6);
        if land_boden::im_land(m.x, m.z, 90.0) {
            let Spiel { karte, sim, .. } = &mut s;
            let bo = karte.as_mut().and_then(|k| k.land_boden.as_mut()).ok_or("kein Boden")?;
            bo.tick(sim, &[Bedarf { ort: m, weg: Vec3::ZERO, weit: 12.0, eng: 12.0 }]);
            let h = g.hoehe(m.x, m.z);
            berg += u32::from(sim.world().ray_cast(Vec3::new(m.x, h + 60.0, m.z), -Vec3::Y, 90.0, &filter).is_none_or(|(_, q)| q.point.y < h - 0.6));
            hoch += u32::from(sim.world().ray_cast(m, Vec3::Y, 8.0, &filter).is_none());
        }
    }
    c.check(zu.is_empty(), || format!("{} Tunnel sind versperrt: {:.0?}", zu.len(), &zu[..zu.len().min(6)]));
    c.check(leer == 0 && berg == 0 && hoch == 0, || format!("{leer} Stellen ohne Sohle, {berg} Berge und {hoch} Decken fehlen"));
    // ---- through the two longest of the roads'
    let mut t: Vec<&landstrich::typen::Tunnel> = netz.tunnel.iter().filter(|t| t.klasse.strasse() && t.anfang && t.ende && t.linie.iter().all(|p| land_boden::im_land(p.0 .0 as f64, p.0 .1 as f64, 400.0))).collect();
    t.sort_by_key(|t| core::cmp::Reverse(t.linie.len()));
    for (art, t) in [Art::Leopard, Art::LkwHx].into_iter().zip(t) {
        let Some(w) = weg(t) else { continue };
        let p: Vec<[f64; 2]> = w.iter().map(|p| [p.0 .0 as f64, p.0 .1 as f64]).collect();
        let mut s = spiel(g, &[(art, p[0][0], p[0][1], gier(Vec3::new(p[0][0], 0.0, p[0][1]), p[2]))])?;
        let f = fahren(&mut s, g, land, Some(&p), p[p.len() - 1], 14.0);
        let tief = t.linie.iter().map(|p| g.hoehe(p.0 .0 as f64, p.0 .1 as f64) - p.1 as f64).fold(0.0, f64::max);
        c.note(&format!("{} durch einen Tunnel von {:.0} m ({:?}, bis {tief:.0} m unter dem Berg): {:.0} m in {:.0} s, {:.0} s gestanden, zu {:.0} % heil, höchstens {:.0} Grad schief", art.name(), t.linie.windows(2).map(|w| (ort(w[1], 0.0) - ort(w[0], 0.0)).length()).sum::<f64>(), t.klasse, f.weg, f.zeit, f.steht, 100.0 * panzer(&s, 0).schaden.struktur, f.kippt));
        c.check(f.da && f.steht < 10.0 && panzer(&s, 0).schaden.struktur > 0.95, || format!("{} kommt nicht durch den Tunnel: nach {:.0} m bei {:.0?}", art.name(), f.weg, f.ende));
    }
    Ok(())
}

fn wald(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    use landstrich::typen::{Baumart, Stamm};
    let [x, z] = feld(g, land, 900.0, 60.0, 0.05, 6.0, 3).ok_or("keine Wiese")?;
    // (350 m to each side of the way, 900 m along it; a ride of 7 m in its middle for the lorry)
    let mut baeume = Vec::new();
    for k in 0..150 {
        for i in 0..116 {
            let w = |q: u64| munster::wurf(i, k, 610 + q) - 0.5;
            let (px, pz) = (x - 348.0 + 6.0 * i as f64 + 3.6 * w(1), z - 450.0 + 6.0 * k as f64 + 3.6 * w(2));
            baeume.push(Stamm { x: px as f32, z: pz as f32, r: (0.16 + 0.12 * w(3)) as f32, hoch: (18.0 + 8.0 * w(4)) as f32, art: if w(5) < 0.0 { Baumart::Fichte } else { Baumart::Buche } });
        }
    }
    for (art, schneise, weit) in [(Art::Leopard, false, 250.0), (Art::LkwHx, true, 300.0)] {
        let mut s = spiel(g, &[])?;
        boden(&mut s).gepflanzt = baeume.iter().copied().filter(|b| !schneise || (b.x as f64 - x).abs() > 3.6).collect();
        boden(&mut s).messen = Some(|| plat::time_us() as u64);
        let o = (Vec3::new(x, g.hoehe(x, z + 470.0) + 0.05, z + 470.0), 0.0);
        s.panzer_dazu(art, o, o);
        s.benutzen("panzer:0");
        lauf(&mut s, 60, &NICHTS);
        let von = wo(&s, 0);
        let (mut b, mut t) = (Vec::new(), Vec::new());
        for _ in 0..60 * 60 {
            let l = panzer(&s, 0).lage(&s.sim);
            let v = l.rot.rotate(Vec3::new(0.0, 0.0, 1.0));
            let schnell = panzer(&s, 0).tempo(&s.sim);
            let t0 = plat::time_us();
            s.tick(&Eingabe { vor: if schnell < 9.0 { 1.0 } else { 0.0 }, seite: (3.0 * v.x + 0.2 * (l.pos.x - x)).clamp(-1.0, 1.0) * -1.0, ..NICHTS });
            t.push((plat::time_us() - t0) as u32);
            b.push(boden(&mut s).zeiten.iter().sum::<u64>() as u32);
        }
        t.sort_unstable();
        b.sort_unstable();
        let q = |v: &[u32], p: usize| v[(v.len() - 1) * p / 1000] as f64 / 1000.0;
        let weg = (wo(&s, 0) - von).length();
        let n = boden(&mut s).gefallen.len();
        c.note(&format!("{} durch einen dichten Wald: {weg:.0} m in 60 s, {n} Bäume gefallen, zu {:.0} % heil; ein Takt {:.2} ms (Median), {:.2} (99 %), davon der Boden {:.2} (99 %), {:.2} (99,9 %) ms", art.name(), 100.0 * panzer(&s, 0).schaden.struktur, q(&t, 500), q(&t, 990), q(&b, 990), q(&b, 999)));
        c.check(weg > weit && (n > 15) != schneise, || format!("{} kommt im Wald {weg:.0} m weit, {n} Bäume fallen", art.name()));
    }
    Ok(())
}

// ---- on foot, over water

/// the player at a place, looking to another
fn hin(s: &mut Spiel, g: &Gelaende, von: [f64; 2], nach: [f64; 2]) {
    s.figur = physics::CharacterState::new(Vec3::new(von[0], g.hoehe(von[0], von[1]) + 0.05, von[1]));
    s.kamera.yaw = gier(Vec3::new(von[0], 0.0, von[1]), nach);
    s.gier = s.kamera.yaw;
    s.kamera_setzen();
    lauf(s, 30, &NICHTS);
}

/// a stream or a river whose water is so wide, the land beside it even, no road or house near: its middle, which way one crosses it (a unit), how
/// wide it is there
fn gewaesser(g: &Gelaende, land: Land, breit: [f64; 2], steil: f64, nr: usize) -> Option<([f64; 2], [f64; 2], f64)> {
    let l = land.0;
    let mut n = 0;
    for lauf in l.wasser.laeufe.iter().step_by(7) {
        let b = (lauf.halb[0] + lauf.halb[1]) as f64;
        if b < breit[0] || b > breit[1] {
            continue;
        }
        let (dx, dz) = ((lauf.b.0 - lauf.a.0) as f64, (lauf.b.1 - lauf.a.1) as f64);
        let e = sqrt(dx * dx + dz * dz);
        let m = [0.5 * (lauf.a.0 + lauf.b.0) as f64, 0.5 * (lauf.a.1 + lauf.b.1) as f64];
        if e < 4.0 || land_boden::auf_karte(m[0], m[1]) || land_boden::auf_karte(m[0] - 700.0, m[1]) || land_boden::auf_karte(m[0] + 700.0, m[1]) || !land_boden::im_land(m[0], m[1], 800.0) {
            continue;
        }
        let q = [-dz / e, dx / e];
        let h = g.hoehe(m[0] - q[0] * (0.5 * b + 9.0), m[1] - q[1] * (0.5 * b + 9.0));
        let gut = (-12..=12).all(|i| {
            let d = i as f64 * 5.0;
            let (x, z) = (m[0] + q[0] * d, m[1] + q[1] * d);
            let (fx, fz) = (x as f32, z as f32);
            (d.abs() < 0.5 * b + 6.0 || (g.hoehe(x, z) - h).abs() < steil * 60.0 && g.wasser(x, z) <= 0.0) && l.dach(fx, fz) == 0.0 && l.netz.nah(fx, fz, 0.0) > 6.0
                // (alders grow along many a brook: no trunk in the lane)
                && [-6.0, -3.0, 0.0, 3.0, 6.0].iter().all(|s| l.kronen((x - q[1] * s) as f32, (z + q[0] * s) as f32) == 0.0)
        }) && l.staemme([(m[0] - 60.0) as f32, (m[1] - 60.0) as f32, (m[0] + 60.0) as f32, (m[1] + 60.0) as f32]).iter().all(|t| { let (u, v) = (t.x as f64 - m[0], t.z as f64 - m[1]); (u * q[1] - v * q[0]).abs() > 4.5 });
        if gut {
            if n == nr {
                return Some((m, q, b));
            }
            n += 1;
        }
    }
    None
}

fn fuss(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    let l = land.0;
    let mut s = spiel(g, &[])?;
    // ---- against a house: he stops at its wall
    let o = l.orte.iter().filter(|o| o.art == landstrich::orte::OrtArt::Dorf).nth(12).ok_or("kein Dorf")?;
    let mut gegen = 0;
    for h in o.bestand.haeuser.iter().filter(|h| h.zahl == 1).take(12) {
        let t = o.bestand.teile(h)[0];
        let e = t.ecke(0.0, 1.0);
        let vor = [(o.x + e.0 + 5.0 * t.hin.0) as f64, (o.z + e.1 + 5.0 * t.hin.1) as f64];
        if l.dach(vor[0] as f32, vor[1] as f32) > 0.0 || g.wasser(vor[0], vor[1]) > 0.0 {
            continue;
        }
        hin(&mut s, g, vor, [(o.x + t.x) as f64, (o.z + t.z) as f64]);
        lauf(&mut s, 60 * 6, &Eingabe { vor: 1.0, ..NICHTS });
        let p = s.figur.position;
        let (u, v) = t.innen(p.x as f32 - o.x, p.z as f32 - o.z);
        let drin = u.abs() < 0.5 * t.breit && v.abs() < 0.5 * t.tief;
        c.check(!drin, || format!("er geht durch die Wand eines Hauses bei {:.0}, {:.0}", o.x + t.x, o.z + t.z));
        gegen += u32::from(!drin && v < 0.5 * t.tief + 0.8);
    }
    c.check(gegen >= 4, || format!("nur an {gegen} Häusern blieb er an der Wand stehen"));
    // ---- over a bridge
    let korb = g.land_korb.clone().ok_or("kein Verzeichnis")?;
    let br = korb.bruecken.iter().filter(|b| b.lang() > 14.0 && b.lang() < 80.0).max_by(|a, b| a.lang().total_cmp(&b.lang())).ok_or("keine Brücke")?;
    let p = |i: usize| [br.linie[i].0 .0 as f64, br.linie[i].0 .1 as f64];
    let (a, b) = (p(0), p(br.linie.len() - 1));
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let lang = sqrt(dx * dx + dz * dz);
    hin(&mut s, g, [a[0] - 4.0 * dx / lang, a[1] - 4.0 * dz / lang], b);
    let mut tief = 0.0f64;
    for k in 0..60 * 40 {
        s.kamera.yaw = gier(s.figur.position, b);
        s.tick(&Eingabe { vor: 1.0, laufen: true, ..NICHTS });
        let q = s.figur.position;
        let t = ((q.x - a[0]) * dx + (q.z - a[1]) * dz) / (lang * lang);
        if t > 1.0 || k > 60 * 38 {
            break;
        }
        if t > 0.02 {
            let soll = br.linie[0].1 as f64 + (br.linie[br.linie.len() - 1].1 - br.linie[0].1) as f64 * t;
            tief = tief.max(soll - q.y);
        }
    }
    let q = s.figur.position;
    c.note(&format!("zu Fuß über eine Brücke von {lang:.0} m: höchstens {tief:.2} m unter ihrer Fahrbahn, am Ende {:.1} m weiter", sqrt((q.x - a[0]) * (q.x - a[0]) + (q.z - a[1]) * (q.z - a[1]))));
    c.check(tief < 1.2 && (q.x - a[0]) * dx + (q.z - a[1]) * dz > 0.95 * lang * lang, || format!("er kommt nicht über die Brücke: {tief:.1} m unter ihr, bei {q:?}"));
    // ---- through a stream, across a river: he swims where it is deep, comes out on the other side
    for (breit, schwimmt) in [([4.0, 9.0], false), ([24.0, 60.0], true)] {
        let Some((m, q, b)) = gewaesser(g, land, breit, 0.12, 0) else {
            c.note(&format!("kein Gewässer von {breit:?} m mit ebenen Ufern"));
            continue;
        };
        let (von, nach) = ([m[0] - q[0] * (0.5 * b + 8.0), m[1] - q[1] * (0.5 * b + 8.0)], [m[0] + q[0] * (0.5 * b + 30.0), m[1] + q[1] * (0.5 * b + 30.0)]);
        hin(&mut s, g, von, nach);
        let (mut nass, mut schwamm, mut drueben) = (0.0f64, false, false);
        for _ in 0..60 * 200 {
            s.kamera.yaw = gier(s.figur.position, nach);
            s.tick(&Eingabe { vor: 1.0, laufen: true, ..NICHTS });
            nass = nass.max(s.schwimmer.tiefe);
            schwamm |= s.schwimmer.an;
            let p = s.figur.position;
            if (p.x - m[0]) * q[0] + (p.z - m[1]) * q[1] > 0.5 * b + 3.0 && !s.schwimmer.an {
                drueben = true;
                break;
            }
        }
        c.note(&format!("{b:.0} m Wasser bei {:.0}, {:.0}: {nass:.2} m tief, er {} {}", m[0], m[1], if schwamm { "schwimmt" } else { "watet" }, if drueben { "hinüber" } else { "und bleibt drin" }));
        c.check(drueben && (schwamm || !schwimmt), || format!("durch {b:.0} m Wasser bei {m:.0?} kommt er nicht: {nass:.1} m, geschwommen {schwamm}, bei {:?}", s.figur.position));
    }
    // ---- out of a vehicle far from home, round it, in again
    let [x, z] = feld(g, land, 60.0, 60.0, 0.04, 0.8, 7).ok_or("keine Wiese")?;
    let mut s = spiel(g, &[(Art::Boxer, x, z, 0.0)])?;
    c.check(s.panzer_aussteigen(), || String::from("aus dem Boxer kommt man im Land nicht heraus"));
    lauf(&mut s, 60 * 2, &NICHTS);
    let p = s.figur.position;
    c.check((p.y - g.hoehe(p.x, p.z)).abs() < 0.4 && s.figur.grounded, || format!("er steht {:.1} m über dem Boden", p.y - g.hoehe(p.x, p.z)));
    lauf(&mut s, 60 * 90, &Eingabe { vor: 1.0, laufen: true, ..NICHTS });
    let l = wo(&s, 0);
    let weg = sqrt((s.figur.position.x - p.x) * (s.figur.position.x - p.x) + (s.figur.position.z - p.z) * (s.figur.position.z - p.z));
    c.check((l.y - g.hoehe(l.x, l.z)).abs() < 0.4, || format!("der Boxer steht, nachdem er {weg:.0} m weit weg ist, {:.1} m neben dem Boden", l.y - g.hoehe(l.x, l.z)));
    s.benutzen("panzer:0");
    lauf(&mut s, 60, &NICHTS);
    lauf(&mut s, 60 * 5, &Eingabe { vor: 1.0, ..NICHTS });
    let m = wo(&s, 0);
    c.check((m - l).length() > 15.0 && (m.y - g.hoehe(m.x, m.z)).abs() < 0.8, || format!("danach fährt er {:.0} m, von {:.1}, {:.1}, {:.1} nach {:.1}, {:.1}, {:.1}, die Figur war {weg:.0} m weit", (m - l).length(), l.x, l.y, l.z, m.x, m.y, m.z));
    Ok(())
}

/// a bridge layer on the way to a gap, a tank behind it: over a stream (`null`: the middle of the gap, `hin`: across it, `weit`: how wide it is), the
/// surface it stands on given -> its bridge lies, the tank got over, how deep it stood
fn legen(g: &Arc<Gelaende>, art: Art, null: [f64; 2], hin: [f64; 2], weit: f64, vorher: &dyn Fn(&mut Spiel)) -> Result<(bool, bool, f64), String> {
    use game2_core::panzer::Legen;
    let b = game2_core::bauart::Bauart::lesen(art)?;
    let (_, profil, _) = b.bruecke.as_ref().ok_or("keine Brücke")?;
    let _ = profil;
    // (it stands so that the middle of its bridge comes over the middle of the gap)
    let vorn = crate::t_fluss::bruecke_vorn(&b).ok_or("keine Brücke")?;
    let ort = |d: f64| [null[0] + hin[0] * d, null[1] + hin[1] * d];
    let gr = atan2(-hin[0], -hin[1]);
    let mut s = spiel(g, &[])?;
    vorher(&mut s);
    let a = ort(-vorn);
    let z = ort(-vorn - 26.0);
    let filter = Filter::mask(game2_core::welt::EBENE_WELT);
    // (the ground first, then what stands on it: on a bridge the deck)
    for (k, q) in [(Art::Leopard, z), (art, a)] {
        s.figur = physics::CharacterState::new(Vec3::new(q[0], g.hoehe(q[0], q[1]) + 30.0, q[1]));
        lauf(&mut s, 2, &NICHTS);
        let y = s.sim.world().ray_cast(Vec3::new(q[0], g.hoehe(q[0], q[1]) + 60.0, q[1]), -Vec3::Y, 200.0, &filter).map_or(0.0, |(_, h)| h.point.y);
        let o = (Vec3::new(q[0], y + 0.05, q[1]), gr);
        s.panzer_dazu(k, o, o);
    }
    s.benutzen("panzer:1");
    lauf(&mut s, 90, &NICHTS);
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    for _ in 0..60 * 120 {
        s.tick(&NICHTS);
        if panzer(&s, 1).legen == Legen::Nichts {
            break;
        }
    }
    if s.gefecht.as_ref().is_none_or(|g| g.bruecken.is_empty()) {
        return Ok((false, false, 0.0));
    }
    // ---- the layer out of the way (into the air beside it: it stays there), the tank over
    let k = panzer(&s, 1).koerper;
    let l = s.sim.iso(k).ok_or("Körper")?;
    s.aussteigen_oder_nicht();
    s.sim.set_iso(k, physics::Iso::new(l.pos + Vec3::new(-hin[1] * 34.0, 6.0, hin[0] * 34.0), l.rot));
    s.benutzen("panzer:0");
    if let Some(g) = s.gefecht.as_mut() {
        g.mein = 0;
    }
    s.benutzen("panzer:0");
    let mut tief = 0.0f64;
    for _ in 0..60 * 60 {
        let l = panzer(&s, 0).lage(&s.sim);
        let v = l.rot.rotate(Vec3::new(0.0, 0.0, 1.0));
        let d = [l.pos.x - null[0], l.pos.z - null[1]];
        let (laengs, quer) = (d[0] * hin[0] + d[1] * hin[1], d[0] * -hin[1] + d[1] * hin[0]);
        if laengs > 0.5 * weit + 9.0 {
            return Ok((true, true, tief));
        }
        let ab = v.x * -hin[1] + v.z * hin[0];
        let schnell = panzer(&s, 0).tempo(&s.sim);
        s.tick(&Eingabe { vor: if schnell < 3.0 { 0.7 } else { 0.0 }, seite: (-4.0 * ab - 0.4 * quer).clamp(-1.0, 1.0), ..NICHTS });
        tief = tief.max(panzer(&s, 0).wasser.tiefe);
    }
    Ok((true, false, tief))
}

trait Aussteigen {
    fn aussteigen_oder_nicht(&mut self);
}

impl Aussteigen for Spiel {
    fn aussteigen_oder_nicht(&mut self) {
        let _ = self.panzer_aussteigen();
        lauf(self, 5, &NICHTS);
    }
}

fn bruecke(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    let leger: Vec<Art> = Art::ALLE.into_iter().filter(|a| game2_core::bauart::Bauart::lesen(*a).is_ok_and(|b| b.bruecke.is_some())).collect();
    let laenge = |a: Art| game2_core::bauart::Bauart::lesen(a).ok().and_then(|b| b.bruecke.as_ref().map(|q| q.1[0][0] - q.1[q.1.len() - 1][0])).unwrap_or(0.0);
    // ---- over streams
    let mut zeile = String::from("über Bäche:");
    for (n, &art) in leger.iter().enumerate() {
        let lang = laenge(art);
        let Some((m, q, b)) = gewaesser(g, land, [5.0, lang - 5.0], 0.02, n % 3) else {
            c.note(&format!("{}: kein Bach mit flachen Ufern bis {:.0} m", art.name(), lang - 5.0));
            continue;
        };
        let (liegt, drueben, tief) = legen(g, art, m, q, b, &|_| {})?;
        zeile += &format!(" {} ({lang:.0} m) über {b:.0} m {}{};", art.name(), if liegt { "liegt" } else { "liegt nicht" }, if drueben { ", Leopard drüben" } else { "" });
        c.check(liegt && drueben && tief < 0.05, || format!("{} über einen Bach von {b:.1} m bei {m:.0?}: liegt {liegt}, der Leopard drüben {drueben}, {tief:.2} m tief im Wasser", art.name()));
    }
    c.note(&zeile);
    // ---- over the gap of a broken bridge
    let korb = g.land_korb.clone().ok_or("kein Verzeichnis")?;
    let mut zeile = String::from("über gesprengte Brücken:");
    for &art in &leger {
        let lang = laenge(art);
        let luecke = (lang - 4.0).min(18.0);
        // (long enough for both of them on its deck, straight, not too narrow)
        let br = korb.bruecken.iter().enumerate().filter(|(_, b)| b.klasse != Klasse::Autobahn && b.klasse != Klasse::Bahn && b.halb > 3.0 && b.lang() as f64 > luecke + 6.0).find(|(_, b)| {
            let (a, e) = (b.linie[0], b.linie[b.linie.len() - 1]);
            let gerade = sqrt(((e.0 .0 - a.0 .0) * (e.0 .0 - a.0 .0) + (e.0 .1 - a.0 .1) * (e.0 .1 - a.0 .1)) as f64);
            b.lang() as f64 - gerade < 0.4 && land_boden::im_land(a.0 .0 as f64, a.0 .1 as f64, 500.0) && ((e.1 - a.1) as f64 / gerade).abs() < 0.03
        });
        let Some((nr, b)) = br else {
            c.note(&format!("{}: keine Brücke, die lang und gerade genug ist", art.name()));
            continue;
        };
        let (a, e) = (b.linie[0], b.linie[b.linie.len() - 1]);
        let l = b.lang() as f64;
        let hin = [(e.0 .0 - a.0 .0) as f64 / l, (e.0 .1 - a.0 .1) as f64 / l];
        let null = [a.0 .0 as f64 + hin[0] * 0.5 * l, a.0 .1 as f64 + hin[1] * 0.5 * l];
        let nr = nr as u32;
        let (liegt, drueben, tief) = legen(g, art, null, hin, luecke, &|s| {
            let Spiel { karte, sim, .. } = s;
            if let Some(b) = karte.as_mut().and_then(|k| k.land_boden.as_mut()) {
                b.sprengen(sim, nr, [(0.5 * (l - luecke)) as f32, (0.5 * (l + luecke)) as f32]);
            }
        })?;
        zeile += &format!(" {} über {luecke:.0} m von {l:.0} m {}{};", art.name(), if liegt { "liegt" } else { "liegt nicht" }, if drueben { ", Leopard drüben" } else { "" });
        c.check(liegt && drueben && tief < 0.05, || format!("{} über eine Lücke von {luecke:.1} m in Brücke {nr}: liegt {liegt}, der Leopard drüben {drueben}, {tief:.2} m tief im Wasser", art.name()));
    }
    c.note(&zeile);
    // ---- those the region has blown up, as they are: the longest bridge reaches over every one of them
    let art = leger.iter().copied().max_by(|a, b| laenge(*a).total_cmp(&laenge(*b))).ok_or("kein Brückenleger")?;
    let kaputt: Vec<(usize, &landstrich::typen::Bruecke)> = korb.bruecken.iter().enumerate().filter(|(_, b)| b.luecke.is_some() && matches!(b.klasse, Klasse::Haupt | Klasse::Neben | Klasse::Weg)).collect();
    let weiteste = kaputt.iter().filter_map(|b| b.1.luecke).map(|l| l[1] - l[0]).fold(0.0, f32::max);
    c.note(&format!("{} Brücken der Straßen sind gesprengt, die weiteste Lücke hat {weiteste:.1} m; {} hat {:.1} m", kaputt.len(), art.name(), laenge(art)));
    let (mut gut, mut alle) = (0, 0);
    let mut zeile = String::new();
    for (nr, b) in kaputt.iter().step_by((kaputt.len() / 14).max(1)).take(14) {
        let Some([a, e]) = b.luecke.map(|l| l.map(|v| v as f64)) else { continue };
        // (a place along its line, on before and behind it)
        let ort = |d: f64| {
            let p = |i: usize| [b.linie[i].0 .0 as f64, b.linie[i].0 .1 as f64];
            let (mut weit, mut i) = (0.0, 0);
            loop {
                let (u, v) = (p(i), p(i + 1));
                let l = sqrt((v[0] - u[0]) * (v[0] - u[0]) + (v[1] - u[1]) * (v[1] - u[1])).max(1e-6);
                if d <= weit + l || i + 2 == b.linie.len() {
                    let t = (d - weit) / l;
                    return [u[0] + (v[0] - u[0]) * t, u[1] + (v[1] - u[1]) * t];
                }
                weit += l;
                i += 1;
            }
        };
        let (u, v, null) = (ort(a), ort(e), ort(0.5 * (a + e)));
        let l = sqrt((v[0] - u[0]) * (v[0] - u[0]) + (v[1] - u[1]) * (v[1] - u[1])).max(1e-6);
        let hin = [(v[0] - u[0]) / l, (v[1] - u[1]) / l];
        let mut wie = legen(g, art, null, hin, e - a, &|_| {})?;
        // (on a ramp that rises its far end hangs in the air: from the other side it goes)
        let herum = !wie.0;
        if herum {
            wie = legen(g, art, null, [-hin[0], -hin[1]], e - a, &|_| {})?;
        }
        let (liegt, drueben, tief) = wie;
        alle += 1;
        gut += u32::from(liegt && drueben && tief < 0.05);
        // (how far its line bends away from the gap's own direction 25 m before and behind it)
        let krumm = [a - 25.0, e + 25.0].map(|d| { let p = ort(d.clamp(0.0, b.lang() as f64)); ((p[0] - null[0]) * hin[1] - (p[1] - null[1]) * hin[0]).abs() }).into_iter().fold(0.0, f64::max);
        zeile += &format!(" Nr. {nr} ({:?}, {:?}, {krumm:.1} m krumm, {:.0} von {:.0} m bei {:.0}, {:.0}): {}{};", b.klasse, b.art, e - a, b.lang(), null[0], null[1], if !liegt { "liegt nicht" } else if herum { "liegt von der anderen Seite" } else { "liegt" }, if drueben { ", drüben" } else { "" });
    }
    c.note(&format!("{gut} von {alle} überbrückt:{zeile}"));
    c.check(alle == 0 || gut * 10 >= alle * 8, || format!("{} überbrückt nur {gut} von {alle} gesprengten Brücken", art.name()));
    Ok(())
}

fn kasernen(s: &Spiel) -> &game2_core::land_kaserne::Kasernen {
    s.karte.as_ref().and_then(|k| k.kasernen.as_ref()).unwrap_or_else(|| unreachable!())
}

/// (the scripts, `cmd 110 N`) 0: on foot at the first town's flag, a tank and a car beside him; 1: two thirds of the time are over; 2: nearly all of
/// it; 3: in the tank; 4: the player and the tank on a road's bridge
pub fn stellen(s: &mut Spiel, was: usize) -> Result<(), String> {
    let nr = kasernen_oder(s)?.liste.iter().position(|k| !k.haupt && !k.lager && k.seite != Some(0)).ok_or("keine Kaserne")?;
    match was {
        0 => {
            if !s.an_kaserne(nr, Some(Art::Leopard)) {
                return Err(String::from("dort beginnt nichts"));
            }
            // (at the mast itself, whatever way off the vehicles stand: he takes it)
            let f = kasernen_oder(s)?.liste[nr].fahne;
            s.figur = physics::CharacterState::new(f + Vec3::new(2.5, 0.05, 2.5));
            s.kamera_setzen();
        }
        1 | 2 => {
            if let Some(q) = s.karte.as_mut().and_then(|k| k.kasernen.as_mut()).and_then(|k| k.liste.get_mut(nr)) {
                q.uhr = if was == 1 { 20.0 } else { 29.0 };
            }
        }
        3 => {
            let k = s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art == Art::Leopard)).ok_or("kein Leopard")?;
            s.benutzen(&format!("panzer:{k}"));
        }
        4 => {
            let k = s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art == Art::Leopard)).ok_or("kein Leopard")?;
            let korb = s.karte.as_ref().and_then(|k| k.gelaende.land_korb.clone()).ok_or("kein Land")?;
            let b = korb.bruecken.iter().filter(|b| b.luecke.is_none() && b.klasse.strasse() && b.lang() > 40.0 && b.halb > 3.0).min_by(|a, b| a.lang().total_cmp(&b.lang())).ok_or("keine Brücke")?;
            let m = b.linie.len() / 2;
            let (p, q) = (b.linie[m], b.linie[m - 1]);
            s.versetzen(k, Vec3::new(p.0 .0 as f64, p.1 as f64 + 0.05, p.0 .1 as f64), gier(Vec3::new(q.0 .0 as f64, 0.0, q.0 .1 as f64), [p.0 .0 as f64, p.0 .1 as f64]));
            s.benutzen(&format!("panzer:{k}"));
        }
        // (on the platform of the west loading yard)
        5 => {
            let k = s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art == Art::Leopard)).ok_or("kein Leopard")?;
            let l = s.karte.as_ref().and_then(|k| k.gelaende.land).ok_or("kein Land")?.0;
            let h = s.karte.as_ref().and_then(|k| k.bahn.as_ref()).and_then(|b| b.halte.iter().find(|h| (h.platz.x).abs() < 6000.0 && h.name.starts_with("Munster"))).cloned().ok_or("kein Verladebahnhof")?;
            let m = (h.von + h.bis) * 0.5;
            let hoch = landstrich::ladehof::RAMPENHOCH as f64;
            s.versetzen(k, Vec3::new(m.x, l.hoehe(m.x as f32, m.z as f32) as f64 + hoch + 0.1, m.z), gier(h.von, [h.bis.x, h.bis.z]));
            s.benutzen(&format!("panzer:{k}"));
        }
        _ => return Err(format!("{was} gibt es nicht")),
    }
    Ok(())
}

fn kasernen_oder(s: &Spiel) -> Result<&game2_core::land_kaserne::Kasernen, String> {
    s.karte.as_ref().and_then(|k| k.kasernen.as_ref()).ok_or_else(|| String::from("kein Land"))
}

fn kaserne(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    use game2_core::land_kaserne::{EINNEHMEN, NAH};
    use landstrich::orte::OrtArt;
    let mut s = spiel(g, &[(Art::Leopard, 0.0, 780.0, 0.0), (Art::T90M, 30.0, 780.0, 0.0)])?;
    if let Some(gf) = s.gefecht.as_mut() {
        gf.panzer[1].seite = 1;
    }
    // ---- one for each town and base: those in the west blue's, those in the east red's, that of the city between them nobody's
    let staedte = land.0.orte.iter().filter(|o| matches!(o.art, OrtArt::Stadt | OrtArt::Grossstadt | OrtArt::Stuetzpunkt)).count();
    let liste = kasernen(&s).liste.clone();
    let klein: Vec<usize> = (0..liste.len()).filter(|&k| !liste[k].haupt).collect();
    c.note(&format!("{} Kasernen für {staedte} Städte, {} davon Attrappen", klein.len(), liste.iter().filter(|k| k.attrappe).count()));
    c.check(liste.len() == klein.len() + 2 && klein.len() * 10 >= staedte * 9, || format!("nur {} Kasernen für {staedte} Städte", klein.len()));
    let haupt: Vec<Option<u8>> = liste.iter().filter(|k| k.haupt).map(|k| k.seite).collect();
    let mitte = landstrich::MITTE as f64;
    let richtig = |k: &game2_core::land_kaserne::Kaserne| k.seite.is_none_or(|s| s == u8::from(k.fahne.x > mitte));
    c.check(haupt == [Some(0), Some(1)] && liste.iter().all(richtig) && liste.iter().filter(|k| k.seite.is_none()).count() == 1 && liste.iter().filter(|k| k.lager).count() == 4, || format!("am Anfang gehören die großen {haupt:?}, die anderen {:?}", kasernen(&s).zahl()));
    // ---- the front: from the northern edge to the southern, what blue holds on its left
    let auf_seite = |k: &game2_core::land_kaserne::Kasernen| {
        let front = k.front();
        let lang = front.iter().map(|l| l.len()).max().unwrap_or(0);
        let falsch = k.liste.iter().filter(|q| q.seite.is_some()).filter(|q| {
            let (mut best, mut links) = (f64::MAX, true);
            for w in front.iter().flat_map(|l| l.windows(2)) {
                let e = landstrich::lot(q.fahne.x as f32, q.fahne.z as f32, w[0][0] as f32, w[0][1] as f32, w[1][0] as f32, w[1][1] as f32);
                if (e[0] as f64) < best {
                    (best, links) = (e[0] as f64, e[2] < 0.0);
                }
            }
            links != (q.seite == Some(0))
        }).count();
        (lang, falsch, front.len())
    };
    let (lang, falsch, zahl) = auf_seite(kasernen(&s));
    c.check(lang > 50 && falsch == 0 && zahl == 1, || format!("die Front: {zahl} Linien, die längste mit {lang} Punkten, {falsch} Kasernen auf der falschen Seite"));
    for k in &liste {
        for (o, _) in k.plaetze.iter().copied().chain([(k.fahne, 0.0), (k.landeplatz, 0.0)]) {
            let gut = g.wasser(o.x, o.z) <= 0.0 && land.0.dach(o.x as f32, o.z as f32) == 0.0 && g.steil(o.x, o.z) < 0.2;
            c.check(gut || k.haupt, || format!("{}: ein Platz bei {:.0}, {:.0} ist nass, steil oder bebaut", k.name, o.x, o.z));
        }
    }
    // ---- on foot: whoever leaves too early has nothing, who stays has it
    let wahl = |s: Option<u8>| klein.iter().copied().find(|&k| liste[k].seite == s && !liste[k].lager);
    let (Some(a), Some(b)) = (wahl(None), wahl(Some(1))) else { return Err(String::from("keine Kasernen")) };
    s.panzer_aussteigen();
    let f = liste[a].fahne;
    hin(&mut s, g, [f.x + 3.0, f.z + 3.0], [f.x, f.z]);
    lauf(&mut s, (60.0 * (EINNEHMEN - 3.0)) as u32, &NICHTS);
    let (tuch, hoch) = kasernen(&s).liste[a].tuch();
    c.check(kasernen(&s).liste[a].seite.is_none() && tuch == Some(0) && hoch > 0.5, || format!("nach 27 s: {:?}, Fahne {tuch:?} auf {hoch:.2}", kasernen(&s).liste[a].seite));
    hin(&mut s, g, [f.x + NAH + 20.0, f.z], [f.x, f.z]);
    lauf(&mut s, 60 * 16, &NICHTS);
    c.check(kasernen(&s).liste[a].seite.is_none() && kasernen(&s).liste[a].uhr == 0.0 && kasernen(&s).liste[a].tuch() == (None, 1.0), || String::from("wer weggeht, behält den Fortschritt"));
    hin(&mut s, g, [f.x + 3.0, f.z + 3.0], [f.x, f.z]);
    lauf(&mut s, 60 * 31, &NICHTS);
    let gesagt = s.meldung.as_ref().is_some_and(|m| m.text.starts_with("Kaserne {} eingenommen") && m.werte == [liste[a].name.clone()]);
    c.check(kasernen(&s).liste[a].seite == Some(0) && gesagt, || format!("nach 31 s: {:?}, gesagt {gesagt}", kasernen(&s).liste[a].seite));
    // ---- in a vehicle; an opponent near by holds it up, only while the crews are awake
    let f = liste[b].fahne;
    s.versetzen(0, f + Vec3::new(8.0, 0.1, 0.0), 0.0);
    s.versetzen(1, f + Vec3::new(60.0, 0.1, 30.0), 0.0);
    s.figur = physics::CharacterState::new(f + Vec3::new(12.0, 0.1, 0.0));
    s.benutzen("panzer:0");
    lauf(&mut s, 60 * 2, &NICHTS);
    if let Some(gf) = s.gefecht.as_mut() {
        gf.an = true;
    }
    s.tick(&NICHTS);
    c.check(kasernen(&s).hier == Some((b, true)), || format!("mit einem Gegner daneben: {:?}", kasernen(&s).hier));
    if let Some(gf) = s.gefecht.as_mut() {
        gf.an = false;
    }
    lauf(&mut s, 60 * 31, &NICHTS);
    c.check(kasernen(&s).liste[b].seite == Some(0), || String::from("im Fahrzeug nimmt man sie nicht ein"));
    // ---- the round goes on: a new game begins there, its vehicles on their places
    let runde = crate::militaer::Runde::von(&s).ok_or("keine Runde")?;
    let von_anfang = klein.iter().filter(|&&k| liste[k].seite == Some(0)).count();
    let eigene = runde.eigene();
    c.check(eigene.contains(&a) && eigene.contains(&b) && eigene.len() == von_anfang + 2 && runde.samen == land.0.seed, || format!("eigene in der Runde: {eigene:?}, erwartet {von_anfang} und {:?}", [a, b]));
    let (lang, falsch, zahl) = auf_seite(kasernen(&s));
    c.check(lang > 30 && falsch == 0, || format!("die Front nach zwei Eroberungen: {zahl} Linien, {falsch} Kasernen auf der falschen Seite"));
    // ---- who has all of them, the main barracks and the bases too, is told so, once
    if let Some(k) = s.karte.as_mut().and_then(|k| k.kasernen.as_mut()) {
        let fast: Vec<Option<u8>> = k.liste.iter().enumerate().map(|(n, _)| if n == b { Some(1) } else { Some(0) }).collect();
        k.setzen(&fast);
    }
    c.check(kasernen(&s).sieger().is_none() && kasernen(&s).front().len() == 1, || String::from("mit einer roten Kaserne ist die Runde nicht zu Ende"));
    s.meldung = None;
    lauf(&mut s, 60 * 31, &NICHTS);
    let gesagt = s.meldung.as_ref().is_some_and(|m| m.text.starts_with("Alle Kasernen von Rot"));
    c.check(kasernen(&s).sieger() == Some(0) && kasernen(&s).front().is_empty() && gesagt, || format!("alles eingenommen: Sieger {:?}, gesagt {gesagt}", kasernen(&s).sieger()));
    let mut s = crate::t_munster::spiel(g)?;
    if let Some(k) = s.karte.as_mut().and_then(|k| k.kasernen.as_mut()) {
        k.setzen(&runde.kasernen.iter().map(|k| k.seite).collect::<Vec<_>>());
    }
    let w = crate::militaer::Wahl { karte: String::from("landstrich"), standort: crate::militaer::Standort::Kaserne, kaserne: Some((b, 0)), ..Default::default() };
    crate::militaer::aufstellen(&mut s, &w);
    lauf(&mut s, 60 * 3, &NICHTS);
    let p = s.figur.position;
    let weit = |o: Vec3| sqrt((o.x - f.x) * (o.x - f.x) + (o.z - f.z) * (o.z - f.z));
    let am_wagen = s.gefecht.iter().flat_map(|g| &g.panzer).any(|q| (q.lage(&s.sim).pos - p).length() < 16.0);
    c.check((weit(p) < 6.0 || weit(p) < 130.0 && am_wagen) && s.figur.grounded && (p.y - g.hoehe(p.x, p.z)).abs() < 0.4, || format!("er beginnt {:.0} m neben der Fahne, {:.1} m über dem Boden", weit(p), p.y - g.hoehe(p.x, p.z)));
    let da: Vec<&str> = s.gefecht.iter().flat_map(|g| &g.panzer).filter(|q| weit(q.lage(&s.sim).pos) < 130.0).map(|q| q.bau.art.datei()).collect();
    let heil = s.gefecht.iter().flat_map(|g| &g.panzer).filter(|q| weit(q.lage(&s.sim).pos) < 130.0).all(|q| { let o = q.lage(&s.sim).pos; (o.y - g.hoehe(o.x, o.z)).abs() < 0.5 && q.schaden.struktur > 0.99 });
    c.note(&format!("in {} stehen {da:?}", liste[b].name));
    c.check(da.contains(&"leopard") && da.contains(&"jeep") && heil, || format!("an der Kaserne stehen {da:?}, heil {heil}"));
    // ---- the east airfield: a few, all on the ground; the red player begins there, the A400M takes off
    let mut s = crate::t_munster::spiel(g)?;
    let w = crate::militaer::Wahl { karte: String::from("landstrich"), standort: crate::militaer::Standort::Ost, ..Default::default() };
    crate::militaer::aufstellen(&mut s, &w);
    lauf(&mut s, 90, &NICHTS);
    let ost: Vec<usize> = s.gefecht.iter().flat_map(|g| &g.panzer).filter(|q| q.lage(&s.sim).pos.x > 80_000.0).map(|q| q.nr).collect();
    let steht = ost.iter().all(|&k| { let o = wo(&s, k); (o.y - g.hoehe(o.x, o.z)).abs() < 0.6 && panzer(&s, k).ruht && panzer(&s, k).seite == 1 });
    let namen: Vec<&str> = ost.iter().map(|&k| panzer(&s, k).bau.art.name()).collect();
    c.note(&format!("am Platz im Osten: {namen:?}"));
    c.check((8..=12).contains(&ost.len()) && steht, || format!("im Osten stehen {} Fahrzeuge, alle am Boden und rot: {steht}", ost.len()));
    c.check(s.figur.position.x > 80_000.0 && s.gefecht.as_ref().is_some_and(|g| g.seite == 1), || String::from("Rot beginnt nicht im Osten"));
    let k = ost.iter().copied().find(|&k| panzer(&s, k).bau.art == Art::A400M).ok_or("im Osten steht keine A400M")?;
    let o = wo(&s, k);
    s.versetzen(k, Vec3::new(OST + game2_core::flugplatz::BAHN_X, o.y, 700.0), 0.0);
    s.benutzen(&format!("panzer:{k}"));
    let mut n = 0;
    while wo(&s, k).y < 200.0 && n < 60 * 120 {
        let hoch = if crate::t_jet::v(&s).length() > 66.0 { 8.0 } else { 0.0 };
        crate::t_jet::zeigen(&mut s, 0.0, hoch);
        s.tick(&Eingabe { vor: 1.0, ..NICHTS });
        n += 1;
    }
    c.check(wo(&s, k).y >= 200.0 && panzer(&s, k).schaden.struktur > 0.98, || format!("die A400M kommt im Osten nur {:.0} m hoch", wo(&s, k).y));
    Ok(())
}

fn rand(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let (x1, z0) = (landstrich::X1 as f64, landstrich::Z0 as f64);
    // (dry even places near the edge in the east and in the north)
    let eben = |x: f64, z: f64, hin: [f64; 2]| (0..=30).all(|i| { let (px, pz) = (x + hin[0] * 6.0 * i as f64, z + hin[1] * 6.0 * i as f64); g.wasser(px, pz) < 0.3 && g.steil(px, pz) < 0.3 });
    let ost = (0..400).map(|k| -20_000.0 + 100.0 * k as f64).find(|&z| eben(x1 - 210.0, z, [1.0, 0.0])).ok_or("kein Platz am Ostrand")?;
    let nord = (0..800).map(|k| 4000.0 + 100.0 * k as f64).find(|&x| eben(x, z0 + 210.0, [0.0, -1.0])).ok_or("kein Platz am Nordrand")?;
    let heli = Art::ALLE.into_iter().find(|a| a.fliegt() && a.jet().is_none()).ok_or("kein Hubschrauber")?;
    for (art, x, z, w) in [(Art::Leopard, x1 - 210.0, ost, -0.5 * core::f64::consts::PI), (Art::Leopard, nord, z0 + 210.0, 0.0), (heli, x1 - 600.0, ost, -0.5 * core::f64::consts::PI)] {
        let mut s = spiel(g, &[(art, x, z, w)])?;
        if art == heli {
            lauf(&mut s, 60 * 10, &Eingabe { bremse: true, ..NICHTS });
        }
        let mut weit = f64::MAX;
        for _ in 0..60 * 45 {
            s.tick(&Eingabe { vor: 1.0, ..NICHTS });
            let o = wo(&s, 0);
            weit = weit.min(x1 - o.x).min(o.z - z0);
        }
        c.note(&format!("{} am Rand des Landes: höchstens bis {weit:.0} m davor, zu {:.0} % heil", art.name(), 100.0 * panzer(&s, 0).schaden.struktur));
        c.check(weit > 50.0 && weit < 400.0 && panzer(&s, 0).schaden.struktur > 0.95, || format!("{} kommt bis {weit:.0} m vor den Rand, {:.0} % heil", art.name(), 100.0 * panzer(&s, 0).schaden.struktur));
    }
    Ok(())
}

fn kosten(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    let allein = crate::app::munster_gelaende_in(None);
    let [x, z] = feld(g, land, 900.0, 60.0, 0.05, 6.0, 2).ok_or("kein Feld")?;
    let stadt = land.0.orte.iter().find(|o| o.art == landstrich::orte::OrtArt::Grossstadt).ok_or("keine Stadt")?;
    // (along a street of the city, as far as it goes straight on)
    let strasse = stadt.bestand.gassen.iter().filter(|g| g.halb > 2.8).flat_map(|g| g.punkte.windows(2)).max_by(|a, b| { let l = |w: &[(f32, f32)]| (w[1].0 - w[0].0) * (w[1].0 - w[0].0) + (w[1].1 - w[0].1) * (w[1].1 - w[0].1); l(a).total_cmp(&l(b)) }).ok_or("keine Straße")?;
    let (a, b) = ([(stadt.x + strasse[0].0) as f64, (stadt.z + strasse[0].1) as f64], [(stadt.x + strasse[1].0) as f64, (stadt.z + strasse[1].1) as f64]);
    let mut alle = Vec::new();
    for (was, gel, ort, w) in [("am Platz ohne Land", &allein, [-40.0, 520.0], 0.6), ("am Platz im Land", g, [-40.0, 520.0], 0.6), ("querfeldein", g, [x, z + 420.0], 0.0), ("in der Stadt", g, a, gier(Vec3::new(a[0], 0.0, a[1]), b))] {
        let mut s = crate::t_munster::spiel(gel)?;
        let k = s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art == Art::Leopard)).ok_or("kein Leopard")?;
        s.versetzen(k, Vec3::new(ort[0], gel.hoehe(ort[0], ort[1]) + 0.15, ort[1]), w);
        s.benutzen(&format!("panzer:{k}"));
        lauf(&mut s, 120, &NICHTS);
        if let Some(b) = s.karte.as_mut().and_then(|k| k.land_boden.as_mut()) {
            b.messen = Some(|| plat::time_us() as u64);
        }
        let von = wo(&s, k);
        alle.push((was, s, k, von, Vec::new(), Vec::new()));
    }
    // (half a second of each in turn, fifty times: what else the machine does meanwhile falls on all of them alike, not on whichever was at it)
    for _ in 0..50 {
        for (_, s, _, _, t, b) in &mut alle {
            for _ in 0..30 {
                let t0 = plat::time_us();
                s.tick(&Eingabe { vor: 1.0, ..NICHTS });
                t.push((plat::time_us() - t0) as u32);
                b.push(s.karte.as_ref().and_then(|k| k.land_boden.as_ref()).map_or(0, |b| b.zeiten.iter().sum::<u64>() as u32));
            }
        }
    }
    let mut mitte = Vec::new();
    for (was, s, k, von, mut t, mut b) in alle {
        t.sort_unstable();
        b.sort_unstable();
        let q = |v: &[u32], p: usize| v[(v.len() - 1) * p / 1000] as f64 / 1000.0;
        c.note(&format!("{was}: ein Takt {:.2} ms (Median), {:.2} (95 %), {:.2} (99 %); davon der Boden {:.3} / {:.3} / {:.3} ms; {:.0} m weit", q(&t, 500), q(&t, 950), q(&t, 990), q(&b, 500), q(&b, 950), q(&b, 990), (wo(&s, k) - von).length()));
        mitte.push(q(&t, 500));
    }
    c.check(mitte.iter().skip(1).all(|m| m - mitte[0] < 1.0 + 0.5 * mitte[0]), || format!("ein Takt im Land kostet {mitte:.2?} ms, am Platz ohne Land {:.2}", mitte[0]));
    Ok(())
}

/// everything that moves, to the last bit
pub fn summe(s: &Spiel) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut dazu = |v: f64| h = (h ^ v.to_bits()).wrapping_mul(0x0100_0000_01b3);
    let f = s.figur.position;
    [f.x, f.y, f.z].into_iter().for_each(&mut dazu);
    for p in s.gefecht.iter().flat_map(|g| &g.panzer) {
        let l = p.lage(&s.sim);
        [l.pos.x, l.pos.y, l.pos.z, l.rot.x, l.rot.y, l.rot.z, l.rot.w].into_iter().for_each(&mut dazu);
    }
    h
}

fn gleich(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    let [x, z] = feld(g, land, 700.0, 300.0, 0.02, 4.0, 1).ok_or("keine Wiese")?;
    let mut s = Vec::new();
    for _ in 0..2 {
        // (a tank drives, a car comes down out of a plane, a helicopter stands in a town)
        let ort = l_ort(land, landstrich::orte::OrtArt::Stadt, 4);
        let mut q = spiel(g, &[(Art::A400M, -960.0, 190.0, 0.0), (Art::Jeep, -960.0, 260.0, 0.0), (Art::Leopard, x + 80.0, z + 300.0, 0.0), (Art::Boxer, ort[0], ort[1], 1.0)])?;
        crate::t_abwurf::beladen(&mut q, Art::A400M, &[Art::Jeep], Vec3::new(x, g.hoehe(x, z) + 250.0, z + 1500.0), crate::t_abwurf::reise(Art::A400M))?;
        crate::t_abwurf::auf(&mut q);
        q.tick(&Eingabe { feuer: true, ..NICHTS });
        lauf(&mut q, 60 * 25, &NICHTS);
        q.benutzen("panzer:2");
        lauf(&mut q, 60 * 40, &Eingabe { vor: 1.0, seite: 0.1, ..NICHTS });
        s.push((summe(&q), wo(&q, 2), wo(&q, 1)));
    }
    c.note(&format!("zweimal gerechnet: {:016x}, {:016x}", s[0].0, s[1].0));
    c.check(s[0].0 == s[1].0, || format!("zwei gleiche Läufe gehen auseinander: {:?} und {:?}", s[0], s[1]));
    Ok(())
}

const _: f64 = SEITE;
