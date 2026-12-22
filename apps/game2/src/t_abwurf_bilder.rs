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
use game2_core::fallschirm::{Abwurf, Phase};
use game2_core::panzer::{Ende, Untergang};
use game2_core::spiel::{Eingabe, Modus, Spiel};
use physics::{Iso, Vec3};

use crate::bilder::{aufloesung, Studio};
use crate::out;
use crate::szene::Wetter;
use crate::t_abwurf::{auf, beladen, halten, reise};
use crate::t_jet_bilder::{zeit, Foto};

/// over the heath on its way north, 300 m high: 0 three vehicles in it, 1 the heaviest it carries; 2 the player sits in what came down last
pub fn stellen(s: &mut Spiel, wie: usize) -> Result<(), String> {
    if wie == 2 {
        let k = s.gefecht.as_ref().and_then(|g| g.schirme.abwuerfe.iter().rev().find(|a| a.phase == Phase::Liegt)).map(|a| a.wer);
        let Some(game2_core::fallschirm::Wer::Fahrzeug(k)) = k else { return Err(String::from("nichts ist unten")) };
        s.modus = Modus::ZuFuss;
        s.benutzen(&format!("panzer:{k}"));
        return Ok(());
    }
    let was: &[Art] = if wie == 0 { &[Art::Bmp3, Art::Hmmwv, Art::Jeep] } else { &[Art::Boxer] };
    hin(s, was, 300.0).map(|_| ())
}

fn hin(s: &mut Spiel, was: &[Art], hoch: f64) -> Result<(usize, Vec<usize>), String> {
    let o = Vec3::new(-330.0, 0.0, 900.0);
    let boden = s.karte.as_ref().map_or(0.0, |k| k.gelaende.hoehe(o.x, 100.0));
    beladen(s, Art::A400M, was, Vec3::new(o.x, boden + hoch, o.z), reise(Art::A400M))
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
        let e = Eingabe { vor: halten(&st.s, reise(Art::A400M)), ..Eingabe::default() };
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
