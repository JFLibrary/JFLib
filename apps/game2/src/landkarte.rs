// landkarte -- the region's map over the picture (M away from the training area in the west, or in the air): the whole land or 20 km about the
// player, where he is and which way he goes, the names of the places, the barracks and who holds them.  It takes no key but M, Esc, + and -: one
// flies on while it is open.  On foot and in a vehicle on the ground the pointer is free: a click asks for fire there (feuerkarte.rs).
//
//   Landecke   the small map in the corner (ecken.rs) where the player is outside the training area: a piece of the same map round him, made beside
//              the game, a new one before he comes to its edge
//   Ruinen     what of the towns is destroyed, over either: dark spots, the darker the more of a quarter is gone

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

/// the ruins of the game by squares of the map: made anew when one more is there or the map's scale is another
#[derive(Default)]
pub struct Ruinen {
    stand: (u32, u32),
    /// a square's first corner in its own steps -> how much of what stood there is gone, how much of that burnt (0 .. 1)
    felder: Vec<([i32; 2], f32, f32)>,
}

impl Ruinen {
    /// `mpp`: metres a pixel; `p`: where a place is on the window
    pub fn zeichnen(&mut self, ui: &mut Ui, land: Land, s: &Spiel, mpp: f64, p: &dyn Fn(f64, f64) -> [f64; 2]) {
        use game2_core::zerstoerung::Klasse;
        let Some(b) = s.karte.as_ref().and_then(|k| k.land_boden.as_ref()) else { return };
        let (nr, karte) = b.zerstoerung.bild();
        if karte.is_empty() {
            self.felder.clear();
            self.stand = (0, 0);
            return;
        }
        // (some two pixels a side, no less than a house and its yard: the streets between stay to be seen)
        let mut je = 25u32;
        while (je as f64) < 1.6 * mpp && je < 3200 {
            je *= 2;
        }
        if self.stand != (nr, je) {
            self.stand = (nr, je);
            let mut v: alloc::collections::BTreeMap<[i32; 2], (f32, f32)> = Default::default();
            for (n, s) in karte.iter().filter(|s| s.1.klasse >= Klasse::DachWeg) {
                let o = &land.0.orte[n.0 as usize];
                let h = &o.bestand.haeuser[n.1 as usize];
                let q = v.entry([o.x + h.x, o.z + h.z].map(|v| landstrich::noise::floor_i(v / je as f32))).or_insert((0.0, 0.0));
                let teil = h.r * h.r * match s.klasse { Klasse::DachWeg => 1.8, _ => 3.6 };
                q.0 += teil;
                q.1 += if s.brand.is_some() || s.klasse == Klasse::Ausgebrannt { teil } else { 0.0 };
            }
            self.felder = v.into_iter().map(|(k, q)| (k, (q.0 / (je * je) as f32).min(1.0), q.1 / q.0.max(1e-3))).collect();
        }
        let je = self.stand.1 as f64;
        for (k, teil, brand) in &self.felder {
            let (a, b) = (p(k[0] as f64 * je, k[1] as f64 * je), p((k[0] + 1) as f64 * je, (k[1] + 1) as f64 * je));
            let (x, y, w, h) = (a[0] as i32, a[1] as i32, (b[0] as i32 - a[0] as i32).max(2), (b[1] as i32 - a[1] as i32).max(2));
            // (burnt black, else the brown of rubble)
            let ton = [(0x5Au32, 0x20u32), (0x40, 0x19), (0x34, 0x16)].iter().fold(0, |t, c| t << 8 | (c.0 as f32 + (c.1 as f32 - c.0 as f32) * brand) as u32);
            ui.draw_color(((50.0 + 145.0 * teil) as u32) << 24 | ton);
            ui.draw_rect(x, y, w, h);
        }
    }
}

pub struct Landkarte {
    pub offen: bool,
    pub nah: bool,
    land: Option<Land>,
    ganz: Bild,
    naehe: Bild,
    ver: u32,
    arbeit: plat::Job,
    fertig: Arc<SpinLock<Option<Blatt>>>,
    /// the front as it was drawn last: whose the barracks were then, its lines (land_kaserne.rs), where it leaves the map
    front: (Vec<Option<u8>>, Vec<Vec<[f64; 2]>>),
    /// at a loading ramp: which of the places the train goes to is chosen (land_bahn.rs)
    ziel: usize,
    /// chosen: app.rs lets the train go
    pub ab: Option<usize>,
    /// fire asked for on it
    pub feuer: crate::feuerkarte::Feuerkarte,
    ruinen: Ruinen,
}

impl Landkarte {
    pub fn neu() -> Landkarte {
        Landkarte { offen: false, nah: false, land: None, ganz: None, naehe: None, ver: 1, arbeit: plat::Job::new(), fertig: Arc::new(SpinLock::new(None)), front: Default::default(), ziel: 0, ab: None, ruinen: Ruinen::default(), feuer: Default::default() }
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
        self.feuer.oeffnen();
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
        if ziele.is_empty() && self.feuer.taste(code, s) {
            return true;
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
        // (as wide as the piece of land is)
        let form = ((k[2] - k[0]) / (k[3] - k[1])) as f64;
        let bb = (w * 78 / 100).min((h as f64 * 0.74 * form) as i32);
        let bh = (bb as f64 / form) as i32;
        let (x0, y0) = ((w - bb) / 2, (h - bh) / 2);
        ui.draw_color(0xE810_1410);
        ui.draw_rrect(x0 - ui.dp(10), y0 - ui.dp(34), bb + ui.dp(20), bh + ui.dp(66), ui.dp(6));
        ui.draw_image(bild, self.ver, x0, y0, bb, bh);
        let p = |x: f64, z: f64| [x0 as f64 + (x - k[0] as f64) / (k[2] - k[0]) as f64 * bb as f64, y0 as f64 + (z - k[1] as f64) / (k[3] - k[1]) as f64 * bh as f64];
        let drin = |q: [f64; 2]| q[0] > x0 as f64 + 4.0 && q[0] < (x0 + bb) as f64 - 4.0 && q[1] > y0 as f64 + 4.0 && q[1] < (y0 + bh) as f64 - 4.0;
        // ---- the names, each with a pale edge
        let nah = k[2] - k[0] < 60_000.0;
        let Some(land) = self.land else { return };
        // ---- what is destroyed
        ui.draw_clip(x0, y0, bb, bh);
        self.ruinen.zeichnen(ui, land, s, (k[2] - k[0]) as f64 / bb as f64, &p);
        ui.draw_unclip();
        // ---- the front: a line for each side beside the other, on the ground it holds
        if let Some(b) = s.karte.as_ref().and_then(|k| k.kasernen.as_ref()) {
            let besitz = b.besitz();
            if self.front.0 != besitz {
                self.front = (besitz, b.front());
            }
            ui.draw_clip(x0, y0, bb, bh);
            linie(ui, &self.front.1, &p, ui.dp(100) as f64 / 100.0);
            ui.draw_unclip();
        }
        // ---- the barracks: a flag each in the colour of who holds it; on the near map where it stands, on the whole one before the town's name
        let e = ui.dp(100) as f64 / 100.0;
        let kasernen = || s.karte.iter().filter_map(|k| k.kasernen.as_ref()).flat_map(|k| &k.liste);
        for b in kasernen().filter(|_| nah) {
            let q = p(b.fahne.x, b.fahne.z);
            if drin(q) {
                flagge(ui, q, 1.25 * e, b.seite);
            }
        }
        let mut belegt: Vec<[i32; 4]> = Vec::new();
        for (nr, ort) in land.0.orte.iter().enumerate() {
            let (px, farbe) = match ort.art {
                OrtArt::Platz => (15, 0xFF8C_1C14),
                OrtArt::Stuetzpunkt => (12, 0xFF8C_1C14),
                OrtArt::Grossstadt => (17, 0xFF14_1414),
                OrtArt::Stadt => (12, 0xFF24_2420),
                OrtArt::Dorf if nah => (11, 0xFF30_302A),
                _ => continue,
            };
            let q = p(ort.x as f64, ort.z as f64);
            if !drin(q) {
                continue;
            }
            // (a base has no town that shows where it lies: a point does, in the colour of who holds it)
            if !nah && matches!(ort.art, OrtArt::Platz | OrtArt::Stuetzpunkt) {
                let seite = kasernen().find(|b| b.ort == nr).and_then(|b| b.seite);
                for (r, ton) in [(5.0, 0xFFF4_F2E4), (3.6, self::farbe(seite))] {
                    let d = (2.0 * r * e) as i32;
                    ui.draw_color(ton);
                    ui.draw_rrect(q[0] as i32 - d / 2, q[1] as i32 - d / 2, d, d, d / 2);
                }
            }
            let px = ui.dp(px);
            let tw = text_w(&ort.name, px);
            // (over the place; where another name stands already, under it or beside it.  With room for its flag; nothing is written beyond the map's edge)
            let links = ui.dp(if nah { 2 } else { 16 });
            let (rechts, unten) = (ui.dp(2), ui.dp(4));
            let rahmen = |tx: i32, ty: i32| [tx - links, ty - px, tx + tw + rechts, ty + unten];
            let (m, o, u) = (q[0] as i32 - tw / 2, q[1] as i32 - ui.dp(if nah { 9 } else { 5 }), q[1] as i32 + px + ui.dp(if nah { 7 } else { 3 }));
            let innen = |tx: i32| tx.clamp(x0 + links + ui.dp(2), (x0 + bb - tw - ui.dp(3)).max(x0 + links + ui.dp(2)));
            let mut stellen = [(m, o), (m, u), (m + tw / 2, o), (m - tw / 2, o), (m + tw / 2, u), (m - tw / 2, u)].into_iter().map(|s| (innen(s.0), s.1)).filter(|s| s.1 - px >= y0 && s.1 + ui.dp(4) <= y0 + bh);
            let frei = stellen.clone().find(|s| { let r = rahmen(s.0, s.1); !belegt.iter().any(|b| r[0] < b[2] && r[2] > b[0] && r[1] < b[3] && r[3] > b[1]) });
            // (a village's name can be left out, a barracks' cannot)
            let Some((tx, ty)) = frei.or_else(|| if ort.art == OrtArt::Dorf { None } else { stellen.next() }) else { continue };
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                schrift(ui, tx + dx, ty + dy, &ort.name, px, 0xD0F4_F2E4);
            }
            schrift(ui, tx, ty, &ort.name, px, farbe);
            belegt.push(rahmen(tx, ty));
            if let Some(b) = kasernen().find(|b| !nah && b.ort == nr) {
                flagge(ui, [tx as f64 - 14.0 * e, ty as f64 + 1.0], 0.9 * e, b.seite);
            }
        }
        // ---- the landscapes and the waters by their names, where the places leave room: wide letters, pale, as on a map of the country
        let mitte = |k: &Kasten| [0.5 * (k[0] + k[2]), 0.5 * (k[1] + k[3])];
        let mut namen: Vec<(f32, [f32; 2], &str, bool)> = Vec::new();
        for g in &land.0.landschaft.gegenden {
            if g.l.max(g.b) > if nah { 2500.0 } else { 6500.0 } {
                namen.push((g.l * g.b * 1.0e-6, [g.x, g.z], &g.name, false));
            }
        }
        for q in land.0.wasser.seen.iter().filter(|q| q.flaeche > if nah { 6.0e4 } else { 2.0e6 } && !q.name.is_empty()) {
            let m = if q.art == landstrich::seen::Seeart::Meer { [44_000.0, if q.z < 0.0 { landstrich::Z0 + 2600.0 } else { landstrich::Z1 - 2600.0 }] } else { mitte(&q.kasten) };
            namen.push((200.0 + q.flaeche * 1.0e-6, m, &q.name, true));
        }
        for b in land.0.wasser.baender.iter().filter(|b| b.art == landstrich::wasser::Gewaesser::Strom && !b.name.is_empty()) {
            // (the point of the river nearest to the map's middle, a third of the way for the whole land)
            let m = if nah { let m = mitte(k); b.punkte.iter().min_by(|p, q| ((p.0 - m[0]).abs() + (p.1 - m[1]).abs()).total_cmp(&((q.0 - m[0]).abs() + (q.1 - m[1]).abs()))) } else { b.punkte.get(b.punkte.len() / 3) };
            if let Some(m) = m {
                namen.push((60.0, [m.0, m.1], &b.name, true));
            }
        }
        namen.sort_by(|a, b| b.0.total_cmp(&a.0));
        let px = ui.dp(if nah { 14 } else { 12 });
        for (_, o, name, nass) in namen {
            let q = p(o[0] as f64, o[1] as f64);
            let weite = ui.dp(if nass { 1 } else { 3 });
            let zeichen: Vec<char> = name.chars().collect();
            let mut tmp = [0u8; 4];
            let breit: Vec<i32> = zeichen.iter().map(|c| text_w(c.encode_utf8(&mut tmp), px) + weite).collect();
            let tw: i32 = breit.iter().sum();
            let r = [q[0] as i32 - tw / 2 - ui.dp(4), q[1] as i32 - px, q[0] as i32 + tw / 2 + ui.dp(4), q[1] as i32 + ui.dp(5)];
            let innen = r[0] > x0 && r[2] < x0 + bb && r[1] > y0 && r[3] < y0 + bh;
            if !drin(q) || !innen || belegt.iter().any(|b| r[0] < b[2] && r[2] > b[0] && r[1] < b[3] && r[3] > b[1]) {
                continue;
            }
            belegt.push(r);
            let mut x = r[0] + ui.dp(4);
            for (c, b) in zeichen.iter().zip(breit) {
                let s = c.encode_utf8(&mut tmp);
                for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    duenn(ui, x + dx, q[1] as i32 + dy, s, px, 0xD8F4_F2E4);
                }
                duenn(ui, x, q[1] as i32, s, px, if nass { 0xFF14_4878 } else { 0xFF3A_4224 });
                x += b;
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
        if let Some(b) = s.karte.as_ref().and_then(|k| k.kasernen.as_ref()) {
            let stand = crate::texte::fuell(&t("Kasernen: Blau {}, Rot {}, frei {}"), &b.zahl().map(|n| format!("{n}")));
            let tw = text_w(&stand, px);
            schrift(ui, x0 + bb - tw, y0 - ui.dp(12), &stand, px, 0xFFE8_E8DE);
            ui.sem_rect(K_TEXT, 0, [x0 + bb - tw, y0 - ui.dp(28), tw, ui.dp(20)], Some(&stand), 0);
        }
        let fuss = t(if self.nah { "20 km breit   + ganzes Land   M schließen" } else { "104 km breit   + Umgebung   M schließen" });
        schrift(ui, x0, y0 + bh + ui.dp(20), &fuss, ui.dp(12), 0xFFB8_BCA8);
        // ---- (at a loading ramp the panel is the train's)
        if ziele.is_empty() {
            let hilfe = self.feuer.hilfe(s);
            schrift(ui, x0 + bb - text_w(&hilfe, ui.dp(12)), y0 + bh + ui.dp(20), &hilfe, ui.dp(12), 0xFFFF_B347);
            let k = *k;
            self.feuer.zeichnen(ui, [x0, y0, bb, bh], k, s, land);
        }
    }
}

const BLAU: u32 = 0xFF4A_7CC8;
const ROT: u32 = 0xFFC8_4A3C;
const WEISS: u32 = 0xFFF2_F0E6;

/// a barracks as one speaks of it: a town's is that town's, a base and the main barracks have a name of their own
pub fn kasernenname(name: &str) -> alloc::string::String {
    if name.starts_with("Lager ") || name.starts_with("Munster ") { alloc::string::String::from(name) } else { crate::texte::fuell(&t("Kaserne {}"), &[alloc::string::String::from(name)]) }
}

/// the colour of a side's flag (None: nobody's)
pub fn farbe(seite: Option<u8>) -> u32 {
    match seite {
        Some(0) => BLAU,
        Some(_) => ROT,
        None => WEISS,
    }
}

/// the front: blue and red side by side, each on its own ground, a pale edge round both.  The lines have blue on their left
fn linie(ui: &mut Ui, front: &[Vec<[f64; 2]>], p: &dyn Fn(f64, f64) -> [f64; 2], e: f64) {
    let punkt = |ui: &mut Ui, q: [f64; 2], r: f64, c: u32| {
        ui.draw_color(c);
        ui.draw_circle((q[0] * 256.0) as i32, (q[1] * 256.0) as i32, (r * 256.0) as i32, 0);
    };
    for (ab, r, c) in [(0.0, 5.2, 0xB0F4_F2E4), (-1.0, 2.0, BLAU), (1.0, 2.0, ROT)] {
        for l in front {
            for w in l.windows(2) {
                let (a, b) = (p(w[0][0], w[0][1]), p(w[1][0], w[1][1]));
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let lang = physics::math::sqrt(dx * dx + dy * dy);
                // (on the map right of the way is where red lies)
                let q = [-dy / lang.max(0.01) * 2.1 * e * ab, dx / lang.max(0.01) * 2.1 * e * ab];
                let n = (lang / (1.1 * e)) as usize + 1;
                for i in 0..n {
                    let t = i as f64 / n as f64;
                    punkt(ui, [a[0] + dx * t + q[0], a[1] + dy * t + q[1]], r * e, c);
                }
            }
        }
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

/// the place one is at or near (one that has a name: a lone farm has none): its name, whether he is in it
pub fn ort_bei(land: Land, x: f64, z: f64) -> Option<(&'static str, bool)> {
    let (x, z) = (x as f32, z as f32);
    let l: &'static landstrich::Landstrich = land.0;
    l.orte
        .iter()
        .filter(|o| o.art != OrtArt::Platz && !o.name.is_empty())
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
    ruinen: Ruinen,
}

impl Default for Landecke {
    fn default() -> Landecke {
        Landecke { bild: None, ver: 1, arbeit: plat::Job::new(), fertig: Arc::new(SpinLock::new(None)), ruinen: Ruinen::default() }
    }
}

impl Landecke {
    /// the land round a place in a field of the window, `mpp` metres a pixel; `warten`: at once (a script's run)
    pub fn zeichnen(&mut self, ui: &mut Ui, f: [i32; 4], o: [f64; 2], mpp: f64, land: Land, s: &Spiel, warten: bool) {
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
            self.ruinen.zeichnen(ui, land, s, mpp, &|x, z| [f[0] as f64 + 0.5 * f[2] as f64 + (x - o[0]) / mpp, f[1] as f64 + 0.5 * f[3] as f64 + (z - o[1]) / mpp]);
        }
        ui.draw_unclip();
    }
}

fn schrift(ui: &mut Ui, x: i32, y: i32, s: &str, px: i32, farbe: u32) {
    ui.draw_color(farbe);
    ui.draw_text(x, y, s, ((px as u32) << 16) | FONT_BOLD);
}

/// the same in thin letters
fn duenn(ui: &mut Ui, x: i32, y: i32, s: &str, px: i32, farbe: u32) {
    ui.draw_color(farbe);
    ui.draw_text(x, y, s, ((px as u32) << 16) | FONT_REG);
}
