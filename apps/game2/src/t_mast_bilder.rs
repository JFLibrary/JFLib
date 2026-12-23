// t_mast_bilder -- (Munster) the scout car Fennek in pictures: game2 --munster-bilder DIR --nur fennek..
//
//   stellen     puts it behind a rise with a T-90M beyond it, the player in it (the window script: `cmd 34 N`), or the player on foot beside it
//   bilder      the car on the park with the mast in and out, beside the VBL and the Wolf, both wrecks, what one sees at its seats, the
//               thermal picture, the car behind the rise from outside

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::bauart::Art;
use game2_core::panzer::{Ende, Untergang};
use game2_core::spiel::{Eingabe, Spiel};
use physics::math::sincos;
use physics::{Iso, Vec3};

use crate::bilder::{aufloesung, Studio};
use crate::out;
use crate::szene::Wetter;
use crate::t_mast::{kuppe_ort, richtung};
use crate::t_pegasus_bilder::{hin, iso, lauf, Foto};

pub fn nr(s: &Spiel, art: Art) -> Option<usize> {
    s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art == art))
}

fn stell_hin(s: &mut Spiel, i: usize, ort: [f64; 2], gier: f64) {
    let Some(h) = s.karte.as_ref().map(|k| k.gelaende.hoehe(ort[0], ort[1])) else { return };
    if let Some(g) = s.gefecht.as_mut() {
        g.umsetzen(&mut s.sim, i, Vec3::new(ort[0], h + 0.05, ort[1]), gier);
    }
}

/// the player: 0 on foot beside the Fennek where it stands; 1 in it, the car behind the rise, a T-90M beyond it, the mast in; 2 the same in the
/// open, where the T-90M is seen from the roof too -> there is one
pub fn stellen(s: &mut Spiel, wie: usize) -> bool {
    let Some(i) = nr(s, Art::Fennek) else { return false };
    if wie == 0 {
        hin(s, i, Vec3::new(2.9, 0.05, 0.4), [-1.0, 0.0]);
        lauf(s, 30);
        return true;
    }
    let (Some(k), Some(g)) = (nr(s, Art::T90M), s.karte.as_ref().map(|k| k.gelaende.clone())) else { return false };
    let Some((a, b)) = (if wie == 1 { kuppe_ort(&g) } else { crate::t_mast::paar(&g, 700.0, &|h, holz| h < 0.5 && holz == 0.0) }) else { return false };
    // (richtung is the way there, a vehicle's yaw the one back)
    stell_hin(s, i, a, richtung(b, a));
    stell_hin(s, k, b, richtung(a, b));
    // (a tick between: who gets in as the car is put somewhere else finds its mast's head pointing where it did before)
    lauf(s, 2);
    s.benutzen(&format!("panzer:{i}"));
    lauf(s, 90);
    true
}

/// -> None: other pictures than these are wanted (or none by name); Some: how it ended
pub fn bilder(dir: &str) -> Option<i32> {
    let nur: Vec<String> = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect()).unwrap_or_default();
    if nur.is_empty() || !nur.iter().all(|n| n.starts_with("fennek")) {
        return None;
    }
    Some(match lauf_bilder(dir.trim_end_matches(['/', '\\']), &nur) {
        Ok(n) => i32::from(n > 0),
        Err(e) => {
            out(&format!("game2 --munster-bilder: {e}\n"));
            1
        }
    })
}

fn lauf_bilder(dir: &str, nur: &[String]) -> Result<u32, String> {
    let gross = aufloesung();
    let mut st = Studio::munster(gross.0, gross.1)?;
    st.sz.bild.wetter = crate::arg("--wetter").and_then(|s| Wetter::aus(&s)).unwrap_or(Wetter::Klar);
    let mut f = Foto { dir, nur, gross, fehler: 0 };
    let i = nr(&st.s, Art::Fennek).ok_or("kein Fennek auf dem Platz")?;
    lauf(&mut st.s, 60);
    let a = |o: &Iso, x: f64, y: f64, z: f64| o.transform_point(Vec3::new(x, y, z));
    let b = Eingabe { arbeit: true, ..Eingabe::default() };
    let platz = |s: &mut Spiel, k: u8| {
        s.tick(&Eingabe { platz: Some(k), ..Eingabe::default() });
        lauf(s, 30);
    };
    // ---- on the park
    let o = iso(&st.s, i);
    f.von(&mut st, "fennek_hof_vorn", a(&o, 4.2, 1.9, 6.4), a(&o, 0.0, 0.95, 0.0), 45.0)?;
    f.von(&mut st, "fennek_hof_seite", a(&o, 8.6, 1.6, 0.0), a(&o, 0.0, 1.0, -0.1), 42.0)?;
    f.von(&mut st, "fennek_hof_oben", a(&o, 0.6, 9.5, -0.4), a(&o, 0.0, 1.0, -0.3), 42.0)?;
    f.von(&mut st, "fennek_hof_heck", a(&o, -4.6, 3.0, -6.6), a(&o, 0.0, 1.0, -0.6), 45.0)?;
    f.von(&mut st, "fennek_hof_fern", a(&o, 34.0, 4.0, 52.0), a(&o, 0.0, 1.0, 0.0), 45.0)?;
    // ---- beside the VBL and the Wolf
    if f.will("fennek_neben") {
        let gier = 0.0;
        for (art, x) in [(Art::Vbl, 4.2), (Art::Jeep, -4.0)] {
            if let Some(k) = nr(&st.s, art) {
                let q = a(&o, x, 0.0, 0.0);
                if let Some(g) = st.s.gefecht.as_mut() {
                    g.umsetzen(&mut st.s.sim, k, q, gier);
                }
            }
        }
        lauf(&mut st.s, 60);
        f.von(&mut st, "fennek_neben_vorn", a(&o, 0.0, 2.2, 12.5), a(&o, 0.0, 0.9, 0.0), 45.0)?;
        f.von(&mut st, "fennek_neben_schraeg", a(&o, 8.5, 3.2, 8.5), a(&o, 0.0, 0.8, 0.0), 48.0)?;
    }
    // ---- the mast
    if f.will("fennek_mast") {
        st.s.benutzen(&format!("panzer:{i}"));
        lauf(&mut st.s, 30);
        st.s.tick(&b);
        for (name, n) in [("fennek_mast_halb", 90), ("fennek_mast_aus", 260)] {
            lauf(&mut st.s, n);
            f.von(&mut st, name, a(&o, 5.4, 2.4, 5.6), a(&o, 0.0, 1.6, -0.2), 46.0)?;
        }
        f.von(&mut st, "fennek_mast_kopf", a(&o, 2.6, 3.7, 1.9), a(&o, 0.56, 3.0, -0.74), 34.0)?;
        f.von(&mut st, "fennek_mast_dach", a(&o, 3.2, 4.4, -4.2), a(&o, 0.0, 2.1, -0.4), 45.0)?;
        st.s.tick(&b);
        lauf(&mut st.s, 260);
    }
    // ---- at the seats
    if f.will("fennek_platz") {
        st.s.benutzen(&format!("panzer:{i}"));
        lauf(&mut st.s, 30);
        platz(&mut st.s, 0);
        f.spiel(&mut st, "fennek_platz_fahrer", [0.0, 0.0], 0.0)?;
        f.spiel(&mut st, "fennek_platz_fahrer_links", [48.0, -6.0], 0.0)?;
        f.spiel(&mut st, "fennek_platz_fahrer_rechts", [-52.0, -8.0], 0.0)?;
        f.spiel(&mut st, "fennek_platz_fahrer_unten", [0.0, -24.0], 0.0)?;
        platz(&mut st.s, 1);
        f.spiel(&mut st, "fennek_platz_schuetze", [0.0, 0.0], 0.0)?;
        platz(&mut st.s, 2);
        f.spiel(&mut st, "fennek_platz_aussen", [0.0, 0.0], 0.0)?;
        platz(&mut st.s, 3);
        f.spiel(&mut st, "fennek_platz_beobachter", [0.0, 0.0], 0.0)?;
        f.spiel(&mut st, "fennek_platz_beobachter_hinten", [170.0, -14.0], 0.0)?;
    }
    // ---- behind the rise
    if f.will("fennek_kuppe") {
        if !stellen(&mut st.s, 1) {
            return Err(String::from("keine Kuppe"));
        }
        let o = iso(&st.s, i);
        platz(&mut st.s, 3);
        f.spiel(&mut st, "fennek_kuppe_1_drin", [0.0, 0.0], 1.0)?;
        st.s.tick(&b);
        lauf(&mut st.s, 400);
        f.spiel(&mut st, "fennek_kuppe_2_aus", [0.0, 0.0], 0.0)?;
        f.spiel(&mut st, "fennek_kuppe_3_aus_6x", [0.0, 0.0], 1.0)?;
        st.s.tick(&Eingabe { zoom: 1.0, ..Eingabe::default() });
        f.spiel(&mut st, "fennek_kuppe_4_aus_14x", [0.0, 0.0], 1.0)?;
        st.s.tick(&Eingabe { fernglas: true, ..Eingabe::default() });
        f.spiel(&mut st, "fennek_kuppe_5_warm_14x", [0.0, 0.0], 1.0)?;
        f.spiel(&mut st, "fennek_kuppe_6_warm_6x", [0.0, 0.0], 0.0)?;
        st.s.tick(&Eingabe { zoom: -1.0, ..Eingabe::default() });
        f.spiel(&mut st, "fennek_kuppe_7_warm_2x", [0.0, 0.0], 0.0)?;
        st.s.tick(&Eingabe { fernglas: true, ..Eingabe::default() });
        lauf(&mut st.s, 5);
        // (from the side and from behind, the tank beyond; from before the rise only the head is seen)
        f.von(&mut st, "fennek_kuppe_seite", a(&o, 13.0, 2.6, -9.0), a(&o, 0.0, 2.0, 5.0), 55.0)?;
        f.von(&mut st, "fennek_kuppe_hinten", a(&o, 1.6, 4.4, -12.0), a(&o, 0.0, 2.6, 6.0), 50.0)?;
        if let Some(t) = nr(&st.s, Art::T90M) {
            let auge = iso(&st.s, t).transform_point(Vec3::new(0.0, 2.6, 3.0));
            f.von(&mut st, "fennek_kuppe_vom_panzer", auge, a(&o, 0.0, 3.0, 0.0), 2.2)?;
        }
    }
    // ---- the wrecks, on the park again
    if f.will("fennek_wrack") {
        if let Some(g) = st.s.gefecht.as_mut() {
            g.umsetzen(&mut st.s.sim, i, o.pos, 0.0);
        }
        st.s.panzer_aussteigen();
        let (sn, cs) = sincos(0.7);
        for (k, ende) in [Ende::Beschaedigt, Ende::Ausgebrannt].into_iter().enumerate() {
            if let Some(g) = st.s.gefecht.as_mut() {
                g.panzer[i].schaden.ende = Some(Untergang { ende, seit: 60.0, knall: false, wrack: true, turm_ab: None, stuerzt: false });
            }
            lauf(&mut st.s, 60);
            f.von(&mut st, &format!("fennek_wrack{}", k + 1), a(&o, 7.6 * sn, 2.2, 7.6 * cs), a(&o, 0.0, 0.9, 0.0), 45.0)?;
            f.von(&mut st, &format!("fennek_wrack{}_heck", k + 1), a(&o, -6.0 * sn, 3.0, -7.0 * cs), a(&o, 0.0, 0.9, -0.4), 45.0)?;
        }
    }
    Ok(f.fehler)
}
