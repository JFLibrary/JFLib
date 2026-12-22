// t_jet_bilder -- (Munster) the jet, its airfield and the land from the air in pictures: game2 --munster-bilder DIR [--nur jet..]
//
//   stellen     puts the jet, the player in it, into a place of its flight: on its stand, on the runway, in the air, before the runway, behind
//               a helicopter, over a tank.  The window scripts use it as well (app.rs, `cmd 20 N`), for the pictures with the head-up display
//   bilder      the pictures without the window: from fixed places, over the jet's shoulder, the game's own views

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::bauart::Teil;
use game2_core::flugplatz::{self, BAHN_X, PLATZ_Y};
use game2_core::jet::Jet;
use game2_core::spiel::{Eingabe, Spiel};
use physics::math::sincos;
use physics::{Iso, Quat, Vec3};

use crate::bilder::{ansicht, aufloesung, speichern, Studio};
use crate::szene::{Tageszeit, Wetter};
use crate::out;

const GRAD: f64 = core::f64::consts::PI / 180.0;

fn nr(s: &Spiel) -> Option<usize> {
    s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.jet().is_some()))
}

fn mit(s: &mut Spiel, i: usize, f: impl FnOnce(&mut Jet)) {
    if let Some(j) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(i)).and_then(|p| p.flug.as_mut()).and_then(|f| f.jet.as_mut()) {
        f(j);
    }
}

pub fn iso(s: &Spiel, i: usize) -> Iso {
    s.gefecht.as_ref().map_or(Iso::IDENTITY, |g| g.panzer[i].lage(&s.sim))
}

/// to the right of north, up (degrees)
fn richtung(kurs: f64, hoch: f64) -> Vec3 {
    let ((s, c), (sh, ch)) = (sincos(kurs * GRAD), sincos(hoch * GRAD));
    Vec3::new(s * ch, sh, -c * ch)
}

/// a vehicle to a place: where its model stands, which way (degrees to the right of north, up, bank), how fast
pub(crate) fn setzen(s: &mut Spiel, i: usize, ort: Vec3, [kurs, hoch, quer]: [f64; 3], tempo: f64) {
    let Some((k, m)) = s.gefecht.as_ref().map(|g| (g.panzer[i].koerper, g.panzer[i].bau.mitte)) else { return };
    // (the model's front is +z: half a turn to the north; its right is -x)
    let rot = Quat::from_axis_angle(Vec3::Y, core::f64::consts::PI - kurs * GRAD).mul(Quat::from_axis_angle(Vec3::X, -hoch * GRAD)).mul(Quat::from_axis_angle(Vec3::Z, quer * GRAD));
    s.sim.set_iso(k, Iso::new(ort + rot.rotate(m), rot));
    s.sim.set_velocity(k, rot.rotate(Vec3::new(0.0, 0.0, 1.0)) * tempo, Vec3::ZERO);
}

/// the jet flies at once: there, so, its gear away (or out)
#[allow(clippy::too_many_arguments)]
pub fn fliegt(s: &mut Spiel, ort: Vec3, lage: [f64; 3], tempo: f64, hebel: f64, unten: bool, ziel: [f64; 2]) {
    let Some(i) = nr(s) else { return };
    setzen(s, i, ort, lage, tempo);
    if let Some(f) = s.gefecht.as_mut().and_then(|g| g.panzer[i].flug.as_mut()) {
        f.luft = true;
        f.dreht = 1.0;
    }
    mit(s, i, |j| {
        (j.hebel, j.fahrwerk, j.unten, j.boden) = (hebel, if unten { 1.0 } else { 0.0 }, unten, false);
        (j.gas, j.nb, j.anflug) = ([hebel.min(1.0); 2], [((hebel - 1.0) / 0.4).max(0.0); 2], false);
        j.ziel = richtung(ziel[0], ziel[1]);
        j.oben = Vec3::Y;
    });
}

pub fn lauf(s: &mut Spiel, n: u32, e: &Eingabe) {
    for _ in 0..n {
        s.tick(e);
    }
}

/// the player sits in the jet: 0 on its stand, 1 on the runway, 2 lifting off, 3 in a turn, 4 on the way in with the help, 5 rolling out, 6 behind
/// a helicopter, 7 a missile for what stands on the park, 8 a bomb, 9 high up -> there is one
pub fn stellen(s: &mut Spiel, wie: usize) -> bool {
    let Some(i) = nr(s) else { return false };
    let nichts = Eingabe::default();
    if s.gefecht.as_ref().is_none_or(|g| g.mein != i) || s.panzer().is_none() {
        s.benutzen(&format!("panzer:{i}"));
    }
    let waffe = |s: &mut Spiel, k: u8| s.tick(&Eingabe { waffe: Some(k), ..Eingabe::default() });
    match wie {
        1 | 2 => {
            setzen(s, i, Vec3::new(BAHN_X, PLATZ_Y + 0.03, 640.0), [0.0; 3], 0.0);
            mit(s, i, |j| j.ziel = richtung(0.0, 0.0));
            lauf(s, 60 * 5, &nichts);
            if wie == 2 {
                for _ in 0..60 * 14 {
                    let schnell = s.panzer().and_then(|p| p.jet()).is_some_and(|j| j.tempo > 70.0);
                    mit(s, i, |j| j.ziel = richtung(0.0, if schnell { 9.0 } else { 0.0 }));
                    s.tick(&Eingabe { vor: 1.0, ..nichts });
                    if s.panzer().and_then(|p| p.flug.as_ref()).is_some_and(|f| f.ueber > 7.0) {
                        break;
                    }
                }
            }
        }
        3 => {
            fliegt(s, Vec3::new(-500.0, 620.0, -300.0), [60.0, 4.0, 62.0], 190.0, 1.2, false, [128.0, 6.0]);
            lauf(s, 40, &nichts);
        }
        4 => {
            let a = flugplatz::anflug(Vec3::new(BAHN_X, 200.0, 3000.0), Vec3::new(0.0, 0.0, -1.0));
            fliegt(s, a.gleitweg(2600.0) + Vec3::new(38.0, 14.0, 0.0), [0.0, 1.5, 0.0], 84.0, 0.45, true, [-1.0, -3.0]);
            mit(s, i, |j| j.anflug = true);
            lauf(s, 50, &nichts);
        }
        5 => {
            setzen(s, i, Vec3::new(BAHN_X, PLATZ_Y + 0.04, 330.0), [0.0; 3], 66.0);
            if let Some(f) = s.gefecht.as_mut().and_then(|g| g.panzer[i].flug.as_mut()) {
                (f.luft, f.dreht) = (false, 1.0);
            }
            mit(s, i, |j| {
                (j.boden, j.hebel, j.gas, j.nb, j.fahrwerk, j.unten, j.schirm_da) = (true, 0.0, [0.1; 2], [0.0; 2], 1.0, true, true);
                j.ziel = richtung(0.0, 0.0);
            });
            s.tick(&Eingabe { kuppeln: true, ..nichts });
            lauf(s, 80, &nichts);
        }
        6 => {
            // a helicopter before it, for the gun
            fliegt(s, Vec3::new(-200.0, 260.0, 1100.0), [0.0, 0.0, 0.0], 140.0, 0.5, false, [0.0, 0.0]);
            let h = s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.flug.is_some() && p.jet().is_none()));
            if let Some(h) = h {
                setzen(s, h, Vec3::new(-140.0, 268.0, 200.0), [30.0, 0.0, 0.0], 0.0);
                if let Some(f) = s.gefecht.as_mut().and_then(|g| g.panzer[h].flug.as_mut()) {
                    f.in_der_luft();
                    f.hoehe = Some(255.0);
                }
            }
            waffe(s, 0);
            mit(s, i, |j| j.ziel = (Vec3::new(-140.0, 268.0, 200.0) - Vec3::new(-200.0, 262.0, 1100.0)).normalize_or_zero());
            lauf(s, 45, &nichts);
        }
        7 | 8 => {
            // the vehicles on the park before it: a missile that has one, a bomb that falls where nothing is
            fliegt(s, Vec3::new(-120.0, 520.0, 3300.0), [1.0, -6.0, 0.0], 190.0, 0.6, false, if wie == 7 { [2.5, -9.5] } else { [-22.0, -9.0] });
            waffe(s, if wie == 7 { 3 } else { 4 });
            lauf(s, 60 * 2, &nichts);
        }
        9 => {
            fliegt(s, Vec3::new(-3200.0, 5200.0, 4200.0), [75.0, 2.0, 0.0], 260.0, 1.0, false, [75.0, 2.0]);
            lauf(s, 60, &nichts);
        }
        _ => lauf(s, 60, &nichts),
    }
    true
}

/// the time of day of the pictures (`--zeit`)
pub(crate) fn zeit() -> Tageszeit {
    crate::arg("--zeit").and_then(|s| Tageszeit::aus(&s)).unwrap_or(Tageszeit::Morgen)
}

/// -> None: other pictures than the jet's are wanted as well; Some: how it ended
pub fn bilder(dir: &str) -> Option<i32> {
    let nur: Option<Vec<String>> = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect());
    let mein = |n: &str| n.starts_with("jet");
    if nur.as_ref().is_some_and(|l| !l.iter().any(|n| mein(n))) {
        return None;
    }
    let mut r = match lauf_bilder(dir.trim_end_matches(['/', '\\']), nur.as_deref()) {
        Ok(n) => i32::from(n > 0),
        Err(e) => {
            out(&format!("game2 --munster-bilder: {e}\n"));
            1
        }
    };
    if nur.as_ref().is_some_and(|l| l.iter().all(|n| mein(n))) {
        return Some(r);
    }
    r += crate::t_munster::uebrige(dir);
    Some(r.min(1))
}

pub(crate) struct Foto<'a> {
    pub(crate) dir: &'a str,
    pub(crate) nur: Option<&'a [String]>,
    pub(crate) w: u32,
    pub(crate) h: u32,
    pub(crate) fehler: u32,
}

impl Foto<'_> {
    pub(crate) fn will(&self, name: &str) -> bool {
        self.nur.is_none_or(|l| l.iter().any(|x| name.starts_with(x.as_str())))
    }

    /// a picture from a place in the world, after the last `bewegt` ticks have been drawn (what trails needs them)
    pub(crate) fn von(&mut self, st: &mut Studio, name: &str, auge: Vec3, ziel: Vec3, fov: f64) -> Result<(), String> {
        if !self.will(name) {
            return Ok(());
        }
        st.bild(zeit());
        let alt = st.sz.bild.fov;
        st.sz.bild.im_panzer = false;
        st.sz.bild.ansicht = ansicht(auge, ziel);
        st.sz.bild.fov = fov * GRAD;
        let img = st.bild_lesen(14)?;
        self.fehler += u32::from(!speichern(self.dir, name, &img, self.w, self.h));
        st.sz.bild.fov = alt;
        Ok(())
    }

    /// the game's own view from a seat
    pub(crate) fn sitz(&mut self, st: &mut Studio, name: &str, platz: usize) -> Result<(), String> {
        if !self.will(name) {
            return Ok(());
        }
        for k in 0..30 {
            st.tick(&Eingabe { platz: (k == 0).then_some(platz as u8), ..Eingabe::default() }, zeit())?;
        }
        let img = st.bild_lesen(1)?;
        self.fehler += u32::from(!speichern(self.dir, name, &img, self.w, self.h));
        Ok(())
    }
}

fn lauf_bilder(dir: &str, nur: Option<&[String]>) -> Result<u32, String> {
    let (w, h) = aufloesung();
    let t0 = plat::time_us();
    let mut st = Studio::munster(w, h)?;
    st.sz.bild.wetter = crate::arg("--wetter").and_then(|s| Wetter::aus(&s)).unwrap_or(Wetter::Klar);
    out(&format!("  bereit nach {:.1} s\n", (plat::time_us() - t0) as f64 / 1e6));
    let mut f = Foto { dir, nur, w, h, fehler: 0 };
    let i = nr(&st.s).ok_or("kein Jet auf dem Platz")?;
    lauf(&mut st.s, 60, &Eingabe::default());
    let o = iso(&st.s, i);
    let a = |o: &Iso, x: f64, y: f64, z: f64| o.transform_point(Vec3::new(x, y, z));
    let platz = |x: f64, y: f64, z: f64| Vec3::new(x, PLATZ_Y + y, z);
    // ---- the airfield
    f.von(&mut st, "jet_platz_vorfeld", platz(-930.0, 7.0, 470.0), platz(-985.0, 1.0, 405.0), 60.0)?;
    f.von(&mut st, "jet_platz_vorfeld_boden", platz(-1012.0, 1.7, 455.0), platz(-960.0, 4.0, 400.0), 62.0)?;
    f.von(&mut st, "jet_platz_bahn", platz(BAHN_X, 2.2, 780.0), platz(BAHN_X, 0.0, 200.0), 55.0)?;
    f.von(&mut st, "jet_platz_bahn_kopf", platz(BAHN_X - 60.0, 24.0, 860.0), platz(BAHN_X + 10.0, 0.0, 690.0), 60.0)?;
    f.von(&mut st, "jet_platz_rollweg", platz(-1030.0, 2.0, 300.0), platz(-1030.0, 1.0, 700.0), 55.0)?;
    f.von(&mut st, "jet_platz_luft", platz(-700.0, 220.0, 1000.0), platz(-1060.0, 0.0, 300.0), 60.0)?;
    f.von(&mut st, "jet_platz_anflug_2km", platz(BAHN_X, 105.0, 2800.0), platz(BAHN_X, 0.0, 500.0), 40.0)?;
    f.von(&mut st, "jet_platz_anflug_8km", platz(BAHN_X, 430.0, 8800.0), platz(BAHN_X, 0.0, 500.0), 30.0)?;
    // ---- the jet on its stand
    f.von(&mut st, "jet_stand_vorn", a(&o, -7.5, 2.0, 12.5), a(&o, 0.0, 1.9, 0.0), 50.0)?;
    f.von(&mut st, "jet_stand_seite", a(&o, 15.5, 2.2, 0.5), a(&o, 0.0, 2.2, 0.0), 55.0)?;
    f.von(&mut st, "jet_stand_heck", a(&o, 6.5, 3.2, -14.0), a(&o, 0.0, 2.2, -2.0), 50.0)?;
    f.von(&mut st, "jet_stand_lasten", a(&o, -5.5, 0.9, 5.5), a(&o, -1.5, 1.8, -1.0), 60.0)?;
    stellen(&mut st.s, 0);
    f.sitz(&mut st, "jet_cockpit_stand", 0)?;
    f.sitz(&mut st, "jet_aussen_stand", 2)?;
    // ---- the take-off
    if f.will("jet_start") {
        stellen(&mut st.s, 2);
        let hin = richtung(0.0, 9.0);
        mit(&mut st.s, i, |j| j.ziel = hin);
        for _ in 0..24 {
            st.tick(&Eingabe { vor: 1.0, platz: Some(2), ..Eingabe::default() }, zeit())?;
        }
        let o = iso(&st.s, i);
        f.von(&mut st, "jet_start", o.pos + Vec3::new(13.0, -4.0, 21.0), o.pos + Vec3::new(0.0, 1.5, -2.0), 52.0)?;
        f.von(&mut st, "jet_start_vorn", o.pos + Vec3::new(-12.0, -2.0, -26.0), o.pos + Vec3::new(0.0, 1.5, 0.0), 48.0)?;
        f.sitz(&mut st, "jet_start_aussen", 2)?;
        // (the gear on its way in)
        for (k, n) in ["jet_start_fahrwerk_1", "jet_start_fahrwerk_2"].into_iter().enumerate() {
            fliegt(&mut st.s, Vec3::new(BAHN_X, 160.0, -600.0), [0.0, 8.0, 0.0], 115.0, 1.2, true, [0.0, 12.0]);
            mit(&mut st.s, i, |j| (j.unten, j.fahrwerk) = (false, [0.62, 0.36][k]));
            st.tick(&Eingabe::default(), zeit())?;
            let o = iso(&st.s, i);
            f.von(&mut st, n, a(&o, 5.5, -2.5, 9.0), a(&o, 0.0, 1.2, 0.0), 50.0)?;
        }
    }
    // ---- in the air
    if f.will("jet_kurve") {
        stellen(&mut st.s, 3);
        for _ in 0..30 {
            st.tick(&Eingabe { platz: Some(2), ..Eingabe::default() }, zeit())?;
        }
        let o = iso(&st.s, i);
        f.von(&mut st, "jet_kurve", a(&o, -9.0, 7.0, 17.0), a(&o, 0.0, 1.0, 0.0), 52.0)?;
        f.von(&mut st, "jet_kurve_unten", a(&o, 6.0, -11.0, 13.0), a(&o, 0.0, 1.5, 0.0), 52.0)?;
        f.sitz(&mut st, "jet_kurve_aussen", 2)?;
        f.sitz(&mut st, "jet_kurve_cockpit", 0)?;
    }
    if f.will("jet_landung") {
        stellen(&mut st.s, 4);
        f.sitz(&mut st, "jet_landung_cockpit", 0)?;
        f.sitz(&mut st, "jet_landung_aussen", 2)?;
        let o = iso(&st.s, i);
        f.von(&mut st, "jet_landung_seite", o.pos + Vec3::new(17.0, 3.0, -12.0), o.pos + Vec3::new(0.0, 1.5, 0.0), 48.0)?;
        stellen(&mut st.s, 5);
        for _ in 0..40 {
            st.tick(&Eingabe { bremse: true, ..Eingabe::default() }, zeit())?;
        }
        let o = iso(&st.s, i);
        f.von(&mut st, "jet_landung_schirm", o.pos + Vec3::new(-19.0, 5.0, -6.0), o.pos + Vec3::new(0.0, 1.5, 9.0), 62.0)?;
        f.von(&mut st, "jet_landung_schirm_heck", o.pos + Vec3::new(9.0, 4.0, 44.0), o.pos + Vec3::new(0.0, 2.0, 6.0), 45.0)?;
    }
    // ---- flares, a missile that leaves, the gun
    if f.will("jet_waffen") {
        stellen(&mut st.s, 3);
        for k in 0..70 {
            st.tick(&Eingabe { nebel: k % 12 == 0, platz: Some(2), ..Eingabe::default() }, zeit())?;
        }
        let o = iso(&st.s, i);
        f.von(&mut st, "jet_waffen_fackeln", a(&o, 12.0, 9.0, 24.0), a(&o, 0.0, 0.0, -14.0), 58.0)?;
        stellen(&mut st.s, 7);
        for k in 0..42 {
            st.tick(&Eingabe { feuer: k == 0, platz: Some(2), ..Eingabe::default() }, zeit())?;
        }
        let o = iso(&st.s, i);
        f.von(&mut st, "jet_waffen_flugkoerper", a(&o, -9.0, 3.5, -16.0), a(&o, 0.0, 0.0, 30.0), 55.0)?;
        stellen(&mut st.s, 8);
        for k in 0..36 {
            st.tick(&Eingabe { feuer: k == 0, platz: Some(2), ..Eingabe::default() }, zeit())?;
        }
        let o = iso(&st.s, i);
        f.von(&mut st, "jet_waffen_bombe", a(&o, 11.0, 0.5, 9.0), a(&o, 0.0, -2.5, 0.0), 58.0)?;
    }
    // ---- the land from above
    for (name, hoch, kurs, neigt) in [("jet_land_0200", 200.0, 100.0, -5.0), ("jet_land_0800", 800.0, 140.0, -14.0), ("jet_land_1500", 1500.0, 300.0, -22.0), ("jet_land_3000", 3000.0, 60.0, -25.0), ("jet_land_6000", 6000.0, 45.0, -28.0), ("jet_land_rand", 900.0, 270.0, -6.0)] {
        let p = if name.ends_with("rand") { Vec3::new(-9500.0, hoch, 2500.0) } else { Vec3::new(-2600.0, hoch, 3400.0) };
        f.von(&mut st, name, p, p + richtung(kurs, neigt) * 100.0, 60.0)?;
    }
    f.von(&mut st, "jet_land_platz_oben", Vec3::new(-400.0, 2600.0, 2600.0), Vec3::new(-400.0, 0.0, 100.0), 60.0)?;
    f.von(&mut st, "jet_land_naht", Vec3::new(-1500.0, 160.0, 1500.0), Vec3::new(-400.0, 0.0, 1150.0), 60.0)?;
    // ---- what a frame costs: the apron, low and fast over the woods, high up
    if f.will("jet_kosten") {
        for (n, a, kurs, neigt) in [("Vorfeld", platz(-930.0, 7.0, 470.0), -130.0, -5.0), ("tief, 150 m", Vec3::new(-300.0, 165.0, 2900.0), 0.0, -4.0), ("600 m", Vec3::new(-2600.0, 600.0, 3400.0), 60.0, -10.0), ("3000 m", Vec3::new(-2600.0, 3000.0, 3400.0), 60.0, -25.0)] {
            let mut zeiten: Vec<(u64, u64)> = Vec::new();
            for k in 0..150 {
                st.s.tick(&Eingabe::default());
                st.bild(zeit());
                let weg = richtung(kurs, 0.0) * (if n == "Vorfeld" { 0.1 } else { 3.6 } * k as f64);
                st.sz.bild.im_panzer = false;
                st.sz.bild.ansicht = ansicht(a + weg, a + weg + richtung(kurs, neigt) * 100.0);
                let (_, v, b) = st.off.frame_zeiten(&st.dev, &mut st.sz, false).map_err(|e| format!("{e}"))?;
                if k >= 40 {
                    zeiten.push((v, b));
                }
            }
            let mitte = |f: fn(&(u64, u64)) -> u64, teil: usize| {
                let mut x: Vec<u64> = zeiten.iter().map(f).collect();
                x.sort_unstable();
                x[(x.len() - 1) * teil / 100] as f64 / 1000.0
            };
            out(&format!("  {n}: Vorbereiten {:.2} ms, Bild {:.2} ms (Median), {:.2} ms (95 von 100)\n", mitte(|t| t.0, 50), mitte(|t| t.1, 50), mitte(|t| t.1, 95)));
        }
    }
    // ---- hit: smoke from an engine; the seat; what is left of it
    if f.will("jet_ende") {
        stellen(&mut st.s, 3);
        if let Some(g) = st.s.gefecht.as_mut() {
            let p = &mut g.panzer[i];
            let k = p.bau.module.iter().position(|m| m.teil == Teil::Motor);
            if let Some(k) = k {
                p.schaden.teile[k] = 0.0;
            }
            p.schaden.brennt = 0.5;
        }
        for _ in 0..70 {
            st.tick(&Eingabe { platz: Some(2), ..Eingabe::default() }, zeit())?;
        }
        let o = iso(&st.s, i);
        f.von(&mut st, "jet_ende_brennt", a(&o, 13.0, 5.0, 16.0), a(&o, 0.0, 0.5, -8.0), 58.0)?;
        st.tick(&Eingabe { benutzen: true, ..Eingabe::default() }, zeit())?;
        st.tick(&Eingabe::default(), zeit())?;
        st.tick(&Eingabe { benutzen: true, ..Eingabe::default() }, zeit())?;
        for _ in 0..26 {
            st.tick(&Eingabe::default(), zeit())?;
        }
        if let Some(x) = st.s.schirm {
            f.von(&mut st, "jet_ende_sitz", x.ort + Vec3::new(8.0, 4.0, 12.0), x.ort + Vec3::new(0.0, 0.0, -4.0), 60.0)?;
        }
        for _ in 0..60 * 4 {
            st.tick(&Eingabe::default(), zeit())?;
        }
        if let Some(x) = st.s.schirm {
            f.von(&mut st, "jet_ende_schirm", x.ort + Vec3::new(9.0, 3.0, 14.0), x.ort + Vec3::new(0.0, 4.0, 0.0), 60.0)?;
        }
        f.sitz(&mut st, "jet_ende_schirm_spiel", 2)?;
        // (on until it lies)
        for _ in 0..60 * 90 {
            if st.s.gefecht.as_ref().is_some_and(|g| g.panzer[i].zerstoert() && g.panzer[i].lage(&st.s.sim).pos.y < 60.0 && st.s.sim.velocity(g.panzer[i].koerper).map_or(0.0, |v| v.0.length()) < 1.0) {
                break;
            }
            st.s.tick(&Eingabe::default());
        }
        let o = iso(&st.s, i);
        for _ in 0..120 {
            st.tick(&Eingabe::default(), zeit())?;
        }
        f.von(&mut st, "jet_ende_wrack", o.pos + Vec3::new(13.0, 7.0, 16.0), o.pos + Vec3::new(0.0, 0.5, 0.0), 55.0)?;
        f.von(&mut st, "jet_ende_wrack_weit", o.pos + Vec3::new(60.0, 40.0, 80.0), o.pos, 55.0)?;
    }
    Ok(f.fehler)
}
