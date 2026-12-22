// t_awacs_bilder -- (Munster) the flying radar E-3A in pictures: game2 --munster-bilder DIR --nur awacs..
//
//   stellen     puts the player beside it, into its cabin, to a desk in the air, into the pilot's seat (the window script: `cmd 71 N`, N from 20)
//   bilder      the pictures without the window: the plane outside, its cabin, its desks at work, the plane in the air
//   messen      `--nur awacs_zeit`: what a frame costs the GPU and a tick the rules, with and without it

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::bauart::Art;
use game2_core::flugplatz::{self, BAHN_X};
use game2_core::spiel::{Eingabe, Spiel};
use physics::{Iso, Quat, Vec3};

use crate::bilder::{aufloesung, Studio};
use crate::out;
use crate::szene::Wetter;
use crate::t_pegasus_bilder::{hin, in_die_luft, iso, lauf, Foto};

/// the eye of whoever stands in its cabin
const AUGE: f64 = 4.86;

fn nr(s: &Spiel) -> Option<usize> {
    s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art == Art::E3A))
}

/// the player sits in it, it flies along the southern leg of its race track to the east
fn fliegt(s: &mut Spiel, i: usize) {
    s.benutzen(&format!("panzer:{i}"));
    let Some(b) = s.gefecht.as_ref().map(|g| g.panzer[i].raum().bahn) else { return };
    let ort = Vec3::new(b.mitte[0] - b.schenkel, b.hoehe, b.mitte[1] + b.radius);
    in_die_luft(s, i, b, ort, Quat::from_axis_angle(Vec3::Y, 0.5 * core::f64::consts::PI));
}

/// the player: 0 on foot before its door, 1 in its cabin beside the first desks looking to the rear, 2 at the first desk, four minutes over the
/// area, 3 in the leader's place, 4 in the pilot's seat, 5 from outside, 6 on the glide path with the landing help -> there is one
pub fn stellen(s: &mut Spiel, wie: usize) -> bool {
    let Some(i) = nr(s) else { return false };
    let p = |s: &mut Spiel, offen: bool| {
        if let Some(p) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(i)) {
            p.offen = offen;
        }
    };
    match wie {
        0 => {
            hin(s, i, Vec3::new(5.6, 0.05, 15.35), [-1.0, 0.0]);
            lauf(s, 30);
        }
        1 => {
            p(s, true);
            lauf(s, 60 * 9);
            hin(s, i, Vec3::new(1.20, 3.23, 12.2), [-0.15, -1.0]);
            lauf(s, 30);
        }
        6 => {
            fliegt(s, i);
            let a = flugplatz::anflug(Vec3::new(BAHN_X, 200.0, 3000.0), Vec3::new(0.0, 0.0, -1.0));
            crate::t_jet_bilder::setzen(s, i, a.gleitweg(2500.0) + Vec3::new(20.0, 8.0, 0.0), [0.0, 1.5, 0.0], 78.0);
            if let Some(p) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(i)) {
                if let Some(k) = p.kabine_mut() {
                    k.bahn.an = false;
                }
                if let Some(j) = p.flug.as_mut().and_then(|f| f.jet.as_mut()) {
                    (j.fahrwerk, j.unten, j.anflug, j.oben) = (1.0, true, true, Vec3::Y);
                    j.ziel = Vec3::new(-0.02, -0.055, -1.0).normalize_or_zero();
                }
            }
            s.tick(&Eingabe { platz: Some(0), ..Eingabe::default() });
            lauf(s, 40);
        }
        _ => {
            fliegt(s, i);
            let platz = match wie {
                2 | 3 => 1,
                4 => 0,
                _ => 2,
            };
            s.tick(&Eingabe { platz: Some(platz), ..Eingabe::default() });
            // (F2 again: the next desk, the last is the leader's)
            for _ in 0..if wie == 3 { 12 } else { 0 } {
                if s.panzer().is_some_and(|p| p.am_pult().is_some_and(|n| p.pegasus().is_some_and(|k| k.0.pulte[n].leitung))) {
                    break;
                }
                s.tick(&Eingabe { platz: Some(1), ..Eingabe::default() });
                lauf(s, 2);
            }
            lauf(s, 60 * 200);
        }
    }
    true
}

/// -> None: other pictures than these are wanted (or none by name); Some: how it ended
pub fn bilder(dir: &str) -> Option<i32> {
    let nur: Vec<String> = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect()).unwrap_or_default();
    if nur.is_empty() || !nur.iter().all(|n| n.starts_with("awacs")) {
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

/// a view's frame on the GPU, a tick of the rules (ms, the middle of 90)
fn messen(st: &mut Studio, name: &str, sicht: Option<(Vec3, Vec3)>) -> Result<(), String> {
    let mut takte = Vec::with_capacity(90);
    for k in 0..100 {
        if k == 10 {
            if let Some(sc) = st.sz.scene_mut() {
                sc.set_stats(true);
            }
        }
        let t0 = plat::time_us();
        st.s.tick(&Eingabe::default());
        takte.push((plat::time_us() - t0) as f64 / 1000.0);
        st.bild(crate::t_pegasus_bilder::zeit());
        if let Some((auge, ziel)) = sicht {
            st.sz.bild.im_panzer = false;
            st.sz.bild.ansicht = crate::bilder::ansicht(auge, ziel);
        }
        st.off.frame(&st.dev, &mut st.sz, false).map_err(|e| format!("{e}"))?;
    }
    let mut gpu: Vec<f64> = st.sz.scene_mut().map_or(Vec::new(), |sc| {
        sc.collect_stats();
        let f = sc.take_stats();
        sc.set_stats(false);
        f.iter().filter_map(|f| f.stamps.map(|s| s[3] - s[0])).collect()
    });
    for x in [&mut takte, &mut gpu] {
        x.sort_unstable_by(f64::total_cmp);
    }
    let mitte = |x: &[f64]| x.get(x.len() / 2).copied().unwrap_or(0.0);
    out(&format!("  {name}: GPU {:.2} ms, ein Takt {:.3} ms\n", mitte(&gpu), mitte(&takte)));
    Ok(())
}

fn lauf_bilder(dir: &str, nur: &[String]) -> Result<u32, String> {
    let gross = aufloesung();
    let mut st = Studio::munster(gross.0, gross.1)?;
    st.sz.bild.wetter = crate::arg("--wetter").and_then(|s| Wetter::aus(&s)).unwrap_or(Wetter::Klar);
    let mut f = Foto { dir, nur, gross, fehler: 0 };
    let i = nr(&st.s).ok_or("keine E-3A auf dem Platz")?;
    lauf(&mut st.s, 60);
    let a = |o: &Iso, x: f64, y: f64, z: f64| o.transform_point(Vec3::new(x, y, z));
    // ---- on its stand
    if f.will("awacs_stand") {
        let o = iso(&st.s, i);
        f.von(&mut st, "awacs_stand_vorn", a(&o, 21.0, 3.6, 38.0), a(&o, 0.0, 4.6, 5.0), 50.0)?;
        f.von(&mut st, "awacs_stand_seite", a(&o, 47.0, 5.0, 3.0), a(&o, 0.0, 5.0, 0.0), 54.0)?;
        f.von(&mut st, "awacs_stand_heck", a(&o, -24.0, 12.0, -38.0), a(&o, 0.0, 5.2, -5.0), 52.0)?;
        f.von(&mut st, "awacs_stand_kuppel", a(&o, 15.0, 16.0, 8.0), a(&o, 0.0, 8.0, -7.0), 48.0)?;
        stellen(&mut st.s, 0);
        st.s.tick(&Eingabe { auf: true, ..Eingabe::default() });
        lauf(&mut st.s, 60 * 9);
        f.von(&mut st, "awacs_stand_treppe", a(&o, 9.4, 3.0, 21.5), a(&o, 1.6, 2.6, 15.2), 50.0)?;
    }
    // ---- its cabin on the ground
    if f.will("awacs_kabine") {
        stellen(&mut st.s, 1);
        let o = iso(&st.s, i);
        f.von(&mut st, "awacs_kabine_tuer", a(&o, 0.9, AUGE, 14.75), a(&o, -0.4, 4.3, 17.5), 72.0)?;
        f.von(&mut st, "awacs_kabine_gang", a(&o, 1.20, AUGE, 12.3), a(&o, 0.25, 4.25, 7.2), 68.0)?;
        f.von(&mut st, "awacs_kabine_pulte", a(&o, 1.20, 4.95, 9.55), a(&o, -0.55, 4.25, 11.6), 74.0)?;
        f.von(&mut st, "awacs_kabine_leitung", a(&o, 0.75, 4.95, 2.95), a(&o, -0.45, 4.35, 5.6), 70.0)?;
        f.von(&mut st, "awacs_kabine_technik", a(&o, 0.0, AUGE, 3.0), a(&o, 0.0, 4.4, -1.3), 66.0)?;
        f.von(&mut st, "awacs_kabine_ruhe", a(&o, 0.0, AUGE, -1.7), a(&o, 0.0, 4.0, -6.0), 72.0)?;
        f.von(&mut st, "awacs_kabine_cockpit", a(&o, 0.0, AUGE, 16.75), a(&o, 0.0, 4.35, 19.6), 74.0)?;
    }
    // ---- at the desks in the air
    if f.will("awacs_pult") {
        stellen(&mut st.s, 2);
        f.spiel(&mut st, "awacs_pult", [0.0, 0.0], 0.0)?;
        f.spiel(&mut st, "awacs_pult_nah", [0.0, 0.0], 1.0)?;
        f.spiel(&mut st, "awacs_pult_links", [30.0, 2.0], 1.0)?;
        f.spiel(&mut st, "awacs_pult_rechts", [-30.0, 2.0], 1.0)?;
        f.spiel(&mut st, "awacs_pult_umsehen", [-110.0, 6.0], 0.0)?;
        // (the one beside it looks at the ground)
        st.s.tick(&Eingabe { platz: Some(1), ..Eingabe::default() });
        f.spiel(&mut st, "awacs_pult_boden", [0.0, 0.0], 1.0)?;
    }
    if f.will("awacs_leitung") {
        stellen(&mut st.s, 3);
        f.spiel(&mut st, "awacs_leitung", [0.0, 0.0], 0.0)?;
        f.spiel(&mut st, "awacs_leitung_nah", [0.0, 0.0], 1.0)?;
        f.spiel(&mut st, "awacs_leitung_tisch", [0.0, -26.0], 1.0)?;
    }
    if f.will("awacs_flug") {
        stellen(&mut st.s, 5);
        f.spiel(&mut st, "awacs_flug_aussen", [0.0, 0.0], 0.0)?;
        let o = iso(&st.s, i);
        f.von(&mut st, "awacs_flug_seite", a(&o, 30.0, 13.0, 34.0), a(&o, 0.0, 4.6, 0.0), 54.0)?;
        f.von(&mut st, "awacs_flug_oben", a(&o, -26.0, 24.0, -30.0), a(&o, 0.0, 5.0, -2.0), 56.0)?;
        f.von(&mut st, "awacs_flug_unten", a(&o, 17.0, -19.0, 26.0), a(&o, 0.0, 3.5, 0.0), 56.0)?;
        st.s.tick(&Eingabe { platz: Some(0), ..Eingabe::default() });
        f.spiel(&mut st, "awacs_flug_cockpit", [0.0, 0.0], 0.0)?;
    }
    if f.will("awacs_landung") {
        stellen(&mut st.s, 6);
        f.spiel(&mut st, "awacs_landung_cockpit", [0.0, 0.0], 0.0)?;
        let o = iso(&st.s, i);
        f.von(&mut st, "awacs_landung_seite", a(&o, 34.0, 1.0, 30.0), a(&o, 0.0, 4.0, 0.0), 52.0)?;
    }
    if f.will("awacs_zeit") {
        crate::t_awacs::auf_den_platz(&mut st.s, i);
        lauf(&mut st.s, 60);
        let o = iso(&st.s, i);
        let platz = (a(&o, 21.0, 3.6, 38.0), a(&o, 0.0, 4.6, 5.0));
        messen(&mut st, "vor ihrem Platz", Some(platz))?;
        // (the same view, the plane far off beyond the map)
        if let Some(k) = st.s.gefecht.as_ref().map(|g| g.panzer[i].koerper) {
            st.s.sim.set_iso(k, Iso::new(o.pos + Vec3::new(-40_000.0, 0.0, 0.0), o.rot));
            messen(&mut st, "dort ohne sie", Some(platz))?;
            crate::t_awacs::auf_den_platz(&mut st.s, i);
        }
        stellen(&mut st.s, 1);
        messen(&mut st, "in der Kabine", None)?;
        stellen(&mut st.s, 2);
        messen(&mut st, "am Pult in der Luft", None)?;
    }
    // (the last: it is broken then)
    if f.will("awacs_wrack") {
        crate::t_awacs::auf_den_platz(&mut st.s, i);
        lauf(&mut st.s, 60);
        for (k, ende, sekunden) in [(1, game2_core::panzer::Ende::Beschaedigt, 5), (2, game2_core::panzer::Ende::Ausgebrannt, 60)] {
            if let Some(g) = st.s.gefecht.as_mut() {
                g.panzer[i].schaden.ende = None;
                g.beenden(&mut st.s.sim, i, ende, k == 2);
            }
            lauf(&mut st.s, 60 * sekunden);
            let o = iso(&st.s, i);
            f.von(&mut st, &format!("awacs_wrack_{k}"), a(&o, 34.0, 10.0, -34.0), a(&o, 0.0, 3.0, -4.0), 56.0)?;
        }
    }
    Ok(f.fehler)
}
