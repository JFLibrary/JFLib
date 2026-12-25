// t_munster -- (Munster) game2 --test munster: the training area without a picture; game2 --munster-bilder DIR [--nur NAME,..]: its pictures
// offscreen (needs a baked world for the models), what a frame of it costs; game2 --munster-schlacht [--sekunden S]: a fight there without a picture
//
//   boden       level places are level, the concrete lies on them, the pool holds water, the ditch is one; the collision is the surface the numbers
//               say; no tree stands on a road, in a building or on the range
//   aufstellung every vehicle has its place, stands on it and touches no other
//   wege        a crew finds its way from the south to the village and to the north, along ways a vehicle can take
//   baum        a tank knocks a pine down and drives on
//   erde        a blade takes the ground off and pushes it on, the collision follows; what is poured lies there; concrete stays as it is
//   seil        one tank tows another along; the rope goes off again
//   bruecke     a bridge over the ditch carries a tank, without it the tank is stuck; it comes up again
//   bahn        a shell through a target folds it and counts, beside it does not; it comes up again; the moving ones move
//   fahrt       every vehicle on the ground drives the sandy ways and across the open land without being held up
//   krater      (military wave 1) a shell of 155 mm on the heath leaves a bowl, a rim and heaps, the earth is all there or counted, the
//               collision follows, the same every time; a tank drives through it, a light car does not get out of a bomb's; concrete only
//               turns black
//   abschuss    a gun's shell through a trunk fells the tree its way, beside it or an automatic cannon's does not; a blast fells those round
//               it away from it

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bauart::{Antrieb, Art};
use game2_core::munster::{self, Gelaende, BAHN_X, BAHN_Z, DORF, FURT, GRABEN, HELI, HOF, LAGER, LAGER_Y, PADS};
use game2_core::panzer_ki::Strassen;
use game2_core::spiel::{Eingabe, Modus, Spiel, DT};
use physics::{Filter, Iso, Quat, Vec3};

use crate::t_panzer::{lauf, neigung, GRAD};
use crate::{out, Ctx};

pub fn run(c: &mut Ctx) {
    licht(c);
    let mut alle = || -> Result<(), String> {
        let t0 = plat::time_us();
        let g = crate::app::munster_gelaende();
        let t1 = plat::time_us();
        // (--teil wieder_da: only that)
        if crate::nur_teil().as_deref() == Some("wieder_da") {
            return wieder_da(c, &g);
        }
        let mut s = spiel(&g)?;
        let t2 = plat::time_us();
        c.note(&format!("das Gelände in {:.2} s, das Spiel darin in {:.2} s; {} Bäume, {} dahinter, {} Bauten", (t1 - t0) as f64 / 1e6, (t2 - t1) as f64 / 1e6, g.baeume.len(), g.ferne.len(), g.bauten.len()));
        boden(c, &g, &s)?;
        aufstellung(c, &mut s)?;
        crate::schritt::pruefen(c, &g)?;
        crate::schritt::wege_pruefen(c, &g)?;
        wieder_da(c, &g)?;
        antreten(c, &g)?;
        wege(c, &g)?;
        baum(c, &g)?;
        bahn(c, &g)?;
        erde(c, &g)?;
        dachs(c, &g)?;
        krater(c, &g)?;
        abschuss(c, &g)?;
        seil(c, &g)?;
        bruecke(c, &g)?;
        bruecke_zwei(c, &g)?;
        bruecken(c, &g)?;
        versorgen(c, &g)?;
        fahrt(c, &g)?;
        wechseln(c, &g)
    };
    if let Err(e) = alle() {
        c.check(false, || e);
    }
}

/// (engine wave 1) every time of day in every weather has an air and a light; the town's two are those the user accepted (a white wall in the
/// sun, the shade under the sky)
fn licht(c: &mut Ctx) {
    use crate::szene::{licht, Ort, Tageszeit, Wetter};
    let mut modell: Option<render3d::AirModel> = None;
    // ((the region) with its own times and weathers)
    for ort in [Ort::Stadt, Ort::Heide, Ort::Land] {
        let (zeiten, wetter) = if ort == Ort::Land { (&Tageszeit::LAND[..], &Wetter::LAND[..]) } else { (&Tageszeit::ALLE[..], &Wetter::ALLE[..]) };
        for &zeit in zeiten {
            for &wetter in wetter {
                let l = licht(ort, zeit, wetter);
                let m = match &modell {
                    Some(m) => m.with(&l.luft),
                    None => render3d::AirModel::new(&l.luft),
                };
                let name = format!("{ort:?} {} {}", zeit.kurz(), wetter.kurz());
                let Ok(m) = m else {
                    c.check(false, || format!("{name}: keine Luft"));
                    continue;
                };
                let f = m.light(l.sonne);
                modell = Some(m);
                let mal = |a: [f32; 3], b: [f32; 3]| [a[0] * b[0], a[1] * b[1], a[2] * b[2]];
                let (sonne, himmel) = (mal(f.sun, l.kraft), mal(f.sky.sky, l.himmel));
                let gut = sonne.iter().chain(&himmel).all(|v| v.is_finite() && *v >= 0.0) && himmel[2] > 0.0 && f.exposure > 0.0 && (sonne[0] > if zeit == Tageszeit::Nacht { 0.03 } else { 0.5 } || l.sonne[1] < 0.0 || wetter == Wetter::Nebel);
                c.check(gut, || format!("{name}: Sonne {sonne:?}, Himmel {himmel:?}, Belichtung {}", f.exposure));
                let vorher = match (ort, zeit, wetter) {
                    (Ort::Stadt, Tageszeit::Morgen, Wetter::Klar) => ([3.3, 3.1, 2.8], [0.22, 0.27, 0.37]),
                    (Ort::Stadt, Tageszeit::Abend, Wetter::Klar) => ([3.2, 1.95, 1.0], [0.13, 0.14, 0.21]),
                    _ => continue,
                };
                let nah = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(x, y)| (x / y - 1.0).abs() < 0.12);
                c.check(nah(sonne, vorher.0) && nah(himmel, vorher.1), || format!("{name}: Sonne {sonne:?}, Himmel {himmel:?} statt {vorher:?}"));
            }
        }
    }
}

/// a game on the training area with everything that can stand there
pub fn spiel(g: &Arc<Gelaende>) -> Result<Spiel, String> {
    let orte = game2_core::orte::Orte::eingebaut()?;
    let inhalt = Arc::new(game2_core::inhalt::Inhalt::eingebaut()?);
    let mut s = Spiel::munster(&orte, inhalt, g.clone())?;
    crate::app::munster_hinstellen(&mut s, |_| true);
    Ok(s)
}

fn boden(c: &mut Ctx, g: &Gelaende, s: &Spiel) -> Result<(), String> {
    for (n, q, y) in [("das Lager", LAGER, LAGER_Y), ("der Heliport", HELI, LAGER_Y), ("das Dorf", DORF, munster::DORF_Y)] {
        let mut ab = 0.0f64;
        for i in -10..=10 {
            for k in -10..=10 {
                // (the earth over the barracks' magazine is no fault; the infantry's range lies in the camp's western end, with its banks and the slopes round it: t_schiessbahn.rs)
                let (x, z) = (q[0] + q[2] * i as f64 / 10.0, q[1] + q[3] * k as f64 / 10.0);
                if game2_core::schiessbahn::abstand(x, z) > 60.0 {
                    ab = ab.max((g.hoehe(x, z) - game2_core::kaserne::wall(x, z) - y).abs());
                }
            }
        }
        c.check(ab < 0.02, || format!("{n} ist bis {ab:.2} m uneben"));
    }
    c.check(g.beton_da(0.0, 800.0) && g.beton_da(PADS[2][0], PADS[2][1]) && !g.beton_da(HOF[0] - 8.0, 800.0), || String::from("der Beton liegt falsch"));
    // a ray down meets the surface the numbers say
    let f = Filter::mask(game2_core::welt::EBENE_WELT);
    let mut ab = 0.0f64;
    for k in 0..4000u32 {
        let (x, z) = (1200.0 * (munster::rausch(k as f64, 0.5, 1.0, 5) * 2.0 - 1.0), 1200.0 * (munster::rausch(k as f64, 9.5, 1.0, 6) * 2.0 - 1.0));
        if g.bauten.iter().any(|b| (b.ort.x - x).abs() < 26.0 && (b.ort.z - z).abs() < 26.0) || g.baeume.iter().any(|b| (b.ort.x - x).abs() < 1.0 && (b.ort.z - z).abs() < 1.0) {
            continue;
        }
        let von = Vec3::new(x, 90.0, z);
        match s.sim.world().ray_cast(von, -Vec3::Y, 200.0, &f) {
            Some((_, h)) => ab = ab.max((h.point.y - g.hoehe(x, z)).abs()),
            None => ab = 99.0,
        }
    }
    c.check(ab < 0.01, || format!("der Strahl hinab trifft {ab:.3} m neben der Fläche"));
    let tief = munster::wasserspiegel() - g.hoehe(FURT[0], FURT[1]);
    let rand = g.hoehe(FURT[0] + 1.15 * FURT[2], FURT[1]) - munster::wasserspiegel();
    c.check((tief - munster::WASSER).abs() < 0.1 && rand > 0.3, || format!("das Becken: {tief:.2} m Wasser, der Rand {rand:.2} m darüber"));
    let [gx0, gx1, gz, _, gt] = GRABEN;
    let m = 0.5 * (gx0 + gx1);
    let t = g.hoehe(m, gz - 10.0) - g.hoehe(m, gz);
    c.check((t - gt).abs() < 0.2 && g.steil(m, gz - 3.0) > 0.8, || format!("der Graben ist {t:.2} m tief"));
    let (mut falsch, mut wo) = (0, None);
    for b in &g.baeume {
        let bahn = (b.ort.x - BAHN_X).abs() < 140.0 && b.ort.z < BAHN_Z + 40.0 && b.ort.z > munster::BAHN_ENDE;
        if g.beton_da(b.ort.x, b.ort.z) || bahn || (b.ort.y - g.hoehe(b.ort.x, b.ort.z)).abs() > 0.01 {
            falsch += 1;
            wo = Some(b.ort);
        }
    }
    c.check(falsch == 0 && g.baeume.len() > 2000, || format!("{falsch} von {} Bäumen stehen falsch, zuletzt {wo:?}", g.baeume.len()));
    // (the heather is there, the sand too)
    let mut art = [0usize; 4];
    for i in -60..60 {
        for k in -60..60 {
            let b = g.boden(i as f64 * 20.0, k as f64 * 20.0);
            art[(0..4).max_by_key(|&j| b[j]).unwrap_or(0)] += 1;
        }
    }
    c.note(&format!("am Boden: Heide {:.0} %, Gras {:.0} %, Sand {:.0} %, Waldboden {:.0} %", art[0] as f64 / 144.0, art[1] as f64 / 144.0, art[2] as f64 / 144.0, art[3] as f64 / 144.0));
    c.check(art[0] > 1800 && art[2] > 300, || format!("zu wenig Heide oder Sand: {art:?}"));
    Ok(())
}

fn aufstellung(c: &mut Ctx, s: &mut Spiel) -> Result<(), String> {
    lauf(s, 90, &Eingabe::default());
    let g = s.gefecht.as_ref().ok_or("aufstellung")?;
    c.check(g.panzer.len() >= Art::ALLE.len(), || format!("es stehen {} von {} da", g.panzer.len(), Art::ALLE.len()));
    // (a bay of a ribbon bridge lies on its lorry: t_faltbruecke.rs)
    let steht = |p: &game2_core::panzer::Panzer| !p.bau.antriebslos();
    for (i, p) in g.panzer.iter().enumerate().filter(|x| steht(x.1)) {
        let l = p.lage(&s.sim);
        let n = p.bau.art.name();
        let soll = g.aufstellung[i].1 .0;
        let hof = soll.x >= HOF[0] && soll.z >= HOF[1];
        let ab = (l.pos - Vec3::new(soll.x, if hof { LAGER_Y } else { l.pos.y }, soll.z)).length();
        c.check(ab < 0.25, || format!("{n} steht {ab:.2} m neben seinem Platz"));
        for q in g.panzer[..i].iter().filter(|q| steht(q)) {
            let d = (q.lage(&s.sim).pos - l.pos).length();
            // (two cars with a joint between them stand as one)
            c.check(d > 6.0 || g.vorderer(p.nr) == q.nr, || format!("{n} und {} stehen {d:.1} m auseinander", q.bau.art.name()));
        }
    }
    c.check(s.modus == Modus::ZuFuss && (s.figur.position.y - LAGER_Y).abs() < 0.1, || format!("die Figur steht auf {:.2} m", s.figur.position.y));
    Ok(())
}

/// put back to their places, and at a fight's beginning, all stand as high as they did: nothing that belongs under a roof is on it (the user's
/// picture of 2026-12-23: pickups and vans on the barracks' shelter)
fn wieder_da(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = spiel(g)?;
    let wo = |s: &Spiel| s.gefecht.as_ref().map_or(Vec::new(), |g| g.panzer.iter().map(|p| p.lage(&s.sim).pos).collect::<Vec<_>>());
    lauf(&mut s, 30, &Eingabe::default());
    let erst = wo(&s);
    for beginn in [false, true] {
        if beginn {
            let Spiel { gefecht, sim, dinge, .. } = &mut s;
            gefecht.as_mut().ok_or("gefecht")?.beginnen(sim, dinge, false);
        } else {
            s.panzer_zuruecksetzen();
        }
        let jetzt = wo(&s);
        let g = s.gefecht.as_ref().ok_or("gefecht")?;
        let mut da = 0;
        for (i, (a, b)) in erst.iter().zip(&jetzt).enumerate() {
            let (art, steht, kaempft) = &g.aufstellung[i];
            // (another place for the fight, or the air: not the same height)
            if beginn && (steht.0 != kaempft.0 || g.panzer[i].bau.luft.is_some()) {
                continue;
            }
            da += 1;
            c.check((a.y - b.y).abs() < 0.35, || format!("{} steht nach {} {:.2} m höher als zuerst", art.name(), if beginn { "dem Beginn des Gefechts" } else { "R" }, b.y - a.y));
        }
        c.check(da > 20, || format!("nur {da} Fahrzeuge verglichen"));
    }
    Ok(())
}

/// the fight begins: who drives stands on the ground at once (they once fell from 40 m, seen from the park), a helicopter is above it
fn antreten(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = spiel(g)?;
    lauf(&mut s, 30, &Eingabe::default());
    lauf(&mut s, 1, &Eingabe { gefecht: true, ..Eingabe::default() });
    let k = s.gefecht.as_ref().ok_or("antreten")?;
    c.check(k.an, || String::from("das Gefecht beginnt nicht"));
    let mut hoch: f64 = 0.0;
    for p in k.panzer.iter().filter(|p| !p.bau.art.dienst() && !p.bau.art.wartet() && !p.bau.art.gezogen()) {
        let (l, n) = (p.lage(&s.sim).pos, p.bau.art.name());
        let ueber = l.y - g.hoehe(l.x, l.z);
        if p.flug.is_some() {
            c.check((25.0..60.0).contains(&ueber), || format!("{n} beginnt das Gefecht {ueber:.1} m über dem Boden"));
        } else {
            hoch = hoch.max(ueber.abs());
            c.check(ueber.abs() < 1.0, || format!("{n} beginnt das Gefecht {ueber:.1} m über dem Boden"));
        }
    }
    c.note(&format!("zum Gefecht stehen sie höchstens {hoch:.2} m neben der Höhe des Bodens"));
    Ok(())
}

fn wege(c: &mut Ctx, g: &Gelaende) -> Result<(), String> {
    let t0 = plat::time_us();
    let (k, n) = munster::wege(g, 40.0);
    let st = Strassen::offen((k.clone(), n.clone()));
    let t1 = plat::time_us();
    c.note(&format!("{} Stellen, {} Wege dazwischen in {:.2} s", k.len(), n.len(), (t1 - t0) as f64 / 1e6));
    for (wo, von, nach) in [("zum Dorf", [0.0, 700.0], [680.0, -560.0]), ("nach Norden", [0.0, 700.0], [-60.0, -950.0]), ("über den Platz", [430.0, 400.0], [-400.0, 300.0])] {
        let w = st.weg(von, nach, &[]);
        let d = |a: [f64; 2], b: [f64; 2]| physics::math::sqrt((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1]));
        let lang: f64 = w.windows(2).map(|w| d(w[0], w[1])).sum();
        let steil = w.iter().map(|p| g.steil(p[0], p[1])).fold(0.0, f64::max);
        c.check(lang < 1.7 * d(von, nach) + 60.0 && steil < 0.55, || format!("der Weg {wo}: {lang:.0} m statt {:.0}, bis {steil:.2} steil", d(von, nach)));
    }
    Ok(())
}

fn baum(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let orte = game2_core::orte::Orte::eingebaut()?;
    let mut s = Spiel::munster(&orte, Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), g.clone())?;
    // a pine on ground that is nearly level, some metres of run-up before it
    let ziel = g.baeume.iter().find(|b| b.art == 0 && b.ort.x.abs().max(b.ort.z.abs()) < 1000.0 && (0..12).all(|k| g.steil(b.ort.x, b.ort.z + 2.0 * k as f64) < 0.16) && !g.baeume.iter().any(|x| (x.ort.x - b.ort.x).abs() < 4.0 && x.ort.z > b.ort.z + 0.1 && x.ort.z < b.ort.z + 26.0)).ok_or("kein Baum zum Umfahren")?;
    let o = (g.ort(ziel.ort.x, ziel.ort.z + 20.0), 0.0);
    s.panzer_dazu(Art::Leopard, o, o);
    lauf(&mut s, 60, &Eingabe::default());
    s.benutzen("panzer:0");
    lauf(&mut s, 60 * 6, &Eingabe { vor: 1.0, ..Eingabe::default() });
    let l = s.panzer().map_or(Iso::IDENTITY, |p| p.lage(&s.sim));
    let k = s.karte.as_ref().ok_or("baum")?;
    c.check(!k.gefallen.is_empty() && l.pos.z < ziel.ort.z - 2.0, || format!("der Leopard kommt nicht durch den Baum: {} gefallen, {:.1} m davor", k.gefallen.len(), l.pos.z - ziel.ort.z));
    Ok(())
}

fn bahn(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let orte = game2_core::orte::Orte::eingebaut()?;
    let mut s = Spiel::munster(&orte, Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), g.clone())?;
    let o = (g.ort(BAHN_X - 100.0, BAHN_Z), 0.0);
    s.panzer_dazu(Art::Leopard, o, o);
    lauf(&mut s, 60, &Eingabe::default());
    let (i, z) = {
        let k = s.karte.as_ref().ok_or("bahn")?;
        k.scheiben.iter().enumerate().find(|(_, s)| s.art == 0 && (s.ort.x - BAHN_X + 100.0).abs() < 1.0).map(|(i, s)| (i, s.ort)).ok_or("keine Scheibe")?
    };
    let von = Vec3::new(BAHN_X - 100.0, o.0.y + 2.2, BAHN_Z - 10.0);
    let schuss = |s: &mut Spiel, ziel: Vec3| {
        let d = ziel - von;
        let t = d.length() / 1720.0;
        if let Some(g) = s.gefecht.as_mut() {
            g.mein = 0;
            g.einwurf(0, von, (d + Vec3::new(0.0, 0.5 * 9.81 * t * t, 0.0)).normalize_or_zero(), 700.0);
        }
        // (past this target, not yet at the ones behind)
        lauf(s, 19, &Eingabe::default());
    };
    schuss(&mut s, z + Vec3::new(3.2, 1.2, 0.0));
    c.check(s.karte.as_ref().is_some_and(|k| k.treffer == 0 && k.scheiben[i].steht), || String::from("ein Schuss daneben zählt"));
    schuss(&mut s, z + Vec3::new(0.4, 1.2, 0.0));
    let punkte = s.karte.as_ref().map_or((0, 0.0), |k| (k.punkte, k.weitester));
    lauf(&mut s, 30, &Eingabe::default());
    let k = s.karte.as_ref().ok_or("bahn")?;
    c.check(k.treffer >= 1 && !k.scheiben[i].steht && k.scheiben[i].klappt > 0.5, || format!("der Treffer zählt nicht: {} Treffer, steht {}, {:.2} geklappt", k.treffer, k.scheiben[i].steht, k.scheiben[i].klappt));
    c.check(punkte.0 == 4 && (punkte.1 - 420.0).abs() < 12.0, || format!("{} Punkte auf {:.0} m", punkte.0, punkte.1));
    let x0: Vec<f64> = k.scheiben.iter().filter(|s| s.fahrt.is_some()).map(|s| s.ort.x).collect();
    lauf(&mut s, 60 * 17, &Eingabe::default());
    let k = s.karte.as_ref().ok_or("bahn")?;
    c.check(k.scheiben[i].steht && k.scheiben[i].klappt < 0.05, || String::from("die Scheibe kommt nicht wieder hoch"));
    c.check(x0.len() == 2 && k.scheiben.iter().filter(|s| s.fahrt.is_some()).zip(&x0).all(|(s, x)| (s.ort.x - x).abs() > 3.0), || String::from("die Fahrscheiben stehen still"));
    Ok(())
}

fn erde(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let orte = game2_core::orte::Orte::eingebaut()?;
    let mut s = Spiel::munster(&orte, Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), g.clone())?;
    let o = g.ort(440.0, 330.0);
    let k = s.karte.as_mut().ok_or("erde")?;
    let summe = |k: &game2_core::munster::Karte| (-24..=24).flat_map(|a| (-24..=24).map(move |b| (a, b))).map(|(a, b)| { let (x, z) = (440.0 + a as f64, 330.0 + b as f64); k.hoehe(x, z) - g.hoehe(x, z) }).sum::<f64>();
    // a blade of 3.7 m half a metre deep over five metres towards the north
    for i in 0..120 {
        let z = 330.0 - i as f64 * 0.042;
        let y = k.hoehe(440.0, z) - 0.5;
        k.graben(Vec3::new(440.0, y.max(o.y - 0.7), z), [1.0, 0.0], 1.85, [0.0, -1.0], None);
    }
    let (tief, hoch) = (k.hoehe(440.0, 328.0) - g.hoehe(440.0, 328.0), k.hoehe(440.0, 322.0) - g.hoehe(440.0, 322.0));
    let rest = summe(k);
    c.check(tief < -0.2 && hoch > 0.15 && rest.abs() < 2.5, || format!("das Schild: {tief:.2} m tief, {hoch:.2} m davor aufgeschoben, {rest:.2} m³ übrig"));
    // the bucket takes earth, poured elsewhere it is all there again
    let mut voll = 0.0;
    for _ in 0..200 {
        let y = k.hoehe(470.0, 330.0) - 0.4;
        voll += k.graben(Vec3::new(470.0, y, 330.0), [1.0, 0.0], 0.6, [0.0, 1.0], Some(voll));
    }
    c.check(voll > 2.0 && voll < 2.8, || format!("der Löffel fasst {voll:.2} m³"));
    let vorher = k.hoehe(480.0, 330.0);
    k.schuetten(480.0, 330.0, voll);
    c.check(k.hoehe(480.0, 330.0) > vorher + 0.2, || String::from("der Aushub liegt nicht da"));
    // concrete is not dug
    let b = k.hoehe(0.0, 800.0);
    k.graben(Vec3::new(0.0, b - 0.5, 800.0), [1.0, 0.0], 2.0, [0.0, -1.0], None);
    c.check((k.hoehe(0.0, 800.0) - b).abs() < 1e-9, || String::from("der Beton lässt sich graben"));
    lauf(&mut s, 12, &Eingabe::default());
    let k = s.karte.as_ref().ok_or("erde")?;
    let mut ab = 0.0f64;
    for i in 0..60 {
        let z = 336.0 - 0.3 * i as f64;
        if let Some((_, h)) = s.sim.world().ray_cast(Vec3::new(440.4, 60.0, z), -Vec3::Y, 90.0, &Filter::mask(game2_core::welt::EBENE_WELT)) {
            ab = ab.max((h.point.y - k.hoehe(440.4, z)).abs());
        }
    }
    c.check(ab < 0.01, || format!("die Kollision liegt {ab:.2} m neben der neuen Fläche"));
    Ok(())
}

/// two tanks behind each other on the vehicle park
fn zwei(g: &Arc<Gelaende>, a: (f64, f64, f64), b: (f64, f64, f64)) -> Result<Spiel, String> {
    let orte = game2_core::orte::Orte::eingebaut()?;
    let mut s = Spiel::munster(&orte, Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), g.clone())?;
    for (x, z, gier) in [a, b] {
        let o = (g.ort(x, z) + Vec3::new(0.0, 0.05, 0.0), gier);
        s.panzer_dazu(Art::Leopard, o, o);
    }
    lauf(&mut s, 60, &Eingabe::default());
    Ok(s)
}

/// each bridge layer before the ditch: its bridge out and down, over it, and home again from the far side
fn bruecken(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    for art in Art::ALLE {
        if game2_core::bauart::Bauart::lesen(art)?.bruecke.is_some() {
            legt_ueber(c, g, art)?;
        }
    }
    Ok(())
}

fn legt_ueber(c: &mut Ctx, g: &Arc<Gelaende>, art: Art) -> Result<(), String> {
    use game2_core::panzer::Legen;
    let n = art.name();
    // (how far ahead of it the middle of its bridge comes to lie: that is over the ditch; the bridge's own middle, from where it is carried)
    let b = game2_core::bauart::Bauart::lesen(art)?;
    let Some((_, profil, an)) = &b.bruecke else { return Ok(()) };
    let halb = 0.5 * (profil[0][0] + profil[profil.len() - 1][0]);
    let aus: Vec<f64> = b.gelenke.iter().map(|g| if g.nutzen == game2_core::bauart::Nutzen::Legen { g.bis } else { g.ruhe }).collect();
    let weit = game2_core::panzer::gelenk_iso(&b, &Iso::IDENTITY, 0.0, 0.0, &aus, *an).pos.z + halb;
    let teile = (0..b.gelenke.len()).filter(|&k| b.teil_der_bruecke(k)).count();
    let [gx0, gx1, gz, _, _] = GRABEN;
    let x = 0.5 * (gx0 + gx1);
    let orte = game2_core::orte::Orte::eingebaut()?;
    let mut s = Spiel::munster(&orte, Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), g.clone())?;
    let o = (g.ort(x, gz + weit) + Vec3::new(0.0, 0.05, 0.0), 0.0);
    s.panzer_dazu(art, o, o);
    lauf(&mut s, 60, &Eingabe::default());
    s.benutzen("panzer:0");
    lauf(&mut s, 20, &Eingabe::default());
    let legt = |s: &Spiel| s.gefecht.as_ref().map_or(Legen::Nichts, |g| g.panzer[0].legen);
    let text = |s: &Spiel| s.meldung.as_ref().map(|m| m.text.clone()).unwrap_or_default();
    let taste = |s: &mut Spiel| {
        s.tick(&Eingabe { kuppeln: true, ..Eingabe::default() });
        let mut t = 0;
        while legt(s) != Legen::Nichts && t < 60 * 90 {
            s.tick(&Eingabe::default());
            t += 1;
        }
        t as f64 * DT
    };
    let t = taste(&mut s);
    let lage = s.gefecht.as_ref().and_then(|g| g.bruecken.first()).map(|b| (b.lage, b.teile.len()));
    c.check(lage.is_some_and(|l| l.1 >= 2 && l.1 <= teile) && t > 10.0, || format!("{n}: nach {t:.0} s: {}", text(&s)));
    let Some((lage, _)) = lage else { return Ok(()) };
    let eben = lage.rot.rotate(Vec3::new(0.0, 0.0, 1.0)).y;
    // (what carried it goes home, one joint after the other: never two of the chain at once; then it drives over)
    let traeger: Vec<usize> = b.legen_reihe().into_iter().filter(|&k| !b.teil_der_bruecke(k) && b.gelenke.iter().any(|g| g.an == game2_core::bauart::An::Gelenk(k) || b.gelenke[k].an != game2_core::bauart::An::Wanne)).collect();
    let stand = |s: &Spiel| s.gefecht.as_ref().map(|g| g.panzer[0].gelenke.clone()).unwrap_or_default();
    let (mut heim, mut zugleich) = (0, 0);
    while (0..b.gelenke.len()).any(|k| b.gelenke[k].nutzen == game2_core::bauart::Nutzen::Legen && !b.teil_der_bruecke(k) && stand(&s)[k] != b.gelenke[k].ruhe) && heim < 60 * 40 {
        let vorher = stand(&s);
        s.tick(&Eingabe::default());
        let jetzt = stand(&s);
        zugleich = zugleich.max(traeger.iter().filter(|&&k| vorher[k] != jetzt[k]).count());
        heim += 1;
    }
    let heim = heim as f64 * DT;
    c.check(heim < 30.0 && zugleich == 1, || format!("{n}: der leere Träger ist nach {heim:.0} s daheim, {zugleich} Gelenke zugleich"));
    let mut tief = 0.0f64;
    let hoehe = game2_core::munster::Gelaende::hoehe(g, x, gz + weit);
    for _ in 0..60 * 30 {
        let v = s.sim.velocity(s.gefecht.as_ref().ok_or("gefecht")?.panzer[0].koerper).map_or(0.0, |v| v.0.length());
        s.tick(&Eingabe { vor: if v < 3.0 { 0.6 } else { 0.1 }, ..Eingabe::default() });
        tief = tief.min(ort(&s, 0).y - hoehe);
        if ort(&s, 0).z < gz - 30.0 {
            break;
        }
    }
    let z = ort(&s, 0).z;
    c.check(z < gz - 29.0 && tief > -0.9, || format!("{n}: über seine Brücke {:.1} m hinter den Graben, {tief:.1} m tief", gz - z));
    // ---- turned round on the far side, straight before the end
    let mitte = lage.transform_point(Vec3::new(0.0, 0.0, halb));
    let o = mitte + lage.rot.rotate(Vec3::new(0.0, 0.0, weit));
    let (koerper, m) = s.gefecht.as_ref().map(|g| (g.panzer[0].koerper, g.panzer[0].bau.mitte)).ok_or("gefecht")?;
    let rot = Quat::from_axis_angle(Vec3::Y, 2.0 * core::f64::consts::PI);
    s.sim.set_iso(koerper, Iso::new(Vec3::new(o.x, game2_core::munster::Gelaende::hoehe(g, o.x, o.z) + 0.05, o.z) + rot.rotate(m), rot));
    s.sim.set_velocity(koerper, Vec3::ZERO, Vec3::ZERO);
    lauf(&mut s, 60, &Eingabe { bremse: true, ..Eingabe::default() });
    let t2 = taste(&mut s);
    c.check(s.gefecht.as_ref().is_some_and(|g| g.bruecken.is_empty() && !g.panzer[0].bruecke_weg) && t2 > 10.0, || format!("{n}: aufnehmen nach {t2:.0} s: {}", text(&s)));
    c.note(&format!("{n}: die Brücke liegt nach {t:.0} s, {:.1} Grad geneigt, der Träger in {heim:.0} s daheim, aufgenommen in {t2:.0} s", physics::math::atan2(eben, 1.0) / GRAD));
    Ok(())
}

/// beside a lorry the ammunition comes back, beside a recovery vehicle what is broken; from afar nothing
fn versorgen(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let orte = game2_core::orte::Orte::eingebaut()?;
    for (helfer, weit) in Art::ALLE.into_iter().filter(|a| a.bringt_munition() || a.repariert()).flat_map(|a| [(a, 4.5), (a, 40.0)]) {
        let mut s = Spiel::munster(&orte, Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), g.clone())?;
        for (art, x) in [(Art::Leopard, 0.0), (helfer, weit)] {
            let o = (g.ort(20.0 + x, 770.0) + Vec3::new(0.0, 0.05, 0.0), 0.0);
            s.panzer_dazu(art, o, o);
            // (all that stands on the park is on one side, whoever built it)
            if let Some(g) = s.gefecht.as_mut() {
                g.partei(0);
            }
        }
        lauf(&mut s, 60, &Eingabe::default());
        if let Some(p) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(0)) {
            (p.waffen[0].vorrat, p.schaden.struktur, p.schaden.kette[0]) = (3, 0.5, 2.0);
            p.schaden.teile.fill(0.4);
        }
        // (before a fight the racks are full for everybody who climbs in: as in one)
        if let Some(g) = s.gefecht.as_mut() {
            g.an = true;
        }
        s.benutzen("panzer:0");
        lauf(&mut s, 60 * 40, &Eingabe::default());
        let p = s.gefecht.as_ref().and_then(|g| g.panzer.first()).ok_or("gefecht")?;
        let voll = p.waffen[0].alle() == p.bau.w.waffen[0].vorrat;
        let heil = p.schaden.struktur == 1.0 && p.schaden.kette[0] == 0.0 && p.schaden.teile.iter().all(|t| *t == 1.0);
        let nah = weit < 10.0;
        c.check(voll == (nah && helfer.bringt_munition()) && (heil || !(nah && helfer.repariert())), || format!("neben {} ({weit} m): {:?}, {:.0} %, Kette {:.0}, {:.1} m", helfer.name(), p.waffen, 100.0 * p.schaden.struktur, p.schaden.kette[0], (ort(&s, 0) - ort(&s, 1)).length()));
    }
    Ok(())
}

/// from vehicle to vehicle with one key: all of them, round; in a fight only one's own; not out of the air
fn wechseln(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = spiel(g)?;
    lauf(&mut s, 60, &Eingabe::default());
    // (nobody sits in a bay of a ribbon bridge; a rear car has no seat of its own: its front one stands for both)
    let n = s.gefecht.as_ref().map_or(0, |g| g.panzer.iter().filter(|p| !p.bau.antriebslos() && !p.bau.nachlaeufer()).count());
    let mein = |s: &Spiel| s.gefecht.as_ref().map_or(0, |g| g.mein);
    let mut da = Vec::new();
    for _ in 0..n {
        s.tick(&Eingabe { wechsel: 1, ..Eingabe::default() });
        da.push(mein(&s));
        s.tick(&Eingabe::default());
    }
    let mut alle = da.clone();
    alle.sort_unstable();
    alle.dedup();
    c.check(s.modus == Modus::ImPanzer && alle.len() == n, || format!("Wechseln: {} von {n} Fahrzeugen in einer Runde: {da:?}", alle.len()));
    s.tick(&Eingabe { wechsel: -1, ..Eingabe::default() });
    c.check(da.len() > 1 && mein(&s) == da[da.len() - 2], || String::from("Wechseln: nicht zurück in das vorige"));
    s.tick(&Eingabe { gefecht: true, ..Eingabe::default() });
    let seite = |s: &Spiel| s.gefecht.as_ref().map_or(9, |g| g.panzer[g.mein].seite);
    let (meine, mut fremd) = (seite(&s), 0);
    for _ in 0..n {
        s.tick(&Eingabe { wechsel: 1, ..Eingabe::default() });
        fremd += u32::from(seite(&s) != meine);
    }
    c.check(fremd == 0, || format!("Wechseln im Gefecht: {fremd}-mal auf der anderen Seite"));
    Ok(())
}

/// (2026-12-18) the user: "with the vehicles one still gets stuck on these ways and on some slopes".  Every vehicle on the ground drives along the
/// sandy ways, the driver steering towards a point 14 m ahead on it; held up means: under 2 m in 4 s at full throttle
fn fahrt(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    use physics::math::{atan2, sqrt};
    let abstand = |a: [f64; 2], b: [f64; 2]| sqrt((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1]));
    let orte = game2_core::orte::Orte::eingebaut()?;
    let inhalt = Arc::new(game2_core::inhalt::Inhalt::eingebaut()?);
    let nur = crate::arg("--fahrt");
    // (`--platt N`: with the first N tyres flat)
    let platt = crate::arg("--platt").and_then(|n| n.parse::<u32>().ok()).map_or(0, |n| ((1u32 << n.min(15)) - 1) as u16);
    // the ways, and two lines across the open land from the yard to the south and to the east
    let mut strecken: Vec<(String, Vec<[f64; 2]>)> = g.sand.iter().enumerate().map(|(i, w)| (format!("Sandweg {i}"), w.clone())).collect();
    strecken.extend(g.beton.iter().enumerate().map(|(i, w)| (format!("Betonstraße {i}"), w.clone())));
    let quer = |a: [f64; 2], b: [f64; 2]| (0..=60).map(|k| [a[0] + (b[0] - a[0]) * k as f64 / 60.0, a[1] + (b[1] - a[1]) * k as f64 / 60.0]).collect::<Vec<_>>();
    strecken.push((String::from("quer nach Süden"), quer([150.0, 560.0], [260.0, -700.0])));
    strecken.push((String::from("quer nach Osten"), quer([-300.0, 120.0], [820.0, -60.0])));
    // (the slopes: the steepest places of the open land a vehicle may take (wege: under 0.42), up them from 25 m below)
    if crate::arg("--haenge").is_some() {
        strecken.clear();
        let mut k = 0u32;
        let mut z = -1300.0;
        while z < 900.0 {
            let mut x = -1300.0;
            while x < 1300.0 {
                let st = g.steil(x, z);
                let frei = g.baeume.iter().all(|b| (b.ort.x - x).abs() > 30.0 || (b.ort.z - z).abs() > 30.0);
                if (0.28..0.42).contains(&st) && frei && !g.beton_da(x, z) && k < 24 {
                    let (gx, gz) = ((g.hoehe(x + 2.0, z) - g.hoehe(x - 2.0, z)) / st, (g.hoehe(x, z + 2.0) - g.hoehe(x, z - 2.0)) / st);
                    let l = sqrt(gx * gx + gz * gz).max(1e-6);
                    let (gx, gz) = (gx / l, gz / l);
                    strecken.push((format!("Hang {st:.2} bei ({x:.0}, {z:.0})"), quer([x - 25.0 * gx, z - 25.0 * gz], [x + 30.0 * gx, z + 30.0 * gz])));
                    k += 1;
                }
                x += 37.0;
            }
            z += 41.0;
        }
        out(&format!("  fahrt: {} Hänge\n", strecken.len()));
    }
    let arten: Vec<Art> = Art::ALLE.into_iter().filter(|a| !a.fliegt() && a.jet().is_none() && !a.gezogen() && !a.boot()).filter(|a| nur.as_deref().is_none_or(|n| n.split(',').any(|n| n == a.datei()))).collect();
    // (in the suite every vehicle on a sandy way and across the land, and the Boxer with its four front tyres flat, its hull low,
    // on every way: there it stopped before the internal edges went (physics' manifold.rs); `--fahrt NAME,..` drives those on all)
    let mut laeufe: Vec<(Art, usize, u16)> = Vec::new();
    for (i, art) in arten.iter().enumerate() {
        if nur.is_some() || crate::arg("--haenge").is_some() {
            laeufe.extend((0..strecken.len()).map(|k| (*art, k, platt)));
        } else {
            laeufe.push((*art, i % g.sand.len(), 0));
            laeufe.push((*art, strecken.len() - 1 - i % 2, 0));
        }
    }
    if nur.is_none() && crate::arg("--haenge").is_none() {
        laeufe.extend((0..g.sand.len()).map(|k| (Art::Boxer, k, 0b1111)));
    }
    let mut fest = 0;
    for (art, k, reifen) in laeufe {
        let (name, weg) = (&strecken[k].0, &strecken[k].1);
        let mut s = Spiel::munster(&orte, inhalt.clone(), g.clone())?;
        let (a, b) = (weg[0], weg[1]);
        let gier = atan2(b[0] - a[0], b[1] - a[1]);
        let o = (g.ort(a[0], a[1]) + Vec3::new(0.0, 0.3, 0.0), gier);
        s.panzer_dazu(art, o, o);
        if let Some(g) = s.gefecht.as_mut() {
            g.panzer[0].schaden.reifen = reifen;
        }
        lauf(&mut s, 60, &Eingabe::default());
        s.benutzen("panzer:0");
        let (mut i, mut uhr, mut stand, mut gefahren, mut haengt) = (0usize, 0u32, a, 0.0, None);
        while i + 1 < weg.len() && uhr < 60 * 150 {
            let l = s.panzer().map_or(Iso::IDENTITY, |p| p.lage(&s.sim));
            let p = [l.pos.x, l.pos.z];
            // (the nearest point ahead on the way, then the first one 14 m beyond it)
            let mut nah = i;
            for k in i..weg.len().min(i + 40) {
                if abstand(weg[k], p) < abstand(weg[nah], p) {
                    nah = k;
                }
            }
            i = nah;
            while i + 1 < weg.len() && abstand(weg[i], p) < 14.0 {
                i += 1;
            }
            let (f, links) = (l.rot.rotate(Vec3::Z), l.rot.rotate(Vec3::X));
            let d = Vec3::new(weg[i][0] - p[0], 0.0, weg[i][1] - p[1]);
            let w = atan2(d.dot(links), d.dot(f));
            // (as a driver would: slower into a bend, not above 50 km/h)
            let v = s.panzer().map_or(0.0, |p| p.fahrt.abs());
            let vor = if v > 14.0 || (w.abs() > 0.6 && v > 6.0) { 0.0 } else { 1.0 };
            lauf(&mut s, 1, &Eingabe { vor, seite: (-2.5 * w).clamp(-1.0, 1.0), ..Eingabe::default() });
            uhr += 1;
            if uhr % 240 == 0 {
                let weit = abstand(p, stand);
                gefahren += weit;
                if weit < 2.0 {
                    haengt = Some((p, g.steil(p[0], p[1]), g.boden(p[0], p[1]), l.pos.y - g.hoehe(p[0], p[1]), crate::t_panzer::neigung(&l)));
                    break;
                }
                stand = p;
            }
        }
        let n = if reifen != 0 { format!("{} mit {} platten Reifen", art.datei(), reifen.count_ones()) } else { String::from(art.datei()) };
        if let Some((p, steil, boden, ueber, neigt)) = haengt {
            fest += 1;
            out(&format!("  fahrt: {n} hängt auf {name} bei ({:.0}, {:.0}) nach {gefahren:.0} m: {steil:.2} steil, Boden {boden:?}, {ueber:.2} m über dem Grund, {neigt:.0}° geneigt\n", p[0], p[1]));
        } else if nur.is_some() || crate::arg("--haenge").is_some() {
            out(&format!("  fahrt: {n}, {name}: {gefahren:.0} m in {:.0} s\n", uhr as f64 / 60.0));
        }
    }
    c.check(fest == 0, || format!("{fest}-mal hängt ein Fahrzeug fest"));
    Ok(())
}

fn umbauen(s: &mut Spiel, i: usize, f: impl Fn(&mut game2_core::bauart::Bauart)) {
    if let Some(p) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(i)) {
        let mut b = (*p.bau).clone();
        f(&mut b);
        p.gelenke = b.gelenke.iter().map(|g| g.ruhe).collect();
        p.bau = Arc::new(b);
    }
}

fn ort(s: &Spiel, i: usize) -> Vec3 {
    s.gefecht.as_ref().map_or(Vec3::ZERO, |g| g.panzer[i].lage(&s.sim).pos)
}

fn seil(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = zwei(g, (0.0, 790.0, 0.0), (0.0, 804.0, 0.0))?;
    umbauen(&mut s, 0, |b| b.seil = Some(Vec3::new(0.0, 1.0, -4.0)));
    s.benutzen("panzer:0");
    lauf(&mut s, 20, &Eingabe::default());
    s.tick(&Eingabe { kuppeln: true, ..Eingabe::default() });
    c.check(s.gefecht.as_ref().is_some_and(|g| g.seil == Some((0, 1))), || String::from("der zweite hängt nicht am Seil"));
    let o = ort(&s, 1);
    lauf(&mut s, 60 * 9, &Eingabe { vor: 0.35, ..Eingabe::default() });
    let weit = (ort(&s, 1) - o).length();
    let ab = (ort(&s, 1) - ort(&s, 0)).length();
    c.check(weit > 12.0 && ab < 22.0, || format!("geschleppt: {weit:.1} m weit, {ab:.1} m hinter ihm"));
    s.tick(&Eingabe { kuppeln: true, ..Eingabe::default() });
    let o = ort(&s, 1);
    lauf(&mut s, 60 * 4, &Eingabe { vor: 0.5, ..Eingabe::default() });
    c.check(s.gefecht.as_ref().is_some_and(|g| g.seil.is_none()) && (ort(&s, 1) - o).length() < 4.0, || format!("abgehängt rollt er noch {:.1} m mit", (ort(&s, 1) - o).length()));
    c.note(&format!("geschleppt: {weit:.1} m in 9 s, {ab:.1} m auseinander"));
    Ok(())
}

fn bruecke(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    use game2_core::bauart::{An, Bewegung, Gelenk, Nutzen};
    let [gx0, gx1, gz, _, _] = GRABEN;
    let x = 0.5 * (gx0 + gx1);
    // without a bridge: in the ditch
    let mut s = zwei(g, (x, gz + 22.0, 0.0), (x + 40.0, gz + 22.0, 0.0))?;
    s.benutzen("panzer:0");
    lauf(&mut s, 60 * 14, &Eingabe { vor: 0.4, ..Eingabe::default() });
    c.check(ort(&s, 0).z > gz - 6.0, || format!("der Panzer kommt ohne Brücke über den Graben: {:.1}", ort(&s, 0).z - gz));
    // with one of 14 m in front of it
    let mut s = zwei(g, (x, gz + 13.0, 0.0), (x + 40.0, gz + 22.0, 0.0))?;
    umbauen(&mut s, 0, |b| {
        b.gelenke.push(Gelenk { name: String::from("bruecke"), an: An::Wanne, ort: Vec3::new(0.0, 0.0, 12.6), achse: Vec3::X, art: Bewegung::Dreh, von: 0.0, bis: 0.0, ruhe: 0.0, tempo: 0.1, nutzen: Nutzen::Arm, lot: false, hubseil: Vec::new(), folgt: false, wie: None });
        b.bruecke = Some((2.0, alloc::vec![[7.0, 0.05], [5.0, 0.55], [-5.0, 0.55], [-7.0, 0.05]], b.gelenke.len() - 1));
    });
    s.benutzen("panzer:0");
    lauf(&mut s, 20, &Eingabe::default());
    s.tick(&Eingabe { kuppeln: true, ..Eingabe::default() });
    c.check(s.gefecht.as_ref().is_some_and(|g| g.bruecken.len() == 1 && g.panzer[0].bruecke_weg), || format!("die Brücke liegt nicht: {:?}", s.meldung.as_ref().map(|m| m.text.clone())));
    let mut tief = 0.0f64;
    for _ in 0..60 * 12 {
        s.tick(&Eingabe { vor: 0.3, ..Eingabe::default() });
        tief = tief.min(ort(&s, 0).y - game2_core::munster::Gelaende::hoehe(g, x, gz + 13.0));
    }
    c.check(ort(&s, 0).z < gz - 9.0 && tief > -0.6, || format!("über die Brücke: {:.1} m hinter dem Graben, {tief:.1} m tief", gz - ort(&s, 0).z));
    Ok(())
}

/// the real digger with the player's keys: the arm ahead over the lowered blade, down into the earth, up, aside, out
fn dachs(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let Some(art) = Art::ALLE.into_iter().find(|a| a.datei() == "pionierpanzer_dachs") else { return Ok(()) };
    let orte = game2_core::orte::Orte::eingebaut()?;
    let mut s = Spiel::munster(&orte, Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), g.clone())?;
    let (x, z) = (430.0, 180.0);
    let o = (g.ort(x, z) + Vec3::new(0.0, 0.05, 0.0), 0.0);
    s.panzer_dazu(art, o, o);
    lauf(&mut s, 60, &Eingabe::default());
    s.benutzen("panzer:0");
    lauf(&mut s, 20, &Eingabe::default());
    s.tick(&Eingabe { arbeit: true, ..Eingabe::default() });
    let wert = |s: &Spiel, n: &str| s.gefecht.as_ref().and_then(|g| g.panzer[0].bau.gelenke.iter().position(|x| x.name == n).map(|k| g.panzer[0].gelenke[k])).unwrap_or(f64::NAN);
    // (a joint with its number and W or S until it stands there: degrees, or metres)
    let mut hin = |s: &mut Spiel, nr: u8, n: &str, soll: f64| {
        s.tick(&Eingabe { waffe: Some(nr), ..Eingabe::default() });
        let soll = if n == "teleskop" { soll } else { soll * GRAD };
        for _ in 0..60 * 20 {
            let d = soll - wert(s, n);
            if d.abs() < 0.012 {
                return;
            }
            s.tick(&Eingabe { vor: d.signum(), ..Eingabe::default() });
        }
        c.check(false, || format!("Dachs: {n} kommt nicht nach {soll:.2}: {:.2}", wert(s, n)));
    };
    // out of its rest over the right side to the front
    hin(&mut s, 2, "ausleger", 30.0);
    hin(&mut s, 1, "drehkranz", 0.0);
    hin(&mut s, 3, "teleskop", 1.8);
    hin(&mut s, 4, "loeffel", -30.0);
    hin(&mut s, 2, "ausleger", -24.0);
    hin(&mut s, 4, "loeffel", 0.0);
    lauf(&mut s, 40, &Eingabe::default());
    let erde = |s: &Spiel| s.gefecht.as_ref().map_or(0.0, |g| g.panzer[0].erde);
    let tief = |s: &Spiel| s.karte.as_ref().map_or(0.0, |k| (0..24).flat_map(|i| (0..24).map(move |j| (i, j))).map(|(i, j)| (x - 12.0 + i as f64, z - 24.0 + j as f64)).map(|(x, z)| k.hoehe(x, z) - g.hoehe(x, z)).fold(0.0, f64::min));
    let (voll, loch) = (erde(&s), tief(&s));
    hin(&mut s, 4, "loeffel", -90.0);
    hin(&mut s, 2, "ausleger", 20.0);
    hin(&mut s, 1, "drehkranz", -85.0);
    hin(&mut s, 4, "loeffel", 40.0);
    lauf(&mut s, 120, &Eingabe::default());
    let hoch = s.karte.as_ref().map_or(0.0, |k| (0..24).flat_map(|i| (0..24).map(move |j| (i, j))).map(|(i, j)| (x - 12.0 + i as f64, z - 12.0 + j as f64)).map(|(x, z)| k.hoehe(x, z) - g.hoehe(x, z)).fold(0.0, f64::max));
    c.check(voll > 0.4 && loch < -0.05 && erde(&s) < 0.05 && hoch > 0.05, || format!("Dachs: {voll:.2} m³ im Löffel, das Loch {loch:.2} m tief, danach {:.2} m³, der Haufen {hoch:.2} m hoch", erde(&s)));
    c.note(&format!("Dachs: {voll:.2} m³ im Löffel, das Loch {loch:.2} m tief, der Haufen {hoch:.2} m hoch"));
    Ok(())
}

fn krater(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let orte = game2_core::orte::Orte::eingebaut()?;
    let neu = || -> Result<Spiel, String> { Spiel::munster(&orte, Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), g.clone()) };
    let (r, t) = munster::krater_mass(9.0);
    let [x, z] = crate::t_krater::heide_platz(g, 150.0, -350.0, 7.0 * r)?;
    // the same blast in two games: the same ground after it, to the last place
    let mut zwei = Vec::new();
    for _ in 0..2 {
        let mut s = neu()?;
        let k = s.karte.as_mut().ok_or("krater")?;
        let y = k.hoehe(x, z);
        k.einschlag(&mut s.sim, Vec3::new(x, y + 0.15, z), 9.0, 7, true);
        let flog = k.brocken.len();
        lauf(&mut s, 60 * 5, &Eingabe::default());
        zwei.push((s, flog));
    }
    let (s, flog) = zwei.remove(0);
    let k = s.karte.as_ref().ok_or("krater")?;
    let k2 = zwei[0].0.karte.as_ref().ok_or("krater")?;
    let gleich = k.erde.stand == k2.erde.stand && k.erde.alle().iter().all(|&(i, j)| k.erde.an(i as usize, j as usize).to_bits() == k2.erde.an(i as usize, j as usize).to_bits());
    c.check(gleich, || format!("zweimal derselbe Einschlag gibt anderen Boden: Stand {} und {}", k.erde.stand, k2.erde.stand));
    // the bowl, its rim, heaps farther out
    let d = |a: f64, b: f64| k.hoehe(a, b) - g.hoehe(a, b);
    let (mut rand, mut haufen, mut weg, mut dazu) = (0.0f64, 0, 0.0, 0.0);
    for a in -40..=40 {
        for b in -40..=40 {
            let (px, pz) = (x + a as f64, z + b as f64);
            let (q, h) = (physics::math::sqrt((a * a + b * b) as f64) / r, d(px, pz));
            if q > 0.9 && q < 1.6 {
                rand = rand.max(h);
            }
            haufen += usize::from(q > 2.6 && h > 0.03);
            if h < 0.0 { weg -= h } else { dazu += h }
        }
    }
    let tief = d(x, z);
    c.check((tief + t).abs() < 0.05 && rand > 0.12 && haufen >= 4, || format!("der Krater: {:.2} m tief statt {t:.2}, der Rand {rand:.2} m hoch, {haufen} Stellen mit Haufen weiter draußen", -tief));
    let soll = core::f64::consts::PI * r * r * t * (0.5 + munster::stufe(1.4, 5.0, r) / 6.0);
    let rest = k.erde.menge() + k.verloren;
    c.check(weg > 0.7 * soll && weg < 1.3 * soll && rest.abs() < 0.01 && k.verloren < 0.02 * weg, || format!("{weg:.2} m³ aus dem Krater (rund {soll:.2}), {dazu:.2} m³ liegen um ihn, {:.3} m³ verloren, {rest:.4} m³ fehlen", k.verloren));
    c.check(flog >= 8 && k.brocken.is_empty() && k.braende.last().is_some_and(|b| b.liegt && !b.beton), || format!("{flog} Brocken flogen, {} sind noch in der Luft", k.brocken.len()));
    c.note(&format!("Krater von 155 mm: {:.2} m tief, {:.1} m breit, der Rand {rand:.2} m hoch, {flog} Brocken, {weg:.6} m³ ausgehoben, {:.3} m³ verloren", -tief, 2.0 * r, k.verloren));
    // the collision is the new ground
    let mut ab = 0.0f64;
    for i in 0..60 {
        let q = x - 2.0 * r + 4.0 * r * i as f64 / 59.0 + 0.37;
        if let Some((_, h)) = s.sim.world().ray_cast(Vec3::new(q, 60.0, z + 0.21), -Vec3::Y, 90.0, &Filter::mask(game2_core::welt::EBENE_WELT)) {
            ab = ab.max((h.point.y - k.hoehe(q, z + 0.21)).abs());
        }
    }
    c.check(ab < 0.01, || format!("die Kollision liegt {ab:.3} m neben dem Krater"));
    // a tank drives through it, one track through its middle, and feels it
    let mut s = s;
    let o = (Vec3::new(x + 1.6, s.karte.as_ref().map_or(0.0, |k| k.hoehe(x + 1.6, z + 16.0)) + 0.05, z + 16.0), 0.0);
    s.panzer_dazu(Art::Leopard, o, o);
    lauf(&mut s, 60, &Eingabe::default());
    s.benutzen("panzer:0");
    // (how far it rolls to the side while it is over the crater, and elsewhere)
    let (mut kipp, mut davor) = (0.0f64, 0.0f64);
    for _ in 0..60 * 9 {
        s.tick(&Eingabe { vor: 1.0, ..Eingabe::default() });
        let l = s.panzer().map_or(Iso::IDENTITY, |p| p.lage(&s.sim));
        let w = if (l.pos.z - z).abs() < r + 3.0 { &mut kipp } else { &mut davor };
        *w = w.max(physics::math::atan2(l.rot.rotate(Vec3::X).y.abs(), 1.0) / GRAD);
    }
    let l = s.panzer().map_or(Iso::IDENTITY, |p| p.lage(&s.sim));
    c.check(l.pos.z < z - 8.0 && kipp > 4.0 && kipp > 2.0 * davor && neigung(&l) < 20.0, || format!("der Leopard durch den Krater: {:.1} m dahinter, bis {kipp:.1} Grad zur Seite geneigt, sonst {davor:.1}", z - l.pos.z));
    c.note(&format!("der Leopard durch den Krater: bis {kipp:.1} Grad zur Seite geneigt, sonst bis {davor:.1}"));
    // a light car does not get out of a bomb's crater
    let (rb, tb) = munster::krater_mass(100.0);
    let [x, z] = crate::t_krater::heide_platz(g, -300.0, -200.0, 3.0 * rb)?;
    let mut s = neu()?;
    let k = s.karte.as_mut().ok_or("krater")?;
    let y = k.hoehe(x, z);
    k.einschlag(&mut s.sim, Vec3::new(x, y + 0.2, z), 100.0, 9, true);
    lauf(&mut s, 60 * 5, &Eingabe::default());
    let tief = s.karte.as_ref().map_or(0.0, |k| k.hoehe(x, z) - g.hoehe(x, z));
    let o = (Vec3::new(x, s.karte.as_ref().map_or(0.0, |k| k.hoehe(x, z)) + 0.05, z), 0.0);
    s.panzer_dazu(Art::Jeep, o, o);
    lauf(&mut s, 60, &Eingabe::default());
    s.benutzen("panzer:0");
    lauf(&mut s, 60 * 12, &Eingabe { vor: 1.0, ..Eingabe::default() });
    let l = s.panzer().map_or(Iso::IDENTITY, |p| p.lage(&s.sim));
    let weit = physics::math::sqrt((l.pos.x - x) * (l.pos.x - x) + (l.pos.z - z) * (l.pos.z - z));
    c.check((tief + tb).abs() < 0.1 && weit < rb, || format!("der Wolf im Bombenkrater ({tief:.2} m tief, {:.1} m breit): nach 12 s {weit:.1} m von der Mitte", 2.0 * rb));
    // on concrete: no hole, a black place
    let k = s.karte.as_mut().ok_or("krater")?;
    let vorher: Vec<f64> = (-6..=6).flat_map(|a| (-6..=6).map(move |b| (a, b))).map(|(a, b)| k.hoehe(a as f64, 800.0 + b as f64)).collect();
    k.einschlag(&mut s.sim, Vec3::new(0.0, k.hoehe(0.0, 800.0) + 0.15, 800.0), 9.0, 11, true);
    lauf(&mut s, 60 * 3, &Eingabe::default());
    let k = s.karte.as_ref().ok_or("krater")?;
    let nachher: Vec<f64> = (-6..=6).flat_map(|a| (-6..=6).map(move |b| (a, b))).map(|(a, b)| k.hoehe(a as f64, 800.0 + b as f64)).collect();
    c.check(vorher == nachher && k.braende.last().is_some_and(|b| b.nr == 11 && b.beton && b.liegt), || String::from("der Beton hat ein Loch oder keinen schwarzen Fleck"));
    // beyond the map's edge: nothing
    let k = s.karte.as_mut().ok_or("krater")?;
    let x = munster::HALB + 40.0;
    k.einschlag(&mut s.sim, Vec3::new(x, munster::hoehe_fern(x, 0.0) + 0.1, 0.0), 9.0, 12, true);
    c.check(k.braende.last().is_some_and(|b| b.nr == 11) && k.brocken.is_empty(), || String::from("ein Krater jenseits des Rands"));
    Ok(())
}

fn abschuss(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    // pines that stand alone on level heath, nothing in the way from the south
    let einzeln: Vec<usize> = g.baeume.iter().enumerate().filter(|(_, b)| {
        b.art == 0 && b.ort.x.abs().max(b.ort.z.abs()) < 1000.0 && (0..10).all(|k| g.steil(b.ort.x, b.ort.z + 8.0 * k as f64) < 0.15)
            && !g.baeume.iter().any(|x| x.ort != b.ort && (x.ort.x - b.ort.x).abs() < 14.0 && (x.ort.z - b.ort.z).abs() < 90.0)
            && !g.bauten.iter().any(|x| (x.ort.x - b.ort.x).abs() < 40.0 && (x.ort.z - b.ort.z).abs() < 100.0)
    }).map(|(i, _)| i).take(2).collect();
    let [a, b] = einzeln[..] else { return Err(format!("{} einzelne Kiefern statt zwei", einzeln.len())) };
    let orte = game2_core::orte::Orte::eingebaut()?;
    let mut s = Spiel::munster(&orte, Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), g.clone())?;
    let hinter = |i: usize| { let o = g.baeume[i].ort; (g.ort(o.x, o.z + 70.0), 0.0) };
    s.panzer_dazu(Art::Leopard, hinter(a), hinter(a));
    s.panzer_dazu(Art::Puma, hinter(b), hinter(b));
    lauf(&mut s, 30, &Eingabe::default());
    // (from 60 m, 2.2 m over the ground, at the trunk 1.6 m up, or so far beside it)
    let schuss = |s: &mut Spiel, wer: usize, baum: usize, seit: f64| {
        let o = g.baeume[baum].ort;
        let von = g.ort(o.x, o.z + 60.0) + Vec3::new(0.0, 2.2, 0.0);
        let d = o + Vec3::new(seit, 1.6, 0.0) - von;
        let v0 = s.gefecht.as_ref().map_or(1.0, |q| q.panzer[wer].bau.w.waffen[0].v0);
        let t = d.length() / v0;
        if let Some(q) = s.gefecht.as_mut() {
            q.einwurf(wer, von, (d + Vec3::new(0.0, 0.5 * 9.81 * t * t, 0.0)).normalize_or_zero(), 700.0);
        }
        lauf(s, 20, &Eingabe::default());
    };
    let liegt = |s: &Spiel, i: usize| s.karte.as_ref().and_then(|k| k.gefallen.iter().find(|f| f.baum == i).copied());
    schuss(&mut s, 0, a, 1.3);
    c.check(liegt(&s, a).is_none(), || String::from("ein Schuss neben den Stamm fällt den Baum"));
    schuss(&mut s, 1, b, 0.0);
    c.check(liegt(&s, b).is_none(), || String::from("die Maschinenkanone fällt einen Baum"));
    schuss(&mut s, 0, a, 0.0);
    let f = liegt(&s, a);
    c.check(f.is_some_and(|f| f.hin[1] < -0.95), || format!("der Schuss durch den Stamm: {f:?}"));
    // a blast in the wood: what stands within its reach falls away from it, what stands beyond stays
    let mut s = Spiel::munster(&orte, Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), g.clone())?;
    let w = g.baeume.iter().find(|b| b.art == 0 && munster::wald(b.ort.x, b.ort.z) > 0.9 && b.ort.x.abs().max(b.ort.z.abs()) < 900.0).ok_or("kein Wald")?.ort;
    let o = Vec3::new(w.x + 1.5, g.hoehe(w.x + 1.5, w.z) + 0.2, w.z);
    let weit = munster::faellweite(9.0);
    let k = s.karte.as_mut().ok_or("abschuss")?;
    let n = k.einschlag(&mut s.sim, o, 9.0, 3, true);
    let um: Vec<usize> = g.baeume.iter().enumerate().filter(|(_, b)| { let (dx, dz) = (b.ort.x - o.x, b.ort.z - o.z); dx * dx + dz * dz < weit * weit }).map(|(i, _)| i).collect();
    let weg = k.gefallen.iter().all(|f| { let b = g.baeume[f.baum].ort; let l = physics::math::sqrt((b.x - o.x) * (b.x - o.x) + (b.z - o.z) * (b.z - o.z)).max(1e-6); (f.hin[0] * (b.x - o.x) + f.hin[1] * (b.z - o.z)) / l > 0.99 });
    c.check(n as usize == um.len() && n > 0 && weg, || format!("die Sprengung im Wald: {n} gefallen, {} standen näher als {weit:.1} m", um.len()));
    Ok(())
}

/// the same in two halves: the front one slides ahead, the back one drops into line, both go out and down; over it and up again from there
fn bruecke_zwei(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    use game2_core::bauart::{An, Bewegung, Gelenk, Nutzen};
    use game2_core::panzer::Legen;
    let [gx0, gx1, gz, _, _] = GRABEN;
    let x = 0.5 * (gx0 + gx1);
    let mut s = zwei(g, (x, gz + 13.0, 0.0), (x + 40.0, gz + 22.0, 0.0))?;
    umbauen(&mut s, 0, |b| {
        let mut dazu = |name: &str, an: An, ort: [f64; 3], achse: Vec3, bis: f64, tempo: f64| {
            b.gelenke.push(Gelenk { name: String::from(name), an, ort: Vec3::new(ort[0], ort[1], ort[2]), achse, art: Bewegung::Schub, von: 0.0, bis, ruhe: 0.0, tempo, nutzen: Nutzen::Legen, lot: false, hubseil: Vec::new(), folgt: false, wie: None });
            b.gelenke.len() - 1
        };
        let z = Vec3::new(0.0, 0.0, 1.0);
        let schlitten = dazu("schlitten", An::Wanne, [0.0, 2.2, 0.0], z, 9.0, 1.5);
        let senken = dazu("senken", An::Gelenk(schlitten), [0.0; 3], -Vec3::Y, 2.8, 0.6);
        dazu("haelfte vorn", An::Gelenk(senken), [0.0; 3], z, 7.0, 2.5);
        dazu("haelfte hinten", An::Gelenk(senken), [0.0, 0.6, 0.0], -Vec3::Y, 0.6, 0.6);
        b.bruecke = Some((2.0, alloc::vec![[10.5, 0.05], [8.5, 0.55], [-1.5, 0.55], [-3.5, 0.05]], senken));
    });
    s.benutzen("panzer:0");
    lauf(&mut s, 20, &Eingabe::default());
    let legt = |s: &Spiel| s.gefecht.as_ref().map_or(Legen::Nichts, |g| g.panzer[0].legen);
    let liegt = |s: &Spiel| s.gefecht.as_ref().map_or(0, |g| g.bruecken.len());
    s.tick(&Eingabe { kuppeln: true, ..Eingabe::default() });
    let mut t = 0;
    while legt(&s) != Legen::Nichts && t < 60 * 40 {
        // (it does not drive meanwhile)
        s.tick(&Eingabe { vor: 1.0, ..Eingabe::default() });
        t += 1;
    }
    let teile = s.gefecht.as_ref().and_then(|g| g.bruecken.first()).map_or(0, |b| b.teile.len());
    c.check(liegt(&s) == 1 && teile == 2 && t > 60 * 6, || format!("zwei Hälften: {} Brücken, {teile} Teile nach {:.1} s: {:?}", liegt(&s), t as f64 * DT, s.meldung.as_ref().map(|m| m.text.clone())));
    let mut tief = 0.0f64;
    for _ in 0..60 * 14 {
        s.tick(&Eingabe { vor: 0.3, ..Eingabe::default() });
        tief = tief.min(ort(&s, 0).y - game2_core::munster::Gelaende::hoehe(g, x, gz + 13.0));
    }
    c.check(ort(&s, 0).z < gz - 9.0 && tief > -0.9, || format!("über die zwei Hälften: {:.1} m hinter dem Graben, {tief:.1} m tief", gz - ort(&s, 0).z));
    // ---- too far away from it nothing is taken up; from its place (turned round: from the other end) it comes home
    s.tick(&Eingabe { kuppeln: true, ..Eingabe::default() });
    c.check(legt(&s) == Legen::Nichts && liegt(&s) == 1, || String::from("die Brücke kommt von selbst"));
    let lage = s.gefecht.as_ref().and_then(|g| g.bruecken.first()).map(|b| b.lage).ok_or("keine Brücke")?;
    // (when all is out the bridge's middle lies 12.5 m ahead of the hull's, and 3.5 m from its frame)
    let o = lage.transform_point(Vec3::new(0.0, 0.0, 3.5 + 12.5));
    let ort_da = Vec3::new(o.x, game2_core::munster::Gelaende::hoehe(g, o.x, o.z) + 0.02, o.z);
    let koerper = s.gefecht.as_ref().map(|g| (g.panzer[0].koerper, g.panzer[0].bau.mitte)).ok_or("gefecht")?;
    let rot = Quat::from_axis_angle(Vec3::Y, core::f64::consts::PI).mul(lage.rot);
    s.sim.set_iso(koerper.0, Iso::new(ort_da + rot.rotate(koerper.1), rot));
    s.sim.set_velocity(koerper.0, Vec3::ZERO, Vec3::ZERO);
    lauf(&mut s, 60, &Eingabe { bremse: true, ..Eingabe::default() });
    s.tick(&Eingabe { kuppeln: true, ..Eingabe::default() });
    let mut t = 0;
    while legt(&s) != Legen::Nichts && t < 60 * 60 {
        s.tick(&Eingabe::default());
        t += 1;
    }
    let heim = s.gefecht.as_ref().is_some_and(|g| !g.panzer[0].bruecke_weg && g.panzer[0].gelenke.iter().zip(&g.panzer[0].bau.gelenke).all(|(w, g)| *w == g.ruhe));
    c.check(liegt(&s) == 0 && heim && t > 60 * 6, || format!("aufnehmen vom anderen Ende: {} liegen, {:.1} s: {:?}", liegt(&s), t as f64 * DT, s.meldung.as_ref().map(|m| m.text.clone())));
    Ok(())
}

// ---- the pictures

pub fn bilder(dir: &str) -> i32 {
    // (the jet's are in their own file)
    crate::t_mast_bilder::bilder(dir).or_else(|| crate::t_schiessbahn_bilder::bilder(dir)).or_else(|| crate::t_drohnen_bilder::bilder(dir)).or_else(|| crate::t_pegasus_bilder::bilder(dir)).or_else(|| crate::t_awacs_bilder::bilder(dir)).or_else(|| crate::t_abwurf_bilder::bilder(dir)).or_else(|| crate::t_raeumen_bilder::bilder(dir)).or_else(|| crate::t_schwimmen_bilder::bilder(dir)).or_else(|| crate::t_schwimmbruecke_bilder::bilder(dir)).or_else(|| crate::t_faltbruecke_bilder::bilder(dir)).or_else(|| crate::t_fluss_bilder::bilder(dir)).or_else(|| crate::t_jet_bilder::bilder(dir)).or_else(|| crate::t_muster_bilder::bilder(dir)).or_else(|| crate::t_ecken_bilder::bilder(dir)).unwrap_or_else(|| uebrige(dir))
}

pub fn uebrige(dir: &str) -> i32 {
    match lauf_bilder(dir.trim_end_matches(['/', '\\'])) {
        Ok(n) => i32::from(n > 0),
        Err(e) => {
            out(&format!("game2 --munster-bilder: {e}\n"));
            1
        }
    }
}

fn lauf_bilder(dir: &str) -> Result<u32, String> {
    use crate::bilder::{ansicht, aufloesung, speichern, Studio};
    use crate::szene::{Tageszeit, Wetter};
    let (w, h) = aufloesung();
    let t0 = plat::time_us();
    let mut st = Studio::munster(w, h)?;
    out(&format!("  bereit nach {:.1} s\n", (plat::time_us() - t0) as f64 / 1e6));
    let nur: Option<Vec<String>> = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect());
    let will = |n: &str| nur.as_ref().is_none_or(|l| l.iter().any(|x| n.starts_with(x.as_str())));
    let m = crate::arg("--zeit").and_then(|s| Tageszeit::aus(&s)).unwrap_or(Tageszeit::Morgen);
    st.sz.bild.wetter = crate::arg("--wetter").and_then(|s| Wetter::aus(&s)).unwrap_or(Wetter::Klar);
    let (mut fehler, mut sitze) = (0, 0);
    lauf(&mut st.s, 60, &Eingabe::default());
    let g = st.s.karte.as_ref().map(|k| k.gelaende.clone()).ok_or("kein Gelände")?;
    let mut foto = |st: &mut Studio, name: &str, auge: Vec3, ziel: Vec3, fov: f64| -> Result<(), String> {
        if !will(name) {
            return Ok(());
        }
        st.bild(m);
        let alt = st.sz.bild.fov;
        st.sz.bild.im_panzer = false;
        st.sz.bild.ansicht = ansicht(auge, ziel);
        st.sz.bild.fov = fov * GRAD;
        let img = st.bild_lesen(14)?;
        fehler += u32::from(!speichern(dir, name, &img, w, h));
        st.sz.bild.fov = alt;
        Ok(())
    };
    // (only when asked for: the crews in their uniforms)
    if nur.as_ref().is_some_and(|l| l.iter().any(|x| x.starts_with("besatzung"))) {
        sitze += crate::t_soldat_bilder::besatzungen(&mut st, dir, w, h, &will, m)?;
    }
    // (only when asked for: nine weapons, some eighty pictures; before the helicopters: there the player sits in one)
    if nur.as_ref().is_some_and(|l| l.iter().any(|x| x.starts_with("soldat"))) {
        sitze += crate::t_soldat_bilder::bilder(&mut st, dir, w, h, &|n| nur.as_ref().is_some_and(|l| l.iter().any(|x| x.starts_with(n) || n.starts_with(x.as_str()))), m)?;
    }
    // where the purple is thickest
    let mut herz = (0u32, [0.0, 0.0]);
    for i in -30..30 {
        for k in -30..30 {
            let (x, z) = (i as f64 * 20.0, -330.0 + k as f64 * 20.0);
            let mut n = 0;
            for a in -2..=2 {
                for b in -2..=2 {
                    n += g.boden(x + 12.0 * a as f64, z + 12.0 * b as f64)[0] as u32;
                }
            }
            if n > herz.0 && munster::wald(x, z) < 0.1 {
                herz = (n, [x, z]);
            }
        }
    }
    let [hx, hz] = herz.1;
    let auf = |x: f64, z: f64, h: f64| g.ort(x, z) + Vec3::new(0.0, h, 0.0);
    foto(&mut st, "01_heide", auf(hx, hz + 26.0, 1.7), auf(hx + 8.0, hz - 30.0, 0.8), 55.0)?;
    foto(&mut st, "02_heide_weit", auf(hx - 40.0, hz + 90.0, 14.0), auf(hx + 60.0, hz - 120.0, 0.0), 55.0)?;
    foto(&mut st, "03_hof", auf(-30.0, 700.0, 9.0), auf(30.0, 850.0, 0.0), 60.0)?;
    foto(&mut st, "04_hof_unten", auf(-60.0, 735.0, 1.7), auf(40.0, 800.0, 1.5), 60.0)?;
    foto(&mut st, "05_heliport", auf(430.0, 690.0, 9.0), auf(560.0, 800.0, 0.0), 60.0)?;
    foto(&mut st, "06_bahn", auf(BAHN_X, BAHN_Z + 50.0, 5.0), auf(BAHN_X, BAHN_Z - 600.0, 2.0), 50.0)?;
    foto(&mut st, "07_bahn_fern", auf(BAHN_X, BAHN_Z - 8.0, 2.4), auf(BAHN_X - 20.0, BAHN_Z - 480.0, 1.5), 9.0)?;
    foto(&mut st, "08_uebung", auf(430.0, 330.0, 26.0), auf(500.0, 60.0, 0.0), 60.0)?;
    foto(&mut st, "09_furt", auf(390.0, 85.0, 5.0), auf(325.0, 38.0, 0.0), 55.0)?;
    foto(&mut st, "10_graben", auf(600.0, 92.0, 4.0), auf(640.0, 55.0, -2.0), 55.0)?;
    foto(&mut st, "11_dorf", auf(600.0, -520.0, 8.0), auf(720.0, -605.0, 2.0), 60.0)?;
    foto(&mut st, "12_wald", auf(-330.0, 620.0, 1.8), auf(-400.0, 560.0, 2.5), 60.0)?;
    foto(&mut st, "13_luftbild", Vec3::new(-300.0, 330.0, 1180.0), Vec3::new(80.0, 0.0, 100.0), 60.0)?;
    foto(&mut st, "14_luft_nord", Vec3::new(150.0, 160.0, -60.0), Vec3::new(-150.0, 10.0, -560.0), 60.0)?;
    // ---- what grows there from close by (t_pflanzen_bilder.rs)
    if will("pflanze") || nur.as_ref().is_some_and(|l| l.iter().any(|x| x.starts_with("pflanze"))) {
        for (n, auge, ziel, fov) in crate::t_pflanzen_bilder::orte(&g) {
            foto(&mut st, &n, auge, ziel, fov)?;
        }
    }
    // ---- (engine wave 1) the sky: towards the sun and away from it, from the heath and from a helicopter's height
    {
        let s = crate::szene::licht(crate::szene::Ort::Heide, m, st.sz.bild.wetter).sonne;
        let l = physics::math::sqrt(s[0] * s[0] + s[2] * s[2]);
        let hin = Vec3::new(s[0] / l, 0.0, s[2] / l);
        let quer = Vec3::new(-hin.z, 0.0, hin.x);
        for (n, h, z, zu) in [("luft_sonne", 1.7, 12.0, hin), ("luft_gegen", 1.7, 9.0, -hin), ("luft_quer", 1.7, 9.0, quer), ("luft_heli", 190.0, -6.0, hin), ("luft_heli_quer", 190.0, -9.0, quer)] {
            let o = auf(hx - 30.0, hz + 60.0, h);
            foto(&mut st, n, o, o + zu * 50.0 + Vec3::new(0.0, z, 0.0), 60.0)?;
        }
    }
    // ---- the helicopters close by, somebody in the first one, its rotor running
    let pads: Vec<(Vec3, &'static str, usize)> = st.s.gefecht.as_ref().map_or(Vec::new(), |g| g.panzer.iter().filter(|p| p.flug.is_some()).map(|p| (p.lage(&st.s.sim).pos, p.bau.art.datei(), p.nr)).collect());
    for (k, (o, n, nr)) in pads.into_iter().enumerate() {
        if k == 0 {
            st.s.benutzen(&format!("panzer:{nr}"));
            lauf(&mut st.s, 60 * 8, &Eingabe::default());
        }
        foto(&mut st, &format!("heli_{n}"), o + Vec3::new(7.5, 2.4, -10.5), o + Vec3::new(0.0, 2.1, -1.0), 48.0)?;
        foto(&mut st, &format!("heli_{n}_kanzel"), o + Vec3::new(3.4, 3.0, -5.6), o + Vec3::new(0.0, 2.2, -2.4), 44.0)?;
    }
    // ---- what drives: from outside, then the game's own view from each of its seats
    let wagen: Vec<(Iso, &'static str, usize, f64)> = st.s.gefecht.as_ref().map_or(Vec::new(), |g| g.panzer.iter().map(|p| (p.lage(&st.s.sim), p.bau.art.datei(), p.nr, p.bau.halb.z)).collect());
    for (l, n, nr, lang) in wagen {
        let name = format!("fahr_{n}");
        if !will(&name) {
            continue;
        }
        let gross = lang > 10.0;
        let d = if gross { 2.3 * lang } else { 1.15 * lang + 2.2 };
        let a = |x: f64, y: f64, z: f64| l.transform_point(Vec3::new(x, y, z));
        let ziel = a(0.0, if gross { 5.2 } else { 1.1 }, 0.0);
        foto(&mut st, &name, a(-0.95 * d, if gross { 12.0 } else { 2.3 }, 1.45 * d), ziel, 48.0)?;
        foto(&mut st, &format!("{name}_heck"), a(1.1 * d, if gross { 8.0 } else { 2.9 }, -1.35 * d), ziel, 48.0)?;
        if n == "c160" {
            // (the apron from above: the jet and both transports side by side)
            foto(&mut st, &format!("{name}_vorfeld"), a(-26.0, 30.0, 74.0), a(-8.0, 2.0, 0.0), 68.0)?;
        }
        st.s.benutzen(&format!("panzer:{nr}"));
        lauf(&mut st.s, 60, &Eingabe::default());
        if matches!(n, "a400m" | "c160" | "c_130j" | "an_26" | "il_76md") {
            st.s.tick(&Eingabe { auf: true, ..Eingabe::default() });
            lauf(&mut st.s, 360, &Eingabe::default());
            // (the smaller one from nearer)
            let [rampe, blick, innen] = match n {
                "a400m" => [[3.2, 3.1, -21.2], [0.0, 3.0, -9.0], [0.5, 2.8, -9.1]],
                "il_76md" => [[3.6, 3.2, -24.5], [0.0, 3.6, -11.0], [0.5, 3.6, -9.6]],
                "an_26" => [[2.6, 1.9, -15.4], [0.0, 2.1, -6.0], [0.3, 2.6, -5.7]],
                _ => [[2.9, 2.6, -17.4], [0.0, 2.4, -7.0], [0.4, 2.4, -7.2]],
            };
            foto(&mut st, &format!("{name}_rampe"), a(rampe[0], rampe[1], rampe[2]), a(blick[0], blick[1], blick[2]), 44.0)?;
            foto(&mut st, &format!("{name}_laderaum"), a(innen[0], innen[1], innen[2]), a(0.0, match n { "a400m" => 3.2, "il_76md" => 3.5, _ => 2.6 }, 3.3), 68.0)?;
        }
        for platz in 0..3 {
            st.s.tick(&Eingabe { platz: Some(platz), ..Eingabe::default() });
            lauf(&mut st.s, 40, &Eingabe::default());
            st.bild(m);
            st.bild(m);
            let img = st.bild_lesen(14)?;
            sitze += u32::from(!speichern(dir, &format!("{name}_platz{}", platz + 1), &img, w, h));
        }
        st.s.tick(&Eingabe { benutzen: true, ..Eingabe::default() });
        lauf(&mut st.s, 60, &Eingabe::default());
    }
    // ---- the armoury's shelter: from the yard, along the table, the wall
    if will("ausgabe") {
        let l = game2_core::waffenausgabe::lage(&g);
        let a = |x: f64, y: f64, z: f64| l.transform_point(Vec3::new(x, y, z));
        for (k, von, nach, fov) in [("", [6.5, 2.0, 9.5], [0.5, 1.2, 0.0], 58.0), ("_tisch", [-3.6, 1.75, 3.1], [-1.2, 0.9, 0.6], 60.0), ("_tisch2", [3.4, 1.75, 3.1], [1.6, 0.9, 0.6], 60.0), ("_wand", [-1.0, 1.7, 0.2], [-1.0, 1.55, -2.6], 78.0), ("_granaten", [-4.0, 1.75, -0.9], [-4.0, 0.95, -2.0], 66.0), ("_geschosse", [0.6, 1.8, -0.5], [0.8, 0.95, -2.0], 70.0), ("_geraet", [3.4, 1.75, -0.8], [3.5, 0.95, -2.0], 62.0), ("_pioniere", [4.7, 1.75, -0.8], [4.9, 0.95, -2.0], 62.0), ("_bomben", [9.9, 2.6, 6.2], [9.9, 0.3, 0.0], 62.0), ("_trage", [7.2, 1.9, 3.9], [6.6, 0.2, 0.3], 56.0)] {
            foto(&mut st, &format!("ausgabe{k}"), a(von[0], von[1], von[2]), a(nach[0], nach[1], nach[2]), fov)?;
        }
        let o = g.ort(game2_core::waffenausgabe::KAMMER[0], game2_core::waffenausgabe::KAMMER[1]);
        for (k, von, nach, fov) in [("", [6.5, 2.0, 9.5], [0.5, 1.2, 0.0], 58.0), ("_vorn", [-3.6, 1.75, 3.1], [-1.2, 0.9, 0.6], 60.0), ("_vorn2", [3.4, 1.75, 3.1], [1.6, 0.9, 0.6], 60.0), ("_hinten", [0.0, 1.8, 0.4], [0.0, 0.9, -2.0], 75.0)] {
            foto(&mut st, &format!("kammer{k}"), o + Vec3::new(von[0], von[1], von[2]), o + Vec3::new(nach[0], nach[1], nach[2]), fov)?;
        }
    }
    // ---- the drones on their stands at the apron's edge, each and the row
    if will("drohne") {
        for b in g.bauten.iter().filter(|b| b.art.starts_with("drohne")) {
            foto(&mut st, b.art, b.ort + Vec3::new(-3.4, 1.7, 3.6), b.ort + Vec3::new(0.0, 0.6, 0.0), 44.0)?;
        }
        if let Some(b) = g.bauten.iter().find(|b| b.art == "drohne") {
            foto(&mut st, "drohnen_reihe", b.ort + Vec3::new(-11.0, 3.2, -24.0), b.ort + Vec3::new(0.0, 0.3, -6.0), 50.0)?;
        }
    }
    // ---- the F-35B in the air on its fan, its doors open, its nozzle down
    if will("schweben") {
        let i = st.s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art == Art::F35B));
        if let Some(i) = i {
            st.s.benutzen(&format!("panzer:{i}"));
            lauf(&mut st.s, 60 * 6, &Eingabe::default());
            st.s.tick(&Eingabe { kuppeln: true, ..Eingabe::default() });
            lauf(&mut st.s, 60 * 6, &Eingabe::default());
            lauf(&mut st.s, 60 * 5, &Eingabe { bremse: true, ..Eingabe::default() });
            lauf(&mut st.s, 60 * 2, &Eingabe::default());
            let l = st.s.gefecht.as_ref().map(|g| g.panzer[i].lage(&st.s.sim)).ok_or("gefecht")?;
            let a = |x: f64, y: f64, z: f64| l.transform_point(Vec3::new(x, y, z));
            for (k, von, nach, fov) in [("seite", [17.0, 3.0, 1.0], [0.0, 1.8, 0.0], 50.0), ("heck", [7.0, 0.6, -12.0], [0.0, 1.8, -2.0], 48.0), ("vorn", [-8.0, 5.5, 13.0], [0.0, 1.8, 0.5], 48.0)] {
                foto(&mut st, &format!("schweben_{k}"), a(von[0], von[1], von[2]), a(nach[0], nach[1], nach[2]), fov)?;
            }
            st.bild(m);
            st.bild(m);
            let img = st.bild_lesen(14)?;
            sitze += u32::from(!speichern(dir, "schweben_spieler", &img, w, h));
            // (down again, out)
            lauf(&mut st.s, 60 * 12, &Eingabe { sinken: true, ..Eingabe::default() });
            st.s.tick(&Eingabe { benutzen: true, ..Eingabe::default() });
            lauf(&mut st.s, 60, &Eingabe::default());
        }
    }
    // ---- (--nur wrack_NAME) a transport plane where it stands: broken, then burnt out, its tail torn off
    for art in Art::ALLE.into_iter().filter(|a| a.laderaum().is_some()) {
        let name = format!("wrack_{}", art.datei());
        if !nur.as_ref().is_some_and(|l| l.iter().any(|x| name.starts_with(x.as_str()))) {
            continue;
        }
        let Some((i, l, lang)) = st.s.gefecht.as_ref().and_then(|g| g.panzer.iter().find(|p| p.bau.art == art).map(|p| (p.nr, p.lage(&st.s.sim), p.bau.halb.z))) else { continue };
        let a = |x: f64, y: f64, z: f64| l.transform_point(Vec3::new(x, y, z));
        for (k, ende, takte) in [(1, game2_core::panzer::Ende::Beschaedigt, 240), (2, game2_core::panzer::Ende::Ausgebrannt, 60 * 45)] {
            if let Some(g) = st.s.gefecht.as_mut() {
                g.panzer[i].schaden.ende = None;
                g.beenden(&mut st.s.sim, i, ende, k == 2);
            }
            lauf(&mut st.s, takte, &Eingabe::default());
            foto(&mut st, &format!("{name}_{k}"), a(-1.5 * lang, 9.0, 1.7 * lang), a(0.0, 2.2, -2.0), 52.0)?;
            foto(&mut st, &format!("{name}_{k}_heck"), a(1.2 * lang, 5.0, -1.9 * lang), a(0.0, 2.0, -4.0), 52.0)?;
            foto(&mut st, &format!("{name}_{k}_nah"), a(-7.5, 1.7, 0.75 * lang), a(-0.5, 1.8, 2.0), 60.0)?;
        }
    }
    // ---- the engineers' vehicles with their arms out (the values of the joints in their order, degrees and metres)
    for (n, x, d, werte) in [("pionierpanzer_dachs", 430.0, 1.0, &[31.0, 0.0, -24.0, 1.8, 0.0][..]), ("bergepanzer_bueffel", 470.0, 1.6, &[0.0, 20.0, 42.0, 2.6, 3.2])] {
        let name = format!("arbeit_{n}");
        if !will(&name) {
            continue;
        }
        let Some(i) = st.s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art.datei() == n)) else { continue };
        let o = Iso::new(g.ort(x, 180.0) + Vec3::new(0.0, 0.05, 0.0), Quat::IDENTITY);
        let (koerper, mitte) = st.s.gefecht.as_ref().map(|g| (g.panzer[i].koerper, g.panzer[i].bau.mitte)).ok_or("gefecht")?;
        st.s.sim.set_iso(koerper, Iso::new(o.transform_point(mitte), o.rot));
        lauf(&mut st.s, 60, &Eingabe::default());
        if let Some(p) = st.s.gefecht.as_mut().map(|g| &mut g.panzer[i]) {
            for (k, w) in p.arme().into_iter().zip(werte) {
                p.gelenke[k] = if p.bau.gelenke[k].art == game2_core::bauart::Bewegung::Schub { *w } else { w * GRAD };
            }
        }
        lauf(&mut st.s, 90, &Eingabe::default());
        let a = |x: f64, y: f64, z: f64| o.transform_point(Vec3::new(x, y, z));
        foto(&mut st, &name, a(-9.5 * d, 3.4, 13.5 * d), a(0.0, 1.6 * d * d, 3.5), 50.0)?;
        foto(&mut st, &format!("{name}_seite"), a(12.5 * d, 3.0, 5.0), a(0.0, 1.8 * d * d, 3.0), 50.0)?;
    }
    if will("anhaenger") {
        crate::t_anhaenger::bilder(&mut st, &mut foto)?;
    }
    if will("ladung") {
        crate::t_ladung::bilder(&mut st, &mut foto)?;
    }
    if will("versorgung") {
        crate::t_versorgung::bilder(&mut st, &mut foto)?;
    }
    // (--nur kran, or one of its pictures)
    if nur.as_ref().is_some_and(|l| l.iter().any(|x| x.starts_with("kran"))) {
        sitze += crate::t_kran::bilder(&mut st, &mut foto, dir, (w, h), m, &will)?;
    }
    // (--nur sani, lkw_sani or lkw_zwei, or one of their pictures)
    if nur.as_ref().is_some_and(|l| l.iter().any(|x| ["sani", "lkw_sani", "lkw_zwei"].iter().any(|n| x.starts_with(n)))) {
        sitze += crate::t_sanitaet_bilder::bilder(&mut st, &mut foto, dir, (w, h), m, &will)?;
    }
    // (--nur slt, or one of its pictures: a game of its own, last of what stands about here)
    if nur.as_ref().is_some_and(|l| l.iter().any(|x| x.starts_with("slt"))) {
        sitze += crate::t_tieflader_bilder::bilder(&mut st, &mut foto, dir, (w, h), m, &will)?;
    }
    // (--nur container, or one of its pictures: a game of its own is not needed, but it moves what stands on the containers' yard)
    if nur.as_ref().is_some_and(|l| l.iter().any(|x| x.starts_with("container"))) {
        crate::t_containerplatz::bilder(&mut st, &mut foto, &will)?;
    }
    // (--nur bison, or one of its pictures: a game of its own too)
    if nur.as_ref().is_some_and(|l| l.iter().any(|x| x.starts_with("bison"))) {
        sitze += crate::t_abschleppen_bilder::bilder(&mut st, &mut foto, dir, (w, h), m, &will)?;
    }
    // (--nur kaserne, or one of its pictures)
    if nur.as_ref().is_none_or(|l| l.iter().any(|x| x.starts_with("kaserne") || "kaserne".starts_with(x.as_str()))) {
        crate::t_kaserne::bilder(&mut st, &mut foto)?;
    }
    // (--nur krater, or one of its pictures)
    if nur.as_ref().is_none_or(|l| l.iter().any(|x| x.starts_with("krater") || "krater".starts_with(x.as_str()))) {
        crate::t_krater::bilder(&mut st, &mut foto, &will, m)?;
    }
    foto(&mut st, "15_strasse", auf(-150.0, 540.0, 2.4), auf(-330.0, 460.0, 0.5), 55.0)?;
    // ---- the heather in the wind: calm, a fresh wind, and as one walks through it (each picture after half a second of the game, a frame a tick)
    for (n, wind, schritt) in [("16_wind_still", 0.0f32, 0.0), ("16_wind", 6.0, 0.0), ("16_wind_gehend", 6.0, 1.4)] {
        if !will(n) {
            continue;
        }
        let vorher = st.sz.scene_mut().map_or([0.0; 2], |s| s.wind());
        if let Some(s) = st.sz.scene_mut() {
            s.set_wind([0.9 * wind, 0.45 * wind]);
        }
        let (mut img, mut davor) = (None, None);
        for k in 0..32 {
            st.s.tick(&Eingabe::default());
            st.bild(m);
            let weg = Vec3::new(0.2, 0.0, -1.0) * (schritt * DT * k as f64);
            st.sz.bild.im_panzer = false;
            st.sz.bild.ansicht = ansicht(auf(hx, hz + 20.0, 1.7) + weg, auf(hx + 4.0, hz, 0.4) + weg);
            davor = img.take().or(davor);
            img = st.off.frame(&st.dev, &mut st.sz, k >= 30).map_err(|e| format!("{e}"))?;
        }
        if let Some(s) = st.sz.scene_mut() {
            s.set_wind(vorher);
        }
        if let (Some(a), Some(b)) = (&davor, &img) {
            // (the pixels that differ from the frame before: by more than 4, by more than 16)
            let z = |g: u8| a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(a, b)| (0..3).any(|k| a[k].abs_diff(b[k]) > g)).count() as f64 * 400.0 / b.len() as f64;
            out(&format!("  {n}: {:.2} % der Pixel ändern sich um mehr als 4 Stufen, {:.2} % um mehr als 16\n", z(4), z(16)));
        }
        sitze += u32::from(!img.is_some_and(|i| speichern(dir, n, &i, w, h)));
    }
    // ---- what a tank leaves behind it in the heather
    if will("17_spuren") {
        if let Some(koerper) = st.s.gefecht.as_ref().and_then(|g| g.panzer.iter().find(|p| p.bau.art.datei() == "leopard").map(|p| p.koerper)) {
            let alt = st.s.sim.iso(koerper);
            for k in 0..40 {
                let o = auf(hx - 14.0 + 0.5 * k as f64, hz + 12.0 - 0.8 * k as f64, 1.0);
                if let Some(a) = alt {
                    st.s.sim.set_iso(koerper, Iso::new(o, Quat::from_axis_angle(Vec3::Y, -0.559).mul(a.rot)));
                }
                st.bild(m);
                st.off.frame(&st.dev, &mut st.sz, false).map_err(|e| format!("{e}"))?;
            }
            foto(&mut st, "17_spuren", auf(hx - 16.0, hz + 19.0, 4.2), auf(hx - 2.0, hz - 6.0, 0.0), 55.0)?;
            if let Some(a) = alt {
                st.s.sim.set_iso(koerper, a);
            }
        }
    }
    // ---- a bridge over the ditch, stage by stage
    if will("bruecke") {
        if let Some((nr, koerper, mitte)) = st.s.gefecht.as_ref().and_then(|g| g.panzer.iter().find(|p| p.bau.bruecke.is_some()).map(|p| (p.nr, p.koerper, p.bau.mitte))) {
            let [gx0, gx1, gz, _, _] = GRABEN;
            let o = Iso::new(g.ort(0.5 * (gx0 + gx1), gz + 17.3) + Vec3::new(0.0, 0.05, 0.0), Quat::from_axis_angle(Vec3::Y, core::f64::consts::PI));
            st.s.sim.set_iso(koerper, Iso::new(o.transform_point(mitte), o.rot));
            st.s.benutzen(&format!("panzer:{nr}"));
            lauf(&mut st.s, 60, &Eingabe::default());
            st.s.tick(&Eingabe { kuppeln: true, ..Eingabe::default() });
            for k in 0..6 {
                foto(&mut st, &format!("bruecke_{k}"), o.transform_point(Vec3::new(-23.0, 7.5, 2.0)), o.transform_point(Vec3::new(0.0, 1.2, 11.0)), 62.0)?;
                lauf(&mut st.s, 60 * 4, &Eingabe::default());
            }
        }
    }
    // ---- in the middle of a fight: over the shoulder of one who has somebody before him, beside a helicopter
    if will("schlacht") {
        st.s.tick(&Eingabe { gefecht: true, ..Eingabe::default() });
        for k in 0..6 {
            lauf(&mut st.s, if k == 0 { 60 * 72 } else { 60 * 14 }, &Eingabe::default());
            let Some(q) = st.s.gefecht.as_ref() else { break };
            let da: Vec<(Iso, u8, bool, Vec3)> = q.panzer.iter().filter(|p| !p.zerstoert()).map(|p| (p.lage(&st.s.sim), p.seite, p.flug.is_some(), p.bau.halb)).collect();
            let mut best: Option<(f64, usize, usize)> = None;
            for (i, a) in da.iter().enumerate().filter(|(_, a)| !a.2 && a.1 == (k % 2) as u8) {
                for (j, b) in da.iter().enumerate().filter(|(_, b)| !b.2 && b.1 != a.1) {
                    let d = (a.0.pos - b.0.pos).length();
                    if d > 40.0 && best.is_none_or(|x| d < x.0) {
                        best = Some((d, i, j));
                    }
                }
            }
            if let Some((_, i, j)) = best {
                let (o, z) = (da[i].0.pos, da[j].0.pos);
                let hin = (z - o).normalize_or_zero();
                let quer = Vec3::new(hin.z, 0.0, -hin.x);
                foto(&mut st, &format!("schlacht_{k}"), o - hin * (9.0 + da[i].3.z) + quer * 4.5 + Vec3::new(0.0, 4.6, 0.0), o + hin * 30.0 + Vec3::new(0.0, 1.4, 0.0), 52.0)?;
            }
            if let Some(h) = da.iter().find(|a| a.2 && k > 1) {
                let o = h.0.pos;
                foto(&mut st, &format!("schlacht_luft_{k}"), o + h.0.rot.rotate(Vec3::new(9.0, 3.0, -15.0)), o + h.0.rot.rotate(Vec3::new(0.0, 0.0, 8.0)), 55.0)?;
            }
        }
    }
    // ---- (engine performance research L1) what a frame spends, pass by pass (im_bild.rs): standing places, then a fight with its smoke
    if will("zeichnen") {
        let orte: [(&str, Vec3, Vec3); 9] = [
            ("Heide am Boden", auf(hx, hz + 26.0, 1.7), auf(hx + 8.0, hz - 30.0, 0.8)),
            ("Heide weit", auf(hx - 40.0, hz + 90.0, 14.0), auf(hx + 60.0, hz - 120.0, 0.0)),
            ("Hof", auf(-30.0, 700.0, 9.0), auf(30.0, 850.0, 0.0)),
            ("Hof unten", auf(-60.0, 735.0, 1.7), auf(40.0, 800.0, 1.5)),
            ("Kaserne, vom Tor nach Osten", auf(-206.0, 904.0, 1.7), auf(-100.0, 905.0, 2.5)),
            ("Kaserne, in der Werkstatt", auf(26.5, 916.5, 1.7), auf(2.0, 934.0, 2.2)),
            ("aus der Luft", Vec3::new(150.0, 160.0, -60.0), Vec3::new(-150.0, 10.0, -560.0)),
            ("Schießbahn", auf(-316.0, 742.5, 1.7), auf(-316.0, 845.0, 1.0)),
            ("Kaserne, vor den drei Kränen", auf(-6.0, 938.0, 1.7), auf(-3.0, 958.0, 2.4)),
        ];
        // ((L1 prototype) --bench-kaskaden-wechsel A,B,C,D: the cascades' rhythm against every frame, by turns, walking 1.5 m/s through each place)
        if let Some(t) = crate::arg("--bench-kaskaden-wechsel").map(|_| crate::szene::kaskaden_takt_aus("--bench-kaskaden-wechsel")) {
            for (n, a, z) in orte.iter().copied() {
                crate::im_bild::wechsel(&mut st, n, t, 600, &mut |st, k| {
                    st.s.tick(&Eingabe::default());
                    st.bild(m);
                    let hin = (z - a).normalize_or_zero() * (0.025 * (k % 240) as f64);
                    st.sz.bild.im_panzer = false;
                    st.sz.bild.ansicht = ansicht(a + hin, z + hin);
                })?;
            }
        }
        for (n, a, z) in orte.into_iter().filter(|_| crate::arg("--bench-kaskaden-wechsel").is_none()) {
            // (a slow walk sideways, 5 cm a frame, back every 60 frames: the pictures differ a little, the place stays)
            let (b, o) = crate::im_bild::messen(&mut st, 30, 180, 24, &mut |st, k| {
                st.s.tick(&Eingabe::default());
                st.bild(m);
                let weg = Vec3::new(0.05 * (k % 60) as f64, 0.0, 0.0);
                st.sz.bild.im_panzer = false;
                st.sz.bild.ansicht = ansicht(a + weg, z + weg);
            })?;
            crate::im_bild::bericht(&crate::im_bild::titel(n, &st.sz), &b, &o);
        }
        // the fight: as schlacht_0, over the shoulder of one who has somebody before him, at 72 s and 108 s
        st.s.tick(&Eingabe { gefecht: true, ..Eingabe::default() });
        for k in 0..2 {
            lauf(&mut st.s, if k == 0 { 60 * 72 } else { 60 * 36 }, &Eingabe::default());
            let Some(q) = st.s.gefecht.as_ref() else { break };
            let da: Vec<(Iso, u8, bool, Vec3)> = q.panzer.iter().filter(|p| !p.zerstoert()).map(|p| (p.lage(&st.s.sim), p.seite, p.flug.is_some(), p.bau.halb)).collect();
            let mut best: Option<(f64, usize, usize)> = None;
            for (i, x) in da.iter().enumerate().filter(|(_, x)| !x.2 && x.1 == 0) {
                for (j, y) in da.iter().enumerate().filter(|(_, y)| !y.2 && y.1 != x.1) {
                    let d = (x.0.pos - y.0.pos).length();
                    if d > 40.0 && best.is_none_or(|b| d < b.0) {
                        best = Some((d, i, j));
                    }
                }
            }
            let Some((_, i, j)) = best else { continue };
            let (o, ziel) = (da[i].0.pos, da[j].0.pos);
            let hin = (ziel - o).normalize_or_zero();
            let quer = Vec3::new(hin.z, 0.0, -hin.x);
            let (auge, blick) = (o - hin * (9.0 + da[i].3.z) + quer * 4.5 + Vec3::new(0.0, 4.6, 0.0), o + hin * 30.0 + Vec3::new(0.0, 1.4, 0.0));
            // (the fight goes on, a tick a frame: its smoke and fire move)
            if let Some(t) = crate::arg("--bench-kaskaden-wechsel").map(|_| crate::szene::kaskaden_takt_aus("--bench-kaskaden-wechsel")) {
                crate::im_bild::wechsel(&mut st, &format!("Gefecht nach {} s", 72 + 36 * k + 1), t, 600, &mut |st, _| {
                    st.s.tick(&Eingabe::default());
                    st.bild(m);
                    st.sz.bild.im_panzer = false;
                    st.sz.bild.ansicht = ansicht(auge, blick);
                })?;
                continue;
            }
            let (b, of) = crate::im_bild::messen(&mut st, 30, 180, 24, &mut |st, _| {
                st.s.tick(&Eingabe::default());
                st.bild(m);
                st.sz.bild.im_panzer = false;
                st.sz.bild.ansicht = ansicht(auge, blick);
            })?;
            crate::im_bild::bericht(&crate::im_bild::titel(&format!("Gefecht nach {} s", 72 + 36 * k + 1), &st.sz), &b, &of);
        }
    }
    if will("kosten") {
        // what a frame costs: the heath from the ground, the park, from the air; (engine wave 1) the air and its parts by turns in blocks of
        // 30 frames
        type Art = (&'static str, fn(&mut render3d::Air) -> bool);
        let arten: [Art; 4] = [("wie es ist", |_| true), ("ohne Luft", |_| false), ("ohne Wolken", |a| { a.clouds = None; true }), ("ohne Nebel", |a| { a.fog = None; true })];
        for (n, a, z) in [("Heide", auf(hx, hz + 26.0, 1.7), auf(hx + 8.0, hz - 30.0, 0.8)), ("Hof", auf(-30.0, 700.0, 9.0), auf(30.0, 850.0, 0.0)), ("Luft", Vec3::new(150.0, 160.0, -60.0), Vec3::new(-150.0, 10.0, -560.0)), ("Vorfeld", auf(-955.0, 345.0, 3.0), auf(-1000.0, 190.0, 4.0)), ("Ladung", auf(-962.0, 326.0, 2.0), auf(-920.0, 262.0, 1.0))] {
            let mut zeiten: [Vec<(u64, u64)>; 4] = Default::default();
            let mut takte = Vec::with_capacity(480);
            if let Some(sc) = st.sz.scene_mut() {
                sc.set_stats(true);
            }
            let voll = st.sz.scene_mut().and_then(|s| s.air());
            for k in 0..480 {
                let art = (k / 30) % 4;
                if k % 30 == 0 {
                    if let (Some(s), Some(mut a)) = (st.sz.scene_mut(), voll) {
                        let an = arten[art].1(&mut a);
                        s.set_air(an.then_some(&a)).map_err(|e| format!("{e}"))?;
                    }
                }
                let t0 = plat::time_us();
                st.s.tick(&Eingabe::default());
                takte.push((plat::time_us() - t0) as f64 / 1000.0);
                st.bild(m);
                let weg = Vec3::new(0.10 * (k % 30) as f64, 0.0, 0.0);
                st.sz.bild.im_panzer = false;
                st.sz.bild.ansicht = ansicht(a + weg, z + weg);
                let (_, a, b) = st.off.frame_zeiten(&st.dev, &mut st.sz, false).map_err(|e| format!("{e}"))?;
                if k % 30 >= 6 {
                    zeiten[art].push((a, b));
                }
            }
            if let (Some(s), Some(a)) = (st.sz.scene_mut(), voll) {
                s.set_air(Some(&a)).map_err(|e| format!("{e}"))?;
            }
            let mitte = |mut x: Vec<f64>| {
                x.sort_unstable_by(f64::total_cmp);
                x.get(x.len() / 2).copied().unwrap_or(0.0)
            };
            let bilder = st.sz.scene_mut().map_or(Vec::new(), |sc| {
                sc.collect_stats();
                let f = sc.take_stats();
                sc.set_stats(false);
                f
            });
            let eigene = st.sz.scene_mut().map_or(Vec::new(), |sc| sc.take_pass_times());
            let pflanzen = |k: usize| mitte(eigene.iter().take(30).skip(6).map(|p| p.plants[k]).collect());
            let kraut = st.sz.scene_mut().map(|sc| sc.plant_stats()).unwrap_or_default();
            // (both maps of the far shadows anew, a part of them a frame: what that adds to those frames)
            if let Some(sc) = st.sz.scene_mut() {
                sc.set_stats(true);
                sc.invalidate_far_shadows([-1e5; 2], [1e5; 2]);
            }
            for _ in 0..24 {
                st.off.frame(&st.dev, &mut st.sz, false).map_err(|e| format!("{e}"))?;
            }
            let mut teile: Vec<f64> = st.sz.scene_mut().map_or(Vec::new(), |sc| {
                sc.collect_stats();
                sc.take_stats();
                sc.set_stats(false);
                sc.take_pass_times().iter().map(|p| p.far).filter(|t| *t > 0.01).collect()
            });
            teile.sort_unstable_by(f64::total_cmp);
            let gut: Vec<_> = bilder.iter().take(30).skip(6).filter_map(|f| f.stamps.map(|s| (s, f))).collect();
            let von = |w: &dyn Fn(&([f64; 4], &render3d::FrameStats)) -> f64| mitte(gut.iter().map(w).collect());
            // (the passes of the first thirty frames: with the air)
            out(&format!("  {n}: GPU {:.2} ms (Median), ein Takt {:.3} ms (Median)\n", von(&|x| x.0[3] - x.0[0]), mitte(takte)));
            out(&format!(
                "    Hochladen {:.2}, Sicht {:.2}, Schatten {}, erster Durchgang {:.2}, Pyramide {:.2}, zweite Sicht {:.2}, danach {:.2}; {} Instanzen\n",
                von(&|x| x.0[1] - x.0[0]),
                von(&|x| x.0[2] - x.0[1]),
                (0..3).map(|k| format!("{:.2}+{:.2}", von(&|x| x.1.cascades[k][0]), von(&|x| x.1.cascades[k][1]))).collect::<Vec<_>>().join(" "),
                von(&|x| x.1.draw - x.1.occlusion[2]),
                von(&|x| x.1.occlusion[0]),
                von(&|x| x.1.occlusion[1]),
                von(&|x| x.1.occlusion[2]),
                von(&|x| x.1.visible as f64)
            ));
            out(&format!("    ferne Schatten, die Karten neu: {} Bilder, zusammen {:.2} ms, das teuerste {:.2}\n", teile.len(), teile.iter().sum::<f64>(), teile.last().copied().unwrap_or(0.0)));
            out(&format!("    Pflanzen: setzen {:.2}, zeichnen {:.2}; {kraut:?}\n", pflanzen(0), pflanzen(1)));
            for ((art, _), zeiten) in arten.iter().zip(&zeiten) {
                // (a busy machine only makes a frame longer: the quietest tenth says what it costs)
                let teil = |f: fn(&(u64, u64)) -> u64, wo: f64| {
                    let mut x: Vec<u64> = zeiten.iter().map(f).collect();
                    x.sort_unstable();
                    x[(x.len() as f64 * wo) as usize] as f64 / 1000.0
                };
                out(&format!("  {n}, {art}: Vorbereiten {:.2} ms, Bild {:.2} ms (Median), {:.2} ms (das ruhigste Zehntel)\n", teil(|t| t.0, 0.5), teil(|t| t.1, 0.5), teil(|t| t.1, 0.1)));
            }
        }
    }
    Ok(fehler + sitze)
}

/// game2 --munster-schlacht: who does what to whom in a fight on the training area
pub fn schlacht() -> i32 {
    let lauf = || -> Result<(), String> {
        let g = crate::app::munster_gelaende();
        let mut s = spiel(&g)?;
        let dauer = crate::arg("--sekunden").and_then(|v| v.parse::<f64>().ok()).unwrap_or(240.0);
        lauf(&mut s, 60, &Eingabe::default());
        s.tick(&Eingabe { gefecht: true, ..Eingabe::default() });
        let t0 = plat::time_us();
        let mut t = 0.0;
        let mut tot = alloc::vec![false; s.gefecht.as_ref().map_or(0, |g| g.panzer.len())];
        // (the craters: how many, the last one's number, the most clods in the air at once)
        let (mut krater, mut letzter, mut brocken) = (0, 0u32, 0);
        while t < dauer && s.gefecht.as_ref().is_some_and(|g| g.sieger.is_none()) {
            s.tick(&Eingabe::default());
            t += DT;
            if let Some(k) = s.karte.as_ref() {
                krater += k.braende.iter().filter(|b| b.nr > letzter).count();
                letzter = k.braende.last().map_or(letzter, |b| b.nr.max(letzter));
                brocken = brocken.max(k.brocken.len());
            }
            let g = s.gefecht.as_ref().ok_or("gefecht")?;
            for (i, p) in g.panzer.iter().enumerate() {
                if p.zerstoert() && !tot[i] {
                    tot[i] = true;
                    let l = p.lage(&s.sim).pos;
                    out(&format!("  {t:6.1} s  {} zerstört bei {:.0}, {:.0} ({:?}, {:.0} %, Rotor und Heck {:?})\n", p.bau.art.name(), l.x, l.z, p.schaden.ende, 100.0 * p.schaden.struktur, p.bau.module.iter().zip(&p.schaden.teile).filter(|(_, t)| p.flug.is_some() && **t <= 0.0).map(|(m, _)| m.teil).collect::<Vec<_>>()));
                }
            }
            if (t / DT) as u64 % 1800 == 0 {
                let z: Vec<String> = g.panzer.iter().zip(&g.ki).filter(|(p, _)| !p.zerstoert()).map(|(p, k)| format!("{} {:?} {:.0},{:.0}", p.bau.art.name(), k.tun, p.lage(&s.sim).pos.x, p.lage(&s.sim).pos.z)).collect();
                out(&format!("  {t:6.1} s  {}\n", z.join("; ")));
            }
        }
        let g = s.gefecht.as_ref().ok_or("gefecht")?;
        out(&format!("  Ende nach {t:.0} s ({:.2} ms je Takt): Sieger {:?}\n", (plat::time_us() - t0) as f64 / 1000.0 / (t / DT), g.sieger));
        for p in &g.panzer {
            out(&format!("    {} {}: {:.0} %, {} Schüsse\n", if p.seite == 0 { "Blau" } else { "Rot " }, p.bau.art.name(), 100.0 * p.schaden.struktur, p.schuss.map_or(0, |s| s.nr)));
        }
        let fest = g.panzer.iter().filter(|p| p.bau.antrieb != Antrieb::Luft).count();
        out(&format!("    {} am Boden, {} in der Luft, {} Bäume gefallen\n", fest, g.panzer.len() - fest, s.karte.as_ref().map_or(0, |k| k.gefallen.len())));
        out(&format!("    {krater} Krater, höchstens {brocken} Brocken zugleich in der Luft, {:.1} m³ Erde dort, wo keine liegen kann\n", s.karte.as_ref().map_or(0.0, |k| k.verloren)));
        let _ = Quat::IDENTITY;
        Ok(())
    };
    match lauf() {
        Ok(()) => 0,
        Err(e) => {
            out(&format!("game2 --munster-schlacht: {e}\n"));
            1
        }
    }
}
