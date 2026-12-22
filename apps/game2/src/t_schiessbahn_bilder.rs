// t_schiessbahn_bilder -- (Munster, military round 3) the infantry's range in pictures: game2 --munster-bilder DIR --nur schiessbahn[_NAME] [--zeit
// daemmerung]: from the air, the way from the yard, the stand, a lane as the shooter sees it, the targets with holes, the screen, the launchers' lane,
// the butt.  Some holes are shot first, through the game's own rules.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::munster::LAGER_Y;
use game2_core::schiessbahn::{self as bahn, FANG, LINIE, WERFER_X};
use game2_core::spiel::Eingabe;
use physics::{CharacterState, Vec3};

use crate::bilder::{aufloesung, Studio};
use crate::out;
use crate::szene::Wetter;
use crate::t_jet_bilder::Foto;

pub fn bilder(dir: &str) -> Option<i32> {
    let nur: Vec<String> = crate::arg("--nur")?.split(',').map(String::from).collect();
    if !nur.iter().all(|n| n.starts_with("schiessbahn")) {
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

fn lauf(dir: &str, nur: &[String]) -> Result<u32, String> {
    let (w, h) = aufloesung();
    let mut st = Studio::munster(w, h)?;
    st.sz.bild.wetter = crate::arg("--wetter").and_then(|s| Wetter::aus(&s)).unwrap_or(Wetter::Klar);
    let mut f = Foto { dir, nur: Some(nur), w, h, fehler: 0 };
    let an = 3;
    let x = bahn::mitte(an);
    // ---- a dozen shots at the near targets of the fourth lane
    st.s.bewaffnen("g95", "hk69a1")?;
    st.s.figur = CharacterState::new(Vec3::new(x, LAGER_Y + 0.17, LINIE - 0.8));
    st.s.kamera_setzen();
    st.s.tick(&Eingabe { waffe: Some(0), ..Eingabe::default() });
    for _ in 0..90 {
        st.s.tick(&Eingabe::default());
    }
    for n in 0..16u32 {
        let weit = if n < 11 { 25.0 } else { 50.0 };
        let Some(p) = st.s.karte.as_ref().and_then(|k| k.schiessbahn.visierpunkt(weit)) else { continue };
        let (s, c) = physics::math::sincos(f64::from(n) * 2.4);
        let r = 0.022 * f64::from(n % 11) * weit / 25.0;
        for k in 0..24 {
            (st.s.kamera.yaw, st.s.kamera.pitch) = st.s.ziel_auf(p + Vec3::new(r * c, r * s, 0.0));
            st.s.tick(&Eingabe { mg: true, feuer: k == 23, halten: k == 23, ..Eingabe::default() });
        }
    }
    for _ in 0..40 {
        st.s.tick(&Eingabe::default());
    }
    let holes = st.s.karte.as_ref().map_or(0, |k| k.schiessbahn.ziele.iter().map(|z| z.loecher.len()).sum::<usize>());
    out(&format!("  {holes} Löcher\n"));
    // (the player out of the pictures from the lane)
    let v = |x: f64, y: f64, z: f64| Vec3::new(x, LAGER_Y + y, z);
    st.s.figur = CharacterState::new(v(-318.0, 0.05, LINIE - 32.0));
    st.s.tick(&Eingabe { waffe: Some(2), ..Eingabe::default() });
    for _ in 0..60 {
        st.s.tick(&Eingabe::default());
    }
    f.von(&mut st, "schiessbahn_01_oben", v(-250.0, 130.0, 610.0), v(-352.0, 0.0, 860.0), 55.0)?;
    f.von(&mut st, "schiessbahn_02_hof", v(-205.0, 1.7, 736.0), v(-300.0, 2.0, 742.0), 55.0)?;
    f.von(&mut st, "schiessbahn_03_stand", v(-290.0, 3.4, 726.0), v(-322.0, 1.2, 744.0), 60.0)?;
    f.von(&mut st, "schiessbahn_04_gang", v(-300.0, 1.75, LINIE - 4.8), v(-330.0, 1.2, LINIE + 0.5), 65.0)?;
    f.von(&mut st, "schiessbahn_05_schuetze", v(x, 1.80, LINIE - 1.6), v(x, 1.25, LINIE + 30.0), 60.0)?;
    f.von(&mut st, "schiessbahn_06_schirm", bahn::schirm(an) + Vec3::new(0.62, 0.32, -0.85), bahn::schirm(an), 45.0)?;
    f.von(&mut st, "schiessbahn_07_ring25", v(x + 1.4, 1.6, LINIE + 22.3), v(x + 1.4, 1.35, LINIE + 25.0), 45.0)?;
    f.von(&mut st, "schiessbahn_08_scheiben", v(x + 5.0, 3.2, LINIE + 82.0), v(x - 3.0, 1.2, LINIE + 110.0), 50.0)?;
    f.von(&mut st, "schiessbahn_09_kugelfang", v(-335.0, 3.0, FANG[0] - 34.0), v(-318.0, 4.0, FANG[1]), 60.0)?;
    f.von(&mut st, "schiessbahn_10_werfer", v(WERFER_X + 10.0, 3.6, LINIE - 11.0), v(WERFER_X - 1.0, 0.8, LINIE + 6.0), 62.0)?;
    f.von(&mut st, "schiessbahn_11_werferziele", v(WERFER_X + 2.0, 6.0, LINIE + 36.0), v(WERFER_X - 3.0, 0.0, LINIE + 130.0), 50.0)?;
    f.von(&mut st, "schiessbahn_12_aufsicht", v(-306.0, 2.0, LINIE - 8.0), v(-318.0, 1.6, LINIE - 17.0), 58.0)?;
    f.von(&mut st, "schiessbahn_13_zurueck", v(-318.0, 4.0, LINIE + 60.0), v(-318.0, 1.6, LINIE), 45.0)?;
    f.von(&mut st, "schiessbahn_14_wrack", v(WERFER_X + 1.0, 3.0, LINIE + 132.0), v(WERFER_X + 6.0, 1.0, LINIE + 152.0), 50.0)?;
    f.von(&mut st, "schiessbahn_15_laeufer", v(-322.0, 2.0, LINIE + 66.0), v(-318.0, 0.8, LINIE + 75.0), 60.0)?;
    f.von(&mut st, "schiessbahn_16_westen", v(-470.0, 26.0, 690.0), v(-370.0, 0.0, 880.0), 55.0)?;
    Ok(f.fehler)
}
