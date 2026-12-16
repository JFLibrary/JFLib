// pads -- game 1's game pads besides lib/game's Input (which plays the actions; app.rs hands it the pads every frame):
// the menus with a pad, and what the input sees of the pads while a menu is open (wave 4)
//
//   PadMenu       one frame's steps for the menus (begin .. end): up, down, left, right (the D-pad or the left stick
//                 past 0.5, let go below 0.4; held: again after 0.4 s, then every 0.12 s), A (confirm), B (back), Menu
//                 (the pause and back), LB / RB (the page before / after).  The menu names the widgets a pad walks
//                 (stop) in the order it draws them; the focused one takes A (hit) and left / right (step); end moves
//                 the focus to the stop before or after the focused one (round).  Wrappers for the widgets of the
//                 menus: combobox (left / right choose, A the next one round), slider (left / right a step), checkbox
//                 (A).  Text boxes are no stops: a pad cannot type.  A direction held while the game played (idle)
//                 steps nothing in a menu until it was let go.
//   masked        the pads without this frame's presses: what the input sees while a menu is open, so a press in a
//                 menu never starts pad play (lib/game starts it with a pad's press while the game does not play);
//                 the press that leads into play reaches the input as it is (app.rs: pad_into_play)
//
// Any connected pad steers the menus; the game follows the pad used last (Input::active_pad).  Nothing here changes
// what the keyboard and the mouse do.

use alloc::vec::Vec;

use plat::{Gamepad, PAD_A, PAD_B, PAD_DOWN, PAD_LB, PAD_LEFT, PAD_LX, PAD_LY, PAD_RB, PAD_RIGHT, PAD_START, PAD_UP};
use ui::{Range, Ui};

/// the directions (bits of PadMenu's pulses)
pub const UP: usize = 0;
pub const DOWN: usize = 1;
pub const LEFT: usize = 2;
pub const RIGHT: usize = 3;
/// the D-pad's buttons of the directions
const DIR_BUTTONS: [usize; 4] = [PAD_UP, PAD_DOWN, PAD_LEFT, PAD_RIGHT];
/// a direction held repeats after this (us), then every REPEAT_US
pub const REPEAT_FIRST_US: u64 = 400_000;
pub const REPEAT_US: u64 = 120_000;
/// the left stick counts as a direction from this far on, until it is back below STICK_RELEASE
const STICK_PRESS: f32 = 0.5;
const STICK_RELEASE: f32 = 0.4;

/// the menus' state of the pads (see the module header)
#[derive(Default)]
pub struct PadMenu {
    /// this frame's steps (bit UP ..= RIGHT) and the buttons that went down (bit PAD_*): the widgets take them
    pulses: u8,
    pressed: u32,
    /// the directions held at the last frame (the D-pad or the stick), the stick's alone (its hysteresis), when each
    /// repeats
    held: u8,
    stick: u8,
    next_us: [u64; 4],
    /// the widgets a pad walks, in the order the menu drew them
    stops: Vec<u32>,
    /// pads connected now (the menus' hints)
    pub connected: usize,
}

impl PadMenu {
    /// a frame (every pass of it: the edges of ui.gamepads are in the first one only, a repeat comes once)
    pub fn begin(&mut self, pads: &[Gamepad], now_us: u64) {
        self.stops.clear();
        self.pulses = 0;
        self.pressed = 0;
        self.connected = pads.iter().filter(|p| p.connected).count();
        let (mut held, mut taps, mut stick) = (0u8, 0u8, 0u8);
        for p in pads.iter().filter(|p| p.connected) {
            self.pressed |= p.down;
            for (k, &b) in DIR_BUTTONS.iter().enumerate() {
                if p.held(b) {
                    held |= 1 << k;
                }
                // (a tap between two frames is in down, not in pressed)
                if p.went_down(b) {
                    taps |= 1 << k;
                }
            }
            let (x, y) = (p.axis(PAD_LX), p.axis(PAD_LY));
            for (k, v) in [(UP, -y), (DOWN, y), (LEFT, -x), (RIGHT, x)] {
                if v >= STICK_PRESS || (self.stick & (1 << k) != 0 && v >= STICK_RELEASE) {
                    stick |= 1 << k;
                }
            }
        }
        self.stick = stick;
        held |= stick;
        let new = (held & !self.held) | taps;
        for k in 0..4 {
            let bit = 1u8 << k;
            if new & bit != 0 {
                self.pulses |= bit;
                self.next_us[k] = now_us + REPEAT_FIRST_US;
            } else if held & bit != 0 && now_us >= self.next_us[k] {
                self.pulses |= bit;
                self.next_us[k] = now_us + REPEAT_US;
            }
        }
        self.held = held;
    }

    /// no menu in this frame (the game plays): a direction held now (walking, a weapon) steps nothing in a menu until it
    /// was let go
    pub fn idle(&mut self) {
        for k in 0..4 {
            if self.held & (1 << k) != 0 {
                self.next_us[k] = u64::MAX;
            }
        }
    }

    /// a widget a pad walks (in the order the menu draws them)
    pub fn stop(&mut self, id: u32) {
        if !self.stops.contains(&id) {
            self.stops.push(id);
        }
    }

    /// this frame's steps not taken yet (bit UP ..= RIGHT; the group "pad")
    pub fn pulses(&self) -> u8 {
        self.pulses
    }

    /// button b (PAD_*) went down in this frame: taken
    fn take(&mut self, b: usize) -> bool {
        let bit = 1u32 << b;
        let t = self.pressed & bit != 0;
        self.pressed &= !bit;
        t
    }

    /// A went down while widget `id` has the focus (taken)
    pub fn hit(&mut self, ui: &Ui, id: u32) -> bool {
        ui.focused() == id && self.take(PAD_A)
    }

    /// left (-1) or right (+1) while widget `id` has the focus (taken); 0: neither
    pub fn step(&mut self, ui: &Ui, id: u32) -> i32 {
        if ui.focused() != id {
            return 0;
        }
        let (l, r) = (self.pulses & (1 << LEFT) != 0, self.pulses & (1 << RIGHT) != 0);
        self.pulses &= !((1 << LEFT) | (1 << RIGHT));
        r as i32 - l as i32
    }

    /// B went down (taken)
    pub fn back(&mut self) -> bool {
        self.take(PAD_B)
    }

    /// Menu (Start, Options, plus) went down (taken)
    pub fn menu(&mut self) -> bool {
        self.take(PAD_START)
    }

    /// LB (-1) or RB (+1) went down: the page before or after (taken)
    pub fn page(&mut self) -> i32 {
        self.take(PAD_RB) as i32 - self.take(PAD_LB) as i32
    }

    /// after the menu: up / down move the focus to the stop before / after the focused one, round; a focus on no stop
    /// goes to the first (down) or the last (up)
    pub fn end(&mut self, ui: &mut Ui) {
        let (up, down) = (self.pulses & (1 << UP) != 0, self.pulses & (1 << DOWN) != 0);
        self.pulses &= !((1 << UP) | (1 << DOWN));
        if up == down || self.stops.is_empty() {
            return;
        }
        let n = self.stops.len();
        let to = match self.stops.iter().position(|&s| s == ui.focused()) {
            Some(i) if down => (i + 1) % n,
            Some(i) => (i + n - 1) % n,
            None if down => 0,
            None => n - 1,
        };
        ui.focus(self.stops[to]);
    }

    /// ui.combobox, a stop: left / right choose the one before / after, A the next one (round) -> its EV_*
    pub fn combobox(&mut self, ui: &mut Ui, id: u32, sel: &mut i32, names: &[&str]) -> u32 {
        self.stop(id);
        let n = names.len() as i32;
        let d = self.step(ui, id);
        if n > 0 && d != 0 {
            *sel = (*sel + d).clamp(0, n - 1);
        } else if n > 0 && self.hit(ui, id) {
            *sel = (*sel + 1).rem_euclid(n);
        }
        ui.combobox(id, sel, names)
    }

    /// ui.slider from lo to hi in steps, a stop: left / right a step -> (its EV_*, a pad moved it)
    pub fn slider(&mut self, ui: &mut Ui, id: u32, v: &mut i32, lo: i32, hi: i32, step: i32) -> (u32, bool) {
        self.stop(id);
        let d = self.step(ui, id);
        let was = *v;
        if d != 0 {
            *v = (*v + d * step).clamp(lo, hi);
        }
        (ui.slider(id, v, &Range::new(lo, hi, step, 0)), *v != was)
    }

    /// ui.checkbox, a stop: A turns it -> its EV_*
    pub fn checkbox(&mut self, ui: &mut Ui, id: u32, label: &str, v: &mut i32) -> u32 {
        self.stop(id);
        if self.hit(ui, id) {
            *v = (*v == 0) as i32;
        }
        ui.checkbox(id, label, v)
    }
}

/// the pads without this frame's presses (see the module header): their releases stay, so a press held over from a
/// menu counts again once it was let go
pub fn masked(pads: &[Gamepad]) -> Vec<Gamepad> {
    pads.iter().map(|p| Gamepad { down: 0, ..p.clone() }).collect()
}
