// t_pegasus_bilder -- (Munster) the Pegasus in pictures: game2 --munster-bilder DIR --nur peg..
//
//   stellen     puts the player beside it, into its cabin, to a desk in the air, into the pilot's seat; the window scripts use it as well
//               (app.rs, `cmd 71 N`), for the pictures with the texts over them
//   bilder      the pictures without the window: the plane outside, its cabin, its desks at work, the plane in the air

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::flugplatz::{self, BAHN_X};
use game2_core::pegasus::Bahn;
use game2_core::spiel::{Eingabe, Modus, Spiel};
use physics::math::{atan2, sincos};
use physics::{Iso, Quat, Vec3};

use crate::bilder::{ansicht, aufloesung, speichern, Studio};
use crate::out;
use crate::szene::{Tageszeit, Wetter};

const GRAD: f64 = core::f64::consts::PI / 180.0;

fn nr(s: &Spiel) -> Option<usize> {
    s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.pegasus().is_some()))
}

pub fn iso(s: &Spiel, i: usize) -> Iso {
    s.gefecht.as_ref().map_or(Iso::IDENTITY, |g| g.panzer[i].lage(&s.sim))
}

pub fn lauf(s: &mut Spiel, n: u32) {
    for _ in 0..n {
        s.tick(&Eingabe::default());
    }
}

/// on foot at a place of the aircraft's frame, looking along (x, z) of it
pub fn hin(s: &mut Spiel, i: usize, ort: Vec3, blick: [f64; 2]) {
    if s.modus == Modus::ImPanzer {
        s.panzer_aussteigen();
    }
    let l = iso(s, i);
    s.figur = physics::CharacterState::new(l.transform_point(ort));
    let w = l.rot.rotate(Vec3::new(blick[0], 0.0, blick[1]));
    (s.gier, s.kamera.yaw) = (atan2(-w.x, -w.z), atan2(-w.x, -w.z));
    s.kamera_setzen();
}

/// the player sits in it, it flies its circle round the area (`grad` round it, 0 south, against the clock), its autopilot on
fn kreist(s: &mut Spiel, i: usize, grad: f64) {
    if s.modus != Modus::ImPanzer || s.gefecht.as_ref().is_none_or(|g| g.mein != i) {
        s.benutzen(&format!("panzer:{i}"));
    }
    let b = Bahn::default();
    let (sn, cs) = sincos(grad * GRAD);
    let ort = Vec3::new(b.mitte[0] + sn * b.radius, b.hoehe, b.mitte[1] + cs * b.radius);
    // (left round seen from above: at the south it flies east)
    let rot = Quat::from_axis_angle(Vec3::Y, (grad + 90.0) * GRAD).mul(Quat::from_axis_angle(Vec3::Z, 27.0 * GRAD));
    in_die_luft(s, i, b, ort, rot);
}

/// it flies here, its gear in, its crew aboard, its autopilot on this way
pub fn in_die_luft(s: &mut Spiel, i: usize, b: Bahn, ort: Vec3, rot: Quat) {
    let b = Bahn { an: true, ..b };
    let reise = s.gefecht.as_ref().map_or(game2_core::pegasus::REISE, |g| g.panzer[i].raum().reise);
    let Some((k, m)) = s.gefecht.as_ref().map(|g| (g.panzer[i].koerper, g.panzer[i].bau.mitte)) else { return };
    let vorn = rot.rotate(Vec3::Z);
    if let Some(p) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(i)) {
        p.offen = false;
        p.gelenke.iter_mut().for_each(|g| *g = 0.0);
        if let Some(f) = p.flug.as_mut() {
            (f.luft, f.dreht, f.ueber) = (true, 1.0, b.hoehe);
            if let Some(j) = f.jet.as_mut() {
                (j.hebel, j.gas, j.fahrwerk, j.unten, j.boden, j.anflug) = (0.45, [0.45; 2], 0.0, false, false, false);
                (j.ziel, j.oben) = (vorn, rot.rotate(Vec3::Y));
            }
        }
        if let Some(k) = p.kabine_mut() {
            (k.bahn, k.besetzt) = (b, true);
        }
    }
    s.sim.set_iso(k, Iso::new(ort + rot.rotate(m), rot));
    s.sim.set_velocity(k, vorn * reise, Vec3::ZERO);
}

/// the player: 0 on foot before its door, 1 in its cabin at the door looking to the rear, 2 at the first desk, four minutes round the area,
/// 3 in the leader's place, 4 in the pilot's seat, 5 from outside, 6 on the glide path with the landing help, 7 in the howitzer while it circles
/// over him; from 20 on the same in the E-3A (t_awacs_bilder.rs) -> there is one
pub fn stellen(s: &mut Spiel, wie: usize) -> bool {
    if wie >= 20 {
        return crate::t_awacs_bilder::stellen(s, wie - 20);
    }
    let Some(i) = nr(s) else { return false };
    match wie {
        0 => {
            hin(s, i, Vec3::new(4.6, 0.05, 10.1), [-1.0, 0.0]);
            lauf(s, 30);
        }
        1 => {
            if let Some(p) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(i)) {
                p.offen = true;
            }
            lauf(s, 60 * 6);
            hin(s, i, Vec3::new(0.0, 1.83, 10.3), [0.0, -1.0]);
            lauf(s, 30);
        }
        6 => {
            kreist(s, i, 0.0);
            let a = flugplatz::anflug(Vec3::new(BAHN_X, 200.0, 3000.0), Vec3::new(0.0, 0.0, -1.0));
            crate::t_jet_bilder::setzen(s, i, a.gleitweg(2300.0) + Vec3::new(24.0, 8.0, 0.0), [0.0, 1.5, 0.0], 72.0);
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
            kreist(s, i, 0.0);
            let platz = match wie {
                2 | 3 => 1,
                4 => 0,
                _ => 2,
            };
            s.tick(&Eingabe { platz: Some(platz), ..Eingabe::default() });
            // (F2 again: the next desk, the last is the leader's)
            while wie == 3 && !s.panzer().is_some_and(|p| p.am_pult().is_some_and(|n| p.pegasus().is_some_and(|k| k.0.pulte[n].leitung))) {
                s.tick(&Eingabe { platz: Some(1), ..Eingabe::default() });
                lauf(s, 2);
            }
            lauf(s, 60 * 240);
            // (on to the next vehicle as with the key; the Pegasus' crew flies on)
            for _ in 0..if wie == 7 { 60 } else { 0 } {
                if s.panzer().is_some_and(|p| p.bau.w.haubitze) {
                    break;
                }
                s.tick(&Eingabe { wechsel: 1, ..Eingabe::default() });
                lauf(s, 2);
            }
        }
    }
    true
}

pub fn zeit() -> Tageszeit {
    crate::arg("--zeit").and_then(|s| Tageszeit::aus(&s)).unwrap_or(Tageszeit::Morgen)
}

/// -> None: other pictures than these are wanted (or none by name); Some: how it ended
pub fn bilder(dir: &str) -> Option<i32> {
    let nur: Vec<String> = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect()).unwrap_or_default();
    if nur.is_empty() || !nur.iter().all(|n| n.starts_with("peg")) {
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

pub struct Foto<'a> {
    pub dir: &'a str,
    pub nur: &'a [String],
    pub gross: (u32, u32),
    pub fehler: u32,
}

impl Foto<'_> {
    pub fn will(&self, name: &str) -> bool {
        self.nur.iter().any(|x| name.starts_with(x.as_str()) || x.starts_with(name))
    }

    fn sichern(&mut self, st: &mut Studio, name: &str, n: u32) -> Result<(), String> {
        let img = st.bild_lesen(n)?;
        self.fehler += u32::from(!speichern(self.dir, name, &img, self.gross.0, self.gross.1));
        Ok(())
    }

    pub fn von(&mut self, st: &mut Studio, name: &str, auge: Vec3, ziel: Vec3, fov: f64) -> Result<(), String> {
        if !self.nur.iter().any(|x| name.starts_with(x.as_str())) {
            return Ok(());
        }
        st.bild(zeit());
        let alt = st.sz.bild.fov;
        st.sz.bild.im_panzer = false;
        st.sz.bild.ansicht = ansicht(auge, ziel);
        st.sz.bild.fov = fov * GRAD;
        self.sichern(st, name, 14)?;
        st.sz.bild.fov = alt;
        Ok(())
    }

    /// the game's own view now, the head turned by so much (degrees to the left, up)
    pub fn spiel(&mut self, st: &mut Studio, name: &str, kopf: [f64; 2], nah: f64) -> Result<(), String> {
        if !self.nur.iter().any(|x| name.starts_with(x.as_str())) {
            return Ok(());
        }
        st.tick(&Eingabe { blick_x: -kopf[0] * GRAD, blick_y: -kopf[1] * GRAD, zoom: nah, ..Eingabe::default() }, zeit())?;
        for _ in 0..40 {
            st.tick(&Eingabe::default(), zeit())?;
        }
        self.sichern(st, name, 2)?;
        st.tick(&Eingabe { blick_x: kopf[0] * GRAD, blick_y: kopf[1] * GRAD, zoom: -nah, ..Eingabe::default() }, zeit())
    }
}

fn lauf_bilder(dir: &str, nur: &[String]) -> Result<u32, String> {
    let gross = aufloesung();
    let mut st = Studio::munster(gross.0, gross.1)?;
    st.sz.bild.wetter = crate::arg("--wetter").and_then(|s| Wetter::aus(&s)).unwrap_or(Wetter::Klar);
    let mut f = Foto { dir, nur, gross, fehler: 0 };
    let i = nr(&st.s).ok_or("kein Pegasus auf dem Platz")?;
    lauf(&mut st.s, 60);
    let a = |o: &Iso, x: f64, y: f64, z: f64| o.transform_point(Vec3::new(x, y, z));
    // ---- on its stand
    if f.will("peg_stand") {
        let o = iso(&st.s, i);
        f.von(&mut st, "peg_stand_vorn", a(&o, 14.0, 3.4, 27.0), a(&o, 0.0, 3.0, 3.0), 48.0)?;
        f.von(&mut st, "peg_stand_seite", a(&o, 34.0, 4.0, 2.0), a(&o, 0.0, 3.2, 0.0), 52.0)?;
        f.von(&mut st, "peg_stand_heck", a(&o, -15.0, 7.5, -26.0), a(&o, 0.0, 3.4, -4.0), 50.0)?;
        stellen(&mut st.s, 0);
        st.s.tick(&Eingabe { auf: true, ..Eingabe::default() });
        lauf(&mut st.s, 60 * 6);
        f.von(&mut st, "peg_stand_treppe", a(&o, 7.4, 2.6, 14.6), a(&o, 0.8, 1.9, 10.0), 50.0)?;
    }
    // ---- its cabin on the ground
    if f.will("peg_kabine") {
        stellen(&mut st.s, 1);
        let o = iso(&st.s, i);
        f.von(&mut st, "peg_kabine_vorn", a(&o, 0.10, 3.35, 8.6), a(&o, -0.05, 2.75, 3.0), 68.0)?;
        f.von(&mut st, "peg_kabine_mitte", a(&o, 0.55, 3.30, 5.2), a(&o, -0.75, 2.75, 7.0), 70.0)?;
        f.von(&mut st, "peg_kabine_rechts", a(&o, -0.55, 3.30, 5.0), a(&o, 0.85, 2.75, 3.2), 70.0)?;
        f.von(&mut st, "peg_kabine_leitung", a(&o, -0.55, 3.35, -0.85), a(&o, 0.55, 2.80, 1.3), 68.0)?;
        f.von(&mut st, "peg_kabine_ruhe", a(&o, 0.10, 3.35, -1.1), a(&o, 0.0, 2.50, -3.6), 72.0)?;
        f.von(&mut st, "peg_kabine_cockpit", a(&o, 0.0, 3.30, 10.95), a(&o, 0.0, 2.85, 13.2), 72.0)?;
    }
    // ---- at the desks in the air
    if f.will("peg_pult") {
        stellen(&mut st.s, 2);
        f.spiel(&mut st, "peg_pult", [0.0, 0.0], 0.0)?;
        f.spiel(&mut st, "peg_pult_nah", [0.0, 0.0], 1.0)?;
        f.spiel(&mut st, "peg_pult_links", [30.0, 2.0], 1.0)?;
        f.spiel(&mut st, "peg_pult_rechts", [-30.0, 2.0], 1.0)?;
        f.spiel(&mut st, "peg_pult_oben", [-14.0, 22.0], 1.0)?;
        f.spiel(&mut st, "peg_pult_umsehen", [-80.0, 8.0], 0.0)?;
    }
    if f.will("peg_leitung") {
        stellen(&mut st.s, 3);
        f.spiel(&mut st, "peg_leitung", [0.0, 0.0], 0.0)?;
        f.spiel(&mut st, "peg_leitung_nah", [0.0, 0.0], 1.0)?;
        f.spiel(&mut st, "peg_leitung_tisch", [0.0, -26.0], 1.0)?;
    }
    if f.will("peg_flug") {
        stellen(&mut st.s, 5);
        f.spiel(&mut st, "peg_flug_aussen", [0.0, 0.0], 0.0)?;
        let o = iso(&st.s, i);
        f.von(&mut st, "peg_flug_seite", a(&o, 21.0, 9.0, 24.0), a(&o, 0.0, 3.0, 0.0), 52.0)?;
        f.von(&mut st, "peg_flug_unten", a(&o, 12.0, -13.0, 18.0), a(&o, 0.0, 2.5, 0.0), 55.0)?;
        st.s.tick(&Eingabe { platz: Some(0), ..Eingabe::default() });
        f.spiel(&mut st, "peg_flug_cockpit", [0.0, 0.0], 0.0)?;
    }
    if f.will("peg_landung") {
        stellen(&mut st.s, 6);
        f.spiel(&mut st, "peg_landung_cockpit", [0.0, 0.0], 0.0)?;
        let o = iso(&st.s, i);
        f.von(&mut st, "peg_landung_seite", a(&o, 24.0, 2.0, 22.0), a(&o, 0.0, 2.6, 0.0), 50.0)?;
    }
    // (the last: it is broken then)
    if f.will("peg_wrack") {
        for (k, ende, sekunden) in [(1, game2_core::panzer::Ende::Beschaedigt, 5), (2, game2_core::panzer::Ende::Ausgebrannt, 60)] {
            if let Some(g) = st.s.gefecht.as_mut() {
                g.panzer[i].schaden.ende = None;
                g.beenden(&mut st.s.sim, i, ende, k == 2);
            }
            lauf(&mut st.s, 60 * sekunden);
            let o = iso(&st.s, i);
            f.von(&mut st, &format!("peg_wrack_{k}"), a(&o, 24.0, 7.0, -24.0), a(&o, 0.0, 2.0, -3.0), 55.0)?;
        }
    }
    Ok(f.fehler)
}
