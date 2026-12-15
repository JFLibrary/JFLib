// bilder_verkehr -- (wave 5) pictures of the tram and the traffic offscreen: game2 --verkehr-bilder DIR [--nur NAME,..] [--res WxH]
// [--welt build/game2-stadt], morning and evening, in the baked town on a bare plate at the road's height (nothing walks here, so
// the cells' collision is not needed).  The game runs until the tram or a vehicle is where a picture wants it.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bahn::{Bahn, Phase};
use game2_core::spiel::{Eingabe, Spiel};
use physics::Vec3;

use crate::bilder::{ansicht, aufloesung, device, speichern, Off};
use crate::out;
use crate::szene::{LebenBild, Moment, Szene, Tageszeit};
use crate::welt::Welt;

struct Studio {
    dev: gpu::Device,
    s: Spiel,
    sz: Szene,
    off: Off,
    dir: String,
    nur: Option<Vec<String>>,
    fehler: u32,
}

impl Studio {
    fn bahn(&mut self) -> &mut Bahn {
        &mut self.s.leben.as_mut().unwrap_or_else(|| unreachable!()).bahn
    }

    fn will(&self, name: &str) -> bool {
        self.nur.as_ref().is_none_or(|n| n.iter().any(|x| name.starts_with(x.as_str())))
    }

    /// the figure out of the pictures, the focus (and with it the cells) at a place
    fn fokus(&mut self, p: Vec3) {
        self.s.figur = physics::CharacterState::new(Vec3::new(p.x, -0.15, p.z));
    }

    /// ticks until something holds
    fn bis(&mut self, max: u32, f: &dyn Fn(&Spiel) -> bool) -> bool {
        for _ in 0..max {
            if f(&self.s) {
                return true;
            }
            self.s.tick(&Eingabe::default());
        }
        false
    }

    /// the cells around a place in the scene
    fn laden(&mut self, p: Vec3) -> Result<(), String> {
        for _ in 0..6000 {
            self.sz.streamen(p);
            self.off.frame(&self.dev, &mut self.sz, false).map_err(|e| format!("{e}"))?;
            if self.sz.alles_da(p) {
                return Ok(());
            }
        }
        Err(String::from("die Zellen kommen nicht"))
    }

    /// a picture from an eye to a target (world), morning and evening
    fn schuss(&mut self, name: &str, eye: Vec3, ziel: Vec3, fov: f64) {
        if !self.will(name) {
            return;
        }
        if let Err(e) = self.laden(eye) {
            out(&format!("  {name}: {e}\n"));
            self.fehler += 1;
            return;
        }
        for zeit in [Tageszeit::Morgen, Tageszeit::Abend] {
            let m = Moment::von(&self.s);
            let gang = Default::default();
            self.sz.bild.setzen(&self.s, &m, &m, 1.0, gang, &[]);
            self.sz.bild.figur = None;
            self.sz.bild.faehrt = false;
            self.sz.bild.zeit = zeit;
            self.sz.bild.leben = LebenBild::von(&self.s);
            self.sz.bild.ansicht = ansicht(eye, ziel);
            self.sz.bild.fov = fov * core::f64::consts::PI / 180.0;
            let mut img = None;
            for k in 0..14 {
                match self.off.frame(&self.dev, &mut self.sz, k == 13) {
                    Ok(i) => img = i,
                    Err(e) => out(&format!("  {name}: {e}\n")),
                }
            }
            let datei = format!("{name}_{}", if zeit == Tageszeit::Morgen { "morgen" } else { "abend" });
            let (w, h) = (self.off.w, self.off.h);
            if !img.is_some_and(|i| speichern(&self.dir, &datei, &i, w, h)) {
                self.fehler += 1;
            }
        }
    }

    /// a camera in the tram's frame (+z to the castle, +x left of it)
    fn am_wagen(&mut self, name: &str, eye: [f64; 3], ziel: [f64; 3], fov: f64) {
        let b = self.bahn();
        let l = b.lage(b.s_vor);
        self.schuss(name, l.transform_point(Vec3::new(eye[0], eye[1], eye[2])), l.transform_point(Vec3::new(ziel[0], ziel[1], ziel[2])), fov);
    }
}

pub fn run(dir: &str) -> i32 {
    match bauen(dir) {
        Ok(mut st) => {
            bahn(&mut st);
            out(&format!("game2 --verkehr-bilder: {} Fehler\n", st.fehler));
            i32::from(st.fehler > 0)
        }
        Err(e) => {
            out(&format!("game2 --verkehr-bilder: {e}\n"));
            1
        }
    }
}

fn bauen(dir: &str) -> Result<Studio, String> {
    let welt = Arc::new(Welt::laden(&crate::welt::ordner().ok_or("keine gebackene Welt")?)?);
    let s = crate::t_verkehr::platte()?;
    let mut sz = Szene::neu(Some(welt), s.orte.clone(), None)?;
    let dev = device()?;
    sz.attach_to(&dev).map_err(|e| format!("{e}: {}", sz.fehler.clone().unwrap_or_default()))?;
    let (w, h) = aufloesung();
    let off = Off::new(&dev, w, h).map_err(|e| format!("{e}"))?;
    let nur = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect());
    Ok(Studio { dev, s, sz, off, dir: String::from(dir.trim_end_matches(['/', '\\'])), nur, fehler: 0 })
}

/// the tram at the market, the station, in the curve, on the way up to the castle, inside
fn bahn(st: &mut Studio) {
    let offen = |s: &Spiel| s.leben.as_ref().is_some_and(|l| matches!(l.bahn.phase, Phase::Halt(_)) && (l.bahn.gitter[0] == 1.0 || l.bahn.gitter[1] == 1.0));
    let halt = |st: &mut Studio, k: usize, richtung: i8| {
        let b = st.bahn();
        let s = b.linie.halte[k].s - 20.0 * richtung as f64;
        (b.s, b.s_vor, b.v, b.a, b.ziel, b.phase, b.richtung) = (s, s, 0.0, 0.0, k, Phase::Fahrt, richtung);
        (b.platz, b.stange, b.gitter) = (richtung as f64, if richtung > 0 { 0.0 } else { 1.0 }, [0.0; 2]);
        let p = b.lage(b.linie.halte[k].s).pos;
        st.fokus(p + Vec3::new(0.0, 0.0, 9.0));
        st.bis(3600, &offen)
    };
    if ["bahn_markt", "bahn_innen", "bahn_fuehrer", "bahn_einstieg", "bahn_dach"].iter().any(|n| st.will(n)) {
        halt(st, 3, 1);
        st.am_wagen("bahn_markt", [-9.5, 1.75, 9.5], [0.2, 1.9, 0.4], 46.0);
        st.am_wagen("bahn_markt_rathaus", [-11.0, 1.9, -9.0], [1.0, 2.6, 1.5], 50.0);
        st.am_wagen("bahn_einstieg", [-3.4, 1.55, -1.2], [-0.7, 1.0, -3.0], 46.0);
        st.am_wagen("bahn_innen", [-0.1, 2.35, -2.05], [0.05, 1.55, 2.0], 66.0);
        st.am_wagen("bahn_fuehrer", [-1.9, 2.1, 5.6], [0.05, 1.65, 3.5], 40.0);
        st.am_wagen("bahn_fuehrer_hinten", [-0.75, 2.35, 2.5], [0.1, 1.45, 3.9], 60.0);
        st.am_wagen("bahn_dach", [-6.0, 5.6, -8.5], [0.0, 4.2, -1.0], 46.0);
    }
    if st.will("bahn_bahnhof") {
        halt(st, 0, -1);
        st.am_wagen("bahn_bahnhof", [-8.5, 1.8, 11.0], [0.0, 2.3, -2.0], 50.0);
        // the driver on his way to the other end, the pole swinging round
        st.bis(3600, &|s| s.leben.as_ref().is_some_and(|l| l.bahn.platz > 0.15));
        st.am_wagen("bahn_bahnhof_wechsel", [-7.5, 2.4, -8.5], [0.0, 2.6, 0.0], 52.0);
    }
    if st.will("bahn_ulmen") {
        halt(st, 1, 1);
        st.am_wagen("bahn_ulmenstrasse", [-5.6, 1.75, 12.5], [0.6, 2.0, 1.0], 42.0);
    }
    if st.will("bahn_bogen") || st.will("bahn_schloss") {
        halt(st, 6, 1);
        st.bis(3600, &|s| s.leben.as_ref().is_some_and(|l| l.bahn.s > 1012.0));
        st.am_wagen("bahn_bogen", [-7.0, 1.8, 13.0], [0.0, 1.9, 0.0], 44.0);
        st.am_wagen("bahn_bogen_oben", [10.0, 9.0, -12.0], [0.0, 1.0, 0.5], 46.0);
        st.bis(3600, &|s| s.leben.as_ref().is_some_and(|l| l.bahn.s > 1120.0));
        st.am_wagen("bahn_schlossstrasse", [-4.6, 1.7, -13.0], [0.4, 2.3, 4.0], 46.0);
    }
}
