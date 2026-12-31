// inputtest -- (G7a) the pointer lock, the raw relative motion, where keys sit and game pads: what a
// game needs of the input, to try by hand (docs/GAME.md, the check list of the stage)
//
//   "Zeiger fangen"      ui.pointer_lock(true): the pointer is hidden and stays put, its raw
//                        motion adds up in "Summe" (ui.pointer_motion of every pass) and moves the
//                        dot in the field; "Freigeben" (or Esc, or leaving the window) lets it go.
//                        A press in the field asks for the lock too (the browser grants it only
//                        from a press: "wartet" until the next one); "Im Feld gedrückt" counts the
//                        presses of every button there, with the pointer locked too
//   "Zeiger: ..."        the state (aus, wartet, gefangen, nicht möglich, abgelehnt)
//   the field            takes the keys while it has the focus (ui.key_event_take): "Tasten" lists
//                        them by their place (KeyEvent::code as the browser's code name, + down,
//                        - up), "Letzte Taste" the details (code, the platform's scan code, the
//                        layout's character, what the layout prints on the key: plat::key_label)
//   "Text"               a text field: what the keys write (dead keys, AltGr, the on-screen keyboard)
//   "Zeichenfläche"      (AND3) what the pointer is and does there: a mouse, a pen (its strokes as wide as
//                        its pressure), an eraser or a finger, the buttons held, the tilt, the wheel summed
//                        (a touchpad's pixels apart); "Tasten dort" the buttons pressed in order
//   "WASD"               the keys at the places of W, A, S and D whatever the layout prints on
//                        them (Z, Q, S, D on a French keyboard), held or not (ui.key_code_down)
//   "Gamepads"           (G7a part 2) the pads connected now (ui.gamepads): per pad its name and
//                        style, the buttons held (triggers with their value), both sticks as
//                        numbers and as dots in two circles; "Pad-Drücke" the buttons pressed in
//                        order (from the edges: a tap between two frames too), "Pad-Ereignisse"
//                        the pads that came (+N) and went (-N: UIC_GAMEPAD)
//
//   python build_rs.py run inputtest                    (Linux: --target linux; the browser:
//   python build_rs.py test inputtest                    build with --target web)
//   build/win/inputtest.exe --script apps/inputtest/tests/lock.uis
//
// A headless run (scripts) plays the lock: Locked at once, Esc lets it go, `motion DX DY` moves
// the pointer, `keydown w code 26` presses the key at W's place, `pad connect 0 xbox NAME`,
// `pad press 0 a`, `pad axis 0 lx 0.5` play a pad.
//
//   inputtest --lock [--auto-close MS]   asks for the lock in the first frame and writes every
//                                        state of it to stdout ("lock: gefangen"), with the motion
//                                        summed when it ends: whether a compositor grants it
//                                        (a nested KWin without a screen; no input needed)
//
// With jfgui_SELFTEST=keys (the start intent's extras on Android, debug builds:
// apps/inputtest/tests/android_keys.py) the keys the field got, the text and the labels go to
// data://keys-state.txt; with jfgui_SELFTEST=pointer (android_pointer.py) every pass that brought the
// drawing area something goes to data://pointer-state.txt, with the lock and its motion; with
// jfgui_SELFTEST=pads (android_pads.py) the pads and every change of theirs to data://pads-state.txt.
#![no_std]
#![no_main]
#![deny(unsafe_code)]

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use plat::{Gamepad, KC_A, KC_D, KC_S, KC_W, PAD_BUTTONS, PAD_LT, PAD_RT, PADEV_CONNECT, PadStyle, key_code_name, key_label, pad_button_name};
use ui::*;

/// the app's own version: version= of apps/inputtest/PACKAGE (the library's is ui::VERSION)
const APP_VERSION: &str = rt::app_version!();

const ID_LOCK: u32 = 100;
const ID_FREE: u32 = 101;
const ID_FIELD: u32 = 102;
const ID_CLEAR: u32 = 103;
const ID_TEXT: u32 = 104;
const ID_DRAW: u32 = 105;
/// the sticks' canvas of pad N: ID_STICKS + N
const ID_STICKS: u32 = 110;

const CMD_QUIT: u32 = 1;

static CMDS: [Command; 1] = [Command::new(CMD_QUIT, "&Beenden", 0, MOD_CTRL, b'Q' as u32, 0)];
static M_FILE: [Mi; 1] = [Mi::Cmd(CMD_QUIT)];
static MENUBAR: [Mi; 1] = [Mi::Menu("&Datei", &M_FILE)];

const DESC: AppDesc = AppDesc {
    title: "Eingabetest",
    flags: AF_RESIZABLE,
    w: 720,
    h: 860,
    min_w: 420,
    min_h: 380,
    cmds: &CMDS,
    menubar: &MENUBAR,
    ..AppDesc::NONE
};

/// keys the list keeps
const KEYS_MAX: usize = 12;
/// (self-test) the state for a test outside the app, and the keys it keeps
const STATE: &str = "data://keys-state.txt";
const STATE_KEYS_MAX: usize = 400;
const POINTER_STATE: &str = "data://pointer-state.txt";
const POINTER_LINES_MAX: usize = 1500;
const PADS_STATE: &str = "data://pads-state.txt";
/// the strokes' points kept, the oldest go first
const INK_MAX: usize = 600;
/// pad presses and events the lists keep
const PAD_LIST_MAX: usize = 16;

#[derive(Default)]
struct Inputtest {
    /// the raw motion since the lock began, and the passes that had some
    sum: (f64, f64),
    moves: u32,
    last: (f64, f64),
    /// the buttons pressed in the field, locked or not
    presses: u32,
    /// the state of the last pass (a change starts a new sum)
    was: PointerLock,
    keys: Vec<String>,
    detail: String,
    text: String,
    /// the drawing area: its strokes (x, y, radius in px, the pointer's kind), the last pointer there,
    /// the buttons pressed, the wheel's turns (notches, a touchpad's px)
    ink: Vec<[i32; 4]>,
    drawn: String,
    draw_presses: Vec<String>,
    wheel: [i32; 4],
    /// (self-test) what the drawing area got, a line per pass; the last one
    pointer: Vec<String>,
    pointer_last: String,
    /// (self-test) every key of the field in full, and the file as it was written last
    selftest: Option<bool>,
    selftest_pointer: bool,
    selftest_pads: bool,
    log: Vec<String>,
    state: String,
    /// --lock: asked in the first frame, the states written to stdout
    report: Option<bool>,
    /// (G7a part 2) the pad buttons pressed in order ("A", "RT", "1:B" for pad 1), the pads that came
    /// and went ("+0", "-0")
    pad_presses: Vec<String>,
    pad_events: Vec<String>,
}

fn state_name(s: PointerLock) -> &'static str {
    match s {
        PointerLock::Off => "aus",
        PointerLock::Pending => "wartet",
        PointerLock::Locked => "gefangen",
        PointerLock::Unsupported => "nicht möglich",
        PointerLock::Refused => "abgelehnt",
        _ => "?",
    }
}

fn style_name(s: PadStyle) -> &'static str {
    match s {
        PadStyle::Xbox => "Xbox",
        PadStyle::PlayStation => "PlayStation",
        PadStyle::Nintendo => "Nintendo",
        _ => "andere",
    }
}

/// the buttons held: their names, a trigger with its value ("A LB RT 0.75"; "–" for none)
fn held_text(p: &Gamepad) -> String {
    let mut v: Vec<String> = Vec::new();
    for b in 0..PAD_BUTTONS {
        if b == PAD_LT || b == PAD_RT {
            if p.buttons[b] > 0.0 {
                v.push(format!("{} {:.2}", pad_button_name(b), p.buttons[b]));
            }
        } else if p.held(b) {
            v.push(String::from(pad_button_name(b)));
        }
    }
    if v.is_empty() { String::from("–") } else { v.join(" ") }
}

fn push_capped(list: &mut Vec<String>, s: String) {
    list.push(s);
    if list.len() > PAD_LIST_MAX {
        list.remove(0);
    }
}

fn code_name(code: u32) -> String {
    match key_code_name(code) {
        "" if code == 0 => String::from("?"),
        "" => format!("0x{code:02X}"),
        n => String::from(n),
    }
}

fn button_names(bits: u32) -> String {
    let v: Vec<&str> = [(BTN_LEFT, "L"), (BTN_RIGHT, "R"), (BTN_MIDDLE, "M"), (BTN_X1, "X1"), (BTN_X2, "X2")]
        .into_iter()
        .filter(|(b, _)| bits & 1 << b != 0)
        .map(|(_, n)| n)
        .collect();
    if v.is_empty() { String::from("–") } else { v.join(" ") }
}

impl Inputtest {
    // (AND3) the drawing area: what a canvas gets of the mouse, the pen and the finger
    fn drawing(&mut self, ui: &mut Ui) {
        ui.next_size(0, 110);
        ui.canvas_label("Zeichenfläche");
        let inp = ui.canvas(ID_DRAW, None, 0, 0).clone();
        let kind = match inp.ptype {
            PTR_PEN => "Stift",
            PTR_ERASER => "Radierer",
            PTR_TOUCH => "Finger",
            _ => "Maus",
        };
        let held = inp.ev & EV_HELD != 0 && inp.btn != 0;
        if (inp.pressed != 0 || inp.pts.len() > 1) && held {
            for (k, p) in inp.pts.iter().enumerate() {
                let press = inp.ppress.get(k).copied().unwrap_or(0);
                // (0: no pressure, a line of one width)
                let r = if press == 0 { 2 } else { 1 + (press * 7 / UI_PRESSURE_ONE) as i32 };
                self.ink.push([p[0], p[1], r * inp.dpi / 96, inp.ptype as i32]);
            }
            let n = self.ink.len().saturating_sub(INK_MAX);
            self.ink.drain(..n);
        }
        for b in BTN_LEFT..=BTN_X2 {
            if inp.pressed & 1 << b != 0 {
                push_capped(&mut self.draw_presses, button_names(1 << b));
            }
        }
        for (sum, v) in self.wheel.iter_mut().zip(if inp.wheel_precise { [0, 0, inp.wheel_px_x, inp.wheel_px_y] } else { [inp.wheel_x, inp.wheel_y, 0, 0] }) {
            *sum += v;
        }
        let [x, y, w, h] = inp.rect;
        let (card, stroke) = (ui.color(T_CARD), ui.color(T_CARD_STROKE));
        ui.cmd_rrect(x, y, w, h, 6, 1, card, stroke, stroke);
        for &[px, py, r, kind] in &self.ink {
            if px < 0 || py < 0 || px >= w || py >= h {
                continue;
            }
            ui.draw_color(match kind as u32 {
                PTR_ERASER => ui.color(T_CARD_STROKE),
                PTR_PEN => ui.color(T_ACCENT),
                _ => ui.color(T_TEXT2),
            });
            ui.draw_circle((x + px) << 8, (y + py) << 8, r << 8, 0);
        }
        if inp.ev & EV_HOVER != 0 || inp.btn != 0 {
            let percent = (inp.pressure as u64 * 100 + UI_PRESSURE_ONE as u64 / 2) / UI_PRESSURE_ONE as u64;
            self.drawn = format!("{kind} · Tasten {} · Druck {percent} % · Neigung {} {}", button_names(inp.btn), inp.tilt_x, inp.tilt_y);
        }
        ui.text(TS_BODY, &format!("Zeichenfläche: {}", if self.drawn.is_empty() { "–" } else { &self.drawn }));
        let pressed = if self.draw_presses.is_empty() { String::from("–") } else { self.draw_presses.join(" ") };
        ui.text(TS_BODY | TX_SECONDARY, &format!("Tasten dort: {pressed} · Rad {} {} · Pixel {} {}", self.wheel[0], self.wheel[1], self.wheel[2], self.wheel[3]));
        if self.selftest_pointer {
            let wheel = inp.wheel_x != 0 || inp.wheel_y != 0 || inp.wheel_px_x != 0 || inp.wheel_px_y != 0;
            let line = format!(
                "{} hot={} x={} y={} btn={} press={} tilt={},{} mods={}",
                ["mouse", "pen", "eraser", "finger"][inp.ptype as usize & 3],
                (inp.ev & EV_HOVER != 0) as u32, inp.x, inp.y, inp.btn, inp.pressure, inp.tilt_x, inp.tilt_y, inp.mods
            );
            if (line != self.pointer_last || inp.pressed | inp.released != 0 || wheel) && self.pointer.len() < POINTER_LINES_MAX {
                self.pointer.push(format!(
                    "{line} down={} up={} wheel={},{} px={},{} fine={} pts={}\n",
                    inp.pressed, inp.released, inp.wheel_x, inp.wheel_y, inp.wheel_px_x, inp.wheel_px_y, inp.wheel_precise as u32, inp.pts.len()
                ));
                self.pointer_last = line;
            }
            let s = format!(
                "rect={x},{y},{w},{h}\npens={}\nlock={}\nsum={:.1},{:.1}\npresses={}\nkeys={}\n{}",
                plat::pen_devices(), state_name(self.was).replace(' ', "_"), self.sum.0, self.sum.1, self.presses, self.keys.join(","), self.pointer.concat()
            );
            if s != self.state && plat::write_file(POINTER_STATE, s.as_bytes()) {
                self.state = s;
            }
        }
    }

    // (self-test) the pads there and a line per change: index, down, up, held, the values of what is held, sticks
    fn save_pads(&mut self, watching: bool, pads: &[Gamepad]) {
        let names = |bits: u32| (0..PAD_BUTTONS).filter(|b| bits & 1 << b != 0).map(pad_button_name).collect::<Vec<_>>().join("+");
        for p in pads {
            let values: Vec<String> = (0..PAD_BUTTONS).filter(|&b| p.buttons[b] > 0.0).map(|b| format!("{}:{:.3}", pad_button_name(b), p.buttons[b])).collect();
            let now = format!("held={} values={} axes={:.3},{:.3},{:.3},{:.3}", names(p.pressed), values.join("+"), p.axes[0], p.axes[1], p.axes[2], p.axes[3]);
            let head = format!("p={} ", p.index);
            let old = self.log.iter().rev().find(|l| l.starts_with(&head)).is_some_and(|l| l.trim_end().ends_with(&now));
            if (!old || p.down | p.up != 0) && self.log.len() < POINTER_LINES_MAX {
                self.log.push(format!("{head}down={} up={} {now}\n", names(p.down), names(p.up)));
            }
        }
        let list: String = pads.iter().map(|p| format!("pad={}|{}|{}|{}\n", p.index, style_name(p.style), p.mapped as u32, p.name)).collect();
        let s = format!("watching={}\nevents={}\nkeys={}\n{list}{}", watching as u32, self.pad_events.join(","), self.keys.join(","), self.log.concat());
        if s != self.state && plat::write_file(PADS_STATE, s.as_bytes()) {
            self.state = s;
        }
    }

    // (self-test) the state as lines, written when it changed
    fn save(&mut self, focus: bool, held: &str, labels: &str) {
        let s = format!("focus={}\nheld={held}\nlabels={}\ntext={}\n{}", focus as u32, labels.trim(), self.text, self.log.concat());
        if s != self.state && plat::write_file(STATE, s.as_bytes()) {
            self.state = s;
        }
    }
}

impl App for Inputtest {
    fn frame(&mut self, ui: &mut Ui) {
        // the lock and its motion of this pass
        if self.report.is_none() {
            let on = plat::args().iter().any(|a| a == "--lock");
            self.report = Some(on);
            if on {
                let s = ui.pointer_lock(true);
                plat::write_stdout(format!("lock: asked -> {}\n", state_name(s)).as_bytes());
            }
        }
        let st = ui.pointer_lock_state();
        if st != self.was && self.report == Some(true) {
            plat::write_stdout(format!("lock: {} (motion so far {:.1} {:.1})\n", state_name(st), self.sum.0, self.sum.1).as_bytes());
        }
        if st != self.was {
            if st == PointerLock::Locked {
                self.sum = (0.0, 0.0);
                self.moves = 0;
            }
            self.was = st;
        }
        let (dx, dy) = ui.pointer_motion();
        if dx != 0.0 || dy != 0.0 {
            self.sum.0 += dx;
            self.sum.1 += dy;
            self.last = (dx, dy);
            self.moves += 1;
        }

        ui.menubar(None);
        ui.next_size(0, -1);
        ui.box_begin(0, BOX_V | pad(16), 8);
        ui.text(TS_SUBTITLE, "Zeiger und Tasten für Spiele");
        ui.box_begin(0, BOX_H, 8);
        if ui.accent_button(ID_LOCK, "Zeiger fangen") & EV_ACT != 0 {
            ui.pointer_lock(true);
        }
        if ui.button(ID_FREE, "Freigeben") & EV_ACT != 0 {
            ui.pointer_lock(false);
        }
        if ui.button(ID_CLEAR, "Liste leeren") & EV_ACT != 0 {
            self.keys.clear();
            self.detail.clear();
            self.text.clear();
            self.log.clear();
            self.presses = 0;
            self.ink.clear();
            self.drawn.clear();
            self.draw_presses.clear();
            self.wheel = [0; 4];
            self.pointer.clear();
            self.pad_presses.clear();
            self.pad_events.clear();
        }
        ui.box_end();
        // (above the rest: a phone's on-screen keyboard covers the lower half)
        ui.next_size(-1, 0);
        ui.textbox(ID_TEXT, Some("Text"), &mut self.text, 200);
        let selftest = *self.selftest.get_or_insert_with(|| {
            let v = plat::env("jfgui_SELFTEST");
            self.selftest_pointer = v.as_deref() == Some("pointer");
            self.selftest_pads = v.as_deref() == Some("pads");
            v.as_deref() == Some("keys")
        });
        self.drawing(ui);
        ui.text(TS_BODY, &format!("Zeiger: {}", state_name(st)));
        ui.text(TS_BODY, &format!("Summe: {:.0} {:.0}", self.sum.0, self.sum.1));
        ui.text(TS_BODY | TX_SECONDARY, &format!("Letzte Bewegung: {:.1} {:.1} · Bewegungen: {}", self.last.0, self.last.1, self.moves));

        // the field: a press asks for the lock, it takes the keys while focused
        ui.next_size(0, 110);
        ui.next_flags(HB_KEYS);
        ui.canvas_label("Feld");
        let inp = ui.canvas(ID_FIELD, None, 0, 0).clone();
        if inp.pressed & (1 << BTN_LEFT) != 0 && st != PointerLock::Locked {
            ui.pointer_lock(true);
        }
        self.presses += inp.pressed.count_ones();
        let [x, y, w, h] = inp.rect;
        let card = ui.color(T_CARD);
        let stroke = ui.color(T_CARD_STROKE);
        ui.cmd_rrect(x, y, w, h, 6, 1, card, stroke, stroke);
        // the dot: the middle plus the motion, kept inside
        let r = (6 * inp.dpi / 96).max(3);
        let wrap = |v: f64, n: i32| -> i32 { (v as i64).rem_euclid((n - 2 * r).max(1) as i64) as i32 };
        let cx = x + r + wrap(self.sum.0 + (w / 2 - r) as f64, w);
        let cy = y + r + wrap(self.sum.1 + (h / 2 - r) as f64, h);
        ui.draw_color(if st == PointerLock::Locked { ui.color(T_ACCENT) } else { ui.color(T_TEXT2) });
        ui.draw_circle(cx << 8, cy << 8, r << 8, 0);
        let hint = if st == PointerLock::Locked { "Esc gibt den Zeiger frei" } else { "Ins Feld klicken: Zeiger fangen, Tasten zeigen" };
        ui.text(TS_CAPTION | TX_SECONDARY, hint);
        ui.text(TS_BODY, &format!("Im Feld gedrückt: {}", self.presses));

        if inp.ev & EV_FOCUS != 0 {
            while let Some(k) = ui.key_event_take() {
                let name = code_name(k.code);
                if selftest && self.log.len() < STATE_KEYS_MAX {
                    self.log.push(format!(
                        "key={}{name} vk={:02X} sc={} ch={:X} dead={} rep={} loc={} mods={}\n",
                        if k.down { "+" } else { "-" }, k.vk, k.scancode, k.ch, k.dead as u32, k.repeat as u32, k.location, k.mods
                    ));
                }
                self.keys.push(format!("{}{}", if k.down { "+" } else { "-" }, name));
                if self.keys.len() > KEYS_MAX {
                    self.keys.remove(0);
                }
                let ch = char::from_u32(k.ch).filter(|_| k.ch != 0).map_or(String::from("–"), |c| format!("{c}"));
                let label = key_label(k.code).unwrap_or_else(|| String::from("–"));
                self.detail = format!("Letzte Taste: {name} · Code 0x{:02X} · Scancode {} · Zeichen {ch} · Beschriftung {label}", k.code, k.scancode);
                ui.repass();
            }
        }
        ui.text(TS_BODY, &format!("Tasten: {}", self.keys.join(" ")));
        ui.text(TS_BODY | TX_SECONDARY, if self.detail.is_empty() { "Letzte Taste: –" } else { &self.detail });
        let mut held = String::new();
        let mut labels = String::new();
        for (code, n) in [(KC_W, "W"), (KC_A, "A"), (KC_S, "S"), (KC_D, "D")] {
            if ui.key_code_down(code) {
                held.push_str(n);
            }
            labels.push_str(&format!(" {n}={}", key_label(code).unwrap_or_else(|| String::from("?"))));
        }
        ui.text(TS_BODY, &format!("WASD gehalten: {}", if held.is_empty() { "–" } else { &held }));
        ui.text(TS_BODY | TX_SECONDARY, &format!("Beschriftung der Lagen:{labels}"));
        if selftest {
            self.save(inp.ev & EV_FOCUS != 0, &held, &labels);
        }

        // (G7a part 2) the game pads
        let pads: Vec<Gamepad> = ui.gamepads().to_vec();
        for p in &pads {
            for b in 0..PAD_BUTTONS {
                if p.went_down(b) {
                    let n = pad_button_name(b);
                    push_capped(&mut self.pad_presses, if pads.len() > 1 || p.index != 0 { format!("{}:{n}", p.index) } else { String::from(n) });
                }
            }
        }
        if self.selftest_pads {
            self.save_pads(ui.gamepads_watching(), &pads);
        }
        ui.text(TS_SUBTITLE, "Gamepads");
        if pads.is_empty() {
            let why = if ui.gamepads_watching() { "Pads: keine (Knopf drücken; im Browser erst nach einem Druck auf dem Pad)" } else { "Pads: nicht möglich auf diesem System" };
            ui.text(TS_BODY, why);
        }
        for p in &pads {
            let layout = if p.mapped { "" } else { " · eigene Belegung" };
            ui.text(TS_BODY, &format!("Pad {}: {} · {}{layout}", p.index, p.name, style_name(p.style)));
            ui.text(TS_BODY, &format!("Pad {} Knöpfe: {}", p.index, held_text(p)));
            ui.text(TS_BODY | TX_SECONDARY, &format!("Pad {} Sticks: L {:.2} {:.2} · R {:.2} {:.2}", p.index, p.axes[0], p.axes[1], p.axes[2], p.axes[3]));
            // both sticks as dots in their circles
            ui.next_size(0, 64);
            ui.canvas_label("Sticks");
            let inp = ui.canvas(ID_STICKS + p.index as u32, None, 0, 0).clone();
            let [x, y, _, h] = inp.rect;
            let r = (h / 2 - 2).max(4);
            let stroke = ui.color(T_CARD_STROKE);
            for (k, cx) in [(0usize, x + r + 2), (1, x + 3 * r + 12)] {
                let cy = y + h / 2;
                ui.draw_color(stroke);
                ui.draw_circle(cx << 8, cy << 8, r << 8, 1 << 8);
                let st = p.stick(k);
                let (dx, dy) = ((st[0] * r as f32) as i32, (st[1] * r as f32) as i32);
                ui.draw_color(ui.color(T_ACCENT));
                ui.draw_circle((cx + dx) << 8, (cy + dy) << 8, (r / 5).max(2) << 8, 0);
            }
        }
        ui.text(TS_BODY, &format!("Pad-Drücke: {}", if self.pad_presses.is_empty() { String::from("–") } else { self.pad_presses.join(" ") }));
        ui.text(TS_BODY | TX_SECONDARY, &format!("Pad-Ereignisse: {}", if self.pad_events.is_empty() { String::from("–") } else { self.pad_events.join(" ") }));
        ui.box_end();
        ui.statusbar_begin();
        ui.text(TS_CAPTION, &format!("Eingabetest {} · JFLib {}", APP_VERSION, ui::VERSION));
        ui.statusbar_end();
    }

    fn command(&mut self, ui: &mut Ui, id: u32, arg: u32) -> bool {
        match id {
            CMD_QUIT => ui.quit(),
            UIC_GAMEPAD => {
                let sign = if arg >> 8 == PADEV_CONNECT { '+' } else { '-' };
                push_capped(&mut self.pad_events, format!("{sign}{}", arg & 0xFF));
                ui.repass();
            }
            _ => return false,
        }
        true
    }
}

ui::main!(ui::launch(&DESC, Inputtest::default(), &style::STYLE));
