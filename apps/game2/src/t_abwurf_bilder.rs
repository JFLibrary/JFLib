// t_abwurf_bilder -- (Munster) loads dropped by parachute in pictures: game2 --munster-bilder DIR --nur abwurf..
//
//   stellen     puts a transport into the air with vehicles tied down in it, or the player into what it dropped (the window scripts: app.rs,
//               `cmd 28 N`)
//   bilder      the pictures without the window: the level ramp, the way out, the small canopy, the big ones as they open, the way down, the
//               landing, the cloth on the ground; what is left of each kind of transport (--nur wrack_a400m)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::bauart::Art;
use game2_core::fallschirm::{Abwurf, Phase, Wer};
use game2_core::ladung::{Gabelstand, Halt, SORTEN};
use game2_core::panzer::{Ende, Untergang};
use game2_core::spiel::{Eingabe, Modus, Spiel};
use physics::{Iso, Vec3};

use crate::bilder::{aufloesung, Studio};
use crate::out;
use crate::szene::Wetter;
use crate::t_abwurf::{auf, beladen, halten, reise};
use crate::t_jet_bilder::{setzen, zeit, Foto};
use crate::t_ladung::{arm, hub, strecke, wo};
use crate::t_lasten::{hinein, turm};

/// over the heath on its way north, 300 m high: 0 three vehicles in it, 1 the heaviest it carries; 2 the player sits in what came down last;
/// 3 the C-5 with pallets and a car; 4 the player in the forklift, its tines in the pallet that came down last
pub fn stellen(s: &mut Spiel, wie: usize) -> Result<(), String> {
    if wie == 2 {
        let k = s.gefecht.as_ref().and_then(|g| g.schirme.abwuerfe.iter().rev().find(|a| a.phase == Phase::Liegt)).map(|a| a.wer);
        let Some(Wer::Fahrzeug(k)) = k else { return Err(String::from("nichts ist unten")) };
        s.modus = Modus::ZuFuss;
        s.benutzen(&format!("panzer:{k}"));
        return Ok(());
    }
    if wie == 3 {
        return c5(s, 300.0).map(|_| ());
    }
    if wie == 4 {
        return an_die_palette(s).map(|_| ());
    }
    let was: &[Art] = if wie == 0 { &[Art::Bmp3, Art::Hmmwv, Art::Jeep] } else { &[Art::Boxer] };
    hin(s, was, 300.0).map(|_| ())
}

fn hin(s: &mut Spiel, was: &[Art], hoch: f64) -> Result<(usize, Vec<usize>), String> {
    let o = Vec3::new(-330.0, 0.0, 900.0);
    let boden = s.karte.as_ref().map_or(0.0, |k| k.gelaende.hoehe(o.x, 100.0));
    beladen(s, Art::A400M, was, Vec3::new(o.x, boden + hoch, o.z), reise(Art::A400M))
}

/// the C-5 on its way: a stack on a wooden pallet, two aluminium pallets beside one another, a car
/// (it begins further south than the others: long is the way aft through its hold) -> its number, the stack's lowest
fn c5(s: &mut Spiel, hoch: f64) -> Result<(usize, usize), String> {
    // (what is still in it from the last time goes home)
    if s.gefecht.as_ref().is_some_and(|g| g.ladung.stuecke.iter().any(|x| matches!(x.halt, Halt::Flugzeug { .. }))) {
        s.tick(&Eingabe { zuruecksetzen: true, ..Eingabe::default() });
    }
    let o = Vec3::new(-330.0, 0.0, 1900.0);
    let boden = s.karte.as_ref().map_or(0.0, |k| k.gelaende.hoehe(o.x, 100.0));
    let (k, _) = beladen(s, Art::C5, &[Art::Jeep], Vec3::new(o.x, boden + hoch, o.z), reise(Art::C5))?;
    let heck = s.gefecht.as_ref().and_then(|g| g.panzer[k].laderaum()).ok_or("kein Laderaum")?.heck;
    let v = turm(s, 0.0, heck + 2.0, &[("ladung_palette", 0.0, 0.0, 0.0), ("ladung_kiste_gross", 0.0, 0.03, 0.04), ("ladung_kiste_klein", 0.12, 0.0, 0.5)])?;
    for x in [-1.45, 1.45] {
        hinein(s, "ladung_luftpalette", Vec3::new(x, 0.0, heck + 4.6), 0.0)?;
    }
    // (its thrust where it keeps the speed one drops at, whoever takes over)
    for _ in 0..60 * 6 {
        let vor = halten(s, reise(Art::C5));
        s.tick(&Eingabe { vor, ..Eingabe::default() });
    }
    Ok((k, v[0]))
}

/// the forklift, the player in it, drives up to the pallet that came down last until its tines are under it -> which, the way from it to him
fn an_die_palette(s: &mut Spiel) -> Result<(usize, Vec3), String> {
    let g = s.gefecht.as_ref().ok_or("kein Gefecht")?;
    let n = g.schirme.abwuerfe.iter().rev().find_map(|a| match a.wer { Wer::Stueck(n) if a.phase == Phase::Liegt => Some(n as usize), _ => None }).ok_or("keine Palette ist unten")?;
    let k = g.panzer.iter().position(|p| p.bau.art == Art::Stapler && !p.zerstoert()).ok_or("kein Stapler")?;
    let i = wo(s, n);
    let d = i.rot.rotate(Vec3::Z);
    let d = Vec3::new(d.x, 0.0, d.z).normalize_or_zero();
    let mut o = i.pos + d * 7.0;
    o.y = s.karte.as_ref().map_or(o.y, |k| k.gelaende.hoehe(o.x, o.z)) + 0.05;
    if let Some(g) = s.gefecht.as_mut() {
        g.umsetzen(&mut s.sim, k, o, physics::math::atan2(d.x, d.z));
    }
    s.modus = Modus::ZuFuss;
    s.benutzen(&format!("panzer:{k}"));
    crate::t_panzer::lauf(s, 60, &Eingabe::default());
    // (the heath is not level: right before it the forks to the pocket's height, then to its middle)
    let tief = SORTEN[g_sorte(s, n)].halb.z;
    let hin = |t: f64| [i.pos.x + d.x * t, i.pos.z + d.z * t];
    strecke(s, hin(7.0), hin(4.6 + tief), 0.8);
    arm(s, 0, -1.0, |_| false);
    let fehlt = |s: &Spiel| s.gefecht.as_ref().and_then(|g| g.gabelstand(&s.sim)).map_or((0.0, 0.0), |x| if let Gabelstand::Vor { hoch, seite, .. } = x { (hoch, seite) } else { (0.0, 0.0) });
    arm(s, 0, 1.0, |s| fehlt(s).0 <= 0.0);
    s.tick(&Eingabe { arbeit: true, ..Eingabe::default() });
    for _ in 0..120 {
        let q = fehlt(s).1;
        if q.abs() < 0.004 {
            break;
        }
        s.tick(&Eingabe { seite: -q.signum(), ..Eingabe::default() });
    }
    s.tick(&Eingabe { arbeit: true, ..Eingabe::default() });
    strecke(s, hin(7.0), hin(2.75 + tief), 0.8);
    Ok((n, d))
}

fn g_sorte(s: &Spiel, n: usize) -> usize {
    s.gefecht.as_ref().map_or(0, |g| g.ladung.stuecke[n].sorte)
}

pub fn bilder(dir: &str) -> Option<i32> {
    let nur: Vec<String> = crate::arg("--nur")?.split(',').map(String::from).collect();
    if !nur.iter().all(|n| n.starts_with("abwurf") || n.starts_with("wrack_")) {
        return None;
    }
    Some(match lauf(dir.trim_end_matches(['/', '\\']), &nur) {
        Ok(n) => i32::from(n > 0),
        Err(e) => {
            out(&format!("game2 --munster-bilder: {e}\n"));
            1
        }
    })
}

/// the last one released
fn letzter(s: &Spiel) -> Option<&Abwurf> {
    s.gefecht.as_ref()?.schirme.abwuerfe.last()
}

/// tick by tick until it is so (or a minute and a half has gone)
fn bis(st: &mut Studio, f: impl Fn(&Abwurf) -> bool) -> Result<Iso, String> {
    for _ in 0..60 * 90 {
        let art = st.s.panzer().map_or(Art::A400M, |p| p.bau.art);
        let e = Eingabe { vor: halten(&st.s, reise(art)), ..Eingabe::default() };
        // (drawn only where it leaves something in the picture: the dust as it comes down)
        if letzter(&st.s).is_some_and(|a| a.phase == Phase::SetztAuf || a.phase == Phase::Liegt && a.zeit < 1.3) {
            st.tick(&e, zeit())?;
        } else {
            st.s.tick(&e);
        }
        if let Some(a) = letzter(&st.s).filter(|a| f(a)) {
            return Ok(a.lage);
        }
    }
    Err(String::from("so weit kommt es nicht"))
}

fn lauf(dir: &str, nur: &[String]) -> Result<u32, String> {
    let (w, h) = aufloesung();
    let mut st = Studio::munster(w, h)?;
    st.sz.bild.wetter = crate::arg("--wetter").and_then(|s| Wetter::aus(&s)).unwrap_or(Wetter::Klar);
    let mut f = Foto { dir, nur: Some(nur), w, h, fehler: 0 };
    for (name, was) in [("abwurf_wolf", &[Art::Jeep][..]), ("abwurf_boxer", &[Art::Boxer]), ("abwurf_drei", &[Art::Bmp3, Art::Hmmwv, Art::Jeep])] {
        if !f.will(name) {
            continue;
        }
        let n = |x: &str| format!("{name}_{x}");
        let (k, _) = hin(&mut st.s, was, 300.0)?;
        if !auf(&mut st.s) {
            return Err(String::from("die Rampe geht nicht auf"));
        }
        st.tick(&Eingabe { platz: Some(2), ..Eingabe::default() }, zeit())?;
        let t = st.s.gefecht.as_ref().map_or(Iso::IDENTITY, |g| g.panzer[k].lage(&st.s.sim));
        let a = |x: f64, y: f64, z: f64| t.transform_point(Vec3::new(x, y, z));
        f.von(&mut st, &n("1_rampe"), a(5.5, 5.0, -27.0), a(0.0, 3.0, -8.0), 42.0)?;
        f.von(&mut st, &n("1_innen"), a(1.2, 3.6, -15.5), a(0.0, 2.4, 0.0), 60.0)?;
        // ---- it goes
        for i in 0..was.len() * 62 {
            let vor = halten(&st.s, reise(Art::A400M));
            st.s.tick(&Eingabe { vor, feuer: i == 0, halten: true, ..Eingabe::default() });
        }
        let von = |f: &mut Foto, st: &mut Studio, x: &str, l: Iso, auge: Vec3, ziel: Vec3, fov: f64| f.von(st, &n(x), l.pos + auge, l.pos + ziel, fov);
        if was.len() == 1 {
            // (over the ramp's hinge, seen from behind the ramp)
            for _ in 0..60 * 8 {
                let vor = halten(&st.s, reise(Art::A400M));
                st.s.tick(&Eingabe { vor, ..Eingabe::default() });
                let t = st.s.gefecht.as_ref().map_or(Iso::IDENTITY, |g| g.panzer[k].lage(&st.s.sim));
                if letzter(&st.s).is_some_and(|a| a.phase != Phase::Rollt || t.inverse_transform_point(a.lage.pos).z < -7.0) {
                    f.von(&mut st, &n("2_rollt"), t.transform_point(Vec3::new(2.6, 3.4, -20.0)), t.transform_point(Vec3::new(-0.4, 2.2, -6.0)), 62.0)?;
                    break;
                }
            }
            let l = bis(&mut st, |a| a.phase == Phase::Faellt && a.frei > 0.15)?;
            von(&mut f, &mut st, "3_frei", l, Vec3::new(24.0, -3.0, 16.0), Vec3::new(0.0, 2.0, 5.0), 62.0)?;
            let l = bis(&mut st, |a| a.frei > 1.0)?;
            von(&mut f, &mut st, "4_heraus", l, Vec3::new(38.0, 4.0, 22.0), Vec3::new(0.0, 6.0, 12.0), 66.0)?;
            let l = bis(&mut st, |a| a.frei > 2.4)?;
            von(&mut f, &mut st, "5_oeffnet", l, Vec3::new(52.0, 2.0, 26.0), Vec3::new(0.0, 14.0, 12.0), 66.0)?;
            let l = bis(&mut st, |a| a.frei > 4.0)?;
            von(&mut f, &mut st, "6_voll", l, Vec3::new(56.0, -2.0, 26.0), Vec3::new(0.0, 18.0, 6.0), 66.0)?;
            let l = bis(&mut st, |a| a.frei > 12.0)?;
            von(&mut f, &mut st, "7_haengt", l, Vec3::new(50.0, 8.0, 40.0), Vec3::new(0.0, 17.0, 0.0), 58.0)?;
            von(&mut f, &mut st, "7_last", l, Vec3::new(9.0, 2.5, 8.0), Vec3::new(0.0, 1.0, 0.0), 52.0)?;
            von(&mut f, &mut st, "7_von_unten", l, Vec3::new(8.0, -9.0, 9.0), Vec3::new(0.0, 14.0, 0.0), 80.0)?;
            let l = bis(&mut st, |a| a.phase == Phase::SetztAuf && a.polster < 0.6)?;
            von(&mut f, &mut st, "8_setzt_auf", l, Vec3::new(9.0, 1.6, 8.0), Vec3::new(0.0, 0.8, 0.0), 55.0)?;
            for (x, t) in [("9_sinkt_1", 0.5), ("9_sinkt_2", 2.4), ("9_sinkt_3", 4.0)] {
                let l = bis(&mut st, |a| a.phase == Phase::Liegt && a.zeit > t)?;
                von(&mut f, &mut st, x, l, Vec3::new(24.0, 5.0, 31.0), Vec3::new(0.0, 8.0, 0.0), 66.0)?;
            }
            let l = bis(&mut st, |a| a.phase == Phase::Liegt && a.zeit > 8.0)?;
            von(&mut f, &mut st, "9_liegt", l, Vec3::new(26.0, 13.0, 26.0), Vec3::new(0.0, 0.0, 0.0), 60.0)?;
            von(&mut f, &mut st, "9_liegt_nah", l, Vec3::new(7.0, 2.2, 8.0), Vec3::new(0.0, 0.8, 0.0), 58.0)?;
        } else {
            let l = bis(&mut st, |a| a.frei > 3.6)?;
            von(&mut f, &mut st, "1_hinaus", l, Vec3::new(95.0, 20.0, -20.0), Vec3::new(0.0, 5.0, -10.0), 60.0)?;
            let l = bis(&mut st, |a| a.frei > 14.0)?;
            von(&mut f, &mut st, "2_haengen", l, Vec3::new(75.0, 5.0, -75.0), Vec3::new(0.0, 14.0, -10.0), 58.0)?;
        }
    }
    palette(&mut st, &mut f)?;
    // ---- what is left of a transport, where it stands on the airfield: wrack_a400m, ..
    for art in Art::ALLE.into_iter().filter(|a| a.laderaum().is_some() && a.jet().is_some()) {
        let name = format!("wrack_{}", art.datei());
        if !f.will(&name) {
            continue;
        }
        for (ende, n) in [(Ende::Beschaedigt, "beschaedigt"), (Ende::Ausgebrannt, "ausgebrannt")] {
            let Some(g) = st.s.gefecht.as_mut() else { break };
            let Some(k) = g.panzer.iter().position(|p| p.bau.art == art) else { break };
            g.panzer[k].schaden.ende = Some(Untergang { ende, seit: 0.0, knall: false, wrack: true, turm_ab: None, stuerzt: false });
            let l = g.panzer[k].lage(&st.s.sim);
            for _ in 0..30 {
                st.tick(&Eingabe::default(), zeit())?;
            }
            let a = |x: f64, y: f64, z: f64| l.transform_point(Vec3::new(x, y, z));
            f.von(&mut st, &format!("{name}_{n}_vorn"), a(26.0, 7.0, 34.0), a(0.0, 3.0, 0.0), 52.0)?;
            f.von(&mut st, &format!("{name}_{n}_hinten"), a(27.0, 9.0, -33.0), a(0.0, 3.0, -5.0), 56.0)?;
            f.von(&mut st, &format!("{name}_{n}_nah"), a(9.0, 2.2, 12.0), a(0.0, 3.0, 2.0), 60.0)?;
        }
    }
    Ok(f.fehler)
}

/// pallets out of the C-5: --nur abwurf_palette (its way down, the forklift at it), abwurf_c5 (the row), abwurf_tief (too low), abwurf_neben (the
/// three transports beside one another on their airfield)
fn palette(st: &mut Studio, f: &mut Foto) -> Result<(), String> {
    let von = |f: &mut Foto, st: &mut Studio, x: &str, l: Iso, auge: Vec3, ziel: Vec3, fov: f64| f.von(st, x, l.pos + auge, l.pos + ziel, fov);
    if f.will("abwurf_neben") {
        let y = game2_core::flugplatz::PLATZ_Y;
        // (beside the C-5, their noses in one line with its own)
        let finde = |s: &Spiel, a: Art| s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art == a));
        let [cx, cz, _] = game2_core::flugplatz::SCHWER_STAND;
        let nase = |s: &Spiel, k: usize| s.gefecht.as_ref().map_or(0.0, |g| g.panzer[k].bau.mitte.z + g.panzer[k].bau.halb.z);
        let vorn = finde(&st.s, Art::C5).map_or(0.0, |k| nase(&st.s, k));
        for (art, x) in [(Art::A400M, -60.0), (Art::C160, -104.0), (Art::Pegasus, -142.0), (Art::Eurofighter, -166.0)] {
            if let Some(k) = finde(&st.s, art) {
                let n = nase(&st.s, k);
                setzen(&mut st.s, k, Vec3::new(cx + x, y + 0.03, cz - vorn + n), [0.0; 3], 0.0);
            }
        }
        for _ in 0..90 {
            st.tick(&Eingabe::default(), zeit())?;
        }
        f.von(st, "abwurf_neben_1", Vec3::new(cx - 40.0, y + 34.0, cz - 115.0), Vec3::new(cx - 68.0, y + 4.0, cz + 5.0), 74.0)?;
        f.von(st, "abwurf_neben_2", Vec3::new(cx + 18.0, y + 3.0, cz - 82.0), Vec3::new(cx - 48.0, y + 7.0, cz), 72.0)?;
        f.von(st, "abwurf_neben_3", Vec3::new(cx - 66.0, y + 130.0, cz + 6.0), Vec3::new(cx - 66.0, y, cz + 4.9), 70.0)?;
    }
    for (name, hoch) in [("abwurf_palette", 300.0), ("abwurf_tief", 70.0)] {
        if !f.will(name) {
            continue;
        }
        let n = |x: &str| format!("{name}_{x}");
        let (k, unten) = c5(&mut st.s, hoch)?;
        if !auf(&mut st.s) {
            return Err(format!("die Rampe der C-5 geht nicht auf: {:?}, {:?}", st.s.meldung.as_ref().map(|m| m.text.clone()), st.s.panzer().and_then(|p| p.flug.as_ref()).map(|f| f.ueber)));
        }
        st.tick(&Eingabe { platz: Some(2), ..Eingabe::default() }, zeit())?;
        let t = st.s.gefecht.as_ref().map_or(Iso::IDENTITY, |g| g.panzer[k].lage(&st.s.sim));
        let a = |x: f64, y: f64, z: f64| t.transform_point(Vec3::new(x, y, z));
        if hoch > 100.0 {
            f.von(st, &n("1_heck"), a(16.0, 6.0, -54.0), a(0.0, 5.5, -16.0), 46.0)?;
            f.von(st, &n("1_seite"), a(72.0, 14.0, -52.0), a(0.0, 6.0, -8.0), 60.0)?;
            f.von(st, &n("1_innen"), a(1.7, 5.4, -24.0), a(-0.2, 3.4, -10.0), 64.0)?;
        }
        st.s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
        if hoch > 100.0 {
            for _ in 0..60 * 8 {
                let vor = halten(&st.s, reise(Art::C5));
                st.s.tick(&Eingabe { vor, ..Eingabe::default() });
                let t = st.s.gefecht.as_ref().map_or(Iso::IDENTITY, |g| g.panzer[k].lage(&st.s.sim));
                if letzter(&st.s).is_some_and(|a| t.inverse_transform_point(a.lage.pos).z < -19.0) {
                    f.von(st, &n("2_rollt"), t.transform_point(Vec3::new(2.3, 5.0, -26.5)), t.transform_point(Vec3::new(-0.3, 3.4, -17.0)), 66.0)?;
                    break;
                }
            }
            let l = bis(st, |a| a.phase == Phase::Faellt && a.frei > 0.35)?;
            von(f, st, &n("3_frei"), l, Vec3::new(20.0, 1.0, 24.0), Vec3::new(0.0, 3.0, -9.0), 66.0)?;
            let l = bis(st, |a| a.frei > 12.0)?;
            von(f, st, &n("4_haengt"), l, Vec3::new(17.0, 5.0, 14.0), Vec3::new(0.0, 7.0, 0.0), 62.0)?;
            von(f, st, &n("4_last"), l, Vec3::new(4.2, 1.6, 3.6), Vec3::new(0.0, 0.5, 0.0), 50.0)?;
        }
        let l = bis(st, |a| a.phase == Phase::Liegt && a.zeit > 1.6)?;
        von(f, st, &n("5_unten"), l, Vec3::new(9.0, 2.6, 8.0), Vec3::new(0.0, 1.0, 0.0), 60.0)?;
        let l = bis(st, |a| a.phase == Phase::Liegt && a.zeit > 8.0)?;
        von(f, st, &n("6_steht"), l, Vec3::new(3.8, 1.7, 3.4), Vec3::new(0.0, 0.4, 0.0), 54.0)?;
        if hoch < 100.0 {
            continue;
        }
        // ---- the forklift fetches it
        let (_, d) = an_die_palette(&mut st.s)?;
        let i = wo(&st.s, unten);
        arm(&mut st.s, 0, 1.0, |s| hub(s) > 0.8 || matches!(s.gefecht.as_ref().map(|g| g.ladung.stuecke[unten].halt), Some(Halt::Gabel { .. })) && wo(s, unten).pos.y > i.pos.y + 0.7);
        for _ in 0..30 {
            st.tick(&Eingabe::default(), zeit())?;
        }
        let q = Vec3::new(d.z, 0.0, -d.x);
        von(f, st, &n("7_stapler"), i, q * 6.5 + d * -1.5 + Vec3::new(0.0, 2.2, 0.0), d * 2.4 + Vec3::new(0.0, 1.2, 0.0), 56.0)?;
    }
    if f.will("abwurf_c5") {
        let (k, _) = c5(&mut st.s, 300.0)?;
        if !auf(&mut st.s) {
            return Err(format!("die Rampe der C-5 geht nicht auf: {:?}, {:?}", st.s.meldung.as_ref().map(|m| m.text.clone()), st.s.panzer().and_then(|p| p.flug.as_ref()).map(|f| f.ueber)));
        }
        for i in 0..60 * 4 + 20 {
            let vor = halten(&st.s, reise(Art::C5));
            st.s.tick(&Eingabe { vor, feuer: i == 0, halten: true, ..Eingabe::default() });
        }
        let l = bis(st, |a| a.frei > 2.2)?;
        von(f, st, "abwurf_c5_1_hinaus", l, Vec3::new(95.0, 8.0, 40.0), Vec3::new(0.0, 6.0, -42.0), 62.0)?;
        let l = bis(st, |a| a.frei > 10.0)?;
        von(f, st, "abwurf_c5_2_haengen", l, Vec3::new(80.0, 4.0, -40.0), Vec3::new(0.0, 10.0, 30.0), 60.0)?;
        let _ = k;
    }
    Ok(())
}
