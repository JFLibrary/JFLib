// settings -- game 1's settings menu (a part of app.rs) and what it keeps besides lib/game's input: the picture, the
// frame limit, the volumes, the full screen.  Five pages: mouse, keys, picture, sound, game pad; every page scrolls when
// it does not fit, all of it works with the keyboard (Tab, arrows, Enter, Esc goes back) and with a game pad (pads.rs:
// the D-pad or the left stick walks, left / right change a value, A presses, B goes back, LB / RB change the page)
//
//   Options        the picture (scene.rs: Gfx), the frames a second, the volumes (sound.rs), the full screen (the
//                  desktop's; the browser keeps none); load / store in section "game1" of the settings file beside the
//                  name and the server
//   choice_load    the start menu's map, mode and the bots' difficulty (choice_store), in the same section
//   Pace           the frame limit: whether a frame is due, how long to wait for the next one
//   rows           the list of the keys, built from the ActionMap: an Axis is two rows (forward / back), a Button one;
//                  what an action is called: action_label (an action without a German name shows its own)
//   menu_settings  the pages;  menu_capture: "press a key" over the window (Esc or a pad's B gives up, Backspace clears
//                  the place);  page_pad: the pad's look (sensitivity, dead zone, inverted) and its buttons (pad_lines)
//   clashes        sources bound twice: the page says so, the buttons carry a "!"; nothing is taken away by itself
//
// Every change counts at once; the file is written with a changed binding, when the menu is left and when the window is
// closed.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use base::Ini;
use game::input::{ActionId, ActionKind, ActionMap, Bind, Source};
use game1_core::map::MAPS;
use game1_core::round::Setup;
use game1_core::rules::{DIFF_KEYS, DIFF_MEDIUM, MODE_FFA, MODE_KEYS};
use plat::PadStyle;
use plat::{KC_ALT_LEFT, KC_ALT_RIGHT, KC_DOWN, KC_LEFT, KC_RIGHT, KC_UP, KC_CONTROL_LEFT, KC_CONTROL_RIGHT, KC_ENTER, KC_SHIFT_LEFT, KC_SHIFT_RIGHT, KC_SPACE, KC_TAB};
use ui::*;

use super::{Game1, ID_BACK};
use crate::scene::{Gfx, ShadowMode};
use crate::sound::{Cue, Volumes};

/// (the tabs' own ids follow it)
pub(super) const ID_TABS: u32 = 200;
const ID_PAGE: u32 = 209;
const ID_SENS: u32 = 130;
const ID_FOV: u32 = 131;
const ID_INV_Y: u32 = 132;
const ID_INV_X: u32 = 133;
const ID_SHADOWS: u32 = 210;
const ID_FXAA: u32 = 211;
const ID_SCALE: u32 = 212;
const ID_FPS: u32 = 213;
/// "Vollbild"
const ID_FULL: u32 = 214;
const ID_VOL: u32 = 220;
const ID_VOL_FX: u32 = 221;
const ID_VOL_MENU: u32 = 222;
const ID_RESET: u32 = 230;
const ID_CAPTURE: u32 = 231;
const ID_PAD_SENS: u32 = 240;
const ID_PAD_DZ: u32 = 241;
const ID_PAD_INV_Y: u32 = 242;
const ID_PAD_INV_X: u32 = 243;
/// the pages
const PAGES: [&str; 5] = ["Maus", "Tasten", "Grafik", "Ton", "Gamepad"];
/// the places of the keys: ID_BIND + row x 8 + place
const ID_BIND: u32 = 1000;

/// the shadows' names in the file and on the page
const SHADOWS: [(ShadowMode, &str, &str); 4] =
    [(ShadowMode::Auto, "auto", "Automatisch (nach der Grafikkarte)"), (ShadowMode::Off, "off", "Aus"), (ShadowMode::Low, "low", "Niedrig"), (ShadowMode::High, "high", "Hoch")];
/// the choices of the resolution (percent) and of the frame limit (0: none)
const SCALES: [(u32, &str); 4] = [(100, "Voll (100 %)"), (75, "75 %"), (67, "67 %"), (50, "Halb (50 %)")];
pub const LIMITS: [(u32, &str); 6] = [(0, "Ohne"), (240, "240 Bilder/s"), (144, "144 Bilder/s"), (120, "120 Bilder/s"), (60, "60 Bilder/s"), (30, "30 Bilder/s")];

/// what the settings keep besides the input's (see the module header)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Options {
    pub gfx: Gfx,
    /// frames a second at most (0: as many as come)
    pub fps: u32,
    pub vol: Volumes,
    /// the window in full screen (the desktop; the browser asks only from a click and keeps nothing: always false there)
    pub fullscreen: bool,
}

impl Options {
    /// from section `section` (what is missing or not readable: the default)
    pub fn load(ini: &Ini, section: &str) -> Options {
        let d = Options::default();
        let pick = |key: &str, allowed: &[u32], or: u32| {
            let v = ini.get_int(section, key, or as i64);
            allowed.iter().copied().find(|a| *a as i64 == v).unwrap_or(or)
        };
        let vol = |key: &str, or: i32| ini.get_int(section, key, or as i64).clamp(0, 100) as i32;
        Options {
            gfx: Gfx {
                shadows: ini.get(section, "shadows").and_then(|t| SHADOWS.iter().find(|s| s.1 == t)).map_or(d.gfx.shadows, |s| s.0),
                fxaa: ini.get_int(section, "fxaa", 1) != 0,
                scale: pick("scale", &SCALES.map(|s| s.0), d.gfx.scale),
            },
            fps: pick("fps", &LIMITS.map(|s| s.0), d.fps),
            vol: Volumes { all: vol("volume", d.vol.all), effects: vol("volume_effects", d.vol.effects), menu: vol("volume_menu", d.vol.menu) },
            fullscreen: !cfg!(target_arch = "wasm32") && ini.get_int(section, "fullscreen", 0) == 1,
        }
    }

    pub fn store(&self, ini: &mut Ini, section: &str) {
        ini.set(section, "shadows", SHADOWS.iter().find(|s| s.0 == self.gfx.shadows).map_or("auto", |s| s.1));
        ini.set_int(section, "fxaa", self.gfx.fxaa as i64);
        ini.set_int(section, "scale", self.gfx.scale as i64);
        ini.set_int(section, "fps", self.fps as i64);
        ini.set_int(section, "volume", self.vol.all as i64);
        ini.set_int(section, "volume_effects", self.vol.effects as i64);
        ini.set_int(section, "volume_menu", self.vol.menu as i64);
        if !cfg!(target_arch = "wasm32") {
            ini.set_int(section, "fullscreen", self.fullscreen as i64);
        }
    }
}

/// the start menu's choice of map, mode and the bots' difficulty in section `section` ("map": an id of map::MAPS,
/// "mode": a word of rules::MODE_KEYS, "difficulty": one of rules::DIFF_KEYS); what is missing or unknown: the first map,
/// free-for-all, Mittel
pub fn choice_load(ini: &Ini, section: &str) -> Setup {
    let id = ini.get_int(section, "map", MAPS[0].id as i64);
    let map = MAPS.iter().find(|m| m.id as i64 == id).map_or(MAPS[0].id, |m| m.id);
    let mode = ini.get(section, "mode").and_then(|k| MODE_KEYS.iter().position(|x| *x == k)).map_or(MODE_FFA, |k| k as u8);
    let difficulty = ini.get(section, "difficulty").and_then(|k| DIFF_KEYS.iter().position(|x| *x == k)).map_or(DIFF_MEDIUM, |k| k as u8);
    Setup { map, mode, difficulty }
}

/// the start menu's choice into section `section`
pub fn choice_store(ini: &mut Ini, section: &str, s: Setup) {
    ini.set_int(section, "map", s.map as i64);
    ini.set(section, "mode", MODE_KEYS.get(s.mode as usize).copied().unwrap_or(MODE_KEYS[0]));
    ini.set(section, "difficulty", DIFF_KEYS.get(s.difficulty as usize).copied().unwrap_or(DIFF_KEYS[DIFF_MEDIUM as usize]));
}

/// the frame limit (see the module header): frames due at even times, whatever wakes the window in between (the mouse)
#[derive(Clone, Copy, Debug, Default)]
pub struct Pace {
    due_us: u64,
}

impl Pace {
    /// is a frame due now (fps 0: always); then the next one is due a period later
    pub fn due(&mut self, now_us: u64, fps: u32) -> bool {
        if fps == 0 {
            self.due_us = now_us;
            return true;
        }
        let period = 1_000_000 / fps as u64;
        // (a clock or a limit that changed: from now on)
        if self.due_us > now_us + period {
            self.due_us = now_us;
        }
        if now_us < self.due_us {
            return false;
        }
        // (a frame late by more than a period is not caught up)
        self.due_us = if self.due_us + period <= now_us { now_us + period } else { self.due_us + period };
        true
    }

    /// milliseconds until the window should look again
    pub fn wait_ms(&self, now_us: u64) -> u32 {
        (self.due_us.saturating_sub(now_us) / 1000).clamp(1, 50) as u32
    }
}

/// a line of the keys' page: an action, and for an Axis which way (+1 / -1; a Button: +1)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub action: ActionId,
    pub way: f64,
}

/// every action that takes keys, in the map's order
pub fn rows(map: &ActionMap) -> Vec<Row> {
    let mut v = Vec::new();
    for action in map.ids() {
        match map.kind(action) {
            ActionKind::Button => v.push(Row { action, way: 1.0 }),
            ActionKind::Axis => v.extend([Row { action, way: 1.0 }, Row { action, way: -1.0 }]),
            ActionKind::Motion => {}
        }
    }
    v
}

/// what an action is called on the page
pub fn action_label(name: &str, way: f64) -> String {
    String::from(match (name, way < 0.0) {
        ("forward", false) => "Vorwärts",
        ("forward", true) => "Rückwärts",
        ("strafe", false) => "Nach rechts",
        ("strafe", true) => "Nach links",
        ("jump", _) => "Springen",
        ("crouch", _) => "Ducken",
        ("walk", _) => "Leise gehen",
        ("fire", _) => "Schießen",
        ("reload", _) => "Nachladen",
        ("weapon1", _) => "Waffe 1",
        ("weapon2", _) => "Waffe 2",
        ("weapon3", _) => "Waffe 3",
        ("weapon4", _) => "Waffe 4",
        ("next_weapon", _) => "Nächste Waffe",
        ("prev_weapon", _) => "Vorige Waffe",
        ("zoom", _) => "Zielfernrohr",
        ("scores", _) => "Punktetafel",
        ("look_x", _) => "Umsehen links/rechts",
        ("look_y", _) => "Umsehen oben/unten",
        (n, false) => n,
        (n, true) => return format!("{n} (andere Richtung)"),
    })
}

/// what a source is called on the page: the keys without a letter in German on every platform (plat::key_label gives
/// Windows' names in capitals, "LEER" for the space bar; Linux and the browser the codes' English names)
pub fn source_label(s: Source) -> String {
    String::from(match s {
        Source::Key(KC_SPACE) => "Leertaste",
        Source::Key(KC_TAB) => "Tab",
        Source::Key(KC_ENTER) => "Eingabe",
        Source::Key(KC_SHIFT_LEFT) => "Umschalt",
        Source::Key(KC_SHIFT_RIGHT) => "Umschalt rechts",
        Source::Key(KC_CONTROL_LEFT) => "Strg",
        Source::Key(KC_CONTROL_RIGHT) => "Strg rechts",
        Source::Key(KC_ALT_LEFT) => "Alt",
        Source::Key(KC_ALT_RIGHT) => "Alt Gr",
        Source::Key(KC_UP) => "Pfeil hoch",
        Source::Key(KC_DOWN) => "Pfeil runter",
        Source::Key(KC_LEFT) => "Pfeil links",
        Source::Key(KC_RIGHT) => "Pfeil rechts",
        s => return s.label(),
    })
}

/// what a game pad does, from the action map (a line per action with a pad's source: "Springen: A"; an axis both its
/// ways), the buttons named as a pad of that style prints them, and the pause (Menu: the app's, no action)
pub fn pad_lines(map: &ActionMap, style: PadStyle) -> Vec<String> {
    let mut v: Vec<String> = map
        .ids()
        .filter_map(|a| {
            let pads: Vec<String> = map.binds(a).iter().filter(|b| b.source.is_pad()).map(|b| b.source.label_for(style)).collect();
            if pads.is_empty() {
                return None;
            }
            let name = map.name(a);
            let what = if map.kind(a) == ActionKind::Axis { format!("{} / {}", action_label(name, 1.0), action_label(name, -1.0)) } else { action_label(name, 1.0) };
            Some(format!("{}: {}", what, pads.join(" oder ")))
        })
        .collect();
    v.push(format!("Pause: {}", Source::PadButton(plat::PAD_START as u8).label_for(style)));
    v
}

impl Row {
    pub fn label(&self, map: &ActionMap) -> String {
        action_label(map.name(self.action), self.way)
    }

    /// the sources of this line (a pad's stay bound and are not shown here: the page of the pad lists them, pad_lines)
    pub fn sources(&self, map: &ActionMap) -> Vec<Source> {
        let axis = map.kind(self.action) == ActionKind::Axis;
        map.binds(self.action).iter().filter(|b| !b.source.is_pad() && (!axis || (b.scale < 0.0) == (self.way < 0.0))).map(|b| b.source).collect()
    }

    /// `to` at place `at` of this line (behind the last one: one more), None: the place is cleared.  A source this
    /// action has elsewhere moves here -> false: the action cannot take it (the wheel walks nowhere)
    pub fn rebind(&self, map: &mut ActionMap, at: usize, to: Option<Source>) -> bool {
        let axis = map.kind(self.action) == ActionKind::Axis;
        if to.is_some_and(|s| !map.kind(self.action).takes(s) || (axis && matches!(s, Source::WheelUp | Source::WheelDown))) {
            return false;
        }
        let old = self.sources(map).get(at).copied();
        if old == to {
            return true;
        }
        let mut binds: Vec<Bind> = Vec::new();
        let new = to.map(|s| Bind::scaled(s, if axis { self.way } else { 1.0 }));
        let mut placed = false;
        for b in map.binds(self.action) {
            if Some(b.source) == old {
                binds.extend(new);
                placed = true;
            } else if Some(b.source) != to {
                binds.push(*b);
            }
        }
        if !placed {
            binds.extend(new);
        }
        map.set_binds(self.action, &binds)
    }
}

/// every source bound to two lines: the source and their names
pub fn clashes(map: &ActionMap) -> Vec<(Source, Vec<String>)> {
    let mut v: Vec<(Source, Vec<String>)> = Vec::new();
    for r in rows(map) {
        for s in r.sources(map) {
            match v.iter_mut().find(|x| x.0 == s) {
                Some(x) => x.1.push(r.label(map)),
                None => v.push((s, alloc::vec![r.label(map)])),
            }
        }
    }
    v.retain(|x| x.1.len() > 1);
    v
}

/// a place of the keys' page that waits for a press
#[derive(Clone, Copy, Debug)]
pub struct Capture {
    row: Row,
    at: usize,
    /// the button that asked (it gets the focus back)
    button: u32,
    asked: bool,
}

/// the menu's own state
#[derive(Default)]
pub struct Menu {
    pub page: i32,
    pub capture: Option<Capture>,
    /// why the last press was not taken
    note: String,
}

impl Game1 {
    /// the pages over the window (see the module header)
    pub(super) fn menu_settings(&mut self, ui: &mut Ui, w: i32, h: i32) {
        let (x, y, pw, ph) = Game1::plate(ui, w, h, 560, 640);
        ui.next_rect_px(x, y, pw, ph);
        ui.box_begin(super::ID_PANEL, BOX_V, 8);
        if h >= ui.dp(440) {
            ui.heading(1, TS_TITLE, "Einstellungen");
        }
        ui.next_size(-1, 0);
        // (a pad: left / right on the tabs, LB / RB anywhere)
        let mut page = self.menu.page;
        self.padm.stop(ID_TABS);
        let d = self.padm.step(ui, ID_TABS) + self.padm.page();
        if d != 0 {
            page = (page + d).clamp(0, PAGES.len() as i32 - 1);
        }
        if ui.tabs(ID_TABS, &mut page, &PAGES) & EV_ACT != 0 || page != self.menu.page {
            self.menu.page = page;
            self.menu.note.clear();
            self.sound.play(Cue::Click, None);
            ui.scroll_to(ID_PAGE, 0, 0);
        }
        ui.next_size(-1, -1);
        ui.scroll_begin(ID_PAGE, SC_V | BOX_V);
        // (room for the scroll bar and for the focus rings)
        ui.next_size(-1, 0);
        ui.box_begin(0, BOX_V | pad(6), if self.menu.page == 1 { 4 } else { 8 });
        match self.menu.page {
            1 => self.page_keys(ui),
            2 => self.page_picture(ui),
            3 => self.page_sound(ui),
            4 => self.page_pad(ui),
            _ => self.page_mouse(ui),
        }
        ui.box_end();
        ui.scroll_end();
        if self.press(ui, ID_BACK, "Zurück") {
            self.close_settings();
        }
        ui.box_end();
        if self.menu.capture.is_some() {
            self.menu_capture(ui, w, h);
        } else if self.padm.back() | self.padm.menu() {
            // (a pad's B or Menu: back, as Esc)
            self.sound.play(Cue::Click, None);
            self.close_settings();
        }
    }

    /// back to the menu before, the settings written
    pub(super) fn close_settings(&mut self) {
        self.settings_open = false;
        self.menu.capture = None;
        self.menu.note.clear();
        self.save();
    }

    fn page_mouse(&mut self, ui: &mut Ui) {
        ui.text(TS_CAPTION, &format!("Empfindlichkeit der Maus: {:.2}", self.sens as f64 / 100.0));
        ui.next_size(-1, 0);
        self.padm.slider(ui, ID_SENS, &mut self.sens, 5, 1000, 5);
        ui.text(TS_CAPTION, &format!("Sichtfeld: {}°", self.fov));
        ui.next_size(-1, 0);
        self.padm.slider(ui, ID_FOV, &mut self.fov, 70, 120, 1);
        self.padm.checkbox(ui, ID_INV_Y, "Maus oben/unten umkehren", &mut self.inv_y);
        self.padm.checkbox(ui, ID_INV_X, "Maus links/rechts umkehren", &mut self.inv_x);
        // (the values take effect at once)
        self.mouse_now();
    }

    /// the game pad: which one, its look (sensitivity, dead zone, inverted; at once), what its buttons do
    fn page_pad(&mut self, ui: &mut Ui) {
        let pads = ui.gamepads().to_vec();
        // (the pad that plays, else the first)
        let pad = self.input.active_pad().and_then(|a| pads.iter().find(|p| p.index == a)).or(pads.first());
        match pad {
            Some(p) => ui.text(TS_BODY | TX_WRAP, &format!("Gamepad: {}", p.name)),
            None if cfg!(target_arch = "wasm32") => ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, "Kein Gamepad verbunden. Im Browser erscheint es nach einem Druck auf einen seiner Knöpfe."),
            None => ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, "Kein Gamepad verbunden."),
        };
        ui.text(TS_CAPTION, &format!("Empfindlichkeit des Gamepads: {:.2}", self.pad_sens as f64 / 100.0));
        ui.next_size(-1, 0);
        self.padm.slider(ui, ID_PAD_SENS, &mut self.pad_sens, 10, 500, 5);
        ui.text(TS_CAPTION, &format!("Totzone der Sticks: {} %", self.pad_dz));
        ui.next_size(-1, 0);
        self.padm.slider(ui, ID_PAD_DZ, &mut self.pad_dz, 0, 40, 1);
        self.padm.checkbox(ui, ID_PAD_INV_Y, "Gamepad oben/unten umkehren", &mut self.pad_inv_y);
        self.padm.checkbox(ui, ID_PAD_INV_X, "Gamepad links/rechts umkehren", &mut self.pad_inv_x);
        self.pad_now();
        ui.spacer(4);
        ui.text(TS_BODY_STRONG, "Belegung");
        for line in pad_lines(self.input.map(), pad.map_or(PadStyle::Xbox, |p| p.style)) {
            ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, &line);
        }
        ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, "In den Menüs: Steuerkreuz oder linker Stick wählt, links und rechts ändern, A bestätigt, B geht zurück, LB und RB wechseln die Seite.");
    }

    fn page_keys(&mut self, ui: &mut Ui) {
        let map = self.input.map();
        let rows = rows(map);
        let clash = clashes(map);
        let lines: Vec<(String, Vec<Source>)> = rows.iter().map(|r| (r.label(map), r.sources(map))).collect();
        let fixed: Vec<String> = map
            .ids()
            .filter(|a| map.kind(*a) == ActionKind::Motion)
            .map(|a| format!("{}: {}", action_label(map.name(a), 1.0), map.binds(a).iter().filter(|b| !b.source.is_pad()).map(|b| source_label(b.source)).collect::<Vec<_>>().join(", ")))
            .collect();
        ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, "Auf einen Platz klicken (oder Enter), dann die Taste, die Maustaste oder das Mausrad drücken.");
        if !self.menu.note.is_empty() {
            ui.text(TS_BODY_STRONG | TX_WRAP, &self.menu.note);
        }
        for (s, who) in &clash {
            ui.text(TS_BODY_STRONG | TX_ACCENT | TX_WRAP, &format!("! {} ist doppelt belegt: {}", source_label(*s), who.join(" und ")));
        }
        for (k, (label, sources)) in lines.iter().enumerate() {
            ui.next_size(-1, 0);
            ui.box_begin(0, BOX_H | BOX_XCENTER, 6);
            ui.next_size(-1, 0);
            ui.text(TS_BODY | TX_ELLIPSIS, label);
            // (two places; an action with more from the file shows them all)
            for at in 0..sources.len().clamp(2, 4) {
                let source = sources.get(at);
                let text = match source {
                    Some(s) if clash.iter().any(|c| c.0 == *s) => format!("! {}", source_label(*s)),
                    Some(s) => source_label(*s),
                    None => String::from("–"),
                };
                let id = ID_BIND + k as u32 * 8 + at as u32;
                ui.next_size(if sources.len() > 2 { 92 } else { 130 }, 0);
                self.padm.stop(id);
                if ui.button(id, &text) & EV_ACT != 0 || self.padm.hit(ui, id) {
                    self.sound.play(Cue::Click, None);
                    self.menu.note.clear();
                    self.menu.capture = Some(Capture { row: rows[k], at, button: id, asked: false });
                }
            }
            ui.box_end();
        }
        for t in &fixed {
            ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, t);
        }
        // (the keys no line binds: Esc is the lock's, F11 the window's; the browser keeps F11 for itself)
        ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, if cfg!(target_arch = "wasm32") { "Pause: Esc (fest)" } else { "Pause: Esc · Vollbild: F11 (beide fest)" });
        ui.spacer(4);
        if self.press(ui, ID_RESET, "Alle Tasten auf den Standard zurücksetzen") {
            self.input.edit_map(|m| m.reset_all());
            self.menu.note = String::from("Alle Tasten sind wieder im Standard.");
            self.save();
        }
    }

    /// "press a key": a plate over the window that takes the next key, mouse button or wheel notch
    fn menu_capture(&mut self, ui: &mut Ui, w: i32, h: i32) {
        let Some(mut c) = self.menu.capture else { return };
        if !c.asked {
            c.asked = true;
            self.menu.capture = Some(c);
            self.input.start_capture();
            ui.focus(ID_CAPTURE);
        }
        ui.draw_color(0xC010_141C);
        ui.draw_rect(0, 0, w, h);
        ui.next_rect_px(0, 0, w, h);
        ui.next_flags(HB_KEYS | HB_CURSOR_SET);
        ui.canvas_label("Taste wählen");
        let inp = ui.canvas(ID_CAPTURE, None, 0, 0).clone();
        let (x, y, pw, ph) = Game1::plate(ui, w, h, 420, 110);
        ui.next_rect_px(x, y, pw, ph);
        ui.box_begin(0, BOX_V, 8);
        ui.text(TS_SUBTITLE | TX_WRAP, &c.row.label(self.input.map()));
        ui.text(TS_BODY | TX_WRAP, "Taste, Maustaste oder Mausrad drücken …");
        ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, if self.padm.connected > 0 { "Rücktaste: Platz leeren · Esc oder B: abbrechen" } else { "Rücktaste: Platz leeren · Esc: abbrechen" });
        ui.box_end();
        let mut done: Option<Option<Option<Source>>> = None; // Some(None): given up, Some(Some(to)): the place gets this
        // (a pad binds nothing here: its B gives up)
        if self.padm.back() {
            done = Some(None);
        }
        if inp.ev & EV_FOCUS != 0 {
            while let Some(k) = ui.key_event_take() {
                if !k.down || k.repeat || done.is_some() {
                    continue;
                }
                match k.vk {
                    VK_ESCAPE => done = Some(None),
                    VK_BACK => done = Some(Some(None)),
                    _ => self.input.key(k.code, true),
                }
            }
        }
        for b in 1..=7u8 {
            if inp.pressed & (1 << b) != 0 {
                self.input.button(b, true);
            }
        }
        if inp.wheel_y != 0 {
            self.input.wheel(if inp.wheel_y > 0 { 1.0 } else { -1.0 });
        }
        if done.is_none() {
            done = self.input.take_capture().map(|s| Some(Some(s)));
        }
        let Some(end) = done else { return };
        // (a capture that was given up ends in the input too: the next press is an input again)
        if self.input.capturing() {
            self.input.key(plat::KC_ESCAPE, true);
            self.input.take_capture();
        }
        self.menu.capture = None;
        ui.focus(c.button);
        if let Some(to) = end {
            if self.input.edit_map(|m| c.row.rebind(m, c.at, to)) {
                self.sound.play(Cue::Click, None);
                self.save();
            } else if let Some(s) = to {
                self.menu.note = format!("{} geht für „{}“ nicht.", source_label(s), c.row.label(self.input.map()));
            }
        }
    }

    fn page_picture(&mut self, ui: &mut Ui) {
        let o = &mut self.opts;
        let padm = &mut self.padm;
        let mut choose = |ui: &mut Ui, id: u32, title: &str, names: &[&str], now: usize| -> usize {
            ui.text(TS_CAPTION, title);
            ui.next_size(-1, 0);
            let mut k = now as i32;
            padm.combobox(ui, id, &mut k, names);
            k.clamp(0, names.len() as i32 - 1) as usize
        };
        let k = SHADOWS.iter().position(|s| s.0 == o.gfx.shadows).unwrap_or(0);
        o.gfx.shadows = SHADOWS[choose(ui, ID_SHADOWS, "Schatten", &SHADOWS.map(|s| s.2), k)].0;
        let k = SCALES.iter().position(|s| s.0 == o.gfx.scale).unwrap_or(0);
        o.gfx.scale = SCALES[choose(ui, ID_SCALE, "Auflösung der 3D-Ansicht", &SCALES.map(|s| s.1), k)].0;
        let k = LIMITS.iter().position(|s| s.0 == o.fps).unwrap_or(0);
        o.fps = LIMITS[choose(ui, ID_FPS, "Bildrate begrenzen", &LIMITS.map(|s| s.1), k)].0;
        let mut fxaa = o.gfx.fxaa as i32;
        padm.checkbox(ui, ID_FXAA, "Kanten glätten (FXAA)", &mut fxaa);
        o.gfx.fxaa = fxaa != 0;
        // the full screen: what the window has (the browser's page too: its Esc leaves it); the desktop keeps it, F11
        let was = Game1::fullscreen(ui) as i32;
        let mut full = was;
        padm.checkbox(ui, ID_FULL, if cfg!(target_arch = "wasm32") { "Vollbild" } else { "Vollbild (F11)" }, &mut full);
        if full != was {
            self.set_fullscreen(ui, full != 0);
        }
        ui.text(TS_CAPTION, &format!("Gezeichnet werden gerade {:.0} Bilder/s", self.rate.2));
        ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, "Auf einem schwachen Rechner helfen die Schatten und die Auflösung am meisten. Die Änderungen gelten sofort.");
    }

    fn page_sound(&mut self, ui: &mut Ui) {
        let v = &mut self.opts.vol;
        let mut probe = None;
        for (id, name, x, cue) in [(ID_VOL, "Gesamt", &mut v.all, Cue::Shot(0)), (ID_VOL_FX, "Effekte", &mut v.effects, Cue::Shot(0)), (ID_VOL_MENU, "Menü", &mut v.menu, Cue::Click)] {
            let text = if *x == 0 { format!("{name}: stumm") } else { format!("{name}: {x} %") };
            ui.text(TS_CAPTION, &text);
            ui.next_size(-1, 0);
            // (let go, or a pad's step: how it sounds now)
            let (ev, moved) = self.padm.slider(ui, id, x, 0, 100, 5);
            if ev & EV_COMMIT != 0 || moved {
                probe = Some(cue);
            }
        }
        if let Some(c) = probe {
            self.sound.vol = self.opts.vol;
            self.sound.play(c, None);
        }
        if cfg!(target_vendor = "apple") {
            ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, "Auf dem Mac gibt es noch keinen Klang.");
        }
    }
}
