// bilder_fahrten -- (wave 5, part 2) game2 --fahrten-bilder DIR [--nur NAME,..] [--res WxH]: pictures of the errands, the taxi and the
// tram shift offscreen, the whole town with its people and traffic around them (--welt build/game2-stadt): the board at the
// workshop, the goods beside their owner, in the player's hands standing and walking, on the back seat; somebody at the kerb with
// the arm up, getting in, sitting, getting out; the country road; the town's plan as a picture

use alloc::format;
use alloc::string::String;

use physics::CharacterState;
use game2_core::fahrten::{Lauf, Wo};
use game2_core::spiel::{Eingabe, Modus, Spiel, AUTO_HOCH};
use game2_core::taxi;
use physics::math::sincos;
use physics::{Iso, Quat, Vec3};

use crate::bilder::{ansicht, aufloesung, speichern, Studio};
use crate::out;
use crate::szene::{LebenBild, Tageszeit};

fn gewaehlt(name: &str) -> bool {
    crate::arg("--nur").is_none_or(|n| n.split(',').any(|x| name.starts_with(x)))
}

/// the car somewhere, at rest
pub fn wagen_hin(s: &mut Spiel, ort: Vec3, gier: f64) {
    let k = s.wagen.koerper;
    s.sim.set_iso(k, Iso::new(ort + Vec3::new(0.0, AUTO_HOCH, 0.0), Quat::from_axis_angle(Vec3::Y, gier)));
    s.sim.set_velocity(k, Vec3::ZERO, Vec3::ZERO);
}

struct Atelier {
    st: Studio,
    dir: String,
    zeit: Tageszeit,
}

impl Atelier {
    /// the cells around a point in, the player there
    fn hin(&mut self, p: Vec3) -> Result<(), String> {
        self.st.s.modus = Modus::ZuFuss;
        self.st.s.figur = CharacterState::new(p);
        for _ in 0..4000 {
            self.st.sz.streamen(p);
            self.st.zeichnen()?;
            if self.st.sz.alles_da(p) {
                return Ok(());
            }
        }
        Err(String::from("die Zellen kommen nicht"))
    }

    fn ticken(&mut self, n: u32, e: &Eingabe) {
        for _ in 0..n {
            self.st.s.tick(e);
            // (the gait goes on with every tick)
            self.st.bild(self.zeit);
        }
    }

    /// a picture of the state now from a fixed eye, or (None) from the game's camera
    fn schuss(&mut self, name: &str, auge: Option<(Vec3, Vec3, f64)>) -> Result<(), String> {
        self.st.bild(self.zeit);
        let alt = self.st.sz.bild.fov;
        if let Some((eye, ziel, fov)) = auge {
            self.st.sz.bild.ansicht = ansicht(eye, ziel);
            self.st.sz.bild.fov = fov * core::f64::consts::PI / 180.0;
        }
        let a = self.st.sz.bild.ansicht;
        self.st.sz.bild.leben = LebenBild::von(&self.st.s);
        self.st.sz.bild.leben.leute.sehen(a.eye, a.forward);
        let img = self.st.bild_lesen(14)?;
        self.st.sz.bild.fov = alt;
        let (w, h) = aufloesung();
        if speichern(&self.dir, name, &img, w, h) { Ok(()) } else { Err(format!("{name} lässt sich nicht schreiben")) }
    }

    fn lauf(&mut self, name: &str, wo: Wo) -> Result<usize, String> {
        let f = self.st.s.fahrten.as_mut().ok_or("keine Fahrten")?;
        let b = f.daten.boten.iter().position(|b| b.name == name).ok_or("den Botengang gibt es nicht")?;
        f.lauf = None;
        self.st.s.fahrten_ereignis(&format!("bote.{name}"));
        let f = self.st.s.fahrten.as_mut().ok_or("keine Fahrten")?;
        f.lauf = Some(Lauf { bote: b as u8, wo });
        Ok(b)
    }

    fn stelle(&self, b: usize) -> Result<(Vec3, f64), String> {
        let f = self.st.s.fahrten.as_ref().ok_or("keine Fahrten")?;
        let s = &f.daten.stellen[f.daten.boten[b].von as usize];
        Ok((s.ort, s.gier))
    }
}

fn bilder(dir: &str) -> Result<(), String> {
    let (w, h) = aufloesung();
    let mut st = Studio::neu(w, h)?;
    let welt = crate::welt::Welt::laden(&crate::welt::ordner().ok_or("keine gebackene Welt")?)?;
    st.s = crate::t_fahrten::stadt_spiel(&welt, true)?;
    let mut a = Atelier { st, dir: String::from(dir), zeit: Tageszeit::Morgen };
    let vor = |p: Vec3, gier: f64, weit: f64, quer: f64, hoch: f64| {
        let (s, c) = sincos(gier);
        p + Vec3::new(-s * weit + c * quer, hoch, -c * weit - s * quer)
    };
    let o = a.st.s.orte.werkstatt.clone();
    // ---- the country road
    if gewaehlt("land") {
        for (name, eye, ziel) in [
            ("land_stadtrand", [163.0, 2.2, 250.0], [200.0, -2.0, 330.0]),
            ("land_mitte", [250.0, 2.2, 497.0], [300.0, 0.0, 600.0]),
            ("land_weiler", [360.0, 2.2, 680.0], [440.0, 0.0, 760.0]),
            ("land_oben", [250.0, 40.0, 470.0], [330.0, 0.0, 650.0]),
        ] {
            let e = Vec3::new(eye[0], eye[1], eye[2]);
            a.hin(e)?;
            a.schuss(name, Some((e, Vec3::new(ziel[0], ziel[1], ziel[2]), 55.0)))?;
        }
    }
    // ---- the board
    if gewaehlt("tafel") {
        let t = o.welt(Vec3::new(2.20, 1.5, 0.30));
        a.hin(o.welt(Vec3::new(3.6, 0.02, 2.4)))?;
        a.ticken(30, &Eingabe::default());
        a.schuss("tafel", Some((o.welt(Vec3::new(1.4, 1.7, 2.6)), t, 45.0)))?;
        a.schuss("tafel_nah", Some((o.welt(Vec3::new(2.20, 1.6, 1.35)), t, 50.0)))?;
        a.schuss("tafel_haus", Some((o.welt(Vec3::new(0.5, 1.7, 8.0)), t, 50.0)))?;
    }
    // ---- each of the goods: beside its owner, in the hands
    for (ware, bote) in [("sack", "mehl"), ("korb", "arznei"), ("kiste", ""), ("uhr", "")] {
        if !gewaehlt(ware) {
            continue;
        }
        let bote = {
            let d = &a.st.s.fahrten.as_ref().ok_or("keine Fahrten")?.daten;
            let i = d.waren.iter().position(|w| w.name == ware).ok_or("die Ware gibt es nicht")?;
            d.boten.iter().find(|b| if bote.is_empty() { b.ware as usize == i } else { b.name == bote }).map(|b| b.name.clone()).ok_or("kein Botengang damit")?
        };
        let b = a.lauf(&bote, Wo::Dort)?;
        let (p, gier) = a.stelle(b)?;
        let da = vor(p, gier, 2.2, 0.6, 0.02);
        a.hin(da)?;
        a.ticken(150, &Eingabe::default());
        a.schuss(&format!("{ware}_dort"), Some((vor(p, gier, 2.6, -1.0, 1.6), p + Vec3::new(0.0, 0.75, 0.0), 50.0)))?;
        // in the hands, standing: from before, from the side, close by; from the game's camera; walking
        a.lauf(&bote, Wo::Hand)?;
        a.ticken(20, &Eingabe::default());
        for (n, takte, e) in [("steht", 1, Eingabe::default()), ("geht", 95, Eingabe { vor: 0.6, ..Eingabe::default() }), ("geht2", 14, Eingabe { vor: 0.6, ..Eingabe::default() })] {
            a.ticken(takte, &e);
            let (f, g) = (a.st.s.figur.position, a.st.s.gier);
            a.schuss(&format!("{ware}_{n}_vorn"), Some((vor(f, g, 1.9, 0.9, 1.45), f + Vec3::new(0.0, 1.0, 0.0), 42.0)))?;
            a.schuss(&format!("{ware}_{n}_seite"), Some((vor(f, g, 0.2, 2.1, 1.35), f + Vec3::new(0.0, 1.0, 0.0), 42.0)))?;
        }
        a.schuss(&format!("{ware}_spiel"), None)?;
        a.st.s.fahrten.as_mut().ok_or("keine Fahrten")?.lauf = None;
    }
    // ---- on the back seat, and somebody beside it; the car in the lane before the workshop's lane
    if gewaehlt("wagen") || gewaehlt("taxi") {
        let l = a.st.s.auto_lage();
        a.hin(l.transform_point(Vec3::new(-1.9, -AUTO_HOCH + 0.05, 0.4)))?;
        a.lauf("mehl", Wo::Wagen)?;
        a.ticken(60, &Eingabe::default());
        let m = |l: &Iso, p: [f64; 3]| l.transform_point(Vec3::new(p[0], p[1] - AUTO_HOCH, p[2]));
        let l = a.st.s.auto_lage();
        if gewaehlt("wagen") {
            for ware in ["mehl", "arznei"] {
                a.lauf(ware, Wo::Wagen)?;
                a.schuss(&format!("wagen_{ware}_seite"), Some((m(&l, [-2.3, 1.9, 0.6]), m(&l, [0.0, 1.0, 0.9]), 40.0)))?;
                a.schuss(&format!("wagen_{ware}_hinten"), Some((m(&l, [1.2, 2.3, 3.4]), m(&l, [0.0, 1.0, 0.9]), 40.0)))?;
            }
        }
        a.st.s.fahrten.as_mut().ok_or("keine Fahrten")?.lauf = None;
    }
    if gewaehlt("taxi") {
        a.taxi()?;
    }
    if gewaehlt("plan") {
        let p = crate::stadtplan::Plan::lesen()?;
        let t0 = plat::time_us();
        let s = p.probe(1500);
        out(&format!("  der Plan gemalt in {:.1} ms\n", (plat::time_us() - t0) as f64 / 1000.0));
        let (w, h, zeile) = (s.w as usize, s.h as usize, s.stride as usize);
        let img: alloc::vec::Vec<u8> = (0..h).flat_map(|y| s.px[y * zeile..y * zeile + 4 * w].iter().copied()).collect();
        speichern(dir, "plan", &img, w as u32, h as u32);
    }
    Ok(())
}

impl Atelier {
    /// somebody waves, gets in, sits, gets out: the taxi's state set to it
    fn taxi(&mut self) -> Result<(), String> {
        self.st.s.story.state.flags.insert("fahrten.frei".into());
        let (ort, gier, tuer) = {
            let d = &self.st.s.fahrten.as_ref().ok_or("keine Fahrten")?.daten;
            let h = &d.halte[4];
            (h.ort, h.gier, h.tuer)
        };
        out(&format!("  der Halt bei ({:.1}, {:.1}), die Tür ({:.1}, {:.1})\n", ort.x, ort.z, tuer.x, tuer.z));
        self.hin(ort + Vec3::new(0.0, 0.05, 0.0))?;
        // the lane beside the kerb: the car in it, the guest 1 m behind its middle
        let n = self.st.s.fahrten.as_ref().ok_or("keine Fahrten")?.netz.clone();
        let (sp, _) = game2_core::wegweiser::spuren_bei(&n, ort);
        let w = sp.iter().map(|p| n.weg(game2_core::netz::Stueck::Spur(p.spur)).naechster([ort.x, ort.z])).filter(|q| q.rechts > 0.0).min_by(|x, y| x.abstand.total_cmp(&y.abstand)).ok_or("keine Spur")?;
        let _ = gier;
        let (p, r) = sp.iter().map(|p| n.weg(game2_core::netz::Stueck::Spur(p.spur))).map(|weg| (weg.naechster([ort.x, ort.z]), weg)).find(|x| x.0.s == w.s && x.0.abstand == w.abstand).map(|x| x.1.bei(w.s)).ok_or("keine Spur")?;
        let g = physics::math::atan2(-r[0], -r[1]);
        // (30 m back along it first: they raise the arm)
        wagen_hin(&mut self.st.s, Vec3::new(p[0] - r[0] * 16.0, -0.1, p[1] - r[1] * 16.0), g);
        self.st.s.modus = Modus::ImAuto;
        let takt = self.st.s.takt;
        let f = self.st.s.fahrten.as_mut().ok_or("keine Fahrten")?;
        let d = f.daten.clone();
        f.taxi.hinstellen(&mut self.st.s.sim, &d, 4, 9, (game2_core::passanten::Art::Dame, 7), takt);
        self.ticken(70, &Eingabe::default());
        self.schuss("taxi_winkt", Some((ort + Vec3::new(r[0] * -4.0 - r[1] * -2.0, 1.6, r[1] * -4.0 + r[0] * -2.0), ort + Vec3::new(0.0, 1.0, 0.0), 45.0)))?;
        self.schuss("taxi_winkt_spiel", None)?;
        wagen_hin(&mut self.st.s, Vec3::new(p[0], -0.1, p[1]), g);
        let bremse = Eingabe { bremse: true, ..Eingabe::default() };
        let mut t = 0;
        for (soll, name) in [(20u32, "auf"), (50, "tritt"), (78, "herein"), (100, "setzt"), (131, "sitzt")] {
            loop {
                self.ticken(1, &bremse);
                t += 1;
                let f = self.st.s.fahrten.as_ref().and_then(|f| f.taxi.fahrt);
                match f.map(|f| f.phase) {
                    Some(taxi::Phase::Steigt(n)) if n >= soll => break,
                    Some(taxi::Phase::Sitzt) => break,
                    _ if t > 1500 => return Err(format!("steigt nicht ein: {f:?}")),
                    _ => {}
                }
            }
            let l = self.st.s.auto_lage();
            let m = |p: [f64; 3]| l.transform_point(Vec3::new(p[0], p[1] - AUTO_HOCH, p[2]));
            self.schuss(&format!("taxi_{name}"), Some((m([3.4, 1.9, 2.4]), m([0.5, 0.95, 0.7]), 42.0)))?;
        }
        self.ticken(60, &bremse);
        let l = self.st.s.auto_lage();
        let m = |p: [f64; 3]| l.transform_point(Vec3::new(p[0], p[1] - AUTO_HOCH, p[2]));
        self.schuss("taxi_drin_rechts", Some((m([2.4, 1.7, 0.6]), m([0.2, 1.2, 1.0]), 38.0)))?;
        self.schuss("taxi_drin_vorn", Some((m([1.2, 2.2, -1.2]), m([0.25, 1.1, 1.1]), 42.0)))?;
        self.schuss("taxi_drin_oben", Some((m([0.9, 3.2, 2.6]), m([0.2, 1.0, 0.9]), 38.0)))?;
        self.schuss("taxi_spiel", None)?;
        Ok(())
    }
}

pub fn run(dir: &str) -> i32 {
    match bilder(dir.trim_end_matches(['/', '\\'])) {
        Ok(()) => 0,
        Err(e) => {
            out(&format!("game2 --fahrten-bilder: {e}\n"));
            1
        }
    }
}
