// feuerkarte -- (the region) fire asked for on the land's map (landkarte.rs, M).  A click on the map is the place, two buttons (keys 1 and 2) say how much;
// a right click takes the place away again.  N takes the nearest town, once more the next one: in the air, where the pointer stays the flight's.  Under
// that what the side's guns do just now, their areas as rings on the map.  app.rs hands the order over (`los`) and says what came of it (`antwort`)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::feuerauftrag::Menge;
use game2_core::flugplatz::Land;
use game2_core::spiel::{Modus, Spiel};
use landstrich::orte::OrtArt;
use ui::*;

use crate::app::text_w;
use crate::landkarte::{ort_bei, Kasten};
use crate::militaer::knopf;
use crate::texte::{fuell, t};

type P = [f64; 2];

const ID_WENIG: u32 = 640;
const ID_VIEL: u32 = 641;
const RING: u32 = 0xFFE0_4A28;
const HELL: u32 = 0xFFE8_E8DE;
const LEISE: u32 = 0xFFB8_BCA8;
const AMBER: u32 = 0xFFFF_B347;

#[derive(Default)]
pub struct Feuerkarte {
    pub ziel: Option<P>,
    /// how many towns N went on
    stadt: usize,
    /// asked for: app.rs hands it over
    pub los: Option<(P, Menge)>,
    /// what came of it; was it refused
    antwort: Option<(String, bool)>,
    /// where the map was drawn, which piece of the land it was; the panel on it (px)
    flaeche: [i32; 4],
    kasten: Kasten,
    tafel: [i32; 4],
}

fn im(r: [i32; 4], x: i32, y: i32) -> bool {
    x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3]
}

/// the pointer is the map's while it is open: not in the air, where one steers with it
pub fn zeiger(s: &Spiel) -> bool {
    s.gesteuerte().is_none() && !(s.modus == Modus::ImPanzer && s.panzer().and_then(|p| p.flug.as_ref()).is_some_and(|f| f.luft))
}

impl Feuerkarte {
    pub fn oeffnen(&mut self) {
        *self = Feuerkarte::default();
    }

    /// the mouse over the map
    pub fn eingabe(&mut self, inp: &UiInput) {
        let f = self.flaeche;
        if f[2] <= 0 || !im(f, inp.x, inp.y) || im(self.tafel, inp.x, inp.y) {
            return;
        }
        if inp.pressed & 1 << BTN_LEFT != 0 {
            let k = self.kasten.map(f64::from);
            self.setzen([k[0] + (inp.x - f[0]) as f64 / f[2] as f64 * (k[2] - k[0]), k[1] + (inp.y - f[1]) as f64 / f[3] as f64 * (k[3] - k[1])]);
        }
        if inp.pressed & 1 << BTN_RIGHT != 0 {
            (self.ziel, self.antwort) = (None, None);
        }
    }

    pub fn setzen(&mut self, o: P) {
        (self.ziel, self.antwort) = (Some(o), None);
    }

    /// a key while the map is open -> it was this one's
    pub fn taste(&mut self, code: u32, s: &Spiel) -> bool {
        const KC_N: u32 = plat::KC_A + 13;
        if code == KC_N {
            let Some(land) = s.karte.as_ref().and_then(|k| k.gelaende.land) else { return false };
            let o = s.fokus();
            let mut v: Vec<(f64, P)> = land.0.orte.iter().filter(|q| matches!(q.art, OrtArt::Stadt | OrtArt::Grossstadt)).map(|q| [q.x as f64, q.z as f64]).map(|p| ((p[0] - o.x) * (p[0] - o.x) + (p[1] - o.z) * (p[1] - o.z), p)).filter(|q| q.0 > 800.0 * 800.0).collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            if let Some(q) = v.get(self.stadt % v.len().max(1)) {
                self.setzen(q.1);
                self.stadt += 1;
            }
            return true;
        }
        let Some(o) = self.ziel.filter(|_| code == plat::KC_1 || code == plat::KC_1 + 1) else { return false };
        self.los = Some((o, if code == plat::KC_1 { Menge::Wenig } else { Menge::Viel }));
        true
    }

    /// what came of the order
    pub fn antwort(&mut self, r: Result<usize, &'static str>) {
        self.antwort = Some(match r {
            Ok(1) => (t("Ein Geschütz übernimmt den Auftrag."), false),
            Ok(n) => (fuell(&t("{} Geschütze übernehmen den Auftrag."), &[format!("{n}")]), false),
            Err(e) => (t(e), true),
        });
        if r.is_ok() {
            self.ziel = None;
        }
    }

    /// over the map that was just drawn in `f`, the piece `k` of the land
    pub fn zeichnen(&mut self, ui: &mut Ui, f: [i32; 4], k: Kasten, s: &Spiel, land: Land) {
        (self.flaeche, self.kasten) = (f, k);
        let e = ui.dp(100) as f64 / 100.0;
        let mpp = (k[2] - k[0]) as f64 / f[2] as f64;
        let p = |o: P| [f[0] as f64 + (o[0] - k[0] as f64) / mpp, f[1] as f64 + (o[1] - k[1] as f64) / mpp];
        let ring = |ui: &mut Ui, o: P, halb: f64, farbe: u32| {
            let q = p(o);
            let r = (halb / mpp).max(7.0 * e);
            for (dick, c) in [(4.6, 0xE8F4_F2E4), (2.4, farbe)] {
                ui.draw_color(c);
                ui.draw_circle((q[0] * 256.0) as i32, (q[1] * 256.0) as i32, (r * 256.0) as i32, (dick * e * 256.0) as i32);
            }
            // (a cross on its middle)
            ui.draw_color(farbe);
            for (b, h) in [(3.5, 1.0), (1.0, 3.5)] {
                ui.draw_rect((q[0] - b * e) as i32, (q[1] - h * e) as i32, ((2.0 * b * e) as i32).max(1), ((2.0 * h * e) as i32).max(1));
            }
        };
        let seite = crate::spielerkarte::meine_seite(s);
        let lage = s.gefecht.as_ref().map_or(Vec::new(), |g| g.feuer.lage(seite));
        ui.draw_clip(f[0], f[1], f[2], f[3]);
        for a in &lage {
            ring(ui, a.ziel, a.halb, RING);
        }
        if let Some(o) = self.ziel {
            ring(ui, o, Menge::Viel.masse().0, AMBER);
        }
        ui.draw_unclip();
        // ---- the panel: the place that is chosen, how much; what the guns do
        let name = |o: P| match ort_bei(land, o[0], o[1]) {
            Some((n, true)) => String::from(n),
            Some((n, false)) => fuell(&t("bei {}"), &[String::from(n)]),
            None => String::new(),
        };
        let mut zeilen: Vec<(String, u32)> = Vec::new();
        if let Some((a, nein)) = &self.antwort {
            zeilen.push((a.clone(), if *nein { AMBER } else { HELL }));
        }
        for a in lage.iter().take(6) {
            let was = if a.gefeuert == 0 && a.faehrt {
                fuell(&t("{} Geschütze fahren vor"), &[format!("{}", a.geschuetze)])
            } else if let Some(n) = a.offen {
                fuell(&t("noch {} Schuss"), &[format!("{n}")])
            } else {
                fuell(&t("{} Schuss bisher"), &[format!("{}", a.gefeuert)])
            };
            zeilen.push((format!("{}: {was}", name(a.ziel)), LEISE));
        }
        self.tafel = [0; 4];
        if self.ziel.is_none() && zeilen.is_empty() {
            return;
        }
        let (px, zh, kh) = (ui.dp(13), ui.dp(21), ui.dp(34));
        let kopf = t("Feuer anfordern");
        let knoepfe = [(ID_WENIG, "1", "Wenig: 2 Geschütze, 12 Schuss", Menge::Wenig), (ID_VIEL, "2", "Viel: bis 6 Geschütze, 72 Schuss", Menge::Viel)];
        let ziel = self.ziel.map(|o| fuell(&t("Ziel: {}"), &[name(o)]));
        // (as wide as the widest line, no wider than half the map: longer ones wrap)
        let grenze = (f[2] / 2).max(ui.dp(260));
        let zeilen: Vec<(String, u32)> = zeilen.into_iter().flat_map(|(z, c)| umbrechen(&z, px, grenze).into_iter().map(move |z| (z, c))).collect();
        let breit = zeilen.iter().map(|z| text_w(&z.0, px)).chain(ziel.iter().map(|z| text_w(z, px))).chain(self.ziel.iter().flat_map(|_| knoepfe.iter().map(|q| text_w(&t(q.2), ui.dp(14)) + ui.dp(44)))).max().unwrap_or(0).max(text_w(&kopf, ui.dp(15)));
        let b = breit + ui.dp(28);
        let h = ui.dp(34) + zh * zeilen.len() as i32 + if ziel.is_some() { zh + 2 * (kh + ui.dp(5)) + ui.dp(4) } else { 0 } + ui.dp(8);
        // (on the side where the chosen place is not, or he himself)
        let o = self.ziel.unwrap_or([s.fokus().x, s.fokus().z]);
        let x = if p(o)[0] < (f[0] + f[2] / 2) as f64 { f[0] + f[2] - b - ui.dp(10) } else { f[0] + ui.dp(10) };
        let y = f[1] + f[3] - h - ui.dp(10);
        self.tafel = [x, y, b, h];
        ui.draw_color(0xF014_1813);
        ui.draw_rrect(x, y, b, h, ui.dp(5));
        let schrift = |ui: &mut Ui, y: i32, z: &str, px: i32, c: u32| {
            ui.draw_color(c);
            ui.draw_text(x + ui.dp(14), y, z, (px as u32) << 16 | FONT_BOLD);
        };
        schrift(ui, y + ui.dp(22), &kopf, ui.dp(15), 0xFFFF_FFFF);
        let mut yy = y + ui.dp(34);
        if let Some(z) = &ziel {
            schrift(ui, yy + ui.dp(12), z, px, HELL);
            yy += zh;
            for (id, taste, text, m) in knoepfe {
                let r = [x + ui.dp(10), yy, b - ui.dp(20), kh];
                if knopf(ui, id, &format!("{taste}   {}", t(text)), r, false, None, false) & EV_ACT != 0 {
                    self.los = self.ziel.map(|o| (o, m));
                }
                yy += kh + ui.dp(5);
            }
            yy += ui.dp(4);
        }
        for (z, c) in &zeilen {
            schrift(ui, yy + ui.dp(12), z, px, *c);
            yy += zh;
        }
        let alles: Vec<&str> = ziel.iter().map(|z| z.as_str()).chain(zeilen.iter().map(|z| z.0.as_str())).collect();
        ui.sem_rect(K_TEXT, 0, [x, y, b, ui.dp(30)], Some(&format!("{kopf}. {}", alles.join(". "))), 0);
    }

    /// the line under the map that says how it is done
    pub fn hilfe(&self, s: &Spiel) -> String {
        t(if zeiger(s) { "Klick: Feuer anfordern   N nächste Stadt" } else { "N, dann 1 oder 2: Feuer auf die nächste Stadt" })
    }
}

/// a line in pieces no wider than that
fn umbrechen(z: &str, px: i32, breit: i32) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in z.split(' ') {
        match out.last_mut() {
            Some(a) if text_w(&format!("{a} {w}"), px) <= breit => {
                a.push(' ');
                a.push_str(w);
            }
            _ => out.push(String::from(w)),
        }
    }
    out
}
