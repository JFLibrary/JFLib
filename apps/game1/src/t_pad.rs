// t_pad -- the group "pad" (wave 4): game 1 with a game pad, without a window.  Synthetic pads (plat::Gamepad snapshots
// as ui.gamepads gives them, with their edges) go the app's own way: lib/game's Input with game 1's action map, its look
// into Play, Play's frames against the practice mode's server; the menus' steps (pads.rs).  The window's way (the menus
// walked, pad play started and paused, the page of the pad, the full screen) runs in tests/pad.uis, the browser's in
// tests/pad_web.mjs.  Nothing here touches a real pad or the system's input.
//
//   mapping    every action has its pad's defaults (Controls::PAD), the keys' page shows none of them and no pad's button
//              drives two actions; the page of the pad names each by the pad's style (pad_lines)
//   file       a settings file from before the pads (lines of the keys without a pad's source, "none") gets the pad's
//              defaults beside them and writes them back; the pad's look through the file; the full screen
//   play       the practice with the lock required and never taken: the first press starts pad play and fires nothing;
//              the left stick walks along the view and sideways, LS walks quietly, the right stick looks (180 degrees a
//              second at full deflection, the dead zone 0.15 and the curve 2 of PadSettings, Y inverted), RT fires, the
//              D-pad takes the four weapons, Y and RB the next, LB the one before, LT zooms with the
//              Praezisionsgewehr, X reloads, B crouches, A jumps, View holds the scoreboard; a menu's presses (masked)
//              start nothing; the pad gone pauses; without a pad the input does what it did
//   menus      PadMenu without a window: the D-pad's and the stick's steps, a held direction's repeat, a tap between two
//              frames, the stick's hysteresis, A / B / Menu / LB / RB taken once, a direction held over from playing

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::input::{Bind, Input, PadSettings, Source, TickInput};
use game1_core::rules::{GUNS, W_LAUNCHER, W_RIFLE, W_SCATTER, W_SPARK, ZOOM};
use plat::{Gamepad, PadStyle, PointerLock, KC_SPACE, KC_W, PAD_A, PAD_B, PAD_BACK, PAD_BUTTONS, PAD_DOWN, PAD_LB, PAD_LEFT, PAD_LS, PAD_LT, PAD_RB, PAD_RIGHT, PAD_RT, PAD_START, PAD_UP, PAD_X, PAD_Y};

use crate::app::settings::{clashes, pad_lines, rows, Options};
use crate::pads::{masked, PadMenu, DOWN, LEFT, REPEAT_FIRST_US, REPEAT_US, RIGHT, UP};
use crate::play::{Controls, Play};
use crate::scene::{Frame, Fx};
use crate::Ctx;

pub fn run(c: &mut Ctx) {
    mapping(c);
    file(c);
    play(c);
    menus(c);
}

/// a connected pad's snapshot: the buttons held (their values 1), the edges since the last one, the sticks
fn snap(index: u8, held: u32, down: u32, up: u32, axes: [f32; 4]) -> Gamepad {
    let mut g = Gamepad::empty(index);
    g.connected = true;
    g.name = String::from("Testpad");
    g.style = PadStyle::Xbox;
    g.pressed = held;
    g.down = down;
    g.up = up;
    g.axes = axes;
    for b in 0..PAD_BUTTONS {
        g.buttons[b] = if held & (1 << b) != 0 { 1.0 } else { 0.0 };
    }
    g
}

/// a pad as a test plays it: what is held, the edges until the next snapshot
#[derive(Default)]
struct Pad {
    held: u32,
    down: u32,
    up: u32,
    axes: [f32; 4],
}

impl Pad {
    fn press(&mut self, b: usize) {
        if self.held & (1 << b) == 0 {
            self.held |= 1 << b;
            self.down |= 1 << b;
        }
    }

    fn release(&mut self, b: usize) {
        if self.held & (1 << b) != 0 {
            self.held &= !(1 << b);
            self.up |= 1 << b;
        }
    }

    fn snap(&mut self) -> Gamepad {
        let g = snap(0, self.held, self.down, self.up, self.axes);
        self.down = 0;
        self.up = 0;
        g
    }
}

fn mapping(c: &mut Ctx) {
    let (m, ctl) = Controls::map();
    // every action has its pad's defaults, first the keyboard's and the mouse's
    let named: Vec<&str> = Controls::PAD.iter().map(|p| p.0).collect();
    c.check(m.ids().all(|a| named.contains(&m.name(a))) && named.len() == m.len(), || format!("the pad's table {:?} against the actions", named));
    for (name, pads) in Controls::PAD {
        let a = m.find(name);
        c.check(a.is_some_and(|a| m.defaults(a).ends_with(pads) && m.binds(a) == m.defaults(a) && !m.defaults(a)[0].source.is_pad()), || format!("{}: the pad's defaults {:?}", name, a.map(|a| m.binds(a))));
    }
    let want: [(usize, &str); 15] = [
        (PAD_A, "jump"),
        (PAD_B, "crouch"),
        (PAD_X, "reload"),
        (PAD_Y, "next_weapon"),
        (PAD_RB, "next_weapon"),
        (PAD_LB, "prev_weapon"),
        (PAD_RT, "fire"),
        (PAD_LT, "zoom"),
        (PAD_LS, "walk"),
        (PAD_BACK, "scores"),
        (PAD_UP, "weapon1"),
        (PAD_RIGHT, "weapon2"),
        (PAD_DOWN, "weapon3"),
        (PAD_LEFT, "weapon4"),
        (PAD_START, ""),
    ];
    for (b, name) in want {
        let users: Vec<&str> = m.users(Source::PadButton(b as u8)).into_iter().map(|a| m.name(a)).collect();
        let ok = if name.is_empty() { users.is_empty() } else { users == [name] };
        c.check(ok, || format!("pad button {} drives {:?}, not {:?}", plat::pad_button_name(b), users, name));
    }
    c.check(m.binds(ctl.fwd).contains(&Bind::scaled(Source::PadAxis(plat::PAD_LY as u8), -1.0)) && m.binds(ctl.side).contains(&Bind::new(Source::PadAxis(plat::PAD_LX as u8))), || "the left stick walks".into());
    c.check(m.binds(ctl.look_x).contains(&Bind::new(Source::PadAxis(plat::PAD_RX as u8))) && m.binds(ctl.look_y).contains(&Bind::new(Source::PadAxis(plat::PAD_RY as u8))), || "the right stick looks".into());
    // the keys' page: no pad's source on a line, the defaults do not clash
    c.check(rows(&m).iter().all(|r| r.sources(&m).iter().all(|s| !s.is_pad())) && clashes(&m).is_empty(), || format!("the keys' page shows a pad: clashes {:?}", clashes(&m)));
    // the page of the pad, by the style
    let x = pad_lines(&m, PadStyle::Xbox);
    for line in ["Springen: A", "Ducken: B", "Nachladen: X", "Schießen: RT", "Zielfernrohr: LT", "Nächste Waffe: Y oder RB", "Vorige Waffe: LB", "Waffe 3: Steuerkreuz runter", "Punktetafel: Ansicht", "Pause: Menü", "Vorwärts / Rückwärts: Linker Stick senkrecht", "Umsehen links/rechts: Rechter Stick waagrecht"] {
        c.check(x.iter().any(|l| l == line), || format!("the page of the pad lacks {:?}: {:?}", line, x));
    }
    let ps = pad_lines(&m, PadStyle::PlayStation);
    let ns = pad_lines(&m, PadStyle::Nintendo);
    c.check(ps.iter().any(|l| l == "Springen: Kreuz") && ps.iter().any(|l| l == "Pause: Options") && ns.iter().any(|l| l == "Springen: B") && ns.iter().any(|l| l == "Schießen: ZR"), || format!("the styles: {:?} {:?}", ps.first(), ns.first()));
    c.check(x.len() == Controls::PAD.len() + 1, || format!("{} lines for {} actions and the pause", x.len(), Controls::PAD.len()));
}

static SCHEMA: base::settings::Schema = base::settings::Schema::new(1, &[]);

fn file(c: &mut Ctx) {
    let (map, ctl) = Controls::map();
    // a file from before the pads: fire on F, jump on nothing, forward as the keyboard's default was
    let mut ini = base::Ini::new();
    ini.set("input", "bind.fire", "KeyF");
    ini.set("input", "bind.jump", "none");
    ini.set("input", "bind.forward", "KeyW -KeyS");
    let mut input = Input::new(map.clone());
    let bad = input.load(&ini, "input");
    let n = input.edit_map(Controls::pad_defaults);
    let m = input.map();
    let rt = Bind::new(Source::PadButton(PAD_RT as u8));
    c.check(bad == 0 && n == 3, || format!("{} bad, {} lines got the pad's defaults", bad, n));
    c.check(m.binds(ctl.fire) == [Bind::key(plat::KC_F), rt] && m.binds(ctl.jump) == [Bind::new(Source::PadButton(PAD_A as u8))] && m.binds(ctl.fwd) == m.defaults(ctl.fwd), || format!("from before: fire {:?}, jump {:?}, forward {:?}", m.binds(ctl.fire), m.binds(ctl.jump), m.binds(ctl.fwd)));
    // written back: the pad's sources in the lines, forward as the default has no line; read again: nothing to add
    let mut out = base::Ini::new();
    input.store(&mut out, "input");
    c.check(out.get("input", "bind.fire") == Some("KeyF PadRT") && out.get("input", "bind.jump") == Some("PadA") && out.get("input", "bind.forward").is_none(), || format!("the lines: fire {:?} jump {:?} forward {:?}", out.get("input", "bind.fire"), out.get("input", "bind.jump"), out.get("input", "bind.forward")));
    let mut back = Input::new(map.clone());
    let bad = back.load(&out, "input");
    let n = back.edit_map(Controls::pad_defaults);
    c.check(bad == 0 && n == 0 && back.map().binds(ctl.fire) == input.map().binds(ctl.fire), || format!("read again: {} bad, {} added", bad, n));
    // the pad's look through the file (and only what differs from the default is written)
    let mut fresh = base::Ini::new();
    Input::new(map.clone()).store(&mut fresh, "input");
    c.check(fresh.get("input", "pad_sensitivity").is_none() && fresh.get("input", "pad_dead_zone").is_none() && fresh.get("input", "pad_invert_y").is_none(), || "the defaults write lines".into());
    let look = PadSettings { sensitivity: 1.5, dead_zone: 0.2, invert_y: true, ..PadSettings::DEFAULT };
    input.set_pad_settings(look);
    let path = "mem://game1/pad-test.ini";
    let mut s = base::settings::Settings::open(path, &SCHEMA);
    input.store(s.ini_mut(), "input");
    c.check(s.save(), || "the settings could not be written".into());
    let s = base::settings::Settings::open(path, &SCHEMA);
    let mut again = Input::new(map);
    again.load(s.ini(), "input");
    c.check(*again.pad_settings() == look && s.ini().get("input", "pad_invert_y") == Some("true"), || format!("the pad's look from the file: {:?}", again.pad_settings()));
    // the full screen: kept on the desktop, a file without it windowed, the browser never
    let mut ini = base::Ini::new();
    c.check(!Options::load(&ini, "game1").fullscreen, || "a file without the full screen".into());
    let on = Options { fullscreen: true, ..Options::default() };
    on.store(&mut ini, "game1");
    let web = cfg!(target_arch = "wasm32");
    c.check(Options::load(&ini, "game1").fullscreen == !web && (ini.get("game1", "fullscreen") == Some("1")) == !web, || format!("the full screen through the file: {:?}", ini.get("game1", "fullscreen")));
}

/// the practice with a pad: the input, the client, the pad, the time
struct Rig {
    input: Input,
    ctl: Controls,
    p: Play,
    pad: Pad,
    now: u64,
    /// the own shots seen (Fx::MuzzleOwn)
    shots: usize,
}

const FOV: f64 = 1.2;
const DT: f64 = 1.0 / 60.0;

impl Rig {
    /// a frame as app.rs makes it while the game plays (masked: as while a menu is open)
    fn frame(&mut self, masked_pads: bool) -> Frame {
        self.now += 16_666_667;
        let pads = [self.pad.snap()];
        if masked_pads {
            self.input.pad_frame(&masked(&pads), DT);
        } else {
            self.input.pad_frame(&pads, DT);
        }
        let playing = self.input.playing();
        if playing {
            self.p.look(self.input.motion_of(self.ctl.look_x), self.input.motion_of(self.ctl.look_y));
        }
        let f = self.p.frame(self.now, &mut self.input, playing, FOV);
        self.input.end_frame();
        let fx: Vec<Fx> = self.p.fx.drain(..).collect();
        self.shots += fx.iter().filter(|x| matches!(x, Fx::MuzzleOwn { .. })).count();
        f
    }

    fn frames(&mut self, n: usize) -> Frame {
        let mut f = self.frame(false);
        for _ in 1..n {
            f = self.frame(false);
        }
        f
    }

    /// a button pressed for a frame, then let go for one
    fn tap(&mut self, b: usize) {
        self.pad.press(b);
        self.frame(false);
        self.pad.release(b);
        self.frame(false);
    }

    fn own(&self) -> game1_core::movement::MoveState {
        self.p.client().predicted().unwrap_or_default()
    }
}

fn play(c: &mut Ctx) {
    let (map, ctl) = Controls::map();
    let mut r = Rig { input: Input::new(map), ctl, p: Play::practice("Pad", 0, game1_core::map::werft(), 5), pad: Pad::default(), now: 1_000_000_000, shots: 0 };
    // (the lock is required, as in the window, and never taken)
    r.frames(120);
    c.check(r.p.client().predicted().is_some() && !r.input.playing(), || "the figure in the room, not playing yet".into());
    // a menu's presses start nothing (app.rs hands the input the pads masked while a menu is open)
    r.pad.press(PAD_A);
    r.frame(true);
    r.pad.release(PAD_A);
    r.frame(true);
    c.check(!r.input.playing(), || "a masked press started pad play".into());
    // the first press starts pad play and fires nothing: A held does not jump; no lock asked
    let y0 = r.own().feet().y;
    r.pad.press(PAD_A);
    let mut top = y0;
    for _ in 0..30 {
        r.frame(false);
        top = top.max(r.own().feet().y);
    }
    c.check(r.input.pad_playing() && r.input.playing() && r.input.lock() == PointerLock::Off && !r.input.take_lock_request(), || format!("pad play: playing {} pad {} lock {:?}", r.input.playing(), r.input.pad_playing(), r.input.lock()));
    c.check(top - y0 < 0.01 && !r.input.down(r.ctl.jump), || format!("the starting press jumped: {:.3} m", top - y0));
    r.pad.release(PAD_A);
    r.frames(10);
    // the left stick: forward along the view (1 s), then to the right (0.5 s)
    let (fwd, right, _) = game::camera::basis(r.p.yaw, 0.0);
    let a = r.own().feet();
    r.pad.axes = [0.0, -1.0, 0.0, 0.0];
    r.frames(60);
    r.pad.axes = [0.0; 4];
    r.frames(20);
    let d = r.own().feet() - a;
    c.check(d.dot(fwd) > 6.0 && d.dot(right).abs() < 0.3, || format!("the stick forward 1 s: {:.2} m ahead, {:.2} m aside", d.dot(fwd), d.dot(right)));
    let a = r.own().feet();
    r.pad.axes = [1.0, 0.0, 0.0, 0.0];
    r.frames(30);
    r.pad.axes = [0.0; 4];
    r.frames(20);
    let d = r.own().feet() - a;
    c.check(d.dot(right) > 2.5 && d.dot(fwd).abs() < 0.3, || format!("the stick right 0.5 s: {:.2} m aside, {:.2} m ahead", d.dot(right), d.dot(fwd)));
    // LS held: quietly (5 m/s instead of 9), back the way it came
    let a = r.own().feet();
    r.pad.press(PAD_LS);
    r.pad.axes = [0.0, 1.0, 0.0, 0.0];
    r.frames(60);
    r.pad.axes = [0.0; 4];
    r.pad.release(PAD_LS);
    r.frames(20);
    let back = -(r.own().feet() - a).dot(fwd);
    c.check((3.5..6.0).contains(&back), || format!("LS and the stick back 1 s: {:.2} m", back));
    // the right stick: 180 degrees a second at full deflection
    let yaw = r.p.yaw;
    r.pad.axes = [0.0, 0.0, 1.0, 0.0];
    r.frames(30);
    r.pad.axes = [0.0; 4];
    r.frame(false);
    let turned = game::camera::wrap_angle(yaw - r.p.yaw);
    c.check((turned - core::f64::consts::FRAC_PI_2).abs() < 1e-6, || format!("the right stick 0.5 s: {:.6} rad, {:.6} wanted", turned, core::f64::consts::FRAC_PI_2));
    // half way past the dead zone ((0.575 - 0.15) / 0.85 = 0.5): a quarter of the rate (curve 2); inside it nothing
    let yaw = r.p.yaw;
    r.pad.axes = [0.0, 0.0, 0.575, 0.0];
    r.frames(30);
    r.pad.axes = [0.0, 0.0, 0.14, 0.0];
    r.frames(30);
    r.pad.axes = [0.0; 4];
    r.frame(false);
    let turned = game::camera::wrap_angle(yaw - r.p.yaw);
    c.check((turned - core::f64::consts::FRAC_PI_2 * 0.25).abs() < 1e-6, || format!("half way: {:.6} rad, {:.6} wanted (and nothing in the dead zone)", turned, core::f64::consts::FRAC_PI_2 * 0.25));
    // down looks down, inverted it looks up
    let pitch = r.p.pitch;
    r.pad.axes = [0.0, 0.0, 0.0, 1.0];
    r.frames(15);
    r.pad.axes = [0.0; 4];
    r.frame(false);
    let down = pitch - r.p.pitch;
    r.input.set_pad_settings(PadSettings { invert_y: true, ..PadSettings::DEFAULT });
    let pitch = r.p.pitch;
    r.pad.axes = [0.0, 0.0, 0.0, 1.0];
    r.frames(15);
    r.pad.axes = [0.0; 4];
    r.frame(false);
    let up = r.p.pitch - pitch;
    r.input.set_pad_settings(PadSettings::DEFAULT);
    c.check((down - core::f64::consts::FRAC_PI_4).abs() < 1e-6 && (up - core::f64::consts::FRAC_PI_4).abs() < 1e-6, || format!("the stick down: {:.4} down, inverted {:.4} up", down, up));
    // RT fires the Funkenwerfer, as long as it is held
    r.shots = 0;
    r.pad.press(PAD_RT);
    r.frames(30);
    r.pad.release(PAD_RT);
    r.frames(10);
    let mag = GUNS[W_SPARK as usize].magazine;
    c.check(r.shots >= 3 && r.p.hud.weapon == W_SPARK && r.p.hud.rounds[W_SPARK as usize] == mag - r.shots as u32, || format!("RT 0.5 s: {} shots, {:?} rounds", r.shots, r.p.hud.rounds));
    // the weapons: the D-pad (up, right, down, left: 1 to 4), Y and RB the next, LB the one before
    let mut seen = Vec::new();
    for (b, want) in [(PAD_DOWN, W_LAUNCHER), (PAD_Y, W_RIFLE), (PAD_RB, W_SPARK), (PAD_LB, W_RIFLE), (PAD_RIGHT, W_SCATTER), (PAD_LEFT, W_RIFLE), (PAD_UP, W_SPARK)] {
        r.tap(b);
        r.frames(3);
        seen.push(r.p.hud.weapon);
        c.check(r.p.hud.weapon == want, || format!("{}: weapon {}, {} wanted", plat::pad_button_name(b), r.p.hud.weapon, want));
    }
    // X reloads (the Funkenwerfer has fired)
    r.frames(30);
    r.tap(PAD_X);
    r.frames(3);
    c.check(r.p.hud.reloading, || format!("X: no reload ({:?} rounds)", r.p.hud.rounds));
    // LT zooms with the Praezisionsgewehr
    r.tap(PAD_LEFT);
    r.frames(40);
    r.pad.press(PAD_LT);
    let f = r.frames(20);
    let zoomed = r.p.magnification();
    r.pad.release(PAD_LT);
    let g = r.frames(20);
    c.check((zoomed - ZOOM).abs() < 1e-9 && !f.show_vm && r.p.magnification() == 1.0 && g.show_vm, || format!("LT: magnification {} with the Praezisionsgewehr, then {}", zoomed, r.p.magnification()));
    // B crouches while held
    r.pad.press(PAD_B);
    r.frames(10);
    let crouched = r.own().crouched();
    r.pad.release(PAD_B);
    r.frames(30);
    c.check(crouched && !r.own().crouched(), || format!("B: crouched {}, then {}", crouched, r.own().crouched()));
    // A jumps
    let y0 = r.own().feet().y;
    r.pad.press(PAD_A);
    let mut top = y0;
    for _ in 0..30 {
        r.frame(false);
        top = top.max(r.own().feet().y);
    }
    r.pad.release(PAD_A);
    r.frames(60);
    c.check(top - y0 > 0.8, || format!("A: {:.2} m up", top - y0));
    // View holds the scoreboard
    r.pad.press(PAD_BACK);
    r.frame(false);
    let held = r.input.down(r.ctl.scores);
    r.pad.release(PAD_BACK);
    r.frame(false);
    c.check(held && !r.input.down(r.ctl.scores), || "View: the scoreboard".into());
    // the pad gone: the pause
    r.input.take_pause();
    r.input.pad_frame(&[], DT);
    c.check(!r.input.playing() && r.input.take_pause(), || "the pad gone, no pause".into());
    c.note(&format!("the weapons by the pad: {:?}; {} shots by RT", seen, r.shots));
    // without a pad the input does what it did: the same ticks with and without pad_frame(&[]) every frame
    let ticks = |frames_with_pads: bool| -> Vec<TickInput> {
        let (map, _) = Controls::map();
        let mut i = Input::new(map);
        i.set_lock(PointerLock::Locked);
        let mut v = Vec::new();
        for k in 0..120 {
            if frames_with_pads {
                i.pad_frame(&[], DT);
            }
            i.key(KC_W, k % 40 < 25);
            i.key(KC_SPACE, k % 30 == 7);
            i.motion((k % 7) as f64 - 3.0, (k % 5) as f64 - 2.0);
            i.button(game::input::MOUSE_LEFT, k % 20 < 4);
            if k % 2 == 0 {
                v.push(i.tick());
            }
            i.end_frame();
        }
        v
    };
    c.check(ticks(false) == ticks(true), || "the input without a pad changed".into());
}

fn menus(c: &mut Ctx) {
    let mut m = PadMenu::default();
    let mut t = 5_000_000u64;
    let pads = |held: u32, down: u32, up: u32, axes: [f32; 4]| [snap(0, held, down, up, axes)];
    let bit = |k: usize| 1u8 << k;
    // the D-pad down: a step at once, then after 0.4 s, then every 0.12 s
    m.begin(&pads(1 << PAD_DOWN, 1 << PAD_DOWN, 0, [0.0; 4]), t);
    c.check(m.pulses() == bit(DOWN) && m.connected == 1, || format!("down: {:04b}", m.pulses()));
    let mut steps = 0;
    while t < 5_000_000 + 1_000_000 {
        t += 16_667;
        m.begin(&pads(1 << PAD_DOWN, 0, 0, [0.0; 4]), t);
        steps += (m.pulses() == bit(DOWN)) as u32;
    }
    // (1 s held: the first after 0.4 s, then 0.6 s / 0.12 s = 5 more)
    let want = 1 + (1_000_000 - REPEAT_FIRST_US) / REPEAT_US;
    c.check(steps as u64 == want || steps as u64 + 1 == want, || format!("held 1 s: {} repeats, {} wanted", steps, want));
    // let go; a tap between two frames (down and up, not held) is a step
    m.begin(&pads(0, 0, 1 << PAD_DOWN, [0.0; 4]), t + 16_667);
    m.begin(&pads(0, 1 << PAD_UP, 1 << PAD_UP, [0.0; 4]), t + 33_333);
    c.check(m.pulses() == bit(UP), || format!("a tap: {:04b}", m.pulses()));
    // the left stick: past 0.5 a step, held down to 0.4, let go below
    m.begin(&pads(0, 0, 0, [0.6, 0.0, 0.0, 0.0]), t + 50_000);
    let first = m.pulses();
    m.begin(&pads(0, 0, 0, [0.45, 0.0, 0.0, 0.0]), t + 60_000);
    let still = m.pulses();
    m.begin(&pads(0, 0, 0, [0.3, 0.0, 0.0, 0.0]), t + 70_000);
    m.begin(&pads(0, 0, 0, [0.0, -0.55, 0.0, 0.0]), t + 80_000);
    let up = m.pulses();
    m.begin(&pads(0, 0, 0, [-0.7, 0.0, 0.0, 0.0]), t + 90_000);
    c.check(first == bit(RIGHT) && still == 0 && up == bit(UP) && m.pulses() == bit(LEFT), || format!("the stick: {:04b} {:04b} {:04b} {:04b}", first, still, up, m.pulses()));
    // the buttons: each taken once
    m.begin(&pads(0, (1 << PAD_B) | (1 << PAD_START) | (1 << PAD_RB), 0, [0.0; 4]), t + 100_000);
    let (b1, b2, s1, s2, p1, p2) = (m.back(), m.back(), m.menu(), m.menu(), m.page(), m.page());
    m.begin(&pads(0, 1 << PAD_LB, 0, [0.0; 4]), t + 110_000);
    let lb = m.page();
    c.check(b1 && !b2 && s1 && !s2 && p1 == 1 && p2 == 0 && lb == -1, || format!("B {} {}, Menu {} {}, RB {} {}, LB {}", b1, b2, s1, s2, p1, p2, lb));
    // a direction held while the game played (no menu: idle) steps nothing in a menu until it was let go
    let t = t + 200_000;
    m.begin(&pads(1 << PAD_DOWN, 0, 0, [0.0; 4]), t);
    m.idle();
    let mut steps = 0;
    for k in 1..60u64 {
        m.begin(&pads(1 << PAD_DOWN, 0, 0, [0.0; 4]), t + k * 16_667);
        steps += m.pulses().count_ones();
    }
    m.begin(&pads(0, 0, 1 << PAD_DOWN, [0.0; 4]), t + 1_100_000);
    m.begin(&pads(1 << PAD_DOWN, 1 << PAD_DOWN, 0, [0.0; 4]), t + 1_120_000);
    c.check(steps == 0 && m.pulses() == bit(DOWN), || format!("held over from playing: {} steps in 1 s, then pressed again {:04b}", steps, m.pulses()));
    // a disconnected pad steers nothing; masked pads keep what is held and the releases
    let mut gone = snap(1, 1 << PAD_DOWN, 1 << PAD_DOWN, 0, [0.0; 4]);
    gone.connected = false;
    m.begin(&[gone], t + 120_000);
    let k = masked(&[snap(0, 1 << PAD_A, 1 << PAD_A, 1 << PAD_B, [0.5; 4])]);
    c.check(m.pulses() == 0 && m.connected == 0 && k[0].down == 0 && k[0].pressed == 1 << PAD_A && k[0].up == 1 << PAD_B && k[0].axes == [0.5; 4], || "a pad that is not there, the masked pads".into());
}
