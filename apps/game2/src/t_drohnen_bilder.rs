// t_drohnen_bilder -- (Munster) the small drones and their boxes in pictures: game2 --munster-bilder DIR --nur kiste..,drohne..
//
//   stellen   the player before the shelf, on the free yard, behind a lorry, before a drone on the airfield (the window scripts: app.rs, `cmd 140 N`)
//   bilder    kiste_regal    the shelf with its eight boxes
//             kiste_hand_ART    the box in the soldier's hands from outside, over his shoulder (_schulter), with his own eyes (_ich), kneeling (_kniet)
//             kiste_platz_ART   the drone set up, its open box beside it
//             kiste_stapel, kiste_lkw    a stack on the ground, eight of them on a lorry
//             drohne_NAME       each of them (its model's name) on its stand, in the air from near by (_luft), what its camera shows (_kamera)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::bauart::Art;
use game2_core::drohnenflug::{self, Platzart, Zustand};
use game2_core::drohnenkiste::{ARTEN, AUFBAU, REGAL};
use game2_core::munster::LAGER_Y;
use game2_core::spiel::{Eingabe, Modus, Spiel, DT};
use physics::Vec3;

use crate::bilder::{aufloesung, Studio};
use crate::out;
use crate::szene::Wetter;
use crate::t_drohnenkisten::{hin, kiste, nimm};
use crate::t_jet_bilder::{zeit, Foto};

/// a free piece of the yard
const HOF: [f64; 2] = [0.0, 790.0];

/// 0 before the shelf (the Puma's box before him), 1 on the free yard, 2 behind the first lorry that takes boxes; on the airfield before the stand
/// of the Mavic (3), the Orlan (4), the FPV drone (5); 6 turns to the open box beside a drone he set up; before the Lancet's stand (7)
pub fn stellen(s: &mut Spiel, wie: usize) -> Result<(), String> {
    s.modus = Modus::ZuFuss;
    match wie {
        0 => {
            hin(s, REGAL[0] + 0.92, REGAL[1] + 1.55, 0.0);
            // (down the shelf until he looks at the Puma's box)
            for k in 0..40 {
                s.kamera.pitch = 0.35 - 0.03 * k as f64;
                s.kamera_setzen();
                crate::t_pegasus_bilder::lauf(s, 2);
                if s.hinweis.as_ref().is_some_and(|h| h.text == "RQ-20 Puma aufheben") {
                    return Ok(());
                }
            }
            return Err(String::from("vor dem Regal kein Hinweis auf die Kiste der Puma"));
        }
        1 => hin(s, HOF[0], HOF[1], 0.4),
        3..=5 => {
            // (the noses look to the west: he stands beside it, to the north; the smallest drone needs the view lower and the shoulder
            // off its middle: the ray goes through the pivot 0.45 m to his right)
            let bau = ["drohne_mavic", "drohne", "drohne_fpv"][wie - 3];
            let o = stand(s, bau).ok_or("die Drohne steht nirgends")?;
            let (seite, nick) = if wie == 5 { (0.2, -0.5) } else { (0.0, -0.35) };
            hin(s, o.x + seite, o.z - 1.9, core::f64::consts::PI);
            s.kamera.pitch = nick;
        }
        7 => {
            // (the Lancet-3 on its stand)
            let o = stand(s, "drohne_lancet").ok_or("die Drohne steht nirgends")?;
            hin(s, o.x, o.z - 1.9, core::f64::consts::PI);
            s.kamera.pitch = -0.35;
        }
        6 => {
            // (from where he set it up he turns to the open box beside the drone)
            let gier = s.kamera.yaw;
            for k in 0..220 {
                (s.kamera.yaw, s.kamera.pitch) = (gier + 0.12 * ((k % 20) as f64 - 10.0), -0.1 - 0.06 * (k / 20) as f64);
                s.kamera_setzen();
                crate::t_pegasus_bilder::lauf(s, 1);
                if s.hinweis.as_ref().is_some_and(|h| h.text == "Drohne einpacken") {
                    return Ok(());
                }
            }
            return Err(String::from("neben der Drohne kein Hinweis zum Einpacken"));
        }
        _ => {
            let h = heck(s, Art::ManSv).ok_or("kein Lkw nimmt Kisten")?;
            hin(s, h.x, h.z, 0.0);
        }
    }
    Ok(())
}

fn stand(s: &Spiel, bau: &str) -> Option<Vec3> {
    s.drohnen.geraete.iter().find(|g| g.art().bau == bau && matches!(g.platz, Platzart::Fest(_))).map(|g| g.stand.pos)
}

/// a step behind the bed of a lorry
fn heck(s: &Spiel, art: Art) -> Option<Vec3> {
    let g = s.gefecht.as_ref()?;
    let p = g.panzer.iter().find(|p| p.bau.art == art)?;
    let f = p.bau.ladeflaeche?;
    Some(p.lage(&s.sim).transform_point(Vec3::new(0.0, 0.0, f.von - 0.9)))
}

pub fn bilder(dir: &str) -> Option<i32> {
    let nur: Vec<String> = crate::arg("--nur")?.split(',').map(String::from).collect();
    if !nur.iter().all(|n| n.starts_with("kiste") || n.starts_with("drohne")) {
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

fn ticks(st: &mut Studio, n: usize, e: &Eingabe) -> Result<(), String> {
    (0..n).try_for_each(|_| st.tick(e, zeit()).map(|_| ()))
}

fn lauf(dir: &str, nur: &[String]) -> Result<u32, String> {
    let (w, h) = aufloesung();
    let mut st = Studio::munster(w, h)?;
    st.sz.bild.wetter = crate::arg("--wetter").and_then(|s| Wetter::aus(&s)).unwrap_or(Wetter::Klar);
    let mut f = Foto { dir, nur: Some(nur), w, h, fehler: 0 };
    let nichts = Eingabe::default();
    let hof = Vec3::new(HOF[0], LAGER_Y, HOF[1]);
    if f.will("kiste_regal") {
        hin(&mut st.s, REGAL[0] + 8.0, REGAL[1] + 6.0, 0.6);
        ticks(&mut st, 40, &nichts)?;
        let r = Vec3::new(REGAL[0], LAGER_Y, REGAL[1]);
        f.von(&mut st, "kiste_regal", r + Vec3::new(1.4, 1.7, 5.2), r + Vec3::new(0.0, 1.0, 0.0), 52.0)?;
        f.von(&mut st, "kiste_regal_hof", r + Vec3::new(9.0, 3.2, 15.0), r + Vec3::new(5.0, 1.0, 0.0), 56.0)?;
    }
    for a in &ARTEN {
        let (hand, platz) = (format!("kiste_hand_{}", a.art), format!("kiste_platz_{}", a.art));
        if !f.will(&hand) && !f.will(&platz) {
            continue;
        }
        let n = kiste(&st.s, a.art);
        hin(&mut st.s, HOF[0], HOF[1], 0.0);
        if !nimm(&mut st.s, n) {
            return Err(format!("{} nicht genommen", a.art));
        }
        ticks(&mut st, 40, &nichts)?;
        // (he looks to the north, -z)
        f.von(&mut st, &hand, hof + Vec3::new(1.7, 1.55, -2.9), hof + Vec3::new(0.0, 0.95, -0.2), 44.0)?;
        f.sitz(&mut st, &format!("{hand}_ich"), 0)?;
        f.sitz(&mut st, &format!("{hand}_schulter"), 2)?;
        if f.will(&format!("{hand}_kniet")) {
            ticks(&mut st, 60, &Eingabe { ducken: true, ..nichts })?;
            f.von(&mut st, &format!("{hand}_kniet"), hof + Vec3::new(2.4, 1.2, -1.9), hof + Vec3::new(0.0, 0.7, -0.2), 44.0)?;
            ticks(&mut st, 60, &nichts)?;
        }
        if f.will(&platz) {
            ticks(&mut st, 1, &Eingabe { feuer: true, ..nichts })?;
            ticks(&mut st, 4, &nichts)?;
            ticks(&mut st, 1, &Eingabe { feuer: true, ..nichts })?;
            ticks(&mut st, (AUFBAU / DT) as usize + 5, &nichts)?;
            let Some(p) = st.s.drohnen.aufgestellt(n) else { return Err(format!("{} nicht aufgestellt", a.art)) };
            let m = (p.lage.pos + p.offen.pos) * 0.5;
            f.von(&mut st, &platz, m + Vec3::new(3.1, 1.9, 4.4), m + Vec3::new(0.0, 0.5, 0.0), 52.0)?;
            st.s.benutzen(&format!("kistenplatz:{n}"));
            ticks(&mut st, (AUFBAU / DT) as usize + 5, &nichts)?;
        }
        hin(&mut st.s, HOF[0] - 30.0, HOF[1] - 20.0 + 1.5 * (n % 20) as f64, 0.0);
        st.s.kiste_abstellen(true);
    }
    if f.will("kiste_stapel") {
        for (k, a) in ["orlan_10", "spy_ranger_330", "rq_20_puma", "leleka_100", "desert_hawk_iii", "fpv_drohne", "mavic_3"].iter().enumerate() {
            let n = kiste(&st.s, a);
            let _ = nimm(&mut st.s, n);
            hin(&mut st.s, HOF[0] - 3.0 + 1.6 * (k % 4) as f64, HOF[1] + if k < 4 { 0.0 } else { 1.2 }, 0.0);
            st.s.kiste_abstellen(true);
        }
        ticks(&mut st, 90, &nichts)?;
        f.von(&mut st, "kiste_stapel", hof + Vec3::new(2.5, 1.7, 4.0), hof + Vec3::new(-0.6, 0.4, -0.6), 56.0)?;
    }
    if f.will("kiste_lkw") {
        for a in &ARTEN {
            let n = kiste(&st.s, a.art);
            let o = heck(&st.s, Art::ManSv).ok_or("kein Lkw nimmt Kisten")?;
            let _ = nimm(&mut st.s, n);
            hin(&mut st.s, o.x, o.z, 0.0);
            st.s.tick(&Eingabe { benutzen: true, ..nichts });
        }
        ticks(&mut st, 60, &nichts)?;
        let o = heck(&st.s, Art::ManSv).ok_or("kein Lkw nimmt Kisten")?;
        f.von(&mut st, "kiste_lkw", o + Vec3::new(2.6, 2.9, 4.2), o + Vec3::new(0.0, 1.5, -2.0), 54.0)?;
        f.von(&mut st, "kiste_lkw_hinten", o + Vec3::new(0.4, 2.0, 3.2), o + Vec3::new(0.0, 1.7, -2.0), 54.0)?;
    }
    for a in &drohnenflug::ARTEN {
        let name = format!("drohne_{}", a.bau.trim_start_matches("drohne").trim_start_matches('_'));
        let name = if a.bau == "drohne" { String::from("drohne_orlan") } else { name };
        if !f.will(&name) {
            continue;
        }
        let (nr, o) = st.s.drohnen.geraete.iter().find(|g| core::ptr::eq(g.art(), a)).map(|g| (g.nr, g.stand.pos)).ok_or("keine Drohne")?;
        let r = 1.0 + 1.5 * a.halb;
        hin(&mut st.s, o.x + 5.0, o.z - 3.0, 0.5);
        f.von(&mut st, &name, o + Vec3::new(-1.6 * r, 0.9 + 0.5 * r, -1.5 * r), o + Vec3::new(0.0, 0.7, 0.0), 50.0)?;
        st.s.benutzen(&format!("drohne:{nr}"));
        for _ in 0..200 {
            if st.s.gesteuerte().is_none_or(|g| g.zustand == Zustand::Fliegt) {
                break;
            }
            ticks(&mut st, 60, &nichts)?;
        }
        ticks(&mut st, if a.flaeche() { 1500 } else { 60 }, &Eingabe { bremse: !a.flaeche(), ..nichts })?;
        ticks(&mut st, 1, &Eingabe { blick_y: 0.35, zoom: 1.0, ..nichts })?;
        ticks(&mut st, 60, &nichts)?;
        f.sitz(&mut st, &format!("{name}_kamera"), 0)?;
        let Some(g) = st.s.gesteuerte() else { return Err(format!("{name}: nicht in der Luft")) };
        let (p, k) = (g.ort, g.kurs);
        let (sn, cs) = physics::math::sincos(k + 0.7);
        f.von(&mut st, &format!("{name}_luft"), p + Vec3::new(sn, -0.25, cs) * (2.2 * r), p, 46.0)?;
        st.s.panzer_zuruecksetzen();
        ticks(&mut st, 5, &nichts)?;
    }
    Ok(f.fehler)
}
