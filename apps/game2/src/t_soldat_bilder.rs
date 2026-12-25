// t_soldat_bilder -- (military wave 2) the soldier with each of his weapons in pictures: game2 --munster-bilder DIR --nur soldat (t_munster.rs
// calls it): each weapon aimed standing from the right, from the left and from the front, and the player's own view through its sight; held,
// kneeling and lying aimed; the first one walking
//
// The game itself never shows the aiming soldier from outside (at the eye the camera is his eye), so nothing else shows whether the poses of
// waffenhaltung.jfs hold in the game's own drawing: here the rules aim and only the picture's camera stands elsewhere.  soldat_NAME_BILD is
// one picture (--nur soldat_mg5: one weapon's; --ganz: only the whole figure from three sides, walking, and aiming).  With --bench-detail what a frame costs with the weapon beside the camera and at the eye
// (im_bild.rs): none of the places of --nur zeichnen shows one.
//
// besatzung_ART (2026-12-25): the crew of one vehicle each in the uniform of its side (mannschaft.rs), the motor running, from ahead and from the
// side; besatzung_geschuetz: the men beside the first gun that has some.  --uniform us_mg: blue wears the American one.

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
/// the whole figure: from ahead, from the side, from behind
const GANZ: [(&str, Blick); 3] = [("ganz_vorn", ([1.5, 1.35, 3.1], [0.93, 0.05], 38.0)), ("ganz_seite", ([3.4, 1.2, 0.3], [0.93, 0.05], 38.0)), ("ganz_hinten", ([-1.6, 1.5, -3.0], [0.93, 0.0], 38.0))];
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

/// the vehicles whose crews are looked at: open cars, lorries, helicopters of both sides
const BESATZUNGEN: [&str; 7] = ["jeep", "hmmwv", "lkw_man_hx", "kamaz_5350", "tigr_m", "uh_60m_black_hawk", "ka_52"];

/// the crews in their uniforms -> how many pictures could not be written
pub fn besatzungen(st: &mut Studio, dir: &str, w: u32, h: u32, will: &dyn Fn(&str) -> bool, m: Tageszeit) -> Result<u32, String> {
    let mut fehler = 0;
    let mut foto = |st: &mut Studio, name: &str, auge: Vec3, ziel: Vec3| -> Result<(), String> {
        st.bild(m);
        let b = &mut st.sz.bild;
        b.im_panzer = false;
        b.ansicht = ansicht(auge, ziel);
        let alt = core::mem::replace(&mut b.fov, 40.0f64.to_radians());
        let img = st.bild_lesen(14)?;
        st.sz.bild.fov = alt;
        fehler += u32::from(!speichern(dir, name, &img, w, h));
        Ok(())
    };
    for art in BESATZUNGEN {
        let name = format!("besatzung_{art}");
        if !will(&name) {
            continue;
        }
        let gf = st.s.gefecht.as_mut().ok_or("kein Gefecht")?;
        let Some(p) = gf.panzer.iter_mut().find(|p| p.bau.art.datei() == art) else { continue };
        // (one sees who sits in a vehicle whose motor runs)
        p.drehzahl = 700.0;
        let Some(&(sitz, _)) = p.bau.insassen.first() else { continue };
        let l = p.lage(&st.s.sim);
        let an = |v: Vec3| l.pos + l.rot.rotate(v);
        let kopf = sitz + Vec3::new(0.0, 0.45, 0.0);
        let weit = 2.6 + 0.35 * sitz.y;
        foto(st, &format!("{name}_vorn"), an(kopf + Vec3::new(1.1, 0.35, weit)), an(kopf))?;
        foto(st, &format!("{name}_seite"), an(kopf + Vec3::new(if sitz.x < 0.0 { -weit } else { weit }, 0.3, 0.5)), an(kopf))?;
    }
    if will("besatzung_geschuetz") {
        let mann = st.s.gefecht.as_ref().and_then(|g| g.panzer.iter().filter_map(|p| p.zug.as_ref()).flat_map(|z| z.leute.iter()).find(|m| !m.fort)).copied();
        if let Some(m) = mann {
            let nach = Vec3::new(-physics::math::sin(m.gier), 0.0, -physics::math::cos(m.gier));
            foto(st, "besatzung_geschuetz", m.ort + nach * 3.2 + Vec3::new(0.8, 1.7, 0.0), m.ort + Vec3::new(0.0, 1.0, 0.0))?;
        }
    }
    Ok(fehler)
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
        for (bild, blick) in &GANZ {
            foto(st, bild, &ruhig, Some(blick))?;
        }
        if crate::flag("--ganz") {
            foto(st, "ganz_geht", &Eingabe { vor: 1.0, ..ruhig }, Some(&GANZ[0].1))?;
            weiter(st, 60, &ruhig, m, Some(&RECHTS))?;
            foto(st, "rechts", &zielt, Some(&RECHTS))?;
            continue;
        }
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
