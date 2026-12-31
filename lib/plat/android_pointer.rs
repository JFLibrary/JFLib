// android_pointer -- Android's mouse and pen (android/GalleryPointer.java) as the events of every
// platform
//
//   AndroidPointer::sample(&AndroidSample, out)       one sample of a MotionEvent of a mouse or a
//                                         stylus -> E_MOVE, E_DOWN, E_UP, E_LEAVE
//   AndroidPointer::wheel(unit, dy, dx, meta, x, y) -> Option<Event>    a wheel's notches
//                                         (AWHEEL_NOTCHES) or a touchpad's pixels (AWHEEL_PIXELS)
//   android_pen_data(tool, pressure, tilt, orientation) -> u32          Event::data of a pen
//
// The mouse: Android says with every event which buttons are held (getButtonState), and tells of the
// first press and the last release with ACTION_DOWN / ACTION_UP; what changed since the last sample is a
// press or a release here, so each button has its own, whatever the order.  A press without a button
// (an injected one) is the left button.  BUTTON_BACK / FORWARD are BTN_X1 / X2, as on Windows.
//
// The pen, as win_pen.rs: the tip's contact is BTN_LEFT, with the barrel button held BTN_RIGHT, with the
// second one BTN_MIDDLE (linux_wl_tablet.rs); the button of the press comes up whatever the barrel does
// meanwhile; the eraser end is PTR_ERASER.  Android gives the tilt as an angle from upright and the
// direction the tip points to; here it is the two angles of Windows and the W3C's Pointer Events (right
// and towards the user positive).
//
// What the system takes away (ACTION_CANCEL, the app going) is let go outside everything: no click.
//
// All of it is plain arithmetic, built on every target (plattest --test input); only Android calls it
// (web.rs jfgui_pointer, jfgui_wheel).

use crate::android_keys::{AMETA_ALT, AMETA_CAPS, AMETA_CTRL, AMETA_META, AMETA_NUM, AMETA_SHIFT};
use crate::{
    BTN_LEFT, BTN_MIDDLE, BTN_RIGHT, BTN_X1, BTN_X2, E_DOWN, E_LEAVE, E_MOVE, E_UP, E_WHEEL, Event, MOD_ALT, MOD_CAPS, MOD_CTRL,
    MOD_NUM, MOD_SHIFT, MOD_SUPER, PRESSURE_ONE, PTR_ERASER, PTR_PEN, WHEEL_FINE, WHEEL_PIXELS, evq_pen_data,
};

// AndroidSample::phase
/// it moved, hovered, or a button changed (ACTION_MOVE, HOVER_ENTER / MOVE, BUTTON_PRESS / RELEASE)
pub const APTR_MOVE: u32 = 0;
/// ACTION_DOWN
pub const APTR_DOWN: u32 = 1;
/// ACTION_UP
pub const APTR_UP: u32 = 2;
/// ACTION_CANCEL, or the app goes: every button of the mouse and the pen is let go
pub const APTR_CANCEL: u32 = 3;
/// ACTION_HOVER_EXIT: it left the window
pub const APTR_LEAVE: u32 = 4;

// MotionEvent.TOOL_TYPE_*: any other is a mouse here (fingers go through jfgui_finger)
/// TOOL_TYPE_STYLUS
pub const ATOOL_STYLUS: u32 = 2;
/// TOOL_TYPE_ERASER
pub const ATOOL_ERASER: u32 = 4;

// MotionEvent.BUTTON_*
/// BUTTON_STYLUS_PRIMARY: the barrel button
pub const ABTN_STYLUS: u32 = 0x20;
/// BUTTON_STYLUS_SECONDARY: the second barrel button
pub const ABTN_STYLUS2: u32 = 0x40;
/// BUTTON_SECONDARY (a stylus before Android 6 has it for its barrel button)
pub const ABTN_SECONDARY: u32 = 2;

// AndroidPointer::wheel's unit
/// notches of a wheel, 1.0 each (AXIS_VSCROLL, AXIS_HSCROLL)
pub const AWHEEL_NOTCHES: u32 = 0;
/// pixels of the window (a touchpad's two fingers)
pub const AWHEEL_PIXELS: u32 = 1;

/// a press the system took away is let go here (lib/ui/touch.rs does the same with a finger)
const OUTSIDE: i32 = -10000;

/// one sample of a MotionEvent of a mouse or a stylus
#[derive(Clone, Copy, Default, Debug)]
pub struct AndroidSample {
    /// APTR_*
    pub phase: u32,
    /// getToolType
    pub tool: u32,
    /// getButtonState
    pub buttons: u32,
    /// getMetaState
    pub meta: u32,
    pub x: i32,
    pub y: i32,
    /// getPressure: 1.0 is the usual full pressure
    pub pressure: f32,
    /// AXIS_TILT: radians from upright
    pub tilt: f32,
    /// AXIS_ORIENTATION: radians, where the tip points to: 0 up, a quarter turn right
    pub orientation: f32,
}

/// what the mouse and the pen hold down now
#[derive(Debug, Default)]
pub struct AndroidPointer {
    /// the mouse's buttons held (1 << BTN_*)
    held: u32,
    /// the press came without a button: the left one until ACTION_UP
    plain: bool,
    /// the button of the pen's contact, 0 up
    pen: u8,
    /// where it was sent last (a mouse that did not move sends no second E_MOVE)
    at: Option<(i32, i32, u8)>,
    /// the wheel's unit and what is left of a fraction, vertical and horizontal
    unit: u32,
    rest: [f32; 2],
}

fn mods_of(meta: u32) -> u8 {
    let mut m = 0;
    for (bit, v) in [(AMETA_SHIFT, MOD_SHIFT), (AMETA_CTRL, MOD_CTRL), (AMETA_ALT, MOD_ALT), (AMETA_META, MOD_SUPER), (AMETA_CAPS, MOD_CAPS), (AMETA_NUM, MOD_NUM)] {
        if meta & bit != 0 {
            m |= v;
        }
    }
    m
}

/// Event::data of a stylus: its pressure (1.0 full), the tilt from upright and the direction the tip points
/// to, in radians, as the two angles of the plane (evq_pen_data)
pub fn android_pen_data(tool: u32, pressure: f32, tilt: f32, orientation: f32) -> u32 {
    let num = |v: f32| if v.is_finite() { v as f64 } else { 0.0 };
    let p = (num(pressure).clamp(0.0, 1.0) * PRESSURE_ONE as f64 + 0.5) as i32;
    let tilt = num(tilt).clamp(0.0, core::f64::consts::FRAC_PI_2);
    let turn = num(orientation);
    // the pen's body lies opposite to where the tip points
    let (r, z) = (rt::x87::sin(tilt), rt::x87::cos(tilt));
    let deg = |v: f64| {
        let d = rt::x87::atan2(v * r, z) * (180.0 / core::f64::consts::PI);
        (if d < 0.0 { d - 0.5 } else { d + 0.5 }) as i32
    };
    let typ = if tool == ATOOL_ERASER { PTR_ERASER } else { PTR_PEN };
    evq_pen_data(p, typ, deg(-rt::x87::sin(turn)), deg(rt::x87::cos(turn)))
}

impl AndroidPointer {
    pub const fn new() -> AndroidPointer {
        AndroidPointer { held: 0, plain: false, pen: 0, at: None, unit: 0, rest: [0.0; 2] }
    }

    /// one sample -> the events of it, in order
    pub fn sample(&mut self, s: &AndroidSample, out: &mut dyn FnMut(Event)) {
        let mods = mods_of(s.meta);
        let ev = Event { mods, x: s.x, y: s.y, ..Default::default() };
        match s.phase {
            APTR_CANCEL => {
                let gone = Event { x: OUTSIDE, y: OUTSIDE, ..ev };
                let pen = core::mem::take(&mut self.pen);
                if pen != 0 {
                    out(Event { typ: E_UP, btn: pen, ..gone });
                }
                self.plain = false;
                self.buttons(0, gone, out);
                self.at = None;
            }
            APTR_LEAVE => {
                if self.pen == 0 && self.held == 0 {
                    self.at = None;
                    out(Event { typ: E_LEAVE, ..Event::default() });
                }
            }
            _ if s.tool == ATOOL_STYLUS || s.tool == ATOOL_ERASER => self.stylus(s, ev, out),
            _ => {
                self.moved(ev, out);
                match s.phase {
                    APTR_DOWN => self.plain = s.buttons & 0x1F == 0,
                    APTR_UP => self.plain = false,
                    _ => {}
                }
                let mut now = if self.plain { 1 << BTN_LEFT } else { 0 };
                if s.phase != APTR_UP {
                    for (k, b) in [BTN_LEFT, BTN_RIGHT, BTN_MIDDLE, BTN_X1, BTN_X2].into_iter().enumerate() {
                        if s.buttons >> k & 1 != 0 {
                            now |= 1 << b;
                        }
                    }
                }
                self.buttons(now, ev, out);
            }
        }
    }

    fn stylus(&mut self, s: &AndroidSample, ev: Event, out: &mut dyn FnMut(Event)) {
        let data = android_pen_data(s.tool, s.pressure, s.tilt, s.orientation);
        let ev = Event { data, ..ev };
        self.at = None; // (a mouse at the same place is news again)
        if s.phase == APTR_UP {
            let b = core::mem::take(&mut self.pen);
            if b != 0 {
                out(Event { typ: E_UP, btn: b, ..ev });
            }
            return;
        }
        out(Event { typ: E_MOVE, ..ev });
        if s.phase == APTR_DOWN && self.pen == 0 {
            self.pen = if s.buttons & (ABTN_STYLUS | ABTN_SECONDARY) != 0 {
                BTN_RIGHT
            } else if s.buttons & ABTN_STYLUS2 != 0 {
                BTN_MIDDLE
            } else {
                BTN_LEFT
            };
            out(Event { typ: E_DOWN, btn: self.pen, ..ev });
        }
    }

    // the mouse is there now
    fn moved(&mut self, ev: Event, out: &mut dyn FnMut(Event)) {
        let at = Some((ev.x, ev.y, ev.mods));
        if self.at != at {
            self.at = at;
            out(Event { typ: E_MOVE, ..ev });
        }
    }

    // the mouse holds these buttons now: a press for each new one, a release for each that is gone
    fn buttons(&mut self, now: u32, ev: Event, out: &mut dyn FnMut(Event)) {
        let was = core::mem::replace(&mut self.held, now);
        for b in BTN_LEFT..=BTN_X2 {
            if was & !now & 1 << b != 0 {
                out(Event { typ: E_UP, btn: b, ..ev });
            }
        }
        for b in BTN_LEFT..=BTN_X2 {
            if now & !was & 1 << b != 0 {
                out(Event { typ: E_DOWN, btn: b, ..ev });
            }
        }
    }

    /// a turn of the wheel at (x, y), up and right positive -> E_WHEEL: notches as 120 each (WHEEL_FINE
    /// when they are no whole ones), pixels as WHEEL_PIXELS; None while less than one has come together
    pub fn wheel(&mut self, unit: u32, dy: f32, dx: f32, meta: u32, x: i32, y: i32) -> Option<Event> {
        if unit != self.unit {
            self.unit = unit;
            self.rest = [0.0; 2];
        }
        let per = if unit == AWHEEL_PIXELS { 1.0 } else { 120.0 };
        let mut d = [0i32; 2];
        for ((n, rest), v) in d.iter_mut().zip(&mut self.rest).zip([dy, dx]) {
            let v = (if v.is_finite() { v * per } else { 0.0 } + *rest).clamp(-32767.0, 32767.0);
            // (a tenth of a notch is 12.000001 or 11.999999 in a float)
            *n = (v + if v < 0.0 { -0.002 } else { 0.002 }) as i32;
            *rest = v - *n as f32;
        }
        if d == [0; 2] {
            return None;
        }
        let btn = if unit == AWHEEL_PIXELS {
            WHEEL_PIXELS
        } else if d[0] % 120 != 0 || d[1] % 120 != 0 {
            WHEEL_FINE
        } else {
            0
        };
        let data = d[0] as u16 as u32 | (d[1] as u16 as u32) << 16;
        Some(Event { typ: E_WHEEL, btn, mods: mods_of(meta), x, y, data, ..Default::default() })
    }
}
