// t_soldat_bilder -- (military wave 2) the soldier with each of his weapons in pictures: game2 --munster-bilder DIR --nur soldat (t_munster.rs
// calls it): each weapon aimed standing from the right, from the left and from the front, and the player's own view through its sight; held,
// kneeling and lying aimed; the first one walking
//
// The game itself never shows the aiming soldier from outside (at the eye the camera is his eye), so nothing else shows whether the poses of
// waffenhaltung.jfs hold in the game's own drawing: here the rules aim and only the picture's camera stands elsewhere.  soldat_NAME_BILD is
// one picture (--nur soldat_mg5: one weapon's).  With --bench-detail what a frame costs with the weapon beside the camera and at the eye
// (im_bild.rs): none of the places of --nur zeichnen shows one.

use alloc::format;
use alloc::string::String;

use game2_core::handwaffen::DATEIEN;
use game2_core::spiel::Eingabe;
use physics::{CharacterState, Vec3};

use crate::bilder::{ansicht, speichern, Studio};
use crate::szene::{Figurbild, Moment, Tageszeit};

/// the camera: to the soldier's right, up and forward (m), the point it looks at (up, forward), the field of view (degrees)
type Blick = ([f64; 3], [f64; 2], f64);

const RECHTS: Blick = ([2.3, 1.55, 0.7], [1.25, 0.25], 40.0);
const LINKS: Blick = ([-2.3, 1.55, 0.7], [1.25, 0.25], 40.0);
const VORN: Blick = ([0.9, 1.6, 2.6], [1.25, 0.1], 38.0);
const LIEGEND: Blick = ([2.4, 0.9, 1.6], [0.25, 0.1], 48.0);
const LIEGEND_VORN: Blick = ([-1.0, 0.65, 2.8], [0.25, 0.3], 42.0);

/// `n` ticks with a frame each (his limbs' playback steps with the frames), the camera beside him or (None) the game's own
fn weiter(st: &mut Studio, n: u32, e: &Eingabe, m: Tageszeit, blick: Option<&Blick>) -> Result<(), String> {
    for _ in 0..n {
        st.s.tick(e);
        st.bild(m);
        let schritt = st.sz.soldat_schritt();
        let bild = crate::szene::soldatbild(&st.s);
        st.soldat.step(schritt, &bild, game2_core::spiel::DT);
        st.sz.bild.soldat_setzen(&st.s, st.soldat);
        if let Some((k, z, fov)) = blick {
            let da = Moment::von(&st.s);
            let (sn, cs) = physics::math::sincos(da.gier);
            let an = |r: f64, h: f64, v: f64| da.figur + Vec3::new(r * cs - v * sn, h, -r * sn - v * cs);
            let b = &mut st.sz.bild;
            // (the figure is there and the weapon in his hands, whatever the game's camera sees)
            b.figur = Some(Figurbild { ort: da.figur, gier: da.gier, gang: st.gang });
            b.leben.waffe.ich = false;
            b.ansicht = ansicht(an(k[0], k[1], k[2]), an(0.0, z[0], z[1]));
            b.fov = fov.to_radians();
        }
        st.zeichnen()?;
    }
    Ok(())
}

/// -> how many pictures could not be written
pub fn bilder(st: &mut Studio, dir: &str, w: u32, h: u32, will: &dyn Fn(&str) -> bool, m: Tageszeit) -> Result<u32, String> {
    let g = st.s.karte.as_ref().map(|k| k.gelaende.clone()).ok_or("kein Gelände")?;
    // (the vehicle park's concrete: on the heath the heather hides who lies)
    let ort = g.ort(-120.0, 790.0);
    let mut fehler = 0;
    for &(name, _) in DATEIEN {
        if !will(&format!("soldat_{name}")) {
            continue;
        }
        st.s.figur = CharacterState::new(ort);
        st.s.bewaffnen(name, "")?;
        // (the sun ahead of him to the right)
        st.s.kamera.yaw = -1.9;
        st.s.kamera.pitch = 0.0;
        st.s.gier = st.s.kamera.yaw;
        st.s.kamera_setzen();
        let ruhig = Eingabe::default();
        let zielt = Eingabe { mg: true, ..ruhig };
        weiter(st, 1, &Eingabe { waffe: Some(0), ..ruhig }, m, Some(&RECHTS))?;
        weiter(st, 120, &ruhig, m, Some(&RECHTS))?;
        let mut foto = |st: &mut Studio, bild: &str, e: &Eingabe, blick: Option<&Blick>| -> Result<(), String> {
            weiter(st, 60, e, m, blick)?;
            let img = st.bild_lesen(1)?;
            fehler += u32::from(!speichern(dir, &format!("soldat_{name}_{bild}"), &img, w, h));
            if crate::flag("--bench-detail") && ["rechts", "auge"].contains(&bild) {
                crate::im_bild::hier(&format!("soldat_{name}_{bild}"), &st.dev, &mut st.off, &mut st.sz, 90)?;
            }
            Ok(())
        };
        foto(st, "gehalten", &ruhig, Some(&RECHTS))?;
        if name == DATEIEN[0].0 {
            foto(st, "geht", &Eingabe { vor: 1.0, ..ruhig }, Some(&RECHTS))?;
        }
        foto(st, "rechts", &zielt, Some(&RECHTS))?;
        foto(st, "links", &zielt, Some(&LINKS))?;
        foto(st, "vorn", &zielt, Some(&VORN))?;
        foto(st, "auge", &zielt, None)?;
        foto(st, "kniend", &Eingabe { ducken: true, ..zielt }, Some(&RECHTS))?;
        weiter(st, 60, &ruhig, m, Some(&RECHTS))?;
        weiter(st, 1, &Eingabe { hinlegen: true, ..ruhig }, m, Some(&LIEGEND))?;
        weiter(st, 120, &ruhig, m, Some(&LIEGEND))?;
        foto(st, "liegend", &zielt, Some(&LIEGEND))?;
        foto(st, "liegend_vorn", &zielt, Some(&LIEGEND_VORN))?;
        weiter(st, 1, &Eingabe { hinlegen: true, ..ruhig }, m, Some(&LIEGEND))?;
        weiter(st, 120, &ruhig, m, Some(&RECHTS))?;
    }
    Ok(fehler)
}
