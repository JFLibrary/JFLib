// t_rauch -- (engine wave 1) game2 --rauch-bilder DIR [--nur NAME,..] [--res WxH]: smoke, dust and fire over time, offscreen, drawn as the
// window draws them (a frame per tick, 60 a second, the anti-aliasing over time in its stride): per series one sheet of twelve moments,
// DIR/NAME.png, each moment half the resolution wide.  --einzeln: every moment as a picture of its own besides
//
//   the training area: knall (a tank's ammunition goes up), brand (a wreck burns), schuss and schuss_optik (the gun from outside and through
//   the sight), mg, einschlag (a shell in the earth), sprengung (a bursting shell), platte (a shell on armour), fahrt (dust behind the
//   tracks), rotor (a helicopter's wash), nebel and nebel_innen (a smoke screen from outside and from within); (2026-12-22) wand (a tank's own
//   launchers, as the one sees it that aims at it), heli (a helicopter takes off among smoke), fern (three wrecks burn far off over the heath)
//   the town (--welt must be all of it): kamin (a smoking chimney), daecher (the roofs from the market), strasse (a car on a road of gravel),
//   brunnen (the fountain's splashes)
//   game2 --rauch-bilder DIR --kosten [--nur stadt,schlacht,nebel,schlimm]: no pictures but what the smoke costs the GPU: the same places drawn
//   without it, with the layer at half the picture's size and at its own, by turns (schlimm: ten wrecks burn round the camera, among sixteen clouds)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::bauart::Art;
use game2_core::gefecht::{Vorfall, Was};
use game2_core::nebel::Nebelwolke;
use game2_core::panzer::Ende;
use game2_core::spiel::{Eingabe, DT};
use physics::{Iso, Quat, Vec3};

use crate::bilder::{ansicht, aufloesung, speichern, Studio};
use crate::out;
use crate::szene::Tageszeit;

/// the open heath where the series of the training area are taken
const PLATZ: [f64; 2] = [-640.0, 300.0];

/// where the camera stands; None: the game's own view
type Kamera = Option<(Vec3, Vec3, f64)>;

struct Lauf {
    st: Studio,
    dir: String,
    w: u32,
    h: u32,
    nur: Option<Vec<String>>,
    zeit: Tageszeit,
    /// the town's car on its way: where it began, which way, how far it has come (m), at which speed
    faehrt: Option<(Vec3, Vec3, f64, f64)>,
    fehler: u32,
}

impl Lauf {
    fn will(&self, n: &str) -> bool {
        self.nur.as_ref().is_none_or(|l| l.iter().any(|x| x == n))
    }

    /// a tick of the game and the frame of it
    fn tick(&mut self, e: &Eingabe, k: Kamera, lesen: bool) -> Result<Option<Vec<u8>>, String> {
        self.st.s.tick(e);
        self.st.bild(self.zeit);
        if let Some((von, weg, weit, v)) = self.faehrt.as_mut() {
            *weit += *v * DT;
            self.st.sz.bild.auto = Iso::new(*von + *weg * *weit, Quat::from_axis_angle(Vec3::Y, physics::math::atan2(-weg.x, -weg.z)));
        }
        if let Some((auge, ziel, fov)) = k {
            self.st.sz.bild.im_panzer = false;
            self.st.sz.bild.ansicht = ansicht(auge, ziel);
            self.st.sz.bild.fov = fov.to_radians();
        }
        self.st.off.frame(&self.st.dev, &mut self.st.sz, lesen).map_err(|e| format!("{e}"))
    }

    /// frames until the picture stands still
    fn ruhe(&mut self, n: u32, k: Kamera) -> Result<(), String> {
        for _ in 0..n {
            self.tick(&Eingabe::default(), k, false)?;
        }
        Ok(())
    }

    /// a sheet of the moments (seconds from now), `e` the player's hands in each tick
    fn reihe(&mut self, name: &str, k: Kamera, momente: &[f64], e: &dyn Fn(u32) -> Eingabe) -> Result<(), String> {
        let (w, h) = (self.w as usize, self.h as usize);
        let spalten = 4;
        let zeilen = momente.len().div_ceil(spalten);
        let (cw, ch) = (w / 2, h / 2);
        let mut blatt = alloc::vec![255u8; spalten * cw * zeilen * ch * 4];
        let mut tick = 0u32;
        for (i, m) in momente.iter().enumerate() {
            let soll = (m / DT + 0.5) as u32;
            let mut img = None;
            while tick <= soll {
                img = self.tick(&e(tick), k, tick == soll)?;
                tick += 1;
            }
            let Some(img) = img else { return Err(format!("{name}: zwei Momente in einem Takt")) };
            if crate::flag("--einzeln") {
                self.fehler += u32::from(!speichern(&self.dir, &format!("{name}_{i:02}"), &img, self.w, self.h));
            }
            let (ox, oy) = (i % spalten * cw, i / spalten * ch);
            for y in 0..ch {
                for x in 0..cw {
                    let q = ((oy + y) * spalten * cw + ox + x) * 4;
                    for c in 0..3 {
                        let a = |dx: usize, dy: usize| img[((2 * y + dy) * w + 2 * x + dx) * 4 + c] as u32;
                        blatt[q + c] = ((a(0, 0) + a(1, 0) + a(0, 1) + a(1, 1) + 2) / 4) as u8;
                    }
                }
            }
        }
        self.fehler += u32::from(!speichern(&self.dir, name, &blatt, (spalten * cw) as u32, (zeilen * ch) as u32));
        Ok(())
    }

    /// something happens now
    fn vorfall(&mut self, was: Was, ort: Vec3, normal: Vec3, richtung: Vec3, mass: f64) {
        if let Some(g) = self.st.s.gefecht.as_mut() {
            let nr = g.vorfaelle.iter().map(|v| v.nr).max().unwrap_or(0) + 1;
            g.vorfaelle.push(Vorfall { nr, was, ort, normal, richtung, panzer: None, mass, ladung: 0.0, gruppe: None, zu_fuss: false });
        }
    }

    /// vehicle number i of the fight onto the heath
    fn stellen(&mut self, i: usize, x: f64, z: f64, hoch: f64, gier: f64) -> Result<Iso, String> {
        let g = self.st.s.karte.as_ref().map(|k| k.gelaende.clone()).ok_or("kein Gelände")?;
        let o = Iso::new(g.ort(x, z) + Vec3::new(0.0, 0.05 + hoch, 0.0), Quat::from_axis_angle(Vec3::Y, gier));
        let (koerper, mitte) = self.st.s.gefecht.as_ref().map(|g| (g.panzer[i].koerper, g.panzer[i].bau.mitte)).ok_or("gefecht")?;
        self.st.s.sim.set_iso(koerper, Iso::new(o.transform_point(mitte), o.rot));
        self.st.s.sim.set_velocity(koerper, Vec3::ZERO, Vec3::ZERO);
        Ok(o)
    }

    /// so many vehicles that drive
    fn zu_land(&self, n: usize) -> Vec<usize> {
        self.st.s.gefecht.as_ref().map_or(Vec::new(), |g| g.panzer.iter().enumerate().filter(|(_, p)| p.flug.is_none() && !p.zerstoert() && p.bau.w.waffen.first().is_some_and(|w| w.kaliber > 60.0)).map(|(i, _)| i).take(n).collect())
    }

    /// vehicle number i burns out there
    fn brennen(&mut self, i: usize, x: f64, z: f64) -> Result<(), String> {
        self.stellen(i, x, z, 0.0, 0.7 * i as f64)?;
        if let Some(g) = self.st.s.gefecht.as_mut() {
            g.beenden(&mut self.st.s.sim, i, Ende::Ausgebrannt, false);
        }
        Ok(())
    }

    fn nummer(&self, art: &str) -> Result<usize, String> {
        self.st.s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art.datei() == art)).ok_or_else(|| format!("kein {art}"))
    }
}

/// twelve moments from a to b, close together at first
fn dicht(a: f64, b: f64) -> Vec<f64> {
    (0..12).map(|i| { let t = i as f64 / 11.0; a + (b - a) * t * t }).collect()
}

fn gleich(a: f64, b: f64) -> Vec<f64> {
    (0..12).map(|i| a + (b - a) * i as f64 / 11.0).collect()
}

fn munster(l: &mut Lauf) -> Result<(), String> {
    let nichts = |_: u32| Eingabe::default();
    let g = l.st.s.karte.as_ref().map(|k| k.gelaende.clone()).ok_or("kein Gelände")?;
    let [px, pz] = PLATZ;
    let hier = |x: f64, y: f64, z: f64| g.ort(px + x, pz + z) + Vec3::new(0.0, y, 0.0);
    for _ in 0..60 {
        l.st.s.tick(&Eingabe::default());
    }
    let leo = l.nummer(Art::Leopard.datei())?;
    let hoch = Vec3::Y;
    if l.will("sprengung") {
        let k = Some((hier(-13.0, 2.2, 15.0), hier(0.0, 2.6, 0.0), 55.0));
        l.ruhe(40, k)?;
        l.vorfall(Was::Sprengung, hier(0.0, 0.05, 0.0), hoch, -hoch, 7.0);
        l.reihe("sprengung", k, &dicht(0.034, 4.5), &nichts)?;
    }
    if l.will("einschlag") {
        let k = Some((hier(-7.0, 1.7, 8.0), hier(0.0, 1.0, 0.0), 55.0));
        l.ruhe(60, k)?;
        l.vorfall(Was::Einschlag, hier(0.0, 0.0, 0.0), hoch, Vec3::new(0.3, -0.4, -0.8).normalize_or_zero(), 1.0);
        l.reihe("einschlag", k, &dicht(0.034, 2.5), &nichts)?;
    }
    if l.will("platte") {
        let o = l.stellen(leo, px, pz, 0.0, 0.6)?;
        let k = Some((hier(-6.0, 2.2, 8.0), hier(0.0, 1.6, 0.0), 50.0));
        l.ruhe(60, k)?;
        l.vorfall(Was::Durchschlag, o.transform_point(Vec3::new(0.4, 1.6, 2.6)), o.rot.rotate(Vec3::new(0.0, 0.5, 0.86)), o.rot.rotate(Vec3::new(0.0, 0.0, -1.0)), 1.2);
        l.reihe("platte", k, &dicht(0.034, 2.0), &nichts)?;
    }
    if l.will("schuss") || l.will("schuss_optik") || l.will("mg") || l.will("fahrt") {
        l.stellen(leo, px, pz, 0.0, 0.0)?;
        l.st.s.benutzen(&format!("panzer:{leo}"));
        let k = Some((hier(-8.0, 2.6, 9.0), hier(0.0, 1.8, -4.0), 55.0));
        l.ruhe(90, k)?;
        l.tick(&Eingabe { platz: Some(1), ..Eingabe::default() }, k, false)?;
        if l.will("schuss") {
            let k = Some((hier(-11.0, 2.8, 13.0), hier(1.5, 2.0, 8.5), 58.0));
            l.ruhe(40, k)?;
            l.reihe("schuss", k, &dicht(0.034, 2.6), &|t| Eingabe { feuer: t == 0, ..Eingabe::default() })?;
            l.ruhe(60 * 7, k)?;
        }
        if l.will("schuss_optik") {
            l.ruhe(60, None)?;
            l.reihe("schuss_optik", None, &dicht(0.034, 2.0), &|t| Eingabe { feuer: t == 0, ..Eingabe::default() })?;
            l.ruhe(60 * 7, None)?;
        }
        if l.will("mg") {
            l.ruhe(30, k)?;
            l.reihe("mg", k, &gleich(0.1, 1.2), &|_| Eingabe { mg: true, ..Eingabe::default() })?;
        }
        if l.will("fahrt") {
            let k = Some((hier(-11.0, 2.4, -16.0), hier(0.0, 1.2, -8.0), 60.0));
            l.tick(&Eingabe { platz: Some(0), ..Eingabe::default() }, k, false)?;
            l.ruhe(30, k)?;
            l.reihe("fahrt", k, &gleich(0.5, 6.0), &|_| Eingabe { vor: 1.0, ..Eingabe::default() })?;
        }
        l.st.s.tick(&Eingabe { benutzen: true, ..Eingabe::default() });
        for _ in 0..60 {
            l.st.s.tick(&Eingabe::default());
        }
    }
    if l.will("knall") || l.will("brand") {
        l.stellen(leo, px, pz, 0.0, 0.9)?;
        let k = Some((hier(-17.0, 3.4, 20.0), hier(0.0, 4.6, 0.0), 58.0));
        l.ruhe(60, k)?;
        if let Some(g) = l.st.s.gefecht.as_mut() {
            g.beenden(&mut l.st.s.sim, leo, Ende::Ausgebrannt, true);
        }
        if l.will("knall") {
            l.reihe("knall", k, &[0.1, 0.45, 0.634, 0.667, 0.75, 0.9, 1.1, 1.4, 1.9, 2.6, 4.0, 6.0], &nichts)?;
        }
        if l.will("brand") {
            let k = Some((hier(-11.0, 2.2, 13.0), hier(0.5, 3.6, 0.0), 58.0));
            for _ in 0..60 * 6 {
                l.tick(&Eingabe::default(), k, false)?;
            }
            l.reihe("brand", k, &gleich(0.0, 5.5), &nichts)?;
        }
    }
    if l.will("rotor") {
        if let Some(i) = l.st.s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.flug.is_some())) {
            let (x, z) = (px + 40.0, pz - 60.0);
            let o = l.stellen(i, x, z, 0.0, 0.5)?;
            l.st.s.benutzen(&format!("panzer:{i}"));
            let a = |x: f64, y: f64, z: f64| o.transform_point(Vec3::new(x, y, z));
            let k = Some((a(-15.0, 3.0, 17.0), a(0.0, 2.0, 0.0), 58.0));
            for _ in 0..60 * 9 {
                l.tick(&Eingabe::default(), k, false)?;
            }
            l.reihe("rotor", k, &gleich(0.0, 4.4), &|_| Eingabe { bremse: true, ..Eingabe::default() })?;
            l.st.s.tick(&Eingabe { benutzen: true, ..Eingabe::default() });
        }
    }
    if l.will("nebel") || l.will("nebel_innen") {
        let wolken: Vec<Vec3> = (0..8).map(|i| hier(-60.0 + 9.0 * i as f64, 0.0, -40.0 - 2.0 * (i % 3) as f64)).collect();
        let k = Some((hier(-34.0, 2.4, -10.0), hier(-28.0, 3.0, -40.0), 60.0));
        l.ruhe(60, k)?;
        if let Some(g) = l.st.s.gefecht.as_mut() {
            g.nebel.extend(wolken.iter().map(|o| Nebelwolke::neu(*o)));
        }
        if l.will("nebel") {
            l.reihe("nebel", k, &dicht(0.05, 14.0), &nichts)?;
        } else {
            l.ruhe(60 * 8, k)?;
        }
        if l.will("nebel_innen") {
            if let Some(g) = l.st.s.gefecht.as_mut() {
                g.nebel.clear();
                g.nebel.extend(wolken.iter().map(|o| Nebelwolke::neu(*o)));
            }
            let k = Some((wolken[4] + Vec3::new(1.5, 1.8, 1.5), hier(-20.0, 2.2, -62.0), 60.0));
            l.ruhe(60 * 5, k)?;
            l.reihe("nebel_innen", k, &gleich(0.0, 5.5), &nichts)?;
        }
        if let Some(g) = l.st.s.gefecht.as_mut() {
            g.nebel.clear();
        }
        l.ruhe(60 * 12, k)?;
    }
    if l.will("wand") {
        // (a tank with launchers looks at the eye, 110 m off, and throws its grenades)
        let i = l.st.s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.flug.is_none() && !p.zerstoert() && p.bau.nebel.len() >= 6 && p.bau.w.waffen.first().is_some_and(|w| w.kaliber > 100.0))).ok_or("kein Werfer")?;
        // (beside what the other series have left)
        l.stellen(i, px - 50.0, pz, 0.0, 0.0)?;
        l.st.s.benutzen(&format!("panzer:{i}"));
        let k = Some((hier(-46.0, 2.3, 110.0), hier(-50.0, 1.8, 0.0), 24.0));
        l.ruhe(150, k)?;
        l.reihe("wand", k, &dicht(0.4, 26.0), &|t| Eingabe { nebel: t == 0, ..Eingabe::default() })?;
        l.st.s.tick(&Eingabe { benutzen: true, ..Eingabe::default() });
    }
    if l.will("heli") {
        if let Some(i) = l.st.s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.flug.is_some())) {
            let (x, z) = (px + 40.0, pz - 60.0);
            let o = l.stellen(i, x, z, 0.0, 0.5)?;
            l.st.s.benutzen(&format!("panzer:{i}"));
            let a = |x: f64, y: f64, z: f64| o.transform_point(Vec3::new(x, y, z));
            let k = Some((a(-26.0, 7.0, 30.0), a(0.0, 2.5, 0.0), 58.0));
            l.ruhe(60 * 2, k)?;
            // (seven clouds upwind, their smoke goes over it)
            for j in 0..7 {
                nebeln(l, g.ort(x - 14.0 + 4.0 * (j % 2) as f64 - 2.0 * j as f64, z - 24.0 + 6.0 * j as f64));
            }
            l.ruhe(60 * 4, k)?;
            l.reihe("heli", k, &gleich(0.0, 11.0), &|t| Eingabe { bremse: t > 300, ..Eingabe::default() })?;
            l.st.s.tick(&Eingabe { benutzen: true, ..Eingabe::default() });
        }
    }
    if l.will("fern") {
        let wracks = l.zu_land(3);
        for (j, i) in wracks.into_iter().enumerate() {
            l.brennen(i, px - 60.0 + 75.0 * j as f64, pz - 230.0 + 60.0 * (j % 2) as f64)?;
        }
        // (away from what the other series have left on the spot)
        let k = Some((hier(-30.0, 2.6, -18.0), hier(-4.0, 24.0, -248.0), 55.0));
        l.ruhe(60 * 16, k)?;
        l.reihe("fern", k, &gleich(0.0, 22.0), &nichts)?;
    }
    Ok(())
}

/// a smoke grenade has just burst there
fn nebeln(l: &mut Lauf, o: Vec3) {
    if let Some(g) = l.st.s.gefecht.as_mut() {
        g.nebel.push(Nebelwolke::neu(o));
    }
}

/// the GPU's time of a place without smoke, with it, with its layer as large as the picture: by turns over the game's next ticks
fn kosten_hier(l: &mut Lauf, name: &str, k: Kamera) -> Result<(), String> {
    let e = |e: gpu::GpuError| format!("{e}");
    let ts = l.st.dev.create_timestamps(2).map_err(e)?;
    let fein = l.st.sz.rauch_fein(None).map_err(e)?.ok_or("kein Rauch auf dieser Stufe")?;
    let mut voll = fein;
    voll.half = false;
    let arten = [None, Some(fein), Some(voll)];
    let mut ms: [Vec<f64>; 3] = Default::default();
    for n in 0..3 * 90 {
        l.st.s.tick(&Eingabe::default());
        l.st.bild(l.zeit);
        if let Some((auge, ziel, fov)) = k {
            l.st.sz.bild.im_panzer = false;
            l.st.sz.bild.ansicht = ansicht(auge, ziel);
            l.st.sz.bild.fov = fov.to_radians();
        }
        l.st.sz.rauch_fein(arten[n % 3]).map_err(e)?;
        let t = l.st.off.frame_gpu(&l.st.dev, &mut l.st.sz, &ts).map_err(e)?;
        if n >= 30 {
            ms[n % 3].push(t);
        }
    }
    l.st.sz.rauch_fein(Some(fein)).map_err(e)?;
    // (the quietest tenth: what other programs have the GPU do at the same time counts in none of it)
    let [ohne, halb, ganz] = ms.map(|mut v| { v.sort_by(f64::total_cmp); (v[v.len() / 2], v[v.len() * 95 / 100], v[v.len() / 10]) });
    out(&format!("  {name}: ohne {:.2} ms, Rauch +{:.2} (95 %: {:.2} gegen {:.2}), die Schicht in voller Größe +{:.2} (95 %: {:.2}); das ruhigste Zehntel: ohne {:.2}, Rauch +{:.2}, voll +{:.2}\n",
        ohne.0, halb.0 - ohne.0, halb.1, ohne.1, ganz.0 - ohne.0, ganz.1, ohne.2, halb.2 - ohne.2, ganz.2 - ohne.2));
    Ok(())
}

fn kosten_munster(l: &mut Lauf) -> Result<(), String> {
    if l.will("nebel") {
        let g = l.st.s.karte.as_ref().map(|k| k.gelaende.clone()).ok_or("kein Gelände")?;
        let hier = |x: f64, y: f64, z: f64| g.ort(PLATZ[0] + x, PLATZ[1] + z) + Vec3::new(0.0, y, 0.0);
        let wolken: Vec<Vec3> = (0..8).map(|i| hier(-60.0 + 9.0 * i as f64, 0.0, -40.0 - 2.0 * (i % 3) as f64)).collect();
        for (name, k) in [("acht Nebelwolken von außen", (hier(-34.0, 2.4, -10.0), hier(-28.0, 3.0, -40.0), 60.0)), ("mitten darin", (wolken[4] + Vec3::new(1.5, 1.8, 1.5), hier(-20.0, 2.2, -62.0), 60.0))] {
            if let Some(g) = l.st.s.gefecht.as_mut() {
                g.nebel.clear();
                g.nebel.extend(wolken.iter().map(|o| Nebelwolke::neu(*o)));
            }
            l.ruhe(60 * 8, Some(k))?;
            kosten_hier(l, name, Some(k))?;
        }
        if let Some(g) = l.st.s.gefecht.as_mut() {
            g.nebel.clear();
        }
    }
    if l.will("schlimm") {
        // (all of it upwind of the camera within fifty metres: its smoke goes over it)
        let (px, pz) = (PLATZ[0], PLATZ[1]);
        for (j, i) in l.zu_land(10).into_iter().enumerate() {
            l.brennen(i, px - 46.0 + 9.0 * (j % 4) as f64, pz - 40.0 + 9.0 * j as f64)?;
        }
        let g = l.st.s.karte.as_ref().map(|k| k.gelaende.clone()).ok_or("kein Gelände")?;
        let hier = |x: f64, y: f64, z: f64| g.ort(px + x, pz + z) + Vec3::new(0.0, y, 0.0);
        for (name, ziel) in [("zehn Wracks und sechzehn Nebelwolken, gegen den Wind", hier(-40.0, 4.0, -20.0)), ("quer dazu", hier(-16.0, 4.0, 40.0)), ("aus 200 m", hier(0.0, 0.0, 0.0))] {
            let auge = if name == "aus 200 m" { hier(150.0, 2.4, -130.0) } else { hier(0.0, 1.8, 0.0) };
            let k = Some((auge, ziel, 60.0));
            l.ruhe(60 * 9, k)?;
            for j in 0..16 {
                nebeln(l, hier(-34.0 + 9.0 * (j % 4) as f64, 0.0, -30.0 + 14.0 * (j / 4) as f64 + 3.0 * (j % 2) as f64));
            }
            l.ruhe(60 * 5, k)?;
            kosten_hier(l, name, k)?;
        }
    }
    if l.will("schlacht") {
        l.st.s.tick(&Eingabe { gefecht: true, ..Eingabe::default() });
        for k in 0..5 {
            for _ in 0..if k == 0 { 60 * 72 } else { 60 * 14 } {
                l.st.s.tick(&Eingabe::default());
            }
            let Some(q) = l.st.s.gefecht.as_ref() else { break };
            // (behind a vehicle of one side that has the nearest of the other before it)
            let da: Vec<(Vec3, u8)> = q.panzer.iter().filter(|p| !p.zerstoert() && p.flug.is_none()).map(|p| (p.lage(&l.st.s.sim).pos, p.seite)).collect();
            let paar = da.iter().flat_map(|a| da.iter().map(move |b| (a, b))).filter(|(a, b)| a.1 != b.1).min_by(|x, y| (x.0.0 - x.1.0).length().total_cmp(&(y.0.0 - y.1.0).length()));
            let Some((a, b)) = paar else { break };
            let hin = (b.0 - a.0).normalize_or_zero();
            let kam = Some((a.0 - hin * 13.0 + Vec3::new(0.0, 4.6, 0.0), a.0 + hin * 30.0 + Vec3::new(0.0, 1.4, 0.0), 52.0));
            l.ruhe(60 * 4, kam)?;
            kosten_hier(l, &format!("Schlacht nach {} s", 72 + 18 * k), kam)?;
        }
    }
    Ok(())
}

fn kosten_stadt(l: &mut Lauf) -> Result<(), String> {
    for (name, eye, ziel) in crate::ansichten::ORTE.into_iter().filter(|o| ["markt_west", "kirche", "von_oben"].contains(&o.0)) {
        let (a, z) = (Vec3::from(eye), Vec3::from(ziel));
        crate::ansichten::hinstellen(&mut l.st.sz, &l.st.dev, &mut l.st.off, a, z)?;
        let k = Some((a, z, 60.0));
        l.ruhe(60, k)?;
        kosten_hier(l, name, k)?;
    }
    Ok(())
}

/// the series of the town
const STADT: [&str; 4] = ["kamin", "daecher", "strasse", "brunnen"];

fn stadt(l: &mut Lauf) -> Result<(), String> {
    let nichts = |_: u32| Eingabe::default();
    let markt = Vec3::new(-262.0, 0.0, -30.0);
    let flach = |p: Vec3| (Vec3::new(p.x, 0.0, p.z) - markt).length();
    let kamin = crate::stadtrauch::rauchende().into_iter().min_by(|a, b| flach(*a).total_cmp(&flach(*b))).ok_or("kein Schornstein raucht")?;
    for (name, auge, ziel, fov, lang) in [
        ("kamin", kamin + Vec3::new(9.0, 1.5, 9.0), kamin + Vec3::new(0.5, 2.2, 0.0), 50.0, 9.0),
        ("daecher", Vec3::new(-330.0, 30.0, 40.0), Vec3::new(-255.0, 12.0, -50.0), 60.0, 16.0),
        ("brunnen", Vec3::new(-256.5, 1.7, -26.5), Vec3::new(-262.0, 0.9, -30.0), 45.0, 2.0),
        ("strasse", Vec3::new(123.0, 1.9, 62.0), Vec3::new(129.0, 1.0, 90.0), 60.0, 5.5),
    ] {
        if !l.will(name) {
            continue;
        }
        let k = Some((auge, ziel, fov));
        crate::ansichten::hinstellen(&mut l.st.sz, &l.st.dev, &mut l.st.off, auge, ziel)?;
        if name == "strasse" {
            // (the road to Erlenried, gravel: past the camera)
            let (a, b) = (Vec3::new(100.0, 0.0, -45.0), Vec3::new(140.0, 0.0, 150.0));
            let weg = (b - a).normalize_or_zero();
            l.faehrt = Some((a + weg * 85.0 + Vec3::new(0.0, game2_core::spiel::AUTO_HOCH + 2.0 * game2_core::verkehr::FAHRBAHN, 0.0), weg, 0.0, 9.0));
        }
        l.ruhe(60, k)?;
        l.reihe(name, k, &gleich(0.0, lang), &nichts)?;
        l.faehrt = None;
    }
    Ok(())
}

fn laufen(dir: &str) -> Result<u32, String> {
    let (w, h) = aufloesung();
    let nur: Option<Vec<String>> = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect());
    let zeit = if crate::flag("--abend") { Tageszeit::Abend } else { Tageszeit::Morgen };
    let kosten = crate::flag("--kosten");
    let in_stadt = |n: &str| if kosten { n == "stadt" } else { STADT.contains(&n) };
    let mut fehler = 0;
    // (each part only where something of it is wanted: both take their time to load)
    for die_stadt in [false, true] {
        if nur.as_ref().is_some_and(|n| !n.iter().any(|x| in_stadt(x) == die_stadt)) {
            continue;
        }
        let st = if die_stadt { Studio::neu(w, h)? } else { Studio::munster(w, h)? };
        let mut l = Lauf { st, dir: String::from(dir), w, h, nur: nur.clone(), zeit, faehrt: None, fehler: 0 };
        match (die_stadt, kosten) {
            (false, false) => munster(&mut l)?,
            (false, true) => kosten_munster(&mut l)?,
            (true, false) => stadt(&mut l)?,
            (true, true) => kosten_stadt(&mut l)?,
        }
        fehler += l.fehler;
    }
    Ok(fehler)
}

pub fn run(dir: &str) -> i32 {
    match laufen(dir.trim_end_matches(['/', '\\'])) {
        Ok(n) => i32::from(n > 0),
        Err(e) => {
            out(&format!("game2 --rauch-bilder: {e}\n"));
            1
        }
    }
}
