// app -- game 1's window: a ui.gpu_view over the whole window (scene.rs) with the HUD and the menus drawn over it
//
//   start menu      name, server (desktop; the browser plays on the server the page came from), room code, the map,
//                   the mode and the bots' difficulty (map::MAPS, rules::MODE_NAMES, rules::DIFF_NAMES: for a new room
//                   and the practice; joining plays the room's); create a room, join one by its code, practice against
//                   bots in this process, settings
//   playing         a click into the view locks the pointer (that click fires nothing: game::Input); the HUD: health,
//                   ammo, crosshair, hit marker, kill feed, the room's code, the round (time, limit, the team scores),
//                   the names over the figures in sight in Team; Tab holds the scoreboard (by team in Team); the end of a
//                   round shows the winner and the scoreboard
//   pause           the lock ended (Esc is the lock's, docs/GAME.md G7a): the room (code, map, mode, the bots'
//                   difficulty), continue, settings, leave the room
//   settings        settings.rs: mouse, keys, picture, sound, game pad; kept with lib/game's ActionMap/MouseSettings/
//                   PadSettings (Input::store) and the game's own keys in config://settings.ini
// Every menu takes the keyboard's focus when it opens (Tab, arrows, Enter) and rolls when the window is too small for it.
// The sounds of a frame (play.rs: ears) go to the player of sound.rs; a run with --script or --mute has no output.
// Without a room the view shows the chosen map from a slowly circling camera.
//
// Game pads (wave 4; the user's decisions of 2026-11-24, docs/GAME.md G7a): a pad plays without the pointer lock.  The
// menus walk with it (pads.rs: the D-pad or the left stick, A, B, LB / RB); A on a way into a room or on "Weiterspielen",
// B or Menu in the pause starts playing with the pad, and that press reaches the input as it is: lib/game starts pad play
// with it and swallows it (it fires nothing), as the lock's click.  While a menu is open the input sees the pads without
// their presses (pads::masked), so nothing else starts it.  Menu (or Esc, which no lock takes then) pauses: the pad is
// let go (Input::pad_frame with none: lib/game's pause); playing under the lock, Menu ends the lock.  A click asks for
// the lock as before and the lock ends pad play.
// Full screen (the setting "Vollbild", F11): the desktop's window as the settings keep it, applied at the start; when the
// window manager or the user leaves it by itself the setting follows (UIC_FULLSCREEN).  The browser asks the page's
// Fullscreen API only from the click on the setting (a gesture), keeps nothing and leaves F11 to the browser.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::cell::RefCell;

use base::settings::{Schema, Settings};
use game::audio::Speakers;
use game::input::{Input, MouseSettings, PadSettings};
use game::net::client::Phase;
use game::{FirstPerson, Vec3};
use game1_core::map::{Map, MAPS};
use game1_core::round::{MapSet, Setup};
use game1_core::rules::{gun_of, DIFFICULTIES, DIFF_NAMES, GAME_NAME, HEALTH, HEALTH_UNIT, MODES, MODE_NAMES, MODE_TEAM, PHASE_END, PHASE_SETUP, TEAM_NAMES, TEAM_NONE, WEAPONS, WS_PATH, W_NONE};
use plat::Gamepad;
use ui::*;

#[path = "settings.rs"]
pub mod settings;

use settings::{choice_load, choice_store, Menu, Options, Pace};

use crate::look;
use crate::pads::{masked, PadMenu};
use crate::play::{Controls, Play};
use crate::scene::{Frame, View};
use crate::sound::{Cue, Player};

const ID_VIEW: u32 = 100;
const ID_NAME: u32 = 110;
const ID_SERVER: u32 = 111;
const ID_CODE: u32 = 112;
const ID_MAP: u32 = 113;
const ID_MODE: u32 = 114;
const ID_DIFF: u32 = 115;
const ID_CREATE: u32 = 120;
const ID_JOIN: u32 = 121;
const ID_PRACTICE: u32 = 122;
const ID_SETTINGS: u32 = 123;
const ID_QUIT: u32 = 124;
const ID_CONTINUE: u32 = 125;
const ID_LEAVE: u32 = 126;
const ID_BACK: u32 = 127;
const ID_PANEL: u32 = 140;
const ID_ROLL: u32 = 141;
/// what the start menu's text boxes hold (lib/ui's textbox: bytes with the closing NUL; 0 held nothing, until
/// 2026-12-04 none of the three took a character): a name (the room keeps MAX_NAME characters of it, more may be typed),
/// an address with its port, a code or a link with one
const CAP_NAME: u32 = 4 * game::net::room::MAX_NAME as u32 + 32;
const CAP_SERVER: u32 = 300;
const CAP_CODE: u32 = 300;
pub const TIMER_FRAME: u32 = 1;
pub const CMD_QUIT: u32 = 1;
/// (scripts: `cmd 2`) the settings from their file again, as at the next start
pub const CMD_RELOAD: u32 = 2;
/// (scripts: `cmd 3`, the practice) the round ends now as at the kill limit: the end of a round to look at
pub const CMD_ROUND_END: u32 = 3;
/// F11 (the command table): the window's full screen on or off (the desktop; the browser keeps F11 for itself)
pub const CMD_FULL: u32 = 4;
/// the browser's build
const WEB: bool = cfg!(target_arch = "wasm32");

static SCHEMA: Schema = Schema::new(1, &[]);
const SETTINGS: &str = "config://settings.ini";

/// bots in the practice mode
const PRACTICE_BOTS: usize = 7;

/// the game's window (see the module header)
pub struct Game1 {
    view: Rc<RefCell<View>>,
    ver: u32,
    /// every map, parsed once
    maps: Arc<MapSet>,
    input: Input,
    controls: Controls,
    settings: Settings,
    play: Option<Play>,
    settings_open: bool,
    name: String,
    server: String,
    code: String,
    /// the start menu's choice: the map (an index of map::MAPS), the mode (MODE_*), the bots' difficulty (DIFF_*)
    map_pick: i32,
    mode_pick: i32,
    diff_pick: i32,
    sens: i32,
    fov: i32,
    inv_y: i32,
    inv_x: i32,
    /// the pad's look (Input::pad_settings): the sensitivity and the dead zone in hundredths, inverted
    pad_sens: i32,
    pad_dz: i32,
    pad_inv_y: i32,
    pad_inv_x: i32,
    /// the menus' pad state (pads.rs)
    padm: PadMenu,
    /// the setting "Vollbild" was applied to the window (once at the start, again after `cmd 2`)
    fs_applied: bool,
    message: String,
    orbit: f64,
    last_us: u64,
    sound: Player,
    /// the speakers may sound (not in a script's run, not with --mute)
    speak: bool,
    scripted: bool,
    /// the picture, the frame limit, the volumes; the settings menu's own state; when the next frame is due
    opts: Options,
    menu: Menu,
    pace: Pace,
    /// the menu shown last (0 none, 1 start, 2 pause, 3 settings): one that opens takes the focus
    shown: u8,
    /// the frames drawn a second, counted twice a second: since when, from which frame, the number
    rate: (u64, u64, f64),
    /// (--stats) the measurements of a room (stats.rs)
    stats: Option<crate::stats::Stats>,
}

impl Game1 {
    pub fn new(maps: Arc<MapSet>) -> Game1 {
        let (amap, controls) = Controls::map();
        let mut input = Input::new(amap);
        // (a scripted run never reads or writes the person's settings)
        let scripted = plat::args().iter().any(|a| a == "--script");
        let settings = Settings::open(if scripted { "mem://game1/settings.ini" } else { SETTINGS }, &SCHEMA);
        input.load(settings.ini(), "input");
        // (a line of the keys from before the pads: their defaults beside it)
        input.edit_map(Controls::pad_defaults);
        let ps = *input.pad_settings();
        let ini = settings.ini();
        let name = String::from(ini.get("game1", "name").unwrap_or("Spieler"));
        let server = String::from(ini.get("game1", "server").unwrap_or(""));
        let fov = ini.get_int("game1", "fov", 100).clamp(60, 130) as i32;
        // (a map or a mode this program does not know: the first)
        let choice = choice_load(ini, "game1");
        let map_pick = MAPS.iter().position(|m| m.id == choice.map).unwrap_or(0) as i32;
        let mode_pick = choice.mode as i32;
        let diff_pick = choice.difficulty as i32;
        let m = *input.mouse();
        let view = Rc::new(RefCell::new(View::new(Game1::map_of(&maps, map_pick))));
        let speak = !scripted && !plat::args().iter().any(|a| a == "--mute");
        let opts = Options::load(ini, "game1");
        let mut g = Game1 {
            view,
            ver: 0,
            maps,
            input,
            controls,
            settings,
            play: None,
            settings_open: false,
            name,
            server,
            code: String::new(),
            map_pick,
            mode_pick,
            diff_pick,
            sens: (m.sensitivity * 100.0) as i32,
            fov,
            inv_y: m.invert_y as i32,
            inv_x: m.invert_x as i32,
            pad_sens: (ps.sensitivity * 100.0 + 0.5) as i32,
            pad_dz: (ps.dead_zone * 100.0 + 0.5) as i32,
            pad_inv_y: ps.invert_y as i32,
            pad_inv_x: ps.invert_x as i32,
            padm: PadMenu::default(),
            fs_applied: false,
            message: String::new(),
            orbit: 0.0,
            last_us: 0,
            sound: Player::new(),
            speak,
            scripted,
            opts,
            menu: Menu::default(),
            pace: Pace::default(),
            shown: 0,
            rate: (0, 0, 0.0),
            stats: crate::stats::Stats::wanted(),
        };
        g.apply();
        g
    }

    /// the map of a choice of the start menu (one the set lacks: its first)
    fn map_of(maps: &MapSet, pick: i32) -> Arc<Map> {
        MAPS.get(pick as usize).and_then(|m| maps.get(m.id)).unwrap_or(maps.first().1).clone()
    }

    /// the start menu's choice
    pub fn setup(&self) -> Setup {
        Setup { map: MAPS.get(self.map_pick as usize).map_or(MAPS[0].id, |m| m.id), mode: (self.mode_pick as usize).min(MODES - 1) as u8, difficulty: (self.diff_pick as usize).min(DIFFICULTIES - 1) as u8 }
    }

    /// the picture and the volumes as the settings have them (every frame: a change shows at once)
    fn apply(&mut self) {
        self.view.borrow_mut().gfx = self.opts.gfx;
        self.sound.vol = self.opts.vol;
    }

    /// the mouse as the settings have it
    fn mouse_now(&mut self) {
        let mut m: MouseSettings = *self.input.mouse();
        m.sensitivity = self.sens as f64 / 100.0;
        m.invert_y = self.inv_y != 0;
        m.invert_x = self.inv_x != 0;
        self.input.set_mouse(m);
    }

    /// the pad as the settings have it (a value the page did not move stays as the file had it, unrounded)
    fn pad_now(&mut self) {
        let mut p: PadSettings = *self.input.pad_settings();
        let hundredths = |v: f64| (v * 100.0 + 0.5) as i32;
        if hundredths(p.sensitivity) != self.pad_sens {
            p.sensitivity = self.pad_sens as f64 / 100.0;
        }
        if hundredths(p.dead_zone) != self.pad_dz {
            p.dead_zone = self.pad_dz as f64 / 100.0;
        }
        p.invert_y = self.pad_inv_y != 0;
        p.invert_x = self.pad_inv_x != 0;
        self.input.set_pad_settings(p);
    }

    /// (scripts) the settings from their file again: what the next start would read
    fn reload(&mut self) {
        let fresh = Game1::new(self.maps.clone());
        self.input = fresh.input;
        self.opts = fresh.opts;
        (self.map_pick, self.mode_pick, self.diff_pick) = (fresh.map_pick, fresh.mode_pick, fresh.diff_pick);
        (self.sens, self.fov, self.inv_x, self.inv_y) = (fresh.sens, fresh.fov, fresh.inv_x, fresh.inv_y);
        (self.pad_sens, self.pad_dz, self.pad_inv_x, self.pad_inv_y) = (fresh.pad_sens, fresh.pad_dz, fresh.pad_inv_x, fresh.pad_inv_y);
        self.settings = fresh.settings;
        // (the full screen as the file has it, as at the start)
        self.fs_applied = false;
    }

    /// the window in full screen or not (the setting "Vollbild", F11): kept on the desktop; the browser asks the page's
    /// Fullscreen API from the click that led here and keeps nothing (module header)
    fn set_fullscreen(&mut self, ui: &mut Ui, on: bool) {
        ui.window_fullscreen(0, on);
        if !WEB {
            self.opts.fullscreen = on;
            self.save();
        }
    }

    /// the window is in full screen (or asked to be: window_state follows the app at once)
    fn fullscreen(ui: &mut Ui) -> bool {
        ui.window_state(0) & UWS_FULLSCREEN != 0
    }

    fn save(&mut self) {
        self.mouse_now();
        self.pad_now();
        let setup = self.setup();
        let ini = self.settings.ini_mut();
        choice_store(ini, "game1", setup);
        self.input.store(ini, "input");
        ini.set("game1", "name", &self.name);
        ini.set("game1", "server", &self.server);
        ini.set_int("game1", "fov", self.fov as i64);
        self.opts.store(ini, "game1");
        self.settings.save();
    }

    /// the vertical field of view from the setting (the setting is the horizontal one at 16:9, as games count it)
    fn fov_y(&self, aspect: f64) -> f64 {
        let h = self.fov as f64 * core::f64::consts::PI / 180.0;
        let t = physics::math::sin(h * 0.5) / physics::math::cos(h * 0.5);
        let _ = aspect;
        2.0 * physics::math::atan2(t / (16.0 / 9.0), 1.0)
    }

    /// into a room (`how`: ID_CREATE, ID_JOIN, ID_PRACTICE); by a pad (`pad`): without the lock, the pad's press starts
    /// pad play (frame)
    fn start(&mut self, ui: &mut Ui, how: u32, pad: bool) {
        self.message.clear();
        let name = game::net::room::clean_name(&self.name).unwrap_or_else(|| String::from("Spieler"));
        self.name = name.clone();
        self.save();
        let room = if how == ID_JOIN {
            match game::net::room::room_from_link(&self.code) {
                Some(c) => Some(c),
                None => {
                    self.message = String::from("Der Raumcode hat sechs Zeichen (ohne 0, O, 1, I, L).");
                    return;
                }
            }
        } else {
            None
        };
        let setup = self.setup();
        let play = if how == ID_PRACTICE {
            // (the bots' randomness from the clock: plat has no system random numbers in the browser)
            Ok(Play::practice_with(&name, PRACTICE_BOTS, setup, self.maps.clone(), plat::time_us().wrapping_mul(0x9e37_79b9_7f4a_7c15)))
        } else {
            match endpoint(&self.server) {
                Ok(ep) => Play::online(ep, &name, room, Some(setup), self.maps.clone()),
                Err(e) => Err(e),
            }
        };
        match play {
            Ok(p) => {
                self.play = Some(p);
                self.input.release_all();
                if !pad {
                    ui.pointer_lock(true);
                }
                ui.focus(ID_VIEW);
            }
            Err(e) => self.message = format!("Keine Verbindung: {}", e),
        }
    }

    fn leave(&mut self, ui: &mut Ui) {
        if let (Some(s), Some(p)) = (self.stats.as_mut(), self.play.as_ref()) {
            s.end(ui, ID_VIEW, plat::task::now_us(), self.view.borrow().stats.frames, p);
        }
        if let Some(mut p) = self.play.take() {
            p.close();
        }
        ui.pointer_lock(false);
        // (pad play ends with the room: the next way into one starts it again with its own press)
        if self.input.pad_playing() {
            self.input.pad_frame(&[], 0.0);
        }
        self.sound.stop();
        self.sound.play(Cue::Click, None);
        self.settings_open = false;
    }

    /// the sounds of this frame from the camera
    fn hear(&mut self, dt: f64) {
        if let Some(p) = &mut self.play {
            for h in p.ears.cues.drain(..) {
                self.sound.hear(h);
            }
        }
        let v = self.view.borrow();
        let mut ear = FirstPerson::new(v.frame.eye);
        (ear.yaw, ear.pitch) = (v.frame.yaw, v.frame.pitch);
        self.sound.keep = self.play.is_some();
        let mut speakers = Speakers;
        self.sound.update(dt, &ear.view(), if self.speak { Some(&mut speakers) } else { None });
    }

    /// a button of a menu over the panel's whole width, a pad's stop (A presses it) -> pressed (and heard)
    fn press(&mut self, ui: &mut Ui, id: u32, label: &str) -> bool {
        ui.next_size(-1, 0);
        self.padm.stop(id);
        let hit = ui.button(id, label) & EV_ACT != 0 || self.padm.hit(ui, id);
        if hit {
            self.sound.play(Cue::Click, None);
        }
        hit
    }

    /// a dark plate in the middle of the window for pw x ph DIP, smaller when the window is -> its inside (px)
    fn plate(ui: &mut Ui, w: i32, h: i32, pw: i32, ph: i32) -> (i32, i32, i32, i32) {
        let edge = ui.dp(16);
        let (pw, ph) = (ui.dp(pw).min(w - 2 * edge).max(1), ui.dp(ph).min(h - 2 * edge).max(1));
        let (x, y) = ((w - pw) / 2, (h - ph) / 2);
        ui.draw_color(0xE61C_2230);
        ui.draw_rrect(x - edge, y - edge, pw + 2 * edge, ph + 2 * edge, ui.dp(14));
        (x, y, pw, ph)
    }

    /// the panel of the menus: a box on a plate in the middle of the window; it rolls when the window is too small
    fn panel(ui: &mut Ui, w: i32, h: i32, pw: i32, ph: i32) {
        let (x, y, pw, ph) = Game1::plate(ui, w, h, pw, ph);
        ui.next_rect_px(x, y, pw, ph);
        ui.scroll_begin(ID_ROLL, SC_V | BOX_V);
        ui.next_size(-1, 0);
        ui.box_begin(ID_PANEL, BOX_V, 8);
    }

    fn panel_end(ui: &mut Ui) {
        ui.box_end();
        ui.scroll_end();
    }

    /// (frame) a pad's press in a menu that leads into play: A on "Raum erstellen", "Raum beitreten" or "Üben gegen Bots"
    /// (into a room without the lock), A on "Weiterspielen", B or Menu in the pause -> it does (the press is no more the
    /// menus': it reaches the input as it is and starts pad play)
    fn pad_into_play(&mut self, ui: &mut Ui) -> bool {
        if self.settings_open {
            return false;
        }
        let f = ui.focused();
        if self.play.is_none() {
            if matches!(f, ID_CREATE | ID_JOIN | ID_PRACTICE) && self.padm.hit(ui, f) {
                self.sound.play(Cue::Click, None);
                self.start(ui, f, true);
                return self.play.is_some();
            }
            return false;
        }
        if self.input.playing() {
            return false;
        }
        let go = (f == ID_CONTINUE && self.padm.hit(ui, f)) | self.padm.back() | self.padm.menu();
        if go {
            self.sound.play(Cue::Click, None);
            ui.focus(ID_VIEW);
        }
        go
    }

    /// what the menus say about the pads (a pad is connected)
    fn pad_hint(&self, ui: &mut Ui, text: &str) {
        if self.padm.connected > 0 {
            ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, text);
        }
    }

    fn menu_start(&mut self, ui: &mut Ui, w: i32, h: i32) {
        let web = cfg!(target_arch = "wasm32");
        let pads = if self.padm.connected > 0 { 22 } else { 0 };
        Game1::panel(ui, w, h, 380, (if web { 540 } else { 640 }) + pads + if self.message.is_empty() { 0 } else { 24 });
        ui.heading(1, TS_TITLE, GAME_NAME);
        ui.text(TS_BODY | TX_SECONDARY, "Ein schneller Cartoon-Shooter, auch im Team.");
        ui.spacer(6);
        ui.text(TS_CAPTION, "Name");
        ui.next_size(-1, 0);
        ui.textbox(ID_NAME, Some("Spieler"), &mut self.name, CAP_NAME);
        if !web {
            ui.text(TS_CAPTION, "Server (Adresse:Port)");
            ui.next_size(-1, 0);
            ui.textbox(ID_SERVER, Some("127.0.0.1"), &mut self.server, CAP_SERVER);
        }
        ui.text(TS_CAPTION, "Raumcode zum Beitreten");
        ui.next_size(-1, 0);
        ui.textbox(ID_CODE, Some("z. B. K7QX3M"), &mut self.code, CAP_CODE);
        // the map, the mode and the bots' difficulty of a new room (kept in the settings as soon as they change)
        let was = (self.map_pick, self.mode_pick, self.diff_pick);
        ui.text(TS_CAPTION, "Karte");
        ui.next_size(-1, 0);
        let names: alloc::vec::Vec<&str> = MAPS.iter().map(|m| m.name).collect();
        self.padm.combobox(ui, ID_MAP, &mut self.map_pick, &names);
        // (the mode and the bots side by side: the menu fits a window of 720 pixels)
        ui.next_size(-1, 0);
        ui.box_begin(0, BOX_H, 8);
        for (id, caption) in [(ID_MODE, "Spielart"), (ID_DIFF, "Bots")] {
            ui.next_size(-1, 0);
            ui.box_begin(0, BOX_V, 8);
            ui.text(TS_CAPTION, caption);
            ui.next_size(-1, 0);
            if id == ID_MODE {
                self.padm.combobox(ui, ID_MODE, &mut self.mode_pick, &MODE_NAMES);
            } else {
                self.padm.combobox(ui, ID_DIFF, &mut self.diff_pick, &DIFF_NAMES);
            }
            ui.box_end();
        }
        ui.box_end();
        self.map_pick = self.map_pick.clamp(0, MAPS.len() as i32 - 1);
        self.mode_pick = self.mode_pick.clamp(0, MODES as i32 - 1);
        self.diff_pick = self.diff_pick.clamp(0, DIFFICULTIES as i32 - 1);
        if was != (self.map_pick, self.mode_pick, self.diff_pick) {
            self.sound.play(Cue::Click, None);
            self.save();
        }
        ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, "Gilt für neue Räume und das Üben.");
        ui.spacer(6);
        // (a pad's A on these three starts in pad_into_play, before the input sees the pads)
        if self.press(ui, ID_CREATE, "Raum erstellen") {
            self.start(ui, ID_CREATE, false);
        }
        if self.press(ui, ID_JOIN, "Raum beitreten") {
            self.start(ui, ID_JOIN, false);
        }
        if self.press(ui, ID_PRACTICE, "Üben gegen Bots") {
            self.start(ui, ID_PRACTICE, false);
        }
        if self.press(ui, ID_SETTINGS, "Einstellungen") {
            self.settings_open = true;
        }
        if !web && self.press(ui, ID_QUIT, "Beenden") {
            ui.quit();
        }
        self.pad_hint(ui, "Gamepad: Steuerkreuz wählt, A bestätigt.");
        if !self.message.is_empty() {
            ui.text(TS_CAPTION | TX_WRAP, &self.message);
        }
        Game1::panel_end(ui);
    }

    fn menu_pause(&mut self, ui: &mut Ui, w: i32, h: i32) {
        Game1::panel(ui, w, h, 340, 262 + if self.padm.connected > 0 { 30 } else { 0 });
        ui.heading(1, TS_TITLE, "Pause");
        let room = self.play.as_ref().map(|p| p.hud.room.clone()).unwrap_or_default();
        if !room.is_empty() {
            ui.text(TS_BODY | TX_WRAP, &format!("Raum {} – den Code weitergeben, um gemeinsam zu spielen", room));
        }
        if let Some(r) = self.play.as_ref().and_then(|p| p.hud.round) {
            ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, &room_line(&r));
        }
        ui.spacer(6);
        if self.press(ui, ID_CONTINUE, "Weiterspielen") {
            ui.pointer_lock(true);
            ui.focus(ID_VIEW);
        }
        if self.press(ui, ID_SETTINGS, "Einstellungen") {
            self.settings_open = true;
        }
        if self.press(ui, ID_LEAVE, "Raum verlassen") {
            self.leave(ui);
        }
        self.pad_hint(ui, "Gamepad: Steuerkreuz wählt, A bestätigt, B oder Menü spielt weiter.");
        Game1::panel_end(ui);
    }
}

/// the server's address -> an endpoint: "host:port" or "host" (DEFAULT_PORT); UDP on the desktop, the WebSocket of
/// the page's own server in the browser
pub fn endpoint(server: &str) -> Result<netchan::Endpoint, String> {
    let s = server.trim();
    if cfg!(target_arch = "wasm32") {
        return Ok(netchan::Endpoint::WebSocket(if s.is_empty() { String::from(WS_PATH) } else { format!("ws://{}{}", s, WS_PATH) }));
    }
    #[cfg(any(windows, target_os = "linux", target_vendor = "apple"))]
    {
        let s = if s.is_empty() { "127.0.0.1" } else { s };
        if let Some(a) = plat::net::SocketAddr::parse(s) {
            return Ok(netchan::Endpoint::Udp(a));
        }
        let (host, port) = match s.rsplit_once(':') {
            Some((h, p)) if !h.contains(':') || h.ends_with(']') => (h, p.parse::<u16>().map_err(|_| format!("{} ist kein Port", p))?),
            _ => (s, game1_core::rules::DEFAULT_PORT),
        };
        let addrs = plat::net::resolve(host, port).map_err(|e| format!("{}: {}", host, e))?;
        addrs.into_iter().next().map(netchan::Endpoint::Udp).ok_or_else(|| format!("{}: keine Adresse", host))
    }
    #[cfg(not(any(windows, target_os = "linux", target_vendor = "apple")))]
    {
        Err(String::from("auf diesem Gerät gibt es kein Netz"))
    }
}

/// what a room plays: map, mode, the bots' difficulty ("Werft · Jeder gegen jeden · Bots: Mittel")
pub fn room_line(r: &game1_core::round::Room) -> String {
    format!("{} · {} · Bots: {}", MAPS.iter().find(|m| m.id == r.map).map_or("?", |m| m.name), MODE_NAMES[r.mode as usize % MODES], DIFF_NAMES[r.difficulty as usize % DIFFICULTIES])
}

/// a colour with alpha
fn argb(a: u32, rgb: u32) -> u32 {
    (a << 24) | (rgb & 0x00ff_ffff)
}

fn text(ui: &mut Ui, x: i32, y: i32, s: &str, px: i32, bold: bool, color: u32) {
    // (a shadow under the text keeps it readable on every background)
    ui.draw_color(0xA000_0000);
    ui.draw_text(x + 1, y + 1, s, ((px as u32) << 16) | if bold { FONT_BOLD } else { FONT_REG });
    ui.draw_color(color);
    ui.draw_text(x, y, s, ((px as u32) << 16) | if bold { FONT_BOLD } else { FONT_REG });
}

/// between the names of the kill feed.  Only characters of the app's own fonts (JFLib Sans, a subset): what they lack
/// shows as "?" where no system font steps in, in the browser and in headless pictures (a sign from mathematics stood
/// here before; the group "menu" checks every text of the game)
pub const FEED_MARK: &str = "›";

/// the HUD's measure on a window of this height (1: 900 pixels)
fn hud_scale(h: i32) -> f64 {
    (h as f64 / 900.0).clamp(0.7, 2.0)
}

/// the baseline of the ammunition (px): at the lower edge, left of which the weapon ends; on a window narrower than 4:3
/// the weapon shrinks into the corner under it (look::vm_fit), so it stands above the weapon
pub fn ammo_base(w: i32, h: i32) -> i32 {
    let fit = look::vm_fit(w as f64 / h.max(1) as f64);
    let edge = h - (28.0 * hud_scale(h)) as i32;
    if fit < 1.0 { edge.min(h - (AMMO_LIFT * fit * h as f64) as i32) } else { edge }
}

/// how high the ammunition stands on a narrow window, in the weapon's measure (the tops of the four at rest lie at 0.28 to
/// 0.32)
const AMMO_LIFT: f64 = 0.35;

/// an estimate of a text's width (the HUD aligns right)
fn text_w(s: &str, px: i32) -> i32 {
    (s.chars().count() as f64 * px as f64 * 0.56) as i32
}

/// each team's colour in the HUD (by TEAM_*; sRGB, brighter than the jackets: readable on the dark plates and the
/// picture): white for none, red-orange, blue
pub const TEAM_HUD: [u32; 3] = [0xFFFF_FFFF, 0xFFFF_6B35, 0xFF5E_A6FF];

/// where a point of the world shows in a window of w x h (None: behind the camera)
fn project(f: &Frame, w: i32, h: i32, p: Vec3) -> Option<(i32, i32)> {
    let (dir, right, up) = game::camera::basis(f.yaw, f.pitch);
    let d = p - f.eye;
    let z = d.dot(dir);
    if z < 0.3 {
        return None;
    }
    let t = physics::math::sin(f.fov * 0.5) / physics::math::cos(f.fov * 0.5);
    let x = d.dot(right) / (z * t * (w as f64 / h.max(1) as f64));
    let y = d.dot(up) / (z * t);
    Some(((w as f64 * 0.5 * (1.0 + x)) as i32, (h as f64 * 0.5 * (1.0 - y)) as i32))
}

/// whole seconds, rounded up (0 only at the end)
fn whole_secs(secs: f64) -> i64 {
    let s = secs.max(0.0);
    let n = s as i64;
    if (n as f64) < s { n + 1 } else { n }
}

/// minutes and seconds
fn clock(secs: f64) -> String {
    let s = whole_secs(secs);
    format!("{}:{:02}", s / 60, s % 60)
}

impl Game1 {
    /// over the ammunition: the weapon's name, above it the four by their keys (the one in hand bright, an empty one red)
    fn hud_weapons(ui: &mut Ui, hud: &crate::play::Hud, right: i32, bottom: i32, k: f64) {
        let s = |v: f64| (v * k) as i32;
        let name = gun_of(hud.weapon).name;
        text(ui, right - text_w(name, s(14.0)), bottom, name, s(14.0), true, 0xFFFF_E080);
        for i in 0..WEAPONS {
            let held = i == hud.weapon as usize;
            let (x, y, a) = (right - s(26.0) * (WEAPONS - i) as i32 + s(4.0), bottom - s(44.0), s(22.0));
            ui.draw_color(if held { 0xC0FF_E080 } else { 0x7010_1418 });
            ui.draw_rrect(x, y, a, a, s(5.0));
            let c = if hud.rounds[i] == 0 { 0xFFFF_5040 } else if held { 0xFF10_1418 } else { 0xC0FF_FFFF };
            ui.draw_color(c);
            ui.draw_text(x + s(7.0), y + s(17.0), &format!("{}", i + 1), ((s(15.0) as u32) << 16) | FONT_BOLD);
        }
    }

    fn hud(&self, ui: &mut Ui, w: i32, h: i32, scores: bool) {
        let Some(p) = &self.play else { return };
        let k = hud_scale(h);
        let s = |v: f64| (v * k) as i32;
        let hud = &p.hud;
        let (cx, cy) = (w / 2, h / 2);
        let fx = |v: i32| v << 8; // 24.8 for lines
        match hud.phase {
            Some(Phase::Playing) => {}
            Some(Phase::Refused(r)) => {
                text(ui, cx - s(220.0), cy, &format!("Der Server hat abgelehnt ({}): Raum voll oder unbekannt.", r), s(20.0), true, 0xFFFF_FFFF);
                return;
            }
            Some(Phase::Closed) => {
                text(ui, cx - s(160.0), cy, "Die Verbindung ist zu Ende.", s(22.0), true, 0xFFFF_FFFF);
                return;
            }
            _ => {
                text(ui, cx - s(80.0), cy, "Verbinde …", s(24.0), true, 0xFFFF_FFFF);
                return;
            }
        }
        let round = hud.round;
        let end = round.is_some_and(|r| r.phase == PHASE_END);
        // damage: a red frame
        if hud.hurt > 0.0 {
            let a = (hud.hurt / 0.35 * 120.0) as u32;
            ui.draw_color(argb(a, 0xd0_2020));
            let t = s(26.0);
            ui.draw_rect(0, 0, w, t);
            ui.draw_rect(0, h - t, w, t);
            ui.draw_rect(0, 0, t, h);
            ui.draw_rect(w - t, 0, t, h);
        }
        // the names over the figures in sight (Team; not under the scoreboard)
        if !(scores || end) {
            let v = self.view.borrow();
            for t in &hud.tags {
                if let Some((x, y)) = project(&v.frame, w, h, t.at) {
                    let px = s(15.0);
                    text(ui, x - text_w(&t.name, px) / 2, y, &t.name, px, true, TEAM_HUD[t.team as usize % 3]);
                }
            }
        }
        if let Some(r) = round.filter(|r| r.phase == PHASE_SETUP) {
            // the room waits for its creator's choice: nobody moves yet
            let line = String::from("Raum wird eingerichtet …");
            let what = format!("{} · {} · Bots: {}", MODE_NAMES[r.next.mode as usize % MODES], MAPS.iter().find(|m| m.id == r.next.map).map_or("?", |m| m.name), DIFF_NAMES[r.next.difficulty as usize % DIFFICULTIES]);
            text(ui, cx - text_w(&line, s(24.0)) / 2, cy - s(40.0), &line, s(24.0), true, 0xFFFF_E080);
            text(ui, cx - text_w(&what, s(16.0)) / 2, cy - s(12.0), &what, s(16.0), false, 0xFFFF_FFFF);
        } else if end {
            Game1::hud_winner(ui, hud, w, h, k);
        } else if hud.dead {
            let line = if hud.killer.is_empty() { String::from("Du bist raus – gleich geht's weiter") } else { format!("{} hat dich erwischt – gleich geht's weiter", hud.killer) };
            // (smaller where the window is narrower than the line)
            let px = (s(24.0) as f64 * ((w - s(30.0)) as f64 / text_w(&line, s(24.0)).max(1) as f64).min(1.0)) as i32;
            text(ui, cx - text_w(&line, px) / 2, cy - s(40.0), &line, px, true, 0xFFFF_E080);
        } else {
            // the crosshair: four short lines and a dot
            let (g, l, t) = (s(5.0).max(3), s(9.0).max(5), s(2.0).max(1) as i32);
            ui.draw_color(0xF0FF_FFFF);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                ui.draw_line(fx(cx + dx * g), fx(cy + dy * g), fx(cx + dx * (g + l)), fx(cy + dy * (g + l)), fx(t));
            }
            ui.draw_circle(fx(cx), fx(cy), fx(t.max(2)), 0);
            // the hit marker: an X, red for a kill, yellow for a head shot
            if hud.hit > 0.0 {
                let c = if hud.hit_kill { 0xFFFF_3030 } else if hud.hit_head { 0xFFFF_D030 } else { 0xFFFF_FFFF };
                ui.draw_color(c);
                let (a, b) = (s(8.0), s(16.0));
                for (dx, dy) in [(1, 1), (-1, 1), (1, -1), (-1, -1)] {
                    ui.draw_line(fx(cx + dx * a), fx(cy + dy * a), fx(cx + dx * b), fx(cy + dy * b), fx(s(2.5).max(2)));
                }
            }
        }
        // health (bottom left) and ammo (bottom right)
        let pad = s(28.0);
        let full = HEALTH / HEALTH_UNIT;
        let hp = hud.health.clamp(0, full);
        let bar_w = s(220.0);
        ui.draw_color(0x8010_1418);
        ui.draw_rrect(pad, h - pad - s(20.0), bar_w, s(20.0), s(6.0));
        ui.draw_color(if hp > 30 { 0xFF4C_D964 } else { 0xFFFF_5040 });
        ui.draw_rrect(pad, h - pad - s(20.0), bar_w * hp / full, s(20.0), s(6.0));
        text(ui, pad, h - pad - s(30.0), &format!("{}", hp), s(34.0), true, 0xFFFF_FFFF);
        let (gun, rounds) = (gun_of(hud.weapon), hud.rounds[hud.weapon as usize & 3]);
        let ammo = if hud.reloading { String::from("lädt …") } else { format!("{} / {}", rounds, gun.magazine) };
        let col = if rounds * 5 <= gun.magazine && !hud.reloading { 0xFFFF_7050 } else { 0xFFFF_FFFF };
        text(ui, w - pad - text_w(&ammo, s(34.0)), ammo_base(w, h), &ammo, s(34.0), true, col);
        Game1::hud_weapons(ui, hud, w - pad, ammo_base(w, h) - s(40.0), k);
        if hud.protected {
            // (above the health bar where that reaches the middle)
            let y = if pad + bar_w > cx - s(80.0) { h - pad - s(34.0) } else { h - pad };
            text(ui, cx - s(70.0), y, "geschützt", s(18.0), false, 0xFFA0_E0FF);
        }
        Game1::hud_round(ui, hud, w, h, k);
        // the room (top left), the kill feed (top right)
        if !hud.room.is_empty() {
            text(ui, pad, pad + s(10.0), &format!("Raum {}", hud.room), s(18.0), true, 0xFFFF_FFFF);
        }
        if let Some(ping) = hud.ping_ms {
            text(ui, pad, pad + s(32.0), &format!("{:.0} ms", ping), s(14.0), false, 0xC0FF_FFFF);
        }
        let mut y = pad + s(10.0);
        for l in &hud.feed {
            let gun = gun_of(l.weapon).name;
            let line = if !l.note.is_empty() { l.note.clone() } else if l.killer.is_empty() && l.weapon == W_NONE { format!("{} ist abgestürzt", l.victim) } else if l.killer.is_empty() { format!("{} hat sich selbst erwischt ({})", l.victim, gun) } else if l.head { format!("{} {FEED_MARK} {}, Kopf {FEED_MARK} {}", l.killer, gun, l.victim) } else { format!("{} {FEED_MARK} {} {FEED_MARK} {}", l.killer, gun, l.victim) };
            let px = s(16.0);
            let tw = text_w(&line, px);
            ui.draw_color(if l.mine { 0x90A0_3010 } else { 0x7010_1418 });
            ui.draw_rrect(w - pad - tw - s(10.0), y - px - s(2.0), tw + s(20.0), px + s(10.0), s(5.0));
            text(ui, w - pad - tw, y, &line, px, false, 0xFFFF_FFFF);
            y += px + s(14.0);
        }
        // the scoreboard (Tab held; open at the end of a round, below the winner)
        if scores || end {
            Game1::hud_scores(ui, p, w, h, k, if end { s(70.0) } else { 0 });
        }
    }

    /// the round at the top: the time left, the limit; in Team both scores, in free-for-all the own kills and the best
    fn hud_round(ui: &mut Ui, hud: &crate::play::Hud, w: i32, h: i32, k: f64) {
        let Some(r) = hud.round.filter(|r| r.phase != PHASE_SETUP) else { return };
        let s = |v: f64| (v * k) as i32;
        let (cx, top) = (w / 2, s(28.0) + s(16.0));
        let time = if r.phase == PHASE_END { String::from("Ende") } else { clock(hud.secs) };
        let px = s(24.0);
        let small = if r.mode == MODE_TEAM { format!("bis {} Abschüsse", r.limit) } else { format!("du {} · Bestwert {} · bis {}", hud.kills, hud.best, r.limit) };
        let bw = (if r.mode == MODE_TEAM { s(250.0) } else { s(120.0) }).max(text_w(&small, s(14.0)) + s(24.0));
        let _ = h;
        ui.draw_color(0x8010_1418);
        ui.draw_rrect(cx - bw / 2, top - px - s(4.0), bw, px + s(30.0), s(8.0));
        text(ui, cx - text_w(&time, px) / 2, top, &time, px, true, 0xFFFF_FFFF);
        if r.mode == MODE_TEAM {
            let (red, blue) = (format!("Rot {}", r.red), format!("{} Blau", r.blue));
            text(ui, cx - s(42.0) - text_w(&red, px), top, &red, px, true, TEAM_HUD[1]);
            text(ui, cx + s(42.0), top, &blue, px, true, TEAM_HUD[2]);
        }
        text(ui, cx - text_w(&small, s(14.0)) / 2, top + s(20.0), &small, s(14.0), false, 0xD0FF_FFFF);
    }

    /// the end of a round: who won, when the next one begins
    fn hud_winner(ui: &mut Ui, hud: &crate::play::Hud, w: i32, h: i32, k: f64) {
        let Some(r) = hud.round else { return };
        let s = |v: f64| (v * k) as i32;
        let (line, color) = match (r.mode, r.winner) {
            (_, 0) => (String::from("Unentschieden"), 0xFFFF_FFFF),
            (MODE_TEAM, t) => (format!("{} gewinnt die Runde!", TEAM_NAMES[t as usize % 3]), TEAM_HUD[t as usize % 3]),
            _ if hud.won => (String::from("Du gewinnst die Runde!"), 0xFFFF_E080),
            _ => (format!("{} gewinnt die Runde!", hud.winner), 0xFFFF_E080),
        };
        let next = format!("Nächste Runde in {} s", whole_secs(hud.secs));
        let px = (s(34.0) as f64 * ((w - s(30.0)) as f64 / text_w(&line, s(34.0)).max(1) as f64).min(1.0)) as i32;
        let y = s(120.0).min(h / 4);
        // (on a dark plate: a team's colour stays readable before the sky)
        let pw = text_w(&line, px).max(text_w(&next, s(18.0))) + s(40.0);
        ui.draw_color(0xB010_1418);
        ui.draw_rrect(w / 2 - pw / 2, y - px - s(6.0), pw, px + s(46.0), s(10.0));
        text(ui, w / 2 - text_w(&line, px) / 2, y, &line, px, true, color);
        text(ui, w / 2 - text_w(&next, s(18.0)) / 2, y + s(30.0), &next, s(18.0), false, 0xFFFF_FFFF);
    }

    /// the scoreboard: every figure, most kills first; in Team by team, each with its score
    fn hud_scores(ui: &mut Ui, p: &Play, w: i32, h: i32, k: f64, down: i32) {
        let s = |v: f64| (v * k) as i32;
        let rows = p.scores();
        let round = p.hud.round;
        let teams = round.is_some_and(|r| r.mode == MODE_TEAM);
        // the lines: (a team's heading or a figure)
        let mut lines: alloc::vec::Vec<(u8, Option<&crate::play::Score>)> = alloc::vec::Vec::new();
        if teams {
            for t in [game1_core::rules::TEAM_RED, game1_core::rules::TEAM_BLUE] {
                lines.push((t, None));
                lines.extend(rows.iter().filter(|r| r.team == t).map(|r| (t, Some(r))));
            }
        } else {
            lines.extend(rows.iter().map(|r| (TEAM_NONE, Some(r))));
        }
        let (bw, rh) = (s(460.0), s(28.0));
        let bh = rh * (lines.len() as i32 + 2);
        let (bx, by) = (w / 2 - bw / 2, (h / 2 - bh / 2 + down).min(h - bh - s(8.0)).max(s(8.0)));
        ui.draw_color(0xE01A_1E28);
        ui.draw_rrect(bx, by, bw, bh, s(10.0));
        text(ui, bx + s(18.0), by + rh, "Name", s(16.0), true, 0xFFB0_B8C8);
        text(ui, bx + bw - s(170.0), by + rh, "Treffer", s(16.0), true, 0xFFB0_B8C8);
        text(ui, bx + bw - s(80.0), by + rh, "Tode", s(16.0), true, 0xFFB0_B8C8);
        for (i, (t, row)) in lines.iter().enumerate() {
            let y = by + rh * (i as i32 + 2);
            match row {
                None => {
                    let score = round.map_or(0, |r| if *t == game1_core::rules::TEAM_RED { r.red } else { r.blue });
                    ui.draw_color(TEAM_HUD[*t as usize % 3] & 0x30FF_FFFF);
                    ui.draw_rect(bx + s(8.0), y - rh + s(8.0), bw - s(16.0), rh - s(2.0));
                    text(ui, bx + s(18.0), y, TEAM_NAMES[*t as usize % 3], s(18.0), true, TEAM_HUD[*t as usize % 3]);
                    text(ui, bx + bw - s(150.0), y, &format!("{}", score), s(18.0), true, TEAM_HUD[*t as usize % 3]);
                }
                Some(r) => {
                    let c = if r.me { 0xFFFF_E080 } else if teams { TEAM_HUD[r.team as usize % 3] } else { 0xFFFF_FFFF };
                    text(ui, bx + s(if teams { 30.0 } else { 18.0 }), y, &r.name, s(17.0), r.me, c);
                    text(ui, bx + bw - s(150.0), y, &format!("{}", r.kills), s(17.0), r.me, c);
                    text(ui, bx + bw - s(64.0), y, &format!("{}", r.deaths), s(17.0), r.me, c);
                }
            }
        }
    }
}

impl App for Game1 {
    fn frame(&mut self, ui: &mut Ui) {
        let (w, h) = (ui.fb().w, ui.fb().h);
        let now_us = plat::task::now_us();
        // (the frame limit: the view is drawn again when its frame is due, whatever wakes the window in between)
        if self.pace.due(now_us, self.opts.fps) {
            self.ver = self.ver.wrapping_add(1);
        }
        self.apply();
        let drawn = self.view.borrow().stats.frames;
        if now_us >= self.rate.0 + 500_000 {
            self.rate = (now_us, drawn, drawn.saturating_sub(self.rate.1) as f64 * 1e6 / now_us.saturating_sub(self.rate.0).max(1) as f64);
        }
        ui.next_rect_px(0, 0, w, h);
        ui.next_flags(HB_KEYS);
        ui.canvas_label("Spiel");
        let inp = ui.gpu_view(ID_VIEW, &self.view, self.ver).clone();
        let dt = if self.last_us == 0 { 0.0 } else { now_us.saturating_sub(self.last_us) as f64 * 1e-6 };
        self.last_us = now_us;
        // (the full screen as the settings have it: once at the start, the desktop's window)
        if !self.fs_applied {
            self.fs_applied = true;
            if !WEB {
                ui.window_fullscreen(0, self.opts.fullscreen);
            }
        }
        // the pads: the menus' steps of this frame; a press that leads into play goes first (module header)
        let pads: Vec<Gamepad> = ui.gamepads().to_vec();
        self.padm.begin(&pads, now_us);
        let into_play = self.pad_into_play(ui);
        let in_room = self.play.is_some();
        let menu = !in_room || self.settings_open;
        // the input: keys while the view has the focus, the mouse while the game plays, the pads always (their presses
        // only while it plays, and the one that leads into play)
        self.input.set_lock(ui.pointer_lock_state());
        let mut pause = false;
        if inp.ev & EV_FOCUS != 0 {
            while let Some(k) = ui.key_event_take() {
                if k.down && !k.repeat {
                    // (Esc while playing with a pad: no lock takes it, it pauses here; F11: the full screen, the
                    // command table's key where the view does not take the keys)
                    pause |= k.code == plat::KC_ESCAPE && self.input.pad_playing();
                    if k.code == plat::KC_F11 && !WEB {
                        let on = !Game1::fullscreen(ui);
                        self.set_fullscreen(ui, on);
                    }
                }
                self.input.key(k.code, k.down);
            }
        }
        // (a capture of the keys' page sees no pad: it would bind it to a line of the keys)
        if self.menu.capture.is_none() {
            let shown = menu || !self.input.playing();
            if shown && !into_play {
                self.input.pad_frame(&masked(&pads), dt);
            } else {
                self.input.pad_frame(&pads, dt);
                pause |= self.padm.menu();
            }
        }
        if pause {
            if self.input.pad_playing() {
                // (the pad let go: lib/game's pause, everything held released)
                self.input.pad_frame(&[], 0.0);
            } else {
                ui.pointer_lock(false);
            }
        }
        if in_room && !menu {
            self.input.buttons(inp.pressed, inp.released);
            if inp.wheel_y != 0 {
                self.input.wheel(inp.wheel_y as f64 / 120.0);
            }
        }
        let (dx, dy) = ui.pointer_motion();
        self.input.motion(dx, dy);
        if self.input.take_lock_request() && in_room && !menu {
            ui.pointer_lock(true);
        }
        self.input.take_pause();
        let playing = self.input.playing() && in_room && !menu;
        let (lx, ly) = (self.input.motion_of(self.controls.look_x), self.input.motion_of(self.controls.look_y));
        let scores = playing && self.input.down(self.controls.scores);
        let chosen = Game1::map_of(&self.maps, self.map_pick);
        let fov = self.fov_y(w as f64 / h.max(1) as f64);
        {
            let mut v = self.view.borrow_mut();
            match &mut self.play {
                Some(p) => {
                    if playing {
                        p.look(lx, ly);
                    }
                    let f = p.frame(now_us.saturating_mul(1000), &mut self.input, playing, fov);
                    v.frame = f;
                    v.set_map(&p.shown_map());
                    let fx: alloc::vec::Vec<_> = p.fx.drain(..).collect();
                    v.fx.extend(fx);
                }
                None => {
                    // the chosen map from a slowly circling camera
                    v.set_map(&chosen);
                    self.orbit += dt * 0.08;
                    let (sn, cs) = physics::math::sincos(self.orbit);
                    let eye = Vec3::new(30.0 * sn, 11.0, 30.0 * cs);
                    let yaw = crate::look_yaw(-eye.x, -eye.z);
                    v.frame = Frame { eye, yaw, pitch: -0.32, fov, figures: alloc::vec::Vec::new(), show_vm: false, time: v.frame.time + dt, ..Frame::default() };
                }
            }
        }
        self.input.end_frame();
        if let (Some(s), Some(p)) = (self.stats.as_mut(), self.play.as_ref()) {
            s.frame(ui, ID_VIEW, now_us, drawn, p);
        }
        self.hear(dt);
        ui.timer(TIMER_FRAME, if self.opts.fps == 0 { 1 } else { self.pace.wait_ms(now_us) });
        if in_room {
            self.hud(ui, w, h, scores);
        }
        let menu = if self.settings_open {
            self.menu_settings(ui, w, h);
            3
        } else if !in_room {
            self.menu_start(ui, w, h);
            1
        } else if !self.input.playing() {
            self.menu_pause(ui, w, h);
            2
        } else {
            0
        };
        // a menu that opens takes the focus from the view (which keeps every key of the game), so Tab and Enter work
        if menu != self.shown {
            self.shown = menu;
            match menu {
                1 => ui.focus_quiet(ID_PRACTICE),
                2 => ui.focus_quiet(ID_CONTINUE),
                3 => ui.focus_quiet(settings::ID_TABS),
                _ => {}
            }
        } else if menu != 0 && self.menu.capture.is_none() {
            // a pad's up and down walk the menu's stops
            self.padm.end(ui);
        }
        if menu == 0 {
            self.padm.idle();
        }
        // a server that refused or ended: back to the start
        if let Some(p) = &self.play {
            if let Some(Phase::Refused(_) | Phase::Closed) = p.hud.phase {
                if !self.input.playing() && self.message.is_empty() {
                    self.message = String::from(match p.hud.phase {
                        Some(Phase::Refused(_)) => "Der Server hat abgelehnt: Raum voll, unbekannt oder eine andere Version.",
                        _ => "Die Verbindung ist zu Ende.",
                    });
                    self.play = None;
                }
            }
        }
    }

    fn command(&mut self, ui: &mut Ui, id: u32, arg: u32) -> bool {
        match id {
            CMD_QUIT => ui.quit(),
            CMD_RELOAD if self.scripted => self.reload(),
            CMD_ROUND_END if self.scripted => {
                if let Some(m) = self.play.as_mut().and_then(|p| p.local_match_mut()) {
                    m.end_round();
                }
            }
            UIC_ESCAPE if self.settings_open => self.close_settings(),
            CMD_FULL if !WEB => {
                let on = !Game1::fullscreen(ui);
                self.set_fullscreen(ui, on);
            }
            UIC_FULLSCREEN if arg == 0 && !WEB => {
                // (the window manager or the user left or entered full screen by itself: the setting follows)
                self.opts.fullscreen = Game1::fullscreen(ui);
                self.save();
            }
            UIC_CLOSE => {
                // (the window closes with the settings open: what was changed counts)
                if self.settings_open {
                    self.save();
                }
                return false;
            }
            UIC_TIMER if arg == TIMER_FRAME => ui.invalidate(),
            _ => return false,
        }
        true
    }
}
