// landkarte -- the region's map over the picture (M away from the training area in the west, or in the air): the whole land or 20 km about the
// player, where he is and which way he goes, the names of the places, the barracks and who holds them.  It takes no key but M, Esc, + and -: one
// flies on while it is open.
//
//   Landecke   the small map in the corner (ecken.rs) where the player is outside the training area: a piece of the same map round him, made beside
//              the game, a new one before he comes to its edge

use alloc::format;
use alloc::rc::Rc;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::flugplatz::Land;
use game2_core::spiel::Spiel;
use landstrich::orte::OrtArt;
use physics::Vec3;
use rt::sync::SpinLock;
use gfx::Surface;
use ui::*;

use crate::app::text_w;
use crate::texte::t;

pub type Kasten = [f32; 4];
pub const GANZ: Kasten = [landstrich::X0, landstrich::Z0, landstrich::X1, landstrich::Z1];
/// half the width of the near map (m), its pixels
const NAH: f32 = 10_000.0;
const NAH_PX: usize = 1500;

/// a map's pixels as the screen takes them, its size
pub struct Blatt {
    pub px: Vec<u8>,
    pub b: usize,
    pub h: usize,
    pub k: Kasten,
}

pub fn malen(land: Land, k: Kasten, b: usize) -> Blatt {
    let mut m = landstrich::karte::malen(land.0, k, b);
    for p in m.px.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    Blatt { px: m.px, b: m.b, h: m.h, k }
}

type Bild = Option<(Rc<Surface>, Kasten)>;

pub struct Landkarte {
    pub offen: bool,
    pub nah: bool,
    land: Option<Land>,
    ganz: Bild,
    naehe: Bild,
    ver: u32,
    arbeit: plat::Job,
    fertig: Arc<SpinLock<Option<Blatt>>>,
    /// at a loading ramp: which of the places the train goes to is chosen (land_bahn.rs)
    ziel: usize,
    /// chosen: app.rs lets the train go
    pub ab: Option<usize>,
}

impl Landkarte {
    pub fn neu() -> Landkarte {
        Landkarte { offen: false, nah: false, land: None, ganz: None, naehe: None, ver: 1, arbeit: plat::Job::new(), fertig: Arc::new(SpinLock::new(None)), ziel: 0, ab: None }
    }

    /// the whole land's picture is there (made while the land was)
    pub fn ganz(&mut self, land: Land, b: Blatt) {
        self.ganz = Some((crate::spielerkarte::bild(&b.px, b.b, b.h), b.k));
        (self.land, self.naehe) = (Some(land), None);
        self.ver += 1;
    }

    /// the whole land's picture: the land's seed, the picture, its version (the home screen's)
    pub fn ganzes(&self) -> Option<(u64, Rc<Surface>, u32)> {
        Some((self.land?.0.seed, self.ganz.as_ref()?.0.clone(), self.ver))
    }

    pub fn oeffnen(&mut self, s: &Spiel) {
        self.offen = true;
        (self.ziel, self.ab) = (0, None);
        self.naehe_malen(s.fokus());
    }

    fn naehe_malen(&mut self, o: Vec3) {
        let Some(land) = self.land.filter(|_| self.nah && self.arbeit.done()) else { return };
        let r = [NAH, 0.6 * NAH];
        let m = [(o.x as f32).clamp(GANZ[0] + r[0], GANZ[2] - r[0]), (o.z as f32).clamp(GANZ[1] + r[1], GANZ[3] - r[1])];
        let k = [m[0] - r[0], m[1] - r[1], m[0] + r[0], m[1] + r[1]];
        let f = self.fertig.clone();
        self.arbeit.set(1, move |_, _| { let b = malen(land, k, NAH_PX); *f.lock() = Some(b); });
        self.arbeit.start();
    }

    /// a key while it is open -> it was the map's
    pub fn taste(&mut self, code: u32, ch: u32, s: &Spiel) -> bool {
        // (at a loading ramp the arrows choose a place, Enter lets the train go)
        let ziele = s.bahn_ziele();
        if !ziele.is_empty() {
            match code {
                plat::KC_DOWN => self.ziel = (self.ziel + 1).min(ziele.len() - 1),
                plat::KC_UP => self.ziel = self.ziel.saturating_sub(1),
                plat::KC_ENTER => self.ab = ziele.get(self.ziel).map(|z| z.0),
                _ => {}
            }
            if matches!(code, plat::KC_DOWN | plat::KC_UP | plat::KC_ENTER) {
                return true;
            }
        }
        let um = ch == '+' as u32 || ch == '=' as u32 || ch == '-' as u32 || code == plat::KC_NUMPAD_ADD || code == plat::KC_NUMPAD_SUBTRACT;
        if um {
            self.nah = !self.nah;
            self.naehe_malen(s.fokus());
        }
        um
    }

    pub fn zeichnen(&mut self, ui: &mut Ui, w: i32, h: i32, s: &Spiel) {
        if let Some(b) = self.fertig.lock().take() {
            self.naehe = Some((crate::spielerkarte::bild(&b.px, b.b, b.h), b.k));
            self.ver += 1;
        }
        let o = s.fokus();
        // (one has flown out of its middle: a new one)
        let hinaus = |k: &Kasten| {
            let weg = |o: f32, a: usize, halb: f32| { let m = (o).clamp(GANZ[a] + halb, GANZ[a + 2] - halb); (m - 0.5 * (k[a] + k[a + 2])).abs() > 0.35 * (k[a + 2] - k[a]) };
            weg(o.x as f32, 0, NAH) || weg(o.z as f32, 1, 0.6 * NAH)
        };
        if self.nah && self.naehe.as_ref().is_none_or(|n| hinaus(&n.1)) {
            self.naehe_malen(o);
        }
        let Some((bild, k)) = (if self.nah { self.naehe.as_ref() } else { None }).or(self.ganz.as_ref()) else { return };
        let bb = (w * 78 / 100).min(h * 74 / 100 * 5 / 3);
        let bh = bb * 3 / 5;
        let (x0, y0) = ((w - bb) / 2, (h - bh) / 2);
        ui.draw_color(0xE810_1410);
        ui.draw_rrect(x0 - ui.dp(10), y0 - ui.dp(34), bb + ui.dp(20), bh + ui.dp(66), ui.dp(6));
        ui.draw_image(bild, self.ver, x0, y0, bb, bh);
        let p = |x: f64, z: f64| [x0 as f64 + (x - k[0] as f64) / (k[2] - k[0]) as f64 * bb as f64, y0 as f64 + (z - k[1] as f64) / (k[3] - k[1]) as f64 * bh as f64];
        let drin = |q: [f64; 2]| q[0] > x0 as f64 + 4.0 && q[0] < (x0 + bb) as f64 - 4.0 && q[1] > y0 as f64 + 4.0 && q[1] < (y0 + bh) as f64 - 4.0;
        // ---- the names, each with a pale edge
        let nah = k[2] - k[0] < 60_000.0;
        let Some(land) = self.land else { return };
        // ---- the barracks: a flag each in the colour of who holds it; on the near map where it stands, on the whole one before the town's name
        let e = ui.dp(100) as f64 / 100.0;
        let kasernen = || s.karte.iter().filter_map(|k| k.kasernen.as_ref()).flat_map(|k| &k.liste);
        for b in kasernen().filter(|_| nah) {
            let q = p(b.fahne.x, b.fahne.z);
            if drin(q) {
                flagge(ui, q, 1.25 * e, b.seite);
            }
        }
        for (nr, ort) in land.0.orte.iter().enumerate() {
            let (px, farbe) = match ort.art {
                OrtArt::Platz => (15, 0xFF8C_1C14),
                OrtArt::Grossstadt => (17, 0xFF14_1414),
                OrtArt::Stadt => (12, 0xFF24_2420),
                OrtArt::Dorf if nah => (11, 0xFF30_302A),
                _ => continue,
            };
            let q = p(ort.x as f64, ort.z as f64);
            if !drin(q) {
                continue;
            }
            let px = ui.dp(px);
            let tw = text_w(&ort.name, px);
            let (tx, ty) = ((q[0] as i32 - tw / 2).clamp(x0 + 2, x0 + bb - tw - 2), q[1] as i32 - ui.dp(if nah { 9 } else { 5 }));
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                schrift(ui, tx + dx, ty + dy, &ort.name, px, 0xD0F4_F2E4);
            }
            schrift(ui, tx, ty, &ort.name, px, farbe);
            if let Some(b) = kasernen().find(|b| !nah && b.ort == nr) {
                flagge(ui, [tx as f64 - 14.0 * e, ty as f64 + 1.0], 0.9 * e, b.seite);
            }
        }
        // ---- at a loading ramp: where the train goes
        let ziele = s.bahn_ziele();
        if let (Some(b), false) = (s.karte.as_ref().and_then(|k| k.bahn.as_ref()), ziele.is_empty()) {
            self.ziel = self.ziel.min(ziele.len() - 1);
            // (the chosen place on the map: a ring)
            let z = &b.halte[ziele[self.ziel].0];
            let q = p(z.platz.x, z.platz.z);
            if drin(q) {
                for (r, c) in [(11.0, 0xFF10_1410), (9.0, 0xFFFF_B347), (6.0, 0xFF10_1410)] {
                    ui.draw_color(c);
                    ui.draw_circle((q[0] * 256.0) as i32, (q[1] * 256.0) as i32, (r * e * 256.0) as i32, 0);
                }
            }
            // (the list: a dozen of them round the chosen one)
            const ZEILEN: usize = 12;
            let ab = self.ziel.saturating_sub(ZEILEN / 2).min(ziele.len().saturating_sub(ZEILEN));
            let (px, zh) = (ui.dp(14), ui.dp(24));
            let kopf = t("Mit der Bahn nach");
            let zeilen: Vec<(alloc::string::String, alloc::string::String)> = ziele.iter().skip(ab).take(ZEILEN).map(|z| (b.halte[z.0].name.clone(), format!("{:.0} km", z.1))).collect();
            let kb = zeilen.iter().map(|z| text_w(&z.0, px) + text_w(&z.1, px)).max().unwrap_or(0).max(text_w(&kopf, px)) + ui.dp(64);
            // (on the side of the map where he is not)
            let kx = if p(o.x, o.z)[0] < (x0 + bb / 2) as f64 { x0 + bb - kb - ui.dp(10) } else { x0 + ui.dp(10) };
            let (ky, kh) = (y0 + ui.dp(10), ui.dp(66) + zh * zeilen.len() as i32);
            ui.draw_color(0xE814_1813);
            ui.draw_rrect(kx, ky, kb, kh, ui.dp(5));
            schrift(ui, kx + ui.dp(12), ky + ui.dp(18), &kopf, px, 0xFFFF_FFFF);
            for (i, z) in zeilen.iter().enumerate() {
                let y = ky + ui.dp(34) + zh * i as i32;
                if ab + i == self.ziel {
                    ui.draw_color(0xFFFF_B347);
                    ui.draw_rrect(kx + ui.dp(6), y, kb - ui.dp(12), zh - ui.dp(2), ui.dp(3));
                }
                let c = if ab + i == self.ziel { 0xFF14_1813 } else { 0xFFE2_E4D6 };
                schrift(ui, kx + ui.dp(14), y + zh / 2 + ui.dp(3), &z.0, px, c);
                schrift(ui, kx + kb - ui.dp(14) - text_w(&z.1, px), y + zh / 2 + ui.dp(3), &z.1, px, c);
            }
            schrift(ui, kx + ui.dp(12), ky + kh - ui.dp(16), &t("Pfeile wählen, Enter fährt ab"), ui.dp(12), 0xFFB8_BCA8);
            ui.sem_rect(K_TEXT, 0, [kx, ky, kb, kh], Some(&format!("{kopf}: {}", zeilen.get(self.ziel - ab).map_or("", |z| z.0.as_str()))), 0);
        }
        // ---- one's own vehicles where they stand
        for u in crate::spielerkarte::einheiten(s).into_iter().filter(|u| !u.meiner && !u.wrack) {
            let q = p(u.ort[0], u.ort[1]);
            if nah && drin(q) {
                let r = 2.6 * e;
                ui.draw_color(0xFF10_1410);
                ui.draw_rect((q[0] - r - e) as i32, (q[1] - r - e) as i32, (2.0 * (r + e)) as i32, (2.0 * (r + e)) as i32);
                ui.draw_color(if crate::spielerkarte::meine_seite(s) == 1 { ROT } else { BLAU });
                ui.draw_rect((q[0] - r) as i32, (q[1] - r) as i32, (2.0 * r) as i32, (2.0 * r) as i32);
            }
        }
        // ---- the player: an arrow the way he looks
        let vorn = s.panzer().map(|p| p.lage(&s.sim).rot.rotate(Vec3::new(0.0, 0.0, 1.0)));
        let q = p(o.x, o.z);
        if drin(q) {
            let kreis = |ui: &mut Ui, x: f64, y: f64, r: f64, c: u32| { ui.draw_color(c); ui.draw_circle((x * 256.0) as i32, (y * 256.0) as i32, (r * e * 256.0) as i32, 0); };
            if let Some(v) = vorn {
                for i in (1..=7).rev() {
                    let r = i as f64 * 3.0 * e;
                    kreis(ui, q[0] + v.x * r, q[1] + v.z * r, 4.2 - 0.45 * i as f64 + 1.2, 0xFF10_1410);
                }
                for i in (1..=7).rev() {
                    let r = i as f64 * 3.0 * e;
                    kreis(ui, q[0] + v.x * r, q[1] + v.z * r, 4.2 - 0.45 * i as f64, 0xFFFF_B347);
                }
            }
            kreis(ui, q[0], q[1], 6.6, 0xFF10_1410);
            kreis(ui, q[0], q[1], 5.0, 0xFFFF_B347);
        }
        let titel = format!("{}  ·  {} {}", t("Landstrich"), t("Startwert"), land.0.seed);
        let px = ui.dp(14);
        schrift(ui, x0, y0 - ui.dp(12), &titel, px, 0xFFE8_E8DE);
        let fuss = t(if self.nah { "20 km breit   + ganzes Land   M schließen" } else { "100 km breit   + Umgebung   M schließen" });
        schrift(ui, x0, y0 + bh + ui.dp(20), &fuss, ui.dp(12), 0xFFB8_BCA8);
    }
}

const BLAU: u32 = 0xFF4A_7CC8;
const ROT: u32 = 0xFFC8_4A3C;
const WEISS: u32 = 0xFFF2_F0E6;

/// the colour of a side's flag (None: nobody's)
pub fn farbe(seite: Option<u8>) -> u32 {
    match seite {
        Some(0) => BLAU,
        Some(_) => ROT,
        None => WEISS,
    }
}

/// a small flag on its mast, its foot at a place
pub fn flagge(ui: &mut Ui, q: [f64; 2], e: f64, seite: Option<u8>) {
    let r = |ui: &mut Ui, x: f64, y: f64, b: f64, h: f64, c: u32| {
        ui.draw_color(c);
        ui.draw_rect((q[0] + x * e) as i32, (q[1] + y * e) as i32, ((b * e) as i32).max(1), ((h * e) as i32).max(1));
    };
    r(ui, -2.0, -16.0, 4.0, 17.0, 0xFF10_1410);
    r(ui, -1.0, -15.0, 13.0, 9.0, 0xFF10_1410);
    r(ui, -1.0, -15.0, 2.0, 15.0, 0xFFD8_D8CC);
    r(ui, 1.0, -14.0, 10.0, 7.0, farbe(seite));
}

/// the place one is at or near: its name, whether he is in it
pub fn ort_bei(land: Land, x: f64, z: f64) -> Option<(&'static str, bool)> {
    let (x, z) = (x as f32, z as f32);
    let l: &'static landstrich::Landstrich = land.0;
    l.orte
        .iter()
        .filter(|o| o.art != OrtArt::Platz)
        .map(|o| (((o.x - x) * (o.x - x) + (o.z - z) * (o.z - z)) as f64, o))
        .map(|(d, o)| (physics::math::sqrt(d) - o.radius as f64, o))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(d, o)| (o.name.as_str(), d < 0.0))
}

// ---- the corner

/// its pixels a side; the piece is so many times as wide as what one sees of it
const ECKE_PX: usize = 640;

pub struct Landecke {
    bild: Bild,
    ver: u32,
    arbeit: plat::Job,
    fertig: Arc<SpinLock<Option<Blatt>>>,
}

impl Default for Landecke {
    fn default() -> Landecke {
        Landecke { bild: None, ver: 1, arbeit: plat::Job::new(), fertig: Arc::new(SpinLock::new(None)) }
    }
}

impl Landecke {
    /// the land round a place in a field of the window, `mpp` metres a pixel; `warten`: at once (a script's run)
    pub fn zeichnen(&mut self, ui: &mut Ui, f: [i32; 4], o: [f64; 2], mpp: f64, land: Land, warten: bool) {
        let seite = (mpp * ECKE_PX as f64) as f32;
        let sicht = (mpp * 0.5 * f[2] as f64) as f32;
        let (x, z) = (o[0] as f32, o[1] as f32);
        // (another scale, or its edge comes into view soon)
        let alt = |k: &Kasten| ((k[2] - k[0]) / seite - 1.0).abs() > 0.02 || x - 1.25 * sicht < k[0] || x + 1.25 * sicht > k[2] || z - 1.25 * sicht < k[1] || z + 1.25 * sicht > k[3];
        let k = [x - 0.5 * seite, z - 0.5 * seite, x + 0.5 * seite, z + 0.5 * seite];
        if warten {
            if self.bild.as_ref().is_none_or(|b| alt(&b.1)) {
                *self.fertig.lock() = Some(malen(land, k, ECKE_PX));
            }
        } else if self.bild.as_ref().is_none_or(|b| alt(&b.1)) && self.arbeit.done() && self.fertig.lock().is_none() {
            let fertig = self.fertig.clone();
            self.arbeit.set(1, move |_, _| { let b = malen(land, k, ECKE_PX); *fertig.lock() = Some(b); });
            self.arbeit.start();
        }
        if let Some(b) = self.fertig.lock().take() {
            self.bild = Some((crate::spielerkarte::bild(&b.px, b.b, b.h), b.k));
            self.ver += 1;
        }
        ui.draw_clip(f[0], f[1], f[2], f[3]);
        ui.draw_color(0xFFC4_CCAC);
        ui.draw_rect(f[0], f[1], f[2], f[3]);
        if let Some((b, k)) = &self.bild {
            let p = |v: f64, a: usize| (f[a] as f64 + 0.5 * f[a + 2] as f64 + (v - o[a]) / mpp) as i32;
            let (x0, y0, x1, y1) = (p(k[0] as f64, 0), p(k[1] as f64, 1), p(k[2] as f64, 0), p(k[3] as f64, 1));
            ui.draw_image(b, self.ver, x0, y0, x1 - x0, y1 - y0);
        }
        ui.draw_unclip();
    }
}

fn schrift(ui: &mut Ui, x: i32, y: i32, s: &str, px: i32, farbe: u32) {
    ui.draw_color(farbe);
    ui.draw_text(x, y, s, ((px as u32) << 16) | FONT_BOLD);
}
