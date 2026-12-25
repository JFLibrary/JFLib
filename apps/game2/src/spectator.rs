// spectator -- "Spectator Cam" of the pause menu, in every world: the window's side of it (the flight, what is solid, the ground the player is
// put on: game2_core spectator.rs).  A module of app.rs: it works with the window's own state, app.rs calls it at a few places.
//
//   zuschauen      it begins at the picture's own place (menu_pause's button)
//   zuschau_taste  a key pressed: Esc back to the start, T the player to where it is
//   zuschau_pad    the pad: its sticks and triggers are taken away from the game, Y as T, B and Start as Esc
//   zuschau_bild   a frame: the way of the camera, then the picture from there
//   zuschau_hud    the speed, the height over the ground, the nearest place of the region, the keys
//   zuschau_ende   back to the start: from far off a dark sheet lies over the picture until everything there is loaded again
//
// The game does not tick meanwhile, so whoever flies, falls or fights stands still in the air and goes on at the same place.  What only the
// picture has goes on: clouds, wind, water, smoke (LebenBild::takt runs ahead of the game's and comes back with the view).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::View;
use game2_core::flugplatz::Land;
use game2_core::spectator::{Kamera, Steuern};
use game2_core::spiel::{Modus, Spiel, TAKTE};
use landstrich::orte::OrtArt;
use physics::Vec3;
use ui::*;

use super::{App2, PadEingabe, Zustand, DREH_PAD, DREH_TASTEN, ID_VIEW};
use crate::hud::{komma, Griff, Hud, Masz, Schrift, DUNKEL, GELB, HELL, LEISE, OL, OR};
use crate::szene::{Figurbild, LebenBild, Moment, FELD};
use crate::texte::{fuell, t};

pub const ID_KNOPF: u32 = 125;

/// its texts besides those the window has already (t_menu.rs: every text has its line in ui.tsv)
pub const TEXTE: [&str; 14] = [
    "Spectator Cam",
    "über dem Boden",
    "Nächster Ort",
    "hoch, runter",
    "hierher teleportieren",
    "zurück zum Startpunkt",
    "Kein Teleport: {}",
    "Zurück zum Startpunkt …",
    "Hier ist kein freier Platz in der Nähe.",
    "Erst die Szene zu Ende sehen.",
    "Erst das Gespräch beenden.",
    "Erst von der Werkbank aufstehen.",
    "Erst die Schicht beenden.",
    "Erst mit dem Zug ankommen.",
];

/// so far from the start (m; the town, the land) what is round it must be loaded anew; at least so many frames and seconds (no mere
/// flash), at most so many seconds under the sheet
pub const FERN: [f64; 2] = [60.0, 150.0];
pub const BILDER: u32 = 4;
pub const KURZ: f64 = 0.2;
pub const LANGE: f64 = 12.0;
/// nearer than this (m) the picture still is the one from the player's own seat
const AM_PLATZ: f64 = 2.0;
/// from how far on the picture begins (szene.rs AB)
const AB: f64 = 0.05;

pub struct Zuschauer {
    pub kamera: Kamera,
    /// the view it left
    start: View,
    /// how far the picture's time ran ahead (ticks); its own clock (s)
    voraus: f64,
    uhr: f64,
    pad: PadEingabe,
    /// a sentence, until when (its clock)
    sagt: (String, f64),
    /// on the way back: frames, seconds
    rueck: Option<(u32, f64)>,
}

impl Zuschauer {
    /// where the world is loaded instead of round the player
    pub(super) fn fokus(&self) -> Option<Vec3> {
        self.rueck.is_none().then_some(self.kamera.ort)
    }
}

/// the village or town that is nearest, how far its first houses are (m; 0: in it)
pub fn naechster_ort(land: Land, x: f64, z: f64) -> Option<(&'static str, f64)> {
    land.0
        .orte
        .iter()
        .filter(|o| matches!(o.art, OrtArt::Platz | OrtArt::Grossstadt | OrtArt::Stadt | OrtArt::Dorf) && !o.name.is_empty())
        .map(|o| {
            let (dx, dz) = (x - o.x as f64, z - o.z as f64);
            (o.name.as_str(), (physics::math::sqrt(dx * dx + dz * dz) - o.radius as f64).max(0.0))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// metres as one reads them
fn weit(m: f64) -> String {
    if m < 9.95 {
        format!("{} m", komma(m, 1))
    } else if m < 9950.0 {
        format!("{} m", (m + 0.5) as i64)
    } else {
        format!("{} km", komma(m / 1000.0, 1))
    }
}

impl App2 {
    pub(super) fn zuschauen(&mut self, ui: &mut Ui) {
        let Some(s) = self.spiel.as_ref() else { return };
        let grenze = self.welt.as_ref().map_or(self.orte.grenze, |w| w.flugraum(&self.orte));
        let start = self.szene.borrow().bild.ansicht;
        self.zuschauer = Some(Zuschauer { kamera: Kamera::neu(s, &start, grenze), start, voraus: 0.0, uhr: 0.0, pad: PadEingabe::default(), sagt: (String::new(), 0.0), rueck: None });
        self.zustand = Zustand::Zuschauen;
        self.nichts_gedrueckt();
        ui.focus(ID_VIEW);
    }

    /// no key and no press of one mode is one of the other
    fn nichts_gedrueckt(&mut self) {
        self.tasten.clear();
        (self.blick, self.zoom, self.maus) = ((0.0, 0.0), 0.0, None);
        (self.benutzen, self.hinlegen, self.fernglas, self.springen, self.weiter, self.hupe) = (false, false, false, false, false, false);
        (self.feuer, self.gedrueckt, self.nachladen, self.mg, self.gefecht, self.neu_aufstellen) = (false, false, false, false, false, false);
        (self.auf, self.nebel, self.arbeit, self.kuppeln, self.wechsel) = (false, false, false, false, 0);
        (self.platz, self.waffe, self.antwort) = (None, None, None);
        // (a button that is down now fires nothing)
        self.abzug = true;
    }

    pub(super) fn zuschau_taste(&mut self, code: u32) {
        match code {
            plat::KC_ESCAPE => {
                self.zuschau_ende();
                self.esc = self.ver;
            }
            plat::KC_T => self.zuschau_teleport(),
            _ => {}
        }
    }

    pub(super) fn zuschau_pad(&mut self) {
        let Some(z) = self.zuschauer.as_mut() else { return };
        let p = core::mem::take(&mut self.pad);
        z.pad = p;
        self.zoom += f64::from(p.werkzeug);
        if p.auf || p.pause {
            self.zuschau_ende();
        } else if p.hupe {
            self.zuschau_teleport();
        }
    }

    /// back to where he was
    pub(super) fn zuschau_ende(&mut self) {
        let Some(z) = self.zuschauer.as_mut().filter(|z| z.rueck.is_none()) else { return };
        if (z.kamera.ort - z.start.eye).length() > FERN[usize::from(self.heide)] {
            z.rueck = Some((0, 0.0));
            self.szene.borrow_mut().schnell(true);
        } else {
            self.zuschau_fertig();
        }
    }

    fn zuschau_fertig(&mut self) {
        if self.zuschauer.take().is_some_and(|z| z.rueck.is_some()) {
            self.szene.borrow_mut().schnell(false);
        }
        self.nichts_gedrueckt();
        self.zustand = Zustand::Spielen;
        self.zuschau_aus = self.last_us;
    }

    /// the player to where the camera is
    fn zuschau_teleport(&mut self) {
        let (Some(s), Some(z)) = (self.spiel.as_mut(), self.zuschauer.as_mut()) else { return };
        if z.rueck.is_some() {
            return;
        }
        if s.teleport_grund().is_some() || !s.teleport(&z.kamera) {
            z.sagt = (s.teleport_grund().map_or_else(|| t("Hier ist kein freier Platz in der Nähe."), |g| fuell(&t("Kein Teleport: {}"), &[t(g)])), z.uhr + 4.0);
            return;
        }
        self.vorher = Some(Moment::von(s));
        self.jetzt = self.vorher;
        self.leben = [LebenBild::von(s), LebenBild::von(s)];
        (self.akku, self.kam_rest) = (0.0, [0.0; 2]);
        self.zuschau_fertig();
    }

    /// after App2::bild, which made the picture of the start
    pub(super) fn zuschau_bild(&mut self, dt: f64) {
        let halt = |k: u32| self.tasten.contains(&k);
        let ax = |a: bool, b: bool| f64::from(i8::from(a) - i8::from(b));
        let (Some(s), Some(z)) = (self.spiel.as_ref(), self.zuschauer.as_mut()) else { return };
        let ((mx, my), rasten) = (core::mem::take(&mut self.blick), core::mem::take(&mut self.zoom));
        z.voraus += dt * f64::from(TAKTE);
        z.uhr += dt;
        let mut sz = self.szene.borrow_mut();
        sz.bild.leben.takt += z.voraus;
        // ---- on the way back: the start's own picture until everything there is loaded
        if let Some((n, seit)) = z.rueck.as_mut() {
            *n += 1;
            *seit += dt;
            let da = *n >= BILDER && *seit > KURZ && sz.land_wartet() == 0 && sz.geladen(s.fernblick()) || *seit > LANGE;
            drop(sz);
            if da {
                self.zuschau_fertig();
            }
            return;
        }
        // ---- the keys, the pad's sticks and triggers, the mouse
        let p = z.pad;
        let mehr = |a: f64, b: f64| if b.abs() > a.abs() { b } else { a };
        let q = |v: f64| v * v.abs() * DREH_PAD * dt;
        let e = Steuern {
            vor: mehr(ax(halt(plat::KC_W), halt(plat::KC_S)), -p.links.1),
            rechts: mehr(ax(halt(plat::KC_D), halt(plat::KC_A)), p.links.0),
            hoch: mehr(ax(halt(plat::KC_SPACE) || halt(plat::KC_E), halt(plat::KC_C) || halt(plat::KC_Q)), p.gas - p.bremse),
            dreh: [
                mx + ax(halt(plat::KC_RIGHT), halt(plat::KC_LEFT)) * DREH_TASTEN * dt + q(p.rechts.0),
                my + ax(halt(plat::KC_DOWN), halt(plat::KC_UP)) * DREH_TASTEN * dt + q(p.rechts.1),
            ],
            rasten,
        };
        let von = z.kamera.ort;
        z.kamera.schritt(s, &e, dt);
        let v = z.kamera.ansicht();
        let bild = &mut sz.bild;
        (bild.ansicht, bild.fov, bild.schnell) = (v, FELD, (v.eye - von).length());
        // ---- the player seen from outside: on foot, at the wheel, in his seat
        let am_platz = (v.eye - z.start.eye).length() < AM_PLATZ;
        if s.modus == Modus::ZuFuss && !s.am_werk() && s.kapitel.as_ref().is_none_or(|k| k.held_sichtbar()) {
            let f = s.figur.position;
            let d = v.eye - Vec3::new(f.x, v.eye.y.clamp(f.y, f.y + game2_core::spiel::KOPF), f.z);
            bild.figur = (d.length() > 0.6).then_some(Figurbild { ort: f, gier: s.gier, gang: self.gang });
        }
        let w = &mut bild.leben.waffe;
        (w.ich, w.zielen, w.glas) = (false, 0.0, Default::default());
        if !am_platz {
            (bild.ab, bild.im_panzer, bild.waerme) = (AB, false, false);
            let g = &mut bild.leben.gefecht;
            if let Some(st) = g.mein.and_then(|i| g.panzer.get_mut(i)) {
                st.platz = game2_core::panzer::Platz::Kommandant;
            }
        }
        // ---- the people of the town round the camera, not round the player
        if s.leben.is_some() {
            bild.leben.leute = crate::bild_leute::Stand::um(s, &v, v.eye);
        }
    }

    pub(super) fn zuschau_hud(&mut self, ui: &mut Ui, w: i32, h: i32) {
        let (Some(s), Some(z)) = (self.spiel.as_ref(), self.zuschauer.as_ref()) else { return };
        self.ecken.lager.neues_bild();
        let m = Masz::neu(w, h, f64::from(ui.dp(100)) / 100.0);
        let mut hud = Hud { ui, m, lager: &mut self.ecken.lager, pad: self.pad_zuletzt };
        let h = &mut hud;
        if z.rueck.is_some() {
            h.rechteck(0.0, 0.0, m.w, m.h, DUNKEL);
            h.text(0.5 * m.w, 0.5 * m.h, &t("Zurück zum Startpunkt …"), Schrift::neu(24.0, HELL).mitte());
            return;
        }
        // ---- left: how fast, how high, where
        let ort = s.karte.as_ref().and_then(|k| k.gelaende.land).and_then(|l| naechster_ort(l, z.kamera.ort.x, z.kamera.ort.z));
        let kmh = 3.6 * z.kamera.tempo();
        let mut werte = alloc::vec![
            (t("Tempo"), format!("{} km/h", if kmh < 9.95 { komma(kmh, 1) } else { format!("{}", (kmh + 0.5) as i64) }), 22.0),
            (t("über dem Boden"), weit(z.kamera.hoehe(s)), 22.0),
        ];
        if let Some((name, d)) = ort {
            werte.push((t("Nächster Ort"), if d < 1.0 { String::from(name) } else { format!("{name}, {}", weit((d / 100.0 + 0.5) as i64 as f64 * 100.0)) }, 16.0));
        }
        let b = if m.klein { 320.0 } else { 350.0 };
        let hoch = 52.0 + 30.0 * werte.len() as f64;
        let (x, y) = (m.rand(), m.h - m.rand() - hoch);
        h.platte(x, y, b, hoch, OR, 0.72);
        h.text(x + 18.0, y + 30.0, &t("Spectator Cam"), Schrift::neu(18.0, GELB).fett());
        for (i, (was, wert, g)) in werte.iter().enumerate() {
            let y = y + 62.0 + 30.0 * i as f64;
            let links = h.text(x + 18.0, y, was, Schrift::neu(16.0, LEISE));
            h.text_in(x + b - 18.0, y, wert, b - 50.0 - links, Schrift::neu(*g, HELL).fett().rechts());
        }
        // ---- right: the keys
        let grund = s.teleport_grund();
        let griffe = [
            (Griff::neu("W A S D", "LS", "fliegen"), HELL),
            (Griff::neu("Leertaste C", "RT LT", "hoch, runter"), HELL),
            (Griff::neu("maus-rad", "RB LB", "schneller, langsamer"), HELL),
            (Griff::mit("T", "Y", grund.map_or_else(|| t("hierher teleportieren"), |g| fuell(&t("Kein Teleport: {}"), &[t(g)]))), if grund.is_some() { LEISE } else { HELL }),
            (Griff::neu("Esc", "B", "zurück zum Startpunkt"), HELL),
        ];
        let f = Schrift::neu(16.0, HELL);
        let b = griffe.iter().map(|g| h.griffe_breit(core::slice::from_ref(&g.0), f)).fold(0.0, f64::max) + 36.0;
        let hoch = 20.0 + 29.0 * griffe.len() as f64;
        let (x, y) = (m.w - m.rand() - b, m.h - m.rand() - hoch);
        h.platte(x, y, b, hoch, OL, 0.72);
        for (i, (g, farbe)) in griffe.iter().enumerate() {
            h.griffe(x + 18.0, y + 30.0 + 29.0 * i as f64, core::slice::from_ref(g), Schrift::neu(16.0, *farbe), None);
        }
        // ---- what did not work
        if z.uhr < z.sagt.1 {
            let f = Schrift::neu(20.0, HELL).fett();
            let b = h.breit(&z.sagt.0, f) + 48.0;
            h.platte(0.5 * (m.w - b), 0.72 * m.h, b, 48.0, OL | OR, 0.8);
            h.text(0.5 * m.w, 0.72 * m.h + 31.0, &z.sagt.0, f.mitte());
        }
    }
}

/// (scripts, tests) where the player is and what he does, without a word in the picture
pub fn lage(s: &Spiel, z: Option<&Zuschauer>) -> Vec<String> {
    let o = s.fokus();
    let mut v = alloc::vec![format!("Spieler: {:.1} {:.1} {:.1}, {:?}", o.x, o.y, o.z, s.modus)];
    if let Some(z) = z {
        v.push(format!("Kamera: {:.1} {:.1} {:.1}, Stufe {}", z.kamera.ort.x, z.kamera.ort.y, z.kamera.ort.z, z.kamera.stufe));
    }
    v
}
