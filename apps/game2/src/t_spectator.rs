// t_spectator -- game2 --test spectator: the pause menu's free camera (game2_core spectator.rs) and the player fetched to where it is, without a
// window (that: tests/spectator.uis, tests/munster/spectator*.uis).  Parts (--teil NAME):
//
//   flug      it begins in the player's view; the wheel's steps, their speeds; it gets going and stops softly, the same at every frame rate;
//             the edges of all three worlds, their ceilings, the ground
//   stand     whoever comes back finds the game to the last bit as if he had never been away: on foot, in the car, in a flying jet
//   nachbau   the replica of the market: from over the workshop onto the street, in its room onto its floor, out of the driving car
//   stadt     the whole baked town: over roofs, yards, the river, the castle (SKIP without it)
//   platz     the training area: over water, halls, trees, its edge; not out of a flying jet, not under a parachute
//   land      the region: a road, a field, a wood, roofs, a lake, a river, on and under a bridge, a mountain, the edge, a tunnel
//   tunnel    through every tunnel from mouth to mouth, against its walls

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game::View;
use game2_core::bauart::Art;
use game2_core::flugplatz::{Land, PLATZ_Y};
use game2_core::land_boden::{auf_karte, fest, im_land, LANDRAND};
use game2_core::munster::{wurf, Gelaende, HALB};
use game2_core::spectator::{Kamera, Raum, Steuern, JE_STUFE, LANGSAM, STUFE};
use game2_core::spiel::{Eingabe, Modus, Spiel, DT};
use landstrich::orte::OrtArt;
use physics::math::{atan2, sqrt};
use physics::{Filter, Vec3};

use crate::szene::Szene;
use crate::t_jet::NICHTS;
use crate::Ctx;

type Teil = fn(&mut Ctx, &Arc<Gelaende>) -> Result<(), String>;

pub fn run(c: &mut Ctx) {
    let g = crate::app::munster_gelaende_in(Some(crate::app::landstrich(crate::app::SAMEN)));
    let nur = crate::nur_teil();
    let teile: [(&str, Teil); 9] =
        [("flug", flug), ("stand", stand), ("nachbau", nachbau), ("stadt", stadt), ("platz", platz), ("land", land), ("tunnel", tunnel), ("rueckweg", rueckweg), ("rueckland", rueckland)];
    for (name, f) in teile {
        // (the two that draw only by name: they need the baked maps and a GPU to themselves)
        if nur.as_deref().map_or(name.starts_with("rueck"), |n| n != name) {
            continue;
        }
        let t0 = plat::time_us();
        if let Err(e) = f(c, &g) {
            c.check(false, || format!("{name}: {e}"));
        }
        c.note(&format!("({name}: {:.1} s)", (plat::time_us() - t0) as f64 / 1e6));
    }
}

fn kamera(s: &Spiel, grenze: [f64; 4]) -> Kamera {
    Kamera::neu(s, &s.ansicht(), grenze)
}

/// it stands at a place and looks north
fn dort(s: &Spiel, grenze: [f64; 4], ort: Vec3) -> Kamera {
    Kamera::neu(s, &View { eye: ort, forward: Vec3::new(0.0, 0.0, -1.0), up: Vec3::Y }, grenze)
}

fn platz_spiel() -> Result<Spiel, String> {
    crate::t_land_boden::spiel(&crate::app::munster_gelaende_in(None), &[])
}

fn flug(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = crate::t_spiel::nachbau_spiel()?;
    crate::t_land_boden::lauf(&mut s, 30, &NICHTS);
    let grenze = s.orte.grenze;
    let v = s.ansicht();
    let k = kamera(&s, grenze);
    let n = k.ansicht();
    c.check((n.eye - v.eye).length() == 0.0 && (n.forward - v.forward).length() < 1e-9, || format!("sie beginnt bei {:?} statt bei {:?}", n.eye, v.eye));
    // ---- nobody touches anything: it stands
    let mut k2 = k;
    for _ in 0..60 {
        k2.schritt(&s, &Steuern::default(), DT);
    }
    c.check(k2.ort == k.ort && k2.gier == k.gier && k2.nick == k.nick, || String::from("sie treibt ab, ohne dass jemand etwas drückt"));
    // ---- the wheel
    let land = crate::t_land_boden::spiel(g, &[])?;
    let mut k = dort(&land, grenze, Vec3::new(20_000.0, 900.0, 0.0));
    c.check((k.tempo() - LANGSAM * 22.627).abs() < 0.01 && k.stufe == STUFE, || format!("sie beginnt mit {:.2} m/s", k.tempo()));
    for _ in 0..8 {
        let vorher = k.tempo();
        k.schritt(&land, &Steuern { rasten: 1.0, ..Steuern::default() }, DT);
        c.check((k.tempo() / vorher - JE_STUFE).abs() < 1e-9, || format!("eine Raste: {vorher} -> {}", k.tempo()));
    }
    let hier = k.stufe;
    for _ in 0..4 {
        k.schritt(&land, &Steuern { rasten: 0.25, ..Steuern::default() }, DT);
    }
    c.check(k.stufe == hier + 1, || format!("vier Viertelrasten: Stufe {hier} -> {}", k.stufe));
    k.schritt(&land, &Steuern { rasten: 0.75, ..Steuern::default() }, DT);
    k.schritt(&land, &Steuern { rasten: -1.0, ..Steuern::default() }, DT);
    c.check(k.stufe == hier, || format!("eine Raste zurück nach einem Rest: Stufe {}", k.stufe));
    k.schritt(&land, &Steuern { rasten: -99.0, ..Steuern::default() }, DT);
    c.check(k.stufe == 0 && k.tempo() == LANGSAM, || format!("ganz langsam: Stufe {}, {} m/s", k.stufe, k.tempo()));
    k.schritt(&land, &Steuern { rasten: 99.0, ..Steuern::default() }, DT);
    c.check(k.stufe == k.raum.hoechste(), || format!("ganz schnell: Stufe {}", k.stufe));
    let durch = (landstrich::X1 - landstrich::X0) as f64 / k.tempo();
    c.check((55.0..85.0).contains(&durch), || format!("durch das Land in {durch:.0} s"));
    c.note(&format!("Tempo {:.1} bis {:.0} km/h, das Land der Länge nach in {durch:.0} s", 3.6 * LANGSAM, 3.6 * k.tempo()));
    // ---- it gets going and stops softly; every frame rate the same way
    let mut wege: Vec<f64> = Vec::new();
    for takte in [30.0, 60.0, 144.0] {
        let mut k = dort(&land, grenze, Vec3::new(20_000.0, 900.0, 0.0));
        let (n, mut sprung, mut v0) = ((2.0 * takte) as usize, 0.0f64, 0.0);
        for i in 0..2 * n {
            k.schritt(&land, &Steuern { vor: if i < n { 1.0 } else { 0.0 }, ..Steuern::default() }, 1.0 / takte);
            let v = k.v.length();
            sprung = sprung.max((v - v0).abs() * takte);
            v0 = v;
            if i + 1 == n {
                c.check((v / k.tempo() - 1.0).abs() < 0.01, || format!("nach 2 s erst {v:.2} von {:.2} m/s", k.tempo()));
            }
        }
        c.check(k.v == Vec3::ZERO, || format!("2 s nach dem Loslassen noch {:?}", k.v));
        // (no jerk: at most the whole speed in a fifth of a second)
        c.check(sprung < 5.0 * k.tempo(), || format!("sie ruckt: {sprung:.0} m/s² bei {:.0} m/s", k.tempo()));
        wege.push((k.ort - Vec3::new(20_000.0, 900.0, 0.0)).length());
    }
    c.check(wege.iter().all(|w| (w / wege[1] - 1.0).abs() < 0.02), || format!("je nach Bildrate anders weit: {wege:?}"));
    // ---- the edges, the ceilings, the ground: at the highest speed against all of them
    let heide = platz_spiel()?;
    for (name, s, mitte) in [("Stadt", &s, s.orte.start.ort + Vec3::Y * 30.0), ("Platz", &heide, Vec3::new(0.0, 200.0, 0.0)), ("Land", &land, Vec3::new(44_000.0, 1500.0, 0.0))] {
        for (nr, hin) in [Vec3::new(1.0, 0.0, 0.0), Vec3::new(-1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0), Vec3::new(0.0, 0.0, -1.0), Vec3::Y, -Vec3::Y, Vec3::new(0.7, -0.2, 0.69)].into_iter().enumerate() {
            let mut k = Kamera::neu(s, &View { eye: mitte, forward: hin, up: Vec3::Y }, grenze);
            k.stufe = k.raum.hoechste();
            let (mut tief, mut weit) = (f64::MAX, 0.0f64);
            for i in 0..if nr == 6 { 60 * 20 } else { 60 * 45 } {
                k.schritt(s, &Steuern { vor: 1.0, ..Steuern::default() }, DT);
                let b = unten(s, &k);
                tief = tief.min(k.ort.y - b);
                weit = weit.max((k.raum.innen(k.ort) - k.ort).length());
                if i > 120 && k.v == Vec3::ZERO {
                    break;
                }
            }
            c.check(weit == 0.0, || format!("{name}, Richtung {nr}: {weit:.1} m über dem Rand"));
            c.check(tief > 0.05, || format!("{name}, Richtung {nr}: {tief:.2} m über dem Boden"));
            c.check(k.ort.y <= k.raum.decke(), || format!("{name}: {:.0} m hoch", k.ort.y));
            if nr == 5 {
                c.check((0.2..2.5).contains(&k.hoehe(s)), || format!("{name}: senkrecht hinunter hält sie {:.2} m über dem Boden", k.hoehe(s)));
            }
        }
    }
    // ---- hither and thither at every speed, low over the land: never under it
    let mut schlimm = f64::MIN;
    for n in 0..if c.quick { 30 } else { 120 } {
        let w = |q: u64| wurf(n, 7, 300 + q);
        let (x, z) = (2000.0 + 84_000.0 * w(1), -26_000.0 + 52_000.0 * w(2));
        let mut k = dort(&land, grenze, Vec3::new(x, g.hoehe(x, z) + 2.0, z));
        k.stufe = (4.0 + 20.0 * w(3)) as u8;
        k.gier = 6.28 * w(4);
        for i in 0..240 {
            let q = wurf(n, i / 40, 311) - 0.5;
            k.schritt(&land, &Steuern { vor: 1.0, rechts: q, hoch: -0.4 + 0.5 * q, dreh: [0.02 * q, 0.004 * q], rasten: 0.0 }, DT);
            if !g.unter_tage(k.ort) {
                schlimm = schlimm.max(unten(&land, &k) - k.ort.y);
            }
        }
    }
    c.check(schlimm < -0.2, || format!("dicht über dem Land hält sie nur {:.2} m Abstand vom Boden", -schlimm));
    Ok(())
}

/// the ground under it, by the land's heights or by a ray (town)
fn unten(s: &Spiel, k: &Kamera) -> f64 {
    let p = k.ort;
    match (k.raum, s.karte.as_ref()) {
        (Raum::Land(l), Some(q)) => if auf_karte(p.x, p.z) { q.hoehe(p.x, p.z) } else { fest(l, p.x, p.z) },
        (_, Some(q)) => q.hoehe(p.x, p.z),
        _ => s.sim.world().ray_cast(Vec3::new(p.x, p.y, p.z), -Vec3::Y, 600.0, &Filter::mask(game2_core::welt::EBENE_WELT)).map_or(-0.3, |h| h.1.point.y),
    }
}

/// the game's whole state as far as it shows: its clock, the player, his view, every vehicle
fn summe(s: &Spiel) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut dazu = |v: f64| h = (h ^ v.to_bits()).wrapping_mul(0x0100_0000_01b3);
    let vek = |v: Vec3| [v.x, v.y, v.z];
    let v = s.ansicht();
    dazu(s.takt as f64);
    [s.figur.position, s.figur.velocity, v.eye, v.forward, v.up, s.auto_lage().pos].into_iter().flat_map(vek).for_each(&mut dazu);
    [s.gier, s.kamera.yaw, s.kamera.pitch, s.kamera_abstand].into_iter().for_each(&mut dazu);
    for p in s.gefecht.iter().flat_map(|g| g.panzer.iter()) {
        let l = p.lage(&s.sim);
        vek(l.pos).into_iter().chain([l.rot.x, l.rot.y, l.rot.z, l.rot.w]).for_each(&mut dazu);
        if let Some(v) = s.sim.velocity(p.koerper) {
            vek(v.0).into_iter().chain(vek(v.1)).for_each(&mut dazu);
        }
    }
    h
}

fn stand(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    type Bau<'a> = &'a dyn Fn() -> Result<Spiel, String>;
    let heide = crate::app::munster_gelaende_in(None);
    let im_jet = || {
        let mut s = crate::t_land_boden::spiel(&heide, &[(Art::Eurofighter, -500.0, 0.0, 0.0)])?;
        crate::t_jet_bilder::fliegt(&mut s, Vec3::new(-500.0, 620.0, -300.0), [60.0, 4.0, 62.0], 190.0, 1.2, false, [128.0, 6.0]);
        Ok(s)
    };
    let im_panzer = || crate::t_land_boden::spiel(g, &[(Art::Leopard, 0.0, 780.0, 0.0)]);
    let im_wagen = || {
        let mut s = crate::t_spiel::nachbau_spiel()?;
        s.benutzen("auto");
        Ok(s)
    };
    let faelle: [(&str, Bau, Eingabe); 4] = [
        ("zu Fuß", &crate::t_spiel::nachbau_spiel, Eingabe { vor: 1.0, seite: 0.3, ..NICHTS }),
        ("im Wagen", &im_wagen, Eingabe { vor: 1.0, seite: 0.4, ..NICHTS }),
        ("im Jet", &im_jet, NICHTS),
        ("im Panzer", &im_panzer, Eingabe { vor: 1.0, seite: 0.2, ..NICHTS }),
    ];
    for (name, bau, e) in faelle {
        let mut ohne = bau()?;
        let mut mit = bau()?;
        for i in 0..240 {
            ohne.tick(&e);
            mit.tick(&e);
            // (away and back, twice)
            if i == 100 || i == 170 {
                let vorher = summe(&mit);
                let grenze = mit.orte.grenze;
                let mut k = kamera(&mit, grenze);
                for n in 0..200 {
                    k.schritt(&mit, &Steuern { vor: 1.0, rechts: 0.5, hoch: 0.3, dreh: [0.01, 0.002], rasten: f64::from(n % 20 == 0) }, DT);
                    k.hoehe(&mit);
                }
                c.check((k.ort - mit.ansicht().eye).length() > 10.0, || format!("{name}: sie kommt nicht vom Fleck"));
                c.check(summe(&mit) == vorher, || format!("{name}: der Flug ändert das Spiel"));
            }
        }
        c.check(summe(&ohne) == summe(&mit), || format!("{name}: danach geht das Spiel anders weiter"));
        if name == "im Jet" {
            c.check(mit.panzer().and_then(|p| p.flug.as_ref()).is_some_and(|f| f.luft), || String::from("der Jet fliegt nicht mehr"));
        }
    }
    Ok(())
}

/// the player is fetched to the camera; then he must stand there by himself and be able to walk away -> how far beside the place under it
fn holen(c: &mut Ctx, s: &mut Spiel, name: &str, k: &Kamera) -> Option<f64> {
    let t0 = plat::time_us();
    let ging = s.teleport(k);
    let dauer = (plat::time_us() - t0) as f64 / 1e3;
    if !c.check(ging, || format!("{name}: kein Platz gefunden ({:?})", s.teleport_grund())) {
        return None;
    }
    let o = s.figur.position;
    let d = o - k.ort;
    let weit = sqrt(d.x * d.x + d.z * d.z);
    c.check(s.modus == Modus::ZuFuss && game::camera::wrap_angle(s.kamera.yaw - k.gier).abs() < 1e-9, || format!("{name}: er steht nicht mit dem Blick der Kamera da"));
    let nass = |s: &Spiel, p: Vec3| match &s.karte {
        Some(q) => !q.gelaende.unter_tage(p) && q.gelaende.spiegel(p.x, p.z).is_some_and(|w| w > p.y + 0.02),
        // (under the river's surface, where the ground lies no higher than its quays' feet)
        None => p.y < s.orte.gelaende.wasser(p.z) + 0.02 && s.orte.gelaende.hoehe(p.x, p.z) < s.orte.gelaende.wasser(p.z) + 3.0,
    };
    c.check(!nass(s, o), || format!("{name}: im Wasser ({o:?})"));
    let mut im = Vec::new();
    let st = physics::CharacterState::new(o + Vec3::Y * 0.02);
    s.sim.world().overlap(&s.ctl.capsule(false), &s.ctl.capsule_iso(&st), &Filter::mask(game2_core::panzer::IM_WEG), &mut im);
    c.check(im.is_empty(), || format!("{name}: er steckt in etwas ({o:?})"));
    crate::t_land_boden::lauf(s, 60, &NICHTS);
    let r = s.figur.position - o;
    c.check(s.figur.grounded && r.length() < 0.35, || format!("{name}: er bleibt nicht stehen, wo er hinkam: {r:?}, am Boden {}", s.figur.grounded));
    // ---- away from there, any way that is free
    let mut fort = 0.0f64;
    for i in 0..8 {
        let von = s.figur.position;
        s.kamera.yaw = k.gier + i as f64 * 2.36;
        crate::t_land_boden::lauf(s, 75, &Eingabe { vor: 1.0, laufen: true, ..NICHTS });
        let d = s.figur.position - von;
        fort = fort.max(sqrt(d.x * d.x + d.z * d.z));
        if fort > 2.5 {
            break;
        }
    }
    c.check(fort > 2.5, || format!("{name}: er kommt von {o:?} nicht weg ({fort:.1} m)"));
    if dauer > 250.0 {
        c.note(&format!("{name}: gesucht {dauer:.0} ms"));
    }
    Some(weit)
}

fn nachbau(c: &mut Ctx, _: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = crate::t_spiel::nachbau_spiel()?;
    crate::t_land_boden::lauf(&mut s, 30, &NICHTS);
    let grenze = s.orte.grenze;
    let w = s.orte.werkstatt.clone();
    // ---- the open street, high up
    let k = dort(&s, grenze, s.orte.start.ort + Vec3::Y * 80.0);
    let d = holen(c, &mut s, "über dem Markt", &k).unwrap_or(99.0);
    c.check(d < 1.5, || format!("über dem Markt: {d:.1} m daneben"));
    // ---- over the workshop: not on its roof, not in its walls
    let k = dort(&s, grenze, w.raum_mitte() + Vec3::Y * 40.0);
    holen(c, &mut s, "über der Werkstatt", &k);
    c.check(s.figur.position.y < 1.0 && !w.im_raum(s.figur.position + Vec3::Y * 0.5), || format!("über der Werkstatt: er steht bei {:?}", s.figur.position));
    // ---- in its room, which is where he may be
    let k = dort(&s, grenze, w.raum_mitte() + Vec3::Y * 1.6);
    s.teleport(&k);
    c.check(w.im_raum(s.figur.position + Vec3::Y * 0.5), || format!("in der Werkstatt: er steht bei {:?}", s.figur.position));
    // ---- out of the car while it drives: it stays
    let mut s = crate::t_spiel::nachbau_spiel()?;
    s.benutzen("auto");
    crate::t_land_boden::lauf(&mut s, 150, &Eingabe { vor: 1.0, ..NICHTS });
    let (dort_, schnell) = (s.auto_lage().pos, s.auto_tempo());
    let k = dort(&s, grenze, s.orte.start.ort + Vec3::new(0.0, 12.0, 0.0));
    c.check(s.modus == Modus::ImAuto && schnell.abs() > 1.5, || format!("der Wagen fährt nicht ({schnell:.1} m/s)"));
    holen(c, &mut s, "aus dem Wagen", &k);
    let d = (s.auto_lage().pos - dort_).length();
    c.check(d < 0.5, || format!("der verlassene Wagen rollt {d:.1} m weiter"));
    // ---- a talk first ends
    let mut s = crate::t_spiel::nachbau_spiel()?;
    s.benutzen("rede:lindner");
    if s.gespraech.is_some() {
        let k = dort(&s, grenze, s.orte.start.ort + Vec3::Y * 9.0);
        c.check(s.teleport_grund() == Some("Erst das Gespräch beenden.") && !s.teleport(&k), || String::from("mitten im Gespräch geht er weg"));
    }
    Ok(())
}

fn stadt(c: &mut Ctx, _: &Arc<Gelaende>) -> Result<(), String> {
    let Some(w) = crate::welt::ordner().map(|d| crate::welt::Welt::laden(&d)).transpose()? else {
        c.skip("keine gebackene Welt (python apps/game2/tools/welt.py --stadt)");
        return Ok(());
    };
    let mut s = crate::t_fahrten::stadt_spiel(&w, false)?;
    if w.hat_modell("schloss_teile") {
        s.schloss_dazu(Arc::new(game2_core::schloss::Daten::eingebaut()?));
    }
    if !w.ganze_stadt(&s.orte) {
        c.skip("nicht die ganze Stadt (--welt build/game2-stadt)");
        return Ok(());
    }
    let grenze = w.flugraum(&s.orte);
    let gel = s.orte.gelaende.clone();
    // (over the river's bed its surface)
    let boden = |x: f64, z: f64| gel.hoehe(x, z).max(gel.wasser(z));
    let [x0, z0, x1, z1] = w.grenze(&s.orte);
    let (mut weit, mut hoch): (Vec<f64>, f64) = (Vec::new(), f64::MIN);
    // ---- somewhere over the town, at a roof's height and higher, and low between the houses: so high over its hills
    for n in 0..if c.quick { 40 } else { 160 } {
        let q = |k: u64| wurf(n, 11, 700 + k);
        let (x, z) = (x0 + (x1 - x0) * q(1), z0 + (z1 - z0) * q(2));
        let p = Vec3::new(x, boden(x, z) + if n % 3 == 0 { 3.0 } else { 12.0 + 60.0 * q(3) }, z);
        let k = dort(&s, grenze, p);
        if let Some(d) = holen(c, &mut s, &format!("Stadt {:.0} {:.0} {:.0}", p.x, p.y, p.z), &k) {
            weit.push(d);
            hoch = hoch.max(s.figur.position.y);
        }
    }
    weit.sort_by(f64::total_cmp);
    if let (Some(m), Some(e)) = (weit.get(weit.len() / 2), weit.last()) {
        c.note(&format!("Stadt: {} Orte, meist {m:.1} m neben der Kamera, höchstens {e:.0} m; der höchste liegt {hoch:.1} m hoch", weit.len()));
    }
    c.check(weit.get(weit.len() / 2).is_some_and(|m| *m < 6.0) && weit.last().is_some_and(|m| *m < 120.0), || format!("Stadt: er kommt zu weit neben der Kamera hin: {weit:.0?}"));
    // ---- the castle: before its gate on its hill; its yard only with the gate open
    if let Some(d) = s.schloss.as_ref().map(|x| x.daten.clone()) {
        let ort = |n: &str| d.ort(n).map_or(Vec3::ZERO, |o| o.ort);
        for (name, hoch) in [("schloss_tor", 9.0), ("vorhof", 30.0), ("schloss_hof", 25.0)] {
            let k = dort(&s, grenze, ort(name) + Vec3::Y * hoch);
            if let Some(d) = holen(c, &mut s, name, &k) {
                c.note(&format!("{name}: {d:.1} m daneben, {:.1} m hoch", s.figur.position.y));
                c.check(if name == "schloss_hof" { d > 2.0 } else { d < 8.0 }, || format!("{name}: {d:.1} m daneben"));
            }
        }
    }
    // ---- in the valley round it: fields, woods, slopes, the river, up to where the world ends
    let [a0, b0, a1, b1] = grenze;
    let mut tal: Vec<f64> = Vec::new();
    for n in 0..if c.quick { 20 } else { 80 } {
        let q = |k: u64| wurf(n, 12, 710 + k);
        let (x, z) = (a0 + (a1 - a0) * q(1), b0 + (b1 - b0) * q(2));
        let p = Vec3::new(x, boden(x, z) + if n % 3 == 0 { 3.0 } else { 12.0 + 60.0 * q(3) }, z);
        let k = dort(&s, grenze, p);
        if let Some(d) = holen(c, &mut s, &format!("Tal {:.0} {:.0} {:.0}", p.x, p.y, p.z), &k) {
            tal.push(d);
        }
    }
    tal.sort_by(f64::total_cmp);
    c.note(&format!("Tal: {} Orte, meist {:.1} m neben der Kamera, höchstens {:.0} m", tal.len(), tal.get(tal.len() / 2).copied().unwrap_or(-1.0), tal.last().copied().unwrap_or(-1.0)));
    c.check(tal.get(tal.len() / 2).is_some_and(|m| *m < 6.0) && tal.last().is_some_and(|m| *m < 120.0), || format!("Tal: er kommt zu weit neben der Kamera hin: {tal:.0?}"));
    // ---- low through the streets and over the hills at the town's highest speed: never under the water, never under the ground, never shut in
    let (mut tief, mut drunter) = (f64::MAX, 0u32);
    for n in 0..if c.quick { 20 } else { 80 } {
        let q = |k: u64| wurf(n, 13, 720 + k);
        let (x, z) = (x0 + (x1 - x0) * q(1), z0 + (z1 - z0) * q(2));
        let mut k = dort(&s, grenze, Vec3::new(x, boden(x, z) + 90.0, z));
        k.stufe = 6 + (10.0 * q(3)) as u8;
        for i in 0..360 {
            let r = wurf(n, i / 30, 731) - 0.5;
            k.schritt(&s, &Steuern { vor: 1.0, rechts: r, hoch: if i < 120 { -1.0 } else { -0.3 }, dreh: [0.03 * r, 0.0], rasten: 0.0 }, DT);
            // (there is always ground under it, and the river's surface)
            tief = tief.min(k.ort.y - gel.wasser(k.ort.z));
            drunter += s.sim.world().ray_cast(k.ort, -Vec3::Y, 500.0, &Filter::mask(game2_core::welt::EBENE_WELT)).is_none() as u32;
        }
        // (up is always free)
        for _ in 0..600 {
            k.schritt(&s, &Steuern { hoch: 1.0, ..Steuern::default() }, DT);
        }
        c.check(k.ort.y - boden(k.ort.x, k.ort.z) > 60.0, || format!("Stadt: sie kommt bei {:?} nicht mehr hinauf", k.ort));
    }
    c.check(tief > 0.1 && drunter == 0, || format!("Stadt: sie kommt dem Fluss auf {tief:.2} m nahe, {drunter} mal ist kein Boden unter ihr"));
    Ok(())
}

fn platz(c: &mut Ctx, _: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = platz_spiel()?;
    let g = s.karte.as_ref().ok_or("keine Karte")?.gelaende.clone();
    let grenze = s.orte.grenze;
    let nass = (0..4000).map(|k| (2400.0 * (wurf(k, 1, 41) - 0.5), 2400.0 * (wurf(k, 2, 42) - 0.5))).filter(|&(x, z)| g.wasser(x, z) > 1.0).take(4).collect::<Vec<_>>();
    c.check(!nass.is_empty(), || String::from("kein Wasser auf dem Platz"));
    let mut orte: Vec<(String, f64, f64)> = nass.iter().enumerate().map(|(i, p)| (format!("Wasser {i}"), p.0, p.1)).collect();
    // (over every kind of building there is)
    let mut arten: Vec<&str> = Vec::new();
    for b in &g.bauten {
        if !arten.contains(&b.art) {
            arten.push(b.art);
            orte.push((format!("über {}", b.art), b.ort.x, b.ort.z));
        }
    }
    for (i, b) in g.baeume.iter().step_by(g.baeume.len() / 6 + 1).enumerate() {
        orte.push((format!("über Baum {i}"), b.ort.x, b.ort.z));
    }
    for (name, x, z) in [("Rand im Osten", HALB + 700.0, 40.0), ("Ecke", -HALB - 4000.0, -HALB - 3000.0), ("Mitte", 3.0, 5.0)] {
        orte.push((String::from(name), x, z));
    }
    let (mut meist, mut wasser) = (0.0f64, 0.0f64);
    for (name, x, z) in orte {
        let k = dort(&s, grenze, Vec3::new(x, g.hoehe(x, z) + 45.0, z));
        if let Some(d) = holen(c, &mut s, &name, &k) {
            let p = s.figur.position;
            c.check(p.x.abs() < HALB - 5.0 && p.z.abs() < HALB - 5.0, || format!("{name}: er steht außerhalb ({p:?})"));
            if name.starts_with("über") {
                meist = meist.max(d);
            } else if name.starts_with("Wasser") {
                wasser = wasser.max(d);
            }
        }
    }
    c.note(&format!("Übungsplatz: höchstens neben der Kamera über Bauten und Bäumen {meist:.1} m, über Wasser {wasser:.1} m"));
    c.check(meist < 60.0, || format!("über einem Bau oder Baum: {meist:.0} m daneben"));
    // ---- out of a flying jet: not, and nothing changes; from a helicopter on the ground: yes
    let mut s = crate::t_land_boden::spiel(&g, &[(Art::Eurofighter, -500.0, 0.0, 0.0), (Art::Leopard, 40.0, 780.0, 0.0)])?;
    crate::t_jet_bilder::fliegt(&mut s, Vec3::new(-500.0, 620.0, -300.0), [60.0, 4.0, 62.0], 190.0, 1.2, false, [128.0, 6.0]);
    let k = dort(&s, grenze, Vec3::new(0.0, PLATZ_Y + 30.0, 780.0));
    let vorher = summe(&s);
    c.check(s.teleport_grund() == Some("Erst landen.") && !s.teleport(&k) && summe(&s) == vorher, || String::from("aus dem fliegenden Jet wird er geholt"));
    // ---- out of a tank that drives: it stops there
    s.benutzen("panzer:1");
    if s.gefecht.as_ref().is_some_and(|g| g.mein != 1) {
        s = crate::t_land_boden::spiel(&g, &[(Art::Leopard, 40.0, 780.0, 0.0)])?;
    }
    crate::t_land_boden::lauf(&mut s, 240, &Eingabe { vor: 1.0, ..NICHTS });
    let (o, v) = s.panzer().map(|p| (p.lage(&s.sim).pos, p.tempo(&s.sim))).ok_or("kein Panzer")?;
    c.check(v.abs() > 1.5, || format!("der Panzer fährt nicht ({v:.1} m/s)"));
    let nr = s.gefecht.as_ref().map_or(0, |g| g.mein);
    let k = dort(&s, grenze, o + Vec3::new(120.0, 20.0, 30.0));
    holen(c, &mut s, "aus dem Panzer", &k);
    let d = (crate::t_land_boden::wo(&s, nr) - o).length();
    c.check(d < 0.6, || format!("der verlassene Panzer rollt {d:.1} m weiter"));
    Ok(())
}

fn land(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let land = g.land.ok_or("kein Land")?;
    let l = land.0;
    let mut s = crate::t_land_boden::spiel(g, &[])?;
    let grenze = s.orte.grenze;
    let korb = g.land_korb.clone().ok_or("kein Verzeichnis")?;
    // ---- places of every kind: name, where, how high over the ground, no farther off than
    let mut orte: Vec<(String, f64, f64, f64, f64)> = Vec::new();
    let st: Vec<_> = l.netz.strassen.iter().filter(|s| s.klasse.strasse() && s.punkte.len() > 8).collect();
    for (i, s) in st.iter().step_by(st.len() / 8 + 1).enumerate() {
        let p = s.punkte[s.punkte.len() / 2];
        if !s.bruecke[s.punkte.len() / 2] && !s.tunnel[s.punkte.len() / 2] {
            orte.push((format!("Straße {i}"), p.0 as f64, p.1 as f64, 25.0, 6.0));
        }
    }
    for i in 0..4 {
        if let Some([x, z]) = crate::t_land_boden::feld(g, land, 200.0, 60.0, 0.03, 1.2, i) {
            orte.push((format!("Feld {i}"), x, z, 300.0, 1.5));
        }
    }
    let wald: Vec<(f64, f64)> = (0..3000).map(|k| (4000.0 + 80_000.0 * wurf(k, 1, 51), -25_000.0 + 50_000.0 * wurf(k, 2, 52))).filter(|&(x, z)| l.fluren.decke(x as f32, z as f32).wald() && l.kronen(x as f32, z as f32) > 8.0).take(12).collect();
    orte.extend(wald.iter().enumerate().map(|(i, p)| (format!("Wald {i}"), p.0, p.1, 60.0, 40.0)));
    let hat_haus: Vec<_> = l.orte.iter().filter(|o| matches!(o.art, OrtArt::Grossstadt | OrtArt::Stadt | OrtArt::Dorf) && !o.bestand.haeuser.is_empty()).collect();
    for (i, o) in hat_haus.iter().step_by(hat_haus.len() / 14 + 1).enumerate() {
        let h = &o.bestand.haeuser[o.bestand.haeuser.len() / 3];
        orte.push((format!("Dach {i} in {}", o.name), (o.x + h.x) as f64, (o.z + h.z) as f64, 50.0, 60.0));
    }
    let nass: Vec<(f64, f64)> = (0..60_000).map(|k| (2000.0 + 90_000.0 * wurf(k, 3, 53), -28_000.0 + 56_000.0 * wurf(k, 4, 54))).filter(|&(x, z)| g.wasser(x, z) > 1.5).take(10).collect();
    orte.extend(nass.iter().enumerate().map(|(i, p)| (format!("Wasser {i}"), p.0, p.1, 20.0, 4000.0)));
    // (the steepest of many: 45 degrees is rare there)
    let neigung = |x: f64, z: f64| {
        let (a, b) = ((g.hoehe(x + 2.0, z) - g.hoehe(x - 2.0, z)) / 4.0, (g.hoehe(x, z + 2.0) - g.hoehe(x, z - 2.0)) / 4.0);
        atan2(sqrt(a * a + b * b), 1.0).to_degrees()
    };
    let mut steil: Vec<(f64, f64, f64)> = (0..40_000).map(|k| (2000.0 + 90_000.0 * wurf(k, 5, 55), -28_000.0 + 56_000.0 * wurf(k, 6, 56))).map(|(x, z)| (x, z, neigung(x, z))).collect();
    steil.sort_by(|a, b| b.2.total_cmp(&a.2));
    steil.truncate(8);
    c.note(&format!("Hänge: die steilsten {:.0} bis {:.0} Grad", steil[7].2, steil[0].2));
    orte.extend(steil.iter().enumerate().map(|(i, p)| (format!("Hang {i}"), p.0, p.1, 15.0, 400.0)));
    for (i, (x, z)) in [(landstrich::X0 as f64, 0.0), (landstrich::X1 as f64, 9000.0), (30_000.0, landstrich::Z0 as f64), (60_000.0, landstrich::Z1 as f64), (landstrich::X1 as f64, landstrich::Z1 as f64)].into_iter().enumerate() {
        orte.push((format!("Rand {i}"), x, z, 40.0, 1500.0));
    }
    let mut arten: Vec<(String, f64, u32)> = Vec::new();
    for (name, x, z, hoch, hoechstens) in orte {
        let h = fest(land, x, z).max(g.spiegel(x, z).unwrap_or(f64::MIN));
        let mut k = dort(&s, grenze, Vec3::new(x, h + hoch, z));
        k.ort = k.raum.innen(k.ort);
        let Some(d) = holen(c, &mut s, &name, &k) else { continue };
        let p = s.figur.position;
        c.check(d < hoechstens, || format!("{name}: {d:.0} m daneben"));
        c.check(im_land(p.x, p.z, LANDRAND), || format!("{name}: jenseits des Randes ({p:?})"));
        c.check(p.y > g.hoehe(p.x, p.z) - 0.4, || format!("{name}: unter dem Boden ({p:?}, Boden {:.1})", g.hoehe(p.x, p.z)));
        c.check(l.dach(p.x as f32, p.z as f32) == 0.0, || format!("{name}: in oder auf einem Haus ({p:?})"));
        let art = String::from(name.split(' ').next().unwrap_or(""));
        match arten.iter_mut().find(|a| a.0 == art) {
            Some(a) => *a = (art, a.1.max(d), a.2 + 1),
            None => arten.push((art, d, 1)),
        }
    }
    c.note(&format!("höchstens neben der Kamera: {}", arten.iter().map(|a| format!("{} ({}) {:.1} m", a.0, a.2, a.1)).collect::<Vec<_>>().join(", ")));
    c.check(arten.len() >= 7, || format!("nur {} Arten von Orten", arten.len()));
    // ---- a bridge: from over its deck onto it, from below it not onto it; not into the gap of a broken one
    // (some lie beyond the land's edge, where the camera does not get)
    let lang = |b: &&landstrich::typen::Bruecke| b.linie.iter().all(|p| im_land(p.0 .0 as f64, p.0 .1 as f64, LANDRAND + 20.0)) && b.klasse.strasse() && b.lang() > 40.0 && b.halb > 3.0 && !auf_karte(b.linie[0].0 .0 as f64, b.linie[0].0 .1 as f64);
    let mut frei = 0;
    for (i, b) in korb.bruecken.iter().filter(|b| b.luecke.is_none()).filter(lang).step_by(9).take(10).enumerate() {
        let ((x, z), y, _) = b.an(0.5 * b.lang());
        let (x, z, y) = (x as f64, z as f64, y as f64);
        let k = dort(&s, grenze, Vec3::new(x, y + 12.0, z));
        if let Some(d) = holen(c, &mut s, &format!("auf Brücke {i}"), &k) {
            c.check(d < 14.0, || format!("auf Brücke {i} ({:?}, {:.0} m lang, {:.1} breit, bei {x:.0} {y:.0} {z:.0}): {d:.0} m daneben", b.art, b.lang(), 2.0 * b.halb));
        }
        let boden = g.hoehe(x, z).max(g.spiegel(x, z).unwrap_or(f64::MIN));
        if y - boden > 4.5 {
            frei += 1;
            let k = dort(&s, grenze, Vec3::new(x, boden + 1.5, z));
            holen(c, &mut s, &format!("unter Brücke {i}"), &k);
        }
    }
    c.check(frei > 0, || String::from("keine Brücke hoch genug, um darunter zu stehen"));
    for (i, b) in korb.bruecken.iter().filter(|b| b.luecke.is_some()).filter(lang).take(4).enumerate() {
        let q = b.luecke.unwrap_or_default();
        let ((x, z), y, _) = b.an(0.5 * (q[0] + q[1]));
        let k = dort(&s, grenze, Vec3::new(x as f64, y as f64 + 10.0, z as f64));
        holen(c, &mut s, &format!("über der Lücke {i}"), &k);
    }
    // ---- anywhere
    let mut weit: Vec<f64> = Vec::new();
    for n in 0..if c.quick { 30 } else { 150 } {
        let (x, z) = (-5000.0 + 98_000.0 * wurf(n, 8, 61), -29_000.0 + 58_000.0 * wurf(n, 9, 62));
        let k = dort(&s, grenze, Vec3::new(x, fest(land, x, z) + 5.0 + 900.0 * wurf(n, 10, 63), z));
        weit.extend(holen(c, &mut s, &format!("{x:.0} {z:.0}"), &k));
    }
    weit.sort_by(f64::total_cmp);
    if let (Some(m), Some(e)) = (weit.get(weit.len() / 2), weit.last()) {
        c.note(&format!("irgendwo ({}): meist {m:.1} m neben der Kamera, höchstens {e:.0} m", weit.len()));
    }
    // ---- the nearest place's name
    let o = hat_haus[hat_haus.len() / 2];
    let n = crate::app::spectator::naechster_ort(land, o.x as f64, o.z as f64);
    c.check(n.is_some_and(|n| n.1 == 0.0), || format!("in {}: {n:?}", o.name));
    Ok(())
}

fn tunnel(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let land: Land = g.land.ok_or("kein Land")?;
    let mut s = crate::t_land_boden::spiel(g, &[])?;
    let grenze = s.orte.grenze;
    let korb = g.land_korb.clone().ok_or("kein Verzeichnis")?;
    let (mut durch, mut jenseits) = (0, 0);
    for (nr, t) in korb.tunnel.iter().enumerate().filter(|(_, t)| t.anfang && t.ende && t.linie.len() > 5) {
        // ---- from 60 m before its mouth along its middle, out of the other one
        let p = |i: usize| Vec3::new(t.linie[i].0 .0 as f64, t.linie[i].1 as f64 + 2.0, t.linie[i].0 .1 as f64);
        let n = t.linie.len();
        let vor = (p(0) - p(1)).normalize_or_zero();
        let nach = (p(n - 1) - p(n - 2)).normalize_or_zero();
        // (a road that leaves the land goes on behind its edge, for the picture from above only: nobody gets there)
        let innen = |q: Vec3| im_land(q.x, q.z, LANDRAND + 5.0);
        if !(0..n).all(|i| innen(p(i))) || !innen(p(0) + vor * 20.0) || !innen(p(n - 1) + nach * 25.0) {
            jenseits += 1;
            continue;
        }
        let mut ziele: Vec<Vec3> = (0..n).map(p).collect();
        ziele.push(p(n - 1) + nach * 25.0);
        let mut k = dort(&s, grenze, p(0) + vor * 20.0);
        k.stufe = 11;
        let (mut z, mut oben, mut wo, mut drin) = (0, 0.0f64, Vec3::ZERO, 0);
        for _ in 0..60 * 240 {
            let d = ziele[z] - k.ort;
            if sqrt(d.x * d.x + d.z * d.z) < 3.0 {
                z += 1;
                if z == ziele.len() {
                    break;
                }
                continue;
            }
            k.gier = atan2(-d.x, -d.z);
            k.nick = atan2(d.y, sqrt(d.x * d.x + d.z * d.z));
            k.schritt(&s, &Steuern { vor: 1.0, ..Steuern::default() }, DT);
            if z > 0 && z < n {
                // (over the floor where it is, not where it goes: a steep one lies much higher ten metres on)
                let h = land.0.im_tunnel(k.ort.x as f32, k.ort.z as f32).map_or(0.0, |q| (k.ort.y - q.0 as f64 - 2.0).abs());
                if h > oben {
                    (oben, wo) = (h, k.ort);
                }
                drin += usize::from(g.unter_tage(k.ort));
            }
        }
        c.check(z == ziele.len(), || format!("Tunnel {nr}: sie bleibt vor Punkt {z} von {} hängen ({:?})", ziele.len(), k.ort));
        c.check(oben < 5.0, || format!("Tunnel {nr}: {oben:.1} m neben seiner Höhe bei {wo:?}, Boden {:?}, Berg {:.1}, trifft {:?}, Strasse {}, {:?}", land.0.im_tunnel(wo.x as f32, wo.z as f32), g.hoehe(wo.x, wo.z), t.trifft, t.strasse, t.klasse));
        durch += usize::from(drin > 30);
        // ---- in its middle against its walls, its ceiling, its floor
        if t.linie.windows(2).map(|w| landstrich::lot(w[0].0 .0, w[0].0 .1, w[1].0 .0, w[1].0 .1, w[1].0 .0, w[1].0 .1)[0]).sum::<f32>() > 0.0 && g.unter_tage(p(n / 2)) {
            for (e, wie) in [(Steuern { rechts: 1.0, ..Steuern::default() }, "rechts"), (Steuern { rechts: -1.0, vor: 0.3, ..Steuern::default() }, "links"), (Steuern { hoch: 1.0, ..Steuern::default() }, "oben"), (Steuern { hoch: -1.0, ..Steuern::default() }, "unten")] {
                let mut k = dort(&s, grenze, p(n / 2));
                let d = p(n / 2 + 1) - p(n / 2);
                k.gier = atan2(-d.x, -d.z);
                for _ in 0..180 {
                    k.schritt(&s, &e, DT);
                }
                c.check(land.0.im_tunnel(k.ort.x as f32, k.ort.z as f32).is_some_and(|q| k.ort.y > q.0 as f64 + 0.2 && k.ort.y < q.0 as f64 + 7.0) || !g.unter_tage(p(n / 2)), || format!("Tunnel {nr}: nach {wie} durch die Wand ({:?})", k.ort));
            }
            // ---- the player into it
            let mut k = dort(&s, grenze, p(n / 2));
            k.schritt(&s, &Steuern { vor: 1.0, ..Steuern::default() }, DT);
            if let Some(d) = holen(c, &mut s, &format!("im Tunnel {nr}"), &k) {
                let auf = land.0.im_tunnel(s.figur.position.x as f32, s.figur.position.z as f32).is_some_and(|q| (s.figur.position.y - q.0 as f64).abs() < 0.5);
                c.check(d < 8.0 && auf, || format!("im Tunnel {nr}: {d:.1} m daneben, er steht bei {:?}, Boden {:?}, Berg {:.1}", s.figur.position, land.0.im_tunnel(s.figur.position.x as f32, s.figur.position.z as f32), g.hoehe(s.figur.position.x, s.figur.position.z)));
            }
        }
    }
    c.check(durch >= 3, || format!("nur durch {durch} Tunnel geflogen"));
    // (so few that the edge is no way out for a tunnel that shuts the camera in)
    c.check(jenseits <= 6, || format!("{jenseits} Tunnel jenseits des Rands"));
    c.note(&format!("durch {durch} Tunnel, {jenseits} führen über den Rand des Landes hinaus"));
    Ok(())
}

/// (--teil rueckweg) the town drawn as in the window, its cells read in the background: away at its highest speed, back to the start; how long
/// the dark sheet lies there, whether the picture under it is the one from before
fn rueckweg(c: &mut Ctx, _: &Arc<Gelaende>) -> Result<(), String> {
    let Some(w) = crate::welt::ordner().map(|d| crate::welt::Welt::laden(&d)).transpose()? else {
        c.skip("keine gebackene Welt (python apps/game2/tools/welt.py --stadt)");
        return Ok(());
    };
    let welt = Arc::new(w);
    let s = crate::t_fahrten::stadt_spiel(&welt, false)?;
    let sz = Szene::mit_laden(Some(welt.clone()), s.orte.clone(), None, game::Loading::Background)?;
    hin_und_zurueck(c, &s, sz, welt.flugraum(&s.orte), 0)
}

/// (--teil rueckland) the same in the region
fn rueckland(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let Some(w) = crate::welt::ordner().map(|d| crate::welt::Welt::laden(&d)).transpose()? else {
        c.skip("keine gebackene Welt (python apps/game2/tools/welt.py --stadt)");
        return Ok(());
    };
    let s = crate::t_land_boden::spiel(g, &[])?;
    let sz = Szene::munster(Arc::new(w), s.orte.clone(), g.clone())?;
    let grenze = s.orte.grenze;
    hin_und_zurueck(c, &s, sz, grenze, 1)
}

fn hin_und_zurueck(c: &mut Ctx, s: &Spiel, mut sz: Szene, grenze: [f64; 4], land: usize) -> Result<(), String> {
    use crate::app::spectator::{BILDER, FERN, KURZ, LANGE};
    let g = |e: gpu::GpuError| format!("{e}");
    let (w, h) = (1280u32, 720u32);
    let dev = crate::bilder::device()?;
    sz.attach_to(&dev).map_err(|e| format!("{e}: {}", sz.fehler.clone().unwrap_or_default()))?;
    let mut off = crate::bilder::Off::new(&dev, w, h).map_err(g)?;
    let m = crate::szene::Moment::von(s);
    sz.bild.setzen(s, &m, &m, 1.0, Default::default(), &[]);
    let (start, fokus) = (sz.bild.ansicht, s.fernblick());
    let zeit = |t0: u64| (plat::time_us() - t0) as f64 / 1e6;
    // (App2::zuschau_bild's own words for "everything is there")
    let warten = |sz: &mut Szene, off: &mut crate::bilder::Off| -> Result<(u32, f64), String> {
        sz.schnell(true);
        let (t0, mut n) = (plat::time_us(), 0);
        while !(n >= BILDER && zeit(t0) > KURZ && sz.land_wartet() == 0 && sz.geladen(fokus)) {
            if zeit(t0) > 120.0 {
                return Err(String::from("nach 120 s ist nicht alles da"));
            }
            sz.streamen(fokus);
            off.frame(&dev, sz, false).map_err(g)?;
            n += 1;
        }
        sz.schnell(false);
        Ok((n, zeit(t0)))
    };
    let foto = |sz: &mut Szene, off: &mut crate::bilder::Off| -> Result<Vec<u8>, String> {
        sz.scene_mut().ok_or("keine Szene")?.set_temporal_cut();
        for _ in 0..40 {
            off.frame(&dev, sz, false).map_err(g)?;
        }
        off.frame(&dev, sz, true).map_err(g)?.ok_or_else(|| String::from("kein Bild"))
    };
    let (n, t) = warten(&mut sz, &mut off)?;
    c.note(&format!("am Anfang alles da nach {n} Bildern, {t:.1} s"));
    let vorher = foto(&mut sz, &mut off)?;
    let wo = crate::arg("--bilder-nach");
    if let Some(d) = &wo {
        crate::bilder::speichern(d, "rueck_vorher", &vorher, w, h);
    }
    for runde in 0..3 {
        // ---- up, then along at the highest speed, each time another way
        let mut k = Kamera::neu(s, &start, grenze);
        k.stufe = k.raum.hoechste();
        let (t0, mut alt) = (plat::time_us(), 0.0);
        while zeit(t0) < 8.0 {
            let jetzt = zeit(t0);
            let e = Steuern { hoch: f64::from(jetzt < 1.0), vor: f64::from(jetzt >= 1.0), dreh: [if alt == 0.0 { 2.1 * runde as f64 } else { 0.0 }, 0.0], ..Steuern::default() };
            k.schritt(s, &e, (jetzt - alt).max(1e-4));
            alt = jetzt;
            sz.bild.ansicht = k.ansicht();
            sz.streamen(k.ort);
            off.frame(&dev, &mut sz, false).map_err(g)?;
        }
        let weit = (k.ort - start.eye).length();
        c.check(weit > FERN[land], || format!("Runde {runde}: nur {weit:.0} m weit weg"));
        // ---- back
        sz.bild.ansicht = start;
        let (n, t) = warten(&mut sz, &mut off)?;
        let nachher = foto(&mut sz, &mut off)?;
        let (_, n24, mittel, _) = crate::ansichten::unterschied(&vorher, &nachher);
        let anders = 100.0 * n24 as f64 / (w * h) as f64;
        c.note(&format!("Runde {runde}: aus {weit:.0} m zurück, alles da nach {n} Bildern, {t:.2} s; {anders:.3} % der Pixel anders, im Mittel {mittel:.2}"));
        if let Some(d) = &wo {
            crate::bilder::speichern(d, &format!("rueck_nachher{runde}"), &nachher, w, h);
        }
        c.check(t < LANGE, || format!("Runde {runde}: das Blatt läge {t:.1} s da"));
        c.check(anders < 0.5, || format!("Runde {runde}: {anders:.2} % des Bildes am Start sind anders als vorher"));
    }
    Ok(())
}
